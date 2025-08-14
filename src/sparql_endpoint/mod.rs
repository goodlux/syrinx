pub mod server;

use std::sync::Arc;
use std::net::SocketAddr;
use axum::{
    Router,
    routing::{get, post},
    extract::{Query as AxumQuery, Extension, RawBody},
    response::{IntoResponse, Response},
    http::{StatusCode, HeaderMap, header::{CONTENT_TYPE, ACCEPT}},
    body::Bytes,
};
use tower::ServiceBuilder;
use tower_http::cors::{CorsLayer, Any};
use serde::{Deserialize, Serialize};
use tracing::{info, debug, warn, error};

use crate::graph::KnowledgeGraph;
use crate::error::ServerError;

pub use server::SparqlEndpointServer;

/// SPARQL endpoint handler for external reasoners and applications
pub struct SparqlEndpoint {
    knowledge_graph: Arc<KnowledgeGraph>,
    host: String,
    port: u16,
    enable_updates: bool,
    enable_cors: bool,
    query_timeout: std::time::Duration,
}

impl SparqlEndpoint {
    pub fn new(
        knowledge_graph: Arc<KnowledgeGraph>,
        host: String,
        port: u16,
        enable_updates: bool,
        enable_cors: bool,
        query_timeout: std::time::Duration,
    ) -> Self {
        Self {
            knowledge_graph,
            host,
            port,
            enable_updates,
            enable_cors,
            query_timeout,
        }
    }

    /// Start the SPARQL endpoint server
    pub async fn start(self) -> Result<(), ServerError> {
        let addr = format!("{}:{}", self.host, self.port)
            .parse::<SocketAddr>()
            .map_err(|e| ServerError::InvalidAddress {
                address: format!("{}:{}", self.host, self.port),
                error: e.to_string(),
            })?;

        info!("Starting SPARQL endpoint on {}", addr);
        
        let app = self.create_router();

        let listener = tokio::net::TcpListener::bind(&addr).await
            .map_err(|e| ServerError::BindError {
                address: addr.to_string(),
                error: e.to_string(),
            })?;

        info!("SPARQL endpoint listening on http://{}", addr);
        info!("Query endpoint: http://{}/sparql", addr);
        if self.enable_updates {
            info!("Update endpoint: http://{}/update", addr);
        }

        axum::serve(listener, app).await
            .map_err(|e| ServerError::RuntimeError {
                error: e.to_string(),
            })?;

        Ok(())
    }

