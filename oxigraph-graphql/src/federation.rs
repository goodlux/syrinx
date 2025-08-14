//! Federated query support for multiple SPARQL endpoints
//! 
//! This module provides comprehensive support for federated queries across multiple
//! SPARQL endpoints, with intelligent endpoint routing based on GraphQL types,
//! result merging, load balancing, and failure handling.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::{Duration, Instant};
use async_trait::async_trait;
use futures::{future::BoxFuture, stream::FuturesUnordered, StreamExt};
use reqwest::{Client, Response};
use serde::{Deserialize, Serialize};
use tokio::time::timeout;
use indexmap::IndexMap;

use crate::errors::{OxiGraphQLError, Result};
use crate::type_mapping::{GraphQLTypeInfo, TypeMapper};
use crate::enriched_schema::{EnrichedSchema, ClassDirective};

/// Federation manager for coordinating queries across multiple SPARQL endpoints
#[derive(Debug)]
pub struct FederationManager {
    /// Registered SPARQL endpoints
    endpoints: HashMap<String, EndpointInfo>,
    
    /// Type to endpoint mappings
    type_mappings: HashMap<String, Vec<String>>,
    
    /// HTTP client for SPARQL requests
    client: Client,
    
    /// Federation configuration
    config: FederationConfig,
    
    /// Query router for endpoint selection
    router: Arc<dyn QueryRouter>,
    
    /// Result merger for combining results
    merger: Arc<dyn ResultMerger>,
    
    /// Load balancer for endpoint selection
    load_balancer: Arc<dyn LoadBalancer>,
    
    /// Endpoint health monitor
    health_monitor: Arc<EndpointHealthMonitor>,
}

/// Configuration for federation behavior
#[derive(Debug, Clone)]
pub struct FederationConfig {
    /// Maximum number of concurrent endpoint queries
    pub max_concurrent_queries: usize,
    
    /// Timeout for individual endpoint queries (in milliseconds)
    pub query_timeout: u64,
    
    /// Timeout for the entire federated query (in milliseconds)
    pub federation_timeout: u64,
    
    /// Enable result caching
    pub enable_caching: bool,
    
    /// Retry configuration for failed queries
    pub retry_config: RetryConfig,
    
    /// Enable query optimization across endpoints
    pub enable_optimization: bool,
    
    /// Prefer local endpoints over remote ones
    pub prefer_local: bool,
    
    /// Enable parallel execution when possible
    pub enable_parallel_execution: bool,
}

/// SPARQL endpoint information
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EndpointInfo {
    /// Endpoint identifier
    pub id: String,
    
    /// SPARQL endpoint URL
    pub url: String,
    
    /// Endpoint type (local, remote, virtuoso, etc.)
    pub endpoint_type: EndpointType,
    
    /// Supported RDF datasets/graphs
    pub datasets: HashSet<String>,
    
    /// GraphQL types available at this endpoint
    pub available_types: HashSet<String>,
    
    /// Endpoint capabilities
    pub capabilities: EndpointCapabilities,
    
    /// Authentication configuration
    pub auth: Option<AuthConfig>,
    
    /// Priority for load balancing (higher = preferred)
    pub priority: u32,
    
    /// Endpoint metadata
    pub metadata: EndpointMetadata,
}

/// Types of SPARQL endpoints
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum EndpointType {
    /// Local OxiGraph store
    Local,
    
    /// Remote SPARQL endpoint
    Remote,
    
    /// Virtuoso server
    Virtuoso,
    
    /// Apache Jena Fuseki
    Fuseki,
    
    /// Blazegraph
    Blazegraph,
    
    /// Custom endpoint type
    Custom { name: String },
}

/// Endpoint capabilities
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EndpointCapabilities {
    /// Supports SPARQL 1.1 features
    pub sparql_11: bool,
    
    /// Supports update operations
    pub supports_update: bool,
    
    /// Supports named graphs
    pub supports_named_graphs: bool,
    
    /// Supports federated queries (SERVICE keyword)
    pub supports_federation: bool,
    
    /// Supports full-text search
    pub supports_full_text: bool,
    
    /// Supports geospatial queries
    pub supports_geospatial: bool,
    
    /// Supports reasoning/inference
    pub supports_reasoning: bool,
    
    /// Maximum query complexity score
    pub max_complexity: Option<u32>,
    
    /// Rate limiting information
    pub rate_limit: Option<RateLimit>,
}

