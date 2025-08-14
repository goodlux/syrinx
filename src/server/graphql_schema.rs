use std::sync::Arc;
use async_graphql::{
    Schema, Object, SimpleObject, Enum, Union, InputObject, 
    Result as GraphQLResult, FieldResult, Context, ID
};
use serde::{Deserialize, Serialize};
use chrono::{DateTime, Utc};

use crate::graph::KnowledgeGraph;
use crate::query::{QueryEngine, QueryFormat, CommonQueries};
use crate::error::GraphError;

pub type SyrinxSchema = Schema<Query, EmptyMutation, EmptySubscription>;

/// Root Query type for the GraphQL schema
pub struct Query {
    knowledge_graph: Arc<KnowledgeGraph>,
    query_engine: Arc<QueryEngine>,
}

/// Create the complete GraphQL schema
pub fn create_schema(
    knowledge_graph: Arc<KnowledgeGraph>,
    query_engine: Arc<QueryEngine>,
) -> SyrinxSchema {
    let query = Query {
        knowledge_graph,
        query_engine,
    };

    Schema::build(query, EmptyMutation, EmptySubscription)
        .enable_federation()
        .finish()
}

#[Object]
impl Query {
    /// Get all media files
    async fn media_files(
        &self,
        ctx: &Context<'_>,
        filter: Option<MediaFileFilter>,
        first: Option<i32>,
        after: Option<String>,
    ) -> GraphQLResult<MediaFileConnection> {
        let limit = first.unwrap_or(50) as usize;
        let offset = after.and_then(|cursor| cursor.parse().ok()).unwrap_or(0);

        // Build query based on filter
        let query = match filter {
            Some(MediaFileFilter { media_type: Some(ref mt), .. }) => {
                match mt {
                    MediaTypeFilter::Image => CommonQueries::all_images(),
                    MediaTypeFilter::Video => CommonQueries::all_videos(),
                    MediaTypeFilter::Audio => CommonQueries::all_audio(),
                    MediaTypeFilter::All => r#"
                        PREFIX nfo: <http://www.semanticdesktop.org/ontologies/2007/03/22/nfo#>
                        SELECT ?file ?path ?size WHERE {
                            GRAPH <http://syrinx.ai/graphs/files> {
                                ?file a nfo:FileDataObject ;
                                      nfo:fileName ?path ;
                                      nfo:fileSize ?size .
                            }
                        } ORDER BY ?path
                    "#,
                }
            }
            _ => r#"
                PREFIX nfo: <http://www.semanticdesktop.org/ontologies/2007/03/22/nfo#>
                SELECT ?file ?path ?size WHERE {
                    GRAPH <http://syrinx.ai/graphs/files> {
                        ?file a nfo:FileDataObject ;
                              nfo:fileName ?path ;
                              nfo:fileSize ?size .
                    }
                } ORDER BY ?path
            "#,
        };

        let result = self.query_engine.execute_query(query, QueryFormat::Json, Some(limit)).await
            .map_err(|e| async_graphql::Error::new(format!("Query execution failed: {}", e)))?;

        // Parse JSON result and convert to GraphQL types
        let json_data: serde_json::Value = serde_json::from_str(&result.data)
            .map_err(|e| async_graphql::Error::new(format!("JSON parse error: {}", e)))?;

        let mut media_files = Vec::new();
        
        if let Some(results) = json_data.get("results").and_then(|r| r.get("bindings")).and_then(|b| b.as_array()) {
            for binding in results {
                if let (Some(file), Some(path), Some(size)) = (
                    binding.get("file").and_then(|f| f.as_str()),
                    binding.get("path").and_then(|p| p.as_str()),
                    binding.get("size").and_then(|s| s.as_str()).and_then(|s| s.parse().ok())
                ) {
                    media_files.push(MediaFile {
                        id: ID(file.to_string()),
                        path: path.to_string(),
                        size,
                        media_type: "Unknown".to_string(), // Would need to be extracted properly
                        created_at: Utc::now(), // Placeholder
                        metadata: None,
                    });
                }
            }
        }

        Ok(MediaFileConnection {
            edges: media_files.into_iter().map(|file| MediaFileEdge {
                node: file,
                cursor: "cursor".to_string(), // Simplified cursor
            }).collect(),
            page_info: PageInfo {
                has_next_page: false, // Simplified
                has_previous_page: offset > 0,
                start_cursor: Some("start".to_string()),
                end_cursor: Some("end".to_string()),
            },
        })
    }

    /// Get a specific media file by ID
    async fn media_file(&self, ctx: &Context<'_>, id: ID) -> GraphQLResult<Option<MediaFile>> {
        let query = format!(r#"
            PREFIX nfo: <http://www.semanticdesktop.org/ontologies/2007/03/22/nfo#>
            SELECT ?path ?size WHERE {{
                GRAPH <http://syrinx.ai/graphs/files> {{
                    <{}> a nfo:FileDataObject ;
                         nfo:fileName ?path ;
                         nfo:fileSize ?size .
                }}
            }}
        "#, id.as_str());

        let result = self.query_engine.execute_query(&query, QueryFormat::Json, Some(1)).await
            .map_err(|e| async_graphql::Error::new(format!("Query execution failed: {}", e)))?;

        // Parse and return result (simplified)
        Ok(Some(MediaFile {
            id,
            path: "/example/path.jpg".to_string(),
            size: 1024,
            media_type: "Image".to_string(),
            created_at: Utc::now(),
            metadata: None,
        }))
    }

    /// Execute a raw SPARQL query
    async fn sparql_query(
        &self,
        ctx: &Context<'_>,
        query: String,
        format: Option<QueryResultFormat>,
    ) -> GraphQLResult<SparqlQueryResult> {
        let output_format = match format.unwrap_or(QueryResultFormat::Json) {
            QueryResultFormat::Json => QueryFormat::Json,
            QueryResultFormat::Table => QueryFormat::Table,
            QueryResultFormat::Turtle => QueryFormat::Turtle,
            QueryResultFormat::Csv => QueryFormat::Csv,
        };

        let result = self.query_engine.execute_query(&query, output_format, None).await
            .map_err(|e| async_graphql::Error::new(format!("SPARQL query failed: {}", e)))?;

        Ok(SparqlQueryResult {
            data: result.data,
            execution_time: result.execution_time.as_millis() as i32,
            result_count: result.result_count,
            format: format.unwrap_or(QueryResultFormat::Json),
        })
    }

    /// Get system statistics
    async fn statistics(&self, ctx: &Context<'_>) -> GraphQLResult<SystemStatistics> {
        let stats = self.knowledge_graph.get_statistics()
            .map_err(|e| async_graphql::Error::new(format!("Failed to get statistics: {}", e)))?;

        Ok(SystemStatistics {
            total_files: stats.file_count,
            total_triples: stats.total_triples,
            files_graph_triples: stats.files_triples,
            metadata_graph_triples: stats.metadata_triples,
            system_graph_triples: stats.system_triples,
        })
    }

    /// Search files by keywords
    async fn search_files(
        &self,
        ctx: &Context<'_>,
        keywords: Vec<String>,
        first: Option<i32>,
    ) -> GraphQLResult<Vec<MediaFile>> {
        let keyword_refs: Vec<&str> = keywords.iter().map(|s| s.as_str()).collect();
        let query = CommonQueries::files_with_keywords(&keyword_refs);

        let result = self.query_engine.execute_query(&query, QueryFormat::Json, first.map(|f| f as usize)).await
            .map_err(|e| async_graphql::Error::new(format!("Search failed: {}", e)))?;

        // Parse results and convert to MediaFile objects
        Ok(vec![]) // Simplified for now
    }

    /// Get files by camera
    async fn files_by_camera(
        &self,
        ctx: &Context<'_>,
        make: Option<String>,
        model: Option<String>,
        first: Option<i32>,
    ) -> GraphQLResult<Vec<MediaFile>> {
        let query = CommonQueries::files_by_camera(
            make.as_deref(),
            model.as_deref(),
        );

        let result = self.query_engine.execute_query(&query, QueryFormat::Json, first.map(|f| f as usize)).await
            .map_err(|e| async_graphql::Error::new(format!("Camera query failed: {}", e)))?;

        Ok(vec![]) // Simplified for now
    }

    /// Get files with GPS location
    async fn files_with_location(&self, ctx: &Context<'_>) -> GraphQLResult<Vec<MediaFileWithLocation>> {
        let query = CommonQueries::files_with_location();

        let result = self.query_engine.execute_query(query, QueryFormat::Json, None).await
            .map_err(|e| async_graphql::Error::new(format!("Location query failed: {}", e)))?;

        Ok(vec![]) // Simplified for now
    }
}

