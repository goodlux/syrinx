//! # OxiGraph-GraphQL
//! 
//! A GraphQL to SPARQL transformation library inspired by the GraphSPARQL research paper.
//! This library provides a GraphQL interface for arbitrary SPARQL endpoints with advanced
//! features like level-by-level query processing, enriched schemas with semantic directives,
//! and support for GraphQL abstractions (enums, interfaces, unions).
//!
//! ## Features
//! 
//! - Automatic GraphQL schema generation from RDF ontologies
//! - Enriched GraphQL schemas with semantic mapping directives
//! - Level-by-level query processing for optimal performance
//! - Advanced SPARQL filtering embedded in GraphQL queries
//! - Support for federated queries across multiple endpoints
//! - GraphQL abstractions (enums, interfaces, unions)
//! - Caching for improved performance

pub mod schema_generator;
pub mod query_transformer;
pub mod resolver_generator;
pub mod type_mapping;
pub mod enriched_schema;
pub mod errors;
pub mod cache;
pub mod federation;

use std::sync::Arc;
use async_graphql::{Schema, EmptyMutation, EmptySubscription};
use oxigraph::store::Store;
use parking_lot::RwLock;
use lru::LruCache;
use std::num::NonZeroUsize;

pub use errors::{OxiGraphQLError, Result};
pub use schema_generator::SchemaGenerator;
pub use query_transformer::QueryTransformer;
pub use enriched_schema::{EnrichedSchema, EnrichedDirectives};

/// Configuration for the OxiGraph-GraphQL generator
#[derive(Debug, Clone)]
pub struct GeneratorConfig {
    /// The OxiGraph store containing the ontologies
    pub store: Arc<Store>,
    
    /// The named graph containing the system/unified ontology
    pub system_graph: oxigraph::NamedNode,
    
    /// Enable caching of query results
    pub enable_cache: bool,
    
    /// Maximum cache size (number of entries)
    pub cache_size: usize,
    
    /// Enable federated query support
    pub enable_federation: bool,
    
    /// Default SPARQL endpoint for queries
    pub default_endpoint: Option<String>,
    
    /// Namespace prefixes for schema generation
    pub namespace_prefixes: indexmap::IndexMap<String, String>,
    
    /// Enable experimental features
    pub experimental_features: bool,
}

impl Default for GeneratorConfig {
    fn default() -> Self {
        Self {
            store: Arc::new(Store::new().expect("Failed to create store")),
            system_graph: oxigraph::NamedNode::new("http://syrinx.ai/system-unified").unwrap(),
            enable_cache: true,
            cache_size: 1000,
            enable_federation: false,
            default_endpoint: None,
            namespace_prefixes: indexmap::IndexMap::new(),
            experimental_features: false,
        }
    }
}

/// Main entry point for OxiGraph-GraphQL functionality
pub struct OxiGraphQL {
    config: GeneratorConfig,
    schema_generator: SchemaGenerator,
    query_transformer: Arc<QueryTransformer>,
    cache: Option<Arc<RwLock<LruCache<String, serde_json::Value>>>>,
}

impl OxiGraphQL {
    /// Create a new OxiGraphQL instance with the given configuration
    pub fn new(config: GeneratorConfig) -> Result<Self> {
        let cache = if config.enable_cache {
            Some(Arc::new(RwLock::new(LruCache::new(
                NonZeroUsize::new(config.cache_size).unwrap_or(NonZeroUsize::new(1000).unwrap())
            ))))
        } else {
            None
        };

        let schema_generator = SchemaGenerator::new(config.clone())?;
        let query_transformer = Arc::new(QueryTransformer::new(config.clone(), cache.clone())?);

        Ok(Self {
            config,
            schema_generator,
            query_transformer,
            cache,
        })
    }

    /// Generate a GraphQL schema from the ontologies in the store
    pub async fn generate_schema(&self) -> Result<EnrichedSchema> {
        self.schema_generator.generate().await
    }

    /// Transform a GraphQL query to SPARQL and execute it
    pub async fn execute_query(&self, query: &str) -> Result<serde_json::Value> {
        self.query_transformer.execute(query).await
    }

    /// Get the underlying OxiGraph store
    pub fn store(&self) -> Arc<Store> {
        self.config.store.clone()
    }

    /// Clear the query cache if enabled
    pub fn clear_cache(&self) {
        if let Some(cache) = &self.cache {
            cache.write().clear();
        }
    }

    /// Get cache statistics
    pub fn cache_stats(&self) -> Option<CacheStats> {
        self.cache.as_ref().map(|cache| {
            let guard = cache.read();
            CacheStats {
                size: guard.len(),
                capacity: guard.cap().get(),
            }
        })
    }
}

/// Cache statistics
#[derive(Debug, Clone)]
pub struct CacheStats {
    pub size: usize,
    pub capacity: usize,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_default_config() {
        let config = GeneratorConfig::default();
        assert!(config.enable_cache);
        assert_eq!(config.cache_size, 1000);
        assert!(!config.enable_federation);
    }

    #[tokio::test]
    async fn test_oxigraphql_creation() {
        let config = GeneratorConfig::default();
        let oxigraphql = OxiGraphQL::new(config);
        assert!(oxigraphql.is_ok());
    }
}