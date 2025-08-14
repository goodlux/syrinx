use chrono::{DateTime, Utc};

/// Collection of common SPARQL queries for media metadata
pub struct CommonQueries;

impl CommonQueries {
    /// Get all images in the knowledge graph
    pub fn all_images() -> &'static str {
        r#"
        PREFIX nfo: <http://www.semanticdesktop.org/ontologies/2007/03/22/nfo#>
        PREFIX syrinx: <http://syrinx.ai/ontology#>
        
        SELECT ?file ?path ?size
        WHERE {
            GRAPH <http://syrinx.ai/graphs/files> {
                ?file a nfo:FileDataObject ;
                      nfo:fileName ?path ;
                      nfo:fileSize ?size ;
                      syrinx:mediaType ?type .
                FILTER(CONTAINS(LCASE(?type), "image"))
            }
        }
        ORDER BY ?path
        "#
    }

    /// Get all video files
    pub fn all_videos() -> &'static str {
        r#"
        PREFIX nfo: <http://www.semanticdesktop.org/ontologies/2007/03/22/nfo#>
        PREFIX syrinx: <http://syrinx.ai/ontology#>
        
        SELECT ?file ?path ?size
        WHERE {
            GRAPH <http://syrinx.ai/graphs/files> {
                ?file a nfo:FileDataObject ;
                      nfo:fileName ?path ;
                      nfo:fileSize ?size ;
                      syrinx:mediaType ?type .
                FILTER(CONTAINS(LCASE(?type), "video"))
            }
        }
        ORDER BY ?path
        "#
    }

    /// Get all audio files
    pub fn all_audio() -> &'static str {
        r#"
        PREFIX nfo: <http://www.semanticdesktop.org/ontologies/2007/03/22/nfo#>
        PREFIX syrinx: <http://syrinx.ai/ontology#>
        
        SELECT ?file ?path ?size
        WHERE {
            GRAPH <http://syrinx.ai/graphs/files> {
                ?file a nfo:FileDataObject ;
                      nfo:fileName ?path ;
                      nfo:fileSize ?size ;
                      syrinx:mediaType ?type .
                FILTER(CONTAINS(LCASE(?type), "audio"))
            }
        }
        ORDER BY ?path
        "#
    }

    /// Find files by date range
    pub fn files_by_date_range(start: &str, end: &str) -> String {
        format!(
            r#"
            PREFIX exif: <http://www.w3.org/2003/12/exif/ns#>
            PREFIX nfo: <http://www.semanticdesktop.org/ontologies/2007/03/22/nfo#>
            
            SELECT ?file ?path ?date
            WHERE {{
                GRAPH <http://syrinx.ai/graphs/files> {{
                    ?file a nfo:FileDataObject ;
                          nfo:fileName ?path .
                }}
                GRAPH <http://syrinx.ai/graphs/metadata> {{
                    ?file exif:dateTime ?date .
                    FILTER(?date >= "{}" && ?date <= "{}")
                }}
            }}
            ORDER BY ?date
            "#,
            start, end
        )
    }

    /// Find files with specific metadata property and value
    pub fn files_with_metadata_property(property: &str, value: &str) -> String {
        format!(
            r#"
            PREFIX nfo: <http://www.semanticdesktop.org/ontologies/2007/03/22/nfo#>
            
            SELECT ?file ?path ?value
            WHERE {{
                GRAPH <http://syrinx.ai/graphs/files> {{
                    ?file a nfo:FileDataObject ;
                          nfo:fileName ?path .
                }}
                GRAPH <http://syrinx.ai/graphs/metadata> {{
                    ?file <{}> ?value .
                    FILTER(CONTAINS(LCASE(STR(?value)), LCASE("{}")))
                }}
            }}
            ORDER BY ?path
            "#,
            property, value
        )
    }

    /// Get files by camera make and model
    pub fn files_by_camera(make: Option<&str>, model: Option<&str>) -> String {
        let mut filter_conditions = Vec::new();
        
        if let Some(make) = make {
            filter_conditions.push(format!("CONTAINS(LCASE(?make), LCASE(\"{}\"))", make));
        }
        
        if let Some(model) = model {
            filter_conditions.push(format!("CONTAINS(LCASE(?model), LCASE(\"{}\"))", model));
        }

        let filter_clause = if !filter_conditions.is_empty() {
            format!("FILTER({})", filter_conditions.join(" && "))
        } else {
            String::new()
        };

        format!(
            r#"
            PREFIX exif: <http://www.w3.org/2003/12/exif/ns#>
            PREFIX nfo: <http://www.semanticdesktop.org/ontologies/2007/03/22/nfo#>
            
            SELECT ?file ?path ?make ?model
            WHERE {{
                GRAPH <http://syrinx.ai/graphs/files> {{
                    ?file a nfo:FileDataObject ;
                          nfo:fileName ?path .
                }}
                GRAPH <http://syrinx.ai/graphs/metadata> {{
                    ?file exif:make ?make ;
                          exif:model ?model .
                    {}
                }}
            }}
            ORDER BY ?make ?model ?path
            "#,
            filter_clause
        )
    }

    /// Get files with GPS coordinates
    pub fn files_with_location() -> &'static str {
        r#"
        PREFIX exif: <http://www.w3.org/2003/12/exif/ns#>
        PREFIX geo: <http://www.w3.org/2003/01/geo/wgs84_pos#>
        PREFIX nfo: <http://www.semanticdesktop.org/ontologies/2007/03/22/nfo#>
        
        SELECT ?file ?path ?lat ?long
        WHERE {
            GRAPH <http://syrinx.ai/graphs/files> {
                ?file a nfo:FileDataObject ;
                      nfo:fileName ?path .
            }
            GRAPH <http://syrinx.ai/graphs/metadata> {
                ?file geo:lat ?lat ;
                      geo:long ?long .
            }
        }
        ORDER BY ?path
        "#
    }

    /// Get file statistics
    pub fn file_statistics() -> &'static str {
        r#"
        PREFIX nfo: <http://www.semanticdesktop.org/ontologies/2007/03/22/nfo#>
        PREFIX syrinx: <http://syrinx.ai/ontology#>
        
        SELECT ?mediaType (COUNT(?file) as ?count) (SUM(?size) as ?totalSize)
        WHERE {
            GRAPH <http://syrinx.ai/graphs/files> {
                ?file a nfo:FileDataObject ;
                      nfo:fileSize ?size ;
                      syrinx:mediaType ?mediaType .
            }
        }
        GROUP BY ?mediaType
        ORDER BY DESC(?count)
        "#
    }

    /// Get files by ISO speed rating
    pub fn files_by_iso_range(min_iso: u32, max_iso: u32) -> String {
        format!(
            r#"
            PREFIX exif: <http://www.w3.org/2003/12/exif/ns#>
            PREFIX nfo: <http://www.semanticdesktop.org/ontologies/2007/03/22/nfo#>
            
            SELECT ?file ?path ?iso
            WHERE {{
                GRAPH <http://syrinx.ai/graphs/files> {{
                    ?file a nfo:FileDataObject ;
                          nfo:fileName ?path .
                }}
                GRAPH <http://syrinx.ai/graphs/metadata> {{
                    ?file exif:isoSpeedRatings ?iso .
                    FILTER(?iso >= {} && ?iso <= {})
                }}
            }}
            ORDER BY ?iso ?path
            "#,
            min_iso, max_iso
        )
    }

    /// Get files by aperture value
    pub fn files_by_aperture(min_f: f32, max_f: f32) -> String {
        format!(
            r#"
            PREFIX exif: <http://www.w3.org/2003/12/exif/ns#>
            PREFIX nfo: <http://www.semanticdesktop.org/ontologies/2007/03/22/nfo#>
            
            SELECT ?file ?path ?aperture
            WHERE {{
                GRAPH <http://syrinx.ai/graphs/files> {{
                    ?file a nfo:FileDataObject ;
                          nfo:fileName ?path .
                }}
                GRAPH <http://syrinx.ai/graphs/metadata> {{
                    ?file exif:fNumber ?aperture .
                    FILTER(?aperture >= {} && ?aperture <= {})
                }}
            }}
            ORDER BY ?aperture ?path
            "#,
            min_f, max_f
        )
    }

    /// Get files with keywords
    pub fn files_with_keywords(keywords: &[&str]) -> String {
        let keyword_filters: Vec<String> = keywords
            .iter()
            .map(|kw| format!("CONTAINS(LCASE(?keywords), LCASE(\"{}\"))", kw))
            .collect();
        
        let filter_clause = if !keyword_filters.is_empty() {
            format!("FILTER({})", keyword_filters.join(" || "))
        } else {
            String::new()
        };

        format!(
            r#"
            PREFIX iptc: <http://iptc.org/std/Iptc4xmpCore/1.0/xmlns/>
            PREFIX dc: <http://purl.org/dc/elements/1.1/>
            PREFIX nfo: <http://www.semanticdesktop.org/ontologies/2007/03/22/nfo#>
            
            SELECT ?file ?path ?keywords
            WHERE {{
                GRAPH <http://syrinx.ai/graphs/files> {{
                    ?file a nfo:FileDataObject ;
                          nfo:fileName ?path .
                }}
                GRAPH <http://syrinx.ai/graphs/metadata> {{
                    ?file iptc:Keywords|dc:subject ?keywords .
                    {}
                }}
            }}
            ORDER BY ?path
            "#,
            filter_clause
        )
    }

    /// Get largest files
    pub fn largest_files(limit: usize) -> String {
        format!(
            r#"
            PREFIX nfo: <http://www.semanticdesktop.org/ontologies/2007/03/22/nfo#>
            
            SELECT ?file ?path ?size
            WHERE {{
                GRAPH <http://syrinx.ai/graphs/files> {{
                    ?file a nfo:FileDataObject ;
                          nfo:fileName ?path ;
                          nfo:fileSize ?size .
                }}
            }}
            ORDER BY DESC(?size)
            LIMIT {}
            "#,
            limit
        )
    }

    /// Get duplicate files (by size)
    pub fn potential_duplicates_by_size() -> &'static str {
        r#"
        PREFIX nfo: <http://www.semanticdesktop.org/ontologies/2007/03/22/nfo#>
        
        SELECT ?size ?file1 ?path1 ?file2 ?path2
        WHERE {
            GRAPH <http://syrinx.ai/graphs/files> {
                ?file1 a nfo:FileDataObject ;
                       nfo:fileName ?path1 ;
                       nfo:fileSize ?size .
                ?file2 a nfo:FileDataObject ;
                       nfo:fileName ?path2 ;
                       nfo:fileSize ?size .
                FILTER(?file1 != ?file2 && ?path1 < ?path2)
            }
        }
        ORDER BY DESC(?size)
        "#
    }

    /// Get ontology classes and their usage
    pub fn ontology_classes() -> &'static str {
        r#"
        PREFIX rdfs: <http://www.w3.org/2000/01/rdf-schema#>
        PREFIX owl: <http://www.w3.org/2002/07/owl#>
        
        SELECT ?class ?label (COUNT(?instance) as ?instanceCount)
        WHERE {
            GRAPH <http://syrinx.ai/graphs/system_unified> {
                ?class a owl:Class .
                OPTIONAL { ?class rdfs:label ?label }
            }
            OPTIONAL {
                {
                    GRAPH <http://syrinx.ai/graphs/files> {
                        ?instance a ?class .
                    }
                } UNION {
                    GRAPH <http://syrinx.ai/graphs/metadata> {
                        ?instance a ?class .
                    }
                }
            }
        }
        GROUP BY ?class ?label
        ORDER BY DESC(?instanceCount)
        "#
    }

    /// Get ontology properties and their usage
    pub fn ontology_properties() -> &'static str {
        r#"
        PREFIX rdfs: <http://www.w3.org/2000/01/rdf-schema#>
        PREFIX owl: <http://www.w3.org/2002/07/owl#>
        
        SELECT ?property ?label (COUNT(?usage) as ?usageCount)
        WHERE {
            GRAPH <http://syrinx.ai/graphs/system_unified> {
                ?property a owl:DatatypeProperty|owl:ObjectProperty .
                OPTIONAL { ?property rdfs:label ?label }
            }
            OPTIONAL {
                {
                    GRAPH <http://syrinx.ai/graphs/files> {
                        ?s ?property ?usage .
                    }
                } UNION {
                    GRAPH <http://syrinx.ai/graphs/metadata> {
                        ?s ?property ?usage .
                    }
                }
            }
        }
        GROUP BY ?property ?label
        ORDER BY DESC(?usageCount)
        "#
    }

    /// Get files without metadata
    pub fn files_without_metadata() -> &'static str {
        r#"
        PREFIX nfo: <http://www.semanticdesktop.org/ontologies/2007/03/22/nfo#>
        
        SELECT ?file ?path
        WHERE {
            GRAPH <http://syrinx.ai/graphs/files> {
                ?file a nfo:FileDataObject ;
                      nfo:fileName ?path .
            }
            FILTER NOT EXISTS {
                GRAPH <http://syrinx.ai/graphs/metadata> {
                    ?file ?p ?o .
                }
            }
        }
        ORDER BY ?path
        "#
    }

    /// Get recent files (added in last N days)
    pub fn recent_files(days: u32) -> String {
        let cutoff_date = Utc::now() - chrono::Duration::days(days as i64);
        format!(
            r#"
            PREFIX nfo: <http://www.semanticdesktop.org/ontologies/2007/03/22/nfo#>
            PREFIX syrinx: <http://syrinx.ai/ontology#>
            
            SELECT ?file ?path ?scanTime
            WHERE {{
                GRAPH <http://syrinx.ai/graphs/files> {{
                    ?file a nfo:FileDataObject ;
                          nfo:fileName ?path ;
                          syrinx:scanTime ?scanTime .
                    FILTER(?scanTime >= "{}")
                }}
            }}
            ORDER BY DESC(?scanTime)
            "#,
            cutoff_date.format("%Y-%m-%dT%H:%M:%S%.3fZ")
        )
    }

    /// Get resolution statistics
    pub fn resolution_statistics() -> &'static str {
        r#"
        PREFIX exif: <http://www.w3.org/2003/12/exif/ns#>
        PREFIX nfo: <http://www.semanticdesktop.org/ontologies/2007/03/22/nfo#>
        
        SELECT ?width ?height (COUNT(?file) as ?count)
        WHERE {
            GRAPH <http://syrinx.ai/graphs/files> {
                ?file a nfo:FileDataObject .
            }
            GRAPH <http://syrinx.ai/graphs/metadata> {
                ?file exif:imageWidth ?width ;
                      exif:imageLength ?height .
            }
        }
        GROUP BY ?width ?height
        ORDER BY DESC(?count)
        "#
    }

    /// Get camera usage statistics
    pub fn camera_usage_statistics() -> &'static str {
        r#"
        PREFIX exif: <http://www.w3.org/2003/12/exif/ns#>
        PREFIX nfo: <http://www.semanticdesktop.org/ontologies/2007/03/22/nfo#>
        
        SELECT ?make ?model (COUNT(?file) as ?count)
        WHERE {
            GRAPH <http://syrinx.ai/graphs/files> {
                ?file a nfo:FileDataObject .
            }
            GRAPH <http://syrinx.ai/graphs/metadata> {
                ?file exif:make ?make ;
                      exif:model ?model .
            }
        }
        GROUP BY ?make ?model
        ORDER BY DESC(?count)
        "#
    }

    /// Find files with missing EXIF data
    pub fn files_missing_exif_data() -> &'static str {
        r#"
        PREFIX exif: <http://www.w3.org/2003/12/exif/ns#>
        PREFIX nfo: <http://www.semanticdesktop.org/ontologies/2007/03/22/nfo#>
        PREFIX syrinx: <http://syrinx.ai/ontology#>
        
        SELECT ?file ?path
        WHERE {
            GRAPH <http://syrinx.ai/graphs/files> {
                ?file a nfo:FileDataObject ;
                      nfo:fileName ?path ;
                      syrinx:mediaType ?type .
                FILTER(CONTAINS(LCASE(?type), "image"))
            }
            FILTER NOT EXISTS {
                GRAPH <http://syrinx.ai/graphs/metadata> {
                    ?file exif:make ?make .
                }
            }
        }
        ORDER BY ?path
        "#
    }
}

