//! Type mapping between RDF types and GraphQL types
//! 
//! This module provides comprehensive type mapping functionality for converting
//! between RDF types/literals and GraphQL types, including support for GraphQL
//! abstractions like interfaces, unions, and enums.

use std::collections::{HashMap, HashSet};
use async_graphql::dynamic::{TypeRef, Enum, Union, Interface, Object, Scalar};
use async_graphql::{Name, Value};
use oxigraph::{NamedNode, Literal, Term};
use indexmap::IndexMap;
use serde::{Deserialize, Serialize};

use crate::errors::{OxiGraphQLError, Result};
use crate::enriched_schema::{ClassDirective, PropertyDirective, DatatypeDirective};

/// Main type mapper for converting between RDF and GraphQL types
#[derive(Debug, Clone)]
pub struct TypeMapper {
    /// RDF class to GraphQL type mappings
    class_mappings: HashMap<String, GraphQLTypeInfo>,
    
    /// RDF property to GraphQL field mappings
    property_mappings: HashMap<String, GraphQLFieldInfo>,
    
    /// RDF datatype to GraphQL scalar mappings
    datatype_mappings: HashMap<String, GraphQLScalarInfo>,
    
    /// Custom scalar definitions
    custom_scalars: HashMap<String, ScalarDefinition>,
    
    /// Interface implementations
    interface_implementations: HashMap<String, Vec<String>>,
    
    /// Union member types
    union_members: HashMap<String, Vec<String>>,
    
    /// Enum value mappings
    enum_mappings: HashMap<String, EnumMapping>,
    
    /// Namespace prefixes for type resolution
    namespace_prefixes: IndexMap<String, String>,
}

/// Information about a GraphQL type derived from RDF
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GraphQLTypeInfo {
    /// GraphQL type name
    pub name: String,
    
    /// GraphQL type kind (OBJECT, INTERFACE, UNION, ENUM)
    pub kind: GraphQLTypeKind,
    
    /// Source RDF class URI
    pub source_class: String,
    
    /// Parent interfaces this type implements
    pub implements: Vec<String>,
    
    /// Fields for object types
    pub fields: Vec<GraphQLFieldInfo>,
    
    /// Whether this type is abstract (interface/union)
    pub abstract_type: bool,
    
    /// Additional metadata
    pub metadata: TypeMetadata,
}

/// GraphQL field information derived from RDF properties
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GraphQLFieldInfo {
    /// Field name in GraphQL
    pub name: String,
    
    /// Field type reference
    pub type_ref: String,
    
    /// Source RDF property URI
    pub source_property: String,
    
    /// Whether the field is nullable
    pub nullable: bool,
    
    /// Whether the field is a list
    pub list: bool,
    
    /// Field arguments
    pub arguments: Vec<GraphQLArgument>,
    
    /// Field metadata
    pub metadata: FieldMetadata,
}

/// GraphQL scalar information for RDF datatypes
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GraphQLScalarInfo {
    /// Scalar name in GraphQL
    pub name: String,
    
    /// Source RDF datatype URI
    pub source_datatype: String,
    
    /// Serialization format
    pub format: Option<String>,
    
    /// Validation pattern
    pub pattern: Option<String>,
    
    /// Description
    pub description: Option<String>,
}

/// Custom scalar definition
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScalarDefinition {
    /// Scalar name
    pub name: String,
    
    /// Description
    pub description: Option<String>,
    
    /// Serialization function
    pub serialize_fn: String,
    
    /// Parsing function
    pub parse_fn: String,
    
    /// Validation function
    pub validate_fn: Option<String>,
}

/// GraphQL argument information
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GraphQLArgument {
    /// Argument name
    pub name: String,
    
    /// Argument type
    pub type_ref: String,
    
    /// Default value
    pub default_value: Option<serde_json::Value>,
    
    /// Description
    pub description: Option<String>,
}

