# Syrinx: Rust Media Knowledge Graph System
## Complete Development Specification & Task Breakdown

### Project Overview
Syrinx is a high-performance Rust-based media metadata extraction and knowledge graph system that creates semantic relationships from media file metadata using ontologies and reasoning.

---

## Architecture Overview

```
Media Files → Metadata Extraction → Knowledge Graph → External Reasoners (via SPARQL)
     ↓              ↓                    ↓                      ↓
  File Scan     rexiv2               OxiGraph              HermiT/Pellet/ELK
                                   (RDF Store)              (via port 1978)
                                        ↓
                                  GraphQL API → LLMs/MCP/Web UI
```

### Technology Stack
- **Language**: Rust
- **CLI Framework**: clap
- **Knowledge Graph**: OxiGraph (native Rust)
- **File Operations**: walkdir, tokio
- **Metadata Extraction**: rexiv2 (native Rust bindings to libexiv2)
- **Ontology Loading**: sophia RDF toolkit
- **External Reasoning**: SPARQL endpoint for external reasoners
- **GraphQL Server**: async-graphql + axum
- **Serialization**: serde, sophia
- **Configuration**: config, toml
- **HTTP Client**: reqwest
- **Database**: OxiGraph embedded store

---

## Task Breakdown for Claude Code Agents

### 🏗️ **Task 1: Project Foundation & CLI Structure**
**Estimated Complexity**: Beginner
**Files to Create**: 
- `Cargo.toml`
- `src/main.rs`
- `src/cli.rs`

**Requirements**:
- Set up Cargo workspace with proper dependencies
- Create CLI with clap supporting subcommands: `scan`, `query`, `serve`, `endpoint`
- Basic argument parsing for directory paths and query strings
- Error handling framework
- Logging setup with tracing

**Dependencies to Include**:
```toml
clap = { version = "4.0", features = ["derive"] }
tokio = { version = "1.0", features = ["full"] }
anyhow = "1.0"
tracing = "0.1"
tracing-subscriber = "0.3"
walkdir = "2.0"
serde = { version = "1.0", features = ["derive"] }
oxigraph = "0.3"
rexiv2 = "0.10"
sophia = { version = "0.8", features = ["xml", "turtle"] }
chrono = { version = "0.4", features = ["serde"] }
uuid = { version = "1.0", features = ["v4"] }
async-graphql = "7.0"
axum = "0.7"
tower = "0.4"
tower-http = { version = "0.5", features = ["cors", "fs"] }
reqwest = { version = "0.11", features = ["json"] }
config = "0.13"
indicatif = "0.17"  # Progress bars
thiserror = "1.0"
futures = "0.3"
mime_guess = "2.0"
sha2 = "0.10"  # File hashing for deduplication
regex = "1.0"
```

---

### 📁 **Task 2: File System Scanner**
**Estimated Complexity**: Beginner-Intermediate
**Files to Create**: 
- `src/scanner.rs`
- `src/media_types.rs`

**Requirements**:
- Recursive directory scanning with walkdir
- Media file type detection with comprehensive format support:
  - **Images**: jpg, jpeg, png, tiff, tif, gif, bmp, webp, heic, avif
  - **RAW Images**: cr2, nef, arw, dng, raf, orf, rw2, pef, srw, x3f, 3fr, fff, iiq, k25, kdc, mef, mos, mrw, nrw, ptx, r3d, rwl, sr2, srf
  - **Video**: mp4, avi, mov, mkv, webm, flv, wmv, m4v, 3gp, asf, f4v, m2ts, mts, ts, vob, ogv
  - **RAW Video**: r3d, braw, cdx, mlv, dng (video), prores, dnxhd
  - **Audio**: mp3, flac, wav, aac, ogg, m4a, wma, opus, ape, aiff, au, ra, amr, 3ga, mka
  - **Lossless Audio**: flac, alac, ape, wv, tta, tak
