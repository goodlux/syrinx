//! Dynamic resolver generation for GraphQL fields
//! 
//! This module generates resolvers that translate GraphQL field requests into
//! SPARQL queries and resolve them against RDF stores. It integrates with the
//! query transformer to support level-by-level query processing and nested
//! field resolution.

use std::collections::HashMap;
use std::sync::Arc;
use async_graphql::{
    Value, FieldValue, Context, dynamic::{ResolverContext, FieldFuture}
};
use async_trait::async_trait;
use futures::future::BoxFuture;
use oxigraph::{store::Store, sparql::QueryResults, NamedNode};
use spargebra::Query;
use serde_json::json;

use crate::errors::{OxiGraphQLError, Result};
use crate::enriched_schema::{EnrichedSchema, PropertyDirective, ClassDirective};
use crate::type_mapping::{TypeMapper, GraphQLFieldInfo, GraphQLTypeInfo};
use crate::query_transformer::QueryTransformer;

/// Dynamic resolver generator for GraphQL fields
#[derive(Debug, Clone)]
pub struct ResolverGenerator {
    /// RDF store for query execution
    store: Arc<Store>,
    
    /// Type mapper for RDF/GraphQL conversions
    type_mapper: Arc<TypeMapper>,
    
    /// Query transformer for SPARQL generation
    query_transformer: Arc<QueryTransformer>,
    
    /// Field resolver registry
    field_resolvers: HashMap<String, FieldResolver>,
    
    /// Type resolvers for interfaces and unions
    type_resolvers: HashMap<String, TypeResolver>,
    
    /// Configuration options
    config: ResolverConfig,
}

/// Configuration for resolver generation
#[derive(Debug, Clone)]
pub struct ResolverConfig {
    /// Maximum depth for nested field resolution
    pub max_depth: usize,
    
    /// Enable query batching for efficiency
    pub enable_batching: bool,
    
    /// Timeout for individual SPARQL queries (in milliseconds)
    pub query_timeout: u64,
    
    /// Enable caching of resolver results
    pub enable_caching: bool,
    
    /// Default pagination limit
    pub default_limit: usize,
    
    /// Maximum pagination limit
    pub max_limit: usize,
}

/// Field resolver for a specific GraphQL field
#[derive(Debug, Clone)]
pub struct FieldResolver {
    /// Field path (Type.field)
    pub field_path: String,
    
    /// Source RDF property
    pub property_directive: PropertyDirective,
    
    /// Field information
    pub field_info: GraphQLFieldInfo,
    
    /// Resolver strategy
    pub strategy: ResolverStrategy,
    
    /// Custom resolver implementation
    pub custom_resolver: Option<Arc<dyn CustomResolver>>,
}

/// Type resolver for abstract types (interfaces/unions)
#[derive(Debug, Clone)]
pub struct TypeResolver {
    /// Type name
    pub type_name: String,
    
    /// Source RDF class
    pub class_directive: ClassDirective,
    
    /// Type information
    pub type_info: GraphQLTypeInfo,
    
    /// Concrete type resolution strategy
    pub strategy: TypeResolverStrategy,
}

/// Strategy for resolving field values
#[derive(Debug, Clone)]
pub enum ResolverStrategy {
    /// Direct property access
    DirectProperty {
        property_uri: String,
        cardinality: PropertyCardinality,
    },
    
    /// Complex query with filters
    ComplexQuery {
        query_template: String,
        parameters: Vec<QueryParameter>,
    },
    
    /// Aggregation query (count, sum, etc.)
    Aggregation {
        function: AggregationFunction,
        property_uri: String,
        group_by: Option<String>,
    },
    
    /// Cross-reference to another type
    CrossReference {
        target_type: String,
        join_property: String,
        inverse: bool,
    },
    
    /// Custom resolver implementation
    Custom {
        resolver_id: String,
    },
}

/// Strategy for resolving concrete types from abstract types
#[derive(Debug, Clone)]
pub enum TypeResolverStrategy {
    /// Use rdf:type to determine concrete type
    RdfType,
    
    /// Use a specific property to discriminate types
    PropertyDiscriminator {
        property_uri: String,
        type_mappings: HashMap<String, String>,
    },
    
    /// Custom type resolution logic
    Custom {
        resolver_id: String,
    },
}

