//! Pure-Rust video container subtitle demuxers (**zero FFmpeg required!**).
//!
//! Supports listing and extracting embedded text subtitle tracks from:
//! - **Matroska (`.mkv` / `.mka` / `.webm`)** via native EBML parser ([`mkv`])
//! - **MP4 / M4V / MOV (`.mp4` / `.m4v` / `.mov`)** via native ISO BMFF box parser ([`mp4`])

pub mod mkv;
pub mod mp4;

use crate::error::{Result, SubError};
use crate::model::Subtitle;

/// Container format detected from file magic bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ContainerKind {
    /// Matroska / WebM (EBML header `1A 45 DF A3`).
    Matroska,
    /// ISO Base Media File Format (`ftyp` box).
    Mp4,
}

/// Metadata describing an embedded subtitle track inside a video container.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubtitleTrackInfo {
    /// Container track number / ID.
    pub track_number: u64,
    /// Codec identifier (e.g. `"S_TEXT/UTF8"`, `"S_TEXT/ASS"`, `"S_TEXT/WEBVTT"`, `"tx3g"`).
    pub codec_id: String,
    /// Optional ISO language code (e.g. `"fas"`, `"eng"`).
    pub language: Option<String>,
    /// Optional human-readable track title (e.g. `"Persian (SDH)"`).
    pub name: Option<String>,
    /// Whether this track is text-based and directly extractable without OCR.
    pub is_text: bool,
}

/// Detects container type from magic bytes.
pub fn detect_container(bytes: &[u8]) -> Option<ContainerKind> {
    if mkv::is_mkv(bytes) {
        Some(ContainerKind::Matroska)
    } else if mp4::is_mp4(bytes) {
        Some(ContainerKind::Mp4)
    } else {
        None
    }
}

/// Lists all embedded subtitle tracks in an MKV or MP4 byte buffer.
pub fn list_subtitle_tracks(bytes: &[u8]) -> Result<Vec<SubtitleTrackInfo>> {
    match detect_container(bytes) {
        Some(ContainerKind::Matroska) => mkv::list_tracks(bytes),
        Some(ContainerKind::Mp4) => mp4::list_tracks(bytes),
        None => Err(SubError::UnsupportedFormat(
            "unrecognized container (expected MKV/WebM or MP4/MOV)".into(),
        )),
    }
}

/// Extracts a specific subtitle track (by `track_number`) into a [`Subtitle`].
pub fn extract_subtitle_track(bytes: &[u8], track_number: u64) -> Result<Subtitle> {
    match detect_container(bytes) {
        Some(ContainerKind::Matroska) => mkv::extract_track(bytes, track_number),
        Some(ContainerKind::Mp4) => mp4::extract_track(bytes, track_number),
        None => Err(SubError::UnsupportedFormat(
            "unrecognized container (expected MKV/WebM or MP4/MOV)".into(),
        )),
    }
}