/// Enum mapping from RDF individuals to GraphQL enum values
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EnumMapping {
    /// GraphQL enum type name
    pub type_name: String,
    
    /// RDF class URI for the enum
    pub source_class: String,
    
    /// Individual URI to enum value mappings
    pub values: HashMap<String, String>,
    
    /// Description for the enum
    pub description: Option<String>,
}

/// GraphQL type kinds
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum GraphQLTypeKind {
    Object,
    Interface,
    Union,
    Enum,
    Scalar,
    InputObject,
}

/// Type metadata
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TypeMetadata {
    /// Human-readable description
    pub description: Option<String>,
    
    /// Whether the type is deprecated
    pub deprecated: bool,
    
    /// Deprecation reason
    pub deprecation_reason: Option<String>,
    
    /// Additional annotations
    pub annotations: HashMap<String, String>,
}

/// Field metadata
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct FieldMetadata {
    /// Human-readable description
    pub description: Option<String>,
    
    /// Whether the field is deprecated
    pub deprecated: bool,
    
    /// Deprecation reason
    pub deprecation_reason: Option<String>,
    
    /// Additional annotations
    pub annotations: HashMap<String, String>,
}

impl TypeMapper {
    /// Create a new type mapper
    pub fn new(namespace_prefixes: IndexMap<String, String>) -> Self {
        let mut mapper = Self {
            class_mappings: HashMap::new(),
            property_mappings: HashMap::new(),
            datatype_mappings: HashMap::new(),
            custom_scalars: HashMap::new(),
            interface_implementations: HashMap::new(),
            union_members: HashMap::new(),
            enum_mappings: HashMap::new(),
            namespace_prefixes,
        };
        
        // Initialize built-in scalar mappings
        mapper.initialize_builtin_scalars();
        mapper
    }

    /// Map an RDF class to a GraphQL type
    pub fn map_class_to_type(
        &mut self,
        class_uri: &str,
        class_directive: &ClassDirective,
    ) -> Result<GraphQLTypeInfo> {
        let type_name = self.generate_type_name(class_uri)?;
        
        let kind = if class_directive.abstract_class {
            GraphQLTypeKind::Interface
        } else {
            GraphQLTypeKind::Object
        };
        
        let type_info = GraphQLTypeInfo {
            name: type_name.clone(),
            kind,
            source_class: class_uri.to_string(),
            implements: class_directive.subclass_of.iter()
                .filter_map(|parent| self.generate_type_name(parent).ok())
                .collect(),
            fields: Vec::new(),
            abstract_type: class_directive.abstract_class,
            metadata: TypeMetadata {
                description: class_directive.annotations.get("description").cloned(),
                deprecated: false,
                deprecation_reason: None,
                annotations: class_directive.annotations.clone(),
            },
        };
        
        self.class_mappings.insert(class_uri.to_string(), type_info.clone());
        
        // Register interface implementations
        if !class_directive.abstract_class {
            for parent in &class_directive.subclass_of {
                if let Ok(parent_type) = self.generate_type_name(parent) {
                    self.interface_implementations
                        .entry(parent_type)
                        .or_insert_with(Vec::new)
                        .push(type_name.clone());
                }
            }
        }
        
        Ok(type_info)
    }

    /// Map an RDF property to a GraphQL field
    pub fn map_property_to_field(
        &mut self,
        property_uri: &str,
        property_directive: &PropertyDirective,
    ) -> Result<GraphQLFieldInfo> {
        let field_name = self.generate_field_name(property_uri)?;
        
        // Determine field type from range
        let type_ref = if let Some(range) = &property_directive.range {
            if self.is_builtin_type(range) {
                range.clone()
            } else {
                self.generate_type_name(range)?
            }
        } else {
            "String".to_string() // Default to String
        };
        
        let field_info = GraphQLFieldInfo {
            name: field_name,
            type_ref,
            source_property: property_uri.to_string(),
            nullable: !property_directive.functional,
            list: false, // Will be determined by cardinality analysis
            arguments: Vec::new(),
            metadata: FieldMetadata {
                description: property_directive.annotations.get("description").cloned(),
                deprecated: false,
                deprecation_reason: None,
                annotations: property_directive.annotations.clone(),
            },
        };
        
        self.property_mappings.insert(property_uri.to_string(), field_info.clone());
        Ok(field_info)
    }

