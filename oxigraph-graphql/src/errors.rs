//! Error handling for the OxiGraph-GraphQL library
//! 
//! This module provides a comprehensive error type for all operations in the library,
//! with proper error conversion from dependent libraries.

use std::fmt;
use thiserror::Error;

/// Result type alias for the OxiGraph-GraphQL library
pub type Result<T> = std::result::Result<T, OxiGraphQLError>;

/// Comprehensive error type for OxiGraph-GraphQL operations
#[derive(Error, Debug)]
pub enum OxiGraphQLError {
    /// GraphQL schema generation errors
    #[error("Schema generation failed: {message}")]
    SchemaGeneration { message: String },

    /// GraphQL query parsing errors
    #[error("GraphQL query parsing failed: {message}")]
    QueryParsing { message: String },

    /// SPARQL query generation errors
    #[error("SPARQL query generation failed: {message}")]
    SparqlGeneration { message: String },

    /// SPARQL query execution errors
    #[error("SPARQL query execution failed: {message}")]
    SparqlExecution { message: String },

    /// Type mapping errors
    #[error("Type mapping failed: {message}")]
    TypeMapping { message: String },

    /// RDF parsing and processing errors
    #[error("RDF processing failed: {message}")]
    RdfProcessing { message: String },

    /// Ontology validation errors
    #[error("Ontology validation failed: {message}")]
    OntologyValidation { message: String },

    /// Cache operation errors
    #[error("Cache operation failed: {message}")]
    Cache { message: String },

    /// Federation errors
    #[error("Federation operation failed: {message}")]
    Federation { message: String },

    /// HTTP client errors for federated queries
    #[error("HTTP request failed: {message}")]
    Http { message: String },

    /// Configuration errors
    #[error("Configuration error: {message}")]
    Configuration { message: String },

    /// Serialization/deserialization errors
    #[error("Serialization failed: {message}")]
    Serialization { message: String },

    /// Resolver generation errors
    #[error("Resolver generation failed: {message}")]
    ResolverGeneration { message: String },

    /// Directive processing errors
    #[error("Directive processing failed: {message}")]
    DirectiveProcessing { message: String },

    /// Invalid operation errors
    #[error("Invalid operation: {message}")]
    InvalidOperation { message: String },

    /// Internal errors that shouldn't normally occur
    #[error("Internal error: {message}")]
    Internal { message: String },

    /// IO errors
    #[error("IO error: {source}")]
    Io {
        #[from]
        source: std::io::Error,
    },
}

impl OxiGraphQLError {
    /// Create a new schema generation error
    pub fn schema_generation<S: Into<String>>(message: S) -> Self {
        Self::SchemaGeneration {
            message: message.into(),
        }
    }

    /// Create a new query parsing error
    pub fn query_parsing<S: Into<String>>(message: S) -> Self {
        Self::QueryParsing {
            message: message.into(),
        }
    }

    /// Create a new SPARQL generation error
    pub fn sparql_generation<S: Into<String>>(message: S) -> Self {
        Self::SparqlGeneration {
            message: message.into(),
        }
    }

    /// Create a new SPARQL execution error
    pub fn sparql_execution<S: Into<String>>(message: S) -> Self {
        Self::SparqlExecution {
            message: message.into(),
        }
    }

    /// Create a new type mapping error
    pub fn type_mapping<S: Into<String>>(message: S) -> Self {
        Self::TypeMapping {
            message: message.into(),
        }
    }

    /// Create a new RDF processing error
    pub fn rdf_processing<S: Into<String>>(message: S) -> Self {
        Self::RdfProcessing {
            message: message.into(),
        }
    }

    /// Create a new ontology validation error
    pub fn ontology_validation<S: Into<String>>(message: S) -> Self {
        Self::OntologyValidation {
            message: message.into(),
        }
    }

    /// Create a new cache error
    pub fn cache<S: Into<String>>(message: S) -> Self {
        Self::Cache {
            message: message.into(),
        }
    }

    /// Create a new federation error
    pub fn federation<S: Into<String>>(message: S) -> Self {
        Self::Federation {
            message: message.into(),
        }
    }

    /// Create a new HTTP error
    pub fn http<S: Into<String>>(message: S) -> Self {
        Self::Http {
            message: message.into(),
        }
    }