- File metadata collection (size, modified time, path)
- Progress reporting for large directories
- Configurable file extension filtering
- Async file operations where beneficial

**Key Functions**:
```rust
pub struct MediaFile {
    pub path: PathBuf,
    pub file_type: MediaType,
    pub size: u64,
    pub modified: SystemTime,
}

pub async fn scan_directory(path: &Path) -> Result<Vec<MediaFile>, ScanError>
```

---

### 🔧 **Task 3: Metadata Extraction Engine**
**Estimated Complexity**: Intermediate
**Files to Create**:
- `src/metadata/mod.rs`
- `src/metadata/rexiv2_extractor.rs`
- `src/metadata/parser.rs`
- `src/metadata/normalizer.rs`

**Requirements**:
- Native Rust metadata extraction using rexiv2
- Support for EXIF, XMP, IPTC metadata formats
- Metadata normalization and cleaning
- Error handling for corrupted/unsupported files
- Batch processing optimization
- Metadata caching to avoid re-extraction
- Format-specific handling (JPEG, TIFF, RAW, etc.)

**Key Functions**:
```rust
use rexiv2::Metadata;
use chrono::{DateTime, Utc};

pub struct MetadataExtractor {
    cache_enabled: bool,
}

pub struct MediaMetadata {
    pub file_path: PathBuf,
    pub exif_data: HashMap<String, String>,
    pub xmp_data: HashMap<String, String>,
    pub iptc_data: HashMap<String, String>,
    pub extracted_at: DateTime<Utc>,
    pub file_format: String,
}

impl MetadataExtractor {
    pub fn new(cache_enabled: bool) -> Self
    pub async fn extract(&self, file: &MediaFile) -> Result<MediaMetadata, ExtractionError>
    pub async fn extract_batch(&self, files: &[MediaFile]) -> Vec<Result<MediaMetadata, ExtractionError>>
    fn extract_rexiv2_metadata(&self, path: &Path) -> Result<MediaMetadata, ExtractionError>
    fn normalize_metadata(&self, raw_metadata: &Metadata) -> HashMap<String, String>
}
```

---

### 🧠 **Task 4: Ontology Management System**
**Estimated Complexity**: Intermediate
**Files to Create**:
- `src/ontology/mod.rs`
- `src/ontology/loader.rs`
- `src/ontology/combiner.rs`
- `src/ontology/mapper.rs`
- `ontologies/dublin_core.owl`
- `ontologies/exif.owl`
- `ontologies/adobe_xmp.owl`
- `ontologies/iptc.owl`
- `ontologies/ebu_core.owl`
- `ontologies/nepomuk_nfo.owl`
- `ontologies/syrinx_bridge.owl`

**Requirements**:
- Load OWL ontology files using sophia RDF toolkit
- Parse and validate ontology structures
- Create Syrinx bridge ontology that unifies the seven core ontologies
- Map metadata fields to ontology concepts
- Ontology merging and conflict resolution
- Convert parsed ontologies to RDF triples for OxiGraph storage

**Key Functions**:
```rust
use sophia::api::graph::Graph;
use sophia::turtle::parser::turtle;
use sophia::xml::parser::RdfXmlParser;

pub struct OntologyManager {
    ontology_files: Vec<PathBuf>,
    loaded_ontologies: HashMap<String, LightGraph>,
    unified_graph: LightGraph,
}

pub struct MetadataMapper {
    ontology_manager: Arc<OntologyManager>,
    property_mappings: HashMap<String, NamedNode>,
}

impl OntologyManager {
    pub fn new(ontology_dir: &Path) -> Result<Self, OntologyError>
    pub fn load_all_ontologies(&mut self) -> Result<(), OntologyError>
    pub fn create_unified_ontology(&mut self) -> Result<(), OntologyError>
    pub fn export_to_oxigraph(&self, graph: &KnowledgeGraph) -> Result<(), OntologyError>
}

impl MetadataMapper {
    pub fn new(ontology_manager: Arc<OntologyManager>) -> Self
    pub fn map_metadata_to_triples(&self, metadata: &MediaMetadata) -> Result<Vec<Triple>, MappingError>
    pub fn resolve_property_uri(&self, metadata_key: &str) -> Option<NamedNode>
}
```