/// Property cardinality information
#[derive(Debug, Clone)]
pub enum PropertyCardinality {
    /// Single value (0..1)
    Optional,
    
    /// Required single value (1..1)
    Required,
    
    /// Multiple values (0..*)
    List,
    
    /// At least one value (1..*)
    NonEmptyList,
}

/// Aggregation functions
#[derive(Debug, Clone)]
pub enum AggregationFunction {
    Count,
    Sum,
    Average,
    Min,
    Max,
    GroupConcat { separator: Option<String> },
}

/// Query parameter for complex queries
#[derive(Debug, Clone)]
pub struct QueryParameter {
    /// Parameter name in the query template
    pub name: String,
    
    /// Source of the parameter value
    pub source: ParameterSource,
    
    /// Parameter type
    pub param_type: String,
}

/// Source of a query parameter value
#[derive(Debug, Clone)]
pub enum ParameterSource {
    /// From parent object field
    ParentField { field_name: String },
    
    /// From GraphQL field arguments
    Argument { arg_name: String },
    
    /// From GraphQL context
    Context { key: String },
    
    /// Static value
    Static { value: serde_json::Value },
}

/// Resolution context for field resolvers
#[derive(Debug)]
pub struct ResolutionContext<'a> {
    /// GraphQL context
    pub graphql_context: &'a Context<'a>,
    
    /// Parent object value
    pub parent: &'a Value,
    
    /// Field arguments
    pub args: &'a HashMap<String, Value>,
    
    /// Current resolution depth
    pub depth: usize,
    
    /// Field selection set
    pub selection_set: Option<&'a async_graphql::parser::types::SelectionSet>,
}

/// Trait for custom resolver implementations
#[async_trait]
pub trait CustomResolver: Send + Sync {
    /// Resolve the field value
    async fn resolve(
        &self,
        context: &ResolutionContext<'_>,
        field_resolver: &FieldResolver,
    ) -> Result<Value>;
}

impl Default for ResolverConfig {
    fn default() -> Self {
        Self {
            max_depth: 10,
            enable_batching: true,
            query_timeout: 30000, // 30 seconds
            enable_caching: true,
            default_limit: 100,
            max_limit: 1000,
        }
    }
}

impl ResolverGenerator {
    /// Create a new resolver generator
    pub fn new(
        store: Arc<Store>,
        type_mapper: Arc<TypeMapper>,
        query_transformer: Arc<QueryTransformer>,
        config: ResolverConfig,
    ) -> Self {
        Self {
            store,
            type_mapper,
            query_transformer,
            field_resolvers: HashMap::new(),
            type_resolvers: HashMap::new(),
            config,
        }
    }

    /// Register a field resolver
    pub fn register_field_resolver(
        &mut self,
        field_path: String,
        property_directive: PropertyDirective,
        field_info: GraphQLFieldInfo,
    ) -> Result<()> {
        let strategy = self.determine_resolver_strategy(&property_directive, &field_info)?;
        
        let resolver = FieldResolver {
            field_path: field_path.clone(),
            property_directive,
            field_info,
            strategy,
            custom_resolver: None,
        };
        
        self.field_resolvers.insert(field_path, resolver);
        Ok(())
    }

    /// Register a type resolver
    pub fn register_type_resolver(
        &mut self,
        type_name: String,
        class_directive: ClassDirective,
        type_info: GraphQLTypeInfo,
    ) -> Result<()> {
        let strategy = self.determine_type_resolver_strategy(&class_directive, &type_info)?;
        
        let resolver = TypeResolver {
            type_name: type_name.clone(),
            class_directive,
            type_info,
            strategy,
        };
        
        self.type_resolvers.insert(type_name, resolver);
        Ok(())
    }

