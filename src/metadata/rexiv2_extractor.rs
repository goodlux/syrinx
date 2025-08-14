use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;
use futures::stream::{self, StreamExt};
use tokio::task;
use tracing::{debug, warn, error};

use crate::scanner::MediaFile;
use crate::metadata::{MediaMetadata, MetadataExtractor, ExtractionConfig, MetadataCache};
use crate::error::MetadataError;

pub struct Rexiv2Extractor {
    config: ExtractionConfig,
    cache: Arc<tokio::sync::Mutex<MetadataCache>>,
}

impl Rexiv2Extractor {
    pub fn new(config: ExtractionConfig) -> Self {
        Self {
            config,
            cache: Arc::new(tokio::sync::Mutex::new(MetadataCache::new())),
        }
    }

    pub fn with_default_config() -> Self {
        Self::new(ExtractionConfig::default())
    }

    /// Extract metadata from a single file using rexiv2
    async fn extract_rexiv2_metadata(&self, file: &MediaFile) -> Result<MediaMetadata, MetadataError> {
        let path = file.path.clone();
        let config = self.config.clone();
        
        // Run the blocking rexiv2 operations in a separate thread
        let metadata = task::spawn_blocking(move || {
            Self::extract_blocking(&path, &config)
        }).await.map_err(|e| MetadataError::ExtractionFailed {
            path: file.path.to_string_lossy().to_string(),
            error: format!("Task join error: {}", e),
        })??;

        Ok(metadata)
    }

    /// Blocking extraction function that uses rexiv2
    fn extract_blocking(path: &Path, config: &ExtractionConfig) -> Result<MediaMetadata, MetadataError> {
        debug!("Extracting metadata from: {}", path.display());
        
        let mut metadata = MediaMetadata::new(path.to_path_buf());
        
        // Initialize rexiv2 (this is safe to call multiple times)
        rexiv2::initialize().map_err(|e| MetadataError::InitializationFailed {
            error: e.to_string(),
        })?;

        // Open the file with rexiv2
        let rexiv2_metadata = rexiv2::Metadata::new_from_path(path).map_err(|e| {
            MetadataError::ExtractionFailed {
                path: path.to_string_lossy().to_string(),
                error: format!("Failed to open file with rexiv2: {}", e),
            }
        })?;

        // Extract EXIF data
        metadata.exif_data = Self::extract_exif_data(&rexiv2_metadata, config)?;
        
        // Extract XMP data
        metadata.xmp_data = Self::extract_xmp_data(&rexiv2_metadata, config)?;
        
        // Extract IPTC data
        metadata.iptc_data = Self::extract_iptc_data(&rexiv2_metadata, config)?;

        // Detect file format
        metadata.file_format = Self::detect_file_format(&rexiv2_metadata, path);

        metadata.extraction_success = true;
        
        debug!(
            "Extracted {} EXIF, {} XMP, {} IPTC fields from {}",
            metadata.exif_data.len(),
            metadata.xmp_data.len(),
            metadata.iptc_data.len(),
            path.display()
        );

        Ok(metadata)
    }

    fn extract_exif_data(
        rexiv2_metadata: &rexiv2::Metadata,
        config: &ExtractionConfig,
    ) -> Result<HashMap<String, String>, MetadataError> {
        let mut exif_data = HashMap::new();
        
        match rexiv2_metadata.get_exif_tags() {
            Ok(tags) => {
                for tag in tags {
                    match rexiv2_metadata.get_tag_string(&tag) {
                        Ok(value) => {
                            let processed_value = if config.normalize_values {
                                Self::normalize_metadata_value(&value)
                            } else {
                                value
                            };
                            
                            // Filter out binary data if not requested
                            if !config.include_binary_data && Self::is_binary_data(&processed_value) {
                                continue;
                            }
                            
                            exif_data.insert(tag, processed_value);
                        }
                        Err(e) => {
                            debug!("Failed to get EXIF tag {}: {}", tag, e);
                        }
                    }
                }
            }
            Err(e) => {
                debug!("Failed to get EXIF tags: {}", e);
            }
        }
        
        Ok(exif_data)
    }

