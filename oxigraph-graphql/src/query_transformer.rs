//! GraphQL to SPARQL query transformation with level-by-level processing

use crate::{GeneratorConfig, Result, OxiGraphQLError};
use async_graphql::parser::{parse_query, types::*};
use oxigraph::{store::Store, sparql::QueryResults, model::*};
use std::collections::{HashMap, VecDeque};
use std::sync::Arc;
use parking_lot::RwLock;
use lru::LruCache;
use tracing::{debug, info, trace};

/// Transforms GraphQL queries to SPARQL and executes them
pub struct QueryTransformer {
    config: GeneratorConfig,
    store: Arc<Store>,
    cache: Option<Arc<RwLock<LruCache<String, serde_json::Value>>>>,
}

impl QueryTransformer {
    pub fn new(
        config: GeneratorConfig,
        cache: Option<Arc<RwLock<LruCache<String, serde_json::Value>>>>,
    ) -> Result<Self> {
        Ok(Self {
            store: config.store.clone(),
            config,
            cache,
        })
    }

    /// Execute a GraphQL query by transforming it to SPARQL
    pub async fn execute(&self, graphql_query: &str) -> Result<serde_json::Value> {
        info!("Executing GraphQL query");
        
        // Check cache first
        if let Some(cache) = &self.cache {
            let cache_key = self.compute_cache_key(graphql_query);
            if let Some(cached_result) = cache.read().get(&cache_key) {
                debug!("Returning cached result");
                return Ok(cached_result.clone());
            }
        }

        // Parse GraphQL query
        let document = parse_query(graphql_query)?;
        
        // Extract query levels for level-by-level processing
        let levels = self.extract_query_levels(&document)?;
        
        // Execute SPARQL queries level by level
        let result = self.execute_levels(levels).await?;
        
        // Cache the result
        if let Some(cache) = &self.cache {
            let cache_key = self.compute_cache_key(graphql_query);
            cache.write().put(cache_key, result.clone());
        }

        Ok(result)
    }

    /// Extract query levels from GraphQL document
    fn extract_query_levels(&self, document: &ExecutableDocument) -> Result<Vec<QueryLevel>> {
        let mut levels = Vec::new();
        
        for definition in &document.operations {
            if let OperationDefinition::Query(query) = &definition.1.node {
                let mut current_level = 0;
                let mut level_queue = VecDeque::new();
                
                // Start with root selections
                for selection in &query.selection_set.node.items {
                    level_queue.push_back((0, selection.clone()));
                }
                
                // Process selections breadth-first to group by level
                let mut level_map: HashMap<usize, Vec<FieldSelection>> = HashMap::new();
                
                while let Some((level, selection)) = level_queue.pop_front() {
                    match &selection.node {
                        Selection::Field(field) => {
                            let field_selection = FieldSelection {
                                name: field.node.name.node.to_string(),
                                alias: field.node.alias.as_ref().map(|a| a.node.to_string()),
                                arguments: self.extract_arguments(&field.node.arguments),
                                directives: self.extract_directives(&field.node.directives),
                            };
                            
                            level_map.entry(level).or_insert_with(Vec::new).push(field_selection);
                            
                            // Add nested selections to queue
                            for nested in &field.node.selection_set.node.items {
                                level_queue.push_back((level + 1, nested.clone()));
                            }
                        }
                        Selection::FragmentSpread(_) | Selection::InlineFragment(_) => {
                            // Handle fragments if needed
                            warn!("Fragment support not yet implemented");
                        }
                    }
                }
                
                // Convert level map to ordered levels
                for level in 0..=level_map.len() {
                    if let Some(selections) = level_map.get(&level) {
                        levels.push(QueryLevel {
                            depth: level,
                            selections: selections.clone(),
                            bindings: None,
                        });
                    }
                }
            }
        }
        
        debug!("Extracted {} query levels", levels.len());
        Ok(levels)
    }

    /// Execute query levels sequentially
    async fn execute_levels(&self, mut levels: Vec<QueryLevel>) -> Result<serde_json::Value> {
        let mut all_results = Vec::new();
        let mut previous_bindings: Option<Vec<String>> = None;
        
        for (idx, level) in levels.iter_mut().enumerate() {
            debug!("Processing level {}", idx);
            
            // Set bindings from previous level
            level.bindings = previous_bindings.clone();
            
            // Generate SPARQL CONSTRUCT query for this level
            let sparql_query = self.generate_construct_query(level)?;
            trace!("Generated SPARQL: {}", sparql_query);
            
            // Execute SPARQL query
            let results = self.execute_sparql(&sparql_query).await?;
            
            // Extract bindings for next level
            previous_bindings = Some(self.extract_bindings_from_results(&results)?);
            
            all_results.push(results);
        }
        
        // Combine results from all levels into nested JSON
        self.combine_level_results(all_results)
    }