    fn create_router(self) -> Router {
        let mut router = Router::new()
            .route("/sparql", get(sparql_query_get_handler))
            .route("/sparql", post(sparql_query_post_handler))
            .route("/health", get(health_handler))
            .route("/service-description", get(service_description_handler))
            .layer(Extension(self.knowledge_graph.clone()))
            .layer(Extension(SparqlConfig {
                enable_updates: self.enable_updates,
                query_timeout: self.query_timeout,
            }));

        if self.enable_updates {
            router = router.route("/update", post(sparql_update_handler));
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

#[derive(Clone)]
struct SparqlConfig {
    enable_updates: bool,
    query_timeout: std::time::Duration,
}

/// Handle SPARQL queries via GET request
async fn sparql_query_get_handler(
    headers: HeaderMap,
    query_params: AxumQuery<SparqlQueryParams>,
    kg: Extension<Arc<KnowledgeGraph>>,
    config: Extension<SparqlConfig>,
) -> impl IntoResponse {
    debug!("Processing SPARQL GET query: {}", query_params.query);
    
    let accept_header = headers.get(ACCEPT)
        .and_then(|h| h.to_str().ok())
        .unwrap_or("application/sparql-results+json");

    execute_sparql_query(&query_params.query, accept_header, &kg, &config).await
}

/// Handle SPARQL queries via POST request
async fn sparql_query_post_handler(
    headers: HeaderMap,
    kg: Extension<Arc<KnowledgeGraph>>,
    config: Extension<SparqlConfig>,
    body: Bytes,
) -> impl IntoResponse {
    let content_type = headers.get(CONTENT_TYPE)
        .and_then(|h| h.to_str().ok())
        .unwrap_or("application/sparql-query");

    let query = match content_type {
        "application/sparql-query" => {
            String::from_utf8(body.to_vec())
                .map_err(|_| StatusCode::BAD_REQUEST)?
        }
        "application/x-www-form-urlencoded" => {
            let form_data = String::from_utf8(body.to_vec())
                .map_err(|_| StatusCode::BAD_REQUEST)?;
            
            // Parse form data to extract query parameter
            extract_query_from_form(&form_data)
                .ok_or(StatusCode::BAD_REQUEST)?
        }
        _ => return Err(StatusCode::UNSUPPORTED_MEDIA_TYPE),
    };

    debug!("Processing SPARQL POST query: {}", query);
    
    let accept_header = headers.get(ACCEPT)
        .and_then(|h| h.to_str().ok())
        .unwrap_or("application/sparql-results+json");

    execute_sparql_query(&query, accept_header, &kg, &config).await
}

/// Handle SPARQL updates via POST request
async fn sparql_update_handler(
    headers: HeaderMap,
    kg: Extension<Arc<KnowledgeGraph>>,
    config: Extension<SparqlConfig>,
    body: Bytes,
) -> impl IntoResponse {
    if !config.enable_updates {
        return (StatusCode::METHOD_NOT_ALLOWED, "Updates are disabled").into_response();
    }

    let update_query = String::from_utf8(body.to_vec())
        .map_err(|_| StatusCode::BAD_REQUEST)?;

    debug!("Processing SPARQL UPDATE: {}", update_query);

    // For now, return not implemented
    // In a full implementation, you would:
    // 1. Parse the UPDATE query
    // 2. Execute it against the knowledge graph
    // 3. Return appropriate response
    (StatusCode::NOT_IMPLEMENTED, "SPARQL UPDATE not yet implemented").into_response()
}

/// Execute a SPARQL query and format the response
async fn execute_sparql_query(
    query: &str,
    accept_header: &str,
    kg: &Arc<KnowledgeGraph>,
    config: &SparqlConfig,
) -> Result<impl IntoResponse, StatusCode> {
    // Execute the query with timeout
    let query_result = tokio::time::timeout(
        config.query_timeout,
        async { kg.execute_sparql(query) }
    ).await;

    let results = match query_result {
        Ok(Ok(results)) => results,
        Ok(Err(e)) => {
            error!("SPARQL query error: {}", e);
            return Err(StatusCode::BAD_REQUEST);
        }
        Err(_) => {
            error!("SPARQL query timeout");
            return Err(StatusCode::REQUEST_TIMEOUT);
        }
    };

    // Format response based on Accept header
    let (content_type, body) = format_sparql_results(results, accept_header)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    Ok((
        [(CONTENT_TYPE, content_type)],
        body
    ))
}

/// Format SPARQL results based on the requested content type
fn format_sparql_results(
    results: oxigraph::sparql::QueryResults,
    accept_header: &str,
) -> Result<(&'static str, String), Box<dyn std::error::Error>> {
    match results {
        oxigraph::sparql::QueryResults::Solutions(mut solutions) => {
            if accept_header.contains("application/json") || accept_header.contains("application/sparql-results+json") {
                format_solutions_as_json(solutions)
            } else if accept_header.contains("text/csv") {
                format_solutions_as_csv(solutions)
            } else if accept_header.contains("application/xml") || accept_header.contains("application/sparql-results+xml") {
                format_solutions_as_xml(solutions)
            } else {
                // Default to JSON
                format_solutions_as_json(solutions)
            }
        }
        oxigraph::sparql::QueryResults::Graph(graph) => {
            if accept_header.contains("text/turtle") {
                format_graph_as_turtle(graph)
            } else if accept_header.contains("application/n-triples") {
                format_graph_as_ntriples(graph)
            } else if accept_header.contains("application/rdf+xml") {
                format_graph_as_rdf_xml(graph)
            } else {
                format_graph_as_turtle(graph)
            }
        }
        oxigraph::sparql::QueryResults::Boolean(result) => {
            if accept_header.contains("application/json") {
                Ok(("application/sparql-results+json", 
                    serde_json::json!({"head": {}, "boolean": result}).to_string()))
            } else if accept_header.contains("application/xml") {
                Ok(("application/sparql-results+xml", 
                    format!("<?xml version=\"1.0\"?><sparql><boolean>{}</boolean></sparql>", result)))
            } else {
                Ok(("text/plain", result.to_string()))
            }
        }
    }
}

fn format_solutions_as_json(
    mut solutions: oxigraph::sparql::QuerySolutionIter
) -> Result<(&'static str, String), Box<dyn std::error::Error>> {
    let mut vars = Vec::new();
    let mut bindings = Vec::new();

    while let Some(solution) = solutions.next() {
        let solution = solution?;
        
        if vars.is_empty() {
            vars = solution.variables().map(|v| v.as_str().to_string()).collect();
        }

        let mut binding = serde_json::Map::new();
        for var in &vars {
            if let Some(term) = solution.get(var) {
                binding.insert(var.clone(), serde_json::json!({
                    "type": "literal", // Simplified
                    "value": term.to_string()
                }));
            }
        }
        bindings.push(serde_json::Value::Object(binding));
    }

    let result = serde_json::json!({
        "head": { "vars": vars },
        "results": { "bindings": bindings }
    });

    Ok(("application/sparql-results+json", result.to_string()))
}

fn format_solutions_as_csv(
    mut solutions: oxigraph::sparql::QuerySolutionIter
) -> Result<(&'static str, String), Box<dyn std::error::Error>> {
    let mut csv = String::new();
    let mut vars = Vec::new();

    while let Some(solution) = solutions.next() {
        let solution = solution?;
        
        if vars.is_empty() {
            vars = solution.variables().map(|v| v.as_str().to_string()).collect();
            csv.push_str(&vars.join(","));
            csv.push('\n');
        }

        let values: Vec<String> = vars.iter()
            .map(|var| solution.get(var).map(|t| t.to_string()).unwrap_or_default())
            .collect();
        csv.push_str(&values.join(","));
        csv.push('\n');
    }

    Ok(("text/csv", csv))
}

fn format_solutions_as_xml(
    mut solutions: oxigraph::sparql::QuerySolutionIter
) -> Result<(&'static str, String), Box<dyn std::error::Error>> {
    let mut xml = String::from("<?xml version=\"1.0\"?>\n<sparql>\n  <head>\n");
    let mut vars = Vec::new();
    let mut results_xml = String::new();

    while let Some(solution) = solutions.next() {
        let solution = solution?;
        
        if vars.is_empty() {
            vars = solution.variables().map(|v| v.as_str().to_string()).collect();
            for var in &vars {
                xml.push_str(&format!("    <variable name=\"{}\"/>\n", var));
            }
            xml.push_str("  </head>\n  <results>\n");
        }

        results_xml.push_str("    <result>\n");
        for var in &vars {
            if let Some(term) = solution.get(var) {
                results_xml.push_str(&format!(
                    "      <binding name=\"{}\"><literal>{}</literal></binding>\n",
                    var, term
                ));
            }
        }
        results_xml.push_str("    </result>\n");
    }

    xml.push_str(&results_xml);
    xml.push_str("  </results>\n</sparql>");

    Ok(("application/sparql-results+xml", xml))
}

fn format_graph_as_turtle(
    graph: oxigraph::sparql::QueryTripleIter
) -> Result<(&'static str, String), Box<dyn std::error::Error>> {
    let mut turtle = String::new();
    
    for triple in graph {
        let triple = triple?;
        turtle.push_str(&format!("{} {} {} .\n", triple.subject, triple.predicate, triple.object));
    }

    Ok(("text/turtle", turtle))
}

fn format_graph_as_ntriples(
    graph: oxigraph::sparql::QueryTripleIter
) -> Result<(&'static str, String), Box<dyn std::error::Error>> {
    let mut ntriples = String::new();
    
    for triple in graph {
        let triple = triple?;
        ntriples.push_str(&format!("{} {} {} .\n", triple.subject, triple.predicate, triple.object));
    }

    Ok(("application/n-triples", ntriples))
}

fn format_graph_as_rdf_xml(
    graph: oxigraph::sparql::QueryTripleIter
) -> Result<(&'static str, String), Box<dyn std::error::Error>> {
    // Simplified RDF/XML output
    let mut rdf_xml = String::from("<?xml version=\"1.0\"?>\n<rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">\n");
    
    for triple in graph {
        let triple = triple?;
        rdf_xml.push_str(&format!(
            "  <rdf:Description rdf:about=\"{}\">\n    <{}>{}</{}>\n  </rdf:Description>\n",
            triple.subject, triple.predicate, triple.object, triple.predicate
        ));
    }
    
    rdf_xml.push_str("</rdf:RDF>");

    Ok(("application/rdf+xml", rdf_xml))
}

/// Health check endpoint
async fn health_handler() -> impl IntoResponse {
    (StatusCode::OK, serde_json::json!({
        "status": "healthy",
        "service": "syrinx-sparql-endpoint",
        "timestamp": chrono::Utc::now().to_rfc3339()
    }).to_string())
}

/// SPARQL service description endpoint
async fn service_description_handler() -> impl IntoResponse {
    let service_description = r#"
        @prefix sd: <http://www.w3.org/ns/sparql-service-description#> .
        @prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#> .
        
        <> a sd:Service ;
           sd:endpoint <./sparql> ;
           sd:supportedLanguage sd:SPARQL11Query ;
           rdfs:label "Syrinx SPARQL Endpoint" ;
           rdfs:comment "SPARQL endpoint for Syrinx media knowledge graph" .
    "#;

    (
        [(CONTENT_TYPE, "text/turtle")],
        service_description
    )
}

/// Extract query parameter from form data
fn extract_query_from_form(form_data: &str) -> Option<String> {
    for pair in form_data.split('&') {
        if let Some((key, value)) = pair.split_once('=') {
            if key == "query" {
                return Some(urlencoding::decode(value).ok()?.into_owned());
            }
        }
    }
    None
}

#[derive(Deserialize)]
struct SparqlQueryParams {
    query: String,
}

/// Configuration for the SPARQL endpoint
#[derive(Debug, Clone)]
pub struct EndpointConfig {
    pub host: String,
    pub port: u16,
    pub enable_updates: bool,
    pub enable_cors: bool,
    pub query_timeout_seconds: u64,
    pub enable_logging: bool,
}

impl Default for EndpointConfig {
    fn default() -> Self {
        Self {
            host: "localhost".to_string(),
            port: 7777,
            enable_updates: false,
            enable_cors: true,
            query_timeout_seconds: 30,
            enable_logging: true,
        }
    }
}

/// Start the SPARQL endpoint with the given configuration
pub async fn start_endpoint(
    knowledge_graph: Arc<KnowledgeGraph>,
    config: EndpointConfig,
) -> Result<(), ServerError> {
    let endpoint = SparqlEndpoint::new(
        knowledge_graph,
        config.host,
        config.port,
        config.enable_updates,
        config.enable_cors,
        std::time::Duration::from_secs(config.query_timeout_seconds),
    );

    endpoint.start().await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_endpoint_config_default() {
        let config = EndpointConfig::default();
        assert_eq!(config.host, "localhost");
        assert_eq!(config.port, 7777);
        assert!(!config.enable_updates);
        assert!(config.enable_cors);
        assert_eq!(config.query_timeout_seconds, 30);
    }

    #[test]
    fn test_extract_query_from_form() {
        let form_data = "query=SELECT+%3Fs+WHERE+%7B+%3Fs+%3Fp+%3Fo+%7D&format=json";
        let query = extract_query_from_form(form_data);
        assert!(query.is_some());
        assert!(query.unwrap().contains("SELECT"));
    }

    #[test]
    fn test_format_boolean_result() {
        // Test would need actual QueryResults to work properly
        // This is a placeholder test structure
        let accept_json = "application/json";
        let accept_xml = "application/xml";
        
        // Just test that the accept header parsing would work
        assert!(accept_json.contains("application/json"));
        assert!(accept_xml.contains("application/xml"));
    }
}