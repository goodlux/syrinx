pub mod rexiv2_extractor;

use std::collections::HashMap;
use std::path::PathBuf;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::scanner::MediaFile;
use crate::error::MetadataError;

pub use rexiv2_extractor::Rexiv2Extractor;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MediaMetadata {
    pub file_path: PathBuf,
    pub exif_data: HashMap<String, String>,
    pub xmp_data: HashMap<String, String>,
    pub iptc_data: HashMap<String, String>,
    pub extracted_at: DateTime<Utc>,
    pub file_format: String,
    pub extraction_success: bool,
    pub extraction_errors: Vec<String>,
}

impl MediaMetadata {
    pub fn new(file_path: PathBuf) -> Self {
        Self {
            file_path,
            exif_data: HashMap::new(),
            xmp_data: HashMap::new(),
            iptc_data: HashMap::new(),
            extracted_at: Utc::now(),
            file_format: String::new(),
            extraction_success: false,
            extraction_errors: Vec::new(),
        }
    }

    /// Get all metadata as a flat HashMap
    pub fn all_metadata(&self) -> HashMap<String, String> {
        let mut all = HashMap::new();
        
        // Add EXIF data with prefix
        for (key, value) in &self.exif_data {
            all.insert(format!("exif:{}", key), value.clone());
        }
        
        // Add XMP data with prefix
        for (key, value) in &self.xmp_data {
            all.insert(format!("xmp:{}", key), value.clone());
        }
        
        // Add IPTC data with prefix
        for (key, value) in &self.iptc_data {
            all.insert(format!("iptc:{}", key), value.clone());
        }
        
        all
    }

    /// Get common metadata fields with standardized names
    pub fn common_fields(&self) -> HashMap<String, String> {
        let mut common = HashMap::new();
        
        // Camera/Device information
        if let Some(make) = self.get_camera_make() {
            common.insert("camera_make".to_string(), make);
        }
        if let Some(model) = self.get_camera_model() {
            common.insert("camera_model".to_string(), model);
        }
        
        // Date/Time information
        if let Some(datetime) = self.get_date_taken() {
            common.insert("date_taken".to_string(), datetime);
        }
        
        // Technical details
        if let Some(width) = self.get_image_width() {
            common.insert("width".to_string(), width);
        }
        if let Some(height) = self.get_image_height() {
            common.insert("height".to_string(), height);
        }
        
        // Exposure information
        if let Some(iso) = self.get_iso() {
            common.insert("iso".to_string(), iso);
        }
        if let Some(aperture) = self.get_aperture() {
            common.insert("aperture".to_string(), aperture);
        }
        if let Some(shutter) = self.get_shutter_speed() {
            common.insert("shutter_speed".to_string(), shutter);
        }
        
        // Location information
        if let Some(lat) = self.get_latitude() {
            common.insert("latitude".to_string(), lat);
        }
        if let Some(lon) = self.get_longitude() {
            common.insert("longitude".to_string(), lon);
        }
        
        // Keywords and description
        if let Some(keywords) = self.get_keywords() {
            common.insert("keywords".to_string(), keywords);
        }
        if let Some(description) = self.get_description() {
            common.insert("description".to_string(), description);
        }
        
        common
    }

    // Helper methods for common metadata fields
    pub fn get_camera_make(&self) -> Option<String> {
        self.exif_data.get("Exif.Image.Make")
            .or_else(|| self.exif_data.get("Exif.Image.Make"))
            .cloned()
    }

    pub fn get_camera_model(&self) -> Option<String> {
        self.exif_data.get("Exif.Image.Model")
            .or_else(|| self.exif_data.get("Exif.Image.Model"))
            .cloned()
    }

    pub fn get_date_taken(&self) -> Option<String> {
        self.exif_data.get("Exif.Image.DateTime")
            .or_else(|| self.exif_data.get("Exif.Photo.DateTimeOriginal"))
            .or_else(|| self.exif_data.get("Exif.Photo.DateTimeDigitized"))
            .or_else(|| self.xmp_data.get("Xmp.xmp.CreateDate"))
            .cloned()
    }

    pub fn get_image_width(&self) -> Option<String> {
        self.exif_data.get("Exif.Image.ImageWidth")
            .or_else(|| self.exif_data.get("Exif.Photo.PixelXDimension"))
            .cloned()
    }

    pub fn get_image_height(&self) -> Option<String> {
        self.exif_data.get("Exif.Image.ImageLength")
            .or_else(|| self.exif_data.get("Exif.Photo.PixelYDimension"))
            .cloned()
    }

    pub fn get_iso(&self) -> Option<String> {
        self.exif_data.get("Exif.Photo.ISOSpeedRatings")
            .or_else(|| self.exif_data.get("Exif.Photo.RecommendedExposureIndex"))
            .cloned()
    }

    pub fn get_aperture(&self) -> Option<String> {
        self.exif_data.get("Exif.Photo.FNumber")
            .or_else(|| self.exif_data.get("Exif.Photo.ApertureValue"))
            .cloned()
    }

    pub fn get_shutter_speed(&self) -> Option<String> {
        self.exif_data.get("Exif.Photo.ExposureTime")
            .or_else(|| self.exif_data.get("Exif.Photo.ShutterSpeedValue"))
            .cloned()
    }

    pub fn get_latitude(&self) -> Option<String> {
        self.exif_data.get("Exif.GPSInfo.GPSLatitude")
            .or_else(|| self.xmp_data.get("Xmp.exif.GPSLatitude"))
            .cloned()
    }

    pub fn get_longitude(&self) -> Option<String> {
        self.exif_data.get("Exif.GPSInfo.GPSLongitude")
            .or_else(|| self.xmp_data.get("Xmp.exif.GPSLongitude"))
            .cloned()
    }

