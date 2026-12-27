//! @trace REQ-PURE-014 — external font inputs for the rasterization carrier.
//!
//! The three engines read the same in-memory bytes. A missing or non-SFNT
//! font is an explicit error (exit code 2); no font bytes are embedded here.

use std::fmt;
use std::fs;
use std::path::PathBuf;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FontId {
    Sans,
    Serif,
    Cjk,
}

impl FontId {
    pub fn env_var(self) -> &'static str {
        match self {
            FontId::Sans => "BAO_FONT_SANS",
            FontId::Serif => "BAO_FONT_SERIF",
            FontId::Cjk => "BAO_FONT_CJK",
        }
    }

    /// Default paths verified with `fc-list` on the development host
    /// (2026-12-08). The farm image must be verified separately; override
    /// with the environment variables above when the paths differ.
    pub fn default_path(self) -> &'static str {
        match self {
            FontId::Sans => "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
            FontId::Serif => "/usr/share/fonts/truetype/freefont/FreeSerif.ttf",
            FontId::Cjk => "/usr/share/fonts/truetype/droid/DroidSansFallbackFull.ttf",
        }
    }

    pub fn path(self) -> PathBuf {
        match std::env::var(self.env_var()) {
            Ok(value) => PathBuf::from(value),
            Err(_) => PathBuf::from(self.default_path()),
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            FontId::Sans => "dejavu-sans",
            FontId::Serif => "free-serif",
            FontId::Cjk => "droid-sans-fallback",
        }
    }
}

pub struct FontInput {
    pub id: FontId,
    pub path: PathBuf,
    pub bytes: Vec<u8>,
}

impl FontInput {
    pub fn load(id: FontId) -> Result<Self, String> {
        let path = id.path();
        let bytes = fs::read(&path)
            .map_err(|error| format!("cannot read font {}: {error}", path.display()))?;
        if !has_sfnt_magic(&bytes) {
            return Err(format!(
                "{} is not a TrueType/OpenType font",
                path.display()
            ));
        }
        Ok(FontInput { id, path, bytes })
    }
}

impl fmt::Debug for FontInput {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FontInput")
            .field("id", &self.id)
            .field("path", &self.path)
            .field("bytes", &self.bytes.len())
            .finish()
    }
}

fn has_sfnt_magic(bytes: &[u8]) -> bool {
    let Some(head) = bytes.get(..4) else {
        return false;
    };
    matches!(head, [0x00, 0x01, 0x00, 0x00] | b"OTTO" | b"true" | b"ttcf")
}