/// Authentication configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuthConfig {
    /// Authentication type
    pub auth_type: AuthType,
    
    /// Username (for basic auth)
    pub username: Option<String>,
    
    /// Password (for basic auth)
    pub password: Option<String>,
    
    /// API key (for API key auth)
    pub api_key: Option<String>,
    
    /// OAuth token (for OAuth)
    pub token: Option<String>,
    
    /// Custom headers
    pub headers: HashMap<String, String>,
}

/// Authentication types
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum AuthType {
    None,
    Basic,
    ApiKey,
    OAuth,
    Custom,
}

/// Rate limiting information
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RateLimit {
    /// Requests per minute
    pub requests_per_minute: u32,
    
    /// Burst limit
    pub burst_limit: u32,
}

/// Endpoint metadata
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EndpointMetadata {
    /// Human-readable name
    pub name: String,
    
    /// Description
    pub description: Option<String>,
    
    /// Version information
    pub version: Option<String>,
    
    /// Contact information
    pub contact: Option<String>,
    
    /// License information
    pub license: Option<String>,
    
    /// Additional metadata
    pub custom: HashMap<String, serde_json::Value>,
}

/// Retry configuration
#[derive(Debug, Clone)]
pub struct RetryConfig {
    /// Maximum number of retries
    pub max_retries: u32,
    
    /// Initial retry delay (in milliseconds)
    pub initial_delay: u64,
    
    /// Exponential backoff multiplier
    pub backoff_multiplier: f64,
    
    /// Maximum retry delay (in milliseconds)
    pub max_delay: u64,
    
    /// Jitter for retry delays
    pub jitter: bool,
}

/// Federated query execution plan
#[derive(Debug, Clone)]
pub struct FederationPlan {
    /// Query fragments to execute at each endpoint
    pub fragments: Vec<QueryFragment>,
    
    /// Execution order dependencies
    pub dependencies: Vec<FragmentDependency>,
    
    /// Result merging strategy
    pub merge_strategy: MergeStrategy,
    
    /// Estimated execution time
    pub estimated_time: Duration,
    
    /// Estimated result size
    pub estimated_size: usize,
}

/// Query fragment for execution at a specific endpoint
#[derive(Debug, Clone)]
pub struct QueryFragment {
    /// Fragment identifier
    pub id: String,
    
    /// Target endpoint ID
    pub endpoint_id: String,
    
    /// SPARQL query string
    pub query: String,
    
    /// Expected result variables
    pub result_vars: Vec<String>,
    
    /// Fragment priority
    pub priority: u32,
    
    /// Whether this fragment can be executed in parallel
    pub parallel_safe: bool,
}

/// Dependency between query fragments
#[derive(Debug, Clone)]
pub struct FragmentDependency {
    /// Source fragment ID
    pub source: String,
    
    /// Target fragment ID
    pub target: String,
    
    /// Variables passed between fragments
    pub shared_vars: Vec<String>,
}

/// Result merging strategies
#[derive(Debug, Clone)]
pub enum MergeStrategy {
    /// Union all results
    Union,
    
    /// Join results on common variables
    Join { join_vars: Vec<String> },
    
    /// Left join with fallback
    LeftJoin { join_vars: Vec<String> },
    
    /// Concatenate results in order
    Concatenate,
    
    /// Custom merging logic
    Custom { merger_id: String },
}

/// Result from federated query execution
#[derive(Debug, Clone)]
pub struct FederationResult {
    /// Merged query results
    pub results: serde_json::Value,
    
    /// Execution statistics
    pub stats: FederationStats,
    
    /// Warnings and non-fatal errors
    pub warnings: Vec<String>,
    
    /// Endpoint responses used in the result
    pub source_endpoints: HashSet<String>,
}