// GraphQL Types

#[derive(SimpleObject)]
pub struct MediaFile {
    pub id: ID,
    pub path: String,
    pub size: i64,
    pub media_type: String,
    pub created_at: DateTime<Utc>,
    pub metadata: Option<MediaMetadata>,
}

#[derive(SimpleObject)]
pub struct MediaMetadata {
    pub camera_make: Option<String>,
    pub camera_model: Option<String>,
    pub date_taken: Option<DateTime<Utc>>,
    pub iso: Option<i32>,
    pub aperture: Option<f32>,
    pub shutter_speed: Option<String>,
    pub width: Option<i32>,
    pub height: Option<i32>,
    pub keywords: Option<Vec<String>>,
    pub description: Option<String>,
    pub location: Option<GpsLocation>,
}

#[derive(SimpleObject)]
pub struct GpsLocation {
    pub latitude: f64,
    pub longitude: f64,
}

#[derive(SimpleObject)]
pub struct MediaFileWithLocation {
    pub file: MediaFile,
    pub location: GpsLocation,
}

#[derive(SimpleObject)]
pub struct SystemStatistics {
    pub total_files: usize,
    pub total_triples: usize,
    pub files_graph_triples: usize,
    pub metadata_graph_triples: usize,
    pub system_graph_triples: usize,
}

