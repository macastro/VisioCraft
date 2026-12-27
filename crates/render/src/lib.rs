//! VisioCraft rendering (L3): the single source of pixels.
//!
//! [`build`] turns a page into a [`Scene`] — a display list of filled/stroked paths and text in
//! page coordinates (inches, y-up). The canvas, SVG/PDF/PNG export and the web app all draw the
//! same scene. [`rasterize`] paints it with tiny-skia for a view (any zoom/scroll), culling items
//! outside the view and simplifying items too small to see (levels of detail).
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]

mod effects;
mod raster;
mod scene;

pub use raster::{TILE, Tiles, View, decode_png, encode_png, rasterize, rasterize_tile};
pub use scene::{Cap, Item, Paint, Scene, SceneOptions, Stroke, TextRun, build, parse_color};
pub use tiny_skia::Pixmap;
