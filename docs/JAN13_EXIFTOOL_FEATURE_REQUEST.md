# ExifTool Integration Feature Request

## Executive Summary
Replace rexiv2/libexiv2 with ExifTool for metadata extraction to gain comprehensive format support and deeper metadata extraction capabilities.

## Why ExifTool?

### Current Limitations with rexiv2/libexiv2
- **Limited format support** (~30 formats vs ExifTool's 250+)
- **Poor video metadata** extraction
- **Missing manufacturer-specific tags** (camera makers' proprietary EXIF)
- **No document metadata** (PDF, Office docs)
- **Incomplete RAW support** for newer camera formats

### ExifTool Advantages
1. **Industry Standard**: Used by Adobe, Google Photos, major DAM systems
2. **Comprehensive Coverage**: 250+ file formats, 26,000+ tags
3. **Active Development**: Continuously updated with new camera/format support
4. **Unified Interface**: Same metadata structure across all formats
5. **Deep Extraction**: Gets embedded thumbnails, preview images, maker notes
6. **Video Excellence**: Full support for MP4, MOV, MKV metadata atoms

## Proposed Two-Stage Scanning Architecture

### Stage 1: Fast Filesystem Scan (NFO data)
```rust
// Quick scan using filesystem metadata only
async fn stage1_filesystem_scan(path: &Path) -> Vec<FileSystemEntry> {
    // Use walkdir or similar for fast traversal
    // Collect: path, size, modified time, created time
    // Check against last scan timestamp
    // Build list of new/modified files
}
```

**Optimizations**:
- Use `notify` crate for filesystem watching
- Store last scan timestamp and only check modified files
- Use filesystem metadata (stat) instead of opening files
- Could use OS-specific tools:
  - Linux: `inotify` events
  - macOS: `FSEvents` API
  - Windows: `ReadDirectoryChangesW`

### Stage 2: Deep Metadata Extraction (ExifTool)
```rust
// Detailed metadata extraction for selected files
async fn stage2_metadata_extraction(files: Vec<FileSystemEntry>) -> Vec<MediaMetadata> {
    // Use ExifTool in stay-open mode for batch processing
    // Extract comprehensive metadata
    // Can be filtered by media type
}
```

### Parallel Processing Strategy
```rust
// Both stages can run in parallel using channels
let (fs_tx, fs_rx) = mpsc::channel();
let (meta_tx, meta_rx) = mpsc::channel();

// Stage 1: Filesystem scanner (fast)
tokio::spawn(async move {
    for entry in scan_filesystem() {
        fs_tx.send(entry).await;
    }
});

// Stage 2: Metadata extractor (slower, but parallel)
tokio::spawn(async move {
    let mut exiftool = ExifTool::new_stay_open();
    while let Some(file) = fs_rx.recv().await {
        if file.is_new_or_modified() {
            let metadata = exiftool.extract(&file.path).await;
            meta_tx.send(metadata).await;
        }
    }
});
```

## Benefits of Two-Stage Approach

1. **Fast Initial Results**: Users see file listing immediately
2. **Selective Processing**: Can choose which files need metadata extraction
3. **Incremental Updates**: Only process new/modified files
4. **Resource Management**: Can throttle metadata extraction
5. **Progress Visibility**: Two progress bars (files found vs metadata extracted)

## Implementation Requirements

### Dependencies
```toml
# Cargo.toml additions
exiftool = "0.1"  # or custom wrapper
notify = "6.0"    # filesystem watching
```

### ExifTool Installation
```bash
# macOS
brew install exiftool

# Linux
apt-get install libimage-exiftool-perl

# Windows
# Download from https://exiftool.org
```

## Metadata Mapping Example

ExifTool JSON output maps well to RDF triples:
```json
{
  "FileName": "IMG_001.jpg",
  "FileSize": "5.2 MB",
  "MIMEType": "image/jpeg",
  "Make": "Canon",
  "Model": "EOS R5",
  "LensModel": "RF 24-70mm F2.8L IS USM",
  "GPS": {
    "Latitude": 37.7749,
    "Longitude": -122.4194
  }
}
```

Maps to:
```turtle
<file:IMG_001.jpg> a syrinx:ImageFile ;
    nfo:fileName "IMG_001.jpg" ;
    nfo:fileSize "5.2 MB" ;
    exif:make "Canon" ;
    exif:model "EOS R5" ;
    exif:lens "RF 24-70mm F2.8L IS USM" ;
    geo:lat 37.7749 ;
    geo:long -122.4194 .
```

## Performance Considerations

- **Stay-Open Mode**: ExifTool can run as daemon, avoiding startup overhead
- **Batch Processing**: Send multiple files at once
- **JSON Output**: Parse once, use everywhere
- **Caching**: Store extracted metadata to avoid re-processing

## Migration Path

1. Keep rexiv2 as fallback
2. Implement ExifTool wrapper module
3. Add configuration option to choose extractor
4. Benchmark both on sample datasets
5. Gradually transition to ExifTool as primary

---

# Appendix: Porting ExifTool to Rust

## The Challenge of Auto-Porting ExifTool

ExifTool is ~70,000 lines of Perl code with 20+ years of accumulated knowledge about proprietary file formats, undocumented maker notes, and edge cases.

### Complexity Factors

1. **Reverse-Engineered Formats**: Much of ExifTool's value is in reverse-engineered proprietary formats
2. **Heuristic Rules**: Thousands of if-then rules for handling quirks
3. **Binary Parsing**: Complex bit-level operations for reading binary formats
4. **Dynamic Perl**: Heavy use of Perl's dynamic features (eval, symbolic refs)
5. **Accumulated Knowledge**: Comments and workarounds for specific camera firmware bugs

### Tools Needed for Auto-Porting

#### 1. AST-Level Translation
```rust
// Would need a Perl-to-Rust transpiler
perl_ast -> intermediate_representation -> rust_ast
```

Tools that might help:
- **PPI** (Perl Parsing Interface) to parse Perl
- **syn** crate to generate Rust AST
- Custom IR to bridge between them

#### 2. Pattern Matching for Common Constructs
```perl
# Perl hash tables -> Rust HashMap
my %tags = ( 0x0001 => 'Make', 0x0002 => 'Model' );

# Becomes:
let mut tags: HashMap<u16, &str> = HashMap::new();
tags.insert(0x0001, "Make");
tags.insert(0x0002, "Model");
```

#### 3. Binary Format Description Language
Many formats could be described declaratively:
```rust
// Using something like nom or binrw
#[derive(BinRead)]
struct ExifHeader {
    #[br(magic = b"Exif\0\0")]
    marker: [u8; 6],
    endianness: u16,
    #[br(count = tag_count)]
    tags: Vec<ExifTag>,
}
```

#### 4. Test Suite Translation
ExifTool has extensive test files - these would be crucial:
```rust
// Auto-generate tests from ExifTool's test suite
#[test]
fn test_canon_maker_notes() {
    let metadata = extract("canon_eos_r5.cr2");
    assert_eq!(metadata.get("Make"), "Canon");
    // ... thousands more assertions
}
```

### Realistic Approach: Hybrid Strategy

Instead of full auto-port, a hybrid approach might work:

1. **Core Parser in Rust**: Implement common formats (JPEG, PNG, MP4)
2. **FFI to Perl ExifTool**: For complex/rare formats
3. **Gradual Migration**: Port one format at a time
4. **Community Effort**: Like how `pdf-rs` is slowly replacing `pdfium`

### Estimated Effort

- **Full Manual Port**: 2-3 years for experienced team
- **Auto-Translation Tool**: 6-12 months to build tool, then 6+ months debugging output
- **Hybrid Approach**: 3-6 months for useful subset

### Existing Rust Alternatives

Rather than porting ExifTool, these provide subsets:
- **kamadak-exif**: Pure Rust, JPEG/TIFF only
- **rexif**: Pure Rust, basic EXIF
- **mp4parse**: Mozilla's MP4 metadata parser
- **image-rs**: Basic metadata in image crate

### Why It Hasn't Been Done

1. **ExifTool works**: Cross-platform, fast enough, well-tested
2. **Maintenance burden**: Would need to track ExifTool updates
3. **Diminishing returns**: 80% of use cases need 20% of features
4. **Binary dependency acceptable**: Many Rust projects wrap C/C++ libraries

## Recommendation

For Syrinx, wrapping ExifTool is the pragmatic choice. A pure Rust implementation would be a massive undertaking that wouldn't provide immediate value over the existing, battle-tested ExifTool.

The two-stage scanning approach with filesystem metadata + selective ExifTool extraction provides the best balance of performance and completeness.