---

### 📊 **Task 5: Knowledge Graph Engine**
**Estimated Complexity**: Intermediate-Advanced
**Files to Create**:
- `src/graph/mod.rs`
- `src/graph/store.rs`
- `src/graph/builder.rs`
- `src/graph/queries.rs`

**Requirements**:
- OxiGraph integration and database management
- Multiple named graphs: files, metadata, system_unified
- RDF triple generation from metadata
- SPARQL query execution
- Graph serialization/deserialization
- Transaction support for batch operations
- Graph statistics and health monitoring

**Key Functions**:
```rust
pub struct KnowledgeGraph {
    store: Store,
    files_graph: NamedNodeRef,
    metadata_graph: NamedNodeRef,
    system_unified_graph: NamedNodeRef,
}

impl KnowledgeGraph {
    pub fn new(db_path: &Path) -> Result<Self, GraphError>
    pub fn add_media_file(&self, file: &MediaFile, metadata: &MediaMetadata) -> Result<(), GraphError>
    pub fn execute_sparql(&self, query: &str) -> Result<QueryResults, GraphError>
    pub fn get_file_count(&self) -> Result<usize, GraphError>
}
```

---

### 🌐 **Task 6: SPARQL Endpoint Server**
**Estimated Complexity**: Beginner-Intermediate
**Files to Create**:
- `src/sparql_endpoint/mod.rs`
- `src/sparql_endpoint/server.rs`
- `src/sparql_endpoint/handlers.rs`

**Requirements**:
- Expose OxiGraph SPARQL endpoint over HTTP
- Support for external reasoners to connect directly
- Basic authentication and access control (optional)
- CORS support for web applications
- Query logging and monitoring
- Standards-compliant SPARQL 1.1 protocol

**Key Functions**:
```rust
pub struct SparqlEndpointServer {
    store: Arc<Store>,
    port: u16,
    enable_updates: bool,
}

impl SparqlEndpointServer {
    pub fn new(store: Arc<Store>, port: u16) -> Self
    pub async fn start(&self) -> Result<(), ServerError>
    pub fn create_router(&self) -> Router
    fn handle_sparql_query(&self, query: String) -> Result<String, QueryError>
    fn handle_sparql_update(&self, update: String) -> Result<(), UpdateError>
}
```

**External Reasoner Integration**:
- Reasoners can connect via standard SPARQL protocol
- No Docker complexity or data marshaling needed
- Examples: `curl -X POST http://localhost:1978/sparql -d "SELECT * WHERE { ?s ?p ?o }"`

---

### 🔍 **Task 7: GraphQL Server & Schema Generator**
**Estimated Complexity**: Intermediate-Advanced
**Files to Create**:
- `oxigraph-graphql/` (separate crate for reusability)
  - `Cargo.toml`
  - `src/lib.rs`
  - `src/schema_generator.rs`
  - `src/query_transformer.rs`
  - `src/resolver_generator.rs`
  - `src/type_mapping.rs`
  - `src/enriched_schema.rs`
- `src/server/mod.rs`
- `src/server/graphql_schema.rs`
- `src/server/resolvers.rs`
- `src/server/handlers.rs`

**Requirements**:
- **Separate Crate**: `oxigraph-graphql` inspired by GraphSPARQL research (SAC 2022)
- Auto-generate GraphQL schemas from OxiGraph ontologies using sophia
- Transform GraphQL queries to SPARQL queries and results back to GraphQL
- **Enriched GraphQL Schema** with directives for semantic mapping:
  - `@class(uri: "...")` - Map GraphQL type to RDF class
  - `@property(uri: "...")` - Map GraphQL field to RDF property  
  - `@context(datasource: "...")` - Specify SPARQL endpoint
  - `@datatype(uri: "...")` - Map to RDF datatype
