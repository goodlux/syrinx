//! Enriched GraphQL Schema with Semantic Directives
//! 
//! This module provides an enriched GraphQL schema that includes semantic mapping
//! directives for bridging GraphQL types with RDF ontologies. The enriched schema
//! extends the standard GraphQL schema with custom directives like @class, @property,
//! @context, and @datatype.

use std::collections::HashMap;
use async_graphql::{Schema, SDLExportOptions, EmptyMutation, EmptySubscription};
use async_graphql::dynamic::{Schema as DynamicSchema, SchemaBuilder, TypeRef};
use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
use oxigraph::{NamedNode, Literal};

use crate::errors::{OxiGraphQLError, Result};

/// An enriched GraphQL schema containing semantic mapping directives
#[derive(Debug, Clone)]
pub struct EnrichedSchema {
    /// The underlying GraphQL schema
    pub schema: DynamicSchema,
    
    /// Semantic directives for types and fields
    pub directives: EnrichedDirectives,
    
    /// Namespace prefixes used in the schema
    pub namespace_prefixes: IndexMap<String, String>,
    
    /// Schema metadata
    pub metadata: SchemaMetadata,
}

/// Metadata about the enriched schema
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SchemaMetadata {
    /// Schema version
    pub version: String,
    
    /// Generation timestamp
    pub generated_at: chrono::DateTime<chrono::Utc>,
    
    /// Source ontology information
    pub source_ontologies: Vec<OntologyInfo>,
    
    /// Schema statistics
    pub statistics: SchemaStatistics,
}

/// Information about a source ontology
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OntologyInfo {
    /// Ontology URI
    pub uri: String,
    
    /// Ontology version
    pub version: Option<String>,
    
    /// Number of classes mapped
    pub classes_count: usize,
    
    /// Number of properties mapped
    pub properties_count: usize,
}

/// Schema generation statistics
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SchemaStatistics {
    /// Total number of GraphQL types
    pub types_count: usize,
    
    /// Total number of GraphQL fields
    pub fields_count: usize,
    
    /// Total number of semantic directives
    pub directives_count: usize,
    
    /// Number of interfaces
    pub interfaces_count: usize,
    
    /// Number of unions
    pub unions_count: usize,
    
    /// Number of enums
    pub enums_count: usize,
}

/// Container for all semantic directives in the schema
#[derive(Debug, Clone, Default)]
pub struct EnrichedDirectives {
    /// Type-level class mappings (@class directive)
    pub class_mappings: HashMap<String, ClassDirective>,
    
    /// Field-level property mappings (@property directive)
    pub property_mappings: HashMap<String, PropertyDirective>,
    
    /// Context definitions (@context directive)
    pub context_mappings: HashMap<String, ContextDirective>,
    
    /// Datatype mappings (@datatype directive)
    pub datatype_mappings: HashMap<String, DatatypeDirective>,
    
    /// Custom semantic directives
    pub custom_directives: HashMap<String, CustomDirective>,
}

/// @class directive mapping a GraphQL type to an RDF class
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClassDirective {
    /// The RDF class URI
    pub uri: String,
    
    /// Optional subclass relationships
    pub subclass_of: Vec<String>,
    
    /// Whether this is an abstract class (interface in GraphQL)
    pub abstract_class: bool,
    
    /// Additional class annotations
    pub annotations: HashMap<String, String>,
}

/// @property directive mapping a GraphQL field to an RDF property
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PropertyDirective {
    /// The RDF property URI
    pub uri: String,
    
    /// Domain restriction (expected subject type)
    pub domain: Option<String>,
    
    /// Range restriction (expected object type)
    pub range: Option<String>,
    
    /// Property characteristics
    pub functional: bool,
    pub inverse_functional: bool,
    pub transitive: bool,
    pub symmetric: bool,
    
    /// Inverse property URI
    pub inverse_of: Option<String>,
    
    /// Additional property annotations
    pub annotations: HashMap<String, String>,
}

/// @context directive for JSON-LD context definitions
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContextDirective {
    /// JSON-LD context as a map
    pub context: IndexMap<String, serde_json::Value>,
    
    /// Base URI for relative terms
    pub base: Option<String>,
    
    /// Vocabulary URI
    pub vocab: Option<String>,
}

/// @datatype directive for custom scalar type mappings
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DatatypeDirective {
    /// The RDF datatype URI
    pub uri: String,
    
    /// GraphQL scalar type name
    pub scalar_type: String,
    
    /// Serialization format
    pub format: Option<String>,
    
    /// Validation pattern (regex)
    pub pattern: Option<String>,
}

/// Custom semantic directive
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CustomDirective {
    /// Directive name
    pub name: String,
    
    /// Directive arguments
    pub arguments: HashMap<String, serde_json::Value>,
    
    /// Applicable locations (FIELD, TYPE, etc.)
    pub locations: Vec<String>,
}

