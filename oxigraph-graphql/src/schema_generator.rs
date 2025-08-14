//! Schema generation from RDF ontologies

use crate::{GeneratorConfig, Result, OxiGraphQLError, EnrichedSchema};
use async_graphql::dynamic::*;
use oxigraph::{store::Store, model::*, sparql::QueryResults};
use sophia::api::prelude::*;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use tracing::{debug, info, warn};

/// Generates GraphQL schemas from RDF ontologies
pub struct SchemaGenerator {
    config: GeneratorConfig,
    store: Arc<Store>,
}

impl SchemaGenerator {
    pub fn new(config: GeneratorConfig) -> Result<Self> {
        Ok(Self {
            store: config.store.clone(),
            config,
        })
    }

    /// Generate an enriched GraphQL schema from the ontologies
    pub async fn generate(&self) -> Result<EnrichedSchema> {
        info!("Generating GraphQL schema from ontologies");
        
        // Extract RDF classes and properties
        let classes = self.extract_classes().await?;
        let properties = self.extract_properties().await?;
        let datatypes = self.extract_datatypes().await?;
        
        // Build GraphQL schema with enriched directives
        let schema = self.build_graphql_schema(classes, properties, datatypes)?;
        
        Ok(schema)
    }

    /// Extract RDF classes from the ontology
    async fn extract_classes(&self) -> Result<Vec<RdfClass>> {
        let query = r#"
            PREFIX rdf: <http://www.w3.org/1999/02/22-rdf-syntax-ns#>
            PREFIX rdfs: <http://www.w3.org/2000/01/rdf-schema#>
            PREFIX owl: <http://www.w3.org/2002/07/owl#>
            
            SELECT ?class ?label ?comment ?superclass WHERE {
                GRAPH ?g {
                    ?class a owl:Class .
                    OPTIONAL { ?class rdfs:label ?label }
                    OPTIONAL { ?class rdfs:comment ?comment }
                    OPTIONAL { ?class rdfs:subClassOf ?superclass }
                }
            }
            ORDER BY ?class
        "#;

        let results = self.store.query(query)?;
        let mut classes = Vec::new();

        if let QueryResults::Solutions(solutions) = results {
            for solution in solutions {
                let solution = solution?;
                
                if let Some(Term::NamedNode(class_uri)) = solution.get("class") {
                    let label = solution.get("label")
                        .and_then(|t| if let Term::Literal(l) = t { Some(l.value().to_string()) } else { None });
                    let comment = solution.get("comment")
                        .and_then(|t| if let Term::Literal(l) = t { Some(l.value().to_string()) } else { None });
                    let superclass = solution.get("superclass")
                        .and_then(|t| if let Term::NamedNode(n) = t { Some(n.as_str().to_string()) } else { None });
                    
                    classes.push(RdfClass {
                        uri: class_uri.as_str().to_string(),
                        label,
                        comment,
                        superclass,
                    });
                }
            }
        }

        debug!("Extracted {} RDF classes", classes.len());
        Ok(classes)
    }

    /// Extract RDF properties from the ontology
    async fn extract_properties(&self) -> Result<Vec<RdfProperty>> {
        let query = r#"
            PREFIX rdf: <http://www.w3.org/1999/02/22-rdf-syntax-ns#>
            PREFIX rdfs: <http://www.w3.org/2000/01/rdf-schema#>
            PREFIX owl: <http://www.w3.org/2002/07/owl#>
            
            SELECT ?property ?label ?comment ?domain ?range WHERE {
                GRAPH ?g {
                    { ?property a owl:ObjectProperty }
                    UNION
                    { ?property a owl:DatatypeProperty }
                    UNION
                    { ?property a rdf:Property }
                    
                    OPTIONAL { ?property rdfs:label ?label }
                    OPTIONAL { ?property rdfs:comment ?comment }
                    OPTIONAL { ?property rdfs:domain ?domain }
                    OPTIONAL { ?property rdfs:range ?range }
                }
            }
            ORDER BY ?property
        "#;

        let results = self.store.query(query)?;
        let mut properties = Vec::new();

        if let QueryResults::Solutions(solutions) = results {
            for solution in solutions {
                let solution = solution?;
                
                if let Some(Term::NamedNode(prop_uri)) = solution.get("property") {
                    let label = solution.get("label")
                        .and_then(|t| if let Term::Literal(l) = t { Some(l.value().to_string()) } else { None });
                    let comment = solution.get("comment")
                        .and_then(|t| if let Term::Literal(l) = t { Some(l.value().to_string()) } else { None });
                    let domain = solution.get("domain")
                        .and_then(|t| if let Term::NamedNode(n) = t { Some(n.as_str().to_string()) } else { None });
                    let range = solution.get("range")
                        .and_then(|t| if let Term::NamedNode(n) = t { Some(n.as_str().to_string()) } else { None });
                    
                    properties.push(RdfProperty {
                        uri: prop_uri.as_str().to_string(),
                        label,
                        comment,
                        domain,
                        range,
                    });
                }
            }
        }

        debug!("Extracted {} RDF properties", properties.len());
        Ok(properties)
    }

