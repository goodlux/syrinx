use std::sync::Arc;
use tracing::{info};

use crate::config::Config;
use crate::error::SyrinxError;
use crate::ontology::OntologyManager;
use crate::graph::KnowledgeGraph;
use crate::query::{QueryEngine, QueryConfig, QueryFormat};
use super::utils::{execute_with_timing, print_summary};

/// Execute the query command
pub async fn execute(
    query: String,
    format: String,
    config: &Config,
) -> Result<(), SyrinxError> {
    let result = execute_with_timing("query", || async {
        perform_query(query, format, config).await
    }).await;

    print_summary(&result);
    
    if result.metadata.success {
        Ok(result.output)
    } else {
        Err(result.metadata.error_message.unwrap().into())
    }
}

async fn perform_query(
    query: String,
    format: String,
    config: &Config,
) -> Result<(), SyrinxError> {
    info!("Executing SPARQL query");
    
    // Initialize components
    let ontology_manager = Arc::new(OntologyManager::new(&config.ontology.directory)?);
    let knowledge_graph = Arc::new(KnowledgeGraph::new(
        &config.get_database_path(),
        ontology_manager.clone(),
    )?);
    
    let query_config = QueryConfig {
        default_limit: Some(1000),
        max_query_complexity: config.sparql_endpoint.max_query_complexity,
        timeout_seconds: config.sparql_endpoint.query_timeout_seconds,
        enable_query_optimization: true,
    };
    
    let query_engine = Arc::new(QueryEngine::new(knowledge_graph, query_config));
    
    // Parse format
    let output_format = QueryFormat::from_string(&format)?;
    
    // Execute query
    let result = query_engine.execute_query(&query, output_format, None).await?;
    
    // Print results
    println!("Query executed successfully:");
    println!("Execution time: {:.2}ms", result.execution_time.as_millis());
    println!("Result count: {}", result.result_count);
    println!();
    println!("{}", result.data);
    
    Ok(())
}