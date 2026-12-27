//! @trace REQ-PURE-014
//!
//! Pixel comparison carrier for the FreeType → swash/fontdue decision.
//! Modules are pure data/engine adapters; `main.rs` owns the CLI.

pub mod bitmap;
pub mod corpus;
pub mod fontdue_engine;
pub mod fonts;
pub mod freetype_engine;
pub mod judge;
pub mod skrifa_swash_engine;
pub mod swash_engine;