    /// Generate a field resolver function
    pub fn generate_field_resolver(
        &self,
        field_path: &str,
    ) -> Result<impl Fn(ResolverContext<'_>) -> FieldFuture<'_> + Send + Sync + 'static> {
        let resolver = self.field_resolvers.get(field_path)
            .ok_or_else(|| OxiGraphQLError::resolver_generation(format!(
                "No resolver registered for field: {}",
                field_path
            )))?
            .clone();
        
        let store = self.store.clone();
        let type_mapper = self.type_mapper.clone();
        let query_transformer = self.query_transformer.clone();
        let config = self.config.clone();
        
        Ok(move |ctx: ResolverContext<'_>| {
            let resolver = resolver.clone();
            let store = store.clone();
            let type_mapper = type_mapper.clone();
            let query_transformer = query_transformer.clone();
            let config = config.clone();
            
            Box::pin(async move {
                let resolution_ctx = ResolutionContext {
                    graphql_context: &ctx.ctx,
                    parent: &ctx.parent,
                    args: &ctx.args,
                    depth: 0, // TODO: Track actual depth
                    selection_set: ctx.field.selection_set.as_ref(),
                };
                
                resolve_field(&resolution_ctx, &resolver, &store, &type_mapper, &query_transformer, &config).await
            })
        })
    }

    /// Generate a type resolver function
    pub fn generate_type_resolver(
        &self,
        type_name: &str,
    ) -> Result<impl Fn(&Value) -> Option<String> + Send + Sync + 'static> {
        let resolver = self.type_resolvers.get(type_name)
            .ok_or_else(|| OxiGraphQLError::resolver_generation(format!(
                "No type resolver registered for: {}",
                type_name
            )))?
            .clone();
        
        let store = self.store.clone();
        let type_mapper = self.type_mapper.clone();
        
        Ok(move |value: &Value| -> Option<String> {
            // This would typically be an async function, but GraphQL type resolvers
            // are synchronous. In practice, this would need to be pre-resolved
            // or use cached type information.
            resolve_type_sync(value, &resolver, &store, &type_mapper)
        })
    }

    /// Determine the appropriate resolver strategy for a field
    fn determine_resolver_strategy(
        &self,
        property_directive: &PropertyDirective,
        field_info: &GraphQLFieldInfo,
    ) -> Result<ResolverStrategy> {
        // Simple direct property access for most cases
        let cardinality = if field_info.list {
            if field_info.nullable {
                PropertyCardinality::List
            } else {
                PropertyCardinality::NonEmptyList
            }
        } else if field_info.nullable {
            PropertyCardinality::Optional
        } else {
            PropertyCardinality::Required
        };
        
        Ok(ResolverStrategy::DirectProperty {
            property_uri: property_directive.uri.clone(),
            cardinality,
        })
    }

    /// Determine the appropriate type resolver strategy
    fn determine_type_resolver_strategy(
        &self,
        class_directive: &ClassDirective,
        type_info: &GraphQLTypeInfo,
    ) -> Result<TypeResolverStrategy> {
        // Default to using rdf:type for type resolution
        Ok(TypeResolverStrategy::RdfType)
    }

    /// Get all registered field resolvers
    pub fn get_field_resolvers(&self) -> &HashMap<String, FieldResolver> {
        &self.field_resolvers
    }

    /// Get all registered type resolvers
    pub fn get_type_resolvers(&self) -> &HashMap<String, TypeResolver> {
        &self.type_resolvers
    }
}

/// Resolve a field value using the appropriate strategy
async fn resolve_field(
    context: &ResolutionContext<'_>,
    resolver: &FieldResolver,
    store: &Store,
    type_mapper: &TypeMapper,
    query_transformer: &QueryTransformer,
    config: &ResolverConfig,
) -> Result<FieldValue<'static>> {
    // Check depth limit
    if context.depth > config.max_depth {
        return Err(OxiGraphQLError::resolver_generation(
            "Maximum resolution depth exceeded".to_string()
        ));
    }
    
    match &resolver.strategy {
        ResolverStrategy::DirectProperty { property_uri, cardinality } => {
            resolve_direct_property(
                context,
                property_uri,
                cardinality,
                store,
                type_mapper,
            ).await
        }
        
        ResolverStrategy::ComplexQuery { query_template, parameters } => {
            resolve_complex_query(
                context,
                query_template,
                parameters,
                store,
                type_mapper,
                query_transformer,
            ).await
        }
        
        ResolverStrategy::Aggregation { function, property_uri, group_by } => {
            resolve_aggregation(
                context,
                function,
                property_uri,
                group_by.as_ref(),
                store,
                type_mapper,
            ).await
        }
        
        ResolverStrategy::CrossReference { target_type, join_property, inverse } => {
            resolve_cross_reference(
                context,
                target_type,
                join_property,
                *inverse,
                store,
                type_mapper,
            ).await
        }
        
        ResolverStrategy::Custom { resolver_id } => {
            if let Some(custom_resolver) = &resolver.custom_resolver {
                let value = custom_resolver.resolve(context, resolver).await?;
                Ok(FieldValue::value(value))
            } else {
                Err(OxiGraphQLError::resolver_generation(format!(
                    "Custom resolver not found: {}",
                    resolver_id
                )))
            }
        }
    }
}

