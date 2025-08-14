//! Query result caching implementation
//! 
//! This module provides comprehensive caching functionality for GraphQL query results
//! and SPARQL query results, with intelligent cache key generation, TTL management,
//! and cache invalidation strategies.

use std::collections::{HashMap, HashSet};
use std::hash::{Hash, Hasher};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use parking_lot::RwLock;
use lru::LruCache;
use dashmap::DashMap;
use serde::{Deserialize, Serialize};
use async_trait::async_trait;
use tokio::time::interval;
use std::num::NonZeroUsize;

use crate::errors::{OxiGraphQLError, Result};

/// Main cache manager for query results
#[derive(Debug)]
pub struct CacheManager {
    /// GraphQL query result cache
    graphql_cache: Arc<RwLock<LruCache<String, CachedGraphQLResult>>>,
    
    /// SPARQL query result cache
    sparql_cache: Arc<RwLock<LruCache<String, CachedSparqlResult>>>,
    
    /// Schema cache for generated schemas
    schema_cache: Arc<RwLock<LruCache<String, CachedSchema>>>,
    
    /// Cache invalidation tracker
    invalidation_tracker: Arc<DashMap<String, InvalidationEntry>>,
    
    /// Cache configuration
    config: CacheConfig,
    
    /// Cache statistics
    stats: Arc<RwLock<CacheStatistics>>,
}

/// Configuration for cache behavior
#[derive(Debug, Clone)]
pub struct CacheConfig {
    /// Maximum number of GraphQL results to cache
    pub graphql_cache_size: usize,
    
    /// Maximum number of SPARQL results to cache
    pub sparql_cache_size: usize,
    
    /// Maximum number of schemas to cache
    pub schema_cache_size: usize,
    
    /// Default TTL for GraphQL results (in seconds)
    pub graphql_ttl: u64,
    
    /// Default TTL for SPARQL results (in seconds)
    pub sparql_ttl: u64,
    
    /// Default TTL for schemas (in seconds)
    pub schema_ttl: u64,
    
    /// Enable automatic cache invalidation
    pub enable_auto_invalidation: bool,
    
    /// Cache key normalization
    pub normalize_keys: bool,
    
    /// Compression for large cache entries
    pub enable_compression: bool,
    
    /// Maximum cache entry size (in bytes)
    pub max_entry_size: usize,
}

/// Cached GraphQL query result
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CachedGraphQLResult {
    /// Query hash for identification
    pub query_hash: String,
    
    /// Cached result data
    pub result: serde_json::Value,
    
    /// Variables used in the query
    pub variables: HashMap<String, serde_json::Value>,
    
    /// Cache metadata
    pub metadata: CacheMetadata,
    
    /// Dependency information for invalidation
    pub dependencies: CacheDependencies,
}

/// Cached SPARQL query result
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CachedSparqlResult {
    /// SPARQL query string hash
    pub query_hash: String,
    
    /// Serialized query results
    pub result: Vec<u8>,
    
    /// Result format (JSON, XML, etc.)
    pub format: String,
    
    /// Cache metadata
    pub metadata: CacheMetadata,
    
    /// RDF graphs accessed by the query
    pub accessed_graphs: HashSet<String>,
}

/// Cached schema information
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CachedSchema {
    /// Schema identifier
    pub schema_id: String,
    
    /// Serialized schema data
    pub schema_data: Vec<u8>,
    
    /// Schema format (SDL, JSON, etc.)
    pub format: String,
    
    /// Cache metadata
    pub metadata: CacheMetadata,
    
    /// Source ontologies that contributed to this schema
    pub source_ontologies: HashSet<String>,
}

/// Cache entry metadata
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CacheMetadata {
    /// Creation timestamp
    pub created_at: u64,
    
    /// Last access timestamp
    pub accessed_at: u64,
    
    /// Access count
    pub access_count: u64,
    
    /// Time-to-live in seconds
    pub ttl: u64,
    
    /// Entry size in bytes
    pub size: usize,
    
    /// Compression used
    pub compressed: bool,
    
    /// Custom tags for categorization
    pub tags: HashSet<String>,
}