    pub fn get_keywords(&self) -> Option<String> {
        self.iptc_data.get("Iptc.Application2.Keywords")
            .or_else(|| self.xmp_data.get("Xmp.dc.subject"))
            .cloned()
    }

    pub fn get_description(&self) -> Option<String> {
        self.iptc_data.get("Iptc.Application2.Caption")
            .or_else(|| self.xmp_data.get("Xmp.dc.description"))
            .or_else(|| self.exif_data.get("Exif.Image.ImageDescription"))
            .cloned()
    }

    pub fn get_copyright(&self) -> Option<String> {
        self.iptc_data.get("Iptc.Application2.Copyright")
            .or_else(|| self.xmp_data.get("Xmp.dc.rights"))
            .or_else(|| self.exif_data.get("Exif.Image.Copyright"))
            .cloned()
    }

    /// Check if the metadata extraction was successful
    pub fn is_complete(&self) -> bool {
        self.extraction_success && self.extraction_errors.is_empty()
    }

    /// Get the total number of metadata fields extracted
    pub fn field_count(&self) -> usize {
        self.exif_data.len() + self.xmp_data.len() + self.iptc_data.len()
    }
}

/// Trait for metadata extractors
pub trait MetadataExtractor: Send + Sync {
    async fn extract(&self, file: &MediaFile) -> Result<MediaMetadata, MetadataError>;
    async fn extract_batch(&self, files: &[MediaFile]) -> Vec<Result<MediaMetadata, MetadataError>>;
    fn supports_format(&self, format: &str) -> bool;
}

/// Configuration for metadata extraction
#[derive(Debug, Clone)]
pub struct ExtractionConfig {
    pub cache_enabled: bool,
    pub parallel_extractions: usize,
    pub timeout_seconds: u64,
    pub extract_thumbnails: bool,
    pub normalize_values: bool,
    pub include_binary_data: bool,
}

impl Default for ExtractionConfig {
    fn default() -> Self {
        Self {
            cache_enabled: true,
            parallel_extractions: num_cpus::get(),
            timeout_seconds: 30,
            extract_thumbnails: false,
            normalize_values: true,
            include_binary_data: false,
        }
    }
}

/// Metadata cache for avoiding re-extraction
#[derive(Debug, Clone)]
pub struct MetadataCache {
    // In a real implementation, this would be backed by a database or file system
    cache: HashMap<PathBuf, (DateTime<Utc>, MediaMetadata)>,
}

impl MetadataCache {
    pub fn new() -> Self {
        Self {
            cache: HashMap::new(),
        }
    }

    pub fn get(&self, path: &PathBuf, modified_time: DateTime<Utc>) -> Option<&MediaMetadata> {
        self.cache.get(path).and_then(|(cached_time, metadata)| {
            if *cached_time >= modified_time {
                Some(metadata)
            } else {
                None
            }
        })
    }

    pub fn insert(&mut self, path: PathBuf, metadata: MediaMetadata) {
        self.cache.insert(path, (Utc::now(), metadata));
    }

    pub fn clear(&mut self) {
        self.cache.clear();
    }

    pub fn size(&self) -> usize {
        self.cache.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn test_media_metadata_creation() {
        let path = PathBuf::from("/test/image.jpg");
        let metadata = MediaMetadata::new(path.clone());
        
        assert_eq!(metadata.file_path, path);
        assert!(metadata.exif_data.is_empty());
        assert!(metadata.xmp_data.is_empty());
        assert!(metadata.iptc_data.is_empty());
        assert!(!metadata.extraction_success);
    }

    #[test]
    fn test_common_fields_extraction() {
        let mut metadata = MediaMetadata::new(PathBuf::from("/test/image.jpg"));
        
        // Add some test EXIF data
        metadata.exif_data.insert("Exif.Image.Make".to_string(), "Canon".to_string());
        metadata.exif_data.insert("Exif.Image.Model".to_string(), "EOS R5".to_string());
        metadata.exif_data.insert("Exif.Photo.ISOSpeedRatings".to_string(), "400".to_string());
        
        let common = metadata.common_fields();
        
        assert_eq!(common.get("camera_make"), Some(&"Canon".to_string()));
        assert_eq!(common.get("camera_model"), Some(&"EOS R5".to_string()));
        assert_eq!(common.get("iso"), Some(&"400".to_string()));
    }

    #[test]
    fn test_all_metadata_with_prefixes() {
        let mut metadata = MediaMetadata::new(PathBuf::from("/test/image.jpg"));
        
        metadata.exif_data.insert("Make".to_string(), "Canon".to_string());
        metadata.xmp_data.insert("Creator".to_string(), "John Doe".to_string());
        metadata.iptc_data.insert("Keywords".to_string(), "nature,landscape".to_string());
        
        let all = metadata.all_metadata();
        
        assert_eq!(all.get("exif:Make"), Some(&"Canon".to_string()));
        assert_eq!(all.get("xmp:Creator"), Some(&"John Doe".to_string()));
        assert_eq!(all.get("iptc:Keywords"), Some(&"nature,landscape".to_string()));
        assert_eq!(all.len(), 3);
    }

    #[test]
    fn test_metadata_cache() {
        let mut cache = MetadataCache::new();
        let path = PathBuf::from("/test/image.jpg");
        let metadata = MediaMetadata::new(path.clone());
        
        cache.insert(path.clone(), metadata);
        assert_eq!(cache.size(), 1);
        
        // Should retrieve metadata (time comparison might be tricky in tests)
        let cached = cache.get(&path, Utc::now() - chrono::Duration::seconds(1));
        assert!(cached.is_some());
    }
}