/// Resolve a direct property access
async fn resolve_direct_property(
    context: &ResolutionContext<'_>,
    property_uri: &str,
    cardinality: &PropertyCardinality,
    store: &Store,
    type_mapper: &TypeMapper,
) -> Result<FieldValue<'static>> {
    // Extract subject URI from parent object
    let subject_uri = extract_subject_uri(context.parent)?;
    
    // Build SPARQL query for property values
    let query_str = format!(
        "SELECT ?value WHERE {{ <{}> <{}> ?value }}",
        subject_uri, property_uri
    );
    
    // Execute query
    let query = spargebra::Query::parse(&query_str, None)
        .map_err(|e| OxiGraphQLError::sparql_generation(e.to_string()))?;
    
    let results = store.query(query)
        .map_err(|e| OxiGraphQLError::sparql_execution(e.to_string()))?;
    
    // Process results based on cardinality
    match results {
        QueryResults::Solutions(solutions) => {
            let mut values = Vec::new();
            
            for solution in solutions {
                let solution = solution
                    .map_err(|e| OxiGraphQLError::sparql_execution(e.to_string()))?;
                
                if let Some(term) = solution.get("value") {
                    let value = convert_term_to_value(term, type_mapper)?;
                    values.push(value);
                }
            }
            
            // Return appropriate value based on cardinality
            match cardinality {
                PropertyCardinality::Optional | PropertyCardinality::Required => {
                    Ok(FieldValue::value(values.into_iter().next().unwrap_or(Value::Null)))
                }
                PropertyCardinality::List | PropertyCardinality::NonEmptyList => {
                    Ok(FieldValue::list(values))
                }
            }
        }
        _ => {
            Err(OxiGraphQLError::sparql_execution(
                "Unexpected query result type".to_string()
            ))
        }
    }
}

/// Resolve a complex query with parameters
async fn resolve_complex_query(
    context: &ResolutionContext<'_>,
    query_template: &str,
    parameters: &[QueryParameter],
    store: &Store,
    type_mapper: &TypeMapper,
    query_transformer: &QueryTransformer,
) -> Result<FieldValue<'static>> {
    // Substitute parameters in query template
    let mut query_str = query_template.to_string();
    
    for param in parameters {
        let value = resolve_parameter_value(param, context)?;
        let param_placeholder = format!("${}", param.name);
        query_str = query_str.replace(&param_placeholder, &value);
    }
    
    // Execute the parameterized query
    let query = spargebra::Query::parse(&query_str, None)
        .map_err(|e| OxiGraphQLError::sparql_generation(e.to_string()))?;
    
    let results = store.query(query)
        .map_err(|e| OxiGraphQLError::sparql_execution(e.to_string()))?;
    
    // Convert results to GraphQL values
    convert_query_results_to_value(results, type_mapper)
}

/// Resolve an aggregation query
async fn resolve_aggregation(
    context: &ResolutionContext<'_>,
    function: &AggregationFunction,
    property_uri: &str,
    group_by: Option<&String>,
    store: &Store,
    type_mapper: &TypeMapper,
) -> Result<FieldValue<'static>> {
    let subject_uri = extract_subject_uri(context.parent)?;
    
    let agg_expr = match function {
        AggregationFunction::Count => "COUNT(?value)".to_string(),
        AggregationFunction::Sum => "SUM(?value)".to_string(),
        AggregationFunction::Average => "AVG(?value)".to_string(),
        AggregationFunction::Min => "MIN(?value)".to_string(),
        AggregationFunction::Max => "MAX(?value)".to_string(),
        AggregationFunction::GroupConcat { separator } => {
            let sep = separator.as_deref().unwrap_or(" ");
            format!("GROUP_CONCAT(?value; SEPARATOR='{}')", sep)
        }
    };
    
    let group_clause = if let Some(group_field) = group_by {
        format!("GROUP BY ?{}", group_field)
    } else {
        String::new()
    };
    
    let query_str = format!(
        "SELECT ({} AS ?result) WHERE {{ <{}> <{}> ?value }} {}",
        agg_expr, subject_uri, property_uri, group_clause
    );
    
    let query = spargebra::Query::parse(&query_str, None)
        .map_err(|e| OxiGraphQLError::sparql_generation(e.to_string()))?;
    
    let results = store.query(query)
        .map_err(|e| OxiGraphQLError::sparql_execution(e.to_string()))?;
    
    convert_query_results_to_value(results, type_mapper)
}

