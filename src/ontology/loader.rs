use std::path::{Path, PathBuf};
use std::collections::HashMap;
use std::sync::Arc;
use sophia::api::term::NamedNode;
use sophia::api::graph::Graph;
use sophia::inmem::graph::LightGraph;
use sophia::turtle::parser::turtle;
use sophia::xml::parser::RdfXmlParser;
use sophia::api::parser::TripleParser;
use reqwest;
use tokio::fs;
use tracing::{info, debug, warn, error};

use crate::error::OntologyError;

/// Advanced ontology loader with remote fetching and validation capabilities
pub struct OntologyLoader {
    cache_dir: PathBuf,
    enable_remote_fetch: bool,
    validation_enabled: bool,
    loaded_ontologies: HashMap<String, LoadedOntology>,
}

#[derive(Debug, Clone)]
pub struct LoadedOntology {
    pub name: String,
    pub source: OntologySource,
    pub graph: LightGraph,
    pub metadata: OntologyMetadata,
    pub load_time: chrono::DateTime<chrono::Utc>,
}

#[derive(Debug, Clone)]
pub enum OntologySource {
    LocalFile(PathBuf),
    RemoteUrl(String),
    Embedded(&'static str),
}

#[derive(Debug, Clone)]
pub struct OntologyMetadata {
    pub title: Option<String>,
    pub description: Option<String>,
    pub version: Option<String>,
    pub namespace: Option<String>,
    pub license: Option<String>,
    pub authors: Vec<String>,
    pub imports: Vec<String>,
    pub triple_count: usize,
}

impl OntologyLoader {
    pub fn new<P: AsRef<Path>>(cache_dir: P) -> Self {
        let cache_dir = cache_dir.as_ref().to_path_buf();
        
        // Create cache directory if it doesn't exist
        if !cache_dir.exists() {
            if let Err(e) = std::fs::create_dir_all(&cache_dir) {
                warn!("Failed to create ontology cache directory: {}", e);
            }
        }

        Self {
            cache_dir,
            enable_remote_fetch: true,
            validation_enabled: true,
            loaded_ontologies: HashMap::new(),
        }
    }

    pub fn with_config(
        cache_dir: PathBuf,
        enable_remote_fetch: bool,
        validation_enabled: bool,
    ) -> Self {
        Self {
            cache_dir,
            enable_remote_fetch,
            validation_enabled,
            loaded_ontologies: HashMap::new(),
        }
    }

    /// Load ontology from local file
    pub async fn load_from_file<P: AsRef<Path>>(&mut self, path: P) -> Result<String, OntologyError> {
        let path = path.as_ref();
        let ontology_name = self.extract_ontology_name(path);
        
        info!("Loading ontology from file: {}", path.display());
        
        let content = fs::read_to_string(path).await.map_err(|e| OntologyError::LoadError {
            path: path.to_string_lossy().to_string(),
            error: e.to_string(),
        })?;

        let graph = self.parse_ontology_content(&content, path)?;
        let metadata = self.extract_metadata(&graph, &content).await?;

        let loaded_ontology = LoadedOntology {
            name: ontology_name.clone(),
            source: OntologySource::LocalFile(path.to_path_buf()),
            graph,
            metadata,
            load_time: chrono::Utc::now(),
        };

        if self.validation_enabled {
            self.validate_ontology(&loaded_ontology).await?;
        }

        self.loaded_ontologies.insert(ontology_name.clone(), loaded_ontology);
        
        info!("Successfully loaded ontology: {}", ontology_name);
        Ok(ontology_name)
    }