- Support GraphQL enums, interfaces, unions (missing from HyperGraphQL)
- Advanced filtering with SPARQL filter expressions in GraphQL queries
- Query all graphs while generating schema from system unified graph
- Level-by-level query processing for deeply nested GraphQL queries
- HTTP server using axum framework with GraphQL endpoint
- CORS support and GraphQL playground/introspection

**Key Functions** (Based on GraphSPARQL Architecture):
```rust
// In oxigraph-graphql crate
use async_graphql::{Schema, Object, SimpleObject, Enum, dynamic::*};
use oxigraph::store::Store;
use sophia::api::graph::Graph;

pub struct OxiGraphQLGenerator {
    store: Arc<Store>,
    system_graph: NamedNode,
    config: GeneratorConfig,
}

pub struct GeneratedSchema {
    pub schema: Schema<DynamicQuery, DynamicMutation, EmptySubscription>,
    pub type_mappings: HashMap<String, String>,
    pub enriched_directives: EnrichedDirectives,
}

pub struct QueryTransformer {
    store: Arc<Store>,
    schema_info: Arc<GeneratedSchema>,
}

impl OxiGraphQLGenerator {
    pub fn new(store: Arc<Store>, system_graph: NamedNode) -> Self
    
    pub async fn generate_schema(&self) -> Result<GeneratedSchema, SchemaError> {
        // Read ontologies from system graph using sophia
        // Generate GraphQL types from RDF classes with proper interfaces/unions
        // Add enriched directives for semantic mapping
        // Create resolvers that transform to SPARQL queries
        // Return complete schema with level-by-level query support
    }
    
    fn map_rdf_class_to_graphql_type(&self, class_uri: &str) -> Result<ObjectType, MappingError>
    fn map_rdf_property_to_graphql_field(&self, property_uri: &str) -> Result<Field, MappingError>
    fn generate_enriched_directives(&self) -> Result<EnrichedDirectives, DirectiveError>
    fn support_graphql_abstractions(&self) -> Result<Vec<InterfaceType>, AbstractionError>
}

impl QueryTransformer {
    pub fn new(store: Arc<Store>, schema: Arc<GeneratedSchema>) -> Self
    
    pub async fn transform_graphql_to_sparql(&self, query: &str) -> Result<Vec<String>, TransformError> {
        // Parse GraphQL query with enriched directives
        // Generate level-by-level SPARQL CONSTRUCT queries
        // Handle advanced filtering with SPARQL filters
        // Support federated queries across multiple graphs
    }
    
    pub async fn transform_sparql_results_to_graphql(&self, results: Vec<QueryResult>) -> Result<Value, TransformError> {
        // Convert SPARQL results back to nested GraphQL JSON
        // Handle proper type mapping and scalar formatting
        // Support GraphQL enums, interfaces, unions
    }
    
    fn handle_advanced_filtering(&self, filter_expr: &str) -> Result<String, FilterError>
    fn process_nested_query_level(&self, level: usize, previous_results: &[String]) -> Result<QueryResult, QueryError>
}

// Enhanced GraphQL Query Extensions (like GraphSPARQL)
// Example: persons(filter: "bound(?name) && ?name='John'", offset: 10, limit: 20, require: ["name"])
```

**Research-Based Improvements**:
- **Level-by-level Processing**: Generate one SPARQL query per GraphQL nesting level (proven faster for deep queries)
- **Enriched Directives**: Semantic annotations without breaking GraphQL spec
- **Advanced Filtering**: SPARQL filter expressions embedded in GraphQL queries
- **Abstraction Support**: Proper GraphQL interfaces, enums, unions (missing from existing tools)
- **Performance Optimization**: Outperforms HyperGraphQL and Stardog for deeply nested queries

