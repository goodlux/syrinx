use clap::Parser;
use std::path::PathBuf;
use walkdir::WalkDir;
use indicatif::{ProgressBar, ProgressStyle};

#[derive(Parser)]
#[command(name = "syrinx")]
#[command(about = "Media knowledge graph system", long_about = None)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(clap::Subcommand)]
enum Commands {
    /// Scan directory for media files
    Scan {
        /// Directory to scan
        path: PathBuf,
        
        /// Recursive scan
        #[arg(short, long, default_value = "true")]
        recursive: bool,
        
        /// File types (image, video, audio, all)
        #[arg(short, long, default_value = "all")]
        types: String,
    },
    /// Query the knowledge graph
    Query {
        /// SPARQL query
        query: String,
    },
    /// Start GraphQL server
    Serve {
        #[arg(short, long, default_value = "4000")]
        port: u16,
    },
    /// Start SPARQL endpoint
    Endpoint {
        #[arg(short, long, default_value = "7777")]
        port: u16,
    },
    /// Show status
    Status,
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Initialize logging
    tracing_subscriber::fmt::init();
    
    let cli = Cli::parse();
    
    match cli.command {
        Commands::Scan { path, recursive, types } => {
            println!("🔍 Scanning directory: {}", path.display());
            
            // Set up progress bar
            let pb = ProgressBar::new_spinner();
            pb.set_style(
                ProgressStyle::default_spinner()
                    .template("{spinner:.green} {msg} [{elapsed_precise}] {pos} files found")
                    .unwrap()
            );
            pb.set_message("Scanning for media files...");
            
            // Define media extensions
            let image_exts = vec!["jpg", "jpeg", "png", "gif", "bmp", "tiff", "tif", "webp", "heic", "avif", 
                                  "raw", "cr2", "nef", "arw", "dng", "raf", "orf"];
            let video_exts = vec!["mp4", "avi", "mov", "mkv", "webm", "flv", "wmv", "m4v", "3gp"];
            let audio_exts = vec!["mp3", "flac", "wav", "aac", "ogg", "m4a", "wma", "opus"];
            
            let extensions: Vec<&str> = match types.as_str() {
                "image" => image_exts.clone(),
                "video" => video_exts.clone(),
                "audio" => audio_exts.clone(),
                _ => {
                    // Combine all
                    let mut all = Vec::new();
                    all.extend(image_exts.clone());
                    all.extend(video_exts.clone());
                    all.extend(audio_exts.clone());
                    all
                }
            };
            
            let mut count = 0;
            let mut image_count = 0;
            let mut video_count = 0;
            let mut audio_count = 0;
            
            let walker = if recursive {
                WalkDir::new(path.clone())
            } else {
                WalkDir::new(path.clone()).max_depth(1)
            };
            
            for entry in walker.into_iter().filter_map(|e| e.ok()) {
                if let Some(ext) = entry.path().extension() {
                    let ext_str = ext.to_string_lossy().to_lowercase();
                    if extensions.contains(&ext_str.as_str()) {
                        count += 1;
                        pb.set_position(count);
                        
                        // Count by type
                        if image_exts.contains(&ext_str.as_str()) {
                            image_count += 1;
                        } else if video_exts.contains(&ext_str.as_str()) {
                            video_count += 1;
                        } else if audio_exts.contains(&ext_str.as_str()) {
                            audio_count += 1;
                        }
                    }
                }
            }
            
            pb.finish_with_message(format!("Found {} media files", count));
            
            println!("\n📊 Scan Summary:");
            println!("  📁 Directory: {}", path.display());
            println!("  🔍 Total files found: {}", count);
            if image_count > 0 { println!("  🖼️  Images: {}", image_count); }
            if video_count > 0 { println!("  🎬 Videos: {}", video_count); }
            if audio_count > 0 { println!("  🎵 Audio: {}", audio_count); }
        }
        
        Commands::Query { query } => {
            println!("Executing query: {}", query);
            println!("⚠️  Knowledge graph functionality not yet connected");
            println!("    The full implementation exists in src/query/ but needs compilation fixes");
        }
        
        Commands::Serve { port } => {
            println!("Starting GraphQL server on port {}", port);
            println!("⚠️  GraphQL server not yet connected");
            println!("    The full implementation exists in src/server/ but needs compilation fixes");
        }
        
        Commands::Endpoint { port } => {
            println!("Starting SPARQL endpoint on port {}", port);
            println!("⚠️  SPARQL endpoint not yet connected");
            println!("    The full implementation exists in src/sparql_endpoint/ but needs compilation fixes");
        }
        
        Commands::Status => {
            println!("🚀 Syrinx Status");
            println!("================");
            println!("Version: 0.1.0");
            println!("Database: Not initialized (OxiGraph integration pending)");
            println!("\n📦 Available Features:");
            println!("  ✅ File scanning (working)");
            println!("  🔧 Metadata extraction (rexiv2 installed, integration pending)");
            println!("  🔧 Knowledge graph (OxiGraph modules exist, compilation fixes needed)");
            println!("  🔧 GraphQL API (async-graphql modules exist, compilation fixes needed)");
            println!("  🔧 SPARQL endpoint (modules exist, compilation fixes needed)");
            println!("\n💡 The full implementation exists in src/ but needs some dependency fixes to compile");
        }
    }
    
    Ok(())
}