    /// Load ontology from remote URL
    pub async fn load_from_url(&mut self, url: &str) -> Result<String, OntologyError> {
        if !self.enable_remote_fetch {
            return Err(OntologyError::RemoteFetchDisabled);
        }

        info!("Loading ontology from URL: {}", url);
        
        let ontology_name = self.extract_ontology_name_from_url(url);
        let cache_path = self.cache_dir.join(format!("{}.ttl", ontology_name));

        // Check if cached version exists and is recent
        if let Ok(cached_content) = self.try_load_from_cache(&cache_path).await {
            debug!("Using cached ontology: {}", ontology_name);
            let graph = self.parse_ontology_content(&cached_content, &cache_path)?;
            let metadata = self.extract_metadata(&graph, &cached_content).await?;

            let loaded_ontology = LoadedOntology {
                name: ontology_name.clone(),
                source: OntologySource::RemoteUrl(url.to_string()),
                graph,
                metadata,
                load_time: chrono::Utc::now(),
            };

            self.loaded_ontologies.insert(ontology_name.clone(), loaded_ontology);
            return Ok(ontology_name);
        }

        // Fetch from remote
        let client = reqwest::Client::new();
        let response = client
            .get(url)
            .header("Accept", "text/turtle, application/rdf+xml, application/xml")
            .send()
            .await
            .map_err(|e| OntologyError::RemoteFetchError {
                url: url.to_string(),
                error: e.to_string(),
            })?;

        if !response.status().is_success() {
            return Err(OntologyError::RemoteFetchError {
                url: url.to_string(),
                error: format!("HTTP {}", response.status()),
            });
        }

        let content = response.text().await.map_err(|e| OntologyError::RemoteFetchError {
            url: url.to_string(),
            error: e.to_string(),
        })?;

        // Cache the content
        if let Err(e) = fs::write(&cache_path, &content).await {
            warn!("Failed to cache ontology {}: {}", ontology_name, e);
        }

        let graph = self.parse_ontology_content(&content, &cache_path)?;
        let metadata = self.extract_metadata(&graph, &content).await?;

        let loaded_ontology = LoadedOntology {
            name: ontology_name.clone(),
            source: OntologySource::RemoteUrl(url.to_string()),
            graph,
            metadata,
            load_time: chrono::Utc::now(),
        };

        if self.validation_enabled {
            self.validate_ontology(&loaded_ontology).await?;
        }

        self.loaded_ontologies.insert(ontology_name.clone(), loaded_ontology);
        
        info!("Successfully loaded remote ontology: {}", ontology_name);
        Ok(ontology_name)
    }

    /// Load well-known ontologies
    pub async fn load_core_ontologies(&mut self) -> Result<Vec<String>, OntologyError> {
        let core_ontologies = [
            ("dublin_core", "http://purl.org/dc/elements/1.1/"),
            ("foaf", "http://xmlns.com/foaf/spec/foaf.rdf"),
            ("exif", "http://www.w3.org/2003/12/exif/ns"),
            // Add more well-known ontologies as needed
        ];

        let mut loaded = Vec::new();

        for (name, url) in &core_ontologies {
            match self.load_from_url(url).await {
                Ok(loaded_name) => {
                    loaded.push(loaded_name);
                }
                Err(e) => {
                    warn!("Failed to load core ontology {}: {}", name, e);
                }
            }
        }

        Ok(loaded)
    }

    /// Load embedded ontology definitions
    pub async fn load_embedded_syrinx_ontology(&mut self) -> Result<String, OntologyError> {
        let syrinx_ontology = include_str!("../../ontologies/syrinx_bridge.ttl");
        let ontology_name = "syrinx_bridge".to_string();
        
        let graph = self.parse_ontology_content(syrinx_ontology, Path::new("embedded://syrinx_bridge.ttl"))?;
        let metadata = self.extract_metadata(&graph, syrinx_ontology).await?;

        let loaded_ontology = LoadedOntology {
            name: ontology_name.clone(),
            source: OntologySource::Embedded(syrinx_ontology),
            graph,
            metadata,
            load_time: chrono::Utc::now(),
        };

        self.loaded_ontologies.insert(ontology_name.clone(), loaded_ontology);
        
        info!("Loaded embedded Syrinx bridge ontology");
        Ok(ontology_name)
    }

    /// Get loaded ontology by name
    pub fn get_ontology(&self, name: &str) -> Option<&LoadedOntology> {
        self.loaded_ontologies.get(name)
    }

