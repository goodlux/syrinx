pub mod graphql_schema;

use std::sync::Arc;
use std::net::SocketAddr;
use axum::{
    Router,
    routing::{get, post},
    extract::{Extension, Path as AxumPath},
    response::{Html, IntoResponse},
    http::{StatusCode, header::CONTENT_TYPE},
    Json,
};
use async_graphql::{Schema, EmptyMutation, EmptySubscription, http::GraphiQLSource};
use async_graphql_axum::{GraphQLRequest, GraphQLResponse};
use tower::ServiceBuilder;
use tower_http::cors::{CorsLayer, Any};
use serde_json::Value;
use tracing::{info, error, debug};

use crate::graph::KnowledgeGraph;
use crate::query::QueryEngine;
use crate::error::ServerError;

pub use graphql_schema::{Query, SyrinxSchema, create_schema};

/// GraphQL server for Syrinx media knowledge graph
pub struct GraphQLServer {
    schema: SyrinxSchema,
    host: String,
    port: u16,
    enable_playground: bool,
    enable_cors: bool,
}

impl GraphQLServer {
    pub fn new(
        knowledge_graph: Arc<KnowledgeGraph>,
        query_engine: Arc<QueryEngine>,
        host: String,
        port: u16,
        enable_playground: bool,
        enable_cors: bool,
    ) -> Self {
        let schema = create_schema(knowledge_graph, query_engine);
        
        Self {
            schema,
            host,
            port,
            enable_playground,
            enable_cors,
        }
    }

    /// Start the GraphQL server
    pub async fn start(self) -> Result<(), ServerError> {
        let addr = format!("{}:{}", self.host, self.port)
            .parse::<SocketAddr>()
            .map_err(|e| ServerError::InvalidAddress {
                address: format!("{}:{}", self.host, self.port),
                error: e.to_string(),
            })?;

        info!("Starting GraphQL server on {}", addr);

        let app = self.create_router();

        let listener = tokio::net::TcpListener::bind(&addr).await
            .map_err(|e| ServerError::BindError {
                address: addr.to_string(),
                error: e.to_string(),
            })?;

        info!("GraphQL server listening on http://{}", addr);
        if self.enable_playground {
            info!("GraphQL Playground available at http://{}/playground", addr);
        }

        axum::serve(listener, app).await
            .map_err(|e| ServerError::RuntimeError {
                error: e.to_string(),
            })?;

        Ok(())
    }

    fn create_router(self) -> Router {
        let mut router = Router::new()
            .route("/", post(graphql_handler))
            .route("/", get(graphql_playground_handler))
            .route("/health", get(health_handler))
            .route("/schema", get(schema_handler))
            .layer(Extension(self.schema));

        if self.enable_playground {
            router = router.route("/playground", get(playground_handler));
        }

        if self.enable_cors {
            router = router.layer(
                ServiceBuilder::new().layer(
                    CorsLayer::new()
                        .allow_origin(Any)
                        .allow_headers(Any)
                        .allow_methods(Any)
                )
            );
        }

        router
    }

    pub fn get_address(&self) -> String {
        format!("{}:{}", self.host, self.port)
    }
}

/// GraphQL query handler
async fn graphql_handler(
    schema: Extension<SyrinxSchema>,
    req: GraphQLRequest,
) -> GraphQLResponse {
    debug!("Processing GraphQL request");
    schema.execute(req.into_inner()).await.into()
}

/// GraphQL playground handler (for GET requests to /)
async fn graphql_playground_handler() -> impl IntoResponse {
    Html(GraphiQLSource::build().endpoint("/").finish())
}

/// Dedicated playground handler
async fn playground_handler() -> impl IntoResponse {
    Html(GraphiQLSource::build().endpoint("/").finish())
}

/// Health check endpoint
async fn health_handler(schema: Extension<SyrinxSchema>) -> impl IntoResponse {
    // Simple health check - could be enhanced with more sophisticated checks
    let health_query = "{ __schema { queryType { name } } }";
    
    match schema.execute(health_query).await.errors.is_empty() {
        true => (StatusCode::OK, Json(serde_json::json!({
            "status": "healthy",
            "service": "syrinx-graphql",
            "timestamp": chrono::Utc::now().to_rfc3339()
        }))),
        false => (StatusCode::SERVICE_UNAVAILABLE, Json(serde_json::json!({
            "status": "unhealthy",
            "service": "syrinx-graphql",
            "timestamp": chrono::Utc::now().to_rfc3339()
        })))
    }
}

