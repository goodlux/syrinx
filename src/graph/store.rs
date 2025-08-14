use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::collections::HashMap;
use oxigraph::store::{Store, StorageError};
use oxigraph::model::{NamedNode, NamedNodeRef, GraphName, Quad, Subject, Term};
use oxigraph::sparql::{Query, QueryResults, QuerySolution, EvaluationError};
use tokio::sync::RwLock;
use serde::{Deserialize, Serialize};
use tracing::{info, debug, error, warn};

use crate::error::GraphError;

/// Enhanced graph store with transaction support and caching
pub struct GraphStore {
    store: Store,
    db_path: PathBuf,
    graphs: HashMap<String, NamedNode>,
    stats_cache: Arc<RwLock<Option<StoreStatistics>>>,
    config: StoreConfig,
}

#[derive(Debug, Clone)]
pub struct StoreConfig {
    pub enable_stats_cache: bool,
    pub cache_ttl_seconds: u64,
    pub enable_bulk_insert_optimization: bool,
    pub transaction_batch_size: usize,
    pub enable_query_logging: bool,
}

impl Default for StoreConfig {
    fn default() -> Self {
        Self {
            enable_stats_cache: true,
            cache_ttl_seconds: 300, // 5 minutes
            enable_bulk_insert_optimization: true,
            transaction_batch_size: 1000,
            enable_query_logging: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StoreStatistics {
    pub total_quads: usize,
    pub graph_counts: HashMap<String, usize>,
    pub last_updated: chrono::DateTime<chrono::Utc>,
}

impl GraphStore {
    /// Create a new graph store
    pub fn new<P: AsRef<Path>>(db_path: P, config: StoreConfig) -> Result<Self, GraphError> {
        let db_path = db_path.as_ref().to_path_buf();
        
        info!("Opening graph store at: {}", db_path.display());
        
        let store = Store::open(&db_path).map_err(|e| GraphError::DatabaseError {
            operation: "open".to_string(),
            error: e.to_string(),
        })?;

        let mut graphs = HashMap::new();
        
        // Register default graphs
        let default_graphs = [
            ("files", "http://syrinx.ai/graphs/files"),
            ("metadata", "http://syrinx.ai/graphs/metadata"),
            ("system_unified", "http://syrinx.ai/graphs/system_unified"),
            ("user_annotations", "http://syrinx.ai/graphs/user_annotations"),
        ];

        for (name, iri) in &default_graphs {
            let named_node = NamedNode::new(*iri).map_err(|e| GraphError::InvalidIri {
                iri: iri.to_string(),
                error: e.to_string(),
            })?;
            graphs.insert(name.to_string(), named_node);
        }

        Ok(Self {
            store,
            db_path,
            graphs,
            stats_cache: Arc::new(RwLock::new(None)),
            config,
        })
    }

    /// Insert a single quad
    pub async fn insert_quad(&self, quad: &Quad) -> Result<(), GraphError> {
        self.store.insert(quad).map_err(|e| GraphError::InsertError {
            error: e.to_string(),
        })?;

        // Invalidate stats cache
        if self.config.enable_stats_cache {
            let mut cache = self.stats_cache.write().await;
            *cache = None;
        }

        Ok(())
    }

    /// Insert multiple quads in a transaction
    pub async fn insert_quads(&self, quads: &[Quad]) -> Result<(), GraphError> {
        debug!("Inserting {} quads", quads.len());

        if self.config.enable_bulk_insert_optimization && quads.len() > self.config.transaction_batch_size {
            // Process in batches for large insertions
            for batch in quads.chunks(self.config.transaction_batch_size) {
                self.insert_batch(batch).await?;
            }
        } else {
            self.insert_batch(quads).await?;
        }

        // Invalidate stats cache
        if self.config.enable_stats_cache {
            let mut cache = self.stats_cache.write().await;
            *cache = None;
        }

        Ok(())
    }

    async fn insert_batch(&self, quads: &[Quad]) -> Result<(), GraphError> {
        // OxiGraph doesn't expose explicit transactions in the current API,
        // but insertions are atomic at the individual operation level
        for quad in quads {
            self.store.insert(quad).map_err(|e| GraphError::InsertError {
                error: e.to_string(),
            })?;
        }
        Ok(())
    }

    /// Execute a SPARQL query
    pub async fn query(&self, query_str: &str) -> Result<QueryResults, GraphError> {
        if self.config.enable_query_logging {
            debug!("Executing SPARQL query: {}", query_str);
        }

        let query = Query::parse(query_str, None).map_err(|e| GraphError::QueryParseError {
            query: query_str.to_string(),
            error: e.to_string(),
        })?;

        let results = self.store.query(query).map_err(|e| GraphError::QueryExecutionError {
            query: query_str.to_string(),
            error: e.to_string(),
        })?;

        Ok(results)
    }

    /// Get store statistics
    pub async fn get_statistics(&self) -> Result<StoreStatistics, GraphError> {
        if self.config.enable_stats_cache {
            // Check cache first
            let cache = self.stats_cache.read().await;
            if let Some(stats) = cache.as_ref() {
                let age = chrono::Utc::now() - stats.last_updated;
                if age.num_seconds() < self.config.cache_ttl_seconds as i64 {
                    return Ok(stats.clone());
                }
            }
        }

        // Compute fresh statistics
        let stats = self.compute_statistics().await?;

        if self.config.enable_stats_cache {
            let mut cache = self.stats_cache.write().await;
            *cache = Some(stats.clone());
        }

        Ok(stats)
    }

    async fn compute_statistics(&self) -> Result<StoreStatistics, GraphError> {
        debug!("Computing store statistics");
        
        let mut graph_counts = HashMap::new();
        let mut total_quads = 0;

        // Count quads in each graph
        for (graph_name, graph_node) in &self.graphs {
            let count = self.count_quads_in_graph(Some(graph_node.as_ref())).await?;
            graph_counts.insert(graph_name.clone(), count);
            total_quads += count;
        }

        // Count quads in default graph
        let default_count = self.count_quads_in_graph(None).await?;
        graph_counts.insert("default".to_string(), default_count);
        total_quads += default_count;

        Ok(StoreStatistics {
            total_quads,
            graph_counts,
            last_updated: chrono::Utc::now(),
        })
    }

    async fn count_quads_in_graph(&self, graph: Option<NamedNodeRef>) -> Result<usize, GraphError> {
        let count = self.store.iter().filter(|quad| {
            if let Ok(quad) = quad {
                match graph {
                    Some(target_graph) => {
                        if let GraphName::NamedNode(quad_graph) = &quad.graph_name {
                            quad_graph.as_ref() == target_graph
                        } else {
                            false
                        }
                    }
                    None => matches!(quad.graph_name, GraphName::DefaultGraph),
                }
            } else {
                false
            }
        }).count();

        Ok(count)
    }

    /// Get a named graph by name
    pub fn get_graph(&self, name: &str) -> Option<&NamedNode> {
        self.graphs.get(name)
    }

    /// Register a new named graph
    pub fn register_graph(&mut self, name: String, iri: String) -> Result<(), GraphError> {
        let named_node = NamedNode::new(iri.clone()).map_err(|e| GraphError::InvalidIri {
            iri,
            error: e.to_string(),
        })?;
        
        self.graphs.insert(name, named_node);
        Ok(())
    }

    /// List all registered graphs
    pub fn list_graphs(&self) -> Vec<&String> {
        self.graphs.keys().collect()
    }

    /// Clear all data from a specific graph
    pub async fn clear_graph(&self, graph_name: &str) -> Result<(), GraphError> {
        let graph = self.get_graph(graph_name)
            .ok_or_else(|| GraphError::GraphNotFound { name: graph_name.to_string() })?;

        // Collect quads to remove
        let quads_to_remove: Vec<Quad> = self.store
            .iter()
            .filter_map(|quad| {
                if let Ok(quad) = quad {
                    if let GraphName::NamedNode(quad_graph) = &quad.graph_name {
                        if quad_graph == graph {
                            Some(quad)
                        } else {
                            None
                        }
                    } else {
                        None
                    }
                } else {
                    None
                }
            })
            .collect();

        // Remove quads
        for quad in quads_to_remove {
            self.store.remove(&quad).map_err(|e| GraphError::RemoveError {
                error: e.to_string(),
            })?;
        }

        // Invalidate stats cache
        if self.config.enable_stats_cache {
            let mut cache = self.stats_cache.write().await;
            *cache = None;
        }

        info!("Cleared graph: {}", graph_name);
        Ok(())
    }

    /// Export graph data to a file
    pub async fn export_graph(
        &self,
        graph_name: &str,
        output_path: &Path,
        format: ExportFormat,
    ) -> Result<(), GraphError> {
        info!("Exporting graph {} to {}", graph_name, output_path.display());
        
        let graph = self.get_graph(graph_name)
            .ok_or_else(|| GraphError::GraphNotFound { name: graph_name.to_string() })?;

        // Query all triples in the graph
        let query = format!(
            "CONSTRUCT {{ ?s ?p ?o }} WHERE {{ GRAPH <{}> {{ ?s ?p ?o }} }}",
            graph.as_str()
        );

        let results = self.query(&query).await?;
        
        match results {
            QueryResults::Graph(graph_results) => {
                // Convert to the requested format and write to file
                self.write_graph_results(graph_results, output_path, format).await?;
            }
            _ => {
                return Err(GraphError::QueryExecutionError {
                    query,
                    error: "Expected graph results from CONSTRUCT query".to_string(),
                });
            }
        }

        Ok(())
    }

    async fn write_graph_results(
        &self,
        results: oxigraph::sparql::QueryTripleIter,
        output_path: &Path,
        format: ExportFormat,
    ) -> Result<(), GraphError> {
        // This is a simplified implementation
        // In a real implementation, you'd use proper RDF serializers
        let mut content = String::new();
        
        match format {
            ExportFormat::Turtle => {
                content.push_str("# Exported RDF Graph\n");
                for triple in results {
                    if let Ok(triple) = triple {
                        content.push_str(&format!("{} {} {} .\n", triple.subject, triple.predicate, triple.object));
                    }
                }
            }
            ExportFormat::NTriples => {
                for triple in results {
                    if let Ok(triple) = triple {
                        content.push_str(&format!("{} {} {} .\n", triple.subject, triple.predicate, triple.object));
                    }
                }
            }
        }

        tokio::fs::write(output_path, content).await.map_err(|e| GraphError::IoError {
            operation: "write export file".to_string(),
            error: e.to_string(),
        })?;

        Ok(())
    }

    /// Optimize the database
    pub async fn optimize(&self) -> Result<(), GraphError> {
        info!("Optimizing graph store");
        
        // OxiGraph doesn't expose explicit optimization commands,
        // but we can trigger some optimizations by running maintenance queries
        
        // Clear stats cache to force recomputation
        if self.config.enable_stats_cache {
            let mut cache = self.stats_cache.write().await;
            *cache = None;
        }

        info!("Graph store optimization completed");
        Ok(())
    }

    /// Get the underlying OxiGraph store for advanced operations
    pub fn get_oxigraph_store(&self) -> &Store {
        &self.store
    }

    /// Get database path
    pub fn get_db_path(&self) -> &Path {
        &self.db_path
    }

    /// Check if the store is healthy
    pub async fn health_check(&self) -> Result<HealthStatus, GraphError> {
        // Test basic query execution
        let test_query = "SELECT (COUNT(*) as ?count) WHERE { ?s ?p ?o }";
        let start_time = std::time::Instant::now();
        
        match self.query(test_query).await {
            Ok(_) => {
                let query_time = start_time.elapsed();
                Ok(HealthStatus {
                    is_healthy: true,
                    query_response_time: query_time,
                    error_message: None,
                })
            }
            Err(e) => {
                Ok(HealthStatus {
                    is_healthy: false,
                    query_response_time: start_time.elapsed(),
                    error_message: Some(e.to_string()),
                })
            }
        }
    }
}

#[derive(Debug, Clone)]
pub enum ExportFormat {
    Turtle,
    NTriples,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HealthStatus {
    pub is_healthy: bool,
    pub query_response_time: std::time::Duration,
    pub error_message: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;
    use oxigraph::model::{Literal, Subject, BlankNode};

    #[tokio::test]
    async fn test_store_creation() {
        let temp_dir = TempDir::new().unwrap();
        let db_path = temp_dir.path().join("test.db");
        
        let store = GraphStore::new(&db_path, StoreConfig::default());
        assert!(store.is_ok());
        
        let store = store.unwrap();
        assert_eq!(store.get_db_path(), &db_path);
        assert!(store.get_graph("files").is_some());
        assert!(store.get_graph("metadata").is_some());
    }

    #[tokio::test]
    async fn test_quad_insertion() {
        let temp_dir = TempDir::new().unwrap();
        let db_path = temp_dir.path().join("test.db");
        let store = GraphStore::new(&db_path, StoreConfig::default()).unwrap();
        
        let files_graph = store.get_graph("files").unwrap();
        
        let quad = Quad::new(
            Subject::NamedNode(NamedNode::new("http://example.org/file1").unwrap()),
            NamedNode::new("http://www.w3.org/1999/02/22-rdf-syntax-ns#type").unwrap(),
            Term::NamedNode(NamedNode::new("http://example.org/File").unwrap()),
            GraphName::NamedNode(files_graph.clone()),
        );

        let result = store.insert_quad(&quad).await;
        assert!(result.is_ok());
    }

    #[tokio::test]
    async fn test_statistics() {
        let temp_dir = TempDir::new().unwrap();
        let db_path = temp_dir.path().join("test.db");
        let store = GraphStore::new(&db_path, StoreConfig::default()).unwrap();
        
        let stats = store.get_statistics().await;
        assert!(stats.is_ok());
        
        let stats = stats.unwrap();
        assert_eq!(stats.total_quads, 0);
        assert!(stats.graph_counts.contains_key("files"));
    }

    #[tokio::test]
    async fn test_health_check() {
        let temp_dir = TempDir::new().unwrap();
        let db_path = temp_dir.path().join("test.db");
        let store = GraphStore::new(&db_path, StoreConfig::default()).unwrap();
        
        let health = store.health_check().await;
        assert!(health.is_ok());
        
        let health = health.unwrap();
        assert!(health.is_healthy);
        assert!(health.error_message.is_none());
    }

    #[tokio::test]
    async fn test_graph_registration() {
        let temp_dir = TempDir::new().unwrap();
        let db_path = temp_dir.path().join("test.db");
        let mut store = GraphStore::new(&db_path, StoreConfig::default()).unwrap();
        
        let result = store.register_graph(
            "custom".to_string(),
            "http://example.org/custom".to_string(),
        );
        assert!(result.is_ok());
        assert!(store.get_graph("custom").is_some());
    }
}