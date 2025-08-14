pub mod store;

use std::path::{Path, PathBuf};
use std::sync::Arc;
use oxigraph::store::{Store, StorageError};
use oxigraph::model::{NamedNode, NamedNodeRef, Quad, Subject, Term, GraphName};
use oxigraph::sparql::{Query, QueryResults, QuerySolution, EvaluationError};
use serde::{Deserialize, Serialize};
use tracing::{info, debug, error, warn};

use crate::scanner::MediaFile;
use crate::metadata::MediaMetadata;
use crate::ontology::{OntologyManager, MetadataMapper};
use crate::error::GraphError;

pub use store::GraphStore;

/// Main knowledge graph interface for Syrinx
pub struct KnowledgeGraph {
    store: Store,
    files_graph: NamedNode,
    metadata_graph: NamedNode,
    system_unified_graph: NamedNode,
    ontology_manager: Arc<OntologyManager>,
    metadata_mapper: MetadataMapper,
}

impl KnowledgeGraph {
    /// Create a new knowledge graph with the specified database path
    pub fn new<P: AsRef<Path>>(
        db_path: P,
        ontology_manager: Arc<OntologyManager>,
    ) -> Result<Self, GraphError> {
        info!("Initializing knowledge graph at: {}", db_path.as_ref().display());
        
        let store = Store::open(db_path.as_ref()).map_err(|e| GraphError::DatabaseError {
            operation: "open".to_string(),
            error: e.to_string(),
        })?;

        // Define named graphs
        let files_graph = NamedNode::new("http://syrinx.ai/graphs/files")
            .map_err(|e| GraphError::InvalidIri { iri: "files graph".to_string(), error: e.to_string() })?;
        let metadata_graph = NamedNode::new("http://syrinx.ai/graphs/metadata")
            .map_err(|e| GraphError::InvalidIri { iri: "metadata graph".to_string(), error: e.to_string() })?;
        let system_unified_graph = NamedNode::new("http://syrinx.ai/graphs/system_unified")
            .map_err(|e| GraphError::InvalidIri { iri: "system unified graph".to_string(), error: e.to_string() })?;

        let metadata_mapper = MetadataMapper::new(ontology_manager.clone());

        let mut kg = Self {
            store,
            files_graph,
            metadata_graph,
            system_unified_graph,
            ontology_manager,
            metadata_mapper,
        };

        // Initialize graphs with ontology data
        kg.initialize_system_graph()?;
        
        info!("Knowledge graph initialized successfully");
        Ok(kg)
    }

    /// Initialize the system unified graph with ontology triples
    fn initialize_system_graph(&mut self) -> Result<(), GraphError> {
        info!("Initializing system unified graph with ontology data");
        
        let unified_ontology = self.ontology_manager.get_unified_graph();
        let mut quad_count = 0;

        for triple_result in unified_ontology.triples() {
            match triple_result {
                Ok(triple) => {
                    // Convert sophia triple to oxigraph quad
                    if let Ok(quad) = self.convert_triple_to_quad(&triple, &self.system_unified_graph) {
                        if let Err(e) = self.store.insert(&quad) {
                            warn!("Failed to insert ontology triple: {}", e);
                        } else {
                            quad_count += 1;
                        }
                    }
                }
                Err(e) => {
                    warn!("Error reading ontology triple: {:?}", e);
                }
            }
        }

        info!("Inserted {} ontology triples into system unified graph", quad_count);
        Ok(())
    }

    /// Add a media file and its metadata to the knowledge graph
    pub async fn add_media_file(
        &self,
        file: &MediaFile,
        metadata: &MediaMetadata,
    ) -> Result<(), GraphError> {
        debug!("Adding media file to knowledge graph: {}", file.path.display());
        
        // Add file information to files graph
        self.add_file_info(file).await?;
        
        // Add metadata to metadata graph
        self.add_metadata_info(metadata).await?;
        
        debug!("Successfully added media file: {}", file.path.display());
        Ok(())
    }