/// Query builder for dynamic SPARQL query construction
pub struct QueryBuilder {
    select_vars: Vec<String>,
    where_clauses: Vec<String>,
    filters: Vec<String>,
    order_by: Vec<String>,
    limit: Option<usize>,
    offset: Option<usize>,
}

impl QueryBuilder {
    pub fn new() -> Self {
        Self {
            select_vars: Vec::new(),
            where_clauses: Vec::new(),
            filters: Vec::new(),
            order_by: Vec::new(),
            limit: None,
            offset: None,
        }
    }

    pub fn select(mut self, vars: &[&str]) -> Self {
        self.select_vars.extend(vars.iter().map(|s| s.to_string()));
        self
    }

    pub fn where_clause(mut self, clause: &str) -> Self {
        self.where_clauses.push(clause.to_string());
        self
    }

    pub fn filter(mut self, filter: &str) -> Self {
        self.filters.push(filter.to_string());
        self
    }

    pub fn order_by(mut self, order: &str) -> Self {
        self.order_by.push(order.to_string());
        self
    }

    pub fn limit(mut self, limit: usize) -> Self {
        self.limit = Some(limit);
        self
    }

    pub fn offset(mut self, offset: usize) -> Self {
        self.offset = Some(offset);
        self
    }

    pub fn build(self) -> String {
        let mut query = String::new();
        
        // SELECT clause
        if self.select_vars.is_empty() {
            query.push_str("SELECT *\n");
        } else {
            query.push_str(&format!("SELECT {}\n", self.select_vars.join(" ")));
        }
        
        // WHERE clause
        query.push_str("WHERE {\n");
        for clause in &self.where_clauses {
            query.push_str(&format!("  {}\n", clause));
        }
        
        // FILTER clauses
        for filter in &self.filters {
            query.push_str(&format!("  FILTER({})\n", filter));
        }
        
        query.push_str("}\n");
        
        // ORDER BY
        if !self.order_by.is_empty() {
            query.push_str(&format!("ORDER BY {}\n", self.order_by.join(" ")));
        }
        
        // LIMIT and OFFSET
        if let Some(limit) = self.limit {
            query.push_str(&format!("LIMIT {}\n", limit));
        }
        
        if let Some(offset) = self.offset {
            query.push_str(&format!("OFFSET {}\n", offset));
        }
        
        query
    }
}

