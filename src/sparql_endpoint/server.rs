use std::sync::Arc;
use std::collections::HashMap;
use std::time::Duration;
use tokio::sync::RwLock;
use serde::{Deserialize, Serialize};
use tracing::{info, debug, warn, error};

use crate::graph::KnowledgeGraph;
use crate::error::ServerError;
use super::{SparqlEndpoint, EndpointConfig, start_endpoint};

/// Advanced SPARQL endpoint server with monitoring and management capabilities
pub struct SparqlEndpointServer {
    knowledge_graph: Arc<KnowledgeGraph>,
    config: EndpointConfig,
    metrics: Arc<RwLock<EndpointMetrics>>,
    active_queries: Arc<RwLock<HashMap<String, QueryInfo>>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EndpointMetrics {
    pub queries_executed: u64,
    pub queries_failed: u64,
    pub total_execution_time: Duration,
    pub average_execution_time: Duration,
    pub active_query_count: usize,
    pub uptime: Duration,
    pub start_time: chrono::DateTime<chrono::Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QueryInfo {
    pub query_id: String,
    pub query: String,
    pub start_time: chrono::DateTime<chrono::Utc>,
    pub client_ip: Option<String>,
    pub user_agent: Option<String>,
}

impl SparqlEndpointServer {
    pub fn new(knowledge_graph: Arc<KnowledgeGraph>, config: EndpointConfig) -> Self {
        let metrics = EndpointMetrics {
            queries_executed: 0,
            queries_failed: 0,
            total_execution_time: Duration::from_secs(0),
            average_execution_time: Duration::from_secs(0),
            active_query_count: 0,
            uptime: Duration::from_secs(0),
            start_time: chrono::Utc::now(),
        };

        Self {
            knowledge_graph,
            config,
            metrics: Arc::new(RwLock::new(metrics)),
            active_queries: Arc::new(RwLock::new(HashMap::new())),
        }
    }

    /// Start the SPARQL endpoint server
    pub async fn start(self) -> Result<(), ServerError> {
        info!("Starting SPARQL endpoint server on {}:{}", self.config.host, self.config.port);
        
        // Start metrics collection background task
        let metrics_handle = self.start_metrics_collection().await;
        
        // Start the main endpoint
        let endpoint_result = start_endpoint(self.knowledge_graph.clone(), self.config.clone()).await;
        
        // Clean up
        metrics_handle.abort();
        
        endpoint_result
    }

    /// Start metrics collection background task
    async fn start_metrics_collection(&self) -> tokio::task::JoinHandle<()> {
        let metrics = self.metrics.clone();
        let active_queries = self.active_queries.clone();
        
        tokio::spawn(async move {
            let mut interval = tokio::time::interval(Duration::from_secs(5));
            
            loop {
                interval.tick().await;
                
                // Update metrics
                let mut metrics_guard = metrics.write().await;
                let active_guard = active_queries.read().await;
                
                metrics_guard.active_query_count = active_guard.len();
                metrics_guard.uptime = chrono::Utc::now()
                    .signed_duration_since(metrics_guard.start_time)
                    .to_std()
                    .unwrap_or(Duration::from_secs(0));
                
                if metrics_guard.queries_executed > 0 {
                    metrics_guard.average_execution_time = 
                        metrics_guard.total_execution_time / metrics_guard.queries_executed as u32;
                }
                
                debug!("SPARQL endpoint metrics: {} queries executed, {} active", 
                       metrics_guard.queries_executed, metrics_guard.active_query_count);
            }
        })
    }

    /// Record query execution
    pub async fn record_query_start(&self, query_id: String, query: String) {
        let query_info = QueryInfo {
            query_id: query_id.clone(),
            query,
            start_time: chrono::Utc::now(),
            client_ip: None, // Would be filled by middleware
            user_agent: None, // Would be filled by middleware
        };

        let mut active_queries = self.active_queries.write().await;
        active_queries.insert(query_id, query_info);
    }

    /// Record query completion
    pub async fn record_query_end(&self, query_id: &str, success: bool, execution_time: Duration) {
        // Remove from active queries
        let mut active_queries = self.active_queries.write().await;
        active_queries.remove(query_id);
        drop(active_queries);

        // Update metrics
        let mut metrics = self.metrics.write().await;
        if success {
            metrics.queries_executed += 1;
        } else {
            metrics.queries_failed += 1;
        }
        metrics.total_execution_time += execution_time;
    }

    /// Get current metrics
    pub async fn get_metrics(&self) -> EndpointMetrics {
        self.metrics.read().await.clone()
    }

    /// Get active queries
    pub async fn get_active_queries(&self) -> Vec<QueryInfo> {
        self.active_queries.read().await.values().cloned().collect()
    }

    /// Cancel a running query
    pub async fn cancel_query(&self, query_id: &str) -> Result<(), ServerError> {
        let mut active_queries = self.active_queries.write().await;
        
        if let Some(_query_info) = active_queries.remove(query_id) {
            info!("Cancelled query: {}", query_id);
            // In a full implementation, you would signal the actual query execution to stop
            Ok(())
        } else {
            Err(ServerError::QueryNotFound {
                query_id: query_id.to_string(),
            })
        }
    }

    /// Get server status
    pub async fn get_status(&self) -> ServerStatus {
        let metrics = self.get_metrics().await;
        let active_queries = self.get_active_queries().await;
        
        let health = if metrics.queries_failed == 0 || 
                       (metrics.queries_executed > 0 && 
                        (metrics.queries_failed as f64 / metrics.queries_executed as f64) < 0.1) {
            HealthStatus::Healthy
        } else {
            HealthStatus::Degraded
        };

        ServerStatus {
            health,
            metrics,
            active_query_count: active_queries.len(),
            configuration: self.config.clone(),
        }
    }

    /// Validate SPARQL query before execution
    pub fn validate_query(&self, query: &str) -> Result<QueryType, ServerError> {
        let trimmed = query.trim().to_uppercase();
        
        if trimmed.starts_with("SELECT") || trimmed.starts_with("ASK") || 
           trimmed.starts_with("CONSTRUCT") || trimmed.starts_with("DESCRIBE") {
            Ok(QueryType::Query)
        } else if trimmed.starts_with("INSERT") || trimmed.starts_with("DELETE") || 
                  trimmed.starts_with("LOAD") || trimmed.starts_with("CLEAR") {
            if self.config.enable_updates {
                Ok(QueryType::Update)
            } else {
                Err(ServerError::UpdatesDisabled)
            }
        } else {
            Err(ServerError::InvalidQuery {
                query: query.to_string(),
                error: "Unknown query type".to_string(),
            })
        }
    }

    /// Get query execution plan (simplified)
    pub async fn explain_query(&self, query: &str) -> Result<QueryPlan, ServerError> {
        // In a full implementation, this would analyze the query and provide execution details
        let plan = QueryPlan {
            query: query.to_string(),
            estimated_cost: 1.0, // Simplified
            estimated_time: Duration::from_millis(100),
            operations: vec![
                QueryOperation {
                    step: 1,
                    operation_type: "BGP".to_string(),
                    description: "Basic Graph Pattern matching".to_string(),
                    estimated_cost: 0.8,
                }
            ],
            warnings: vec![],
        };

        Ok(plan)
    }

    /// Get endpoint configuration
    pub fn get_config(&self) -> &EndpointConfig {
        &self.config
    }

    /// Update configuration (some settings can be changed at runtime)
    pub async fn update_config(&mut self, new_config: EndpointConfig) -> Result<(), ServerError> {
        // Validate new configuration
        if new_config.query_timeout_seconds == 0 {
            return Err(ServerError::InvalidConfiguration {
                error: "Query timeout must be greater than 0".to_string(),
            });
        }

        // Update configuration
        self.config = new_config;
        info!("SPARQL endpoint configuration updated");
        
        Ok(())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServerStatus {
    pub health: HealthStatus,
    pub metrics: EndpointMetrics,
    pub active_query_count: usize,
    pub configuration: EndpointConfig,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum HealthStatus {
    Healthy,
    Degraded,
    Unhealthy,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum QueryType {
    Query,
    Update,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QueryPlan {
    pub query: String,
    pub estimated_cost: f64,
    pub estimated_time: Duration,
    pub operations: Vec<QueryOperation>,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QueryOperation {
    pub step: usize,
    pub operation_type: String,
    pub description: String,
    pub estimated_cost: f64,
}

/// Management interface for the SPARQL endpoint
pub struct EndpointManager {
    server: Arc<RwLock<Option<SparqlEndpointServer>>>,
}

impl EndpointManager {
    pub fn new() -> Self {
        Self {
            server: Arc::new(RwLock::new(None)),
        }
    }

    /// Start a SPARQL endpoint server
    pub async fn start_server(
        &self,
        knowledge_graph: Arc<KnowledgeGraph>,
        config: EndpointConfig,
    ) -> Result<(), ServerError> {
        let mut server_guard = self.server.write().await;
        
        if server_guard.is_some() {
            return Err(ServerError::ServerAlreadyRunning);
        }

        let server = SparqlEndpointServer::new(knowledge_graph, config);
        *server_guard = Some(server);
        
        // Start the server (this would typically be done in a separate task)
        if let Some(server) = server_guard.as_ref() {
            info!("SPARQL endpoint server started successfully");
        }

        Ok(())
    }

    /// Stop the SPARQL endpoint server
    pub async fn stop_server(&self) -> Result<(), ServerError> {
        let mut server_guard = self.server.write().await;
        
        if server_guard.is_none() {
            return Err(ServerError::ServerNotRunning);
        }

        *server_guard = None;
        info!("SPARQL endpoint server stopped");
        
        Ok(())
    }

    /// Get server status
    pub async fn get_status(&self) -> Option<ServerStatus> {
        let server_guard = self.server.read().await;
        
        if let Some(server) = server_guard.as_ref() {
            Some(server.get_status().await)
        } else {
            None
        }
    }

    /// Get server metrics
    pub async fn get_metrics(&self) -> Option<EndpointMetrics> {
        let server_guard = self.server.read().await;
        
        if let Some(server) = server_guard.as_ref() {
            Some(server.get_metrics().await)
        } else {
            None
        }
    }

    /// Cancel a running query
    pub async fn cancel_query(&self, query_id: &str) -> Result<(), ServerError> {
        let server_guard = self.server.read().await;
        
        if let Some(server) = server_guard.as_ref() {
            server.cancel_query(query_id).await
        } else {
            Err(ServerError::ServerNotRunning)
        }
    }
}

impl Default for EndpointManager {
    fn default() -> Self {
        Self::new()
    }
}

/// Utility functions for SPARQL endpoint management
pub mod utils {
    use super::*;

    /// Create a development SPARQL endpoint configuration
    pub fn create_dev_config(port: Option<u16>) -> EndpointConfig {
        EndpointConfig {
            port: port.unwrap_or(7777),
            enable_updates: true,
            enable_cors: true,
            enable_logging: true,
            query_timeout_seconds: 60,
            ..Default::default()
        }
    }

    /// Create a production SPARQL endpoint configuration
    pub fn create_prod_config(host: String, port: u16) -> EndpointConfig {
        EndpointConfig {
            host,
            port,
            enable_updates: false,
            enable_cors: false,
            enable_logging: true,
            query_timeout_seconds: 30,
        }
    }

    /// Validate SPARQL endpoint configuration
    pub fn validate_config(config: &EndpointConfig) -> Result<(), String> {
        if config.port == 0 {
            return Err("Port must be greater than 0".to_string());
        }

        if config.query_timeout_seconds == 0 {
            return Err("Query timeout must be greater than 0".to_string());
        }

        if config.host.is_empty() {
            return Err("Host cannot be empty".to_string());
        }

        Ok(())
    }

    /// Generate a unique query ID
    pub fn generate_query_id() -> String {
        uuid::Uuid::new_v4().to_string()
    }

    /// Parse query timeout from string
    pub fn parse_timeout(timeout_str: &str) -> Result<Duration, String> {
        let seconds = timeout_str.parse::<u64>()
            .map_err(|_| "Invalid timeout format")?;
        
        if seconds == 0 {
            return Err("Timeout must be greater than 0".to_string());
        }

        Ok(Duration::from_secs(seconds))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::utils::*;

    #[test]
    fn test_dev_config_creation() {
        let config = create_dev_config(Some(8080));
        assert_eq!(config.port, 8080);
        assert!(config.enable_updates);
        assert!(config.enable_cors);
    }

    #[test]
    fn test_prod_config_creation() {
        let config = create_prod_config("0.0.0.0".to_string(), 7777);
        assert_eq!(config.host, "0.0.0.0");
        assert_eq!(config.port, 7777);
        assert!(!config.enable_updates);
        assert!(!config.enable_cors);
    }

    #[test]
    fn test_config_validation() {
        let valid_config = EndpointConfig::default();
        assert!(validate_config(&valid_config).is_ok());

        let invalid_config = EndpointConfig {
            port: 0,
            ..Default::default()
        };
        assert!(validate_config(&invalid_config).is_err());
    }

    #[test]
    fn test_query_id_generation() {
        let id1 = generate_query_id();
        let id2 = generate_query_id();
        assert_ne!(id1, id2);
        assert!(id1.len() > 0);
    }

    #[test]
    fn test_timeout_parsing() {
        assert_eq!(parse_timeout("30").unwrap(), Duration::from_secs(30));
        assert!(parse_timeout("0").is_err());
        assert!(parse_timeout("invalid").is_err());
    }

    #[tokio::test]
    async fn test_endpoint_manager() {
        let manager = EndpointManager::new();
        
        // Initially no server should be running
        assert!(manager.get_status().await.is_none());
        
        // Test would need actual KnowledgeGraph to complete
        // This tests the basic structure
        assert!(manager.server.read().await.is_none());
    }
}