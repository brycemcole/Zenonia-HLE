use std::fmt;

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MplFile {
    tag: u16,
    header_word_count: u16,
    header_words: Vec<u16>,
    palette: Vec<u8>,
    raw: Vec<u8>,
}

impl MplFile {
    pub fn parse(bytes: &[u8]) -> Result<Self, MplError> {
        if bytes.len() < 6 {
            return Err(MplError::TooShort { len: bytes.len() });
        }
        let tag = u16::from_le_bytes(bytes[0..2].try_into().unwrap());
        let header_word_count = u16::from_le_bytes(bytes[2..4].try_into().unwrap());
        let header_size = 4usize
            .checked_add(usize::from(header_word_count) * 2)
            .ok_or(MplError::HeaderOverflow)?;
        if header_size > bytes.len() {
            return Err(MplError::TruncatedHeader {
                header_size,
                len: bytes.len(),
            });
        }
        let header_words = bytes[4..header_size]
            .chunks_exact(2)
            .map(|chunk| u16::from_le_bytes(chunk.try_into().unwrap()))
            .collect();
        let palette = bytes[header_size..].to_vec();
        Ok(Self {
            tag,
            header_word_count,
            header_words,
            palette,
            raw: bytes.to_vec(),
        })
    }

    pub fn tag(&self) -> u16 {
        self.tag
    }

    pub fn header_word_count(&self) -> u16 {
        self.header_word_count
    }

    pub fn header_words(&self) -> &[u16] {
        &self.header_words
    }

    pub fn palette_bytes(&self) -> &[u8] {
        &self.palette
    }

    pub fn palette_entries(&self) -> impl Iterator<Item = u16> + '_ {
        self.palette
            .chunks_exact(2)
            .map(|chunk| u16::from_le_bytes([chunk[0], chunk[1]]))
    }

    pub fn palette_entry_count(&self) -> usize {
        self.palette.len() / 2
    }

    pub fn has_odd_trailing_byte(&self) -> bool {
        self.palette.len() % 2 == 1
    }

    pub fn palette_trailing_byte(&self) -> Option<u8> {
        if self.has_odd_trailing_byte() {
            self.palette.last().copied()
        } else {
            None
        }
    }

    pub fn raw_bytes(&self) -> &[u8] {
        &self.raw
    }
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub enum MplError {
    TooShort { len: usize },
    HeaderOverflow,
    TruncatedHeader { header_size: usize, len: usize },
}

impl fmt::Display for MplError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooShort { len } => write!(f, "MPL too short: {len} bytes"),
            Self::HeaderOverflow => write!(f, "MPL header size overflow"),
            Self::TruncatedHeader { header_size, len } => {
                write!(
                    f,
                    "MPL header needs {header_size} bytes, only {len} present"
                )
            }
        }
    }
}

impl std::error::Error for MplError {}


#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MplPalettes {
    variants: Vec<Vec<u16>>,
}

impl MplPalettes {
    pub fn parse(bytes: &[u8]) -> Result<Self, MplPaletteError> {
        if bytes.len() < 2 {
            return Err(MplPaletteError::Truncated);
        }
        if bytes[0] != 0x30 {
            return Err(MplPaletteError::UnsupportedFormat(bytes[0]));
        }
        let count = usize::from(bytes[1]);
        if count == 0 {
            return Err(MplPaletteError::Empty);
        }
        let header_end = 2 + count * 4;
        if bytes.len() < header_end {
            return Err(MplPaletteError::Truncated);
        }
        let offsets: Vec<usize> = bytes[2..header_end]
            .chunks_exact(4)
            .map(|value| u32::from_le_bytes(value.try_into().unwrap()) as usize)
            .collect();
        if offsets[0] != header_end {
            return Err(MplPaletteError::InvalidOffset { variant: 0 });
        }
        for (variant, &start) in offsets.iter().enumerate() {
            if start >= bytes.len() || (variant > 0 && start <= offsets[variant - 1]) {
                return Err(MplPaletteError::InvalidOffset { variant });
            }
        }
        let mut variants = Vec::with_capacity(count);
        for (variant, &start) in offsets.iter().enumerate() {
            let end = offsets.get(variant + 1).copied().unwrap_or(bytes.len());
            let colors = if bytes[start] == 0 { 256 } else { usize::from(bytes[start]) };
            if end - start != 1 + colors * 2 {
                return Err(MplPaletteError::InvalidRecord { variant });
            }
            variants.push(bytes[start + 1..end].chunks_exact(2)
                .map(|color| u16::from_le_bytes(color.try_into().unwrap()))
                .collect());
        }
        Ok(Self { variants })
    }

    pub fn variant_count(&self) -> usize {
        self.variants.len()
    }

    pub fn palette(&self, variant: usize) -> Option<&[u16]> {
        self.variants.get(variant).map(Vec::as_slice)
    }
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub enum MplPaletteError {
    Truncated,
    UnsupportedFormat(u8),
    Empty,
    InvalidOffset { variant: usize },
    InvalidRecord { variant: usize },
}

impl fmt::Display for MplPaletteError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Truncated => write!(f, "truncated MPL palette header"),
            Self::UnsupportedFormat(format) => write!(f, "unsupported MPL palette format {format:#04x}"),
            Self::Empty => write!(f, "MPL has no palette variants"),
            Self::InvalidOffset { variant } => write!(f, "invalid MPL variant {variant} offset"),
            Self::InvalidRecord { variant } => write!(f, "invalid MPL variant {variant} record"),
        }
    }
}

impl std::error::Error for MplPaletteError {}