    /// Extract RDF datatypes
    async fn extract_datatypes(&self) -> Result<Vec<RdfDatatype>> {
        // For now, use standard XSD datatypes
        Ok(vec![
            RdfDatatype {
                uri: "http://www.w3.org/2001/XMLSchema#string".to_string(),
                graphql_type: "String".to_string(),
            },
            RdfDatatype {
                uri: "http://www.w3.org/2001/XMLSchema#integer".to_string(),
                graphql_type: "Int".to_string(),
            },
            RdfDatatype {
                uri: "http://www.w3.org/2001/XMLSchema#float".to_string(),
                graphql_type: "Float".to_string(),
            },
            RdfDatatype {
                uri: "http://www.w3.org/2001/XMLSchema#boolean".to_string(),
                graphql_type: "Boolean".to_string(),
            },
            RdfDatatype {
                uri: "http://www.w3.org/2001/XMLSchema#dateTime".to_string(),
                graphql_type: "DateTime".to_string(),
            },
        ])
    }

    /// Build the GraphQL schema from extracted RDF elements
    fn build_graphql_schema(
        &self,
        classes: Vec<RdfClass>,
        properties: Vec<RdfProperty>,
        datatypes: Vec<RdfDatatype>,
    ) -> Result<EnrichedSchema> {
        let mut schema_builder = Schema::build("Query", None, None);
        let mut type_registry = TypeRegistry::new();
        let mut directives = EnrichedDirectives::new();

        // Create GraphQL types for each RDF class
        for class in &classes {
            let type_name = self.uri_to_graphql_name(&class.uri);
            let mut object_type = Object::new(&type_name);
            
            // Add semantic directive
            object_type = object_type.directive(Directive::new("class")
                .argument("uri", Value::String(class.uri.clone())));
            
            if let Some(comment) = &class.comment {
                object_type = object_type.description(comment);
            }

            // Add fields for properties with this class as domain
            for property in &properties {
                if let Some(domain) = &property.domain {
                    if domain == &class.uri {
                        let field = self.create_field_from_property(property, &datatypes)?;
                        object_type = object_type.field(field);
                    }
                }
            }

            type_registry.register_type(TypeDefinition::Object(object_type));
            directives.register_class_mapping(type_name.clone(), class.uri.clone());
        }

        // Add Query type with entry points
        let mut query_type = Object::new("Query");
        
        // Add query fields for each type
        for class in &classes {
            let type_name = self.uri_to_graphql_name(&class.uri);
            let field_name = self.pluralize(&type_name.to_lowercase());
            
            let field = Field::new(
                &field_name,
                TypeRef::named_list(&type_name),
                |ctx| {
                    // This will be replaced by actual resolver
                    FieldFuture::new(async move {
                        Ok(Some(Value::List(vec![])))
                    })
                }
            )
            .description(format!("Query all {} instances", type_name))
            .argument(InputValue::new("ids", TypeRef::named_list("String"))
                .description("Filter by specific IRIs"))
            .argument(InputValue::new("filter", TypeRef::named("String"))
                .description("SPARQL filter expression"))
            .argument(InputValue::new("offset", TypeRef::named("Int"))
                .description("Pagination offset"))
            .argument(InputValue::new("limit", TypeRef::named("Int"))
                .description("Pagination limit"))
            .argument(InputValue::new("require", TypeRef::named_list("String"))
                .description("Required fields (BOUND filter)"));
            
            query_type = query_type.field(field);
        }

        type_registry.register_type(TypeDefinition::Object(query_type));

        // Build the final schema
        let schema = Schema::build("Query", None, None)
            .register(type_registry)
            .data(directives.clone())
            .finish()?;

        Ok(EnrichedSchema {
            schema,
            directives,
            type_mappings: self.build_type_mappings(&classes),
        })
    }

