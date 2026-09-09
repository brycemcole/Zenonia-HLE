use flate2::read::ZlibDecoder;
use std::fmt;
use std::io::Read;
use std::path::{Path, PathBuf};

pub const PZA_ACTION_COUNT: usize = 104;
pub const PZA_FILE_COUNT: usize = 4;
pub const PZF_FILE_COUNT: usize = 19;
pub const PZD_FILE_COUNT: usize = 108;
pub const DIRECTION_COUNT: usize = 8;

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub struct AttackContactFrame {
    pub frame: i32,
    pub frame_count: i32,
    pub crash_frames: [i8; 3],
    pub interval: i8,
    pub frame_updated: bool,
    pub indirect_guard_blocks: bool,
    pub interval_exception: bool,
    pub check_only: bool,
}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub struct AttackContactLatch {
    armed: bool,
    previous_accepted_frame: i8,
}

impl AttackContactLatch {
    pub fn new(previous_accepted_frame: i8) -> Self {
        Self { armed: false, previous_accepted_frame }
    }

    pub fn arm(&mut self) { self.armed = true; }
    pub fn cancel(&mut self) { self.armed = false; }
    pub fn armed(&self) -> bool { self.armed }
    pub fn previous_accepted_frame(&self) -> i8 { self.previous_accepted_frame }

    pub fn evaluate(&mut self, input: AttackContactFrame) -> Option<bool> {
        if input.frame_count <= 0 || input.frame < 0 || input.crash_frames.iter().any(|&frame| frame < -1) {
            return None;
        }
        if input.indirect_guard_blocks || !self.armed || !input.frame_updated { return Some(false); }
        let last = input.frame_count - 1;
        let [a, b, c] = input.crash_frames.map(|frame| i32::from(frame).min(last));
        let f = input.frame;
        let (candidate, terminal) = if a == -1 {
            (f == last, last)
        } else if b == -1 && c == -1 {
            (f == a || (a == 0 && f == 1), a)
        } else if b == -1 {
            ((a..=c).contains(&f), c)
        } else if c == -1 {
            (f == a || f == b, b)
        } else {
            (f == a || f == b || f == c, c)
        };
        if !input.check_only && f >= terminal { self.armed = false; }
        if !candidate { return Some(false); }
        if input.interval > 1 && f != a && self.previous_accepted_frame >= 0
            && (f - i32::from(self.previous_accepted_frame)).max(0) % i32::from(input.interval) != 0
            && !input.interval_exception {
            return Some(false);
        }
        self.previous_accepted_frame = f as i8;
        Some(true)
    }
}

pub(crate) fn decode_indexed_container(
    bytes: &[u8],
    format: &'static str,
) -> Result<(Vec<usize>, Vec<u8>), AnimationError> {
    if bytes.len() < 7 {
        return Err(AnimationError::Truncated {
            format,
            actual: bytes.len(),
        });
    }
    let count = u16::from_le_bytes([bytes[5], bytes[6]]) as usize;
    let table_end = 7 + (count + 1) * 4;
    if count == 0 || table_end + 4 > bytes.len() {
        return Err(AnimationError::Truncated {
            format,
            actual: bytes.len(),
        });
    }
    let mut offsets = Vec::with_capacity(count + 1);
    for i in 0..=count {
        let offset = read_u32(bytes, 7 + i * 4)? as usize;
        if (i == 0 && offset != 0) || offsets.last().is_some_and(|previous| offset <= *previous) {
            return Err(AnimationError::InvalidLayout {
                format,
                reason: "offset ordering",
            });
        }
        offsets.push(offset);
    }
    let compressed_len = read_u32(bytes, table_end)? as usize;
    let start = table_end + 4;
    if start.checked_add(compressed_len) != Some(bytes.len()) {
        return Err(AnimationError::InvalidLayout {
            format,
            reason: "compressed length",
        });
    }
    let expected = *offsets.last().unwrap();
    if expected > 64 * 1024 * 1024 {
        return Err(AnimationError::InvalidLayout {
            format,
            reason: "expanded size limit",
        });
    }
    let mut decoder = ZlibDecoder::new(&bytes[start..]);
    let mut expanded = Vec::new();
    decoder
        .by_ref()
        .take(expected as u64 + 1)
        .read_to_end(&mut expanded)
        .map_err(|source| AnimationError::Decompression {
            format,
            source: source.to_string(),
        })?;
    if expanded.len() != expected || decoder.total_in() as usize != compressed_len {
        return Err(AnimationError::InvalidLayout {
            format,
            reason: "expanded length",
        });
    }
    Ok((offsets, expanded))
}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub struct PzaEntry {
    image_index: u16,
    hold_byte: u8,
    dx: i16,
    dy: i16,
    flag: u8,
}

impl PzaEntry {
    pub fn image_index(self) -> u16 {
        self.image_index
    }

    /// Byte at file offset +2, stored by the retail parser to runtime struct
    /// +0x8. Its timing meaning is inferred from value distribution, not from a
    /// located consumer read; see
    /// diagnostics/re/animation-pza-entry-timing-20260907.md.
    pub fn hold_byte(self) -> u8 {
        self.hold_byte
    }

    pub fn dx(self) -> i16 {
        self.dx
    }

    pub fn dy(self) -> i16 {
        self.dy
    }

    pub fn flag(self) -> u8 {
        self.flag
    }

