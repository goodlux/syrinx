# Syrinx Ontologies

This directory contains the ontologies used by Syrinx to create semantic relationships from media metadata.

## Included Ontologies

### 1. Syrinx Bridge Ontology (`syrinx_bridge.owl`)
- **Purpose**: Unifies and bridges all media metadata ontologies
- **Status**: ✅ Included
- **Description**: Custom ontology that connects Dublin Core, EXIF, XMP, IPTC, EBU Core, and NEPOMUK NFO

### 2. NEPOMUK File Ontology (`nfo.owl`)
- **Purpose**: File system properties and metadata
- **Status**: ✅ Included
- **Source**: NEPOMUK Semantic Desktop project
- **Description**: Comprehensive file system ontology for describing files, folders, and their properties

## External Ontologies to Download

The following ontologies are referenced by Syrinx and should be downloaded:

### 3. Dublin Core Metadata Terms
- **Download**: https://www.dublincore.org/specifications/dublin-core/dcmi-terms/dublin_core_terms.rdf
- **Save as**: `dublin_core.rdf`
- **Purpose**: Core metadata elements (title, creator, date, etc.)

### 4. W3C EXIF RDF Schema
- **Download**: https://www.w3.org/2003/12/exif/exif.rdf
- **Save as**: `exif.rdf`
- **Purpose**: Camera and image technical metadata

### 5. Adobe XMP (Extensible Metadata Platform)
- **Note**: XMP is RDF-based but embedded in files. The schema is defined in ISO 16684-1:2012
- **Reference**: https://www.adobe.com/devnet/xmp.html
- **Purpose**: Professional workflow metadata

### 6. IPTC NewsCodes
- **Download RDF/XML**: http://cv.iptc.org/newscodes/mediatopic/?format=rdfxml
- **Download Turtle**: http://cv.iptc.org/newscodes/mediatopic/?format=rdfttl
- **Save as**: `iptc_mediatopic.rdf` or `iptc_mediatopic.ttl`
- **Purpose**: Media topic classification and journalism metadata

### 7. EBU Core Metadata
- **Documentation**: https://www.ebu.ch/metadata/ontologies/ebucore/
- **Download**: https://www.ebu.ch/metadata/ontologies/ebucore/ebucore.rdf
- **Save as**: `ebucore.rdf`
- **Purpose**: Broadcast and professional video metadata

## Quick Download Script

You can use this script to download the external ontologies:

```bash
#!/bin/bash

# Download Dublin Core
wget -O dublin_core.rdf https://www.dublincore.org/specifications/dublin-core/dcmi-terms/dublin_core_terms.rdf

# Download W3C EXIF Schema
wget -O exif.rdf https://www.w3.org/2003/12/exif/exif.rdf

# Download IPTC Media Topics
wget -O iptc_mediatopic.rdf "http://cv.iptc.org/newscodes/mediatopic/?format=rdfxml"

# Download EBU Core (if available)
wget -O ebucore.rdf https://www.ebu.ch/metadata/ontologies/ebucore/ebucore.rdf

echo "Ontologies downloaded successfully!"
```

## Using Custom Ontologies

You can add your own ontologies to this directory. The Syrinx bridge ontology (`syrinx_bridge.owl`) shows how to create mappings between different ontology vocabularies.

## Ontology Loading Order

When Syrinx starts, it loads ontologies in this order:
1. Core ontologies (Dublin Core, EXIF, NFO)
2. Domain-specific ontologies (IPTC, EBU Core, XMP)
3. Syrinx Bridge Ontology (to connect everything)

## Namespace Prefixes

The following prefixes are used in SPARQL queries:

```sparql
PREFIX syrinx: <http://syrinx.ai/ontology#>
PREFIX dc: <http://purl.org/dc/elements/1.1/>
PREFIX dcterms: <http://purl.org/dc/terms/>
PREFIX exif: <http://www.w3.org/2003/12/exif/ns#>
PREFIX xmp: <http://ns.adobe.com/xap/1.0/>
PREFIX iptc: <http://cv.iptc.org/newscodes/>
PREFIX ebucore: <http://www.ebu.ch/metadata/ontologies/ebucore/ebucore#>
PREFIX nfo: <http://www.semanticdesktop.org/ontologies/2007/03/22/nfo#>
```

## Troubleshooting

If ontologies fail to load:
1. Check that the files are valid RDF/OWL
2. Verify namespace URIs match the prefixes in the config
3. Ensure there are no circular dependencies
4. Check the log files for specific error messages

## Contributing

To add support for a new metadata standard:
1. Add the ontology file to this directory
2. Update the Syrinx bridge ontology to include mappings
3. Add the namespace prefix to the configuration
4. Submit a pull request with your changes