impl EnrichedSchema {
    /// Create a new enriched schema
    pub fn new(
        schema: DynamicSchema,
        directives: EnrichedDirectives,
        namespace_prefixes: IndexMap<String, String>,
    ) -> Self {
        let metadata = SchemaMetadata {
            version: "1.0.0".to_string(),
            generated_at: chrono::Utc::now(),
            source_ontologies: Vec::new(),
            statistics: SchemaStatistics {
                types_count: 0,
                fields_count: 0,
                directives_count: directives.total_count(),
                interfaces_count: 0,
                unions_count: 0,
                enums_count: 0,
            },
        };

        Self {
            schema,
            directives,
            namespace_prefixes,
            metadata,
        }
    }

    /// Export the schema as SDL with enriched directives
    pub fn to_sdl(&self) -> Result<String> {
        let mut sdl = String::new();
        
        // Add custom directive definitions
        sdl.push_str(&self.generate_directive_definitions()?);
        sdl.push('\n');
        
        // Add schema SDL
        let options = SDLExportOptions::new().include_specified_by(true);
        let schema_sdl = self.schema.sdl_with_options(options);
        sdl.push_str(&schema_sdl);
        
        // Add semantic annotations as comments
        sdl.push_str(&self.generate_semantic_annotations()?);
        
        Ok(sdl)
    }

    /// Get class directive for a GraphQL type
    pub fn get_class_directive(&self, type_name: &str) -> Option<&ClassDirective> {
        self.directives.class_mappings.get(type_name)
    }

    /// Get property directive for a GraphQL field
    pub fn get_property_directive(&self, field_path: &str) -> Option<&PropertyDirective> {
        self.directives.property_mappings.get(field_path)
    }

    /// Get context directive for a type or field
    pub fn get_context_directive(&self, context_name: &str) -> Option<&ContextDirective> {
        self.directives.context_mappings.get(context_name)
    }

    /// Resolve a prefixed URI to full URI
    pub fn resolve_uri(&self, prefixed_uri: &str) -> Result<String> {
        if prefixed_uri.starts_with("http://") || prefixed_uri.starts_with("https://") {
            return Ok(prefixed_uri.to_string());
        }

        if let Some(colon_pos) = prefixed_uri.find(':') {
            let prefix = &prefixed_uri[..colon_pos];
            let local_name = &prefixed_uri[colon_pos + 1..];
            
            if let Some(namespace) = self.namespace_prefixes.get(prefix) {
                Ok(format!("{}{}", namespace, local_name))
            } else {
                Err(OxiGraphQLError::schema_generation(format!(
                    "Unknown namespace prefix: {}",
                    prefix
                )))
            }
        } else {
            Err(OxiGraphQLError::schema_generation(format!(
                "Invalid prefixed URI: {}",
                prefixed_uri
            )))
        }
    }

    /// Add a class directive
    pub fn add_class_directive(&mut self, type_name: String, directive: ClassDirective) {
        self.directives.class_mappings.insert(type_name, directive);
    }

    /// Add a property directive
    pub fn add_property_directive(&mut self, field_path: String, directive: PropertyDirective) {
        self.directives.property_mappings.insert(field_path, directive);
    }

    /// Add a context directive
    pub fn add_context_directive(&mut self, context_name: String, directive: ContextDirective) {
        self.directives.context_mappings.insert(context_name, directive);
    }

    /// Validate the enriched schema for consistency
    pub fn validate(&self) -> Result<Vec<String>> {
        let mut warnings = Vec::new();

        // Check for orphaned property directives
        for (field_path, _) in &self.directives.property_mappings {
            if let Some(dot_pos) = field_path.find('.') {
                let type_name = &field_path[..dot_pos];
                if !self.directives.class_mappings.contains_key(type_name) {
                    warnings.push(format!(
                        "Property directive for '{}' references unmapped type '{}'",
                        field_path, type_name
                    ));
                }
            }
        }

        // Check for missing range/domain types
        for (field_path, property) in &self.directives.property_mappings {
            if let Some(range) = &property.range {
                if !self.directives.class_mappings.contains_key(range) {
                    warnings.push(format!(
                        "Property '{}' has range '{}' which is not mapped to a GraphQL type",
                        field_path, range
                    ));
                }
            }
        }

        Ok(warnings)
    }

    /// Generate GraphQL directive definitions
    fn generate_directive_definitions(&self) -> Result<String> {
        let mut defs = String::new();
        
        defs.push_str("directive @class(uri: String!, subclassOf: [String!], abstract: Boolean = false) on OBJECT | INTERFACE\n");
        defs.push_str("directive @property(uri: String!, domain: String, range: String, functional: Boolean = false) on FIELD_DEFINITION\n");
        defs.push_str("directive @context(context: String!) on OBJECT | FIELD_DEFINITION\n");
        defs.push_str("directive @datatype(uri: String!, format: String, pattern: String) on SCALAR\n");
        
        Ok(defs)
    }