    async fn add_file_info(&self, file: &MediaFile) -> Result<(), GraphError> {
        let file_uri = self.create_file_uri(&file.path)?;
        
        // File type information
        let type_triple = self.create_quad(
            &file_uri,
            "http://www.w3.org/1999/02/22-rdf-syntax-ns#type",
            "http://www.semanticdesktop.org/ontologies/2007/03/22/nfo#FileDataObject",
            &self.files_graph,
        )?;
        self.store.insert(&type_triple).map_err(|e| GraphError::InsertError {
            error: e.to_string(),
        })?;

        // File path
        let path_triple = self.create_quad(
            &file_uri,
            "http://www.semanticdesktop.org/ontologies/2007/03/22/nfo#fileName",
            &format!("\"{}\"", file.path.to_string_lossy()),
            &self.files_graph,
        )?;
        self.store.insert(&path_triple).map_err(|e| GraphError::InsertError {
            error: e.to_string(),
        })?;

        // File size
        let size_triple = self.create_quad(
            &file_uri,
            "http://www.semanticdesktop.org/ontologies/2007/03/22/nfo#fileSize",
            &format!("\"{}\"^^<http://www.w3.org/2001/XMLSchema#long>", file.size),
            &self.files_graph,
        )?;
        self.store.insert(&size_triple).map_err(|e| GraphError::InsertError {
            error: e.to_string(),
        })?;

        // Media type
        let media_type_triple = self.create_quad(
            &file_uri,
            "http://syrinx.ai/ontology#mediaType",
            &format!("\"{}\"", file.media_type.description()),
            &self.files_graph,
        )?;
        self.store.insert(&media_type_triple).map_err(|e| GraphError::InsertError {
            error: e.to_string(),
        })?;

        Ok(())
    }

    async fn add_metadata_info(&self, metadata: &MediaMetadata) -> Result<(), GraphError> {
        let file_uri = self.create_file_uri(&metadata.file_path)?;
        
        // Convert metadata to RDF triples
        let triples = self.metadata_mapper.map_metadata_to_triples(metadata)
            .map_err(|e| GraphError::MappingError {
                error: e.to_string(),
            })?;

        for (subject, predicate, object) in triples {
            let quad = self.create_quad(
                &subject,
                &predicate,
                &object,
                &self.metadata_graph,
            )?;
            
            self.store.insert(&quad).map_err(|e| GraphError::InsertError {
                error: e.to_string(),
            })?;
        }

        Ok(())
    }

    /// Execute a SPARQL query against the knowledge graph
    pub fn execute_sparql(&self, query_str: &str) -> Result<QueryResults, GraphError> {
        debug!("Executing SPARQL query: {}", query_str);
        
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

    /// Get the total number of files in the knowledge graph
    pub fn get_file_count(&self) -> Result<usize, GraphError> {
        let query = r#"
            SELECT (COUNT(?file) as ?count)
            WHERE {
                GRAPH <http://syrinx.ai/graphs/files> {
                    ?file a <http://www.semanticdesktop.org/ontologies/2007/03/22/nfo#FileDataObject> .
                }
            }
        "#;

        let results = self.execute_sparql(query)?;
        
        if let QueryResults::Solutions(mut solutions) = results {
            if let Some(solution) = solutions.next() {
                if let Ok(solution) = solution {
                    if let Some(count_term) = solution.get("count") {
                        if let Term::Literal(literal) = count_term {
                            if let Ok(count) = literal.value().parse::<usize>() {
                                return Ok(count);
                            }
                        }
                    }
                }
            }
        }

        Ok(0)
    }

    /// Get statistics about the knowledge graph
    pub fn get_statistics(&self) -> Result<GraphStatistics, GraphError> {
        let total_triples = self.count_triples_in_graph(None)?;
        let files_triples = self.count_triples_in_graph(Some(&self.files_graph))?;
        let metadata_triples = self.count_triples_in_graph(Some(&self.metadata_graph))?;
        let system_triples = self.count_triples_in_graph(Some(&self.system_unified_graph))?;
        let file_count = self.get_file_count()?;

        Ok(GraphStatistics {
            total_triples,
            files_triples,
            metadata_triples,
            system_triples,
            file_count,
        })
    }

    fn count_triples_in_graph(&self, graph: Option<&NamedNode>) -> Result<usize, GraphError> {
        let graph_ref = graph.map(|g| g.as_ref());
        let count = self.store.iter().filter(|quad| {
            if let Ok(quad) = quad {
                match graph_ref {
                    Some(target_graph) => {
                        if let GraphName::NamedNode(quad_graph) = &quad.graph_name {
                            quad_graph == target_graph
                        } else {
                            false
                        }
                    }
                    None => true,
                }
            } else {
                false
            }
        }).count();

        Ok(count)
    }

    /// Helper methods
    fn create_file_uri(&self, path: &Path) -> Result<String, GraphError> {
        Ok(format!("file://{}", path.to_string_lossy()))
    }

