//! # `subbitmap`
//!
//! Zero-dependency Pure-Rust bitmap subtitle codecs for the `subcore` workspace:
//! - **Blu-ray PGS / SUP (`.sup`)** — full binary load & save (`PCS`, `WDS`, `PDS`, `ODS`
//!   multi-fragment reassembly, `END`, RLE codec, 90 kHz PTS timing).
//! - **DVD VobSub (`.idx` + `.sub`)** — `.idx` palette/timestamp parser (`rrggbb` and
//!   `aarrggbb`), MPEG-2 PS private_stream_1 demuxer, SPU control table & 2-bpp interlaced RLE decoder.
//! - **Bitmap & OCR prep** — BT.709 YCbCr ↔ RGB, transparent-bounds trimming, OCR binarization,
//!   and uncompressed-DEFLATE PNG writer.

pub mod bitmap;
pub mod pgs;
pub mod vobsub;

pub use bitmap::{IndexedBitmap, RgbaBitmap, RgbaColor, ycbcr_bt709_to_rgba, rgba_to_ycbcr_bt709};
pub use pgs::{SupCue, encode_pgs, parse_pgs};
pub use vobsub::{VobSubCue, VobSubIndex, decode_vobsub_spu, extract_vobsub_cues};
