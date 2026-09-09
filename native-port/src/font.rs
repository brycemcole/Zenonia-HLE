use std::borrow::Cow;
use std::fmt;

use crate::animation_player::Rgb565Canvas;

pub const ASCII_FIRST: u8 = 0x21;
pub const ASCII_LAST: u8 = 0x7E;
pub const ASCII_GLYPHS: usize = 94;
pub const CHO_COUNT: usize = 19;
pub const JUNG_COUNT: usize = 21;
pub const JONG_COUNT: usize = 27;
const CHO_VARIANTS: usize = 12;
const JUNG_VARIANTS: usize = 7;
const JONG_VARIANTS: usize = 4;
const CHO_BLOCK: usize = CHO_COUNT * CHO_VARIANTS;
const JUNG_BLOCK: usize = JUNG_COUNT * JUNG_VARIANTS;
const JONG_BLOCK: usize = JONG_COUNT * JONG_VARIANTS;
const KOREAN_GLYPHS: usize = CHO_BLOCK + JUNG_BLOCK + JONG_BLOCK + 5;
const NUMERIC_GLYPHS: usize = 19;
const ADVANCE_TABLE_BYTES: usize = 0x61;
const KOREAN_TRAILING_BYTES: usize = 2;
const HANGUL_FIRST: u32 = 0xAC00;
const HANGUL_LAST: u32 = 0xD7A3;

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub enum Ft2Kind {
    Ascii94,
    KoreanJamo,
    Numeric19,
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Ft2Font {
    width: u8,
    height: u8,
    bpg: usize,
    glyphs: usize,
    kind: Ft2Kind,
    hspace: u8,
    vspace: u8,
    advance_table: Option<Vec<u8>>,
    data: Vec<u8>,
}

impl Ft2Font {
    pub fn parse(bytes: &[u8]) -> Result<Self, Ft2Error> {
        if bytes.len() < 2 {
            return Err(Ft2Error::TooShort { len: bytes.len() });
        }
        let (width, height) = (bytes[0], bytes[1]);
        if width == 0 || height == 0 {
            return Err(Ft2Error::ZeroSize);
        }
        let bpg = (usize::from(width) * usize::from(height)).div_ceil(8);
        let body = bytes.len() - 2;
        let (glyphs, kind, advance_table) = if bytes.len() == 2 + ASCII_GLYPHS * bpg {
            (ASCII_GLYPHS, Ft2Kind::Ascii94, None)
        } else if bytes.len() == 2 + ASCII_GLYPHS * bpg + ADVANCE_TABLE_BYTES {
            (
                ASCII_GLYPHS,
                Ft2Kind::Ascii94,
                Some(bytes[2 + ASCII_GLYPHS * bpg..].to_vec()),
            )
        } else if bytes.len() == 2 + KOREAN_GLYPHS * bpg
            || bytes.len() == 2 + KOREAN_GLYPHS * bpg + KOREAN_TRAILING_BYTES
        {
            (KOREAN_GLYPHS, Ft2Kind::KoreanJamo, None)
        } else if bytes.len() == 2 + NUMERIC_GLYPHS * bpg {
            (NUMERIC_GLYPHS, Ft2Kind::Numeric19, None)
        } else if body < NUMERIC_GLYPHS * bpg {
            return Err(Ft2Error::Truncated {
                expected: 2 + NUMERIC_GLYPHS * bpg,
                len: bytes.len(),
            });
        } else {
            let glyphs = body / bpg;
            let trailing = body % bpg;
            if matches!(glyphs, ASCII_GLYPHS | KOREAN_GLYPHS | NUMERIC_GLYPHS) {
                return Err(Ft2Error::UnsupportedTrailingBytes { trailing });
            }
            return Err(Ft2Error::UnsupportedGlyphCount { glyphs });
        };
        Ok(Self {
            width,
            height,
            bpg,
            glyphs,
            kind,
            hspace: 0,
            vspace: 0,
            advance_table,
            data: bytes.to_vec(),
        })
    }

    pub fn width(&self) -> u8 {
        self.width
    }

    pub fn height(&self) -> u8 {
        self.height
    }

    pub fn bpg(&self) -> usize {
        self.bpg
    }

    pub fn glyph_count(&self) -> usize {
        self.glyphs
    }

    pub fn kind(&self) -> Ft2Kind {
        self.kind
    }

    pub fn hspace(&self) -> u8 {
        self.hspace
    }

    pub fn vspace(&self) -> u8 {
        self.vspace
    }

    pub fn set_hspace(&mut self, value: u8) {
        self.hspace = value;
    }

    pub fn set_vspace(&mut self, value: u8) {
        self.vspace = value;
    }

    pub fn raw_bytes(&self) -> &[u8] {
        &self.data
    }

    pub fn glyph(&self, index: usize) -> Option<&[u8]> {
        let start = 2 + index.checked_mul(self.bpg)?;
        self.data.get(start..start + self.bpg)
    }

    pub fn ascii_glyph(&self, c: u8) -> Option<&[u8]> {
        if self.kind != Ft2Kind::Ascii94 || !(ASCII_FIRST..=ASCII_LAST).contains(&c) {
            return None;
        }
        self.glyph(usize::from(c) - usize::from(ASCII_FIRST))
    }

    pub fn decompose_syllable(c: char) -> Option<(usize, usize, Option<usize>)> {
        let code = u32::from(c);
        if !(HANGUL_FIRST..=HANGUL_LAST).contains(&code) {
            return None;
        }
        let s = code - HANGUL_FIRST;
        let cho = (s / 588) as usize;
        let jung = (s % 588 / 28) as usize;
        let jong = (s % 28) as usize;
        Some((cho, jung, if jong == 0 { None } else { Some(jong - 1) }))
    }

    pub fn compose_syllable(&self, cho: usize, jung: usize, jong: Option<usize>) -> Option<Vec<u8>> {
        self.compose_syllable_variants(0, cho, 0, jung, 0, jong)
    }

    pub fn compose_syllable_variants(
        &self,
        cho_variant: usize,
        cho: usize,
        jung_variant: usize,
        jung: usize,
        jong_variant: usize,
        jong: Option<usize>,
    ) -> Option<Vec<u8>> {
        if self.kind != Ft2Kind::KoreanJamo
            || cho_variant >= CHO_VARIANTS
            || cho >= CHO_COUNT
            || jung_variant >= JUNG_VARIANTS
            || jung >= JUNG_COUNT
            || jong_variant >= JONG_VARIANTS
            || jong.is_some_and(|jong| jong >= JONG_COUNT)
        {
            return None;
        }
        let mut cell = vec![0u8; self.bpg];
        let parts = [
            (CHO_COUNT * cho_variant + cho, true),
            (CHO_BLOCK + JUNG_COUNT * jung_variant + jung, true),
            jong.map(|jong| (CHO_BLOCK + JUNG_BLOCK + JONG_COUNT * jong_variant + jong, true))
                .unwrap_or((0, false)),
        ];
        for (index, present) in parts {
            if !present {
                continue;
            }
            let part = self.glyph(index)?;
            for (accumulated, part) in cell.iter_mut().zip(part) {
                *accumulated |= part;
            }
        }
        Some(cell)
    }

    pub fn char_advance(&self, c: char) -> usize {
        let code = u32::from(c);
        if (u32::from(b' ')..=u32::from(ASCII_LAST)).contains(&code) {
            if let Some(value) = self
                .advance_table
                .as_ref()
                .and_then(|table| table.get(code as usize - usize::from(b' ')))
            {
                return usize::from(*value);
            }
            return self.default_advance();
        }
        if (HANGUL_FIRST..=HANGUL_LAST).contains(&code) {
            return self.default_advance();
        }
        0
    }

    fn default_advance(&self) -> usize {
        usize::from(self.width) + usize::from(self.hspace)
    }

    pub fn measure_text(&self, text: &str) -> usize {
        text.chars().map(|c| self.char_advance(c)).sum()
    }

    pub fn draw_text(
        &self,
        canvas: &mut Rgb565Canvas,
        text: &str,
        x: i32,
        y: i32,
        color: u16,
        clip: ClipRect,
    ) -> usize {
        let mut cursor = x;
        let mut total = 0usize;
        for c in text.chars() {
            let advance = self.char_advance(c);
            if let Some(cell) = self.cell_for_char(c) {
                self.blit_cell(canvas, &cell, cursor, y, color, clip);
            }
            cursor = cursor.saturating_add(advance as i32);
            total += advance;
        }
        total
    }

    fn cell_for_char(&self, c: char) -> Option<Cow<'_, [u8]>> {
        if c == ' ' || c.is_ascii_graphic() {
            return self.ascii_glyph(c as u8).map(Cow::Borrowed);
        }
        self.compose_syllable_decomposed(c).map(Cow::Owned)
    }

    fn compose_syllable_decomposed(&self, c: char) -> Option<Vec<u8>> {
        let (cho, jung, jong) = Self::decompose_syllable(c)?;
        self.compose_syllable(cho, jung, jong)
    }

    fn blit_cell(
        &self,
        canvas: &mut Rgb565Canvas,
        cell: &[u8],
        x: i32,
        y: i32,
        color: u16,
        clip: ClipRect,
    ) {
        let (width, height) = (i32::from(self.width), i32::from(self.height));
        let left = x.max(clip.left).max(0);
        let top = y.max(clip.top).max(0);
        let right = (x + width).min(clip.left.saturating_add(clip.width));
        let bottom = (y + height).min(clip.top.saturating_add(clip.height));
        if left >= right || top >= bottom {
            return;
        }
        let [red, green, blue] = expand_rgb565(color);
        let mut rgba = Vec::with_capacity(((right - left) * (bottom - top) * 4) as usize);
        for row in top..bottom {
            for column in left..right {
                let bit = (column - x) as usize + (row - y) as usize * self.width as usize;
                let set = cell[bit / 8] & (0x80 >> (bit % 8)) != 0;
                rgba.extend_from_slice(&[red, green, blue, u8::from(set) * 255]);
            }
        }
        canvas.blit_rgba(
            &rgba,
            (right - left) as usize,
            (bottom - top) as usize,
            left,
            top,
            0,
            0,
            false,
            false,
        );
    }
}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub struct ClipRect {
    pub left: i32,
    pub top: i32,
    pub width: i32,
    pub height: i32,
}