**Reusable Crate Design**:
- `oxigraph-graphql` implements GraphSPARQL-inspired architecture in Rust
- Configurable semantic mappings and query transformations
- Support for multiple SPARQL endpoints and federated queries
- Future: Publish to crates.io as first Rust implementation of GraphQL↔SPARQL transformation

---

### 🔍 **Task 8: SPARQL Query Engine** 
**Estimated Complexity**: Beginner-Intermediate
**Files to Create**:
- `src/query/mod.rs`
- `src/query/sparql.rs`
- `src/query/common_queries.rs`

**Requirements**:
- SPARQL query parsing and validation using OxiGraph
- Query result formatting (JSON, table, RDF)
- Pre-built common queries (find files by date, type, metadata)
- Query optimization hints
- Result pagination for large datasets
- Integration with CLI and GraphQL server

**Key Functions**:
```rust
pub struct QueryEngine {
    graph: Arc<KnowledgeGraph>,
}

pub enum QueryFormat {
    Json,
    Table,
    Turtle,
    NTriples,
}

pub struct CommonQueries;

impl QueryEngine {
    pub fn new(graph: Arc<KnowledgeGraph>) -> Self
    pub fn execute_sparql(&self, query: &str, format: QueryFormat) -> Result<String, QueryError>
    pub fn validate_sparql(&self, query: &str) -> Result<(), QueryError>
    pub fn format_results(&self, results: QueryResults, format: QueryFormat) -> String
}

impl CommonQueries {
    pub fn all_images() -> &'static str
    pub fn files_by_date_range(start: &str, end: &str) -> String
    pub fn files_with_metadata_property(property: &str, value: &str) -> String
    pub fn file_statistics() -> &'static str
    pub fn ontology_classes() -> &'static str
}
```

---

### 🎯 **Task 9: Integration & CLI Commands**
**Estimated Complexity**: Intermediate
**Files to Create**:
- `src/commands/mod.rs`
- `src/commands/scan.rs`
- `src/commands/query.rs`
- `src/commands/serve.rs`
- `src/commands/endpoint.rs`
- `src/commands/status.rs`
- `src/config.rs`

**Requirements**:
- Wire all components together into CLI commands
- Configuration file support (TOML format)
- Progress reporting and user feedback
- Proper error messages and help text
- Performance metrics and timing
- Command-specific logging levels
- Server management for GraphQL API and SPARQL endpoint

**CLI Implementation**:
```rust
#[derive(Parser)]
pub enum Commands {
    /// Scan directory for media files and extract metadata
    Scan {
        /// Directory path to scan
        path: PathBuf,
        /// Recursive scan (default: true)
        #[arg(long, default_value = "true")]
        recursive: bool,
        /// File types to scan (image, video, audio, all)
        #[arg(long, default_value = "all")]
        types: String,
    },
    /// Execute SPARQL query against knowledge graph
    Query {
        /// SPARQL query string
        query: String,
        /// Output format (json, table, turtle)
        #[arg(long, default_value = "table")]
        format: String,
    },
    /// Start GraphQL server for API access
    Serve {
        /// Port to bind server to
        #[arg(long, default_value = "4000")]
        port: u16,
        /// Enable GraphQL playground
        #[arg(long, default_value = "true")]
        playground: bool,
        /// Host to bind to
        #[arg(long, default_value = "localhost")]
        host: String,
    },
    /// Start SPARQL endpoint for external reasoners
    Endpoint {
        /// Port to bind SPARQL endpoint to
        #[arg(long, default_value = "7777")]
        port: u16,
        /// Enable SPARQL updates (INSERT/DELETE)
        #[arg(long, default_value = "false")]
        updates: bool,
        /// Host to bind to
        #[arg(long, default_value = "localhost")]
        host: String,
    },
    /// Show system status and statistics
    Status,
}

// syrinx scan /path/to/media
pub async fn scan_command(
    path: PathBuf, 
    recursive: bool, 
    types: String, 
    config: &Config
) -> Result<(), SyrinxError>

// syrinx query "SELECT ?s WHERE { ?s a :Image }"
pub async fn query_command(
    query: String, 
    format: String, 
    config: &Config
) -> Result<(), SyrinxError>

// syrinx serve --port 4000
pub async fn serve_command(
    port: u16, 
    host: String, 
    playground: bool, 
    config: &Config
) -> Result<(), SyrinxError>

// syrinx endpoint --port 7777
pub async fn endpoint_command(
    port: u16, 
    host: String, 
    updates: bool, 
    config: &Config
) -> Result<(), SyrinxError>

// syrinx status
pub async fn status_command(config: &Config) -> Result<(), SyrinxError>
```