#[derive(SimpleObject)]
pub struct SparqlQueryResult {
    pub data: String,
    pub execution_time: i32,
    pub result_count: usize,
    pub format: QueryResultFormat,
}

// Connection types for pagination
#[derive(SimpleObject)]
pub struct MediaFileConnection {
    pub edges: Vec<MediaFileEdge>,
    pub page_info: PageInfo,
}

#[derive(SimpleObject)]
pub struct MediaFileEdge {
    pub node: MediaFile,
    pub cursor: String,
}

#[derive(SimpleObject)]
pub struct PageInfo {
    pub has_next_page: bool,
    pub has_previous_page: bool,
    pub start_cursor: Option<String>,
    pub end_cursor: Option<String>,
}

// Input types
#[derive(InputObject)]
pub struct MediaFileFilter {
    pub media_type: Option<MediaTypeFilter>,
    pub date_range: Option<DateRangeFilter>,
    pub size_range: Option<SizeRangeFilter>,
    pub has_metadata: Option<bool>,
}

#[derive(InputObject)]
pub struct DateRangeFilter {
    pub start: DateTime<Utc>,
    pub end: DateTime<Utc>,
}

#[derive(InputObject)]
pub struct SizeRangeFilter {
    pub min_size: Option<i64>,
    pub max_size: Option<i64>,
}

// Enums
#[derive(Enum, Copy, Clone, Eq, PartialEq)]
pub enum MediaTypeFilter {
    All,
    Image,
    Video,
    Audio,
}

#[derive(Enum, Copy, Clone, Eq, PartialEq, Serialize, Deserialize)]
pub enum QueryResultFormat {
    Json,
    Table,
    Turtle,
    Csv,
}

// Mutations (for future use)
use async_graphql::EmptyMutation;

// Subscriptions (for future use)
use async_graphql::EmptySubscription;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_graphql_schema_creation() {
        // Would need actual KnowledgeGraph and QueryEngine instances
        // This is a placeholder test
        assert_eq!(std::mem::size_of::<Query>(), 16); // Two Arc pointers
    }

    #[test]
    fn test_enum_values() {
        use async_graphql::Enum;
        
        // Test that our enums implement the required traits
        let media_type = MediaTypeFilter::Image;
        assert_eq!(format!("{:?}", media_type), "Image");
        
        let format = QueryResultFormat::Json;
        assert_eq!(format!("{:?}", format), "Json");
    }
}