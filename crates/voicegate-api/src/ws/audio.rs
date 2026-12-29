//! Audio format parsing for WebSocket streaming

/// Parsed audio format from content_type query parameter
#[derive(Debug, Clone)]
pub struct AudioFormat {
    pub sample_rate: u32,
    pub channels: u8,
    pub format: SampleFormat,
    pub layout: AudioLayout,
}

/// Sample format
#[derive(Debug, Clone, Copy)]
pub enum SampleFormat {
    S16LE, // Signed 16-bit little-endian
    S16BE, // Signed 16-bit big-endian
    F32LE, // Float 32-bit little-endian
    F32BE, // Float 32-bit big-endian
}

/// Audio layout
#[derive(Debug, Clone, Copy)]
pub enum AudioLayout {
    Interleaved,
    NonInterleaved,
}

impl Default for AudioFormat {
    fn default() -> Self {
        Self {
            sample_rate: 16000,
            channels: 1,
            format: SampleFormat::S16LE,
            layout: AudioLayout::Interleaved,
        }
    }
}

/// Parse content_type query parameter
///
/// Format: audio/x-raw;layout=interleaved;rate=16000;format=S16LE;channels=1
pub fn parse_content_type(content_type: &str) -> Result<AudioFormat, String> {
    if !content_type.starts_with("audio/x-raw") {
        return Err(format!("Unsupported content type: {}", content_type));
    }

    let mut format = AudioFormat::default();

    // Parse parameters after the semicolons
    for param in content_type.split(';').skip(1) {
        let param = param.trim();
        if let Some((key, value)) = param.split_once('=') {
            match key.to_lowercase().as_str() {
                "rate" => {
                    format.sample_rate = value
                        .parse()
                        .map_err(|_| format!("Invalid rate: {}", value))?;
                }
                "channels" => {
                    format.channels = value
                        .parse()
                        .map_err(|_| format!("Invalid channels: {}", value))?;
                }
                "format" => {
                    format.format = match value.to_uppercase().as_str() {
                        "S16LE" => SampleFormat::S16LE,
                        "S16BE" => SampleFormat::S16BE,
                        "F32LE" => SampleFormat::F32LE,
                        "F32BE" => SampleFormat::F32BE,
                        _ => return Err(format!("Unsupported format: {}", value)),
                    };
                }
                "layout" => {
                    format.layout = match value.to_lowercase().as_str() {
                        "interleaved" => AudioLayout::Interleaved,
                        "non-interleaved" | "noninterleaved" => AudioLayout::NonInterleaved,
                        _ => return Err(format!("Unsupported layout: {}", value)),
                    };
                }
                _ => {
                    // Ignore unknown parameters
                }
            }
        }
    }

    // Validate sample rate (must be reasonable)
    if format.sample_rate < 8000 || format.sample_rate > 48000 {
        return Err(format!(
            "Sample rate must be between 8000 and 48000, got {}",
            format.sample_rate
        ));
    }

    // Validate channels
    if format.channels == 0 || format.channels > 8 {
        return Err(format!(
            "Channels must be between 1 and 8, got {}",
            format.channels
        ));
    }

    Ok(format)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_content_type() {
        let ct = "audio/x-raw;layout=interleaved;rate=16000;format=S16LE;channels=1";
        let format = parse_content_type(ct).unwrap();
        assert_eq!(format.sample_rate, 16000);
        assert_eq!(format.channels, 1);
        assert!(matches!(format.format, SampleFormat::S16LE));
    }

    #[test]
    fn test_parse_8khz_telephony() {
        let ct = "audio/x-raw;rate=8000;format=S16LE;channels=1";
        let format = parse_content_type(ct).unwrap();
        assert_eq!(format.sample_rate, 8000);
    }

    #[test]
    fn test_invalid_content_type() {
        assert!(parse_content_type("audio/mp3").is_err());
        assert!(parse_content_type("audio/x-raw;rate=invalid").is_err());
    }
}