---

### 🧪 **Task 10: Testing & Documentation**
**Estimated Complexity**: Intermediate
**Files to Create**:
- `tests/integration_tests.rs`
- `tests/test_data/` (sample media files)
- `README.md`
- `docs/` directory structure

**Requirements**:
- Unit tests for each module
- Integration tests with sample media files
- Performance benchmarks
- API documentation
- User guide and examples
- SPARQL endpoint setup instructions
- Contribution guidelines

---

### 📦 **Task 11: Packaging & Distribution**
**Estimated Complexity**: Beginner-Intermediate
**Files to Create**:
- `Dockerfile`
- `.github/workflows/ci.yml`
- `install.sh`
- Release configuration

**Requirements**:
- Cross-platform compilation
- Docker image for containerized deployment
- GitHub Actions for CI/CD
- Installation scripts
- Binary releases for major platforms
- Package manager integration (cargo, homebrew, etc.)

---

## Configuration System

### Default Configuration (`config/default.toml`):
```toml
[database]
path = "~/.syrinx/knowledge_graph.db"
backup_interval_hours = 24

[scanner]
parallel_jobs = 4
cache_metadata = true
supported_extensions = [
    # Images
    "jpg", "jpeg", "png", "tiff", "tif", "gif", "bmp", "webp", "heic", "avif",
    # RAW Images  
    "raw", "cr2", "nef", "arw", "dng", "raf", "orf", "rw2", "pef", "srw", "x3f", 
    "3fr", "fff", "iiq", "k25", "kdc", "mef", "mos", "mrw", "nrw", "ptx", "r3d", "rwl", "sr2", "srf",
    # Video  
    "mp4", "avi", "mov", "mkv", "webm", "flv", "wmv", "m4v", "3gp", "asf", "f4v", "m2ts", "mts", "ts", "vob", "ogv",
    # RAW Video
    "braw", "cdx", "mlv", "prores", "dnxhd",
    # Audio
    "mp3", "flac", "wav", "aac", "ogg", "m4a", "wma", "opus", "ape", "aiff", "au", "ra", "amr", "3ga", "mka",
    # Lossless Audio
    "alac", "wv", "tta", "tak"
]
ignore_patterns = [".*", "Thumbs.db", ".DS_Store"]

[ontology]
directory = "./ontologies"
auto_reload = true
validation_enabled = true

[sparql_endpoint]
default_port = 7777
enable_updates = false
query_timeout_seconds = 30

[server]
default_port = 4000
cors_enabled = true
playground_enabled = true
max_query_complexity = 100
rate_limit_per_minute = 60

[logging]
level = "info"
file = "~/.syrinx/syrinx.log"
console = true
```