    /// Create a new configuration error
    pub fn configuration<S: Into<String>>(message: S) -> Self {
        Self::Configuration {
            message: message.into(),
        }
    }

    /// Create a new serialization error
    pub fn serialization<S: Into<String>>(message: S) -> Self {
        Self::Serialization {
            message: message.into(),
        }
    }

    /// Create a new resolver generation error
    pub fn resolver_generation<S: Into<String>>(message: S) -> Self {
        Self::ResolverGeneration {
            message: message.into(),
        }
    }

    /// Create a new directive processing error
    pub fn directive_processing<S: Into<String>>(message: S) -> Self {
        Self::DirectiveProcessing {
            message: message.into(),
        }
    }

    /// Create a new invalid operation error
    pub fn invalid_operation<S: Into<String>>(message: S) -> Self {
        Self::InvalidOperation {
            message: message.into(),
        }
    }

    /// Create a new internal error
    pub fn internal<S: Into<String>>(message: S) -> Self {
        Self::Internal {
            message: message.into(),
        }
    }
}

// Error conversions from dependent libraries

impl From<oxigraph::store::StoreError> for OxiGraphQLError {
    fn from(error: oxigraph::store::StoreError) -> Self {
        Self::SparqlExecution {
            message: format!("OxiGraph store error: {}", error),
        }
    }
}

impl From<oxigraph::sparql::QueryError> for OxiGraphQLError {
    fn from(error: oxigraph::sparql::QueryError) -> Self {
        Self::SparqlExecution {
            message: format!("SPARQL query error: {}", error),
        }
    }
}

impl From<async_graphql::Error> for OxiGraphQLError {
    fn from(error: async_graphql::Error) -> Self {
        Self::QueryParsing {
            message: format!("GraphQL error: {}", error),
        }
    }
}

impl From<async_graphql::parser::Error> for OxiGraphQLError {
    fn from(error: async_graphql::parser::Error) -> Self {
        Self::QueryParsing {
            message: format!("GraphQL parser error: {}", error),
        }
    }
}

impl From<spargebra::ParseError> for OxiGraphQLError {
    fn from(error: spargebra::ParseError) -> Self {
        Self::SparqlGeneration {
            message: format!("SPARQL algebra parsing error: {}", error),
        }
    }
}

impl From<reqwest::Error> for OxiGraphQLError {
    fn from(error: reqwest::Error) -> Self {
        Self::Http {
            message: format!("HTTP client error: {}", error),
        }
    }
}

impl From<serde_json::Error> for OxiGraphQLError {
    fn from(error: serde_json::Error) -> Self {
        Self::Serialization {
            message: format!("JSON serialization error: {}", error),
        }
    }
}

impl From<sophia::api::parser::TripleError> for OxiGraphQLError {
    fn from(error: sophia::api::parser::TripleError) -> Self {
        Self::RdfProcessing {
            message: format!("RDF parsing error: {}", error),
        }
    }
}

impl From<sophia::api::serializer::TripleError> for OxiGraphQLError {
    fn from(error: sophia::api::serializer::TripleError) -> Self {
        Self::RdfProcessing {
            message: format!("RDF serialization error: {}", error),
        }
    }
}

// Convert to async-graphql::Error for GraphQL responses
impl From<OxiGraphQLError> for async_graphql::Error {
    fn from(error: OxiGraphQLError) -> Self {
        async_graphql::Error::new(error.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_error_creation() {
        let error = OxiGraphQLError::schema_generation("Test schema error");
        assert!(error.to_string().contains("Test schema error"));
    }

    #[test]
    fn test_error_from_io() {
        let io_error = std::io::Error::new(std::io::ErrorKind::NotFound, "File not found");
        let error: OxiGraphQLError = io_error.into();
        match error {
            OxiGraphQLError::Io { .. } => (),
            _ => panic!("Expected IO error"),
        }
    }

    #[test]
    fn test_error_to_graphql() {
        let error = OxiGraphQLError::query_parsing("Invalid GraphQL");
        let graphql_error: async_graphql::Error = error.into();
        assert!(graphql_error.message.contains("Invalid GraphQL"));
    }
}