    /// Map an RDF datatype to a GraphQL scalar
    pub fn map_datatype_to_scalar(
        &mut self,
        datatype_uri: &str,
        datatype_directive: &DatatypeDirective,
    ) -> Result<GraphQLScalarInfo> {
        let scalar_info = GraphQLScalarInfo {
            name: datatype_directive.scalar_type.clone(),
            source_datatype: datatype_uri.to_string(),
            format: datatype_directive.format.clone(),
            pattern: datatype_directive.pattern.clone(),
            description: None,
        };
        
        self.datatype_mappings.insert(datatype_uri.to_string(), scalar_info.clone());
        Ok(scalar_info)
    }

    /// Convert an RDF literal to a GraphQL value
    pub fn convert_literal_to_value(&self, literal: &Literal) -> Result<Value> {
        let datatype = literal.datatype();
        
        match datatype.as_str() {
            "http://www.w3.org/2001/XMLSchema#string" => {
                Ok(Value::String(literal.value().to_string()))
            }
            "http://www.w3.org/2001/XMLSchema#int" |
            "http://www.w3.org/2001/XMLSchema#integer" => {
                literal.value().parse::<i64>()
                    .map(Value::Number)
                    .map_err(|e| OxiGraphQLError::type_mapping(format!(
                        "Failed to parse integer: {}", e
                    )))
            }
            "http://www.w3.org/2001/XMLSchema#float" |
            "http://www.w3.org/2001/XMLSchema#double" => {
                literal.value().parse::<f64>()
                    .map(|f| Value::Number(serde_json::Number::from_f64(f).unwrap_or_default()))
                    .map_err(|e| OxiGraphQLError::type_mapping(format!(
                        "Failed to parse float: {}", e
                    )))
            }
            "http://www.w3.org/2001/XMLSchema#boolean" => {
                literal.value().parse::<bool>()
                    .map(Value::Boolean)
                    .map_err(|e| OxiGraphQLError::type_mapping(format!(
                        "Failed to parse boolean: {}", e
                    )))
            }
            "http://www.w3.org/2001/XMLSchema#dateTime" => {
                // Convert to ISO 8601 string
                Ok(Value::String(literal.value().to_string()))
            }
            _ => {
                // Check for custom scalar mappings
                if let Some(scalar_info) = self.datatype_mappings.get(datatype.as_str()) {
                    // Apply custom formatting if specified
                    if let Some(format) = &scalar_info.format {
                        self.format_literal_value(literal.value(), format)
                    } else {
                        Ok(Value::String(literal.value().to_string()))
                    }
                } else {
                    // Default to string representation
                    Ok(Value::String(literal.value().to_string()))
                }
            }
        }
    }

    /// Convert a GraphQL value to an RDF literal
    pub fn convert_value_to_literal(&self, value: &Value, datatype_uri: &str) -> Result<Literal> {
        match datatype_uri {
            "http://www.w3.org/2001/XMLSchema#string" => {
                if let Value::String(s) = value {
                    Ok(Literal::new_simple_literal(s))
                } else {
                    Err(OxiGraphQLError::type_mapping(
                        "Expected string value for xsd:string".to_string()
                    ))
                }
            }
            "http://www.w3.org/2001/XMLSchema#int" |
            "http://www.w3.org/2001/XMLSchema#integer" => {
                if let Value::Number(n) = value {
                    if let Some(i) = n.as_i64() {
                        Ok(Literal::new_typed_literal(
                            &i.to_string(),
                            NamedNode::new_unchecked(datatype_uri)
                        ))
                    } else {
                        Err(OxiGraphQLError::type_mapping(
                            "Expected integer value".to_string()
                        ))
                    }
                } else {
                    Err(OxiGraphQLError::type_mapping(
                        "Expected number value for integer".to_string()
                    ))
                }
            }
            "http://www.w3.org/2001/XMLSchema#boolean" => {
                if let Value::Boolean(b) = value {
                    Ok(Literal::new_typed_literal(
                        &b.to_string(),
                        NamedNode::new_unchecked(datatype_uri)
                    ))
                } else {
                    Err(OxiGraphQLError::type_mapping(
                        "Expected boolean value".to_string()
                    ))
                }
            }
            _ => {
                // Handle custom datatypes
                let value_str = match value {
                    Value::String(s) => s.clone(),
                    Value::Number(n) => n.to_string(),
                    Value::Boolean(b) => b.to_string(),
                    _ => {
                        return Err(OxiGraphQLError::type_mapping(
                            "Unsupported value type for literal conversion".to_string()
                        ));
                    }
                };
                
                Ok(Literal::new_typed_literal(
                    &value_str,
                    NamedNode::new_unchecked(datatype_uri)
                ))
            }
        }
    }

