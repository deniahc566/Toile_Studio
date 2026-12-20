//! Uploaded images (v2 ticket 11): the pictures of prints and logos, kept in the project.
//!
//! - An [`Image`] is the file as the user gave it after the app made it smaller (a PNG or a JPEG,
//!   at most [`MAX_IMAGE_SIDE`] px on each side and [`MAX_IMAGE_BYTES`]), with a name. The engine
//!   reads only the file's header (the format and the size in pixels); the app decodes the pixels
//!   for the 3D view, and the glTF export writes the file as it is.
//! - All the images of a project together are at most [`MAX_PROJECT_IMAGE_BYTES`]: the project
//!   file holds them (base64 in the JSON), so the autosave and the export carry them.
//! - The bytes are shared (`Arc`): the undo history and a gesture copy no image.
//!
//! File (version 15): `"images": [{ "id", "name", "format": "png" | "jpeg", "width", "height",
//! "data": "<base64>" }]` (written only when the project has images). A load checks that the data
//! is a PNG or a JPEG of that format and size, and the limits.
//!
//! Wire format of the bytes in a command (`AddImage`): a `Uint8Array` from JavaScript, or a base64
//! text in JSON ([`ImageBytes`]).

use std::fmt;
use std::sync::Arc;

use serde::de::{self, Visitor};
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::id::ImageId;

/// The largest image file, bytes (4 MiB). The app makes an image smaller before it adds it (at
/// most 2048 px on its longer side), so a photo fits.
pub const MAX_IMAGE_BYTES: usize = 4 * 1024 * 1024;
/// The largest size of all the images of a project, bytes (16 MiB).
pub const MAX_PROJECT_IMAGE_BYTES: usize = 16 * 1024 * 1024;
/// The largest width or height of an image, px.
pub const MAX_IMAGE_SIDE: u32 = 4096;

/// The file format of an image. File and wire format: `"png"` or `"jpeg"`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ImageFormat {
    Png,
    Jpeg,
}

impl ImageFormat {
    /// The media type (glTF `mimeType`).
    pub fn mime(self) -> &'static str {
        match self {
            Self::Png => "image/png",
            Self::Jpeg => "image/jpeg",
        }
    }
}

/// What the header of an image file says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ImageInfo {
    pub format: ImageFormat,
    pub width: u32,
    pub height: u32,
}

impl ImageInfo {
    /// Reads the format and the size of a PNG or a JPEG file from its header. `None`: not a PNG
    /// or a JPEG, or a header that does not give a size.
    pub fn read(bytes: &[u8]) -> Option<Self> {
        const PNG: &[u8] = b"\x89PNG\r\n\x1a\n";
        if bytes.starts_with(PNG) {
            // The first chunk is IHDR: length (4), type (4), width (4), height (4), big-endian.
            if bytes.len() < 24 || &bytes[12..16] != b"IHDR" {
                return None;
            }
            let be =
                |i: usize| u32::from_be_bytes([bytes[i], bytes[i + 1], bytes[i + 2], bytes[i + 3]]);
            return Some(Self {
                format: ImageFormat::Png,
                width: be(16),
                height: be(20),
            });
        }
        if bytes.starts_with(&[0xFF, 0xD8]) {
            return jpeg_size(bytes).map(|(width, height)| Self {
                format: ImageFormat::Jpeg,
                width,
                height,
            });
        }
        None
    }
}

/// The size of a JPEG from its first start-of-frame marker (SOF0–SOF15, not DHT, JPG or DAC).
fn jpeg_size(bytes: &[u8]) -> Option<(u32, u32)> {
    let mut at = 2;
    while at + 4 <= bytes.len() {
        if bytes[at] != 0xFF {
            return None;
        }
        let marker = bytes[at + 1];
        // Fill bytes, and markers without a length.
        if marker == 0xFF {
            at += 1;
            continue;
        }
        if marker == 0x01 || (0xD0..=0xD7).contains(&marker) {
            at += 2;
            continue;
        }
        let length = usize::from(u16::from_be_bytes([bytes[at + 2], bytes[at + 3]]));
        if length < 2 {
            return None;
        }
        let frame = (0xC0..=0xCF).contains(&marker) && !matches!(marker, 0xC4 | 0xC8 | 0xCC);
        if frame {
            // Length (2), precision (1), height (2), width (2).
            if at + 9 > bytes.len() {
                return None;
            }
            let height = u16::from_be_bytes([bytes[at + 5], bytes[at + 6]]);
            let width = u16::from_be_bytes([bytes[at + 7], bytes[at + 8]]);
            return Some((u32::from(width), u32::from(height)));
        }
        at += 2 + length;
    }
    None
}

/// The bytes of an image file. Wire format: a `Uint8Array` (JavaScript) or a base64 text (JSON);
/// written as base64.
#[derive(Clone, Default)]
pub struct ImageBytes(pub Arc<Vec<u8>>);