/// Federation execution statistics
#[derive(Debug, Clone)]
pub struct FederationStats {
    /// Total execution time
    pub total_time: Duration,
    
    /// Number of endpoints queried
    pub endpoints_queried: usize,
    
    /// Number of successful endpoint responses
    pub successful_responses: usize,
    
    /// Number of failed endpoint responses
    pub failed_responses: usize,
    
    /// Per-endpoint timing information
    pub endpoint_timings: HashMap<String, Duration>,
    
    /// Total result count
    pub total_results: usize,
    
    /// Cache hit information
    pub cache_hits: usize,
}

/// Trait for query routing strategies
#[async_trait]
pub trait QueryRouter: Send + Sync {
    /// Route a GraphQL query to appropriate endpoints
    async fn route_query(
        &self,
        query: &str,
        type_info: &HashMap<String, GraphQLTypeInfo>,
        endpoints: &HashMap<String, EndpointInfo>,
    ) -> Result<FederationPlan>;
}

/// Trait for result merging strategies
#[async_trait]
pub trait ResultMerger: Send + Sync {
    /// Merge results from multiple endpoints
    async fn merge_results(
        &self,
        fragments: Vec<(String, serde_json::Value)>,
        plan: &FederationPlan,
    ) -> Result<serde_json::Value>;
}

/// Trait for load balancing strategies
#[async_trait]
pub trait LoadBalancer: Send + Sync {
    /// Select the best endpoint from available options
    async fn select_endpoint(
        &self,
        candidates: &[String],
        endpoints: &HashMap<String, EndpointInfo>,
        health_monitor: &EndpointHealthMonitor,
    ) -> Option<String>;
}

/// Endpoint health monitoring
#[derive(Debug)]
pub struct EndpointHealthMonitor {
    /// Health status of each endpoint
    health_status: Arc<tokio::sync::RwLock<HashMap<String, EndpointHealth>>>,
    
    /// Health check configuration
    config: HealthCheckConfig,
}

/// Health status of an endpoint
#[derive(Debug, Clone)]
pub struct EndpointHealth {
    /// Whether the endpoint is currently healthy
    pub is_healthy: bool,
    
    /// Last successful response time
    pub last_success: Option<Instant>,
    
    /// Last failure time
    pub last_failure: Option<Instant>,
    
    /// Average response time (in milliseconds)
    pub avg_response_time: f64,
    
    /// Success rate (0.0 to 1.0)
    pub success_rate: f64,
    
    /// Consecutive failure count
    pub consecutive_failures: u32,
}

/// Health check configuration
#[derive(Debug, Clone)]
pub struct HealthCheckConfig {
    /// Interval between health checks (in seconds)
    pub check_interval: u64,
    
    /// Timeout for health check queries (in milliseconds)
    pub check_timeout: u64,
    
    /// Number of consecutive failures before marking unhealthy
    pub failure_threshold: u32,
    
    /// Number of consecutive successes before marking healthy
    pub success_threshold: u32,
    
    /// Simple SPARQL query for health checks
    pub health_query: String,
}

impl Default for FederationConfig {
    fn default() -> Self {
        Self {
            max_concurrent_queries: 10,
            query_timeout: 30000,      // 30 seconds
            federation_timeout: 60000, // 1 minute
            enable_caching: true,
            retry_config: RetryConfig::default(),
            enable_optimization: true,
            prefer_local: true,
            enable_parallel_execution: true,
        }
    }
}

impl Default for RetryConfig {
    fn default() -> Self {
        Self {
            max_retries: 3,
            initial_delay: 1000,       // 1 second
            backoff_multiplier: 2.0,
            max_delay: 30000,          // 30 seconds
            jitter: true,
        }
    }
}

impl Default for HealthCheckConfig {
    fn default() -> Self {
        Self {
            check_interval: 60,        // 1 minute
            check_timeout: 5000,       // 5 seconds
            failure_threshold: 3,
            success_threshold: 2,
            health_query: "ASK { ?s ?p ?o }".to_string(),
        }
    }
}

