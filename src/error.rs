use thiserror::Error;

/// Main error type for Syrinx application
#[derive(Error, Debug)]
pub enum SyrinxError {
    #[error("Scanner error: {0}")]
    Scanner(#[from] ScanError),
    
    #[error("Metadata extraction error: {0}")]
    Metadata(#[from] MetadataError),
    
    #[error("Ontology error: {0}")]
    Ontology(#[from] OntologyError),
    
    #[error("Knowledge graph error: {0}")]
    Graph(#[from] GraphError),
    
    #[error("Query error: {0}")]
    Query(#[from] QueryError),
    
    #[error("Server error: {0}")]
    Server(#[from] ServerError),
    
    #[error("Configuration error: {0}")]
    Config(#[from] config::ConfigError),
    
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
    
    #[error("Database error: {0}")]
    Database(String),
    
    #[error("Initialization error: {0}")]
    Initialization(String),
}

/// File system scanning errors
#[derive(Error, Debug)]
pub enum ScanError {
    #[error("Invalid directory path: {path}")]
    InvalidPath { path: String },
    
    #[error("Permission denied: {path}")]
    PermissionDenied { path: String },
    
    #[error("Unsupported file type: {extension}")]
    UnsupportedFileType { extension: String },
    
    #[error("File access error for {path}: {error}")]
    FileAccess { path: String, error: String },
    
    #[error("Directory traversal error: {error}")]
    DirectoryTraversal { error: String },
    
    #[error("File size error: file too large {size} bytes")]
    FileTooLarge { size: u64 },
    
    #[error("Hash computation error: {error}")]
    HashComputationError { error: String },
}

/// Metadata extraction errors
#[derive(Error, Debug)]
pub enum MetadataError {
    #[error("Failed to initialize metadata library: {error}")]
    InitializationFailed { error: String },
    
    #[error("Extraction failed for {path}: {error}")]
    ExtractionFailed { path: String, error: String },
    
    #[error("Unsupported format: {format}")]
    UnsupportedFormat { format: String },
    
    #[error("Corrupted metadata in {path}: {error}")]
    CorruptedMetadata { path: String, error: String },
    
    #[error("Cache error: {error}")]
    CacheError { error: String },
    
    #[error("Timeout during extraction of {path}")]
    ExtractionTimeout { path: String },
    
    #[error("Invalid metadata value: {value}")]
    InvalidValue { value: String },
}

/// Ontology loading and processing errors
#[derive(Error, Debug)]
pub enum OntologyError {
    #[error("Ontology directory not found: {path}")]
    DirectoryNotFound { path: String },
    
    #[error("Failed to load ontology from {path}: {error}")]
    LoadError { path: String, error: String },
    
    #[error("Parse error in {path}: {error}")]
    ParseError { path: String, error: String },
    
    #[error("Unsupported ontology format: {format}")]
    UnsupportedFormat { format: String },
    
    #[error("Validation error in ontology {ontology}: {error}")]
    ValidationError { ontology: String, error: String },
    
    #[error("Ontology merge conflict: {error}")]
    MergeConflict { error: String },
    
    #[error("Remote fetch disabled")]
    RemoteFetchDisabled,
    
    #[error("Remote fetch failed for {url}: {error}")]
    RemoteFetchError { url: String, error: String },
    
    #[error("Mapping error: {error}")]
    MappingError { error: String },
}

/// Knowledge graph and RDF store errors
#[derive(Error, Debug)]
pub enum GraphError {
    #[error("Database operation failed ({operation}): {error}")]
    DatabaseError { operation: String, error: String },
    
    #[error("Invalid IRI: {iri} - {error}")]
    InvalidIri { iri: String, error: String },
    
    #[error("Failed to insert data: {error}")]
    InsertError { error: String },
    
    #[error("Failed to remove data: {error}")]
    RemoveError { error: String },
    
    #[error("Query parse error: {query} - {error}")]
    QueryParseError { query: String, error: String },
    
    #[error("Query execution error: {query} - {error}")]
    QueryExecutionError { query: String, error: String },
    
    #[error("Graph not found: {name}")]
    GraphNotFound { name: String },
    
    #[error("Triple conversion error: {error}")]
    TripleConversionError { error: String },
    
    #[error("Mapping error: {error}")]
    MappingError { error: String },
    
    #[error("IO error during {operation}: {error}")]
    IoError { operation: String, error: String },
    
    #[error("Serialization error: {error}")]
    SerializationError { error: String },
}

/// SPARQL query processing errors
#[derive(Error, Debug)]
pub enum QueryError {
    #[error("Invalid query syntax: {query} - {error}")]
    InvalidSyntax { query: String, error: String },
    
    #[error("Query execution failed: {query} - {error}")]
    ExecutionError { query: String, error: String },
    
    #[error("Query complexity exceeded: {query} (score: {score}, max: {max_allowed})")]
    ComplexityExceeded { query: String, score: usize, max_allowed: usize },
    
    #[error("Query timeout: {query}")]
    Timeout { query: String },
    
    #[error("Unsupported result format: {format}")]
    UnsupportedFormat { format: String },
    
    #[error("Result serialization error: {error}")]
    SerializationError { error: String },
    
    #[error("Result parsing error: {error}")]
    ParseError { error: String },
    
    #[error("Variable not found in result: {variable}")]
    VariableNotFound { variable: String },
}

/// Server and network errors
#[derive(Error, Debug)]
pub enum ServerError {
    #[error("Failed to bind to address {address}: {error}")]
    BindError { address: String, error: String },
    
    #[error("Invalid address format: {address} - {error}")]
    InvalidAddress { address: String, error: String },
    
    #[error("Server runtime error: {error}")]
    RuntimeError { error: String },
    
    #[error("Request processing error: {error}")]
    RequestError { error: String },
    
    #[error("Authentication failed: {error}")]
    AuthenticationError { error: String },
    
    #[error("Authorization denied: {resource}")]
    AuthorizationError { resource: String },
    
    #[error("Rate limit exceeded for {client}")]
    RateLimitExceeded { client: String },
    
    #[error("Invalid request format: {error}")]
    InvalidRequest { error: String },
    
    #[error("Resource not found: {resource}")]
    ResourceNotFound { resource: String },
    
    #[error("Query not found: {query_id}")]
    QueryNotFound { query_id: String },
    
    #[error("Server already running")]
    ServerAlreadyRunning,
    
    #[error("Server not running")]
    ServerNotRunning,
    
    #[error("Updates are disabled")]
    UpdatesDisabled,
    
    #[error("Invalid configuration: {error}")]
    InvalidConfiguration { error: String },
    
    #[error("Invalid query: {query} - {error}")]
    InvalidQuery { query: String, error: String },
    
    #[error("CORS error: {error}")]
    CorsError { error: String },
    
    #[error("WebSocket error: {error}")]
    WebSocketError { error: String },
}

/// Configuration and setup errors
#[derive(Error, Debug)]
pub enum ConfigError {
    #[error("Configuration file not found: {path}")]
    FileNotFound { path: String },
    
    #[error("Invalid configuration format: {error}")]
    InvalidFormat { error: String },
    
    #[error("Missing required configuration: {key}")]
    MissingRequired { key: String },
    
    #[error("Invalid configuration value for {key}: {value}")]
    InvalidValue { key: String, value: String },
    
    #[error("Configuration validation error: {error}")]
    ValidationError { error: String },
    
    #[error("Environment variable error: {variable} - {error}")]
    EnvironmentError { variable: String, error: String },
    
    #[error("Default configuration error: {error}")]
    DefaultError { error: String },
}

/// Command execution errors
#[derive(Error, Debug)]
pub enum CommandError {
    #[error("Command not found: {command}")]
    NotFound { command: String },
    
    #[error("Command execution failed: {command} - {error}")]
    ExecutionFailed { command: String, error: String },
    
    #[error("Invalid arguments for command {command}: {error}")]
    InvalidArguments { command: String, error: String },
    
    #[error("Permission denied for command: {command}")]
    PermissionDenied { command: String },
    
    #[error("Command timeout: {command}")]
    Timeout { command: String },
    
    #[error("Dependency missing for command {command}: {dependency}")]
    DependencyMissing { command: String, dependency: String },
}

/// Result type aliases for convenience
pub type SyrinxResult<T> = Result<T, SyrinxError>;
pub type ScanResult<T> = Result<T, ScanError>;
pub type MetadataResult<T> = Result<T, MetadataError>;
pub type OntologyResult<T> = Result<T, OntologyError>;
pub type GraphResult<T> = Result<T, GraphError>;
pub type QueryResult<T> = Result<T, QueryError>;
pub type ServerResult<T> = Result<T, ServerError>;
pub type ConfigResult<T> = Result<T, ConfigError>;
pub type CommandResult<T> = Result<T, CommandError>;

/// Helper functions for error handling
pub mod helpers {
    use super::*;
    use tracing::error;

    /// Log an error and return it
    pub fn log_error<E: std::fmt::Display>(error: E) -> E {
        error!("Error occurred: {}", error);
        error
    }

    /// Convert any error to SyrinxError with context
    pub fn to_syrinx_error<E: std::fmt::Display>(error: E, context: &str) -> SyrinxError {
        SyrinxError::Initialization(format!("{}: {}", context, error))
    }

    /// Create a configuration error with context
    pub fn config_error(key: &str, message: &str) -> ConfigError {
        ConfigError::ValidationError {
            error: format!("{}: {}", key, message),
        }
    }

    /// Create a file access error
    pub fn file_access_error(path: &str, operation: &str, error: std::io::Error) -> ScanError {
        ScanError::FileAccess {
            path: path.to_string(),
            error: format!("{}: {}", operation, error),
        }
    }

    /// Create a metadata extraction error
    pub fn metadata_error(path: &str, error: &str) -> MetadataError {
        MetadataError::ExtractionFailed {
            path: path.to_string(),
            error: error.to_string(),
        }
    }

    /// Create a query error with context
    pub fn query_error(query: &str, error: &str) -> QueryError {
        QueryError::ExecutionError {
            query: query.to_string(),
            error: error.to_string(),
        }
    }

    /// Check if an error is recoverable
    pub fn is_recoverable_error(error: &SyrinxError) -> bool {
        match error {
            SyrinxError::Io(_) => true,
            SyrinxError::Scanner(ScanError::FileAccess { .. }) => true,
            SyrinxError::Metadata(MetadataError::ExtractionTimeout { .. }) => true,
            SyrinxError::Query(QueryError::Timeout { .. }) => true,
            SyrinxError::Server(ServerError::RequestError { .. }) => true,
            _ => false,
        }
    }

    /// Get error severity level
    pub fn get_error_severity(error: &SyrinxError) -> ErrorSeverity {
        match error {
            SyrinxError::Config(_) => ErrorSeverity::Critical,
            SyrinxError::Database(_) => ErrorSeverity::Critical,
            SyrinxError::Initialization(_) => ErrorSeverity::Critical,
            SyrinxError::Graph(GraphError::DatabaseError { .. }) => ErrorSeverity::High,
            SyrinxError::Server(ServerError::BindError { .. }) => ErrorSeverity::High,
            SyrinxError::Ontology(OntologyError::LoadError { .. }) => ErrorSeverity::Medium,
            SyrinxError::Metadata(MetadataError::ExtractionFailed { .. }) => ErrorSeverity::Low,
            SyrinxError::Scanner(ScanError::UnsupportedFileType { .. }) => ErrorSeverity::Low,
            _ => ErrorSeverity::Medium,
        }
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum ErrorSeverity {
        Low,
        Medium,
        High,
        Critical,
    }
}

/// Error context for debugging and logging
#[derive(Debug, Clone)]
pub struct ErrorContext {
    pub operation: String,
    pub component: String,
    pub timestamp: chrono::DateTime<chrono::Utc>,
    pub additional_info: std::collections::HashMap<String, String>,
}

impl ErrorContext {
    pub fn new(operation: &str, component: &str) -> Self {
        Self {
            operation: operation.to_string(),
            component: component.to_string(),
            timestamp: chrono::Utc::now(),
            additional_info: std::collections::HashMap::new(),
        }
    }

    pub fn with_info(mut self, key: &str, value: &str) -> Self {
        self.additional_info.insert(key.to_string(), value.to_string());
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::helpers::*;

    #[test]
    fn test_error_conversion() {
        let io_error = std::io::Error::new(std::io::ErrorKind::NotFound, "File not found");
        let syrinx_error: SyrinxError = io_error.into();
        
        match syrinx_error {
            SyrinxError::Io(_) => {},
            _ => panic!("Expected IO error"),
        }
    }

    #[test]
    fn test_error_helpers() {
        let error = config_error("database.path", "Invalid path format");
        match error {
            ConfigError::ValidationError { error } => {
                assert!(error.contains("database.path"));
                assert!(error.contains("Invalid path format"));
            }
            _ => panic!("Expected validation error"),
        }
    }

    #[test]
    fn test_error_severity() {
        let config_error = SyrinxError::Config(config::ConfigError::NotFound("test".to_string()));
        assert_eq!(get_error_severity(&config_error), ErrorSeverity::Critical);

        let scan_error = SyrinxError::Scanner(ScanError::UnsupportedFileType {
            extension: "xyz".to_string(),
        });
        assert_eq!(get_error_severity(&scan_error), ErrorSeverity::Low);
    }

    #[test]
    fn test_recoverable_errors() {
        let io_error = SyrinxError::Io(std::io::Error::new(std::io::ErrorKind::TimedOut, "Timeout"));
        assert!(is_recoverable_error(&io_error));

        let config_error = SyrinxError::Config(config::ConfigError::NotFound("test".to_string()));
        assert!(!is_recoverable_error(&config_error));
    }

    #[test]
    fn test_error_context() {
        let context = ErrorContext::new("scan_directory", "scanner")
            .with_info("path", "/test/path")
            .with_info("file_count", "42");
        
        assert_eq!(context.operation, "scan_directory");
        assert_eq!(context.component, "scanner");
        assert_eq!(context.additional_info.get("path"), Some(&"/test/path".to_string()));
        assert_eq!(context.additional_info.get("file_count"), Some(&"42".to_string()));
    }
}