    fn extract_xmp_data(
        rexiv2_metadata: &rexiv2::Metadata,
        config: &ExtractionConfig,
    ) -> Result<HashMap<String, String>, MetadataError> {
        let mut xmp_data = HashMap::new();
        
        match rexiv2_metadata.get_xmp_tags() {
            Ok(tags) => {
                for tag in tags {
                    match rexiv2_metadata.get_tag_string(&tag) {
                        Ok(value) => {
                            let processed_value = if config.normalize_values {
                                Self::normalize_metadata_value(&value)
                            } else {
                                value
                            };
                            
                            if !config.include_binary_data && Self::is_binary_data(&processed_value) {
                                continue;
                            }
                            
                            xmp_data.insert(tag, processed_value);
                        }
                        Err(e) => {
                            debug!("Failed to get XMP tag {}: {}", tag, e);
                        }
                    }
                }
            }
            Err(e) => {
                debug!("Failed to get XMP tags: {}", e);
            }
        }
        
        Ok(xmp_data)
    }

    fn extract_iptc_data(
        rexiv2_metadata: &rexiv2::Metadata,
        config: &ExtractionConfig,
    ) -> Result<HashMap<String, String>, MetadataError> {
        let mut iptc_data = HashMap::new();
        
        match rexiv2_metadata.get_iptc_tags() {
            Ok(tags) => {
                for tag in tags {
                    match rexiv2_metadata.get_tag_string(&tag) {
                        Ok(value) => {
                            let processed_value = if config.normalize_values {
                                Self::normalize_metadata_value(&value)
                            } else {
                                value
                            };
                            
                            if !config.include_binary_data && Self::is_binary_data(&processed_value) {
                                continue;
                            }
                            
                            iptc_data.insert(tag, processed_value);
                        }
                        Err(e) => {
                            debug!("Failed to get IPTC tag {}: {}", tag, e);
                        }
                    }
                }
            }
            Err(e) => {
                debug!("Failed to get IPTC tags: {}", e);
            }
        }
        
        Ok(iptc_data)
    }

    fn detect_file_format(rexiv2_metadata: &rexiv2::Metadata, path: &Path) -> String {
        // Try to get format from metadata
        if let Ok(mime_type) = rexiv2_metadata.get_mime_type() {
            return mime_type;
        }
        
        // Fallback to file extension
        path.extension()
            .and_then(|ext| ext.to_str())
            .map(|ext| format!("image/{}", ext.to_lowercase()))
            .unwrap_or_else(|| "application/octet-stream".to_string())
    }

    fn normalize_metadata_value(value: &str) -> String {
        // Remove null bytes and control characters
        let cleaned = value.chars()
            .filter(|&c| c != '\0' && !c.is_control() || c == '\t' || c == '\n' || c == '\r')
            .collect::<String>();
        
        // Trim whitespace
        cleaned.trim().to_string()
    }

    fn is_binary_data(value: &str) -> bool {
        // Simple heuristic: if more than 10% of characters are non-printable, consider it binary
        let total_chars = value.len();
        if total_chars == 0 {
            return false;
        }
        
        let non_printable = value.chars()
            .filter(|&c| c.is_control() && c != '\t' && c != '\n' && c != '\r')
            .count();
        
        (non_printable as f32 / total_chars as f32) > 0.1
    }
}

impl MetadataExtractor for Rexiv2Extractor {
    async fn extract(&self, file: &MediaFile) -> Result<MediaMetadata, MetadataError> {
        // Check cache first if enabled
        if self.config.cache_enabled {
            let cache = self.cache.lock().await;
            if let Some(cached_metadata) = cache.get(&file.path, chrono::DateTime::from(file.modified)) {
                debug!("Using cached metadata for: {}", file.path.display());
                return Ok(cached_metadata.clone());
            }
        }
        
        // Extract metadata
        let metadata = self.extract_rexiv2_metadata(file).await?;
        
        // Cache the result if enabled
        if self.config.cache_enabled {
            let mut cache = self.cache.lock().await;
            cache.insert(file.path.clone(), metadata.clone());
        }
        
        Ok(metadata)
    }