impl FederationManager {
    /// Create a new federation manager
    pub fn new(
        config: FederationConfig,
        router: Arc<dyn QueryRouter>,
        merger: Arc<dyn ResultMerger>,
        load_balancer: Arc<dyn LoadBalancer>,
    ) -> Result<Self> {
        let client = Client::builder()
            .timeout(Duration::from_millis(config.query_timeout))
            .build()
            .map_err(|e| OxiGraphQLError::http(e.to_string()))?;
        
        let health_monitor = Arc::new(EndpointHealthMonitor::new(HealthCheckConfig::default()));
        
        Ok(Self {
            endpoints: HashMap::new(),
            type_mappings: HashMap::new(),
            client,
            config,
            router,
            merger,
            load_balancer,
            health_monitor,
        })
    }

    /// Register a SPARQL endpoint
    pub async fn register_endpoint(&mut self, endpoint: EndpointInfo) -> Result<()> {
        let endpoint_id = endpoint.id.clone();
        
        // Initialize health monitoring for the endpoint
        self.health_monitor.add_endpoint(endpoint_id.clone(), EndpointHealth::new()).await;
        
        // Update type mappings
        for type_name in &endpoint.available_types {
            self.type_mappings
                .entry(type_name.clone())
                .or_insert_with(Vec::new)
                .push(endpoint_id.clone());
        }
        
        self.endpoints.insert(endpoint_id, endpoint);
        Ok(())
    }

    /// Remove an endpoint
    pub async fn remove_endpoint(&mut self, endpoint_id: &str) -> Result<()> {
        if let Some(endpoint) = self.endpoints.remove(endpoint_id) {
            // Remove from type mappings
            for type_name in &endpoint.available_types {
                if let Some(endpoints) = self.type_mappings.get_mut(type_name) {
                    endpoints.retain(|id| id != endpoint_id);
                    if endpoints.is_empty() {
                        self.type_mappings.remove(type_name);
                    }
                }
            }
            
            // Remove from health monitoring
            self.health_monitor.remove_endpoint(endpoint_id).await;
        }
        
        Ok(())
    }

    /// Execute a federated GraphQL query
    pub async fn execute_federated_query(
        &self,
        query: &str,
        type_info: &HashMap<String, GraphQLTypeInfo>,
    ) -> Result<FederationResult> {
        let start_time = Instant::now();
        
        // Generate federation plan
        let plan = self.router.route_query(query, type_info, &self.endpoints).await?;
        
        // Execute query fragments
        let fragment_results = self.execute_fragments(&plan).await?;
        
        // Merge results
        let merged_results = self.merger.merge_results(fragment_results.clone(), &plan).await?;
        
        // Collect statistics
        let total_time = start_time.elapsed();
        let stats = FederationStats {
            total_time,
            endpoints_queried: plan.fragments.len(),
            successful_responses: fragment_results.len(),
            failed_responses: plan.fragments.len() - fragment_results.len(),
            endpoint_timings: HashMap::new(), // Would be populated during execution
            total_results: self.count_results(&merged_results),
            cache_hits: 0, // Would be tracked during execution
        };
        
        Ok(FederationResult {
            results: merged_results,
            stats,
            warnings: Vec::new(),
            source_endpoints: fragment_results.iter()
                .map(|(endpoint_id, _)| endpoint_id.clone())
                .collect(),
        })
    }

    /// Execute query fragments across endpoints
    async fn execute_fragments(
        &self,
        plan: &FederationPlan,
    ) -> Result<Vec<(String, serde_json::Value)>> {
        let mut results = Vec::new();
        let mut futures = FuturesUnordered::new();
        
        // Start parallel execution for fragments without dependencies
        for fragment in &plan.fragments {
            if fragment.parallel_safe {
                let future = self.execute_fragment(fragment);
                futures.push(future);
            }
        }
        
        // Collect results from parallel execution
        while let Some(result) = futures.next().await {
            match result {
                Ok((endpoint_id, result_data)) => {
                    results.push((endpoint_id, result_data));
                }
                Err(e) => {
                    // Log error but continue with other fragments
                    tracing::warn!("Fragment execution failed: {}", e);
                }
            }
        }
        
        // Execute remaining fragments sequentially if needed
        // (This is a simplified implementation - a real implementation would
        //  handle dependencies and conditional execution)
        
        Ok(results)
    }