impl ImageBytes {
    pub fn new(bytes: Vec<u8>) -> Self {
        Self(Arc::new(bytes))
    }

    pub fn as_slice(&self) -> &[u8] {
        &self.0
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

impl PartialEq for ImageBytes {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0) || self.0 == other.0
    }
}

/// For logs: the length, not the bytes.
impl fmt::Debug for ImageBytes {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "ImageBytes({} bytes)", self.0.len())
    }
}

impl Serialize for ImageBytes {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&base64_encode(&self.0))
    }
}

impl<'de> Deserialize<'de> for ImageBytes {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct BytesVisitor;
        impl Visitor<'_> for BytesVisitor {
            type Value = ImageBytes;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("the bytes of an image, or a base64 text")
            }

            fn visit_str<E: de::Error>(self, text: &str) -> Result<ImageBytes, E> {
                base64_decode(text)
                    .map(ImageBytes::new)
                    .ok_or_else(|| E::custom("the image data is not base64"))
            }

            fn visit_bytes<E: de::Error>(self, bytes: &[u8]) -> Result<ImageBytes, E> {
                Ok(ImageBytes::new(bytes.to_vec()))
            }

            fn visit_byte_buf<E: de::Error>(self, bytes: Vec<u8>) -> Result<ImageBytes, E> {
                Ok(ImageBytes::new(bytes))
            }
        }
        deserializer.deserialize_any(BytesVisitor)
    }
}

const BASE64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/// Standard base64 (RFC 4648, with `=` padding).
pub fn base64_encode(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b = [
            chunk[0],
            *chunk.get(1).unwrap_or(&0),
            *chunk.get(2).unwrap_or(&0),
        ];
        let n = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
        let digits = [18, 12, 6, 0].map(|shift| BASE64[(n >> shift) as usize & 63] as char);
        out.push(digits[0]);
        out.push(digits[1]);
        out.push(if chunk.len() > 1 { digits[2] } else { '=' });
        out.push(if chunk.len() > 2 { digits[3] } else { '=' });
    }
    out
}

/// Decodes standard base64 (padding optional, no other characters). `None` if the text is not
/// base64.
pub fn base64_decode(text: &str) -> Option<Vec<u8>> {
    let text = text.trim_end_matches('=').as_bytes();
    if text.len() % 4 == 1 {
        return None;
    }
    let value = |c: u8| -> Option<u32> {
        Some(match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return None,
        } as u32)
    };
    let mut out = Vec::with_capacity(text.len() * 3 / 4);
    for chunk in text.chunks(4) {
        let mut n = 0u32;
        for (i, &c) in chunk.iter().enumerate() {
            n |= value(c)? << (18 - 6 * i);
        }
        let bytes = n.to_be_bytes();
        out.extend_from_slice(&bytes[1..chunk.len()]);
    }
    Some(out)
}

/// One image of the project.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Image {
    pub id: ImageId,
    pub name: String,
    pub format: ImageFormat,
    /// Px, from the file's header.
    pub width: u32,
    pub height: u32,
    /// The file.
    pub data: ImageBytes,
}

/// Why an image cannot go into the project.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImageError {
    /// Not a PNG or a JPEG, or a damaged header.
    NotValid,
    /// Larger than [`MAX_IMAGE_BYTES`]: its size, bytes.
    TooLarge(usize),
    /// Wider or higher than [`MAX_IMAGE_SIDE`]: its size, px.
    TooManyPixels(u32, u32),
    /// The project's images and this one would be more than [`MAX_PROJECT_IMAGE_BYTES`]: the
    /// size of the images the project has, bytes.
    ProjectFull(usize),
}

impl Image {
    /// An image from a file, if it is a PNG or a JPEG within the limits. `used`: the bytes of
    /// the images that the project has.
    pub(crate) fn from_file(
        id: ImageId,
        name: String,
        data: ImageBytes,
        used: usize,
    ) -> Result<Self, ImageError> {
        let info = check_file(data.as_slice())?;
        if used + data.len() > MAX_PROJECT_IMAGE_BYTES {
            return Err(ImageError::ProjectFull(used));
        }
        Ok(Self {
            id,
            name,
            format: info.format,
            width: info.width,
            height: info.height,
            data,
        })
    }

    /// The height of the image for a width (keeps its proportions).
    pub fn height_for(&self, width: f64) -> f64 {
        width * f64::from(self.height) / f64::from(self.width.max(1))
    }
}

/// The header of an image file, if the file is within the limits of one image.
pub(crate) fn check_file(bytes: &[u8]) -> Result<ImageInfo, ImageError> {
    if bytes.len() > MAX_IMAGE_BYTES {
        return Err(ImageError::TooLarge(bytes.len()));
    }
    let info = ImageInfo::read(bytes).ok_or(ImageError::NotValid)?;
    if info.width == 0 || info.height == 0 {
        return Err(ImageError::NotValid);
    }
    if info.width > MAX_IMAGE_SIDE || info.height > MAX_IMAGE_SIDE {
        return Err(ImageError::TooManyPixels(info.width, info.height));
    }
    Ok(info)
}