/// Resolve a cross-reference to another type
async fn resolve_cross_reference(
    context: &ResolutionContext<'_>,
    target_type: &str,
    join_property: &str,
    inverse: bool,
    store: &Store,
    type_mapper: &TypeMapper,
) -> Result<FieldValue<'static>> {
    let subject_uri = extract_subject_uri(context.parent)?;
    
    let (subject_var, object_var) = if inverse {
        ("?target", &format!("<{}>", subject_uri))
    } else {
        (&format!("<{}>", subject_uri), "?target")
    };
    
    let query_str = format!(
        "SELECT ?target WHERE {{ {} <{}> {} }}",
        subject_var, join_property, object_var
    );
    
    let query = spargebra::Query::parse(&query_str, None)
        .map_err(|e| OxiGraphQLError::sparql_generation(e.to_string()))?;
    
    let results = store.query(query)
        .map_err(|e| OxiGraphQLError::sparql_execution(e.to_string()))?;
    
    convert_query_results_to_value(results, type_mapper)
}

/// Resolve type for union/interface types (synchronous version)
fn resolve_type_sync(
    value: &Value,
    resolver: &TypeResolver,
    store: &Store,
    type_mapper: &TypeMapper,
) -> Option<String> {
    // This would typically require async operations to query the store
    // In practice, type information should be included in the resolved value
    // or cached from previous queries
    
    match &resolver.strategy {
        TypeResolverStrategy::RdfType => {
            // Look for __typename field in the value
            if let Value::Object(obj) = value {
                if let Some(Value::String(type_name)) = obj.get("__typename") {
                    return Some(type_name.clone());
                }
            }
            None
        }
        
        TypeResolverStrategy::PropertyDiscriminator { property_uri, type_mappings } => {
            // This would require querying the store, which is async
            // For now, return None and expect type information to be pre-resolved
            None
        }
        
        TypeResolverStrategy::Custom { resolver_id: _ } => {
            // Custom type resolution logic would go here
            None
        }
    }
}

/// Extract subject URI from parent object
fn extract_subject_uri(parent: &Value) -> Result<String> {
    match parent {
        Value::Object(obj) => {
            if let Some(Value::String(uri)) = obj.get("id") {
                Ok(uri.clone())
            } else if let Some(Value::String(uri)) = obj.get("__id") {
                Ok(uri.clone())
            } else {
                Err(OxiGraphQLError::resolver_generation(
                    "No subject URI found in parent object".to_string()
                ))
            }
        }
        _ => {
            Err(OxiGraphQLError::resolver_generation(
                "Parent is not an object".to_string()
            ))
        }
    }
}

/// Convert RDF term to GraphQL value
fn convert_term_to_value(term: &oxigraph::model::Term, type_mapper: &TypeMapper) -> Result<Value> {
    match term {
        oxigraph::model::Term::NamedNode(node) => Ok(Value::String(node.as_str().to_string())),
        oxigraph::model::Term::BlankNode(_) => Ok(Value::Null), // Handle blank nodes as null
        oxigraph::model::Term::Literal(literal) => type_mapper.convert_literal_to_value(literal),
        oxigraph::model::Term::Triple(_) => Ok(Value::Null), // RDF-star triples not supported yet
    }
}