    /// Generate SPARQL CONSTRUCT query for a level
    fn generate_construct_query(&self, level: &QueryLevel) -> Result<String> {
        let mut construct_patterns = Vec::new();
        let mut where_patterns = Vec::new();
        let mut filters = Vec::new();
        
        // Add VALUES clause if we have bindings from previous level
        if let Some(bindings) = &level.bindings {
            if !bindings.is_empty() {
                let values = bindings.iter()
                    .map(|uri| format!("(<{}>)", uri))
                    .collect::<Vec<_>>()
                    .join(" ");
                where_patterns.push(format!("VALUES (?__s{}) {{ {} }}", level.depth, values));
            }
        }
        
        // Generate patterns for each field selection
        for selection in &level.selections {
            let subject_var = format!("?__s{}", level.depth);
            let object_var = format!("?__o{}_{}", level.depth, selection.name);
            let property_uri = self.resolve_property_uri(&selection.name)?;
            
            // Add CONSTRUCT pattern
            construct_patterns.push(format!(
                "{} <{}> {} .",
                subject_var, property_uri, object_var
            ));
            
            // Add WHERE pattern
            where_patterns.push(format!(
                "{} <{}> {} .",
                subject_var, property_uri, object_var
            ));
            
            // Handle filters from arguments
            if let Some(filter_arg) = selection.arguments.get("filter") {
                if let serde_json::Value::String(filter_expr) = filter_arg {
                    // Replace GraphQL field references with SPARQL variables
                    let sparql_filter = self.transform_filter_expression(filter_expr, level.depth)?;
                    filters.push(format!("FILTER ({})", sparql_filter));
                }
            }
            
            // Handle required fields
            if let Some(require_arg) = selection.arguments.get("require") {
                if let serde_json::Value::Array(fields) = require_arg {
                    for field in fields {
                        if let serde_json::Value::String(field_name) = field {
                            filters.push(format!("FILTER (BOUND(?{}))", field_name));
                        }
                    }
                }
            }
        }
        
        // Add OFFSET and LIMIT
        let mut modifiers = Vec::new();
        for selection in &level.selections {
            if let Some(offset) = selection.arguments.get("offset") {
                if let serde_json::Value::Number(n) = offset {
                    modifiers.push(format!("OFFSET {}", n));
                }
            }
            if let Some(limit) = selection.arguments.get("limit") {
                if let serde_json::Value::Number(n) = limit {
                    modifiers.push(format!("LIMIT {}", n));
                }
            }
        }
        
        // Build final query
        let mut query = format!(
            "CONSTRUCT {{ {} }} WHERE {{ {} {} }}",
            construct_patterns.join(" "),
            where_patterns.join(" "),
            filters.join(" ")
        );
        
        if !modifiers.is_empty() {
            query.push_str(&format!(" {}", modifiers.join(" ")));
        }
        
        Ok(query)
    }

    /// Execute SPARQL query against the store
    async fn execute_sparql(&self, query: &str) -> Result<SparqlResults> {
        let results = self.store.query(query)?;
        
        match results {
            QueryResults::Graph(graph) => {
                let mut triples = Vec::new();
                for triple in graph {
                    let triple = triple?;
                    triples.push(SparqlTriple {
                        subject: term_to_string(&triple.subject.into()),
                        predicate: term_to_string(&triple.predicate.into()),
                        object: term_to_string(&triple.object),
                    });
                }
                Ok(SparqlResults::Graph(triples))
            }
            _ => Err(OxiGraphQLError::QueryError(
                "Expected CONSTRUCT query results".to_string()
            )),
        }
    }

    /// Extract bindings (URIs) from SPARQL results for next level
    fn extract_bindings_from_results(&self, results: &SparqlResults) -> Result<Vec<String>> {
        let mut bindings = Vec::new();
        
        if let SparqlResults::Graph(triples) = results {
            for triple in triples {
                // Extract object URIs as bindings for next level
                if triple.object.starts_with("http://") || triple.object.starts_with("https://") {
                    bindings.push(triple.object.clone());
                }
            }
        }
        
        Ok(bindings)
    }

    /// Combine results from all levels into nested JSON structure
    fn combine_level_results(&self, results: Vec<SparqlResults>) -> Result<serde_json::Value> {
        // Start with empty result
        let mut combined = serde_json::json!({});
        
        // Process each level's results
        for (level, level_results) in results.iter().enumerate() {
            if let SparqlResults::Graph(triples) = level_results {
                // Group triples by subject
                let mut subject_map: HashMap<String, Vec<&SparqlTriple>> = HashMap::new();
                for triple in triples {
                    subject_map.entry(triple.subject.clone()).or_insert_with(Vec::new).push(triple);
                }
                
                // Build JSON structure
                let mut level_json = serde_json::json!([]);
                for (subject, subject_triples) in subject_map {
                    let mut object_json = serde_json::json!({
                        "id": subject
                    });
                    
                    for triple in subject_triples {
                        let property_name = self.uri_to_field_name(&triple.predicate);
                        object_json[property_name] = serde_json::json!(triple.object);
                    }
                    
                    if let serde_json::Value::Array(ref mut arr) = level_json {
                        arr.push(object_json);
                    }
                }
                
                // Merge with combined results
                if level == 0 {
                    combined = level_json;
                } else {
                    // Nest results based on level
                    self.nest_level_results(&mut combined, level_json, level)?;
                }
            }
        }
        
        Ok(combined)
    }