    /// Execute a single query fragment
    async fn execute_fragment(&self, fragment: &QueryFragment) -> Result<(String, serde_json::Value)> {
        let endpoint = self.endpoints.get(&fragment.endpoint_id)
            .ok_or_else(|| OxiGraphQLError::federation(format!(
                "Endpoint not found: {}",
                fragment.endpoint_id
            )))?;
        
        let response = self.execute_sparql_query(&endpoint.url, &fragment.query, &endpoint.auth).await?;
        
        let result_data: serde_json::Value = response.json().await
            .map_err(|e| OxiGraphQLError::serialization(e.to_string()))?;
        
        Ok((fragment.endpoint_id.clone(), result_data))
    }

    /// Execute a SPARQL query against an endpoint
    async fn execute_sparql_query(
        &self,
        endpoint_url: &str,
        query: &str,
        auth: &Option<AuthConfig>,
    ) -> Result<Response> {
        let mut request = self.client
            .post(endpoint_url)
            .header("Content-Type", "application/sparql-query")
            .header("Accept", "application/sparql-results+json")
            .body(query.to_string());
        
        // Add authentication if configured
        if let Some(auth_config) = auth {
            request = self.add_authentication(request, auth_config)?;
        }
        
        let response = timeout(
            Duration::from_millis(self.config.query_timeout),
            request.send()
        ).await
        .map_err(|_| OxiGraphQLError::federation("Query timeout".to_string()))?
        .map_err(|e| OxiGraphQLError::http(e.to_string()))?;
        
        if response.status().is_success() {
            Ok(response)
        } else {
            Err(OxiGraphQLError::federation(format!(
                "SPARQL query failed with status: {}",
                response.status()
            )))
        }
    }

    /// Add authentication to a request
    fn add_authentication(
        &self,
        mut request: reqwest::RequestBuilder,
        auth_config: &AuthConfig,
    ) -> Result<reqwest::RequestBuilder> {
        match &auth_config.auth_type {
            AuthType::Basic => {
                if let (Some(username), Some(password)) = (&auth_config.username, &auth_config.password) {
                    request = request.basic_auth(username, Some(password));
                }
            }
            AuthType::ApiKey => {
                if let Some(api_key) = &auth_config.api_key {
                    request = request.header("Authorization", format!("ApiKey {}", api_key));
                }
            }
            AuthType::OAuth => {
                if let Some(token) = &auth_config.token {
                    request = request.bearer_auth(token);
                }
            }
            _ => {}
        }
        
        // Add custom headers
        for (key, value) in &auth_config.headers {
            request = request.header(key, value);
        }
        
        Ok(request)
    }

    /// Count results in a JSON response
    fn count_results(&self, results: &serde_json::Value) -> usize {
        match results {
            serde_json::Value::Object(obj) => {
                if let Some(serde_json::Value::Object(results_obj)) = obj.get("results") {
                    if let Some(serde_json::Value::Array(bindings)) = results_obj.get("bindings") {
                        return bindings.len();
                    }
                }
                1
            }
            serde_json::Value::Array(arr) => arr.len(),
            _ => 1,
        }
    }

    /// Get federation statistics
    pub async fn get_federation_stats(&self) -> FederationStats {
        // This would return accumulated statistics
        FederationStats {
            total_time: Duration::default(),
            endpoints_queried: self.endpoints.len(),
            successful_responses: 0,
            failed_responses: 0,
            endpoint_timings: HashMap::new(),
            total_results: 0,
            cache_hits: 0,
        }
    }

    /// Get endpoint health status
    pub async fn get_endpoint_health(&self, endpoint_id: &str) -> Option<EndpointHealth> {
        self.health_monitor.get_health(endpoint_id).await
    }

    /// Start health monitoring for all endpoints
    pub async fn start_health_monitoring(&self) -> tokio::task::JoinHandle<()> {
        self.health_monitor.start_monitoring(self.endpoints.clone(), self.client.clone()).await
    }
}

