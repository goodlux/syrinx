# Syrinx: Rust Media Knowledge Graph System

Syrinx is a high-performance Rust-based media metadata extraction and knowledge graph system that creates semantic relationships from media file metadata using ontologies and reasoning.

## Features

- 🚀 **High-Performance Metadata Extraction**: Native Rust extraction of EXIF, XMP, and IPTC metadata
- 🧠 **Semantic Knowledge Graph**: RDF-based knowledge graph using OxiGraph with ontological reasoning
- 🔍 **GraphQL API**: Rich GraphQL interface inspired by GraphSPARQL research
- 🌐 **SPARQL Endpoint**: Standards-compliant SPARQL 1.1 endpoint for external reasoners
- 📁 **Comprehensive Media Support**: Images (including RAW), video, and audio formats
- 🔄 **External Reasoner Integration**: Direct support for HermiT, Pellet, ELK via SPARQL
- 🎯 **AI/LLM Ready**: GraphQL API designed for MCP integration with Claude Desktop

## Architecture

```
Media Files → Metadata Extraction → Knowledge Graph → External Reasoners (via SPARQL)
     ↓              ↓                    ↓                      ↓
  File Scan     rexiv2               OxiGraph              HermiT/Pellet/ELK
                                   (RDF Store)              (via port 7777)
                                        ↓
                                  GraphQL API → LLMs/MCP/Web UI
```

## Quick Start

### Installation

```bash
# Clone the repository
git clone https://github.com/yourusername/syrinx
cd syrinx

# Build the project
cargo build --release

# Install (optional)
cargo install --path .
```

### Basic Usage

```bash
# Scan media files and extract metadata
syrinx scan /path/to/media --recursive

# Query the knowledge graph with SPARQL
syrinx query "SELECT ?file ?date WHERE { ?file a :Image ; :dateCreated ?date }"

# Start GraphQL server
syrinx serve --port 4000

# Start SPARQL endpoint for external reasoners
syrinx endpoint --port 7777

# Check system status
syrinx status
```

## GraphQL API

The GraphQL API provides a rich interface for querying media metadata:

```graphql
query GetRecentPhotos {
  mediaFiles(filter: "dateCreated > '2025-01-01'") {
    id
    path
    type
    metadata {
      exif {
        camera
        lens
        iso
        aperture
        shutterSpeed
      }
      location {
        latitude
        longitude
        altitude
      }
    }
  }
}
```

## SPARQL Endpoint

External reasoners can connect directly to the SPARQL endpoint:

```bash
# Query with curl
curl -X POST http://localhost:7777/sparql \
  -H "Content-Type: application/sparql-query" \
  -d "SELECT * WHERE { ?s ?p ?o } LIMIT 10"

# Connect HermiT reasoner
java -jar HermiT.jar --sparql-endpoint=http://localhost:7777/sparql
```

## Ontology Support

Syrinx integrates seven core ontologies unified through a bridge ontology:

1. **Dublin Core** - Basic metadata
2. **EXIF Ontology** - Camera/device data
3. **Adobe XMP** - Professional workflow metadata
4. **IPTC** - Journalism/professional metadata
5. **EBU Core** - Technical media metadata
6. **Nepomuk NFO** - File system properties
7. **Syrinx Bridge** - Unifying custom ontology

## Configuration

Create a `config.toml` file:

```toml
[database]
path = "~/.syrinx/knowledge_graph.db"

[scanner]
parallel_jobs = 4
cache_metadata = true

[server]
default_port = 4000
playground_enabled = true

[sparql_endpoint]
default_port = 7777
enable_updates = false

[logging]
level = "info"
```

## Media Format Support

### Images
- Standard: JPEG, PNG, TIFF, GIF, BMP, WebP, HEIC, AVIF
- RAW: CR2, NEF, ARW, DNG, RAF, ORF, RW2, PEF, SRW, and more

### Video
- Standard: MP4, AVI, MOV, MKV, WebM, FLV, WMV
- Professional: ProRes, DNxHD, BRAW, R3D

### Audio
- Standard: MP3, FLAC, WAV, AAC, OGG, M4A
- Lossless: FLAC, ALAC, APE, WV, TTA

## MCP Integration

Syrinx is designed to work as an MCP tool for Claude Desktop:

```javascript
// mcp-config.json
{
  "tools": {
    "syrinx": {
      "command": "syrinx",
      "args": ["serve", "--mcp-mode"],
      "description": "Media knowledge graph"
    }
  }
}
```

## OxiGraph-GraphQL Crate

The `oxigraph-graphql` crate implements GraphSPARQL research concepts:

- **Level-by-level Query Processing**: Optimal performance for nested queries
- **Enriched Schemas**: Semantic directives for RDF mapping
- **GraphQL Abstractions**: Full support for interfaces, unions, enums
- **Federated Queries**: Query multiple SPARQL endpoints
- **Advanced Filtering**: Embed SPARQL filters in GraphQL

## Performance

- Parallel metadata extraction
- Intelligent caching system
- Incremental scanning
- Optimized for millions of files
- Level-by-level query processing for constant execution time

## Development

```bash
# Run tests
cargo test

# Run benchmarks
cargo bench

# Generate documentation
cargo doc --open

# Run with debug logging
RUST_LOG=debug syrinx scan /path/to/media
```

## License

This project is dual-licensed under MIT OR Apache-2.0.

## Contributing

Contributions are welcome! Please read our [Contributing Guide](CONTRIBUTING.md) for details.

## Acknowledgments

- GraphSPARQL research paper (SAC 2022) for query transformation concepts
- OxiGraph team for the excellent RDF store
- async-graphql team for the GraphQL framework

## Citation

If you use Syrinx in your research, please cite:

```bibtex
@software{syrinx2025,
  title = {Syrinx: A Rust Media Knowledge Graph System},
  author = {Syrinx Contributors},
  year = {2025},
  url = {https://github.com/yourusername/syrinx}
}
```