    fn create_quad(
        &self,
        subject: &str,
        predicate: &str,
        object: &str,
        graph: &NamedNode,
    ) -> Result<Quad, GraphError> {
        let s = if subject.starts_with("http://") || subject.starts_with("file://") {
            Subject::NamedNode(NamedNode::new(subject).map_err(|e| GraphError::InvalidIri {
                iri: subject.to_string(),
                error: e.to_string(),
            })?)
        } else {
            return Err(GraphError::InvalidIri {
                iri: subject.to_string(),
                error: "Subject must be a valid IRI".to_string(),
            });
        };

        let p = NamedNode::new(predicate).map_err(|e| GraphError::InvalidIri {
            iri: predicate.to_string(),
            error: e.to_string(),
        })?;

        let o = if object.starts_with("http://") || object.starts_with("file://") {
            Term::NamedNode(NamedNode::new(object).map_err(|e| GraphError::InvalidIri {
                iri: object.to_string(),
                error: e.to_string(),
            })?)
        } else {
            // Assume it's a literal
            Term::Literal(oxigraph::model::Literal::new_simple_literal(object.trim_matches('"')))
        };

        Ok(Quad::new(s, p, o, GraphName::NamedNode(graph.clone())))
    }

    fn convert_triple_to_quad(
        &self,
        triple: &sophia::api::triple::stream::TripleStreamingMode::Triple,
        graph: &NamedNode,
    ) -> Result<Quad, GraphError> {
        // This is a simplified conversion - in a real implementation,
        // we'd need proper conversion between sophia and oxigraph types
        let subject_iri = format!("{}", triple.s);
        let predicate_iri = format!("{}", triple.p);
        let object_str = format!("{}", triple.o);

        self.create_quad(&subject_iri, &predicate_iri, &object_str, graph)
    }

    /// Get the underlying store for advanced operations
    pub fn get_store(&self) -> &Store {
        &self.store
    }

    /// Get graph IRIs
    pub fn get_files_graph(&self) -> &NamedNode {
        &self.files_graph
    }

    pub fn get_metadata_graph(&self) -> &NamedNode {
        &self.metadata_graph
    }

    pub fn get_system_unified_graph(&self) -> &NamedNode {
        &self.system_unified_graph
    }
}

#[derive(Debug, Serialize, Deserialize)]
pub struct GraphStatistics {
    pub total_triples: usize,
    pub files_triples: usize,
    pub metadata_triples: usize,
    pub system_triples: usize,
    pub file_count: usize,
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;
    use std::time::SystemTime;
    use crate::media_types::MediaType;

    fn create_test_ontology_manager() -> Arc<OntologyManager> {
        let temp_dir = TempDir::new().unwrap();
        Arc::new(OntologyManager::new(temp_dir.path()).unwrap())
    }

    fn create_test_media_file() -> MediaFile {
        MediaFile {
            path: PathBuf::from("/test/image.jpg"),
            media_type: MediaType::from_extension("jpg"),
            size: 1024,
            modified: SystemTime::now(),
            hash: Some("abcdef123456".to_string()),
            scan_time: SystemTime::now(),
        }
    }

    fn create_test_metadata() -> MediaMetadata {
        let mut metadata = MediaMetadata::new(PathBuf::from("/test/image.jpg"));
        metadata.exif_data.insert("Make".to_string(), "Canon".to_string());
        metadata.exif_data.insert("Model".to_string(), "EOS R5".to_string());
        metadata.extraction_success = true;
        metadata
    }

    #[tokio::test]
    async fn test_knowledge_graph_creation() {
        let temp_dir = TempDir::new().unwrap();
        let db_path = temp_dir.path().join("test.db");
        let ontology_manager = create_test_ontology_manager();
        
        let kg = KnowledgeGraph::new(&db_path, ontology_manager);
        assert!(kg.is_ok());
    }

    #[tokio::test]
    async fn test_add_media_file() {
        let temp_dir = TempDir::new().unwrap();
        let db_path = temp_dir.path().join("test.db");
        let ontology_manager = create_test_ontology_manager();
        
        let kg = KnowledgeGraph::new(&db_path, ontology_manager).unwrap();
        let file = create_test_media_file();
        let metadata = create_test_metadata();
        
        let result = kg.add_media_file(&file, &metadata).await;
        assert!(result.is_ok());
    }

    #[test]
    fn test_sparql_query_parsing() {
        let temp_dir = TempDir::new().unwrap();
        let db_path = temp_dir.path().join("test.db");
        let ontology_manager = create_test_ontology_manager();
        
        let kg = KnowledgeGraph::new(&db_path, ontology_manager).unwrap();
        
        let query = "SELECT ?s ?p ?o WHERE { ?s ?p ?o } LIMIT 10";
        let result = kg.execute_sparql(query);
        assert!(result.is_ok());
    }

    #[test]
    fn test_file_uri_creation() {
        let temp_dir = TempDir::new().unwrap();
        let db_path = temp_dir.path().join("test.db");
        let ontology_manager = create_test_ontology_manager();
        
        let kg = KnowledgeGraph::new(&db_path, ontology_manager).unwrap();
        let path = Path::new("/test/image.jpg");
        let uri = kg.create_file_uri(path).unwrap();
        
        assert_eq!(uri, "file:///test/image.jpg");
    }
}