use std::sync::Arc;
use tracing::{info};

use crate::config::Config;
use crate::error::SyrinxError;
use crate::ontology::OntologyManager;
use crate::graph::KnowledgeGraph;
use super::utils::{execute_with_timing, print_summary, format_file_size};

/// Execute the status command
pub async fn execute(config: &Config) -> Result<(), SyrinxError> {
    let result = execute_with_timing("status", || async {
        show_system_status(config).await
    }).await;

    print_summary(&result);
    
    if result.metadata.success {
        Ok(result.output)
    } else {
        Err(result.metadata.error_message.unwrap().into())
    }
}

async fn show_system_status(config: &Config) -> Result<(), SyrinxError> {
    info!("Gathering system status information");
    
    println!("Syrinx System Status");
    println!("===================");
    println!();
    
    // Configuration status
    println!("Configuration:");
    println!("  Database path: {}", config.get_database_path().display());
    println!("  Ontology directory: {}", config.ontology.directory.display());
    println!("  SPARQL endpoint port: {}", config.get_sparql_port());
    println!("  GraphQL server port: {}", config.get_graphql_port());
    println!("  Log level: {}", config.get_log_level());
    println!();
    
    // Database status
    let db_path = config.get_database_path();
    if db_path.exists() {
        let db_size = std::fs::metadata(&db_path)?.len();
        println!("Database:");
        println!("  Status: Available");
        println!("  Size: {}", format_file_size(db_size));
        println!("  Path: {}", db_path.display());
        
        // Try to connect to knowledge graph for detailed stats
        if let Ok(ontology_manager) = OntologyManager::new(&config.ontology.directory) {
            let ontology_manager = Arc::new(ontology_manager);
            
            if let Ok(knowledge_graph) = KnowledgeGraph::new(&db_path, ontology_manager.clone()) {
                let graph_stats = knowledge_graph.get_statistics()?;
                println!("  Total files: {}", graph_stats.file_count);
                println!("  Total triples: {}", graph_stats.total_triples);
                println!("  Files graph triples: {}", graph_stats.files_triples);
                println!("  Metadata graph triples: {}", graph_stats.metadata_triples);
                println!("  System graph triples: {}", graph_stats.system_triples);
                
                // Ontology status
                let ontology_stats = ontology_manager.ontology_statistics();
                println!();
                println!("Ontologies:");
                println!("  Loaded ontologies: {}", ontology_stats.ontology_count);
                println!("  Total ontology triples: {}", ontology_stats.total_triples);
                println!("  Property mappings: {}", ontology_stats.property_mappings);
                
                for (ontology_name, triple_count) in &ontology_stats.individual_ontology_triples {
                    println!("    {}: {} triples", ontology_name, triple_count);
                }
            } else {
                println!("  Status: Error connecting to database");
            }
        } else {
            println!("  Ontologies: Error loading ontology manager");
        }
    } else {
        println!("Database:");
        println!("  Status: Not initialized");
        println!("  Path: {}", db_path.display());
    }
    println!();
    
    // Ontology directory status
    if config.ontology.directory.exists() {
        println!("Ontology Directory:");
        println!("  Status: Available");
        println!("  Path: {}", config.ontology.directory.display());
        
        // Count ontology files
        let mut ontology_files = 0;
        if let Ok(entries) = std::fs::read_dir(&config.ontology.directory) {
            for entry in entries {
                if let Ok(entry) = entry {
                    let path = entry.path();
                    if let Some(extension) = path.extension() {
                        if extension == "owl" || extension == "ttl" || extension == "rdf" {
                            ontology_files += 1;
                        }
                    }
                }
            }
        }
        println!("  Ontology files found: {}", ontology_files);
    } else {
        println!("Ontology Directory:");
        println!("  Status: Not found");
        println!("  Path: {}", config.ontology.directory.display());
    }
    println!();
    
    // Scanner configuration
    println!("Scanner Configuration:");
    println!("  Parallel jobs: {}", config.scanner.parallel_jobs);
    println!("  Supported extensions: {}", config.scanner.supported_extensions.len());
    println!("  Metadata caching: {}", config.scanner.cache_metadata);
    println!("  Hash computation: {}", config.scanner.compute_hashes);
    if let Some(max_size) = config.scanner.max_file_size_mb {
        println!("  Max file size: {} MB", max_size);
    }
    println!();
    
    // System information
    println!("System Information:");
    println!("  Available CPU cores: {}", num_cpus::get());
    if let Ok(current_dir) = std::env::current_dir() {
        println!("  Working directory: {}", current_dir.display());
    }
    
    // Runtime information
    println!("  Rust version: {}", env!("RUSTC_VERSION"));
    println!("  Build timestamp: {}", env!("BUILD_TIMESTAMP"));
    
    Ok(())
}