### Error Handling Strategy (`src/error.rs`):
```rust
use thiserror::Error;

#[derive(Error, Debug)]
pub enum SyrinxError {
    #[error("Scanner error: {0}")]
    Scanner(#[from] ScanError),
    
    #[error("Metadata extraction error: {0}")]
    Metadata(#[from] MetadataError),
    
    #[error("Ontology error: {0}")]
    Ontology(#[from] OntologyError),
    
    #[error("Knowledge graph error: {0}")]
    Graph(#[from] GraphError),
    
    #[error("Server error: {0}")]
    Server(#[from] ServerError),
    
    #[error("Configuration error: {0}")]
    Config(#[from] config::ConfigError),
    
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
}

#[derive(Error, Debug)]
pub enum ScanError {
    #[error("Invalid directory path: {path}")]
    InvalidPath { path: String },
    
    #[error("Permission denied: {path}")]
    PermissionDenied { path: String },
    
    #[error("Unsupported file type: {extension}")]
    UnsupportedFileType { extension: String },
}

// Additional specific error types...
```

## Ontology Framework

### Updated Core Ontology Set (7+1):

```
1. Dublin Core       (basic metadata)
2. EXIF Ontology     (camera/device data) 
3. Adobe XMP         (professional workflow)
4. IPTC              (journalism/professional)
5. EBU Core          (technical media metadata)
6. Nepomuk NFO       (file system properties)
7. Syrinx Bridge     (unifying custom ontology)
```

### Graph Structure
- **Files Graph**: Contains file system information and basic file properties
- **Metadata Graph**: Contains extracted EXIF/metadata information
- **System Unified Graph**: Contains all seven ontologies merged together

## Media File Support & Performance Considerations
- **Images**: JPEG, PNG, TIFF, RAW formats (CR2, NEF, ARW, DNG, etc.)
- **Video**: MP4, AVI, MOV, MKV, WebM, etc.
- **Audio**: MP3, FLAC, WAV, AAC, OGG, etc.
- **Performance**: Parallel processing, metadata caching, incremental scans
- **Deduplication**: SHA-256 hashing to detect duplicate files
- **Large Collections**: Streaming processing for millions of files
- **Memory Management**: Bounded queues, backpressure handling

### Metadata Processing Pipeline
1. **Discovery**: Scan directory tree for supported media files
2. **Extraction**: Use rexiv2 to extract all available metadata
3. **Parsing**: Parse extracted metadata from rexiv2
4. **Mapping**: Map metadata to ontology concepts using sophia
5. **Storage**: Store in OxiGraph with proper ontological structure
6. **Indexing**: Update knowledge graph relationships

### Graph Architecture
- **Multiple Graphs**: Separate graphs for files vs. metadata vs. unified ontology
- **SPARQL Endpoint**: External reasoners connect directly via port 1978
- **GraphQL Layer**: Manual schema with resolvers querying OxiGraph

## Advanced Features & Future Considerations

### Performance Optimizations
- **Incremental Scanning**: Only process changed/new files
- **Parallel Processing**: Multi-threaded file scanning and metadata extraction
- **Metadata Caching**: Avoid re-extracting unchanged files
- **Database Optimizations**: Proper indexing, query optimization
- **Memory Management**: Streaming processing for large datasets

### Security & Privacy
- **Local-First**: No cloud dependencies, all data stays local
- **Access Control**: File system permissions respected
- **Audit Logging**: Track all operations for debugging
- **Data Integrity**: Checksums and validation

### Monitoring & Observability
- **Metrics**: File counts, processing times, error rates
- **Health Checks**: System status, database connectivity
- **Progress Reporting**: Real-time scan progress with indicatif
- **Performance Profiling**: Built-in benchmarking tools

### Extension Points
- **Plugin Architecture**: Custom metadata extractors
- **Custom Ontologies**: User-defined domain ontologies  
- **Export Formats**: Multiple serialization options
- **Integration Hooks**: Webhooks for external systems

### Deployment Options
- **Standalone Binary**: Single executable with embedded database
- **Docker Container**: Containerized deployment with volume mounts
- **Library Mode**: Embeddable Rust library for other applications
- **WASM Target**: Browser/edge deployment capabilities

## Development Order & Dependencies

