use std::sync::Arc;
use tracing::{info};

use crate::config::Config;
use crate::error::SyrinxError;
use crate::ontology::OntologyManager;
use crate::graph::KnowledgeGraph;
use crate::sparql_endpoint::{start_endpoint, EndpointConfig};
use super::utils::{execute_with_timing, print_summary};

/// Execute the endpoint command (start SPARQL endpoint)
pub async fn execute(
    port: u16,
    host: String,
    updates: bool,
    config: &Config,
) -> Result<(), SyrinxError> {
    let result = execute_with_timing("endpoint", || async {
        start_sparql_endpoint(port, host, updates, config).await
    }).await;

    print_summary(&result);
    
    if result.metadata.success {
        Ok(result.output)
    } else {
        Err(result.metadata.error_message.unwrap().into())
    }
}

async fn start_sparql_endpoint(
    port: u16,
    host: String,
    updates: bool,
    config: &Config,
) -> Result<(), SyrinxError> {
    info!("Starting SPARQL endpoint on {}:{}", host, port);
    
    // Initialize components
    let ontology_manager = Arc::new(OntologyManager::new(&config.ontology.directory)?);
    let knowledge_graph = Arc::new(KnowledgeGraph::new(
        &config.get_database_path(),
        ontology_manager.clone(),
    )?);
    
    // Configure endpoint
    let endpoint_config = EndpointConfig {
        host,
        port,
        enable_updates: updates,
        enable_cors: config.sparql_endpoint.enable_cors,
        query_timeout_seconds: config.sparql_endpoint.query_timeout_seconds,
        enable_logging: config.sparql_endpoint.enable_logging,
    };
    
    // Start endpoint
    start_endpoint(knowledge_graph, endpoint_config).await?;
    
    Ok(())
}