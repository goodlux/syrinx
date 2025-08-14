use crate::{Result, Config, scanner::Scanner, media_types::MediaType, metadata::MetadataExtractor, graph::KnowledgeGraph};
use std::path::PathBuf;
use indicatif::{ProgressBar, ProgressStyle};
use tracing::{info, warn, error};

pub async fn execute(
    path: PathBuf,
    recursive: bool,
    types: Option<String>,
    config: &Config,
) -> Result<()> {
    info!("Starting scan of directory: {}", path.display());
    
    // Parse media types filter
    let media_types = if let Some(types_str) = types {
        types_str.split(',')
            .filter_map(|t| match t.trim().to_lowercase().as_str() {
                "image" => Some(MediaType::Image),
                "video" => Some(MediaType::Video),
                "audio" => Some(MediaType::Audio),
                "all" => None, // None means scan all types
                _ => {
                    warn!("Unknown media type: {}", t);
                    None
                }
            })
            .collect::<Vec<_>>()
    } else {
        vec![] // Empty means scan all types
    };
    
    // Create scanner
    let scanner = Scanner::new(config.scanner.clone());
    
    // Set up progress bar
    let pb = ProgressBar::new_spinner();
    pb.set_style(
        ProgressStyle::default_spinner()
            .template("{spinner:.green} {msg} [{elapsed_precise}] {pos} files found")
            .unwrap()
    );
    pb.set_message("Scanning for media files...");
    
    // Scan directory
    let files = scanner.scan_directory(&path, recursive).await?;
    
    // Filter by media type if specified
    let filtered_files = if media_types.is_empty() {
        files
    } else {
        files.into_iter()
            .filter(|f| media_types.contains(&f.file_type))
            .collect()
    };
    
    pb.finish_with_message(format!("Found {} media files", filtered_files.len()));
    
    if filtered_files.is_empty() {
        info!("No media files found in {}", path.display());
        return Ok(());
    }
    
    // Extract metadata
    info!("Extracting metadata from {} files...", filtered_files.len());
    let metadata_pb = ProgressBar::new(filtered_files.len() as u64);
    metadata_pb.set_style(
        ProgressStyle::default_bar()
            .template("{spinner:.green} [{bar:40.cyan/blue}] {pos}/{len} {msg}")
            .unwrap()
            .progress_chars("#>-")
    );
    
    let extractor = MetadataExtractor::new(config.metadata.cache_metadata);
    let mut metadata_results = Vec::new();
    
    for file in &filtered_files {
        metadata_pb.set_message(format!("Processing: {}", file.path.file_name().unwrap_or_default().to_string_lossy()));
        
        match extractor.extract(&file).await {
            Ok(metadata) => {
                metadata_results.push((file.clone(), metadata));
            }
            Err(e) => {
                warn!("Failed to extract metadata from {:?}: {}", file.path, e);
            }
        }
        
        metadata_pb.inc(1);
    }
    
    metadata_pb.finish_with_message(format!("Extracted metadata from {} files", metadata_results.len()));
    
    // Initialize knowledge graph
    info!("Initializing knowledge graph...");
    let db_path = config.database.path.clone();
    let graph = KnowledgeGraph::new(&db_path)?;
    
    // Add files and metadata to graph
    info!("Adding {} files to knowledge graph...", metadata_results.len());
    let graph_pb = ProgressBar::new(metadata_results.len() as u64);
    graph_pb.set_style(
        ProgressStyle::default_bar()
            .template("{spinner:.green} [{bar:40.cyan/blue}] {pos}/{len} {msg}")
            .unwrap()
            .progress_chars("#>-")
    );
    
    for (file, metadata) in &metadata_results {
        graph_pb.set_message(format!("Adding: {}", file.path.file_name().unwrap_or_default().to_string_lossy()));
        
        if let Err(e) = graph.add_media_file(file, metadata) {
            error!("Failed to add file to graph: {}", e);
        }
        
        graph_pb.inc(1);
    }
    
    graph_pb.finish_with_message("Knowledge graph updated");
    
    // Print summary
    println!("\n📊 Scan Summary:");
    println!("  📁 Directory: {}", path.display());
    println!("  🔍 Files found: {}", filtered_files.len());
    println!("  ✅ Metadata extracted: {}", metadata_results.len());
    println!("  🧠 Added to knowledge graph: {}", metadata_results.len());
    
    // Show file type breakdown
    let mut image_count = 0;
    let mut video_count = 0;
    let mut audio_count = 0;
    
    for file in &filtered_files {
        match file.file_type {
            MediaType::Image => image_count += 1,
            MediaType::Video => video_count += 1,
            MediaType::Audio => audio_count += 1,
        }
    }
    
    println!("\n📈 File Types:");
    if image_count > 0 { println!("  🖼️  Images: {}", image_count); }
    if video_count > 0 { println!("  🎬 Videos: {}", video_count); }
    if audio_count > 0 { println!("  🎵 Audio: {}", audio_count); }
    
    info!("Scan completed successfully");
    Ok(())
}