impl EndpointHealthMonitor {
    /// Create a new health monitor
    pub fn new(config: HealthCheckConfig) -> Self {
        Self {
            health_status: Arc::new(tokio::sync::RwLock::new(HashMap::new())),
            config,
        }
    }

    /// Add an endpoint to monitor
    pub async fn add_endpoint(&self, endpoint_id: String, health: EndpointHealth) {
        let mut status = self.health_status.write().await;
        status.insert(endpoint_id, health);
    }

    /// Remove an endpoint from monitoring
    pub async fn remove_endpoint(&self, endpoint_id: &str) {
        let mut status = self.health_status.write().await;
        status.remove(endpoint_id);
    }

    /// Get health status for an endpoint
    pub async fn get_health(&self, endpoint_id: &str) -> Option<EndpointHealth> {
        let status = self.health_status.read().await;
        status.get(endpoint_id).cloned()
    }

    /// Start health monitoring task
    pub async fn start_monitoring(
        &self,
        endpoints: HashMap<String, EndpointInfo>,
        client: Client,
    ) -> tokio::task::JoinHandle<()> {
        let health_status = self.health_status.clone();
        let config = self.config.clone();
        
        tokio::spawn(async move {
            let mut interval = tokio::time::interval(Duration::from_secs(config.check_interval));
            
            loop {
                interval.tick().await;
                
                for (endpoint_id, endpoint_info) in &endpoints {
                    let start_time = Instant::now();
                    
                    let health_check_result = timeout(
                        Duration::from_millis(config.check_timeout),
                        client
                            .post(&endpoint_info.url)
                            .header("Content-Type", "application/sparql-query")
                            .header("Accept", "application/sparql-results+json")
                            .body(config.health_query.clone())
                            .send()
                    ).await;
                    
                    let is_success = health_check_result
                        .map(|r| r.map(|resp| resp.status().is_success()).unwrap_or(false))
                        .unwrap_or(false);
                    
                    let response_time = start_time.elapsed().as_millis() as f64;
                    
                    // Update health status
                    let mut status = health_status.write().await;
                    if let Some(health) = status.get_mut(endpoint_id) {
                        health.update(is_success, response_time);
                    }
                }
            }
        })
    }
}

impl EndpointHealth {
    /// Create a new endpoint health status
    pub fn new() -> Self {
        Self {
            is_healthy: true,
            last_success: None,
            last_failure: None,
            avg_response_time: 0.0,
            success_rate: 1.0,
            consecutive_failures: 0,
        }
    }

    /// Update health status based on a health check result
    pub fn update(&mut self, success: bool, response_time: f64) {
        let now = Instant::now();
        
        if success {
            self.last_success = Some(now);
            self.consecutive_failures = 0;
            self.is_healthy = true;
        } else {
            self.last_failure = Some(now);
            self.consecutive_failures += 1;
            if self.consecutive_failures >= 3 {
                self.is_healthy = false;
            }
        }
        
        // Update average response time (exponential moving average)
        if self.avg_response_time == 0.0 {
            self.avg_response_time = response_time;
        } else {
            self.avg_response_time = 0.8 * self.avg_response_time + 0.2 * response_time;
        }
        
        // Update success rate (would need more sophisticated tracking in practice)
        self.success_rate = if success { 1.0 } else { 0.0 };
    }
}

/// Default query router implementation
pub struct DefaultQueryRouter;

#[async_trait]
impl QueryRouter for DefaultQueryRouter {
    async fn route_query(
        &self,
        _query: &str,
        type_info: &HashMap<String, GraphQLTypeInfo>,
        endpoints: &HashMap<String, EndpointInfo>,
    ) -> Result<FederationPlan> {
        // Simplified routing: send query to all available endpoints
        let mut fragments = Vec::new();
        
        for (endpoint_id, endpoint) in endpoints {
            if !endpoint.available_types.is_empty() {
                fragments.push(QueryFragment {
                    id: format!("frag_{}", endpoint_id),
                    endpoint_id: endpoint_id.clone(),
                    query: "SELECT * WHERE { ?s ?p ?o } LIMIT 100".to_string(), // Simplified
                    result_vars: vec!["s".to_string(), "p".to_string(), "o".to_string()],
                    priority: endpoint.priority,
                    parallel_safe: true,
                });
            }
        }
        
        Ok(FederationPlan {
            fragments,
            dependencies: Vec::new(),
            merge_strategy: MergeStrategy::Union,
            estimated_time: Duration::from_millis(1000),
            estimated_size: 1000,
        })
    }
}

