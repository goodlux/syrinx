use std::path::{Path, PathBuf};
use std::time::SystemTime;
use std::collections::HashSet;
use tokio::fs;
use walkdir::WalkDir;
use indicatif::{ProgressBar, ProgressStyle};
use sha2::{Sha256, Digest};
use futures::stream::{self, StreamExt};
use serde::{Deserialize, Serialize};
use tracing::{info, warn, error, debug};

use crate::media_types::{MediaType, MediaTypeFilter};
use crate::error::{SyrinxError, ScanError};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MediaFile {
    pub path: PathBuf,
    pub media_type: MediaType,
    pub size: u64,
    pub modified: SystemTime,
    pub hash: Option<String>,
    pub scan_time: SystemTime,
}

#[derive(Debug, Clone)]
pub struct ScanOptions {
    pub recursive: bool,
    pub type_filter: MediaTypeFilter,
    pub parallel_jobs: usize,
    pub skip_existing: bool,
    pub compute_hashes: bool,
    pub ignore_patterns: Vec<String>,
    pub max_file_size: Option<u64>,
    pub min_file_size: Option<u64>,
}

impl Default for ScanOptions {
    fn default() -> Self {
        Self {
            recursive: true,
            type_filter: MediaTypeFilter::All,
            parallel_jobs: num_cpus::get(),
            skip_existing: false,
            compute_hashes: false,
            ignore_patterns: vec![
                ".*".to_string(),
                "Thumbs.db".to_string(),
                ".DS_Store".to_string(),
            ],
            max_file_size: None,
            min_file_size: None,
        }
    }
}

#[derive(Debug)]
pub struct ScanResults {
    pub files: Vec<MediaFile>,
    pub total_files_found: usize,
    pub total_size: u64,
    pub skipped_files: usize,
    pub errors: Vec<ScanError>,
    pub duration: std::time::Duration,
}

pub struct Scanner {
    options: ScanOptions,
    ignore_patterns: HashSet<String>,
}

impl Scanner {
    pub fn new(options: ScanOptions) -> Self {
        let ignore_patterns = options.ignore_patterns.iter().cloned().collect();
        
        Self {
            options,
            ignore_patterns,
        }
    }

    pub async fn scan_directory<P: AsRef<Path>>(&self, path: P) -> Result<ScanResults, SyrinxError> {
        let start_time = std::time::Instant::now();
        let path = path.as_ref();
        
        info!("Starting scan of directory: {}", path.display());
        
        if !path.exists() {
            return Err(ScanError::InvalidPath { 
                path: path.to_string_lossy().to_string() 
            }.into());
        }

        if !path.is_dir() {
            return Err(ScanError::InvalidPath { 
                path: format!("{} is not a directory", path.display()) 
            }.into());
        }

        // Discover files
        let discovered_files = self.discover_files(path).await?;
        info!("Discovered {} potential media files", discovered_files.len());

        // Create progress bar
        let progress_bar = ProgressBar::new(discovered_files.len() as u64);
        progress_bar.set_style(
            ProgressStyle::default_bar()
                .template("{spinner:.green} [{elapsed_precise}] [{bar:40.cyan/blue}] {pos}/{len} {msg}")
                .unwrap()
                .progress_chars("#>-"),
        );

        let mut media_files = Vec::new();
        let mut skipped_files = 0;
        let mut errors = Vec::new();
        let mut total_size = 0;

        // Process files in parallel batches
        let file_stream = stream::iter(discovered_files)
            .map(|file_path| {
                let progress = progress_bar.clone();
                async move {
                    let result = self.process_file(&file_path).await;
                    progress.inc(1);
                    (file_path, result)
                }
            })
            .buffer_unordered(self.options.parallel_jobs);

        let mut results: Vec<_> = file_stream.collect().await;
        
        for (file_path, result) in results.drain(..) {
            match result {
                Ok(Some(media_file)) => {
                    total_size += media_file.size;
                    media_files.push(media_file);
                }
                Ok(None) => {
                    skipped_files += 1;
                }
                Err(err) => {
                    warn!("Error processing file {}: {}", file_path.display(), err);
                    errors.push(err);
                }
            }
        }

        progress_bar.finish_with_message("Scan completed");

        let duration = start_time.elapsed();
        
        info!(
            "Scan completed: {} media files found, {} skipped, {} errors, {:.2} MB total, took {:.2}s",
            media_files.len(),
            skipped_files,
            errors.len(),
            total_size as f64 / 1_048_576.0,
            duration.as_secs_f64()
        );

        Ok(ScanResults {
            files: media_files,
            total_files_found: media_files.len() + skipped_files,
            total_size,
            skipped_files,
            errors,
            duration,
        })
    }

    async fn discover_files(&self, root_path: &Path) -> Result<Vec<PathBuf>, ScanError> {
        let mut discovered_files = Vec::new();
        
        let walker = if self.options.recursive {
            WalkDir::new(root_path)
        } else {
            WalkDir::new(root_path).max_depth(1)
        };

        for entry in walker.into_iter() {
            match entry {
                Ok(entry) => {
                    let path = entry.path();
                    
                    // Skip directories
                    if path.is_dir() {
                        continue;
                    }

                    // Check ignore patterns
                    if self.should_ignore_file(path) {
                        debug!("Ignoring file due to pattern: {}", path.display());
                        continue;
                    }

                    // Check if it's a media file
                    let media_type = MediaType::from_path(path);
                    if media_type.is_supported() && self.options.type_filter.matches(&media_type) {
                        discovered_files.push(path.to_path_buf());
                    }
                }
                Err(err) => {
                    warn!("Error walking directory: {}", err);
                }
            }
        }

        Ok(discovered_files)
    }

