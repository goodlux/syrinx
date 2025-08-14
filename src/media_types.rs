use std::path::Path;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum MediaType {
    // Images
    Image(ImageFormat),
    // Video
    Video(VideoFormat),
    // Audio
    Audio(AudioFormat),
    // Unknown or unsupported
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ImageFormat {
    // Standard formats
    Jpeg,
    Png,
    Tiff,
    Gif,
    Bmp,
    Webp,
    Heic,
    Avif,
    // RAW formats
    Canon(String),      // CR2, CR3
    Nikon(String),      // NEF, NRW
    Sony(String),       // ARW, SR2, SRF
    Adobe(String),      // DNG
    Fujifilm(String),   // RAF
    Olympus(String),    // ORF
    Panasonic(String),  // RW2
    Pentax(String),     // PEF, PTX
    Samsung(String),    // SRW
    Sigma(String),      // X3F
    PhaseOne(String),   // IIQ
    Hasselblad(String), // 3FR, FFF
    Kodak(String),      // K25, KDC
    Mamiya(String),     // MEF
    Leaf(String),       // MOS
    Minolta(String),    // MRW
    Red(String),        // R3D
    Generic(String),    // Other RAW formats
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum VideoFormat {
    // Standard formats
    Mp4,
    Avi,
    Mov,
    Mkv,
    Webm,
    Flv,
    Wmv,
    ThreeGp,
    Asf,
    F4v,
    M2ts,
    Mts,
    Ts,
    Vob,
    Ogv,
    M4v,
    // RAW/Professional formats
    RedRaw,      // R3D
    Blackmagic,  // BRAW
    CanonRaw,    // CDX
    MagicLantern, // MLV
    AdobeDng,    // DNG (video)
    AppleProRes, // ProRes
    AvidDnxhd,   // DNxHD
    Generic(String),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum AudioFormat {
    // Lossy formats
    Mp3,
    Aac,
    Ogg,
    Wma,
    Opus,
    Amr,
    ThreeGa,
    Ra,
    // Lossless formats
    Flac,
    Wav,
    Aiff,
    Alac,
    Ape,
    Wv,      // WavPack
    Tta,     // True Audio
    Tak,     // Tom's Audio Kompressor
    Au,
    M4a,
    Mka,
    Generic(String),
}

impl MediaType {
    /// Determine media type from file extension
    pub fn from_extension(extension: &str) -> Self {
        let ext = extension.to_lowercase();
        
        match ext.as_str() {
            // Standard images
            "jpg" | "jpeg" => MediaType::Image(ImageFormat::Jpeg),
            "png" => MediaType::Image(ImageFormat::Png),
            "tiff" | "tif" => MediaType::Image(ImageFormat::Tiff),
            "gif" => MediaType::Image(ImageFormat::Gif),
            "bmp" => MediaType::Image(ImageFormat::Bmp),
            "webp" => MediaType::Image(ImageFormat::Webp),
            "heic" => MediaType::Image(ImageFormat::Heic),
            "avif" => MediaType::Image(ImageFormat::Avif),
            
            // RAW images by brand
            "cr2" | "cr3" => MediaType::Image(ImageFormat::Canon(ext)),
            "nef" | "nrw" => MediaType::Image(ImageFormat::Nikon(ext)),
            "arw" | "sr2" | "srf" => MediaType::Image(ImageFormat::Sony(ext)),
            "dng" => MediaType::Image(ImageFormat::Adobe(ext)),
            "raf" => MediaType::Image(ImageFormat::Fujifilm(ext)),
            "orf" => MediaType::Image(ImageFormat::Olympus(ext)),
            "rw2" => MediaType::Image(ImageFormat::Panasonic(ext)),
            "pef" | "ptx" => MediaType::Image(ImageFormat::Pentax(ext)),
            "srw" => MediaType::Image(ImageFormat::Samsung(ext)),
            "x3f" => MediaType::Image(ImageFormat::Sigma(ext)),
            "iiq" => MediaType::Image(ImageFormat::PhaseOne(ext)),
            "3fr" | "fff" => MediaType::Image(ImageFormat::Hasselblad(ext)),
            "k25" | "kdc" => MediaType::Image(ImageFormat::Kodak(ext)),
            "mef" => MediaType::Image(ImageFormat::Mamiya(ext)),
            "mos" => MediaType::Image(ImageFormat::Leaf(ext)),
            "mrw" => MediaType::Image(ImageFormat::Minolta(ext)),
            "r3d" => MediaType::Image(ImageFormat::Red(ext)),
            "rwl" => MediaType::Image(ImageFormat::Generic(ext)),
            
            // Standard video
            "mp4" => MediaType::Video(VideoFormat::Mp4),
            "avi" => MediaType::Video(VideoFormat::Avi),
            "mov" => MediaType::Video(VideoFormat::Mov),
            "mkv" => MediaType::Video(VideoFormat::Mkv),
            "webm" => MediaType::Video(VideoFormat::Webm),
            "flv" => MediaType::Video(VideoFormat::Flv),
            "wmv" => MediaType::Video(VideoFormat::Wmv),
            "3gp" => MediaType::Video(VideoFormat::ThreeGp),
            "asf" => MediaType::Video(VideoFormat::Asf),
            "f4v" => MediaType::Video(VideoFormat::F4v),
            "m2ts" | "mts" => MediaType::Video(VideoFormat::M2ts),
            "ts" => MediaType::Video(VideoFormat::Ts),
            "vob" => MediaType::Video(VideoFormat::Vob),
            "ogv" => MediaType::Video(VideoFormat::Ogv),
            "m4v" => MediaType::Video(VideoFormat::M4v),
            
            // RAW/Professional video
            "braw" => MediaType::Video(VideoFormat::Blackmagic),
            "cdx" => MediaType::Video(VideoFormat::CanonRaw),
            "mlv" => MediaType::Video(VideoFormat::MagicLantern),
            "prores" => MediaType::Video(VideoFormat::AppleProRes),
            "dnxhd" => MediaType::Video(VideoFormat::AvidDnxhd),
            
            // Audio - lossy
            "mp3" => MediaType::Audio(AudioFormat::Mp3),
            "aac" => MediaType::Audio(AudioFormat::Aac),
            "ogg" => MediaType::Audio(AudioFormat::Ogg),
            "wma" => MediaType::Audio(AudioFormat::Wma),
            "opus" => MediaType::Audio(AudioFormat::Opus),
            "amr" => MediaType::Audio(AudioFormat::Amr),
            "3ga" => MediaType::Audio(AudioFormat::ThreeGa),
            "ra" => MediaType::Audio(AudioFormat::Ra),
            
            // Audio - lossless
            "flac" => MediaType::Audio(AudioFormat::Flac),
            "wav" => MediaType::Audio(AudioFormat::Wav),
            "aiff" => MediaType::Audio(AudioFormat::Aiff),
            "alac" => MediaType::Audio(AudioFormat::Alac),
            "ape" => MediaType::Audio(AudioFormat::Ape),
            "wv" => MediaType::Audio(AudioFormat::Wv),
            "tta" => MediaType::Audio(AudioFormat::Tta),
            "tak" => MediaType::Audio(AudioFormat::Tak),
            "au" => MediaType::Audio(AudioFormat::Au),
            "m4a" => MediaType::Audio(AudioFormat::M4a),
            "mka" => MediaType::Audio(AudioFormat::Mka),
            
            _ => MediaType::Unknown,
        }
    }
    
    /// Determine media type from file path
    pub fn from_path<P: AsRef<Path>>(path: P) -> Self {
        path.as_ref()
            .extension()
            .and_then(|ext| ext.to_str())
            .map(Self::from_extension)
            .unwrap_or(MediaType::Unknown)
    }
    
    /// Check if this is a supported media type
    pub fn is_supported(&self) -> bool {
        !matches!(self, MediaType::Unknown)
    }
    
    /// Check if this is an image type
    pub fn is_image(&self) -> bool {
        matches!(self, MediaType::Image(_))
    }
    
    /// Check if this is a video type
    pub fn is_video(&self) -> bool {
        matches!(self, MediaType::Video(_))
    }
    
    /// Check if this is an audio type
    pub fn is_audio(&self) -> bool {
        matches!(self, MediaType::Audio(_))
    }
    
    /// Check if this is a RAW image format
    pub fn is_raw_image(&self) -> bool {
        matches!(self, MediaType::Image(ImageFormat::Canon(_)) |
                        MediaType::Image(ImageFormat::Nikon(_)) |
                        MediaType::Image(ImageFormat::Sony(_)) |
                        MediaType::Image(ImageFormat::Adobe(_)) |
                        MediaType::Image(ImageFormat::Fujifilm(_)) |
                        MediaType::Image(ImageFormat::Olympus(_)) |
                        MediaType::Image(ImageFormat::Panasonic(_)) |
                        MediaType::Image(ImageFormat::Pentax(_)) |
                        MediaType::Image(ImageFormat::Samsung(_)) |
                        MediaType::Image(ImageFormat::Sigma(_)) |
                        MediaType::Image(ImageFormat::PhaseOne(_)) |
                        MediaType::Image(ImageFormat::Hasselblad(_)) |
                        MediaType::Image(ImageFormat::Kodak(_)) |
                        MediaType::Image(ImageFormat::Mamiya(_)) |
                        MediaType::Image(ImageFormat::Leaf(_)) |
                        MediaType::Image(ImageFormat::Minolta(_)) |
                        MediaType::Image(ImageFormat::Red(_)) |
                        MediaType::Image(ImageFormat::Generic(_)))
    }
    
    /// Check if this is a RAW video format
    pub fn is_raw_video(&self) -> bool {
        matches!(self, MediaType::Video(VideoFormat::RedRaw) |
                        MediaType::Video(VideoFormat::Blackmagic) |
                        MediaType::Video(VideoFormat::CanonRaw) |
                        MediaType::Video(VideoFormat::MagicLantern) |
                        MediaType::Video(VideoFormat::AdobeDng) |
                        MediaType::Video(VideoFormat::AppleProRes) |
                        MediaType::Video(VideoFormat::AvidDnxhd))
    }
    
    /// Check if this is a lossless audio format
    pub fn is_lossless_audio(&self) -> bool {
        matches!(self, MediaType::Audio(AudioFormat::Flac) |
                        MediaType::Audio(AudioFormat::Wav) |
                        MediaType::Audio(AudioFormat::Aiff) |
                        MediaType::Audio(AudioFormat::Alac) |
                        MediaType::Audio(AudioFormat::Ape) |
                        MediaType::Audio(AudioFormat::Wv) |
                        MediaType::Audio(AudioFormat::Tta) |
                        MediaType::Audio(AudioFormat::Tak) |
                        MediaType::Audio(AudioFormat::Au))
    }
    
    /// Get the MIME type for this media type
    pub fn mime_type(&self) -> Option<&'static str> {
        match self {
            MediaType::Image(ImageFormat::Jpeg) => Some("image/jpeg"),
            MediaType::Image(ImageFormat::Png) => Some("image/png"),
            MediaType::Image(ImageFormat::Tiff) => Some("image/tiff"),
            MediaType::Image(ImageFormat::Gif) => Some("image/gif"),
            MediaType::Image(ImageFormat::Bmp) => Some("image/bmp"),
            MediaType::Image(ImageFormat::Webp) => Some("image/webp"),
            MediaType::Image(ImageFormat::Heic) => Some("image/heic"),
            MediaType::Image(ImageFormat::Avif) => Some("image/avif"),
            
            MediaType::Video(VideoFormat::Mp4) => Some("video/mp4"),
            MediaType::Video(VideoFormat::Avi) => Some("video/x-msvideo"),
            MediaType::Video(VideoFormat::Mov) => Some("video/quicktime"),
            MediaType::Video(VideoFormat::Mkv) => Some("video/x-matroska"),
            MediaType::Video(VideoFormat::Webm) => Some("video/webm"),
            
            MediaType::Audio(AudioFormat::Mp3) => Some("audio/mpeg"),
            MediaType::Audio(AudioFormat::Flac) => Some("audio/flac"),
            MediaType::Audio(AudioFormat::Wav) => Some("audio/wav"),
            MediaType::Audio(AudioFormat::Aac) => Some("audio/aac"),
            MediaType::Audio(AudioFormat::Ogg) => Some("audio/ogg"),
            
            _ => None,
        }
    }
    
    /// Get a human-readable description
    pub fn description(&self) -> String {
        match self {
            MediaType::Image(fmt) => format!("Image ({})", self.format_description(fmt)),
            MediaType::Video(fmt) => format!("Video ({})", self.format_description(fmt)),
            MediaType::Audio(fmt) => format!("Audio ({})", self.format_description(fmt)),
            MediaType::Unknown => "Unknown".to_string(),
        }
    }
    
    fn format_description<T: std::fmt::Debug>(&self, fmt: &T) -> String {
        format!("{:?}", fmt)
    }
}

/// Filter for selecting media types during scanning
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MediaTypeFilter {
    All,
    Images,
    Videos,
    Audio,
    Raw,
    Lossless,
    Custom(Vec<String>),
}

impl MediaTypeFilter {
    pub fn from_string(s: &str) -> Self {
        match s.to_lowercase().as_str() {
            "all" => Self::All,
            "image" | "images" => Self::Images,
            "video" | "videos" => Self::Videos,
            "audio" => Self::Audio,
            "raw" => Self::Raw,
            "lossless" => Self::Lossless,
            _ => {
                // Parse as comma-separated list of extensions
                let extensions = s.split(',')
                    .map(|ext| ext.trim().to_lowercase())
                    .collect();
                Self::Custom(extensions)
            }
        }
    }
    
    pub fn matches(&self, media_type: &MediaType) -> bool {
        match self {
            Self::All => media_type.is_supported(),
            Self::Images => media_type.is_image(),
            Self::Videos => media_type.is_video(),
            Self::Audio => media_type.is_audio(),
            Self::Raw => media_type.is_raw_image() || media_type.is_raw_video(),
            Self::Lossless => media_type.is_lossless_audio(),
            Self::Custom(extensions) => {
                // This would need the original extension to check
                true // Placeholder - would need refactoring to pass extension
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_media_type_detection() {
        assert_eq!(MediaType::from_extension("jpg"), MediaType::Image(ImageFormat::Jpeg));
        assert_eq!(MediaType::from_extension("JPG"), MediaType::Image(ImageFormat::Jpeg));
        assert_eq!(MediaType::from_extension("cr2"), MediaType::Image(ImageFormat::Canon("cr2".to_string())));
        assert_eq!(MediaType::from_extension("mp4"), MediaType::Video(VideoFormat::Mp4));
        assert_eq!(MediaType::from_extension("flac"), MediaType::Audio(AudioFormat::Flac));
        assert_eq!(MediaType::from_extension("unknown"), MediaType::Unknown);
    }

    #[test]
    fn test_media_type_properties() {
        let jpeg = MediaType::Image(ImageFormat::Jpeg);
        assert!(jpeg.is_image());
        assert!(!jpeg.is_video());
        assert!(!jpeg.is_audio());
        assert!(!jpeg.is_raw_image());

        let cr2 = MediaType::Image(ImageFormat::Canon("cr2".to_string()));
        assert!(cr2.is_image());
        assert!(cr2.is_raw_image());

        let flac = MediaType::Audio(AudioFormat::Flac);
        assert!(flac.is_audio());
        assert!(flac.is_lossless_audio());
    }

    #[test]
    fn test_filter_creation() {
        assert_eq!(MediaTypeFilter::from_string("all"), MediaTypeFilter::All);
        assert_eq!(MediaTypeFilter::from_string("images"), MediaTypeFilter::Images);
        assert_eq!(MediaTypeFilter::from_string("raw"), MediaTypeFilter::Raw);
    }
}