/// Cache dependencies for invalidation
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CacheDependencies {
    /// RDF graphs this result depends on
    pub graphs: HashSet<String>,
    
    /// RDF classes this result depends on
    pub classes: HashSet<String>,
    
    /// RDF properties this result depends on
    pub properties: HashSet<String>,
    
    /// Custom dependency keys
    pub custom: HashSet<String>,
}

/// Cache invalidation entry
#[derive(Debug, Clone)]
pub struct InvalidationEntry {
    /// Invalidation timestamp
    pub timestamp: Instant,
    
    /// Reason for invalidation
    pub reason: InvalidationReason,
    
    /// Affected cache keys
    pub affected_keys: HashSet<String>,
}

/// Reasons for cache invalidation
#[derive(Debug, Clone)]
pub enum InvalidationReason {
    /// TTL expired
    Expired,
    
    /// Manual invalidation
    Manual,
    
    /// Ontology updated
    OntologyUpdate { ontology_uri: String },
    
    /// Data updated
    DataUpdate { graph_uri: String },
    
    /// Schema regenerated
    SchemaUpdate,
    
    /// Cache size limit reached
    EvictionPolicy,
}

/// Cache statistics
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CacheStatistics {
    /// GraphQL cache stats
    pub graphql: CacheTypeStats,
    
    /// SPARQL cache stats
    pub sparql: CacheTypeStats,
    
    /// Schema cache stats
    pub schema: CacheTypeStats,
    
    /// Total cache memory usage (bytes)
    pub total_memory_usage: usize,
    
    /// Cache operation timings
    pub timings: CacheTimings,
}

/// Statistics for a specific cache type
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CacheTypeStats {
    /// Total number of cache hits
    pub hits: u64,
    
    /// Total number of cache misses
    pub misses: u64,
    
    /// Current number of entries
    pub entries: usize,
    
    /// Maximum capacity
    pub capacity: usize,
    
    /// Total size in bytes
    pub size_bytes: usize,
    
    /// Number of evictions
    pub evictions: u64,
    
    /// Number of invalidations
    pub invalidations: u64,
}

/// Cache operation timing statistics
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CacheTimings {
    /// Average cache lookup time (microseconds)
    pub avg_lookup_time: f64,
    
    /// Average cache write time (microseconds)
    pub avg_write_time: f64,
    
    /// Average invalidation time (microseconds)
    pub avg_invalidation_time: f64,
}

/// Cache key generator for consistent key creation
#[derive(Debug)]
pub struct CacheKeyGenerator {
    /// Whether to normalize keys
    normalize: bool,
    
    /// Salt for key generation
    salt: String,
}

/// Trait for cache invalidation strategies
#[async_trait]
pub trait CacheInvalidationStrategy: Send + Sync {
    /// Determine if a cache entry should be invalidated
    async fn should_invalidate(
        &self,
        entry: &CacheMetadata,
        dependencies: &CacheDependencies,
        change_event: &ChangeEvent,
    ) -> bool;
}

/// Events that can trigger cache invalidation
#[derive(Debug, Clone)]
pub enum ChangeEvent {
    /// RDF graph was updated
    GraphUpdate { graph_uri: String },
    
    /// Ontology was updated
    OntologyUpdate { ontology_uri: String },
    
    /// Schema was regenerated
    SchemaUpdate { schema_id: String },
    
    /// Manual invalidation request
    ManualInvalidation { pattern: String },
}

impl Default for CacheConfig {
    fn default() -> Self {
        Self {
            graphql_cache_size: 1000,
            sparql_cache_size: 5000,
            schema_cache_size: 100,
            graphql_ttl: 3600,    // 1 hour
            sparql_ttl: 1800,     // 30 minutes
            schema_ttl: 86400,    // 24 hours
            enable_auto_invalidation: true,
            normalize_keys: true,
            enable_compression: true,
            max_entry_size: 10 * 1024 * 1024, // 10 MB
        }
    }
}