    /// List all loaded ontologies
    pub fn list_loaded(&self) -> Vec<&str> {
        self.loaded_ontologies.keys().map(|s| s.as_str()).collect()
    }

    /// Create unified graph from all loaded ontologies
    pub fn create_unified_graph(&self) -> Result<LightGraph, OntologyError> {
        let mut unified_graph = LightGraph::new();
        
        for (name, ontology) in &self.loaded_ontologies {
            debug!("Merging ontology {} into unified graph", name);
            
            for triple in ontology.graph.triples() {
                if let Ok(triple) = triple {
                    if let Err(e) = unified_graph.insert(&triple.s, &triple.p, &triple.o) {
                        error!("Failed to insert triple from {}: {:?}", name, e);
                    }
                }
            }
        }

        info!("Created unified graph with {} triples", unified_graph.triples().count());
        Ok(unified_graph)
    }

    fn extract_ontology_name(&self, path: &Path) -> String {
        path.file_stem()
            .and_then(|name| name.to_str())
            .unwrap_or("unknown")
            .to_string()
    }

    fn extract_ontology_name_from_url(&self, url: &str) -> String {
        // Extract meaningful name from URL
        if let Some(filename) = url.split('/').last() {
            if filename.contains('.') {
                filename.split('.').next().unwrap_or("remote_ontology").to_string()
            } else {
                filename.to_string()
            }
        } else {
            "remote_ontology".to_string()
        }
    }

    async fn try_load_from_cache(&self, cache_path: &Path) -> Result<String, std::io::Error> {
        // Check if cache is recent (e.g., less than 24 hours old)
        let metadata = fs::metadata(cache_path).await?;
        let age = metadata.modified()?.elapsed().map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e))?;
        
        if age > std::time::Duration::from_secs(24 * 3600) {
            return Err(std::io::Error::new(std::io::ErrorKind::NotFound, "Cache too old"));
        }

        fs::read_to_string(cache_path).await
    }

    fn parse_ontology_content(&self, content: &str, path: &Path) -> Result<LightGraph, OntologyError> {
        let mut graph = LightGraph::new();
        
        // Determine format from file extension or content
        let format = self.detect_format(content, path);
        
        match format {
            OntologyFormat::Turtle => {
                let parser = turtle::TurtleParser {};
                parser.parse_str(content).map_err(|e| OntologyError::ParseError {
                    path: path.to_string_lossy().to_string(),
                    error: format!("Turtle parse error: {:?}", e),
                })?.for_each_triple(|triple| {
                    if let Err(e) = graph.insert(&triple.s, &triple.p, &triple.o) {
                        error!("Failed to insert triple: {:?}", e);
                    }
                    Ok::<(), Box<dyn std::error::Error>>(())
                }).map_err(|e| OntologyError::ParseError {
                    path: path.to_string_lossy().to_string(),
                    error: format!("Error processing triples: {}", e),
                })?;
            }
            OntologyFormat::RdfXml => {
                let parser = RdfXmlParser {};
                parser.parse_str(content).map_err(|e| OntologyError::ParseError {
                    path: path.to_string_lossy().to_string(),
                    error: format!("RDF/XML parse error: {:?}", e),
                })?.for_each_triple(|triple| {
                    if let Err(e) = graph.insert(&triple.s, &triple.p, &triple.o) {
                        error!("Failed to insert triple: {:?}", e);
                    }
                    Ok::<(), Box<dyn std::error::Error>>(())
                }).map_err(|e| OntologyError::ParseError {
                    path: path.to_string_lossy().to_string(),
                    error: format!("Error processing triples: {}", e),
                })?;
            }
        }

        Ok(graph)
    }

    fn detect_format(&self, content: &str, path: &Path) -> OntologyFormat {
        // Check file extension first
        if let Some(extension) = path.extension().and_then(|ext| ext.to_str()) {
            match extension.to_lowercase().as_str() {
                "ttl" => return OntologyFormat::Turtle,
                "owl" | "rdf" | "xml" => return OntologyFormat::RdfXml,
                _ => {}
            }
        }

        // Fallback to content detection
        let trimmed = content.trim();
        if trimmed.starts_with("<?xml") || trimmed.starts_with("<rdf:RDF") || trimmed.starts_with("<owl:Ontology") {
            OntologyFormat::RdfXml
        } else {
            OntologyFormat::Turtle
        }
    }

    async fn extract_metadata(&self, graph: &LightGraph, _content: &str) -> Result<OntologyMetadata, OntologyError> {
        let mut metadata = OntologyMetadata {
            title: None,
            description: None,
            version: None,
            namespace: None,
            license: None,
            authors: Vec::new(),
            imports: Vec::new(),
            triple_count: graph.triples().count(),
        };

        // TODO: Extract metadata from the graph using SPARQL-like queries
        // This would involve looking for owl:Ontology, dc:title, dc:description, etc.
        
        Ok(metadata)
    }

    async fn validate_ontology(&self, ontology: &LoadedOntology) -> Result<(), OntologyError> {
        debug!("Validating ontology: {}", ontology.name);
        
        // Basic validation checks
        if ontology.metadata.triple_count == 0 {
            return Err(OntologyError::ValidationError {
                ontology: ontology.name.clone(),
                error: "Ontology contains no triples".to_string(),
            });
        }

        // TODO: Add more sophisticated validation
        // - Check for required ontology constructs
        // - Validate syntax and semantics
        // - Check for common patterns
        
        debug!("Ontology {} passed validation", ontology.name);
        Ok(())
    }
}