    /// Create a GraphQL field from an RDF property
    fn create_field_from_property(
        &self,
        property: &RdfProperty,
        datatypes: &[RdfDatatype],
    ) -> Result<Field> {
        let field_name = self.uri_to_graphql_name(&property.uri);
        
        // Determine GraphQL type from range
        let graphql_type = if let Some(range) = &property.range {
            if let Some(datatype) = datatypes.iter().find(|dt| dt.uri == *range) {
                TypeRef::named(&datatype.graphql_type)
            } else {
                // Assume it's an object reference
                TypeRef::named(&self.uri_to_graphql_name(range))
            }
        } else {
            TypeRef::named("String")
        };

        let field = Field::new(
            &field_name,
            graphql_type,
            |ctx| {
                FieldFuture::new(async move {
                    Ok(Some(Value::Null))
                })
            }
        )
        .directive(Directive::new("property")
            .argument("uri", Value::String(property.uri.clone())));

        if let Some(comment) = &property.comment {
            field.description(comment)
        } else {
            field
        }
    }

    /// Convert a URI to a valid GraphQL name
    fn uri_to_graphql_name(&self, uri: &str) -> String {
        // Extract the local name from the URI
        let name = if let Some(hash_pos) = uri.rfind('#') {
            &uri[hash_pos + 1..]
        } else if let Some(slash_pos) = uri.rfind('/') {
            &uri[slash_pos + 1..]
        } else {
            uri
        };

        // Ensure it's a valid GraphQL name
        let mut result = String::new();
        for (i, ch) in name.chars().enumerate() {
            if i == 0 && ch.is_ascii_digit() {
                result.push('_');
            }
            if ch.is_alphanumeric() || ch == '_' {
                result.push(ch);
            } else {
                result.push('_');
            }
        }

        // Apply namespace prefix if configured
        for (prefix, namespace) in &self.config.namespace_prefixes {
            if uri.starts_with(namespace) {
                return format!("{}_{}", prefix, result);
            }
        }

        result
    }

    /// Simple pluralization for field names
    fn pluralize(&self, name: &str) -> String {
        if name.ends_with("y") {
            format!("{}ies", &name[..name.len() - 1])
        } else if name.ends_with("s") {
            format!("{}es", name)
        } else {
            format!("{}s", name)
        }
    }

    /// Build type mappings from classes
    fn build_type_mappings(&self, classes: &[RdfClass]) -> HashMap<String, String> {
        let mut mappings = HashMap::new();
        for class in classes {
            let graphql_name = self.uri_to_graphql_name(&class.uri);
            mappings.insert(graphql_name, class.uri.clone());
        }
        mappings
    }
}

/// Represents an RDF class
#[derive(Debug, Clone)]
struct RdfClass {
    uri: String,
    label: Option<String>,
    comment: Option<String>,
    superclass: Option<String>,
}

/// Represents an RDF property
#[derive(Debug, Clone)]
struct RdfProperty {
    uri: String,
    label: Option<String>,
    comment: Option<String>,
    domain: Option<String>,
    range: Option<String>,
}

/// Represents an RDF datatype
#[derive(Debug, Clone)]
struct RdfDatatype {
    uri: String,
    graphql_type: String,
}

/// Type registry for dynamic GraphQL schema
struct TypeRegistry {
    types: HashMap<String, TypeDefinition>,
}

impl TypeRegistry {
    fn new() -> Self {
        Self {
            types: HashMap::new(),
        }
    }

    fn register_type(&mut self, typedef: TypeDefinition) {
        let name = match &typedef {
            TypeDefinition::Object(obj) => obj.name.clone(),
            TypeDefinition::Interface(iface) => iface.name.clone(),
            TypeDefinition::Union(union) => union.name.clone(),
            TypeDefinition::Enum(enum_type) => enum_type.name.clone(),
            TypeDefinition::InputObject(input) => input.name.clone(),
            TypeDefinition::Scalar(scalar) => scalar.name.clone(),
        };
        self.types.insert(name, typedef);
    }
}

/// Type definitions for dynamic GraphQL schema
enum TypeDefinition {
    Object(Object),
    Interface(Interface),
    Union(Union),
    Enum(Enum),
    InputObject(InputObject),
    Scalar(Scalar),
}