impl CacheManager {
    /// Create a new cache manager
    pub fn new(config: CacheConfig) -> Result<Self> {
        let graphql_cache = Arc::new(RwLock::new(LruCache::new(
            NonZeroUsize::new(config.graphql_cache_size)
                .ok_or_else(|| OxiGraphQLError::cache("Invalid GraphQL cache size".to_string()))?
        )));
        
        let sparql_cache = Arc::new(RwLock::new(LruCache::new(
            NonZeroUsize::new(config.sparql_cache_size)
                .ok_or_else(|| OxiGraphQLError::cache("Invalid SPARQL cache size".to_string()))?
        )));
        
        let schema_cache = Arc::new(RwLock::new(LruCache::new(
            NonZeroUsize::new(config.schema_cache_size)
                .ok_or_else(|| OxiGraphQLError::cache("Invalid schema cache size".to_string()))?
        )));
        
        Ok(Self {
            graphql_cache,
            sparql_cache,
            schema_cache,
            invalidation_tracker: Arc::new(DashMap::new()),
            config,
            stats: Arc::new(RwLock::new(CacheStatistics::default())),
        })
    }

    /// Get cached GraphQL result
    pub fn get_graphql_result(&self, key: &str) -> Option<CachedGraphQLResult> {
        let start = Instant::now();
        
        let result = {
            let mut cache = self.graphql_cache.write();
            if let Some(entry) = cache.get_mut(key) {
                // Check TTL
                let now = current_timestamp();
                if now > entry.metadata.created_at + entry.metadata.ttl {
                    cache.pop(key);
                    None
                } else {
                    // Update access metadata
                    entry.metadata.accessed_at = now;
                    entry.metadata.access_count += 1;
                    Some(entry.clone())
                }
            } else {
                None
            }
        };
        
        // Update statistics
        {
            let mut stats = self.stats.write();
            if result.is_some() {
                stats.graphql.hits += 1;
            } else {
                stats.graphql.misses += 1;
            }
            
            let lookup_time = start.elapsed().as_micros() as f64;
            stats.timings.avg_lookup_time = 
                (stats.timings.avg_lookup_time + lookup_time) / 2.0;
        }
        
        result
    }

    /// Cache GraphQL result
    pub fn put_graphql_result(&self, key: String, result: CachedGraphQLResult) -> Result<()> {
        let start = Instant::now();
        
        // Check size limit
        if result.metadata.size > self.config.max_entry_size {
            return Err(OxiGraphQLError::cache(
                "Cache entry size exceeds limit".to_string()
            ));
        }
        
        {
            let mut cache = self.graphql_cache.write();
            cache.put(key.clone(), result);
        }
        
        // Update statistics
        {
            let mut stats = self.stats.write();
            stats.graphql.entries = self.graphql_cache.read().len();
            
            let write_time = start.elapsed().as_micros() as f64;
            stats.timings.avg_write_time = 
                (stats.timings.avg_write_time + write_time) / 2.0;
        }
        
        Ok(())
    }

    /// Get cached SPARQL result
    pub fn get_sparql_result(&self, key: &str) -> Option<CachedSparqlResult> {
        let start = Instant::now();
        
        let result = {
            let mut cache = self.sparql_cache.write();
            if let Some(entry) = cache.get_mut(key) {
                // Check TTL
                let now = current_timestamp();
                if now > entry.metadata.created_at + entry.metadata.ttl {
                    cache.pop(key);
                    None
                } else {
                    // Update access metadata
                    entry.metadata.accessed_at = now;
                    entry.metadata.access_count += 1;
                    Some(entry.clone())
                }
            } else {
                None
            }
        };
        
        // Update statistics
        {
            let mut stats = self.stats.write();
            if result.is_some() {
                stats.sparql.hits += 1;
            } else {
                stats.sparql.misses += 1;
            }
        }
        
        result
    }

    /// Cache SPARQL result
    pub fn put_sparql_result(&self, key: String, result: CachedSparqlResult) -> Result<()> {
        let start = Instant::now();
        
        // Check size limit
        if result.metadata.size > self.config.max_entry_size {
            return Err(OxiGraphQLError::cache(
                "Cache entry size exceeds limit".to_string()
            ));
        }
        
        {
            let mut cache = self.sparql_cache.write();
            cache.put(key.clone(), result);
        }
        
        // Update statistics
        {
            let mut stats = self.stats.write();
            stats.sparql.entries = self.sparql_cache.read().len();
            
            let write_time = start.elapsed().as_micros() as f64;
            stats.timings.avg_write_time = 
                (stats.timings.avg_write_time + write_time) / 2.0;
        }
        
        Ok(())
    }

