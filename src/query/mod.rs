pub mod sparql;

use std::sync::Arc;
use oxigraph::sparql::{QueryResults, QuerySolution};
use oxigraph::model::{Term, Literal};
use serde::{Deserialize, Serialize};
use serde_json::{Value, Map};
use tracing::{debug, error};

use crate::graph::KnowledgeGraph;
use crate::error::QueryError;

pub use sparql::CommonQueries;

/// Query engine for executing SPARQL queries and formatting results
pub struct QueryEngine {
    graph: Arc<KnowledgeGraph>,
    config: QueryConfig,
}

#[derive(Debug, Clone)]
pub struct QueryConfig {
    pub default_limit: Option<usize>,
    pub max_query_complexity: usize,
    pub timeout_seconds: u64,
    pub enable_query_optimization: bool,
}

impl Default for QueryConfig {
    fn default() -> Self {
        Self {
            default_limit: Some(1000),
            max_query_complexity: 100,
            timeout_seconds: 30,
            enable_query_optimization: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum QueryFormat {
    Json,
    Table,
    Turtle,
    NTriples,
    Csv,
    Xml,
}

impl QueryFormat {
    pub fn from_string(s: &str) -> Result<Self, QueryError> {
        match s.to_lowercase().as_str() {
            "json" => Ok(Self::Json),
            "table" => Ok(Self::Table),
            "turtle" | "ttl" => Ok(Self::Turtle),
            "ntriples" | "nt" => Ok(Self::NTriples),
            "csv" => Ok(Self::Csv),
            "xml" => Ok(Self::Xml),
            _ => Err(QueryError::UnsupportedFormat { format: s.to_string() }),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QueryResult {
    pub query: String,
    pub format: QueryFormat,
    pub execution_time: std::time::Duration,
    pub result_count: usize,
    pub data: String,
    pub metadata: QueryMetadata,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QueryMetadata {
    pub variables: Vec<String>,
    pub query_type: QueryType,
    pub has_more_results: bool,
    pub total_execution_time: std::time::Duration,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum QueryType {
    Select,
    Construct,
    Ask,
    Describe,
    Update,
}

impl QueryEngine {
    pub fn new(graph: Arc<KnowledgeGraph>, config: QueryConfig) -> Self {
        Self { graph, config }
    }

    pub fn with_default_config(graph: Arc<KnowledgeGraph>) -> Self {
        Self::new(graph, QueryConfig::default())
    }

    /// Execute a SPARQL query and return formatted results
    pub async fn execute_query(
        &self,
        query: &str,
        format: QueryFormat,
        limit: Option<usize>,
    ) -> Result<QueryResult, QueryError> {
        let start_time = std::time::Instant::now();
        
        debug!("Executing query: {}", query);
        
        // Validate query complexity
        self.validate_query_complexity(query)?;
        
        // Apply default limit if none specified and format supports it
        let final_query = self.apply_limit_if_needed(query, limit)?;
        
        // Execute the query
        let results = self.graph.execute_sparql(&final_query)
            .map_err(|e| QueryError::ExecutionError {
                query: query.to_string(),
                error: e.to_string(),
            })?;
        
        let execution_time = start_time.elapsed();
        
        // Format results
        let (formatted_data, metadata) = self.format_results(results, format.clone(), execution_time).await?;
        
        Ok(QueryResult {
            query: query.to_string(),
            format,
            execution_time,
            result_count: metadata.variables.len(),
            data: formatted_data,
            metadata,
        })
    }

    /// Validate SPARQL query syntax
    pub fn validate_query(&self, query: &str) -> Result<QueryType, QueryError> {
        let trimmed = query.trim().to_uppercase();
        
        let query_type = if trimmed.starts_with("SELECT") {
            QueryType::Select
        } else if trimmed.starts_with("CONSTRUCT") {
            QueryType::Construct
        } else if trimmed.starts_with("ASK") {
            QueryType::Ask
        } else if trimmed.starts_with("DESCRIBE") {
            QueryType::Describe
        } else if trimmed.starts_with("INSERT") || trimmed.starts_with("DELETE") {
            QueryType::Update
        } else {
            return Err(QueryError::InvalidSyntax {
                query: query.to_string(),
                error: "Unknown query type".to_string(),
            });
        };

        // Additional syntax validation could be added here
        
        Ok(query_type)
    }

    fn validate_query_complexity(&self, query: &str) -> Result<(), QueryError> {
        // Simple complexity estimation based on keywords and clauses
        let complexity_keywords = [
            "UNION", "OPTIONAL", "FILTER", "GROUP BY", "ORDER BY", 
            "DISTINCT", "REDUCED", "LIMIT", "OFFSET"
        ];
        
        let mut complexity_score = 0;
        for keyword in &complexity_keywords {
            complexity_score += query.to_uppercase().matches(keyword).count();
        }
        
        // Count nested blocks
        complexity_score += query.matches('{').count();
        
        if complexity_score > self.config.max_query_complexity {
            return Err(QueryError::ComplexityExceeded {
                query: query.to_string(),
                score: complexity_score,
                max_allowed: self.config.max_query_complexity,
            });
        }
        
        Ok(())
    }

    fn apply_limit_if_needed(&self, query: &str, limit: Option<usize>) -> Result<String, QueryError> {
        let mut final_query = query.to_string();
        
        // Check if query already has a LIMIT clause
        if !query.to_uppercase().contains("LIMIT") {
            if let Some(limit_value) = limit.or(self.config.default_limit) {
                // Only apply to SELECT queries
                if query.trim().to_uppercase().starts_with("SELECT") {
                    final_query.push_str(&format!(" LIMIT {}", limit_value));
                }
            }
        }
        
        Ok(final_query)
    }

    async fn format_results(
        &self,
        results: QueryResults,
        format: QueryFormat,
        execution_time: std::time::Duration,
    ) -> Result<(String, QueryMetadata), QueryError> {
        match results {
            QueryResults::Solutions(solutions) => {
                self.format_solution_results(solutions, format, execution_time).await
            }
            QueryResults::Graph(graph) => {
                self.format_graph_results(graph, format, execution_time).await
            }
            QueryResults::Boolean(boolean) => {
                self.format_boolean_result(boolean, format, execution_time).await
            }
        }
    }

    async fn format_solution_results(
        &self,
        mut solutions: oxigraph::sparql::QuerySolutionIter,
        format: QueryFormat,
        execution_time: std::time::Duration,
    ) -> Result<(String, QueryMetadata), QueryError> {
        let mut all_solutions = Vec::new();
        let mut variables = Vec::new();
        
        // Collect all solutions
        while let Some(solution) = solutions.next() {
            match solution {
                Ok(solution) => {
                    if variables.is_empty() {
                        variables = solution.variables().map(|v| v.as_str().to_string()).collect();
                    }
                    all_solutions.push(solution);
                }
                Err(e) => {
                    error!("Error reading solution: {}", e);
                    break;
                }
            }
        }

        let formatted_data = match format {
            QueryFormat::Json => self.solutions_to_json(&all_solutions, &variables)?,
            QueryFormat::Table => self.solutions_to_table(&all_solutions, &variables)?,
            QueryFormat::Csv => self.solutions_to_csv(&all_solutions, &variables)?,
            QueryFormat::Xml => self.solutions_to_xml(&all_solutions, &variables)?,
            _ => return Err(QueryError::UnsupportedFormat { 
                format: format!("{:?}", format) 
            }),
        };

        let metadata = QueryMetadata {
            variables,
            query_type: QueryType::Select,
            has_more_results: false,
            total_execution_time: execution_time,
        };

        Ok((formatted_data, metadata))
    }

    async fn format_graph_results(
        &self,
        graph: oxigraph::sparql::QueryTripleIter,
        format: QueryFormat,
        execution_time: std::time::Duration,
    ) -> Result<(String, QueryMetadata), QueryError> {
        let mut triples = Vec::new();
        
        for triple in graph {
            match triple {
                Ok(triple) => triples.push(triple),
                Err(e) => {
                    error!("Error reading triple: {}", e);
                    break;
                }
            }
        }

        let formatted_data = match format {
            QueryFormat::Turtle => self.triples_to_turtle(&triples)?,
            QueryFormat::NTriples => self.triples_to_ntriples(&triples)?,
            QueryFormat::Json => self.triples_to_json(&triples)?,
            _ => return Err(QueryError::UnsupportedFormat { 
                format: format!("{:?}", format) 
            }),
        };

        let metadata = QueryMetadata {
            variables: vec!["subject".to_string(), "predicate".to_string(), "object".to_string()],
            query_type: QueryType::Construct,
            has_more_results: false,
            total_execution_time: execution_time,
        };

        Ok((formatted_data, metadata))
    }

    async fn format_boolean_result(
        &self,
        result: bool,
        format: QueryFormat,
        execution_time: std::time::Duration,
    ) -> Result<(String, QueryMetadata), QueryError> {
        let formatted_data = match format {
            QueryFormat::Json => serde_json::json!({ "result": result }).to_string(),
            QueryFormat::Table => format!("Result: {}", result),
            QueryFormat::Xml => format!("<sparql><boolean>{}</boolean></sparql>", result),
            _ => result.to_string(),
        };

        let metadata = QueryMetadata {
            variables: vec!["result".to_string()],
            query_type: QueryType::Ask,
            has_more_results: false,
            total_execution_time: execution_time,
        };

        Ok((formatted_data, metadata))
    }

    // Format conversion methods
    fn solutions_to_json(&self, solutions: &[QuerySolution], variables: &[String]) -> Result<String, QueryError> {
        let mut results = Vec::new();
        
        for solution in solutions {
            let mut row = Map::new();
            for var in variables {
                if let Some(term) = solution.get(var) {
                    row.insert(var.clone(), self.term_to_json_value(term)?);
                }
            }
            results.push(Value::Object(row));
        }

        let output = serde_json::json!({
            "head": { "vars": variables },
            "results": { "bindings": results }
        });

        Ok(output.to_string())
    }

    fn solutions_to_table(&self, solutions: &[QuerySolution], variables: &[String]) -> Result<String, QueryError> {
        let mut table = String::new();
        
        // Header
        table.push_str(&format!("| {} |\n", variables.join(" | ")));
        table.push_str(&format!("|{}|\n", "---|".repeat(variables.len())));
        
        // Rows
        for solution in solutions {
            let mut row_values = Vec::new();
            for var in variables {
                let value = solution.get(var)
                    .map(|term| self.term_to_string(term))
                    .unwrap_or_else(|| "".to_string());
                row_values.push(value);
            }
            table.push_str(&format!("| {} |\n", row_values.join(" | ")));
        }

        Ok(table)
    }

    fn solutions_to_csv(&self, solutions: &[QuerySolution], variables: &[String]) -> Result<String, QueryError> {
        let mut csv = String::new();
        
        // Header
        csv.push_str(&variables.join(","));
        csv.push('\n');
        
        // Rows
        for solution in solutions {
            let mut row_values = Vec::new();
            for var in variables {
                let value = solution.get(var)
                    .map(|term| {
                        let s = self.term_to_string(term);
                        if s.contains(',') || s.contains('"') {
                            format!("\"{}\"", s.replace('"', "\"\""))
                        } else {
                            s
                        }
                    })
                    .unwrap_or_else(|| "".to_string());
                row_values.push(value);
            }
            csv.push_str(&row_values.join(","));
            csv.push('\n');
        }

        Ok(csv)
    }

    fn solutions_to_xml(&self, solutions: &[QuerySolution], variables: &[String]) -> Result<String, QueryError> {
        let mut xml = String::from("<?xml version=\"1.0\"?>\n<sparql>\n  <head>\n");
        
        for var in variables {
            xml.push_str(&format!("    <variable name=\"{}\"/>\n", var));
        }
        xml.push_str("  </head>\n  <results>\n");

        for solution in solutions {
            xml.push_str("    <result>\n");
            for var in variables {
                if let Some(term) = solution.get(var) {
                    xml.push_str(&format!("      <binding name=\"{}\">{}</binding>\n", 
                        var, self.term_to_xml_value(term)));
                }
            }
            xml.push_str("    </result>\n");
        }

        xml.push_str("  </results>\n</sparql>");
        Ok(xml)
    }

    fn triples_to_turtle(&self, triples: &[oxigraph::model::Triple]) -> Result<String, QueryError> {
        let mut turtle = String::from("# Generated Turtle output\n\n");
        
        for triple in triples {
            turtle.push_str(&format!("{} {} {} .\n", 
                triple.subject, triple.predicate, triple.object));
        }

        Ok(turtle)
    }

    fn triples_to_ntriples(&self, triples: &[oxigraph::model::Triple]) -> Result<String, QueryError> {
        let mut ntriples = String::new();
        
        for triple in triples {
            ntriples.push_str(&format!("{} {} {} .\n", 
                triple.subject, triple.predicate, triple.object));
        }

        Ok(ntriples)
    }

    fn triples_to_json(&self, triples: &[oxigraph::model::Triple]) -> Result<String, QueryError> {
        let mut results = Vec::new();
        
        for triple in triples {
            results.push(serde_json::json!({
                "subject": self.term_to_json_value(&Term::from(triple.subject.clone()))?,
                "predicate": self.term_to_json_value(&Term::NamedNode(triple.predicate.clone()))?,
                "object": self.term_to_json_value(&triple.object)?
            }));
        }

        Ok(serde_json::to_string_pretty(&results)?)
    }

    // Helper methods for term conversion
    fn term_to_string(&self, term: &Term) -> String {
        match term {
            Term::NamedNode(node) => node.as_str().to_string(),
            Term::BlankNode(node) => format!("_:{}", node.as_str()),
            Term::Literal(literal) => literal.value().to_string(),
            Term::Triple(triple) => format!("<< {} {} {} >>", 
                self.term_to_string(&Term::from(triple.subject.clone())),
                triple.predicate.as_str(),
                self.term_to_string(&triple.object)
            ),
        }
    }

    fn term_to_json_value(&self, term: &Term) -> Result<Value, QueryError> {
        match term {
            Term::NamedNode(node) => Ok(Value::String(node.as_str().to_string())),
            Term::BlankNode(node) => Ok(Value::String(format!("_:{}", node.as_str()))),
            Term::Literal(literal) => {
                // Try to parse as appropriate JSON type
                if let Ok(int_val) = literal.value().parse::<i64>() {
                    Ok(Value::Number(int_val.into()))
                } else if let Ok(float_val) = literal.value().parse::<f64>() {
                    Ok(Value::Number(serde_json::Number::from_f64(float_val).unwrap_or(0.into())))
                } else if let Ok(bool_val) = literal.value().parse::<bool>() {
                    Ok(Value::Bool(bool_val))
                } else {
                    Ok(Value::String(literal.value().to_string()))
                }
            }
            Term::Triple(_) => Ok(Value::String(self.term_to_string(term))),
        }
    }

    fn term_to_xml_value(&self, term: &Term) -> String {
        match term {
            Term::NamedNode(node) => format!("<uri>{}</uri>", node.as_str()),
            Term::BlankNode(node) => format!("<bnode>{}</bnode>", node.as_str()),
            Term::Literal(literal) => format!("<literal>{}</literal>", literal.value()),
            Term::Triple(_) => format!("<literal>{}</literal>", self.term_to_string(term)),
        }
    }
}

impl From<serde_json::Error> for QueryError {
    fn from(err: serde_json::Error) -> Self {
        QueryError::SerializationError {
            error: err.to_string(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_query_format_parsing() {
        assert!(matches!(QueryFormat::from_string("json"), Ok(QueryFormat::Json)));
        assert!(matches!(QueryFormat::from_string("table"), Ok(QueryFormat::Table)));
        assert!(matches!(QueryFormat::from_string("turtle"), Ok(QueryFormat::Turtle)));
        assert!(QueryFormat::from_string("invalid").is_err());
    }

    #[test]
    fn test_query_validation() {
        // This would need a real QueryEngine instance to test properly
        // For now, just test the format parsing
        let config = QueryConfig::default();
        assert_eq!(config.default_limit, Some(1000));
        assert_eq!(config.max_query_complexity, 100);
    }
}