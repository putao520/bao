//! @trace REQ-PURE-014 — incumbent FreeType rasterization through freetype-sys.
//!
//! The production fonts stack links the same registry `freetype-sys` crate
//! (pkg-config on Linux, `bundled` on Android/OHOS). This carrier renders one
//! glyph at a time with `FT_Render_Glyph(FT_RENDER_MODE_NORMAL)`; embedded
//! bitmap strikes are excluded with `FT_LOAD_NO_BITMAP` so the comparison is
//! between outline rasterizers.

use std::ptr;

use freetype_sys as ft;

use crate::bitmap::{Bitmap, RenderedGlyph};

pub struct FreeTypeEngine {
    library: ft::FT_Library,
    face: ft::FT_Face,
    // The face references the memory passed to FT_New_Memory_Face. The Vec
    // keeps that allocation alive for the lifetime of the face; the leading
    // underscore marks it as a lifetime anchor rather than useful state.
    _bytes: Vec<u8>,
}

impl FreeTypeEngine {
    pub fn new(bytes: Vec<u8>) -> Result<Self, String> {
        let mut library: ft::FT_Library = ptr::null_mut();
        let init = unsafe { ft::FT_Init_FreeType(&mut library) };
        if init != 0 {
            return Err(format!("FT_Init_FreeType failed with error {init}"));
        }
        let mut face: ft::FT_Face = ptr::null_mut();
        let created = unsafe {
            ft::FT_New_Memory_Face(
                library,
                bytes.as_ptr() as *const ft::FT_Byte,
                bytes.len() as ft::FT_Long,
                0,
                &mut face,
            )
        };
        if created != 0 || face.is_null() {
            unsafe {
                ft::FT_Done_FreeType(library);
            }
            return Err(format!("FT_New_Memory_Face failed with error {created}"));
        }
        let selected = unsafe { ft::FT_Select_Charmap(face, ft::FT_ENCODING_UNICODE) };
        if selected != 0 {
            unsafe {
                ft::FT_Done_Face(face);
                ft::FT_Done_FreeType(library);
            }
            return Err(format!(
                "FT_Select_Charmap(Unicode) failed with error {selected}"
            ));
        }
        Ok(FreeTypeEngine {
            library,
            face,
            _bytes: bytes,
        })
    }

    pub fn units_per_em(&self) -> u32 {
        unsafe { (*self.face).units_per_EM as u32 }
    }

    fn glyph_index(&self, ch: char) -> u32 {
        unsafe { ft::FT_Get_Char_Index(self.face, ch as ft::FT_ULong) }
    }

    /// Renders one glyph. `hint` maps to FreeType's default hinting versus
    /// `FT_LOAD_NO_HINTING`; the returned bitmap uses the canonical
    /// `bitmap_left`/`bitmap_top` placement.
    pub fn render(&mut self, ch: char, ppem: u16, hint: bool) -> Result<RenderedGlyph, String> {
        let glyph_index = self.glyph_index(ch);
        if glyph_index == 0 {
            return Err(format!(
                "character U+{:04X} has no glyph in the FreeType charmap",
                ch as u32
            ));
        }
        let sized = unsafe { ft::FT_Set_Pixel_Sizes(self.face, 0, ppem as ft::FT_UInt) };
        if sized != 0 {
            return Err(format!(
                "FT_Set_Pixel_Sizes({ppem}) failed with error {sized}"
            ));
        }
        let mut flags = ft::FT_LOAD_NO_BITMAP as ft::FT_Int32;
        if !hint {
            flags |= ft::FT_LOAD_NO_HINTING;
        }
        let loaded = unsafe { ft::FT_Load_Glyph(self.face, glyph_index, flags) };
        if loaded != 0 {
            return Err(format!(
                "FT_Load_Glyph(U+{:04X}) failed with error {loaded}",
                ch as u32
            ));
        }
        let slot = unsafe { (*self.face).glyph };
        if slot.is_null() {
            return Err("FreeType face exposes no glyph slot".to_string());
        }
        let rendered = unsafe { ft::FT_Render_Glyph(slot, ft::FT_RENDER_MODE_NORMAL) };
        if rendered != 0 {
            return Err(format!(
                "FT_Render_Glyph(U+{:04X}) failed with error {rendered}",
                ch as u32
            ));
        }
        // SAFETY: slot is the face's own glyph slot and remains valid until
        // the next FT_Load_Glyph/FT_Render_Glyph call; the bitmap is read
        // immediately and copied before returning.
        unsafe {
            let bitmap = &(*slot).bitmap;
            if i32::from(bitmap.pixel_mode) != ft::FT_PIXEL_MODE_GRAY as i32 {
                return Err(format!(
                    "FreeType produced pixel mode {} instead of FT_PIXEL_MODE_GRAY",
                    bitmap.pixel_mode
                ));
            }
            let width = bitmap.width.max(0) as usize;
            let height = bitmap.rows.max(0) as usize;
            if width == 0 || height == 0 {
                let bitmap =
                    Bitmap::new((*slot).bitmap_left, (*slot).bitmap_top, 0, 0, Vec::new())?;
                return Ok(RenderedGlyph {
                    glyph_id: glyph_index,
                    bitmap,
                });
            }
            if bitmap.buffer.is_null() {
                return Err("FreeType returned a null bitmap buffer".to_string());
            }
            if bitmap.pitch == 0 {
                return Err(format!(
                    "FreeType returned pitch 0 for a {width}x{height} bitmap"
                ));
            }
            let mut coverage = Vec::with_capacity(width * height);
            for row in 0..height {
                // FreeType docs: pitch is the offset to add to a bitmap
                // pointer in order to go down one row; it is negative for
                // up-flow bitmaps. The signed offset is applied as-is so the
                // up-flow layout is traversed, never silently flipped.
                let row_offset = row_offset(row, bitmap.pitch);
                let row_ptr = bitmap.buffer.offset(row_offset);
                let row_slice = std::slice::from_raw_parts(row_ptr as *const u8, width);
                coverage.extend_from_slice(row_slice);
            }
            let bitmap = Bitmap::new(
                (*slot).bitmap_left,
                (*slot).bitmap_top,
                width,
                height,
                coverage,
            )?
            .with_source_pitch(bitmap.pitch);
            Ok(RenderedGlyph {
                glyph_id: glyph_index,
                bitmap,
            })
        }
    }
}

fn row_offset(row: usize, pitch: i32) -> isize {
    row as isize * pitch as isize
}

impl Drop for FreeTypeEngine {
    fn drop(&mut self) {
        unsafe {
            if !self.face.is_null() {
                ft::FT_Done_Face(self.face);
            }
            if !self.library.is_null() {
                ft::FT_Done_FreeType(self.library);
            }
        }
        self.face = ptr::null_mut();
        self.library = ptr::null_mut();
        self._bytes.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_bytes_that_are_not_a_font() {
        let engine = FreeTypeEngine::new(vec![0u8; 8]);
        assert!(engine.is_err());
    }

    #[test]
    fn row_offset_keeps_the_pitch_sign() {
        assert_eq!(row_offset(0, 4), 0);
        assert_eq!(row_offset(3, 4), 12);
        assert_eq!(row_offset(3, -4), -12);
    }
}
