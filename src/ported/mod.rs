//! Compatibility modules for the former Rust ports. Shared operations use the
//! native protocol and export implementations where the legacy contracts match.

pub mod actions;
#[allow(dead_code, clippy::all)]
pub mod async_seam_proof;
pub mod crypto;
pub mod dh;
#[allow(dead_code, clippy::all)]
pub mod entities;
pub mod errors;
#[allow(dead_code, clippy::all)]
pub mod establishment;
pub mod framing;
pub mod handshake;
#[allow(dead_code, clippy::all)]
pub mod locking;
#[allow(dead_code, clippy::all)]
pub mod ogg_tags;
#[allow(dead_code, clippy::all)]
pub mod outbox;
#[allow(dead_code, clippy::all)]
pub mod protected;
#[allow(dead_code, clippy::all)]
pub mod receive;
pub mod rekey;
#[allow(dead_code, clippy::all)]
pub mod schema_secret_tl;
pub mod sequence;
#[cfg(feature = "desktop-export")]
#[allow(dead_code, clippy::all)]
pub mod tdexport_html_qurl;
#[cfg(feature = "desktop-export")]
#[allow(dead_code, clippy::all)]
pub mod tdexport_html_safe;
#[cfg(feature = "desktop-export")]
#[allow(dead_code, clippy::all)]
pub mod tdexport_json_serialize;
#[cfg(feature = "desktop-export")]
#[allow(dead_code, clippy::all)]
pub mod tdexport_mime_globs;
#[cfg(feature = "desktop-export")]
#[allow(dead_code, clippy::all)]
pub mod tdexport_model_format;
#[cfg(feature = "desktop-export")]
#[allow(dead_code, clippy::all)]
pub mod tdexport_qt_icc;
#[cfg(feature = "desktop-export")]
#[allow(dead_code, clippy::all)]
pub mod tdexport_qt_jpeg;
#[cfg(feature = "desktop-export")]
#[allow(dead_code, clippy::all)]
pub mod tdexport_qt_scale;
#[allow(dead_code, clippy::all)]
pub mod temporary;
#[cfg(feature = "tools")]
#[allow(dead_code, clippy::all)]
pub mod tool_check_test_matrix;
#[cfg(feature = "tools")]
#[allow(dead_code, clippy::all)]
pub mod tool_generate_schema;
#[allow(dead_code, clippy::all)]
pub mod visualization;