    /// Generate semantic annotations as SDL comments
    fn generate_semantic_annotations(&self) -> Result<String> {
        let mut annotations = String::new();
        
        annotations.push_str("\n# Semantic Mappings\n");
        
        // Class mappings
        if !self.directives.class_mappings.is_empty() {
            annotations.push_str("\n# Class Mappings:\n");
            for (type_name, class_directive) in &self.directives.class_mappings {
                annotations.push_str(&format!(
                    "# {} -> {}\n",
                    type_name, class_directive.uri
                ));
            }
        }
        
        // Property mappings
        if !self.directives.property_mappings.is_empty() {
            annotations.push_str("\n# Property Mappings:\n");
            for (field_path, property_directive) in &self.directives.property_mappings {
                annotations.push_str(&format!(
                    "# {} -> {}\n",
                    field_path, property_directive.uri
                ));
            }
        }
        
        Ok(annotations)
    }
}

impl EnrichedDirectives {
    /// Create new empty directives container
    pub fn new() -> Self {
        Self::default()
    }

    /// Get total count of all directives
    pub fn total_count(&self) -> usize {
        self.class_mappings.len()
            + self.property_mappings.len()
            + self.context_mappings.len()
            + self.datatype_mappings.len()
            + self.custom_directives.len()
    }

    /// Check if any directives are defined
    pub fn is_empty(&self) -> bool {
        self.total_count() == 0
    }

    /// Clear all directives
    pub fn clear(&mut self) {
        self.class_mappings.clear();
        self.property_mappings.clear();
        self.context_mappings.clear();
        self.datatype_mappings.clear();
        self.custom_directives.clear();
    }
}

impl ClassDirective {
    /// Create a new class directive
    pub fn new(uri: String) -> Self {
        Self {
            uri,
            subclass_of: Vec::new(),
            abstract_class: false,
            annotations: HashMap::new(),
        }
    }

    /// Set as abstract class (interface)
    pub fn abstract_class(mut self) -> Self {
        self.abstract_class = true;
        self
    }

    /// Add subclass relationship
    pub fn subclass_of(mut self, parent_uri: String) -> Self {
        self.subclass_of.push(parent_uri);
        self
    }

    /// Add annotation
    pub fn annotation(mut self, key: String, value: String) -> Self {
        self.annotations.insert(key, value);
        self
    }
}

impl PropertyDirective {
    /// Create a new property directive
    pub fn new(uri: String) -> Self {
        Self {
            uri,
            domain: None,
            range: None,
            functional: false,
            inverse_functional: false,
            transitive: false,
            symmetric: false,
            inverse_of: None,
            annotations: HashMap::new(),
        }
    }

    /// Set domain restriction
    pub fn domain(mut self, domain: String) -> Self {
        self.domain = Some(domain);
        self
    }

    /// Set range restriction
    pub fn range(mut self, range: String) -> Self {
        self.range = Some(range);
        self
    }

    /// Mark as functional property
    pub fn functional(mut self) -> Self {
        self.functional = true;
        self
    }

    /// Mark as inverse functional property
    pub fn inverse_functional(mut self) -> Self {
        self.inverse_functional = true;
        self
    }

    /// Set inverse property
    pub fn inverse_of(mut self, inverse_uri: String) -> Self {
        self.inverse_of = Some(inverse_uri);
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use async_graphql::dynamic::*;

    #[test]
    fn test_enriched_directives_creation() {
        let mut directives = EnrichedDirectives::new();
        assert!(directives.is_empty());
        
        let class_directive = ClassDirective::new("http://example.org/Person".to_string());
        directives.class_mappings.insert("Person".to_string(), class_directive);
        
        assert!(!directives.is_empty());
        assert_eq!(directives.total_count(), 1);
    }

    #[test]
    fn test_class_directive_builder() {
        let directive = ClassDirective::new("http://example.org/Person".to_string())
            .abstract_class()
            .subclass_of("http://example.org/Agent".to_string())
            .annotation("label".to_string(), "Person".to_string());
        
        assert!(directive.abstract_class);
        assert_eq!(directive.subclass_of.len(), 1);
        assert_eq!(directive.annotations.len(), 1);
    }

    #[test]
    fn test_property_directive_builder() {
        let directive = PropertyDirective::new("http://example.org/name".to_string())
            .domain("Person".to_string())
            .range("String".to_string())
            .functional();
        
        assert_eq!(directive.domain, Some("Person".to_string()));
        assert_eq!(directive.range, Some("String".to_string()));
        assert!(directive.functional);
    }

    #[tokio::test]
    async fn test_enriched_schema_creation() {
        let schema_builder = Schema::build_empty();
        let schema = schema_builder.finish().unwrap();
        let directives = EnrichedDirectives::new();
        let prefixes = IndexMap::new();
        
        let enriched = EnrichedSchema::new(schema, directives, prefixes);
        assert!(enriched.directives.is_empty());
    }
}