/// Convert SPARQL query results to GraphQL value
fn convert_query_results_to_value(
    results: QueryResults,
    type_mapper: &TypeMapper,
) -> Result<FieldValue<'static>> {
    match results {
        QueryResults::Solutions(solutions) => {
            let mut values = Vec::new();
            
            for solution in solutions {
                let solution = solution
                    .map_err(|e| OxiGraphQLError::sparql_execution(e.to_string()))?;
                
                let mut obj = serde_json::Map::new();
                for (var, term) in solution.iter() {
                    let value = convert_term_to_value(term, type_mapper)?;
                    obj.insert(var.as_str().to_string(), value);
                }
                
                values.push(Value::Object(obj));
            }
            
            if values.len() == 1 {
                Ok(FieldValue::value(values.into_iter().next().unwrap()))
            } else {
                Ok(FieldValue::list(values))
            }
        }
        
        QueryResults::Boolean(b) => Ok(FieldValue::value(Value::Boolean(b))),
        QueryResults::Graph(_) => {
            Err(OxiGraphQLError::sparql_execution(
                "Graph results not supported for field resolution".to_string()
            ))
        }
    }
}

/// Resolve parameter value from context
fn resolve_parameter_value(
    param: &QueryParameter,
    context: &ResolutionContext<'_>,
) -> Result<String> {
    match &param.source {
        ParameterSource::ParentField { field_name } => {
            if let Value::Object(obj) = context.parent {
                if let Some(value) = obj.get(field_name) {
                    Ok(value_to_string(value))
                } else {
                    Err(OxiGraphQLError::resolver_generation(format!(
                        "Parent field '{}' not found",
                        field_name
                    )))
                }
            } else {
                Err(OxiGraphQLError::resolver_generation(
                    "Parent is not an object".to_string()
                ))
            }
        }
        
        ParameterSource::Argument { arg_name } => {
            if let Some(value) = context.args.get(arg_name) {
                Ok(value_to_string(value))
            } else {
                Err(OxiGraphQLError::resolver_generation(format!(
                    "Argument '{}' not found",
                    arg_name
                )))
            }
        }
        
        ParameterSource::Context { key } => {
            // Access GraphQL context data
            // This would depend on how context data is stored
            Err(OxiGraphQLError::resolver_generation(
                "Context parameter resolution not implemented".to_string()
            ))
        }
        
        ParameterSource::Static { value } => {
            Ok(value.to_string())
        }
    }
}

/// Convert GraphQL value to string for query parameter substitution
fn value_to_string(value: &Value) -> String {
    match value {
        Value::String(s) => s.clone(),
        Value::Number(n) => n.to_string(),
        Value::Boolean(b) => b.to_string(),
        Value::Null => "null".to_string(),
        _ => value.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use indexmap::IndexMap;

    #[test]
    fn test_resolver_config_default() {
        let config = ResolverConfig::default();
        assert_eq!(config.max_depth, 10);
        assert!(config.enable_batching);
        assert_eq!(config.default_limit, 100);
    }

    #[test]
    fn test_field_resolver_creation() {
        let property_directive = PropertyDirective {
            uri: "http://example.org/name".to_string(),
            domain: None,
            range: Some("String".to_string()),
            functional: true,
            inverse_functional: false,
            transitive: false,
            symmetric: false,
            inverse_of: None,
            annotations: HashMap::new(),
        };
        
        let field_info = GraphQLFieldInfo {
            name: "name".to_string(),
            type_ref: "String".to_string(),
            source_property: "http://example.org/name".to_string(),
            nullable: false,
            list: false,
            arguments: Vec::new(),
            metadata: Default::default(),
        };
        
        let resolver = FieldResolver {
            field_path: "Person.name".to_string(),
            property_directive,
            field_info,
            strategy: ResolverStrategy::DirectProperty {
                property_uri: "http://example.org/name".to_string(),
                cardinality: PropertyCardinality::Required,
            },
            custom_resolver: None,
        };
        
        assert_eq!(resolver.field_path, "Person.name");
    }

    #[tokio::test]
    async fn test_resolver_generator_creation() {
        let store = Arc::new(Store::new().unwrap());
        let type_mapper = Arc::new(TypeMapper::new(IndexMap::new()));
        let query_transformer = Arc::new(
            QueryTransformer::new(
                crate::GeneratorConfig::default(),
                None,
            ).unwrap()
        );
        let config = ResolverConfig::default();
        
        let generator = ResolverGenerator::new(store, type_mapper, query_transformer, config);
        assert!(generator.field_resolvers.is_empty());
        assert!(generator.type_resolvers.is_empty());
    }
}