    /// Get cached schema
    pub fn get_schema(&self, key: &str) -> Option<CachedSchema> {
        let mut cache = self.schema_cache.write();
        if let Some(entry) = cache.get_mut(key) {
            // Check TTL
            let now = current_timestamp();
            if now > entry.metadata.created_at + entry.metadata.ttl {
                cache.pop(key);
                None
            } else {
                // Update access metadata
                entry.metadata.accessed_at = now;
                entry.metadata.access_count += 1;
                Some(entry.clone())
            }
        } else {
            None
        }
    }

    /// Cache schema
    pub fn put_schema(&self, key: String, schema: CachedSchema) -> Result<()> {
        // Check size limit
        if schema.metadata.size > self.config.max_entry_size {
            return Err(OxiGraphQLError::cache(
                "Cache entry size exceeds limit".to_string()
            ));
        }
        
        {
            let mut cache = self.schema_cache.write();
            cache.put(key.clone(), schema);
        }
        
        // Update statistics
        {
            let mut stats = self.stats.write();
            stats.schema.entries = self.schema_cache.read().len();
        }
        
        Ok(())
    }

    /// Invalidate cache entries by pattern
    pub fn invalidate_by_pattern(&self, pattern: &str) -> Result<usize> {
        let start = Instant::now();
        let mut invalidated_count = 0;
        
        // Invalidate GraphQL cache entries
        {
            let mut cache = self.graphql_cache.write();
            let keys_to_remove: Vec<String> = cache.iter()
                .filter(|(key, _)| key.contains(pattern))
                .map(|(key, _)| key.clone())
                .collect();
            
            for key in keys_to_remove {
                cache.pop(&key);
                invalidated_count += 1;
            }
        }
        
        // Invalidate SPARQL cache entries
        {
            let mut cache = self.sparql_cache.write();
            let keys_to_remove: Vec<String> = cache.iter()
                .filter(|(key, _)| key.contains(pattern))
                .map(|(key, _)| key.clone())
                .collect();
            
            for key in keys_to_remove {
                cache.pop(&key);
                invalidated_count += 1;
            }
        }
        
        // Record invalidation
        self.invalidation_tracker.insert(
            pattern.to_string(),
            InvalidationEntry {
                timestamp: Instant::now(),
                reason: InvalidationReason::Manual,
                affected_keys: HashSet::new(),
            }
        );
        
        // Update statistics
        {
            let mut stats = self.stats.write();
            stats.graphql.invalidations += invalidated_count as u64;
            
            let invalidation_time = start.elapsed().as_micros() as f64;
            stats.timings.avg_invalidation_time = 
                (stats.timings.avg_invalidation_time + invalidation_time) / 2.0;
        }
        
        Ok(invalidated_count)
    }

    /// Invalidate cache entries by dependencies
    pub fn invalidate_by_dependencies(&self, dependencies: &CacheDependencies) -> Result<usize> {
        let mut invalidated_count = 0;
        
        // Check GraphQL cache
        {
            let mut cache = self.graphql_cache.write();
            let keys_to_remove: Vec<String> = cache.iter()
                .filter(|(_, entry)| self.dependencies_overlap(&entry.dependencies, dependencies))
                .map(|(key, _)| key.clone())
                .collect();
            
            for key in keys_to_remove {
                cache.pop(&key);
                invalidated_count += 1;
            }
        }
        
        // Update statistics
        {
            let mut stats = self.stats.write();
            stats.graphql.invalidations += invalidated_count as u64;
        }
        
        Ok(invalidated_count)
    }

    /// Clear all caches
    pub fn clear_all(&self) {
        {
            let mut cache = self.graphql_cache.write();
            cache.clear();
        }
        
        {
            let mut cache = self.sparql_cache.write();
            cache.clear();
        }
        
        {
            let mut cache = self.schema_cache.write();
            cache.clear();
        }
        
        self.invalidation_tracker.clear();
        
        // Reset statistics
        {
            let mut stats = self.stats.write();
            *stats = CacheStatistics::default();
        }
    }