/// Schema introspection endpoint
async fn schema_handler(schema: Extension<SyrinxSchema>) -> impl IntoResponse {
    let introspection_query = r#"
        query IntrospectionQuery {
            __schema {
                queryType { name }
                mutationType { name }
                subscriptionType { name }
                types {
                    ...FullType
                }
                directives {
                    name
                    description
                    locations
                    args {
                        ...InputValue
                    }
                }
            }
        }

        fragment FullType on __Type {
            kind
            name
            description
            fields(includeDeprecated: true) {
                name
                description
                args {
                    ...InputValue
                }
                type {
                    ...TypeRef
                }
                isDeprecated
                deprecationReason
            }
            inputFields {
                ...InputValue
            }
            interfaces {
                ...TypeRef
            }
            enumValues(includeDeprecated: true) {
                name
                description
                isDeprecated
                deprecationReason
            }
            possibleTypes {
                ...TypeRef
            }
        }

        fragment InputValue on __InputValue {
            name
            description
            type { ...TypeRef }
            defaultValue
        }

        fragment TypeRef on __Type {
            kind
            name
            ofType {
                kind
                name
                ofType {
                    kind
                    name
                    ofType {
                        kind
                        name
                        ofType {
                            kind
                            name
                            ofType {
                                kind
                                name
                                ofType {
                                    kind
                                    name
                                    ofType {
                                        kind
                                        name
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    "#;

    let result = schema.execute(introspection_query).await;
    
    (
        [(CONTENT_TYPE, "application/json")],
        Json(result.data)
    )
}

/// Configuration for the GraphQL server
#[derive(Debug, Clone)]
pub struct ServerConfig {
    pub host: String,
    pub port: u16,
    pub enable_playground: bool,
    pub enable_cors: bool,
    pub enable_introspection: bool,
    pub max_query_complexity: Option<usize>,
    pub max_query_depth: Option<usize>,
    pub enable_query_tracing: bool,
}

impl Default for ServerConfig {
    fn default() -> Self {
        Self {
            host: "localhost".to_string(),
            port: 4000,
            enable_playground: true,
            enable_cors: true,
            enable_introspection: true,
            max_query_complexity: Some(100),
            max_query_depth: Some(10),
            enable_query_tracing: false,
        }
    }
}

/// Start the GraphQL server with the given configuration
pub async fn start_server(
    knowledge_graph: Arc<KnowledgeGraph>,
    query_engine: Arc<QueryEngine>,
    config: ServerConfig,
) -> Result<(), ServerError> {
    let server = GraphQLServer::new(
        knowledge_graph,
        query_engine,
        config.host,
        config.port,
        config.enable_playground,
        config.enable_cors,
    );

    server.start().await
}

/// Development server with default configuration
pub async fn start_dev_server(
    knowledge_graph: Arc<KnowledgeGraph>,
    query_engine: Arc<QueryEngine>,
    port: Option<u16>,
) -> Result<(), ServerError> {
    let config = ServerConfig {
        port: port.unwrap_or(4000),
        enable_playground: true,
        enable_cors: true,
        enable_introspection: true,
        enable_query_tracing: true,
        ..Default::default()
    };

    start_server(knowledge_graph, query_engine, config).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;
    use tokio::time::timeout;

    #[test]
    fn test_server_config_default() {
        let config = ServerConfig::default();
        assert_eq!(config.host, "localhost");
        assert_eq!(config.port, 4000);
        assert!(config.enable_playground);
        assert!(config.enable_cors);
    }

    #[test]
    fn test_server_address_formatting() {
        let config = ServerConfig {
            host: "0.0.0.0".to_string(),
            port: 8080,
            ..Default::default()
        };
        
        // Test would need actual server instance to test get_address()
        assert_eq!(format!("{}:{}", config.host, config.port), "0.0.0.0:8080");
    }

    // Integration tests would go here that actually start a server
    // and test the GraphQL endpoints
}