use std::sync::Arc;
use tracing::{info};

use crate::config::Config;
use crate::error::SyrinxError;
use crate::ontology::OntologyManager;
use crate::graph::KnowledgeGraph;
use crate::query::{QueryEngine, QueryConfig};
use crate::server::{start_server, ServerConfig};
use super::utils::{execute_with_timing, print_summary};

/// Execute the serve command (start GraphQL server)
pub async fn execute(
    port: u16,
    host: String,
    playground: bool,
    config: &Config,
) -> Result<(), SyrinxError> {
    let result = execute_with_timing("serve", || async {
        start_graphql_server(port, host, playground, config).await
    }).await;

    print_summary(&result);
    
    if result.metadata.success {
        Ok(result.output)
    } else {
        Err(result.metadata.error_message.unwrap().into())
    }
}

async fn start_graphql_server(
    port: u16,
    host: String,
    playground: bool,
    config: &Config,
) -> Result<(), SyrinxError> {
    info!("Starting GraphQL server on {}:{}", host, port);
    
    // Initialize components
    let ontology_manager = Arc::new(OntologyManager::new(&config.ontology.directory)?);
    let knowledge_graph = Arc::new(KnowledgeGraph::new(
        &config.get_database_path(),
        ontology_manager.clone(),
    )?);
    
    let query_config = QueryConfig {
        default_limit: Some(1000),
        max_query_complexity: config.graphql_server.max_query_complexity,
        timeout_seconds: 30,
        enable_query_optimization: true,
    };
    
    let query_engine = Arc::new(QueryEngine::new(knowledge_graph.clone(), query_config));
    
    // Configure server
    let server_config = ServerConfig {
        host,
        port,
        enable_playground: playground,
        enable_cors: config.graphql_server.cors_enabled,
        enable_introspection: config.graphql_server.introspection_enabled,
        max_query_complexity: Some(config.graphql_server.max_query_complexity),
        max_query_depth: Some(config.graphql_server.max_query_depth),
        enable_query_tracing: false,
    };
    
    // Start server
    start_server(knowledge_graph, query_engine, server_config).await?;
    
    Ok(())
}