    async fn process_file(&self, path: &Path) -> Result<Option<MediaFile>, ScanError> {
        debug!("Processing file: {}", path.display());

        // Get file metadata
        let metadata = match fs::metadata(path).await {
            Ok(metadata) => metadata,
            Err(err) => {
                return Err(ScanError::FileAccess {
                    path: path.to_string_lossy().to_string(),
                    error: err.to_string(),
                });
            }
        };

        let size = metadata.len();
        let modified = metadata.modified().unwrap_or(SystemTime::UNIX_EPOCH);

        // Check file size constraints
        if let Some(max_size) = self.options.max_file_size {
            if size > max_size {
                debug!("Skipping file {} - too large ({} bytes)", path.display(), size);
                return Ok(None);
            }
        }

        if let Some(min_size) = self.options.min_file_size {
            if size < min_size {
                debug!("Skipping file {} - too small ({} bytes)", path.display(), size);
                return Ok(None);
            }
        }

        // Determine media type
        let media_type = MediaType::from_path(path);
        if !media_type.is_supported() {
            return Ok(None);
        }

        // Compute hash if requested
        let hash = if self.options.compute_hashes {
            Some(self.compute_file_hash(path).await?)
        } else {
            None
        };

        Ok(Some(MediaFile {
            path: path.to_path_buf(),
            media_type,
            size,
            modified,
            hash,
            scan_time: SystemTime::now(),
        }))
    }

    async fn compute_file_hash(&self, path: &Path) -> Result<String, ScanError> {
        let contents = fs::read(path).await.map_err(|err| ScanError::FileAccess {
            path: path.to_string_lossy().to_string(),
            error: err.to_string(),
        })?;

        let mut hasher = Sha256::new();
        hasher.update(&contents);
        let result = hasher.finalize();
        
        Ok(format!("{:x}", result))
    }

    fn should_ignore_file(&self, path: &Path) -> bool {
        let file_name = path.file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("");

        // Check against ignore patterns
        for pattern in &self.ignore_patterns {
            if self.matches_pattern(file_name, pattern) {
                return true;
            }
        }

        // Check for hidden files (start with .)
        if file_name.starts_with('.') && self.ignore_patterns.contains(".*") {
            return true;
        }

        false
    }

    fn matches_pattern(&self, file_name: &str, pattern: &str) -> bool {
        // Simple pattern matching - could be enhanced with glob patterns
        if pattern == ".*" {
            return file_name.starts_with('.');
        }
        
        file_name == pattern
    }
}

pub async fn scan_directory_simple<P: AsRef<Path>>(
    path: P,
    recursive: bool,
    type_filter: MediaTypeFilter,
) -> Result<ScanResults, SyrinxError> {
    let options = ScanOptions {
        recursive,
        type_filter,
        ..Default::default()
    };
    
    let scanner = Scanner::new(options);
    scanner.scan_directory(path).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;
    use std::fs::File;
    use std::io::Write;

    #[tokio::test]
    async fn test_scanner_empty_directory() {
        let temp_dir = TempDir::new().unwrap();
        let scanner = Scanner::new(ScanOptions::default());
        
        let results = scanner.scan_directory(temp_dir.path()).await.unwrap();
        assert_eq!(results.files.len(), 0);
        assert_eq!(results.skipped_files, 0);
    }

    #[tokio::test]
    async fn test_scanner_with_media_files() {
        let temp_dir = TempDir::new().unwrap();
        
        // Create test files
        let jpg_path = temp_dir.path().join("test.jpg");
        let png_path = temp_dir.path().join("test.png");
        let txt_path = temp_dir.path().join("test.txt");
        
        File::create(&jpg_path).unwrap().write_all(b"fake jpg content").unwrap();
        File::create(&png_path).unwrap().write_all(b"fake png content").unwrap();
        File::create(&txt_path).unwrap().write_all(b"text file").unwrap();
        
        let scanner = Scanner::new(ScanOptions::default());
        let results = scanner.scan_directory(temp_dir.path()).await.unwrap();
        
        // Should find 2 media files, skip 1 text file
        assert_eq!(results.files.len(), 2);
        
        let paths: Vec<_> = results.files.iter().map(|f| &f.path).collect();
        assert!(paths.contains(&&jpg_path));
        assert!(paths.contains(&&png_path));
    }

    #[tokio::test]
    async fn test_media_type_filtering() {
        let temp_dir = TempDir::new().unwrap();
        
        let jpg_path = temp_dir.path().join("test.jpg");
        let mp4_path = temp_dir.path().join("test.mp4");
        
        File::create(&jpg_path).unwrap().write_all(b"fake jpg").unwrap();
        File::create(&mp4_path).unwrap().write_all(b"fake mp4").unwrap();
        
        let options = ScanOptions {
            type_filter: MediaTypeFilter::Images,
            ..Default::default()
        };
        let scanner = Scanner::new(options);
        let results = scanner.scan_directory(temp_dir.path()).await.unwrap();
        
        // Should only find the image
        assert_eq!(results.files.len(), 1);
        assert_eq!(results.files[0].path, jpg_path);
    }

    #[test]
    fn test_ignore_patterns() {
        let scanner = Scanner::new(ScanOptions::default());
        
        assert!(scanner.should_ignore_file(Path::new(".hidden")));
        assert!(scanner.should_ignore_file(Path::new("Thumbs.db")));
        assert!(scanner.should_ignore_file(Path::new(".DS_Store")));
        assert!(!scanner.should_ignore_file(Path::new("normal_file.jpg")));
    }
}