    /// Get cache statistics
    pub fn get_statistics(&self) -> CacheStatistics {
        let stats = self.stats.read();
        let mut result = stats.clone();
        
        // Update current entries count
        result.graphql.entries = self.graphql_cache.read().len();
        result.sparql.entries = self.sparql_cache.read().len();
        result.schema.entries = self.schema_cache.read().len();
        
        // Update capacity information
        result.graphql.capacity = self.graphql_cache.read().cap().get();
        result.sparql.capacity = self.sparql_cache.read().cap().get();
        result.schema.capacity = self.schema_cache.read().cap().get();
        
        result
    }

    /// Start automatic cache cleanup task
    pub fn start_cleanup_task(&self) -> tokio::task::JoinHandle<()> {
        let graphql_cache = self.graphql_cache.clone();
        let sparql_cache = self.sparql_cache.clone();
        let schema_cache = self.schema_cache.clone();
        let stats = self.stats.clone();
        
        tokio::spawn(async move {
            let mut interval = interval(Duration::from_secs(300)); // Every 5 minutes
            
            loop {
                interval.tick().await;
                
                let now = current_timestamp();
                
                // Clean up expired GraphQL entries
                {
                    let mut cache = graphql_cache.write();
                    let expired_keys: Vec<String> = cache.iter()
                        .filter(|(_, entry)| now > entry.metadata.created_at + entry.metadata.ttl)
                        .map(|(key, _)| key.clone())
                        .collect();
                    
                    for key in expired_keys {
                        cache.pop(&key);
                        stats.write().graphql.evictions += 1;
                    }
                }
                
                // Clean up expired SPARQL entries
                {
                    let mut cache = sparql_cache.write();
                    let expired_keys: Vec<String> = cache.iter()
                        .filter(|(_, entry)| now > entry.metadata.created_at + entry.metadata.ttl)
                        .map(|(key, _)| key.clone())
                        .collect();
                    
                    for key in expired_keys {
                        cache.pop(&key);
                        stats.write().sparql.evictions += 1;
                    }
                }
                
                // Clean up expired schema entries
                {
                    let mut cache = schema_cache.write();
                    let expired_keys: Vec<String> = cache.iter()
                        .filter(|(_, entry)| now > entry.metadata.created_at + entry.metadata.ttl)
                        .map(|(key, _)| key.clone())
                        .collect();
                    
                    for key in expired_keys {
                        cache.pop(&key);
                        stats.write().schema.evictions += 1;
                    }
                }
            }
        })
    }

    /// Check if two dependency sets overlap
    fn dependencies_overlap(&self, deps1: &CacheDependencies, deps2: &CacheDependencies) -> bool {
        !deps1.graphs.is_disjoint(&deps2.graphs) ||
        !deps1.classes.is_disjoint(&deps2.classes) ||
        !deps1.properties.is_disjoint(&deps2.properties) ||
        !deps1.custom.is_disjoint(&deps2.custom)
    }
}

impl CacheKeyGenerator {
    /// Create a new cache key generator
    pub fn new(normalize: bool) -> Self {
        Self {
            normalize,
            salt: uuid::Uuid::new_v4().to_string(),
        }
    }

    /// Generate a cache key for a GraphQL query
    pub fn generate_graphql_key(
        &self,
        query: &str,
        variables: &HashMap<String, serde_json::Value>,
        operation_name: Option<&str>,
    ) -> String {
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        
        if self.normalize {
            // Normalize query by removing extra whitespace
            let normalized_query = query.split_whitespace().collect::<Vec<_>>().join(" ");
            normalized_query.hash(&mut hasher);
        } else {
            query.hash(&mut hasher);
        }
        
        variables.hash(&mut hasher);
        operation_name.hash(&mut hasher);
        self.salt.hash(&mut hasher);
        
        format!("gql:{:x}", hasher.finish())
    }