impl Default for QueryBuilder {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_static_queries() {
        let query = CommonQueries::all_images();
        assert!(query.contains("SELECT"));
        assert!(query.contains("nfo:FileDataObject"));
        assert!(query.contains("image"));
    }

    #[test]
    fn test_parameterized_queries() {
        let query = CommonQueries::files_by_date_range("2023-01-01", "2023-12-31");
        assert!(query.contains("2023-01-01"));
        assert!(query.contains("2023-12-31"));
        assert!(query.contains("exif:dateTime"));
    }

    #[test]
    fn test_query_builder() {
        let query = QueryBuilder::new()
            .select(&["?file", "?path"])
            .where_clause("?file a nfo:FileDataObject")
            .where_clause("?file nfo:fileName ?path")
            .filter("CONTAINS(?path, \"jpg\")")
            .order_by("?path")
            .limit(10)
            .build();

        assert!(query.contains("SELECT ?file ?path"));
        assert!(query.contains("?file a nfo:FileDataObject"));
        assert!(query.contains("FILTER(CONTAINS(?path, \"jpg\"))"));
        assert!(query.contains("ORDER BY ?path"));
        assert!(query.contains("LIMIT 10"));
    }

    #[test]
    fn test_camera_query_with_filters() {
        let query = CommonQueries::files_by_camera(Some("Canon"), Some("EOS"));
        assert!(query.contains("Canon"));
        assert!(query.contains("EOS"));
        assert!(query.contains("FILTER"));
    }

    #[test]
    fn test_keywords_query() {
        let query = CommonQueries::files_with_keywords(&["nature", "landscape"]);
        assert!(query.contains("nature"));
        assert!(query.contains("landscape"));
        assert!(query.contains("||")); // OR condition
    }
}