1. **Start with Task 1** (Foundation) - establishes project structure
2. **Task 2** (Scanner) - core file discovery functionality
3. **Task 3** (Metadata) - data extraction pipeline
4. **Task 4** (Ontology) - knowledge representation
5. **Task 5** (Knowledge Graph) - data storage and retrieval
6. **Task 9** (Integration) - wire scan command together
7. **Task 8** (SPARQL Query) - add query functionality
8. **Task 7** (GraphQL Server) - API layer for integrations
9. **Task 6** (SPARQL Endpoint) - external reasoner integration
10. **Task 10** (Testing) - validation and quality assurance
11. **Task 11** (Packaging) - deployment and distribution

## Usage Examples

### CLI Usage:
```bash
# Scan media files
syrinx scan /home/user/photos --types image,video

# Query the knowledge graph
syrinx query "SELECT ?file ?date WHERE { ?file a :Image ; :dateCreated ?date }"

# Start GraphQL server
syrinx serve --port 4000 --host 0.0.0.0

# Start SPARQL endpoint for reasoners
syrinx endpoint --port 7777 --updates true

# Check system status
syrinx status
```

### External Reasoner Integration:
```bash
# External reasoners connect directly to SPARQL endpoint
curl -X POST http://localhost:7777/sparql \
  -H "Content-Type: application/sparql-query" \
  -d "SELECT ?s ?p ?o WHERE { ?s ?p ?o } LIMIT 10"

# Reasoners like HermiT, Pellet, ELK can connect via standard SPARQL protocol
# No Docker complexity needed in Syrinx!
```

### GraphQL Integration:
```graphql
# Query via GraphQL (for LLMs/MCP)
query GetPhotosFromLastWeek {
  mediaFiles(filter: "dateCreated > '2025-08-05'") {
    id
    path
    metadata {
      key
      value
    }
  }
}

# Trigger operations via mutations
mutation ScanNewPhotos {
  scanDirectory(path: "/home/user/new_photos") {
    filesFound
    duration
    errors
  }
}
```

### MCP Integration:
Once the GraphQL server is running, it can be easily wrapped as an MCP tool for Claude Desktop, providing seamless AI integration with your media knowledge graph.

## Success Criteria

### Functional Requirements
- [ ] Successfully scan media directories and extract metadata
- [ ] Store metadata in semantic knowledge graph with proper ontology mapping
- [ ] Execute SPARQL queries against the graph with sub-second response times
- [ ] Serve SPARQL endpoint for external reasoners on port 1978
- [ ] Serve GraphQL API for external integrations (LLMs, web UIs)
- [ ] Handle large media collections efficiently (100k+ files)
- [ ] Provide clear CLI interface and comprehensive error messages
- [ ] Support incremental updates and change detection

### Performance Requirements  
- [ ] Scan 10,000 images in under 5 minutes on modern hardware
- [ ] SPARQL query response time < 500ms for typical queries
- [ ] GraphQL API response time < 200ms for simple queries
- [ ] Memory usage < 1GB for 100k file collection
- [ ] Database size < 50MB for 100k files with full metadata

### Quality Requirements
- [ ] 90%+ test coverage across all modules
- [ ] Zero-panic policy in production code
- [ ] Comprehensive error handling with actionable messages
- [ ] Full API documentation with examples
- [ ] Cross-platform compatibility (Linux, macOS, Windows)
- [ ] Docker deployment with health checks

### Integration Requirements
- [ ] MCP tool compatibility for Claude Desktop
- [ ] GraphQL introspection and playground support
- [ ] SPARQL 1.1 protocol compliance for external reasoners
- [ ] CORS support for web applications
- [ ] Prometheus metrics export (future)
- [ ] Structured logging with tracing integration

This comprehensive specification provides a complete roadmap for building Syrinx as a production-ready, high-performance media knowledge graph system with extensive AI integration capabilities and external reasoner support.