    /// Get GraphQL type info by class URI
    pub fn get_type_info(&self, class_uri: &str) -> Option<&GraphQLTypeInfo> {
        self.class_mappings.get(class_uri)
    }

    /// Get GraphQL field info by property URI
    pub fn get_field_info(&self, property_uri: &str) -> Option<&GraphQLFieldInfo> {
        self.property_mappings.get(property_uri)
    }

    /// Get GraphQL scalar info by datatype URI
    pub fn get_scalar_info(&self, datatype_uri: &str) -> Option<&GraphQLScalarInfo> {
        self.datatype_mappings.get(datatype_uri)
    }

    /// Create an enum mapping from RDF individuals
    pub fn create_enum_mapping(
        &mut self,
        class_uri: &str,
        individuals: Vec<(String, String)>, // (individual_uri, enum_value)
    ) -> Result<EnumMapping> {
        let type_name = self.generate_type_name(class_uri)?;
        
        let enum_mapping = EnumMapping {
            type_name: type_name.clone(),
            source_class: class_uri.to_string(),
            values: individuals.into_iter().collect(),
            description: None,
        };
        
        self.enum_mappings.insert(type_name, enum_mapping.clone());
        Ok(enum_mapping)
    }

    /// Add interface implementation
    pub fn add_interface_implementation(&mut self, interface: String, implementer: String) {
        self.interface_implementations
            .entry(interface)
            .or_insert_with(Vec::new)
            .push(implementer);
    }

    /// Add union member
    pub fn add_union_member(&mut self, union_name: String, member: String) {
        self.union_members
            .entry(union_name)
            .or_insert_with(Vec::new)
            .push(member);
    }

    /// Get interface implementations
    pub fn get_interface_implementations(&self, interface: &str) -> Option<&Vec<String>> {
        self.interface_implementations.get(interface)
    }

    /// Get union members
    pub fn get_union_members(&self, union_name: &str) -> Option<&Vec<String>> {
        self.union_members.get(union_name)
    }

    /// Generate a GraphQL type name from RDF class URI
    fn generate_type_name(&self, class_uri: &str) -> Result<String> {
        if let Some(fragment) = class_uri.split('#').last() {
            Ok(self.pascal_case(fragment))
        } else if let Some(last_segment) = class_uri.split('/').last() {
            Ok(self.pascal_case(last_segment))
        } else {
            Err(OxiGraphQLError::type_mapping(format!(
                "Cannot generate type name from URI: {}",
                class_uri
            )))
        }
    }

    /// Generate a GraphQL field name from RDF property URI
    fn generate_field_name(&self, property_uri: &str) -> Result<String> {
        if let Some(fragment) = property_uri.split('#').last() {
            Ok(self.camel_case(fragment))
        } else if let Some(last_segment) = property_uri.split('/').last() {
            Ok(self.camel_case(last_segment))
        } else {
            Err(OxiGraphQLError::type_mapping(format!(
                "Cannot generate field name from URI: {}",
                property_uri
            )))
        }
    }

    /// Convert string to PascalCase
    fn pascal_case(&self, s: &str) -> String {
        s.split('_')
            .map(|word| {
                let mut chars = word.chars();
                match chars.next() {
                    None => String::new(),
                    Some(first) => first.to_uppercase().collect::<String>() + &chars.as_str().to_lowercase(),
                }
            })
            .collect()
    }