impl ClipRect {
    pub fn new(left: i32, top: i32, width: i32, height: i32) -> Self {
        Self {
            left,
            top,
            width,
            height,
        }
    }
}

fn expand_rgb565(color: u16) -> [u8; 3] {
    let red = (color >> 11) as u8;
    let green = ((color >> 5) & 63) as u8;
    let blue = (color & 31) as u8;
    [
        (red << 3) | (red >> 2),
        (green << 2) | (green >> 4),
        (blue << 3) | (blue >> 2),
    ]
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub enum Ft2Error {
    TooShort { len: usize },
    ZeroSize,
    Truncated { expected: usize, len: usize },
    UnsupportedGlyphCount { glyphs: usize },
    UnsupportedTrailingBytes { trailing: usize },
}

impl fmt::Display for Ft2Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooShort { len } => write!(f, "FT2 too short: {len} bytes"),
            Self::ZeroSize => write!(f, "FT2 glyph cell has zero size"),
            Self::Truncated { expected, len } => {
                write!(f, "FT2 needs {expected} bytes, only {len} present")
            }
            Self::UnsupportedGlyphCount { glyphs } => {
                write!(f, "FT2 has unsupported glyph count {glyphs}")
            }
            Self::UnsupportedTrailingBytes { trailing } => {
                write!(f, "FT2 has unsupported trailing byte count {trailing}")
            }
        }
    }
}

impl std::error::Error for Ft2Error {}