/// Megabytes (MiB) with one decimal, for a message.
pub(crate) fn megabytes(bytes: usize) -> f64 {
    (bytes as f64 / (1024.0 * 1024.0) * 10.0).round() / 10.0
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A valid PNG header of `width` × `height` (enough for `ImageInfo::read`), and `extra` bytes.
    pub(crate) fn png(width: u32, height: u32, extra: usize) -> Vec<u8> {
        let mut bytes = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR".to_vec();
        bytes.extend_from_slice(&width.to_be_bytes());
        bytes.extend_from_slice(&height.to_be_bytes());
        bytes.extend_from_slice(&[8, 6, 0, 0, 0, 0, 0, 0, 0]);
        bytes.resize(bytes.len() + extra, 0);
        bytes
    }

    /// A JPEG header (SOI, an APP0 segment, SOF0) of `width` × `height`.
    pub(crate) fn jpeg(width: u16, height: u16) -> Vec<u8> {
        let mut bytes = vec![0xFF, 0xD8, 0xFF, 0xE0, 0, 16];
        bytes.extend_from_slice(b"JFIF\0\x01\x01\0\0\x01\0\x01\0\0");
        bytes.extend_from_slice(&[0xFF, 0xC0, 0, 17, 8]);
        bytes.extend_from_slice(&height.to_be_bytes());
        bytes.extend_from_slice(&width.to_be_bytes());
        bytes.extend_from_slice(&[3, 1, 0x22, 0, 2, 0x11, 1, 3, 0x11, 1, 0xFF, 0xD9]);
        bytes
    }

    #[test]
    fn base64_goes_there_and_back() {
        for text in ["", "f", "fo", "foo", "foob", "fooba", "foobar"] {
            let encoded = base64_encode(text.as_bytes());
            assert_eq!(
                base64_decode(&encoded).unwrap(),
                text.as_bytes(),
                "{encoded}"
            );
        }
        assert_eq!(base64_encode(b"foobar"), "Zm9vYmFy");
        assert_eq!(base64_encode(b"fo"), "Zm8=");
        let all: Vec<u8> = (0..=255).collect();
        assert_eq!(base64_decode(&base64_encode(&all)).unwrap(), all);
        assert_eq!(base64_decode("Zm8"), Some(b"fo".to_vec()));
        assert_eq!(base64_decode("Z"), None);
        assert_eq!(base64_decode("Zm9v!"), None);
    }

    #[test]
    fn the_header_gives_the_format_and_the_size() {
        assert_eq!(
            ImageInfo::read(&png(640, 480, 0)),
            Some(ImageInfo {
                format: ImageFormat::Png,
                width: 640,
                height: 480
            })
        );
        assert_eq!(
            ImageInfo::read(&jpeg(1024, 768)),
            Some(ImageInfo {
                format: ImageFormat::Jpeg,
                width: 1024,
                height: 768
            })
        );
        assert_eq!(ImageInfo::read(b"GIF89a"), None);
        assert_eq!(ImageInfo::read(&png(1, 1, 0)[..20]), None);
        assert_eq!(ImageInfo::read(&jpeg(8, 8)[..12]), None);
    }

    #[test]
    fn the_limits_of_an_image() {
        assert_eq!(check_file(&png(64, 64, 10)).unwrap().width, 64);
        assert_eq!(check_file(b"not an image"), Err(ImageError::NotValid));
        assert_eq!(check_file(&png(0, 10, 0)), Err(ImageError::NotValid));
        assert_eq!(
            check_file(&png(5000, 100, 0)),
            Err(ImageError::TooManyPixels(5000, 100))
        );
        let large = png(64, 64, MAX_IMAGE_BYTES);
        assert_eq!(check_file(&large), Err(ImageError::TooLarge(large.len())));
        let used = MAX_PROJECT_IMAGE_BYTES - 100;
        let file = ImageBytes::new(png(64, 64, 200));
        assert_eq!(
            Image::from_file(ImageId(1), "a".into(), file, used),
            Err(ImageError::ProjectFull(used))
        );
        assert_eq!(megabytes(MAX_IMAGE_BYTES), 4.0);
    }

    #[test]
    fn the_bytes_are_base64_in_json_and_bytes_from_javascript() {
        let bytes = ImageBytes::new(vec![1, 2, 3]);
        assert_eq!(serde_json::to_string(&bytes).unwrap(), "\"AQID\"");
        let back: ImageBytes = serde_json::from_str("\"AQID\"").unwrap();
        assert_eq!(back, bytes);
        assert!(serde_json::from_str::<ImageBytes>("\"A!\"").is_err());
        assert_eq!(format!("{bytes:?}"), "ImageBytes(3 bytes)");
    }
}
