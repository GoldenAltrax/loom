//! Loom: a small real-time graphics core for the web.
//!
//! It knows nothing about any particular site. Effects are written against the
//! [`gpu::Gpu`] trait, so the drawing layer can be swapped without touching them.

pub mod camera;
pub mod gpu;
pub mod math;
pub mod motion;
pub mod quality;
pub mod swell;

#[cfg(target_arch = "wasm32")]
pub mod webgl;
