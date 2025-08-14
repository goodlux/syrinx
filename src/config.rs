use std::path::{Path, PathBuf};
use std::collections::HashMap;
use serde::{Deserialize, Serialize};
use config::{Config as ConfigBuilder, ConfigError, File, Environment};
use tracing::{info, debug, warn};

use crate::error::{SyrinxError, ConfigResult};

/// Main configuration structure for Syrinx
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Config {
    pub database: DatabaseConfig,
    pub scanner: ScannerConfig,
    pub ontology: OntologyConfig,
    pub sparql_endpoint: SparqlEndpointConfig,
    pub graphql_server: GraphQLServerConfig,
    pub logging: LoggingConfig,
    pub security: SecurityConfig,
    pub performance: PerformanceConfig,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DatabaseConfig {
    pub path: PathBuf,
    pub backup_interval_hours: u64,
    pub enable_wal: bool,
    pub cache_size_mb: usize,
    pub max_connections: usize,
    pub auto_vacuum: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScannerConfig {
    pub parallel_jobs: usize,
    pub cache_metadata: bool,
    pub supported_extensions: Vec<String>,
    pub ignore_patterns: Vec<String>,
    pub max_file_size_mb: Option<u64>,
    pub min_file_size_bytes: Option<u64>,
    pub compute_hashes: bool,
    pub follow_symlinks: bool,
    pub scan_hidden_files: bool,
    pub deduplication_enabled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OntologyConfig {
    pub directory: PathBuf,
    pub auto_reload: bool,
    pub validation_enabled: bool,
    pub cache_enabled: bool,
    pub remote_fetch_enabled: bool,
    pub remote_cache_ttl_hours: u64,
    pub core_ontologies: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SparqlEndpointConfig {
    pub default_port: u16,
    pub host: String,
    pub enable_updates: bool,
    pub query_timeout_seconds: u64,
    pub max_query_complexity: usize,
    pub enable_cors: bool,
    pub enable_logging: bool,
    pub max_concurrent_queries: usize,
    pub rate_limit_per_minute: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GraphQLServerConfig {
    pub default_port: u16,
    pub host: String,
    pub cors_enabled: bool,
    pub playground_enabled: bool,
    pub introspection_enabled: bool,
    pub max_query_complexity: usize,
    pub max_query_depth: usize,
    pub rate_limit_per_minute: u64,
    pub enable_subscriptions: bool,
    pub enable_federation: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LoggingConfig {
    pub level: String,
    pub file: Option<PathBuf>,
    pub console: bool,
    pub structured: bool,
    pub max_file_size_mb: u64,
    pub max_files: usize,
    pub enable_tracing: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SecurityConfig {
    pub enable_authentication: bool,
    pub jwt_secret: Option<String>,
    pub session_timeout_minutes: u64,
    pub enable_tls: bool,
    pub tls_cert_path: Option<PathBuf>,
    pub tls_key_path: Option<PathBuf>,
    pub allowed_origins: Vec<String>,
    pub api_key_header: String,
    pub enable_audit_log: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PerformanceConfig {
    pub thread_pool_size: Option<usize>,
    pub max_memory_usage_mb: Option<usize>,
    pub gc_interval_minutes: u64,
    pub query_cache_size: usize,
    pub metadata_cache_size: usize,
    pub enable_compression: bool,
    pub batch_size: usize,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            database: DatabaseConfig::default(),
            scanner: ScannerConfig::default(),
            ontology: OntologyConfig::default(),
            sparql_endpoint: SparqlEndpointConfig::default(),
            graphql_server: GraphQLServerConfig::default(),
            logging: LoggingConfig::default(),
            security: SecurityConfig::default(),
            performance: PerformanceConfig::default(),
        }
    }
}

impl Default for DatabaseConfig {
    fn default() -> Self {
        Self {
            path: dirs::home_dir()
                .unwrap_or_else(|| PathBuf::from("."))
                .join(".syrinx")
                .join("knowledge_graph.db"),
            backup_interval_hours: 24,
            enable_wal: true,
            cache_size_mb: 256,
            max_connections: 10,
            auto_vacuum: true,
        }
    }
}

impl Default for ScannerConfig {
    fn default() -> Self {
        Self {
            parallel_jobs: num_cpus::get(),
            cache_metadata: true,
            supported_extensions: vec![
                // Images
                "jpg".to_string(), "jpeg".to_string(), "png".to_string(), 
                "tiff".to_string(), "tif".to_string(), "gif".to_string(), 
                "bmp".to_string(), "webp".to_string(), "heic".to_string(), 
                "avif".to_string(),
                // RAW Images  
                "raw".to_string(), "cr2".to_string(), "cr3".to_string(), 
                "nef".to_string(), "arw".to_string(), "dng".to_string(), 
                "raf".to_string(), "orf".to_string(), "rw2".to_string(), 
                "pef".to_string(), "srw".to_string(), "x3f".to_string(), 
                "3fr".to_string(), "fff".to_string(), "iiq".to_string(), 
                "k25".to_string(), "kdc".to_string(), "mef".to_string(), 
                "mos".to_string(), "mrw".to_string(), "nrw".to_string(), 
                "ptx".to_string(), "r3d".to_string(), "rwl".to_string(), 
                "sr2".to_string(), "srf".to_string(),
                // Video  
                "mp4".to_string(), "avi".to_string(), "mov".to_string(), 
                "mkv".to_string(), "webm".to_string(), "flv".to_string(), 
                "wmv".to_string(), "m4v".to_string(), "3gp".to_string(), 
                "asf".to_string(), "f4v".to_string(), "m2ts".to_string(), 
                "mts".to_string(), "ts".to_string(), "vob".to_string(), 
                "ogv".to_string(),
                // RAW Video
                "braw".to_string(), "cdx".to_string(), "mlv".to_string(), 
                "prores".to_string(), "dnxhd".to_string(),
                // Audio
                "mp3".to_string(), "flac".to_string(), "wav".to_string(), 
                "aac".to_string(), "ogg".to_string(), "m4a".to_string(), 
                "wma".to_string(), "opus".to_string(), "ape".to_string(), 
                "aiff".to_string(), "au".to_string(), "ra".to_string(), 
                "amr".to_string(), "3ga".to_string(), "mka".to_string(),
                // Lossless Audio
                "alac".to_string(), "wv".to_string(), "tta".to_string(), 
                "tak".to_string(),
            ],
            ignore_patterns: vec![
                ".*".to_string(),
                "Thumbs.db".to_string(),
                ".DS_Store".to_string(),
                "desktop.ini".to_string(),
            ],
            max_file_size_mb: Some(1024), // 1GB
            min_file_size_bytes: Some(100), // 100 bytes
            compute_hashes: false,
            follow_symlinks: false,
            scan_hidden_files: false,
            deduplication_enabled: true,
        }
    }
}

impl Default for OntologyConfig {
    fn default() -> Self {
        Self {
            directory: PathBuf::from("./ontologies"),
            auto_reload: true,
            validation_enabled: true,
            cache_enabled: true,
            remote_fetch_enabled: false,
            remote_cache_ttl_hours: 24,
            core_ontologies: vec![
                "dublin_core.owl".to_string(),
                "exif.owl".to_string(),
                "adobe_xmp.owl".to_string(),
                "iptc.owl".to_string(),
                "ebu_core.owl".to_string(),
                "nepomuk_nfo.owl".to_string(),
                "syrinx_bridge.owl".to_string(),
            ],
        }
    }
}

impl Default for SparqlEndpointConfig {
    fn default() -> Self {
        Self {
            default_port: 7777,
            host: "localhost".to_string(),
            enable_updates: false,
            query_timeout_seconds: 30,
            max_query_complexity: 100,
            enable_cors: true,
            enable_logging: true,
            max_concurrent_queries: 10,
            rate_limit_per_minute: 60,
        }
    }
}

impl Default for GraphQLServerConfig {
    fn default() -> Self {
        Self {
            default_port: 4000,
            host: "localhost".to_string(),
            cors_enabled: true,
            playground_enabled: true,
            introspection_enabled: true,
            max_query_complexity: 100,
            max_query_depth: 10,
            rate_limit_per_minute: 60,
            enable_subscriptions: false,
            enable_federation: false,
        }
    }
}

impl Default for LoggingConfig {
    fn default() -> Self {
        Self {
            level: "info".to_string(),
            file: Some(
                dirs::home_dir()
                    .unwrap_or_else(|| PathBuf::from("."))
                    .join(".syrinx")
                    .join("syrinx.log")
            ),
            console: true,
            structured: false,
            max_file_size_mb: 100,
            max_files: 10,
            enable_tracing: false,
        }
    }
}

impl Default for SecurityConfig {
    fn default() -> Self {
        Self {
            enable_authentication: false,
            jwt_secret: None,
            session_timeout_minutes: 60,
            enable_tls: false,
            tls_cert_path: None,
            tls_key_path: None,
            allowed_origins: vec!["*".to_string()],
            api_key_header: "X-API-Key".to_string(),
            enable_audit_log: false,
        }
    }
}

impl Default for PerformanceConfig {
    fn default() -> Self {
        Self {
            thread_pool_size: None,
            max_memory_usage_mb: None,
            gc_interval_minutes: 30,
            query_cache_size: 1000,
            metadata_cache_size: 10000,
            enable_compression: true,
            batch_size: 1000,
        }
    }
}

impl Config {
    /// Load configuration from file, environment variables, and defaults
    pub fn load(config_path: Option<&Path>) -> ConfigResult<Self> {
        info!("Loading Syrinx configuration");
        
        let mut builder = ConfigBuilder::new();

        // Start with defaults
        builder = builder.set_default("database.path", 
            dirs::home_dir()
                .unwrap_or_else(|| PathBuf::from("."))
                .join(".syrinx")
                .join("knowledge_graph.db")
                .to_string_lossy()
                .to_string()
        )?;

        // Add configuration files
        if let Some(path) = config_path {
            if path.exists() {
                debug!("Loading configuration from: {}", path.display());
                builder = builder.add_source(File::from(path));
            } else {
                warn!("Configuration file not found: {}", path.display());
            }
        } else {
            // Try default locations
            let default_paths = [
                PathBuf::from("syrinx.toml"),
                PathBuf::from("config/syrinx.toml"),
                dirs::config_dir().map(|d| d.join("syrinx").join("config.toml")),
                dirs::home_dir().map(|d| d.join(".syrinx").join("config.toml")),
            ];

            for path in default_paths.iter().flatten() {
                if path.exists() {
                    debug!("Found configuration file: {}", path.display());
                    builder = builder.add_source(File::from(path.as_path()));
                    break;
                }
            }
        }

        // Add environment variables with prefix
        builder = builder.add_source(
            Environment::with_prefix("SYRINX")
                .separator("_")
                .ignore_empty(true)
        );

        // Build and deserialize
        let config = builder.build()?;
        let syrinx_config: Config = config.try_deserialize()?;

        // Validate configuration
        syrinx_config.validate()?;

        info!("Configuration loaded successfully");
        debug!("Configuration: {:#?}", syrinx_config);

        Ok(syrinx_config)
    }

    /// Validate the configuration
    pub fn validate(&self) -> ConfigResult<()> {
        // Database validation
        if let Some(parent) = self.database.path.parent() {
            if !parent.exists() {
                std::fs::create_dir_all(parent).map_err(|e| ConfigError::Message(
                    format!("Failed to create database directory {}: {}", parent.display(), e)
                ))?;
            }
        }

        // Scanner validation
        if self.scanner.parallel_jobs == 0 {
            return Err(ConfigError::Message("Scanner parallel_jobs must be greater than 0".to_string()));
        }

        if let Some(max_size) = self.scanner.max_file_size_mb {
            if max_size == 0 {
                return Err(ConfigError::Message("Scanner max_file_size_mb must be greater than 0".to_string()));
            }
        }

        // Ontology validation
        if !self.ontology.directory.exists() {
            warn!("Ontology directory does not exist: {}", self.ontology.directory.display());
        }

        // Network validation
        if self.sparql_endpoint.default_port == 0 || self.sparql_endpoint.default_port > 65535 {
            return Err(ConfigError::Message("SPARQL endpoint port must be between 1 and 65535".to_string()));
        }

        if self.graphql_server.default_port == 0 || self.graphql_server.default_port > 65535 {
            return Err(ConfigError::Message("GraphQL server port must be between 1 and 65535".to_string()));
        }

        // Logging validation
        if !["trace", "debug", "info", "warn", "error"].contains(&self.logging.level.as_str()) {
            return Err(ConfigError::Message(
                format!("Invalid logging level: {}. Must be one of: trace, debug, info, warn, error", self.logging.level)
            ));
        }

        if let Some(log_file) = &self.logging.file {
            if let Some(parent) = log_file.parent() {
                if !parent.exists() {
                    std::fs::create_dir_all(parent).map_err(|e| ConfigError::Message(
                        format!("Failed to create log directory {}: {}", parent.display(), e)
                    ))?;
                }
            }
        }

        // Performance validation
        if let Some(thread_pool_size) = self.performance.thread_pool_size {
            if thread_pool_size == 0 {
                return Err(ConfigError::Message("Thread pool size must be greater than 0".to_string()));
            }
        }

        info!("Configuration validation passed");
        Ok(())
    }

    /// Get effective values with environment variable overrides
    pub fn get_database_path(&self) -> PathBuf {
        std::env::var("SYRINX_DATABASE_PATH")
            .map(PathBuf::from)
            .unwrap_or_else(|_| self.database.path.clone())
    }

    pub fn get_sparql_port(&self) -> u16 {
        std::env::var("SYRINX_SPARQL_PORT")
            .and_then(|p| p.parse().ok())
            .unwrap_or(self.sparql_endpoint.default_port)
    }

    pub fn get_graphql_port(&self) -> u16 {
        std::env::var("SYRINX_GRAPHQL_PORT")
            .and_then(|p| p.parse().ok())
            .unwrap_or(self.graphql_server.default_port)
    }

    pub fn get_log_level(&self) -> String {
        std::env::var("SYRINX_LOG_LEVEL")
            .unwrap_or_else(|_| self.logging.level.clone())
    }

    /// Save configuration to file
    pub fn save_to_file<P: AsRef<Path>>(&self, path: P) -> ConfigResult<()> {
        let toml_string = toml::to_string_pretty(self)
            .map_err(|e| ConfigError::Message(format!("Failed to serialize configuration: {}", e)))?;

        std::fs::write(path, toml_string)
            .map_err(|e| ConfigError::Message(format!("Failed to write configuration file: {}", e)))?;

        Ok(())
    }

    /// Create a development configuration
    pub fn development() -> Self {
        let mut config = Self::default();
        
        // Development-specific settings
        config.logging.level = "debug".to_string();
        config.logging.console = true;
        config.logging.enable_tracing = true;
        
        config.sparql_endpoint.enable_updates = true;
        config.sparql_endpoint.enable_logging = true;
        
        config.graphql_server.playground_enabled = true;
        config.graphql_server.introspection_enabled = true;
        
        config.scanner.compute_hashes = true;
        config.scanner.cache_metadata = true;
        
        config.ontology.validation_enabled = true;
        config.ontology.auto_reload = true;
        
        config.security.enable_authentication = false;
        config.security.enable_audit_log = true;
        
        config
    }

    /// Create a production configuration
    pub fn production() -> Self {
        let mut config = Self::default();
        
        // Production-specific settings
        config.logging.level = "warn".to_string();
        config.logging.console = false;
        config.logging.structured = true;
        
        config.sparql_endpoint.enable_updates = false;
        config.sparql_endpoint.rate_limit_per_minute = 100;
        
        config.graphql_server.playground_enabled = false;
        config.graphql_server.introspection_enabled = false;
        config.graphql_server.rate_limit_per_minute = 100;
        
        config.security.enable_authentication = true;
        config.security.enable_tls = true;
        config.security.enable_audit_log = true;
        config.security.allowed_origins = vec![];
        
        config.performance.enable_compression = true;
        
        config
    }

    /// Merge with another configuration (other takes precedence)
    pub fn merge_with(mut self, other: Config) -> Self {
        // This is a simplified merge - in a full implementation,
        // you would merge individual fields more carefully
        self.database = other.database;
        self.scanner = other.scanner;
        self.ontology = other.ontology;
        self.sparql_endpoint = other.sparql_endpoint;
        self.graphql_server = other.graphql_server;
        self.logging = other.logging;
        self.security = other.security;
        self.performance = other.performance;
        self
    }
}

/// Configuration utilities
pub mod utils {
    use super::*;

    /// Expand environment variables in a string
    pub fn expand_env_vars(input: &str) -> String {
        if !input.contains('$') {
            return input.to_string();
        }

        let mut result = input.to_string();
        for (key, value) in std::env::vars() {
            let pattern = format!("${}", key);
            result = result.replace(&pattern, &value);
            
            let pattern = format!("${{{}}}", key);
            result = result.replace(&pattern, &value);
        }
        result
    }

    /// Resolve a path relative to home directory
    pub fn resolve_home_path(path: &Path) -> PathBuf {
        if path.starts_with("~") {
            if let Some(home) = dirs::home_dir() {
                home.join(path.strip_prefix("~").unwrap_or(path))
            } else {
                path.to_path_buf()
            }
        } else {
            path.to_path_buf()
        }
    }

    /// Get default configuration file locations
    pub fn get_default_config_paths() -> Vec<PathBuf> {
        let mut paths = Vec::new();
        
        // Current directory
        paths.push(PathBuf::from("syrinx.toml"));
        paths.push(PathBuf::from("config/syrinx.toml"));
        
        // User config directory
        if let Some(config_dir) = dirs::config_dir() {
            paths.push(config_dir.join("syrinx").join("config.toml"));
        }
        
        // Home directory
        if let Some(home_dir) = dirs::home_dir() {
            paths.push(home_dir.join(".syrinx").join("config.toml"));
            paths.push(home_dir.join(".syrinx.toml"));
        }
        
        // System config directory (Unix-like systems)
        #[cfg(unix)]
        {
            paths.push(PathBuf::from("/etc/syrinx/config.toml"));
        }
        
        paths
    }

    /// Check if configuration file exists in default locations
    pub fn find_config_file() -> Option<PathBuf> {
        get_default_config_paths()
            .into_iter()
            .find(|path| path.exists())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn test_default_config() {
        let config = Config::default();
        assert_eq!(config.scanner.parallel_jobs, num_cpus::get());
        assert_eq!(config.sparql_endpoint.default_port, 7777);
        assert_eq!(config.graphql_server.default_port, 4000);
        assert_eq!(config.logging.level, "info");
    }

    #[test]
    fn test_config_validation() {
        let config = Config::default();
        assert!(config.validate().is_ok());
        
        let mut invalid_config = Config::default();
        invalid_config.scanner.parallel_jobs = 0;
        assert!(invalid_config.validate().is_err());
    }

    #[test]
    fn test_development_config() {
        let config = Config::development();
        assert_eq!(config.logging.level, "debug");
        assert!(config.sparql_endpoint.enable_updates);
        assert!(config.graphql_server.playground_enabled);
    }

    #[test]
    fn test_production_config() {
        let config = Config::production();
        assert_eq!(config.logging.level, "warn");
        assert!(!config.sparql_endpoint.enable_updates);
        assert!(!config.graphql_server.playground_enabled);
        assert!(config.security.enable_authentication);
    }

    #[test]
    fn test_env_var_expansion() {
        std::env::set_var("TEST_VAR", "test_value");
        let expanded = utils::expand_env_vars("path/$TEST_VAR/subpath");
        assert_eq!(expanded, "path/test_value/subpath");
        
        let expanded2 = utils::expand_env_vars("path/${TEST_VAR}/subpath");
        assert_eq!(expanded2, "path/test_value/subpath");
    }

    #[test]
    fn test_config_file_save_load() {
        let temp_dir = TempDir::new().unwrap();
        let config_path = temp_dir.path().join("test_config.toml");
        
        let original_config = Config::development();
        original_config.save_to_file(&config_path).unwrap();
        
        // Note: Loading would require setting up the full config loading logic
        // This test just verifies the save functionality
        assert!(config_path.exists());
    }

    #[test]
    fn test_config_merge() {
        let base_config = Config::default();
        let mut override_config = Config::default();
        override_config.logging.level = "debug".to_string();
        
        let merged = base_config.merge_with(override_config);
        assert_eq!(merged.logging.level, "debug");
    }
}