    /// Convert string to camelCase
    fn camel_case(&self, s: &str) -> String {
        let words: Vec<&str> = s.split('_').collect();
        if words.is_empty() {
            return String::new();
        }
        
        let mut result = words[0].to_lowercase();
        for word in &words[1..] {
            if !word.is_empty() {
                let mut chars = word.chars();
                if let Some(first) = chars.next() {
                    result.push_str(&first.to_uppercase().collect::<String>());
                    result.push_str(&chars.as_str().to_lowercase());
                }
            }
        }
        result
    }

    /// Check if a type is a built-in GraphQL type
    fn is_builtin_type(&self, type_name: &str) -> bool {
        matches!(type_name, "String" | "Int" | "Float" | "Boolean" | "ID")
    }

    /// Initialize built-in scalar mappings
    fn initialize_builtin_scalars(&mut self) {
        let builtin_scalars = [
            ("http://www.w3.org/2001/XMLSchema#string", "String"),
            ("http://www.w3.org/2001/XMLSchema#int", "Int"),
            ("http://www.w3.org/2001/XMLSchema#integer", "Int"),
            ("http://www.w3.org/2001/XMLSchema#float", "Float"),
            ("http://www.w3.org/2001/XMLSchema#double", "Float"),
            ("http://www.w3.org/2001/XMLSchema#boolean", "Boolean"),
            ("http://www.w3.org/2001/XMLSchema#dateTime", "DateTime"),
        ];

        for (datatype_uri, scalar_name) in &builtin_scalars {
            let scalar_info = GraphQLScalarInfo {
                name: scalar_name.to_string(),
                source_datatype: datatype_uri.to_string(),
                format: None,
                pattern: None,
                description: None,
            };
            self.datatype_mappings.insert(datatype_uri.to_string(), scalar_info);
        }
    }

    /// Format literal value according to format specification
    fn format_literal_value(&self, value: &str, format: &str) -> Result<Value> {
        match format {
            "iso8601" => Ok(Value::String(value.to_string())),
            "uri" => Ok(Value::String(value.to_string())),
            "base64" => Ok(Value::String(value.to_string())),
            _ => Ok(Value::String(value.to_string())),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_type_mapper_creation() {
        let prefixes = IndexMap::new();
        let mapper = TypeMapper::new(prefixes);
        assert!(!mapper.datatype_mappings.is_empty()); // Should have built-in scalars
    }

    #[test]
    fn test_generate_type_name() {
        let prefixes = IndexMap::new();
        let mapper = TypeMapper::new(prefixes);
        
        let name = mapper.generate_type_name("http://example.org#Person").unwrap();
        assert_eq!(name, "Person");
        
        let name = mapper.generate_type_name("http://example.org/vocab/person_class").unwrap();
        assert_eq!(name, "PersonClass");
    }

    #[test]
    fn test_generate_field_name() {
        let prefixes = IndexMap::new();
        let mapper = TypeMapper::new(prefixes);
        
        let name = mapper.generate_field_name("http://example.org#firstName").unwrap();
        assert_eq!(name, "firstName");
        
        let name = mapper.generate_field_name("http://example.org/vocab/first_name").unwrap();
        assert_eq!(name, "firstName");
    }

    #[test]
    fn test_literal_conversion() {
        let prefixes = IndexMap::new();
        let mapper = TypeMapper::new(prefixes);
        
        let literal = Literal::new_simple_literal("test");
        let value = mapper.convert_literal_to_value(&literal).unwrap();
        assert_eq!(value, Value::String("test".to_string()));
        
        let literal = Literal::new_typed_literal(
            "42",
            NamedNode::new_unchecked("http://www.w3.org/2001/XMLSchema#int")
        );
        let value = mapper.convert_literal_to_value(&literal).unwrap();
        assert_eq!(value, Value::Number(serde_json::Number::from(42)));
    }
}