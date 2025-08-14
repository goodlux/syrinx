pub mod loader;

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use sophia::api::term::{NamedNode, Term};
use sophia::api::graph::{Graph, MutableGraph};
use sophia::api::triple::Triple;
use sophia::inmem::graph::LightGraph;
use sophia::turtle::parser::turtle;
use sophia::xml::parser::RdfXmlParser;
use sophia::api::parser::TripleParser;
use serde::{Deserialize, Serialize};
use tracing::{info, debug, error};

use crate::metadata::MediaMetadata;
use crate::error::OntologyError;

pub use loader::OntologyLoader;

/// Core ontology manager for Syrinx
pub struct OntologyManager {
    ontology_files: Vec<PathBuf>,
    loaded_ontologies: HashMap<String, LightGraph>,
    unified_graph: LightGraph,
    property_mappings: HashMap<String, NamedNode<String>>,
}

impl OntologyManager {
    pub fn new(ontology_dir: &Path) -> Result<Self, OntologyError> {
        info!("Initializing ontology manager with directory: {}", ontology_dir.display());
        
        let ontology_files = Self::discover_ontology_files(ontology_dir)?;
        
        let mut manager = Self {
            ontology_files,
            loaded_ontologies: HashMap::new(),
            unified_graph: LightGraph::new(),
            property_mappings: HashMap::new(),
        };
        
        manager.load_all_ontologies()?;
        manager.create_unified_ontology()?;
        manager.build_property_mappings()?;
        
        Ok(manager)
    }

    fn discover_ontology_files(ontology_dir: &Path) -> Result<Vec<PathBuf>, OntologyError> {
        if !ontology_dir.exists() {
            return Err(OntologyError::DirectoryNotFound {
                path: ontology_dir.to_string_lossy().to_string(),
            });
        }

        let mut ontology_files = Vec::new();
        
        // Look for core ontology files
        let core_ontologies = [
            "dublin_core.owl",
            "dublin_core.ttl",
            "exif.owl",
            "exif.ttl",
            "adobe_xmp.owl",
            "adobe_xmp.ttl",
            "iptc.owl",
            "iptc.ttl",
            "ebu_core.owl",
            "ebu_core.ttl",
            "nepomuk_nfo.owl",
            "nepomuk_nfo.ttl",
            "syrinx_bridge.owl",
            "syrinx_bridge.ttl",
        ];

        for ontology_name in &core_ontologies {
            let ontology_path = ontology_dir.join(ontology_name);
            if ontology_path.exists() {
                ontology_files.push(ontology_path);
            }
        }

        // Also scan for any other .owl or .ttl files
        if let Ok(entries) = std::fs::read_dir(ontology_dir) {
            for entry in entries {
                if let Ok(entry) = entry {
                    let path = entry.path();
                    if let Some(extension) = path.extension() {
                        if extension == "owl" || extension == "ttl" || extension == "rdf" {
                            if !ontology_files.contains(&path) {
                                ontology_files.push(path);
                            }
                        }
                    }
                }
            }
        }

        info!("Discovered {} ontology files", ontology_files.len());
        Ok(ontology_files)
    }

    pub fn load_all_ontologies(&mut self) -> Result<(), OntologyError> {
        for ontology_path in &self.ontology_files.clone() {
            self.load_ontology(ontology_path)?;
        }
        
        info!("Loaded {} ontologies", self.loaded_ontologies.len());
        Ok(())
    }