    /// Generate a cache key for a SPARQL query
    pub fn generate_sparql_key(&self, query: &str, endpoint: Option<&str>) -> String {
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        
        if self.normalize {
            // Normalize SPARQL query
            let normalized_query = query.split_whitespace().collect::<Vec<_>>().join(" ");
            normalized_query.hash(&mut hasher);
        } else {
            query.hash(&mut hasher);
        }
        
        endpoint.hash(&mut hasher);
        self.salt.hash(&mut hasher);
        
        format!("sparql:{:x}", hasher.finish())
    }

    /// Generate a cache key for a schema
    pub fn generate_schema_key(&self, ontology_uris: &[String], config_hash: u64) -> String {
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        
        for uri in ontology_uris {
            uri.hash(&mut hasher);
        }
        config_hash.hash(&mut hasher);
        self.salt.hash(&mut hasher);
        
        format!("schema:{:x}", hasher.finish())
    }
}

impl CacheMetadata {
    /// Create new cache metadata
    pub fn new(ttl: u64, size: usize) -> Self {
        let now = current_timestamp();
        Self {
            created_at: now,
            accessed_at: now,
            access_count: 0,
            ttl,
            size,
            compressed: false,
            tags: HashSet::new(),
        }
    }

    /// Check if the entry is expired
    pub fn is_expired(&self) -> bool {
        current_timestamp() > self.created_at + self.ttl
    }

    /// Get age in seconds
    pub fn age_seconds(&self) -> u64 {
        current_timestamp() - self.created_at
    }

    /// Get time since last access in seconds
    pub fn idle_seconds(&self) -> u64 {
        current_timestamp() - self.accessed_at
    }
}

impl Default for CacheDependencies {
    fn default() -> Self {
        Self {
            graphs: HashSet::new(),
            classes: HashSet::new(),
            properties: HashSet::new(),
            custom: HashSet::new(),
        }
    }
}

impl CacheDependencies {
    /// Create new cache dependencies
    pub fn new() -> Self {
        Self::default()
    }

    /// Add a graph dependency
    pub fn add_graph(&mut self, graph_uri: String) {
        self.graphs.insert(graph_uri);
    }

    /// Add a class dependency
    pub fn add_class(&mut self, class_uri: String) {
        self.classes.insert(class_uri);
    }

    /// Add a property dependency
    pub fn add_property(&mut self, property_uri: String) {
        self.properties.insert(property_uri);
    }

    /// Add a custom dependency
    pub fn add_custom(&mut self, key: String) {
        self.custom.insert(key);
    }
}

/// Get current timestamp in seconds since Unix epoch
fn current_timestamp() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_cache_config_default() {
        let config = CacheConfig::default();
        assert_eq!(config.graphql_cache_size, 1000);
        assert_eq!(config.sparql_cache_size, 5000);
        assert!(config.enable_auto_invalidation);
    }

    #[tokio::test]
    async fn test_cache_manager_creation() {
        let config = CacheConfig::default();
        let manager = CacheManager::new(config).unwrap();
        
        let stats = manager.get_statistics();
        assert_eq!(stats.graphql.entries, 0);
        assert_eq!(stats.sparql.entries, 0);
    }

    #[test]
    fn test_cache_key_generator() {
        let generator = CacheKeyGenerator::new(true);
        
        let mut variables = HashMap::new();
        variables.insert("id".to_string(), serde_json::Value::String("123".to_string()));
        
        let key1 = generator.generate_graphql_key("query { user(id: $id) { name } }", &variables, None);
        let key2 = generator.generate_graphql_key("query{user(id:$id){name}}", &variables, None);
        
        // Keys should be the same due to normalization
        assert_eq!(key1, key2);
    }

    #[test]
    fn test_cache_metadata() {
        let metadata = CacheMetadata::new(3600, 1024);
        assert!(!metadata.is_expired());
        assert_eq!(metadata.access_count, 0);
        assert_eq!(metadata.size, 1024);
    }

    #[test]
    fn test_cache_dependencies() {
        let mut deps = CacheDependencies::new();
        deps.add_graph("http://example.org/graph1".to_string());
        deps.add_class("http://example.org/Person".to_string());
        
        assert_eq!(deps.graphs.len(), 1);
        assert_eq!(deps.classes.len(), 1);
        assert!(deps.properties.is_empty());
    }
}