    pub fn flags(self) -> [u8; 2] {
        [self.hold_byte, self.flag]
    }
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct PzaResource {
    class_id: u8,
    declared_length: u32,
    actions: Vec<Vec<PzaEntry>>,
}

impl PzaResource {
    pub fn parse(bytes: &[u8]) -> Result<Self, AnimationError> {
        if bytes.len() < 15 {
            return Err(AnimationError::Truncated {
                format: "PZA",
                actual: bytes.len(),
            });
        }
        if &bytes[0..4] != b"PZA\x01" {
            return Err(AnimationError::InvalidMagic { format: "PZA" });
        }
        let class_id = bytes[4];
        let (offsets, expanded) = decode_indexed_container(bytes, "PZA")?;
        let offset_count = offsets.len();
        let declared_length = (offset_count - 1) as u32;
        let mut actions = Vec::with_capacity(offset_count - 1);
        for index in 0..offset_count - 1 {
            let start = offsets[index];
            let end = offsets[index + 1];
            let span = &expanded[start..end];
            if span.len() < 9 || (span.len() - 1) % 8 != 0 {
                return Err(AnimationError::InvalidLayout {
                    format: "PZA action",
                    reason: "entry span",
                });
            }
            let count = span[0] as usize;
            if count == 0 || count != (span.len() - 1) / 8 {
                return Err(AnimationError::InvalidLayout {
                    format: "PZA action",
                    reason: "entry count",
                });
            }
            let mut entries = Vec::with_capacity(count);
            for entry_index in 0..count {
                let cursor = 1 + entry_index * 8;
                entries.push(PzaEntry {
                    image_index: u16::from_le_bytes([span[cursor], span[cursor + 1]]),
                    hold_byte: span[cursor + 2],
                    dx: i16::from_le_bytes([span[cursor + 3], span[cursor + 4]]),
                    dy: i16::from_le_bytes([span[cursor + 5], span[cursor + 6]]),
                    flag: span[cursor + 7],
                });
            }
            actions.push(entries);
        }
        if actions.len() != PZA_ACTION_COUNT {
            return Err(AnimationError::InvalidLayout {
                format: "PZA",
                reason: "expected 104 actions",
            });
        }
        Ok(Self {
            class_id,
            declared_length,
            actions,
        })
    }

    pub fn class_id(&self) -> u8 {
        self.class_id
    }

    pub fn declared_length(&self) -> u32 {
        self.declared_length
    }

    pub fn action_count(&self) -> usize {
        self.actions.len()
    }

    pub fn action(&self, index: usize) -> Option<&[PzaEntry]> {
        self.actions.get(index).map(Vec::as_slice)
    }

    pub fn entry_count(&self, action: usize) -> usize {
        self.action(action).map_or(0, <[PzaEntry]>::len)
    }