    /// Nest results from a level into the combined structure
    fn nest_level_results(
        &self,
        combined: &mut serde_json::Value,
        level_results: serde_json::Value,
        level: usize,
    ) -> Result<()> {
        // This is a simplified version - actual implementation would need to
        // properly match objects based on relationships
        // For now, just add as a nested field
        if let serde_json::Value::Array(ref mut arr) = combined {
            for item in arr {
                item["nested"] = level_results.clone();
            }
        }
        Ok(())
    }

    /// Extract arguments from GraphQL field
    fn extract_arguments(&self, arguments: &[(Positioned<Name>, Positioned<Value>)]) -> HashMap<String, serde_json::Value> {
        let mut args = HashMap::new();
        for (name, value) in arguments {
            args.insert(
                name.node.to_string(),
                self.graphql_value_to_json(&value.node),
            );
        }
        args
    }

    /// Extract directives from GraphQL field
    fn extract_directives(&self, directives: &[Positioned<Directive>]) -> Vec<String> {
        directives.iter().map(|d| d.node.name.node.to_string()).collect()
    }

    /// Convert GraphQL value to JSON
    fn graphql_value_to_json(&self, value: &Value) -> serde_json::Value {
        match value {
            Value::Null => serde_json::Value::Null,
            Value::Number(n) => serde_json::json!(n.as_f64()),
            Value::String(s) => serde_json::Value::String(s.clone()),
            Value::Boolean(b) => serde_json::Value::Bool(*b),
            Value::Enum(e) => serde_json::Value::String(e.to_string()),
            Value::List(l) => {
                let items: Vec<serde_json::Value> = l.iter()
                    .map(|v| self.graphql_value_to_json(v))
                    .collect();
                serde_json::Value::Array(items)
            }
            Value::Object(o) => {
                let mut map = serde_json::Map::new();
                for (k, v) in o {
                    map.insert(k.to_string(), self.graphql_value_to_json(v));
                }
                serde_json::Value::Object(map)
            }
            Value::Variable(v) => serde_json::Value::String(format!("${}", v)),
        }
    }

    /// Resolve property URI from field name
    fn resolve_property_uri(&self, field_name: &str) -> Result<String> {
        // This would use the schema mappings to resolve the actual URI
        // For now, return a placeholder
        Ok(format!("http://example.org/property/{}", field_name))
    }

    /// Convert URI to field name
    fn uri_to_field_name(&self, uri: &str) -> String {
        if let Some(hash_pos) = uri.rfind('#') {
            uri[hash_pos + 1..].to_string()
        } else if let Some(slash_pos) = uri.rfind('/') {
            uri[slash_pos + 1..].to_string()
        } else {
            uri.to_string()
        }
    }

    /// Transform filter expression from GraphQL to SPARQL
    fn transform_filter_expression(&self, expr: &str, level: usize) -> Result<String> {
        // Replace GraphQL field references with SPARQL variables
        let mut result = expr.to_string();
        
        // Simple replacement - actual implementation would need proper parsing
        result = result.replace("?", &format!("?__v{}_", level));
        
        Ok(result)
    }

    /// Compute cache key for a query
    fn compute_cache_key(&self, query: &str) -> String {
        use sha2::{Sha256, Digest};
        let mut hasher = Sha256::new();
        hasher.update(query.as_bytes());
        format!("{:x}", hasher.finalize())
    }
}

/// Represents a query level for level-by-level processing
#[derive(Debug, Clone)]
struct QueryLevel {
    depth: usize,
    selections: Vec<FieldSelection>,
    bindings: Option<Vec<String>>,
}

/// Represents a field selection in a query
#[derive(Debug, Clone)]
struct FieldSelection {
    name: String,
    alias: Option<String>,
    arguments: HashMap<String, serde_json::Value>,
    directives: Vec<String>,
}

/// SPARQL query results
#[derive(Debug, Clone)]
enum SparqlResults {
    Graph(Vec<SparqlTriple>),
}

/// Represents a SPARQL triple
#[derive(Debug, Clone)]
struct SparqlTriple {
    subject: String,
    predicate: String,
    object: String,
}

/// Convert RDF term to string
fn term_to_string(term: &Term) -> String {
    match term {
        Term::NamedNode(n) => n.as_str().to_string(),
        Term::BlankNode(b) => format!("_:{}", b.as_str()),
        Term::Literal(l) => l.value().to_string(),
    }
}