/// Default result merger implementation
pub struct DefaultResultMerger;

#[async_trait]
impl ResultMerger for DefaultResultMerger {
    async fn merge_results(
        &self,
        fragments: Vec<(String, serde_json::Value)>,
        _plan: &FederationPlan,
    ) -> Result<serde_json::Value> {
        // Simplified merging: union all results
        let mut all_bindings = Vec::new();
        
        for (_, result) in fragments {
            if let Some(bindings) = result
                .get("results")
                .and_then(|r| r.get("bindings"))
                .and_then(|b| b.as_array())
            {
                all_bindings.extend(bindings.clone());
            }
        }
        
        Ok(serde_json::json!({
            "results": {
                "bindings": all_bindings
            }
        }))
    }
}

/// Default load balancer implementation
pub struct DefaultLoadBalancer;

#[async_trait]
impl LoadBalancer for DefaultLoadBalancer {
    async fn select_endpoint(
        &self,
        candidates: &[String],
        endpoints: &HashMap<String, EndpointInfo>,
        health_monitor: &EndpointHealthMonitor,
    ) -> Option<String> {
        let mut best_endpoint = None;
        let mut best_priority = 0;
        
        for candidate in candidates {
            if let Some(endpoint) = endpoints.get(candidate) {
                if let Some(health) = health_monitor.get_health(candidate).await {
                    if health.is_healthy && endpoint.priority > best_priority {
                        best_endpoint = Some(candidate.clone());
                        best_priority = endpoint.priority;
                    }
                }
            }
        }
        
        best_endpoint
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_federation_config_default() {
        let config = FederationConfig::default();
        assert_eq!(config.max_concurrent_queries, 10);
        assert_eq!(config.query_timeout, 30000);
        assert!(config.enable_caching);
    }

    #[test]
    fn test_endpoint_info_creation() {
        let endpoint = EndpointInfo {
            id: "test".to_string(),
            url: "http://localhost:3030/sparql".to_string(),
            endpoint_type: EndpointType::Fuseki,
            datasets: HashSet::new(),
            available_types: HashSet::new(),
            capabilities: EndpointCapabilities {
                sparql_11: true,
                supports_update: false,
                supports_named_graphs: true,
                supports_federation: false,
                supports_full_text: false,
                supports_geospatial: false,
                supports_reasoning: false,
                max_complexity: None,
                rate_limit: None,
            },
            auth: None,
            priority: 100,
            metadata: EndpointMetadata {
                name: "Test Endpoint".to_string(),
                description: None,
                version: None,
                contact: None,
                license: None,
                custom: HashMap::new(),
            },
        };
        
        assert_eq!(endpoint.id, "test");
        assert!(endpoint.capabilities.sparql_11);
    }

    #[test]
    fn test_endpoint_health() {
        let mut health = EndpointHealth::new();
        assert!(health.is_healthy);
        assert_eq!(health.consecutive_failures, 0);
        
        health.update(false, 1000.0);
        assert_eq!(health.consecutive_failures, 1);
        assert!(health.is_healthy); // Still healthy after 1 failure
        
        health.update(false, 1000.0);
        health.update(false, 1000.0);
        assert!(!health.is_healthy); // Unhealthy after 3 failures
    }

    #[tokio::test]
    async fn test_federation_manager_creation() {
        let config = FederationConfig::default();
        let router = Arc::new(DefaultQueryRouter);
        let merger = Arc::new(DefaultResultMerger);
        let load_balancer = Arc::new(DefaultLoadBalancer);
        
        let manager = FederationManager::new(config, router, merger, load_balancer);
        assert!(manager.is_ok());
    }
}