    fn load_ontology(&mut self, path: &Path) -> Result<(), OntologyError> {
        debug!("Loading ontology: {}", path.display());
        
        let ontology_name = path.file_stem()
            .and_then(|name| name.to_str())
            .unwrap_or("unknown")
            .to_string();

        let content = std::fs::read_to_string(path).map_err(|e| OntologyError::LoadError {
            path: path.to_string_lossy().to_string(),
            error: e.to_string(),
        })?;

        let mut graph = LightGraph::new();
        
        // Determine format and parse accordingly
        let extension = path.extension().and_then(|ext| ext.to_str()).unwrap_or("");
        
        match extension {
            "ttl" => {
                let parser = turtle::TurtleParser {};
                parser.parse_str(&content).map_err(|e| OntologyError::ParseError {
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
            "owl" | "rdf" => {
                let parser = RdfXmlParser {};
                parser.parse_str(&content).map_err(|e| OntologyError::ParseError {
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
            _ => {
                return Err(OntologyError::UnsupportedFormat {
                    format: extension.to_string(),
                });
            }
        }

        debug!("Loaded {} triples from {}", graph.triples().count(), path.display());
        self.loaded_ontologies.insert(ontology_name, graph);
        
        Ok(())
    }

    pub fn create_unified_ontology(&mut self) -> Result<(), OntologyError> {
        info!("Creating unified ontology");
        
        let mut unified_graph = LightGraph::new();
        
        // Merge all loaded ontologies into the unified graph
        for (ontology_name, graph) in &self.loaded_ontologies {
            debug!("Merging ontology: {}", ontology_name);
            
            for triple in graph.triples() {
                if let Ok(triple) = triple {
                    if let Err(e) = unified_graph.insert(&triple.s, &triple.p, &triple.o) {
                        error!("Failed to insert triple into unified graph: {:?}", e);
                    }
                }
            }
        }

        info!("Unified ontology created with {} triples", unified_graph.triples().count());
        self.unified_graph = unified_graph;
        
        Ok(())
    }

    fn build_property_mappings(&mut self) -> Result<(), OntologyError> {
        info!("Building property mappings");
        
        // Common metadata field mappings
        let mappings = [
            // EXIF mappings
            ("exif:Make", "http://www.w3.org/2003/12/exif/ns#make"),
            ("exif:Model", "http://www.w3.org/2003/12/exif/ns#model"),
            ("exif:DateTime", "http://www.w3.org/2003/12/exif/ns#dateTime"),
            ("exif:ImageWidth", "http://www.w3.org/2003/12/exif/ns#imageWidth"),
            ("exif:ImageLength", "http://www.w3.org/2003/12/exif/ns#imageLength"),
            ("exif:ISOSpeedRatings", "http://www.w3.org/2003/12/exif/ns#isoSpeedRatings"),
            ("exif:FNumber", "http://www.w3.org/2003/12/exif/ns#fNumber"),
            ("exif:ExposureTime", "http://www.w3.org/2003/12/exif/ns#exposureTime"),
            
            // Dublin Core mappings
            ("dc:creator", "http://purl.org/dc/elements/1.1/creator"),
            ("dc:title", "http://purl.org/dc/elements/1.1/title"),
            ("dc:description", "http://purl.org/dc/elements/1.1/description"),
            ("dc:date", "http://purl.org/dc/elements/1.1/date"),
            ("dc:subject", "http://purl.org/dc/elements/1.1/subject"),
            ("dc:rights", "http://purl.org/dc/elements/1.1/rights"),
            ("dc:format", "http://purl.org/dc/elements/1.1/format"),
            
            // XMP mappings
            ("xmp:CreateDate", "http://ns.adobe.com/xap/1.0/CreateDate"),
            ("xmp:ModifyDate", "http://ns.adobe.com/xap/1.0/ModifyDate"),
            ("xmp:CreatorTool", "http://ns.adobe.com/xap/1.0/CreatorTool"),
            ("xmp:Rating", "http://ns.adobe.com/xap/1.0/Rating"),
            
            // IPTC mappings
            ("iptc:Keywords", "http://iptc.org/std/Iptc4xmpCore/1.0/xmlns/Keywords"),
            ("iptc:Caption", "http://iptc.org/std/Iptc4xmpCore/1.0/xmlns/Caption"),
            ("iptc:Copyright", "http://iptc.org/std/Iptc4xmpCore/1.0/xmlns/CopyrightNotice"),
            
            // Nepomuk NFO mappings
            ("nfo:fileName", "http://www.semanticdesktop.org/ontologies/2007/03/22/nfo#fileName"),
            ("nfo:fileSize", "http://www.semanticdesktop.org/ontologies/2007/03/22/nfo#fileSize"),
            ("nfo:fileLastModified", "http://www.semanticdesktop.org/ontologies/2007/03/22/nfo#fileLastModified"),
            
            // Geographic coordinates
            ("geo:lat", "http://www.w3.org/2003/01/geo/wgs84_pos#lat"),
            ("geo:long", "http://www.w3.org/2003/01/geo/wgs84_pos#long"),
        ];

        for (key, uri) in mappings {
            self.property_mappings.insert(
                key.to_string(),
                NamedNode::new_unchecked(uri.to_string()),
            );
        }

        info!("Built {} property mappings", self.property_mappings.len());
        Ok(())
    }

    pub fn get_unified_graph(&self) -> &LightGraph {
        &self.unified_graph
    }

    pub fn get_ontology(&self, name: &str) -> Option<&LightGraph> {
        self.loaded_ontologies.get(name)
    }

    pub fn list_ontologies(&self) -> Vec<&String> {
        self.loaded_ontologies.keys().collect()
    }

    pub fn get_property_mapping(&self, metadata_key: &str) -> Option<&NamedNode<String>> {
        self.property_mappings.get(metadata_key)
    }

    pub fn get_all_property_mappings(&self) -> &HashMap<String, NamedNode<String>> {
        &self.property_mappings
    }

    pub fn ontology_statistics(&self) -> OntologyStatistics {
        let total_triples = self.unified_graph.triples().count();
        let ontology_count = self.loaded_ontologies.len();
        let property_mappings = self.property_mappings.len();
        
        let individual_stats: HashMap<String, usize> = self.loaded_ontologies
            .iter()
            .map(|(name, graph)| (name.clone(), graph.triples().count()))
            .collect();

        OntologyStatistics {
            total_triples,
            ontology_count,
            property_mappings,
            individual_ontology_triples: individual_stats,
        }
    }
}

/// Metadata mapper for converting metadata to RDF triples
pub struct MetadataMapper {
    ontology_manager: Arc<OntologyManager>,
}

impl MetadataMapper {
    pub fn new(ontology_manager: Arc<OntologyManager>) -> Self {
        Self { ontology_manager }
    }

    pub fn map_metadata_to_triples(&self, metadata: &MediaMetadata) -> Result<Vec<(String, String, String)>, OntologyError> {
        let mut triples = Vec::new();
        
        // Create subject URI for the file
        let file_uri = format!("file://{}", metadata.file_path.to_string_lossy());
        
        // Map file system properties
        triples.push((
            file_uri.clone(),
            "http://www.w3.org/1999/02/22-rdf-syntax-ns#type".to_string(),
            "http://www.semanticdesktop.org/ontologies/2007/03/22/nfo#FileDataObject".to_string(),
        ));
        
        // Map common metadata fields
        let common_fields = metadata.common_fields();
        for (field_key, value) in common_fields {
            if let Some(property_uri) = self.resolve_property_uri(&field_key) {
                triples.push((
                    file_uri.clone(),
                    property_uri.iri().to_string(),
                    value,
                ));
            }
        }

        // Map all metadata with prefixes
        let all_metadata = metadata.all_metadata();
        for (prefixed_key, value) in all_metadata {
            if let Some(property_uri) = self.resolve_property_uri(&prefixed_key) {
                triples.push((
                    file_uri.clone(),
                    property_uri.iri().to_string(),
                    value,
                ));
            }
        }

        Ok(triples)
    }

    pub fn resolve_property_uri(&self, metadata_key: &str) -> Option<&NamedNode<String>> {
        self.ontology_manager.get_property_mapping(metadata_key)
    }
}

#[derive(Debug, Serialize, Deserialize)]
pub struct OntologyStatistics {
    pub total_triples: usize,
    pub ontology_count: usize,
    pub property_mappings: usize,
    pub individual_ontology_triples: HashMap<String, usize>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;
    use std::fs::File;
    use std::io::Write;

    #[test]
    fn test_ontology_discovery() {
        let temp_dir = TempDir::new().unwrap();
        
        // Create test ontology files
        let ttl_path = temp_dir.path().join("test.ttl");
        let owl_path = temp_dir.path().join("test.owl");
        
        File::create(&ttl_path).unwrap().write_all(b"# Test Turtle file").unwrap();
        File::create(&owl_path).unwrap().write_all(b"<?xml version=\"1.0\"?>").unwrap();
        
        let files = OntologyManager::discover_ontology_files(temp_dir.path()).unwrap();
        assert_eq!(files.len(), 2);
        assert!(files.contains(&ttl_path));
        assert!(files.contains(&owl_path));
    }

    #[test]
    fn test_property_mapping_creation() {
        let temp_dir = TempDir::new().unwrap();
        let manager = OntologyManager::new(temp_dir.path()).unwrap();
        
        // Test that property mappings are created
        assert!(manager.get_property_mapping("exif:Make").is_some());
        assert!(manager.get_property_mapping("dc:creator").is_some());
        assert!(manager.get_property_mapping("nonexistent:property").is_none());
    }

    #[test]
    fn test_metadata_mapper() {
        let temp_dir = TempDir::new().unwrap();
        let manager = Arc::new(OntologyManager::new(temp_dir.path()).unwrap());
        let mapper = MetadataMapper::new(manager);
        
        let mut metadata = MediaMetadata::new(PathBuf::from("/test/image.jpg"));
        metadata.exif_data.insert("Make".to_string(), "Canon".to_string());
        
        let triples = mapper.map_metadata_to_triples(&metadata).unwrap();
        assert!(!triples.is_empty());
        
        // Should have at least the type triple
        let type_triple = triples.iter().find(|(_, p, _)| 
            p == "http://www.w3.org/1999/02/22-rdf-syntax-ns#type");
        assert!(type_triple.is_some());
    }
}