#[derive(Debug, Clone)]
enum OntologyFormat {
    Turtle,
    RdfXml,
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;
    use std::fs::File;
    use std::io::Write;

    #[tokio::test]
    async fn test_loader_creation() {
        let temp_dir = TempDir::new().unwrap();
        let loader = OntologyLoader::new(temp_dir.path());
        
        assert_eq!(loader.cache_dir, temp_dir.path());
        assert!(loader.enable_remote_fetch);
        assert!(loader.validation_enabled);
    }

    #[tokio::test]
    async fn test_local_file_loading() {
        let temp_dir = TempDir::new().unwrap();
        let mut loader = OntologyLoader::new(temp_dir.path());
        
        // Create a simple test ontology
        let ttl_content = r#"
            @prefix ex: <http://example.org/> .
            ex:Person a ex:Class .
            ex:name a ex:Property .
        "#;
        
        let ttl_path = temp_dir.path().join("test.ttl");
        File::create(&ttl_path).unwrap().write_all(ttl_content.as_bytes()).unwrap();
        
        let result = loader.load_from_file(&ttl_path).await;
        assert!(result.is_ok());
        
        let ontology_name = result.unwrap();
        assert_eq!(ontology_name, "test");
        
        let loaded = loader.get_ontology(&ontology_name);
        assert!(loaded.is_some());
        assert!(loaded.unwrap().metadata.triple_count > 0);
    }

    #[test]
    fn test_ontology_name_extraction() {
        let temp_dir = TempDir::new().unwrap();
        let loader = OntologyLoader::new(temp_dir.path());
        
        assert_eq!(loader.extract_ontology_name(Path::new("/path/to/ontology.ttl")), "ontology");
        assert_eq!(loader.extract_ontology_name_from_url("http://example.org/ont.rdf"), "ont");
        assert_eq!(loader.extract_ontology_name_from_url("http://example.org/namespace/"), "namespace");
    }

    #[test]
    fn test_format_detection() {
        let temp_dir = TempDir::new().unwrap();
        let loader = OntologyLoader::new(temp_dir.path());
        
        let turtle_content = "@prefix ex: <http://example.org/> .";
        let rdf_content = "<?xml version=\"1.0\"?><rdf:RDF>";
        
        assert!(matches!(loader.detect_format(turtle_content, Path::new("test.ttl")), OntologyFormat::Turtle));
        assert!(matches!(loader.detect_format(rdf_content, Path::new("test.owl")), OntologyFormat::RdfXml));
    }
}