    pub fn entry(&self, action: usize, frame: usize) -> Option<PzaEntry> {
        self.action(action)
            .and_then(|entries| entries.get(frame).copied())
    }
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct PzfFrame {
    bytes: Vec<u8>,
    pieces: Vec<PzfPiece>,
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct PzfPiece {
    pub image_index: u16,
    pub dx: i16,
    pub dy: i16,
    pub effects: Vec<PzfEffect>,
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct PzfEffect {
    pub opcode: u8,
    pub payload: Option<[u8; 4]>,
}

impl PzfFrame {
    pub fn pieces(&self) -> &[PzfPiece] {
        &self.pieces
    }

    pub fn depth(&self) -> u8 {
        self.pieces.iter().flat_map(|piece| &piece.effects)
            .find_map(|effect| (117..=126).contains(&effect.opcode).then(|| effect.opcode - 116))
            .unwrap_or(0)
    }

    fn parse(bytes: &[u8], mode: u8) -> Result<Self, AnimationError> {
        let invalid = || AnimationError::InvalidLayout {
            format: "PZF frame",
            reason: "piece layout",
        };
        if bytes.len() < 2 || mode > 3 {
            return Err(invalid());
        }
        let mut position = match mode {
            0 => 2 + 4 * (bytes[1] >> 4) as usize + 8 * (bytes[1] & 15) as usize,
            1 => 2 + 8 * bytes[1] as usize,
            2 => 2 + 4 * bytes[1] as usize,
            3 => 3 + 8 * (bytes[1] as usize + *bytes.get(2).ok_or_else(invalid)? as usize),
            _ => return Err(invalid()),
        };
        let mut pieces = Vec::with_capacity(bytes[0] as usize);
        for _ in 0..bytes[0] {
            let record = bytes.get(position..position + 7).ok_or_else(invalid)?;
            position += 7;
            let mut effects = Vec::with_capacity(record[6] as usize);
            for _ in 0..record[6] {
                let opcode = *bytes.get(position).ok_or_else(invalid)?;
                position += 1;
                let payload = if (101..=116).contains(&opcode) || opcode == 127 {
                    let value = bytes.get(position..position + 4).ok_or_else(invalid)?;
                    position += 4;
                    Some(value.try_into().unwrap())
                } else {
                    None
                };
                effects.push(PzfEffect { opcode, payload });
            }
            pieces.push(PzfPiece {
                image_index: u16::from_le_bytes(record[0..2].try_into().unwrap()),
                dx: i16::from_le_bytes(record[2..4].try_into().unwrap()),
                dy: i16::from_le_bytes(record[4..6].try_into().unwrap()),
                effects,
            });
        }
        if position != bytes.len() {
            return Err(invalid());
        }
        Ok(Self {
            bytes: bytes.to_vec(),
            pieces,
        })
    }

    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }

    pub fn entry_count(&self) -> u16 {
        self.bytes[0] as u16
    }
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct PzfResource {
    class_id: u8,
    declared_length: u32,
    frames: Vec<PzfFrame>,
    global_table: Vec<u8>,
}

impl PzfResource {
    pub fn parse(bytes: &[u8]) -> Result<Self, AnimationError> {
        if bytes.len() < 15 {
            return Err(AnimationError::Truncated {
                format: "PZF",
                actual: bytes.len(),
            });
        }
        if &bytes[0..4] != b"PZF\x01" {
            return Err(AnimationError::InvalidMagic { format: "PZF" });
        }
        let class_id = bytes[4];
        if class_id & 15 != 1 {
            return Err(AnimationError::InvalidLayout {
                format: "PZF",
                reason: "unsupported piece encoding",
            });
        }
        let (offsets, expanded) = decode_indexed_container(bytes, "PZF")?;
        let offset_count = offsets.len();
        let declared_length = (offset_count - 1) as u32;
        let frame_end = expanded.len();
        let mut frames = Vec::with_capacity(offset_count - 1);
        for index in 0..offset_count - 1 {
            let start = offsets[index];
            let end = offsets[index + 1];
            if end <= start || end > expanded.len() || end - start < 2 {
                return Err(AnimationError::InvalidLayout {
                    format: "PZF frame",
                    reason: "frame span",
                });
            }
            frames.push(PzfFrame::parse(&expanded[start..end], class_id >> 4)?);
        }
        let global_table = expanded[frame_end..].to_vec();
        Ok(Self {
            class_id,
            declared_length,
            frames,
            global_table,
        })
    }

    pub fn class_id(&self) -> u8 {
        self.class_id
    }

    pub fn declared_length(&self) -> u32 {
        self.declared_length
    }

    pub fn frame_count(&self) -> usize {
        self.frames.len()
    }

    pub fn frame(&self, index: usize) -> Option<&PzfFrame> {
        self.frames.get(index)
    }

    pub fn global_table(&self) -> &[u8] {
        &self.global_table
    }
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct AnimationSet {
    pub pza: Vec<(PathBuf, PzaResource)>,
    pub pzf: Vec<(PathBuf, PzfResource)>,
    pub pzd: Vec<PathBuf>,
    pub action_table: PathBuf,
}

pub fn load_animation_set(root: impl AsRef<Path>) -> Result<AnimationSet, AnimationError> {
    let root = root.as_ref();
    let mut pza_paths = sorted_files(root, 1, "pza")?;
    let mut pzf_paths = sorted_files(root, 2, "pzf")?;
    let mut pzd_paths = sorted_files(root, 3, "pzd")?;
    if pza_paths.len() != PZA_FILE_COUNT {
        return Err(AnimationError::Count {
            format: "PZA",
            expected: PZA_FILE_COUNT,
            actual: pza_paths.len(),
        });
    }
    if pzf_paths.len() != PZF_FILE_COUNT {
        return Err(AnimationError::Count {
            format: "PZF",
            expected: PZF_FILE_COUNT,
            actual: pzf_paths.len(),
        });
    }
    if pzd_paths.len() != PZD_FILE_COUNT {
        return Err(AnimationError::Count {
            format: "PZD",
            expected: PZD_FILE_COUNT,
            actual: pzd_paths.len(),
        });
    }
    pza_paths.sort();
    pzf_paths.sort();
    pzd_paths.sort();
    let pza = pza_paths
        .into_iter()
        .map(|path| {
            let bytes = std::fs::read(&path).map_err(|source| AnimationError::Io {
                path: path.clone(),
                source: source.to_string(),
            })?;
            Ok((path, PzaResource::parse(&bytes)?))
        })
        .collect::<Result<Vec<_>, AnimationError>>()?;
    let pzf = pzf_paths
        .into_iter()
        .map(|path| {
            let bytes = std::fs::read(&path).map_err(|source| AnimationError::Io {
                path: path.clone(),
                source: source.to_string(),
            })?;
            Ok((path, PzfResource::parse(&bytes)?))
        })
        .collect::<Result<Vec<_>, AnimationError>>()?;
    let action_table = root
        .parent()
        .map(|path| path.join("data/XlsPCAction.zt1"))
        .filter(|path| path.is_file())
        .unwrap_or_else(|| root.join("XlsPCAction.zt1"));
    if !action_table.is_file() {
        return Err(AnimationError::Io {
            path: action_table,
            source: "missing XlsPCAction.zt1".to_string(),
        });
    }
    Ok(AnimationSet {
        pza,
        pzf,
        pzd: pzd_paths,
        action_table,
    })
}

fn sorted_files(
    root: &Path,
    depth: usize,
    extension: &str,
) -> Result<Vec<PathBuf>, AnimationError> {
    fn visit(
        root: &Path,
        current: &Path,
        depth: usize,
        extension: &str,
        output: &mut Vec<PathBuf>,
    ) -> Result<(), AnimationError> {
        let entries = std::fs::read_dir(current).map_err(|source| AnimationError::Io {
            path: current.to_path_buf(),
            source: source.to_string(),
        })?;
        for entry in entries {
            let entry = entry.map_err(|source| AnimationError::Io {
                path: current.to_path_buf(),
                source: source.to_string(),
            })?;
            let path = entry.path();
            let file_type = entry.file_type().map_err(|source| AnimationError::Io {
                path: path.clone(),
                source: source.to_string(),
            })?;
            if file_type.is_dir() && depth > 0 {
                visit(root, &path, depth - 1, extension, output)?;
            } else if file_type.is_file()
                && path.extension().and_then(|value| value.to_str()) == Some(extension)
                && path != root
            {
                output.push(path);
            }
        }
        Ok(())
    }

    let mut output = Vec::new();
    visit(root, root, depth, extension, &mut output)?;
    Ok(output)
}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub enum PlayerMotion {
    Idle,
    Walk,
    Attack,
}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub enum PlayerDirection {
    East,
    NorthEast,
    North,
    NorthWest,
    West,
    SouthWest,
    South,
    SouthEast,
}

impl PlayerDirection {
    pub fn from_vector(x: f32, y: f32) -> Self {
        // Screen coordinates use y-down, so negative y points north.
        let angle = (-y).atan2(x).to_degrees();
        let normalized = (angle + 22.5).rem_euclid(360.0);
        let index = (normalized / 45.0) as usize % DIRECTION_COUNT;
        match index {
            0 => Self::East,
            1 => Self::NorthEast,
            2 => Self::North,
            3 => Self::NorthWest,
            4 => Self::West,
            5 => Self::SouthWest,
            6 => Self::South,
            _ => Self::SouthEast,
        }
    }
}

pub const ANIMATION_SET_NONE: i32 = -1;
pub const ANIMATION_SET_TIMED: i32 = 2;
pub const ANIMATION_SET_TIMED_TICKS: u16 = 40;

const DIRECTION_CODE_FIRST: u32 = 0xbf;
const DIRECTION_CODE_LAST: u32 = 0xc7;

pub fn direction_index_for_code(code: u32) -> Option<usize> {
    if (DIRECTION_CODE_FIRST..=DIRECTION_CODE_LAST).contains(&code) {
        Some((code - DIRECTION_CODE_FIRST) as usize)
    } else {
        None
    }
}

#[derive(Debug, Clone, Copy, Eq, PartialEq, Default)]
pub struct PlayerAnimationCursor {
    frame: usize,
    ticks_elapsed: u32,
}

impl PlayerAnimationCursor {
    pub fn new() -> Self {
        Self::default()
    }

    pub(crate) fn restored(frame: usize, frame_count: usize) -> Self {
        Self {
            frame: if frame_count == 0 {
                0
            } else {
                frame % frame_count
            },
            ticks_elapsed: 0,
        }
    }

    pub fn frame(self) -> usize {
        self.frame
    }

    pub fn ticks_elapsed(self) -> u32 {
        self.ticks_elapsed
    }

    pub fn reset(&mut self) {
        self.frame = 0;
        self.ticks_elapsed = 0;
    }

    pub fn advance(&mut self, frame_count: usize) -> usize {
        self.ticks_elapsed = 0;
        if frame_count == 0 || self.frame >= frame_count.saturating_sub(1) {
            self.frame = 0;
        } else {
            self.frame += 1;
        }
        self.frame
    }
}

pub fn pza_action_for_cardinal_direction(action: usize, direction: u8) -> Option<usize> {
    if direction >= 4 {
        return None;
    }
    action.checked_mul(4)?.checked_add(usize::from(direction))
}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub struct TimedAdvance {
    pub frame: usize,
    pub frames_advanced: u32,
    pub wrapped: bool,
}

pub fn advance_action_by_ticks(
    entries: &[PzaEntry],
    cursor: &mut PlayerAnimationCursor,
    ticks: u32,
) -> TimedAdvance {
    advance_action_by_ticks_with_bias(entries, cursor, ticks, 0)
}

pub fn advance_action_by_ticks_with_bias(
    entries: &[PzaEntry],
    cursor: &mut PlayerAnimationCursor,
    ticks: u32,
    bias: i8,
) -> TimedAdvance {
    let duration = |entry: &PzaEntry| u64::from(entry.hold_byte().wrapping_add(bias as u8)).max(1);
    if entries.is_empty() {
        return TimedAdvance {
            frame: cursor.frame(),
            frames_advanced: 0,
            wrapped: false,
        };
    }
    if cursor.frame >= entries.len() {
        cursor.reset();
    }
    if ticks > 0 {
        cursor.ticks_elapsed %= duration(&entries[cursor.frame]) as u32;
    }
    let cycle_ticks: u64 = entries.iter().map(duration).sum();
    let cycles = u64::from(ticks) / cycle_ticks;
    let mut remaining = u64::from(ticks) % cycle_ticks;
    let mut frames_advanced = (cycles * entries.len() as u64) as u32;
    let mut wrapped = cycles != 0;
    while remaining > 0 {
        let index = cursor.frame.min(entries.len() - 1);
        let hold = duration(&entries[index]);
        let pending = u64::from(cursor.ticks_elapsed) + remaining;
        if pending < hold {
            cursor.ticks_elapsed = pending as u32;
            break;
        }
        remaining = pending - hold;
        let last = cursor.frame >= entries.len() - 1;
        cursor.advance(entries.len());
        frames_advanced += 1;
        wrapped |= last;
    }
    TimedAdvance {
        frame: cursor.frame(),
        frames_advanced,
        wrapped,
    }
}

pub fn advance_by_milliseconds(
    entries: &[PzaEntry],
    cursor: &mut PlayerAnimationCursor,
    elapsed_ms: u32,
    tick_ms: u32,
    remainder_ms: &mut u32,
) -> Result<TimedAdvance, AnimationError> {
    if tick_ms == 0 {
        return Err(AnimationError::UnknownTickPeriod);
    }
    let total = u64::from(*remainder_ms % tick_ms) + u64::from(elapsed_ms);
    let ticks = (total / u64::from(tick_ms)) as u32;
    *remainder_ms = (total % u64::from(tick_ms)) as u32;
    Ok(advance_action_by_ticks(entries, cursor, ticks))
}

pub fn pzf_image_index_for_entry(entry: PzaEntry) -> u16 {
    entry.image_index()
}

pub fn select_action_frame(
    pza: &PzaResource,
    action: usize,
    cursor: &PlayerAnimationCursor,
) -> Option<(usize, PzaEntry, u16)> {
    let entries = pza.action(action)?;
    let entry = entries.get(cursor.frame() % entries.len()).copied()?;
    Some((action, entry, pzf_image_index_for_entry(entry)))
}

pub fn select_directional_action_frame(
    pza: &PzaResource,
    action: usize,
    direction: u8,
    cursor: &PlayerAnimationCursor,
) -> Option<(usize, PzaEntry, u16)> {
    select_action_frame(
        pza,
        pza_action_for_cardinal_direction(action, direction)?,
        cursor,
    )
}

#[derive(Debug, Clone, Copy, Eq, PartialEq, PartialOrd, Ord)]
pub enum CostumeLayer {
    Head,
    Armor,
    Weapon,
    SideHand,
    Effect,
}

impl CostumeLayer {
    pub const COUNT: usize = 5;
    pub const ALL: [Self; Self::COUNT] = [
        Self::Head,
        Self::Armor,
        Self::Weapon,
        Self::SideHand,
        Self::Effect,
    ];

    pub fn index(self) -> usize {
        self as usize
    }

    pub fn from_index(index: usize) -> Option<Self> {
        Self::ALL.get(index).copied()
    }
}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub struct CostumeLayerFrame {
    pub visible: bool,
    pub pzf_frame: u16,
    pub piece_count: u16,
    pub depth: u8,
}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub struct CostumeFrameSnapshot {
    pub action_row: usize,
    pub frame: usize,
    pub frame_count: usize,
    pub image_index: u16,
    pub dx: i16,
    pub dy: i16,
    pub hold_byte: u8,
    pub layers: [CostumeLayerFrame; CostumeLayer::COUNT],
}

impl CostumeFrameSnapshot {
    pub fn layer(&self, layer: CostumeLayer) -> &CostumeLayerFrame {
        &self.layers[layer.index()]
    }
}

pub fn select_costume_frame(
    pza: &PzaResource,
    parts: &[Option<&PzfResource>; CostumeLayer::COUNT],
    action_row: usize,
    cursor: &PlayerAnimationCursor,
) -> Option<CostumeFrameSnapshot> {
    let entries = pza.action(action_row)?;
    let entry = entries.get(cursor.frame() % entries.len()).copied()?;
    let pzf_frame = entry.image_index();
    let layers = std::array::from_fn(|index| match parts[index] {
        Some(part) => match part.frame(usize::from(pzf_frame)) {
            Some(frame) => CostumeLayerFrame {
                visible: true,
                pzf_frame,
                piece_count: frame.entry_count(),
                depth: frame.depth(),
            },
            None => CostumeLayerFrame {
                visible: false,
                pzf_frame,
                piece_count: 0,
                depth: 0,
            },
        },
        None => CostumeLayerFrame {
            visible: false,
            pzf_frame,
            piece_count: 0,
            depth: 0,
        },
    });
    Some(CostumeFrameSnapshot {
        action_row,
        frame: cursor.frame(),
        frame_count: entries.len(),
        image_index: pzf_frame,
        dx: entry.dx(),
        dy: entry.dy(),
        hold_byte: entry.hold_byte(),
        layers,
    })
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct CostumePlayer {
    pza: PzaResource,
    parts: [Option<PzfResource>; CostumeLayer::COUNT],
    action_row: usize,
    cursor: PlayerAnimationCursor,
}

impl CostumePlayer {
    pub fn new(pza: PzaResource) -> Self {
        Self {
            pza,
            parts: [None, None, None, None, None],
            action_row: 0,
            cursor: PlayerAnimationCursor::new(),
        }
    }

    pub fn set_part(&mut self, layer: CostumeLayer, resource: Option<PzfResource>) {
        self.parts[layer.index()] = resource;
    }

    pub fn part(&self, layer: CostumeLayer) -> Option<&PzfResource> {
        self.parts[layer.index()].as_ref()
    }

    pub fn pza(&self) -> &PzaResource {
        &self.pza
    }

    pub fn action_row(&self) -> usize {
        self.action_row
    }

    pub fn cursor(&self) -> &PlayerAnimationCursor {
        &self.cursor
    }

    pub fn select_action_row(&mut self, action_row: usize) -> bool {
        if self.pza.action(action_row).is_none_or(<[PzaEntry]>::is_empty) {
            return false;
        }
        if self.action_row != action_row {
            self.action_row = action_row;
            self.cursor.reset();
        }
        true
    }

    pub fn select_action(&mut self, action: usize, direction: u8) -> bool {
        match pza_action_for_cardinal_direction(action, direction) {
            Some(row) => self.select_action_row(row),
            None => false,
        }
    }

    pub fn advance_ticks(&mut self, ticks: u32) -> TimedAdvance {
        let Some(entries) = self.pza.action(self.action_row) else {
            return TimedAdvance {
                frame: self.cursor.frame(),
                frames_advanced: 0,
                wrapped: false,
            };
        };
        advance_action_by_ticks(entries, &mut self.cursor, ticks)
    }

    pub fn snapshot(&self) -> Option<CostumeFrameSnapshot> {
        let parts = std::array::from_fn(|index| self.parts[index].as_ref());
        select_costume_frame(&self.pza, &parts, self.action_row, &self.cursor)
    }
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub enum AnimationError {
    Truncated {
        format: &'static str,
        actual: usize,
    },
    InvalidMagic {
        format: &'static str,
    },
    InvalidLayout {
        format: &'static str,
        reason: &'static str,
    },
    Decompression {
        format: &'static str,
        source: String,
    },
    Count {
        format: &'static str,
        expected: usize,
        actual: usize,
    },
    Io {
        path: PathBuf,
        source: String,
    },
    UnknownTickPeriod,
}

impl fmt::Display for AnimationError {
    fn fmt(&self, output: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Truncated { format, actual } => {
                write!(output, "{format} truncated ({actual} bytes)")
            }
            Self::InvalidMagic { format } => write!(output, "invalid {format} magic"),
            Self::InvalidLayout { format, reason } => {
                write!(output, "invalid {format} layout: {reason}")
            }
            Self::Decompression { format, source } => {
                write!(output, "{format} decompression failed: {source}")
            }
            Self::Count {
                format,
                expected,
                actual,
            } => {
                write!(
                    output,
                    "{format} count mismatch: expected {expected}, got {actual}"
                )
            }
            Self::Io { path, source } => write!(output, "{}: {source}", path.display()),
            Self::UnknownTickPeriod => write!(
                output,
                "animation tick period is unproven; caller must supply a nonzero tick_ms"
            ),
        }
    }
}

impl std::error::Error for AnimationError {}

fn read_u32(bytes: &[u8], offset: usize) -> Result<u32, AnimationError> {
    let end = offset.checked_add(4).ok_or(AnimationError::InvalidLayout {
        format: "animation",
        reason: "integer overflow",
    })?;
    let value = bytes.get(offset..end).ok_or(AnimationError::Truncated {
        format: "animation",
        actual: bytes.len(),
    })?;
    Ok(u32::from_le_bytes([value[0], value[1], value[2], value[3]]))
}

pub fn composite_rgb565(source: u16, destination: u16, draw_mode: u8) -> Option<u16> {
    match draw_mode {
        0 => Some(source),
        6 | 7 => {
            let mut output = 0;
            for mask in [0xf800, 0x07e0, 0x001f] {
                let source = source & mask;
                let destination = destination & mask;
                output |= if draw_mode == 6 {
                    source.max(destination)
                } else {
                    source.min(destination)
                };
            }
            Some(output)
        }
        _ => None,
    }
}

fn weighted_rgb565(color: u16, weight: u8) -> u16 {
    let mut result = 0;
    for (bit, mask, shift) in [(8, 0xf7de, 1), (4, 0xe79c, 2), (2, 0xc718, 3), (1, 0x8610, 4)] {
        if weight & bit != 0 {
            result += (color & mask) >> shift;
        }
    }
    result
}

pub fn composite_rgb565_with_payload(
    source: u16,
    destination: u16,
    draw_mode: u8,
    payload: u32,
) -> Option<u16> {
    let color = payload as u16;
    match draw_mode {
        1 if (1..=15).contains(&payload) => Some(
            weighted_rgb565(destination, 16 - payload as u8)
                + weighted_rgb565(source, payload as u8),
        ),
        2 if payload <= 255 => {
            let scale = |channel: u16| {
                if payload == 255 {
                    channel
                } else {
                    ((u32::from(channel) * payload) >> 8) as u16
                }
            };
            let red = ((destination >> 11) + scale(source >> 11)).min(31);
            let green = (((destination >> 5) & 63) + scale((source >> 5) & 63)).min(63);
            let blue = ((destination & 31) + scale(source & 31)).min(31);
            Some((red << 11) | (green << 5) | blue)
        }
        3 if payload <= 255 => {
            let scale = |channel: u16| {
                if payload == 255 {
                    channel
                } else {
                    ((u32::from(channel) * payload) >> 8) as u16
                }
            };
            let red = (destination >> 11).saturating_sub(scale(source >> 11));
            let green = ((destination >> 5) & 63).saturating_sub(scale((source >> 5) & 63));
            let blue = (destination & 31).saturating_sub(scale(source & 31));
            Some((red << 11) | (green << 5) | blue)
        }
        10 => {
            let sum = (source & 31) + (source >> 11) + ((source >> 6) & 31) + 3;
            let gray = (sum >> 2) + (sum >> 4) + (sum >> 6);
            let gray = (gray << 11) | (gray << 6) | gray;
            Some(if (1..=15).contains(&payload) {
                weighted_rgb565(source, 16 - payload as u8)
                    + weighted_rgb565(gray, payload as u8)
            } else {
                gray
            })
        }
        11 => Some(color),
        12 => Some(((source & 0xf7de) >> 1) + ((color & 0xf7de) >> 1)),
        13 => {
            let red = ((source >> 11) + (color >> 11)).min(31);
            let green = (((source >> 5) & 63) + ((color >> 5) & 63)).min(63);
            let blue = ((source & 31) + (color & 31)).min(31);
            Some((red << 11) | (green << 5) | blue)
        }
        19 if payload < 4 => {
            let channel = |shift: u32| {
                let s = (source >> shift) & 31;
                let d = (destination >> shift) & 31;
                match payload {
                    0 => (31 * (d + 1) / (32 - s)).min(31),
                    1 => 31 - (31 - d) * (31 - s) / 31,
                    2 => {
                        let screen = 31 - (31 - d) * (31 - s) / 31;
                        (screen + s * screen / 31).min(31)
                    }
                    _ => (32 * d.min(s) / (32 - d.max(s))).min(31),
                }
            };
            Some((channel(11) << 11) | (channel(6) << 6) | channel(0))
        }
        _ => composite_rgb565(source, destination, draw_mode),
    }
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Rgb565Canvas {
    width: usize,
    height: usize,
    pixels: Vec<u16>,
}

impl Rgb565Canvas {
    pub fn new(width: usize, height: usize) -> Option<Self> {
        let count = width.checked_mul(height)?;
        if count == 0 || count > 16 * 1024 * 1024 {
            return None;
        }
        let mut pixels = Vec::new();
        pixels.try_reserve_exact(count).ok()?;
        pixels.resize(count, 0);
        Some(Self {
            width,
            height,
            pixels,
        })
    }

    pub fn clear(&mut self, color: u16) {
        self.pixels.fill(color);
    }

    pub fn screen_blend(&mut self, color: u16, strength: u8) -> bool {
        match strength {
            0 => {}
            1..=14 => {
                let source = weighted_rgb565(color, strength + 1);
                for destination in &mut self.pixels {
                    *destination = weighted_rgb565(*destination, 15 - strength) + source;
                }
            }
            15 => self.clear(color),
            _ => return false,
        }
        true
    }

    pub fn transition_blend(&mut self, color: u16, phase: u8) -> bool {
        if phase > 15 { return false; }
        if color == 0 {
            for destination in &mut self.pixels {
                *destination = weighted_rgb565(*destination, phase);
            }
        } else if phase == 15 {
            self.clear(color);
        } else {
            let source = weighted_rgb565(color, phase + 1);
            for destination in &mut self.pixels {
                *destination = weighted_rgb565(*destination, 15 - phase) + source;
            }
        }
        true
    }

    /// Partial alpha interpolates the recovered result against the destination
    /// in quantized RGB565 channels, rounding down; this is not recovered retail
    /// behavior, whose assets use binary alpha. Valid fully clipped blits succeed.
    pub fn blit_rgba(
        &mut self,
        rgba: &[u8],
        width: usize,
        height: usize,
        x: i32,
        y: i32,
        draw_mode: u8,
        payload: u32,
        flip_x: bool,
        flip_y: bool,
    ) -> bool {
        if width == 0
            || height == 0
            || width.checked_mul(height).and_then(|n| n.checked_mul(4)) != Some(rgba.len())
            || composite_rgb565_with_payload(0, 0, draw_mode, payload).is_none()
        {
            return false;
        }
        let source_x = usize::try_from(-i64::from(x).min(0)).unwrap();
        let source_y = usize::try_from(-i64::from(y).min(0)).unwrap();
        let dest_x = x.max(0) as usize;
        let dest_y = y.max(0) as usize;
        let columns = width
            .saturating_sub(source_x)
            .min(self.width.saturating_sub(dest_x));
        let rows = height
            .saturating_sub(source_y)
            .min(self.height.saturating_sub(dest_y));
        if columns == 0 || rows == 0 {
            return true;
        }
        for row in 0..rows {
            let sy = source_y + row;
            let sy = if flip_y { height - 1 - sy } else { sy };
            let source_row = &rgba[sy * width * 4..(sy + 1) * width * 4];
            let start = (dest_y + row) * self.width + dest_x;
            for (column, destination) in self.pixels[start..start + columns].iter_mut().enumerate()
            {
                let sx = source_x + column;
                let sx = if flip_x { width - 1 - sx } else { sx };
                let pixel = &source_row[sx * 4..sx * 4 + 4];
                let alpha = u32::from(pixel[3]);
                if alpha == 0 {
                    continue;
                }
                let source = (u16::from(pixel[0] >> 3) << 11)
                    | (u16::from(pixel[1] >> 2) << 5)
                    | u16::from(pixel[2] >> 3);
                let result =
                    composite_rgb565_with_payload(source, *destination, draw_mode, payload)
                        .unwrap();
                *destination = if alpha == 255 {
                    result
                } else {
                    let channel = |shift: u32, mask: u16| {
                        let a = u32::from((result >> shift) & mask);
                        let b = u32::from((*destination >> shift) & mask);
                        ((a * alpha + b * (255 - alpha)) / 255) as u16
                    };
                    (channel(11, 31) << 11) | (channel(5, 63) << 5) | channel(0, 31)
                };
            }
        }
        true
    }

    pub fn rgba(&self) -> Vec<u8> {
        let mut rgba = Vec::with_capacity(self.pixels.len() * 4);
        for &pixel in &self.pixels {
            let red = (pixel >> 11) as u8;
            let green = ((pixel >> 5) & 63) as u8;
            let blue = (pixel & 31) as u8;
            rgba.extend_from_slice(&[
                (red << 3) | (red >> 2),
                (green << 2) | (green >> 4),
                (blue << 3) | (blue >> 2),
                255,
            ]);
        }
        rgba
    }
}

pub fn transform_rgba_piece(pixels: &mut [u8], width: usize, height: usize, opcode: u8) -> bool {
    let Some(size) = width
        .checked_mul(height)
        .and_then(|count| count.checked_mul(4))
    else {
        return false;
    };
    if size != pixels.len() || width == 0 || height == 0 || !matches!(opcode, 3 | 4) {
        return false;
    }
    if opcode == 3 {
        for y in 0..height {
            for x in 0..width / 2 {
                for channel in 0..4 {
                    pixels.swap(
                        (y * width + x) * 4 + channel,
                        (y * width + width - 1 - x) * 4 + channel,
                    );
                }
            }
        }
    } else {
        for y in 0..height / 2 {
            for byte in 0..width * 4 {
                pixels.swap(y * width * 4 + byte, (height - 1 - y) * width * 4 + byte);
            }
        }
    }
    true
}


pub fn player_layer_order(head_depth: u8, weapon_depth: u8, hand_depth: u8) -> [u8; 5] {
    if weapon_depth == 1 && hand_depth == 1 {
        [2, 3, 1, 0, 4]
    } else if hand_depth == 1 {
        [3, 1, 0, 2, 4]
    } else if weapon_depth == 1 {
        [2, 1, 0, 3, 4]
    } else if head_depth == 1 {
        [0, 1, 2, 3, 4]
    } else {
        [1, 0, 2, 3, 4]
    }
}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub struct OneShotScheduler {
    deadline_ms: Option<u64>,
    started_ms: Option<u64>,
}

impl OneShotScheduler {
    pub fn new(first_deadline_ms: u64) -> Self {
        Self { deadline_ms: Some(first_deadline_ms), started_ms: None }
    }

    pub fn deadline_ms(&self) -> Option<u64> {
        self.deadline_ms
    }

    pub fn try_begin(&mut self, now_ms: u64) -> bool {
        let Some(deadline) = self.deadline_ms else { return false; };
        if now_ms < deadline { return false; }
        self.deadline_ms = None;
        self.started_ms = Some(now_ms);
        true
    }

    pub fn finish(&mut self, now_ms: u64, period_ms: u32) -> Option<u64> {
        let elapsed = now_ms.checked_sub(self.started_ms?)?;
        let delay = u64::from(period_ms).saturating_sub(elapsed).max(10);
        let deadline = now_ms.checked_add(delay)?;
        self.started_ms = None;
        self.deadline_ms = Some(deadline);
        Some(deadline)
    }

    pub fn cancel(&mut self) {
        self.deadline_ms = None;
        self.started_ms = None;
    }
}

impl Rgb565Canvas {
    pub fn draw_ordinary_nonadditive_line(&mut self, start: [i32; 2], end: [i32; 2], argb: u32) -> Option<usize> {
        if self.width > i16::MAX as usize || self.height > i16::MAX as usize { return None; }
        let right = self.width as i32 - 1;
        let bottom = self.height as i32 - 1;
        let dx = end[0].wrapping_sub(start[0]);
        let dy = end[1].wrapping_sub(start[1]);
        if dx == 0 && dy == 0 { return Some(0); }
        let (mut a, mut b) = (start, end);
        if dx == 0 {
            if start[0] < 0 || start[0] > right || start[1].max(end[1]) < 0 || start[1].min(end[1]) > bottom { return Some(0); }
            a[1] = a[1].clamp(0, bottom);
            b[1] = b[1].clamp(0, bottom);
        } else if dy == 0 {
            if start[1] < 0 || start[1] > bottom || start[0].max(end[0]) < 0 || start[0].min(end[0]) > right { return Some(0); }
            a[0] = a[0].clamp(0, right);
            b[0] = b[0].clamp(0, right);
        } else {
            let (mut enter, mut exit) = (0, 65536);
            for (p, q) in [(dx.wrapping_neg(), start[0]), (dx, right.wrapping_sub(start[0])),
                (dy.wrapping_neg(), start[1]), (dy, bottom.wrapping_sub(start[1]))] {
                let ratio = q.wrapping_shl(16).checked_div(p)?;
                if p < 0 {
                    if ratio > exit { return Some(0); }
                    enter = enter.max(ratio);
                } else {
                    if ratio < enter { return Some(0); }
                    exit = exit.min(ratio);
                }
            }
            for (axis, delta) in [dx, dy].into_iter().enumerate() {
                a[axis] = start[axis].wrapping_add(delta.wrapping_mul(enter).wrapping_add(32768) >> 16);
                b[axis] = start[axis].wrapping_add(delta.wrapping_mul(exit).wrapping_add(32768) >> 16);
            }
        }
        if [a, b].iter().any(|p| p[0] < 0 || p[0] > right || p[1] < 0 || p[1] > bottom) { return None; }
        let delta = [b[0] - a[0], b[1] - a[1]];
        let magnitude = delta.map(i32::unsigned_abs);
        let major_axis = usize::from(magnitude[0] < magnitude[1]);
        let minor_axis = 1 - major_axis;
        let major = magnitude[major_axis];
        let slope = (magnitude[minor_axis] << 16) / major.max(1);
        let raw_alpha = argb >> 24;
        let alpha = if raw_alpha == 0 || raw_alpha == 255 { 255 } else { raw_alpha };
        let source = if argb < 0x10000 { argb as u16 } else {
            (((argb >> 19) & 31) << 11 | ((argb >> 10) & 63) << 5 | ((argb >> 3) & 31)) as u16
        };
        for i in 0..=major {
            let progress = ((u64::from(i) * u64::from(slope) + 32768) >> 16) as i32;
            let mut p = a;
            p[major_axis] += i as i32 * delta[major_axis].signum();
            p[minor_axis] += progress * delta[minor_axis].signum();
            let destination = &mut self.pixels[p[1] as usize * self.width + p[0] as usize];
            let channel = |shift: u32, mask: u16| {
                let s = u32::from((source >> shift) & mask);
                let d = u32::from((*destination >> shift) & mask);
                ((s * alpha + d * (255 - alpha)) >> 8) as u16
            };
            *destination = (channel(11, 31) << 11) | (channel(5, 63) << 5) | channel(0, 31);
        }
        Some(major as usize + 1)
    }
}
