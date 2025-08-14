use clap::{Parser, Subcommand};
use std::path::PathBuf;

#[derive(Parser)]
#[command(name = "syrinx")]
#[command(about = "A high-performance media knowledge graph system")]
#[command(long_about = "Syrinx extracts metadata from media files and creates semantic relationships using ontologies and reasoning. It provides both SPARQL and GraphQL APIs for querying the knowledge graph.")]
#[command(version)]
pub struct Cli {
    /// Configuration file path
    #[arg(short, long, value_name = "FILE")]
    pub config: Option<PathBuf>,

    /// Enable verbose logging
    #[arg(short, long)]
    pub verbose: bool,

    #[command(subcommand)]
    pub command: Commands,
}

#[derive(Subcommand)]
pub enum Commands {
    /// Scan directory for media files and extract metadata
    #[command(name = "scan")]
    #[command(about = "Recursively scan directories for media files and extract their metadata")]
    #[command(long_about = "Scan the specified directory for supported media files (images, video, audio) and extract their metadata using rexiv2. The metadata is then stored in the knowledge graph with proper ontological mappings.")]
    Scan {
        /// Directory path to scan
        #[arg(value_name = "PATH")]
        path: PathBuf,

        /// Enable recursive scanning of subdirectories
        #[arg(short, long, default_value = "true")]
        recursive: bool,

        /// File types to scan (image, video, audio, all)
        #[arg(short, long, default_value = "all")]
        #[arg(value_parser = ["image", "video", "audio", "all"])]
        types: String,

        /// Number of parallel processing jobs
        #[arg(short, long)]
        jobs: Option<usize>,

        /// Skip files that already exist in the knowledge graph
        #[arg(long)]
        skip_existing: bool,
    },

    /// Execute SPARQL query against the knowledge graph
    #[command(name = "query")]
    #[command(about = "Execute a SPARQL query against the knowledge graph")]
    #[command(long_about = "Execute a SPARQL query against the stored media metadata. Supports SELECT, CONSTRUCT, ASK, and DESCRIBE queries. Results can be formatted as JSON, table, Turtle, or N-Triples.")]
    Query {
        /// SPARQL query string
        #[arg(value_name = "QUERY")]
        query: String,

        /// Output format (json, table, turtle, ntriples)
        #[arg(short, long, default_value = "table")]
        #[arg(value_parser = ["json", "table", "turtle", "ntriples"])]
        format: String,

        /// Limit the number of results
        #[arg(short, long)]
        limit: Option<usize>,

        /// Save results to file
        #[arg(short, long)]
        output: Option<PathBuf>,
    },

    /// Start GraphQL server for API access
    #[command(name = "serve")]
    #[command(about = "Start the GraphQL API server")]
    #[command(long_about = "Start the GraphQL server that provides a rich API for querying the media knowledge graph. The server supports introspection, playground interface, and CORS for web applications.")]
    Serve {
        /// Port to bind the server to
        #[arg(short, long, default_value = "4000")]
        port: u16,

        /// Host address to bind to
        #[arg(long, default_value = "localhost")]
        host: String,

        /// Enable GraphQL playground interface
        #[arg(long, default_value = "true")]
        playground: bool,

        /// Enable CORS headers
        #[arg(long, default_value = "true")]
        cors: bool,

        /// Maximum query complexity allowed
        #[arg(long)]
        max_complexity: Option<usize>,
    },

    /// Start SPARQL endpoint for external reasoners
    #[command(name = "endpoint")]
    #[command(about = "Start the SPARQL endpoint server")]
    #[command(long_about = "Start a standards-compliant SPARQL 1.1 endpoint that external reasoners and applications can connect to. Supports both query and update operations.")]
    Endpoint {
        /// Port to bind the SPARQL endpoint to
        #[arg(short, long, default_value = "7777")]
        port: u16,

        /// Host address to bind to
        #[arg(long, default_value = "localhost")]
        host: String,

        /// Enable SPARQL update operations (INSERT/DELETE)
        #[arg(short, long)]
        updates: bool,

        /// Query timeout in seconds
        #[arg(long, default_value = "30")]
        timeout: u64,

        /// Enable request logging
        #[arg(long, default_value = "true")]
        logging: bool,
    },

    /// Show system status and statistics
    #[command(name = "status")]
    #[command(about = "Display system status and knowledge graph statistics")]
    #[command(long_about = "Show detailed information about the Syrinx system including database statistics, file counts, ontology information, and system health metrics.")]
    Status {
        /// Show detailed statistics
        #[arg(short, long)]
        detailed: bool,

        /// Output format (table, json)
        #[arg(short, long, default_value = "table")]
        #[arg(value_parser = ["table", "json"])]
        format: String,
    },
}

impl Cli {
    /// Parse command line arguments
    pub fn parse_args() -> Self {
        Self::parse()
    }

    /// Get the configuration file path, with fallback to default locations
    pub fn get_config_path(&self) -> Option<PathBuf> {
        self.config.clone().or_else(|| {
            // Try default locations
            let home = std::env::var("HOME").ok()?;
            let default_path = PathBuf::from(home).join(".syrinx").join("config.toml");
            if default_path.exists() {
                Some(default_path)
            } else {
                None
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_cli_parsing() {
        // Test scan command
        let cli = Cli::try_parse_from(&["syrinx", "scan", "/path/to/media"]).unwrap();
        match cli.command {
            Commands::Scan { path, .. } => {
                assert_eq!(path, PathBuf::from("/path/to/media"));
            }
            _ => panic!("Expected scan command"),
        }

        // Test query command
        let cli = Cli::try_parse_from(&["syrinx", "query", "SELECT * WHERE { ?s ?p ?o }"]).unwrap();
        match cli.command {
            Commands::Query { query, .. } => {
                assert_eq!(query, "SELECT * WHERE { ?s ?p ?o }");
            }
            _ => panic!("Expected query command"),
        }
    }

    #[test]
    fn test_default_values() {
        let cli = Cli::try_parse_from(&["syrinx", "serve"]).unwrap();
        match cli.command {
            Commands::Serve { port, host, playground, .. } => {
                assert_eq!(port, 4000);
                assert_eq!(host, "localhost");
                assert!(playground);
            }
            _ => panic!("Expected serve command"),
        }
    }
}