    async fn extract_batch(&self, files: &[MediaFile]) -> Vec<Result<MediaMetadata, MetadataError>> {
        let semaphore = Arc::new(tokio::sync::Semaphore::new(self.config.parallel_extractions));
        
        let futures = files.iter().map(|file| {
            let extractor = self.clone();
            let semaphore = semaphore.clone();
            let file = file.clone();
            
            async move {
                let _permit = semaphore.acquire().await.unwrap();
                extractor.extract(&file).await
            }
        });
        
        // Execute all extractions concurrently
        let results = futures::future::join_all(futures).await;
        results
    }

    fn supports_format(&self, format: &str) -> bool {
        // rexiv2 supports most image formats with metadata
        matches!(
            format.to_lowercase().as_str(),
            "jpg" | "jpeg" | "tiff" | "tif" | "png" | "webp" | "heic" | "avif" |
            // RAW formats
            "cr2" | "cr3" | "nef" | "arw" | "dng" | "raf" | "orf" | "rw2" | "pef" |
            "srw" | "x3f" | "3fr" | "fff" | "iiq" | "k25" | "kdc" | "mef" | "mos" |
            "mrw" | "nrw" | "ptx" | "r3d" | "rwl" | "sr2" | "srf"
        )
    }
}

// Implement Clone for Rexiv2Extractor
impl Clone for Rexiv2Extractor {
    fn clone(&self) -> Self {
        Self {
            config: self.config.clone(),
            cache: self.cache.clone(),
        }
    }
}

/// Create a new Rexiv2 extractor with sensible defaults
pub fn create_extractor() -> Rexiv2Extractor {
    Rexiv2Extractor::with_default_config()
}

/// Create a new Rexiv2 extractor with custom configuration
pub fn create_extractor_with_config(config: ExtractionConfig) -> Rexiv2Extractor {
    Rexiv2Extractor::new(config)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    use crate::media_types::MediaType;
    use std::time::SystemTime;

    fn create_test_media_file(path: &str) -> MediaFile {
        MediaFile {
            path: PathBuf::from(path),
            media_type: MediaType::from_extension("jpg"),
            size: 1024,
            modified: SystemTime::now(),
            hash: None,
            scan_time: SystemTime::now(),
        }
    }

    #[test]
    fn test_extractor_creation() {
        let extractor = Rexiv2Extractor::with_default_config();
        assert!(extractor.supports_format("jpg"));
        assert!(extractor.supports_format("cr2"));
        assert!(!extractor.supports_format("txt"));
    }

    #[test]
    fn test_metadata_normalization() {
        let dirty_value = "  Test Value\0\x01  ";
        let clean_value = Rexiv2Extractor::normalize_metadata_value(dirty_value);
        assert_eq!(clean_value, "Test Value");
    }

    #[test]
    fn test_binary_data_detection() {
        assert!(!Rexiv2Extractor::is_binary_data("Normal text"));
        assert!(!Rexiv2Extractor::is_binary_data("Text with\nnewlines"));
        assert!(Rexiv2Extractor::is_binary_data("\x00\x01\x02\x03\x04"));
    }

    #[test]
    fn test_supported_formats() {
        let extractor = Rexiv2Extractor::with_default_config();
        
        // Standard formats
        assert!(extractor.supports_format("jpg"));
        assert!(extractor.supports_format("JPEG"));
        assert!(extractor.supports_format("tiff"));
        assert!(extractor.supports_format("png"));
        
        // RAW formats
        assert!(extractor.supports_format("cr2"));
        assert!(extractor.supports_format("nef"));
        assert!(extractor.supports_format("arw"));
        assert!(extractor.supports_format("dng"));
        
        // Unsupported
        assert!(!extractor.supports_format("txt"));
        assert!(!extractor.supports_format("mp4"));
    }

    // Note: Integration tests with actual image files would need to be in a separate
    // test file with test image assets, as they require actual files to work with rexiv2
}