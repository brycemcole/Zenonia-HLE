use flate2::read::ZlibDecoder;
use std::fmt;
use std::io::Read;

pub const MAP_CELL_SIZE_PX: f32 = 16.0;
pub const COLLISION_MARGIN_PX: f32 = 0.0;
pub const STATIC_BLOCKED_ATTRIBUTE: u8 = 0x01;
pub const OCCUPIED_ATTRIBUTE_MASK: u8 = 0xc0;
pub const ICE_ATTRIBUTE_LOWER_BIT: u8 = 0x02;
pub const ICE_ATTRIBUTE_UPPER_BIT: u8 = 0x08;
pub const UPSTAIR_ATTRIBUTE_BIT: u8 = 0x20;
pub const BRIDGE_ATTRIBUTE_BIT: u8 = 0x04;
pub const WATER_ATTRIBUTE_LOWER_BIT: u8 = 0x02;
pub const WATER_ATTRIBUTE_UPPER_BIT: u8 = 0x08;

pub fn next_movement_step(tier: u8, step: u8) -> Option<u8> {
    let length = movement_step_pattern(tier)?.len();
    Some(if step as usize >= length - 1 { 0 } else { step + 1 })
}

pub fn movement_step_pattern(tier: u8) -> Option<&'static [u8]> {
    const PATTERNS: [&[u8]; 9] = [
        &[1; 16],
        &[2, 1, 1, 2, 1, 1, 2, 1, 1, 2, 1, 1],
        &[2; 8],
        &[2, 3, 3, 2, 3, 3],
        &[4; 4],
        &[5, 6, 5],
        &[8, 8],
        &[16],
        &[6, 5, 4, 1],
    ];
    PATTERNS.get(tier as usize).copied()
}

pub fn scripted_move_direction(dx: i32, dy: i32, random_state: &mut u32) -> Option<u8> {
    if dx == 0 && dy == 0 {
        return None;
    }
    let horizontal = match dx.wrapping_abs().cmp(&dy.wrapping_abs()) {
        std::cmp::Ordering::Greater => true,
        std::cmp::Ordering::Less => false,
        std::cmp::Ordering::Equal => {
            *random_state = random_state.wrapping_mul(214013).wrapping_add(2531011);
            ((*random_state >> 16) & 0x7fff) % 100 < 50
        }
    };
    Some(if horizontal { if dx >= 0 { 1 } else { 3 } } else if dy < 0 { 0 } else { 2 })
}

#[derive(Debug)]
pub enum MapNavigationError {
    Truncated {
        format: &'static str,
        offset: usize,
        needed: usize,
        actual: usize,
    },
    Invalid {
        format: &'static str,
        reason: &'static str,
    },
    Decompression(std::io::Error),
}

impl fmt::Display for MapNavigationError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Truncated {
                format,
                offset,
                needed,
                actual,
            } => write!(
                formatter,
                "{format} is truncated at {offset}: need {needed} bytes, have {actual}"
            ),
            Self::Invalid { format, reason } => write!(formatter, "{format} is invalid: {reason}"),
            Self::Decompression(error) => write!(formatter, "ZT1 decompression failed: {error}"),
        }
    }
}

impl std::error::Error for MapNavigationError {}

#[derive(Debug, Clone, Copy, Eq, PartialEq, Hash)]
pub struct CellCoordinate {
    pub x: usize,
    pub y: usize,
}

pub fn actor_occupies_cell(origin: CellCoordinate, width: u8, height: u8, direction: u8, extension: u8, cell: CellCoordinate) -> bool {
    if width == 0 || height == 0 || direction >= 4 { return false; }
    let mut left = origin.x as i128 - i128::from((width - 1) / 2);
    let mut top = origin.y as i128 - i128::from((height - 1) / 2);
    let mut span_x = i128::from(width);
    let mut span_y = i128::from(height);
    let extension = i128::from(extension);
    match direction {
        0 => { top -= extension; span_y += extension; }
        1 => span_x += extension,
        2 => span_y += extension,
        3 => { left -= extension; span_x += extension; }
        _ => unreachable!(),
    }
    let x = cell.x as i128;
    let y = cell.y as i128;
    x >= left && x < left + span_x && y >= top && y < top + span_y
}

pub fn attack_rectangle_cells(
    origin: CellCoordinate, width: u8, height: u8, direction: u8,
    shape: i32, map_width: usize, map_height: usize,
) -> Option<Vec<CellCoordinate>> {
    if !(54..=126).contains(&shape) { return None; }
    attack_shape_cells(origin, width, height, direction, shape, map_width, map_height)
}

pub fn attack_shape_cells(
    origin: CellCoordinate, width: u8, height: u8, direction: u8,
    shape: i32, map_width: usize, map_height: usize,
) -> Option<Vec<CellCoordinate>> {
    if !(45..=126).contains(&shape) || width == 0 || height == 0 || direction >= 4
        || origin.x >= map_width || origin.y >= map_height {
        return None;
    }
    let base = 9 * ((shape - 9) / 9 + 1);
    let longitudinal = i128::from(shape - base + 1);
    let wedge = base == 45;
    let transverse = i128::from(if wedge { 2 * (shape - base) + 1 } else { (base - 54) / 9 + 1 });
    let x = origin.x as i128;
    let y = origin.y as i128;
    let left = i128::from((width - 1) / 2);
    let right = i128::from(width / 2);
    let up = i128::from((height - 1) / 2);
    let down = i128::from(height / 2);
    let half = (transverse - 1) / 2;
    let (start_x, start_y, span_x, span_y) = match direction {
        0 => (x - left - half, y - up - longitudinal, transverse + i128::from(width) - 1, longitudinal),
        1 => (x + right + 1, y - up - half, longitudinal, transverse + i128::from(height) - 1),
        2 => (x - left - half, y + down + 1, transverse + i128::from(width) - 1, longitudinal),
        3 => (x - left - longitudinal, y - up - half, longitudinal, transverse + i128::from(height) - 1),
        _ => unreachable!(),
    };
    if wedge && (span_x > 127 || span_y > 127) { return None; }
    let mut cells = Vec::new();
    for y in start_y.max(0)..(start_y + span_y).min(map_height as i128) {
        for x in start_x.max(0)..(start_x + span_x).min(map_width as i128) {
            if wedge {
                let dx = (x - origin.x as i128).abs();
                let dy = (y - origin.y as i128).abs();
                let (lateral, forward) = if direction == 1 || direction == 3 { (dy, dx) } else { (dx, dy) };
                if lateral > (forward + 1) / 2 { continue; }
            }
            cells.push(CellCoordinate { x: x as usize, y: y as usize });
        }
    }
    Some(cells)
}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub struct AttackTarget {
    pub id: u32,
    pub origin: CellCoordinate,
    pub width: u8,
    pub height: u8,
    pub runtime_layer: u8,
    pub alive: bool,
    pub eligible: bool,
}

pub fn attack_targets_in_cells(cells: &[CellCoordinate], runtime_layer: u8, targets: &[AttackTarget]) -> Vec<u32> {
    let mut ids = Vec::new();
    for &cell in cells {
        for target in targets {
            if target.runtime_layer == runtime_layer && target.alive && target.eligible
                && actor_occupies_cell(target.origin, target.width, target.height, 0, 0, cell)
                && !ids.contains(&target.id) {
                ids.push(target.id);
            }
        }
    }
    ids
}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub struct AttackCellOccupant<Id> {
    pub id: Id,
    pub runtime_layer: u8,
    pub alive: bool,
    pub eligible: bool,
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct AttackTargetScan<Id> {
    pub remembered: Option<Id>,
    pub candidates: Vec<Id>,
    pub returned_count: usize,
}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub enum AttackTargetScanError {
    CandidateCapacityExceeded,
}

pub fn collect_attack_targets<Id: Copy + Eq>(
    cells: &[CellCoordinate], runtime_layer: u8, target_mode: u32,
    previous_candidates: &[Id], last_attacker: Option<Id>,
    mut occupant_at: impl FnMut(CellCoordinate) -> Option<AttackCellOccupant<Id>>,
) -> Result<AttackTargetScan<Id>, AttackTargetScanError> {
    let remembered = previous_candidates.first().copied().or(last_attacker);
    let mut candidates = Vec::new();
    for &cell in cells {
        let Some(target) = occupant_at(cell) else { continue; };
        if target.runtime_layer != runtime_layer || !target.alive || !target.eligible
            || candidates.contains(&target.id) { continue; }
        if candidates.len() == 50 { return Err(AttackTargetScanError::CandidateCapacityExceeded); }
        candidates.push(target.id);
    }
    let returned_count = if matches!(target_mode, 1 | 3) && candidates.len() > 1 {
        if let Some(preferred) = remembered.filter(|id| candidates.contains(id)) {
            candidates.clear();
            candidates.push(preferred);
            1
        } else {
            0
        }
    } else {
        candidates.len()
    };
    Ok(AttackTargetScan { remembered, candidates, returned_count })
}

pub fn interaction_cell(origin: CellCoordinate, direction: u8, width: u8, height: u8) -> Option<CellCoordinate> {
    if width == 0 || height == 0 { return None; }
    let mut target = origin;
    match direction {
        0 => target.y = target.y.checked_sub(usize::from((height - 1) / 2) + 1)?,
        1 => target.x = target.x.checked_add(usize::from(width / 2) + 1)?,
        2 => target.y = target.y.checked_add(usize::from(height / 2) + 1)?,
        3 => target.x = target.x.checked_sub(usize::from((width - 1) / 2) + 1)?,
        _ => return None,
    }
    Some(target)
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WorldPoint {
    pub x: f32,
    pub y: f32,
}

impl WorldPoint {
    pub const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WorldBounds {
    pub min: WorldPoint,
    pub max: WorldPoint,
}

impl WorldBounds {
    pub fn contains_circle(&self, center: WorldPoint, radius: f32) -> bool {
        let radius = radius.max(0.0);
        center.x.is_finite()
            && center.y.is_finite()
            && radius.is_finite()
            && center.x - radius >= self.min.x
            && center.y - radius >= self.min.y
            && center.x + radius <= self.max.x
            && center.y + radius <= self.max.y
    }

    pub fn contains_point(&self, point: WorldPoint) -> bool {
        self.contains_circle(point, 0.0)
    }
}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub enum MapRecordKind {
    Bytes19,
    Bytes20,
}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub enum MapPlacementKind {
    Scenery,
    Character,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MapPlacement {
    pub kind: MapPlacementKind,
    pub layer: usize,
    pub sprite_id: u16,
    pub variant: u16,
    pub cell: CellCoordinate,
    pub position: WorldPoint,
    pub anchor: CellCoordinate,
}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub struct MapExitRecord {
    pub source: CellCoordinate,
    pub extent: CellCoordinate,
    pub destination_map: i16,
    pub arrival_mode: u8,
    pub gate: u8,
    pub destination: CellCoordinate,
}

impl MapExitRecord {
    pub fn contains(&self, cell: CellCoordinate) -> bool {
        cell.x >= self.source.x && cell.x <= self.source.x + self.extent.x
            && cell.y >= self.source.y && cell.y <= self.source.y + self.extent.y
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct NpcPlacementState {
    pub category: u32,
    pub source_layer: Option<usize>,
    pub runtime_layer: u8,
    pub sprite_id: u16,
    pub table_id: u16,
    pub position: WorldPoint,
    pub direction: u8,
    pub height: u8,
    pub visible: bool,
}

impl NpcPlacementState {
    pub fn from_record(record: &MapRecord) -> Option<Self> {
        if record.character_kind()? != 1 {
            return None;
        }
        Self::from_character_record(record)
    }

    pub fn from_character_record(record: &MapRecord) -> Option<Self> {
        let category = record.character_kind()?;
        if category > 1 { return None; }
        Some(Self {
            category,
            source_layer: None,
            runtime_layer: 1,
            sprite_id: record.sprite_id(),
            table_id: record.character_table_id()?,
            position: record.world_position(),
            direction: record.character_direction()?,
            height: record.character_height()?,
            visible: !record.character_initially_hidden()?,
        })
    }

    pub fn set_cell(&mut self, x: u32, y: u32) {
        self.position = WorldPoint::new(
            (x as u8) as f32 * MAP_CELL_SIZE_PX + 8.0,
            (y as u8) as f32 * MAP_CELL_SIZE_PX + 8.0,
        );
    }

    pub fn set_visibility(&mut self, value: u32) {
        self.visible = value == 1;
    }
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MapRecord {
    kind: MapRecordKind,
    offset: usize,
    bytes: Vec<u8>,
}

impl MapRecord {
    pub fn kind(&self) -> MapRecordKind {
        self.kind
    }

    pub fn sprite_id(&self) -> u16 {
        u16::from_le_bytes([self.bytes[0], self.bytes[1]])
    }

    pub fn variant(&self) -> u16 {
        u16::from_le_bytes([self.bytes[2], self.bytes[3]])
    }

    pub fn character_kind(&self) -> Option<u32> {
        (self.kind == MapRecordKind::Bytes20)
            .then(|| u32::from_le_bytes(self.bytes[6..10].try_into().unwrap()))
    }

    pub fn object_kind(&self) -> Option<u32> {
        (self.kind == MapRecordKind::Bytes19)
            .then(|| u32::from_le_bytes(self.bytes[8..12].try_into().unwrap()))
    }

    pub fn object_argument(&self) -> Option<u32> {
        (self.kind == MapRecordKind::Bytes19)
            .then(|| u32::from_le_bytes(self.bytes[12..16].try_into().unwrap()))
    }

    pub fn interaction_script(&self) -> Option<u32> {
        (self.object_kind()? == 9).then(|| self.object_argument()).flatten()
    }

    pub fn character_table_id(&self) -> Option<u16> {
        (self.kind == MapRecordKind::Bytes20)
            .then(|| u16::from_le_bytes(self.bytes[14..16].try_into().unwrap()))
    }

    pub fn character_direction(&self) -> Option<u8> {
        (self.kind == MapRecordKind::Bytes20).then(|| self.bytes[2] & 3)
    }

    pub fn character_initially_hidden(&self) -> Option<bool> {
        (self.kind == MapRecordKind::Bytes20).then(|| self.bytes[19] != 0)
    }

    pub fn character_height(&self) -> Option<u8> {
        (self.kind == MapRecordKind::Bytes20).then(|| self.bytes[18])
    }

    pub fn cell(&self) -> CellCoordinate {
        CellCoordinate {
            x: self.bytes[4] as usize,
            y: self.bytes[5] as usize,
        }
    }

    pub fn world_position(&self) -> WorldPoint {
        let cell = self.cell();
        WorldPoint::new(
            cell.x as f32 * MAP_CELL_SIZE_PX + MAP_CELL_SIZE_PX / 2.0,
            cell.y as f32 * MAP_CELL_SIZE_PX + MAP_CELL_SIZE_PX / 2.0,
        )
    }

    pub fn anchor(&self) -> CellCoordinate {
        CellCoordinate {
            x: self.bytes[6] as usize,
            y: self.bytes[7] as usize,
        }
    }

    pub fn offset(&self) -> usize {
        self.offset
    }

    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }
}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub struct MapCell {
    coordinate: CellCoordinate,
    layer: usize,
    raw: u16,
}

impl MapCell {
    pub fn coordinate(&self) -> CellCoordinate {
        self.coordinate
    }

    pub fn layer(&self) -> usize {
        self.layer
    }

    pub fn raw(&self) -> u16 {
        self.raw
    }

    pub fn tile_index(&self) -> u8 {
        self.raw as u8
    }

    pub fn attribute(&self) -> u8 {
        (self.raw >> 8) as u8
    }

    pub fn is_empty_tile(&self) -> bool {
        self.tile_index() == 0
    }

    pub fn is_water(&self) -> bool {
        water_attribute(self.attribute())
    }

    pub fn is_occupied(&self) -> bool {
        occupied_attribute(self.attribute())
    }
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MapSection {
    section_offset: usize,
    cell_offset: usize,
    end_offset: usize,
    record_count_19: u32,
    record_count_20: u32,
    cells: Vec<u16>,
    records_19: Vec<MapRecord>,
    records_20: Vec<MapRecord>,
}

impl MapSection {
    pub fn section_offset(&self) -> usize {
        self.section_offset
    }

    pub fn cell_offset(&self) -> usize {
        self.cell_offset
    }

    pub fn end_offset(&self) -> usize {
        self.end_offset
    }

    pub fn record_count_19(&self) -> u32 {
        self.record_count_19
    }

    pub fn record_count_20(&self) -> u32 {
        self.record_count_20
    }

    pub fn cells(&self) -> &[u16] {
        &self.cells
    }

    pub fn records_19(&self) -> &[MapRecord] {
        &self.records_19
    }

    pub fn records_20(&self) -> &[MapRecord] {
        &self.records_20
    }
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MapNavigationMap {
    map_id: Option<u16>,
    version: u32,
    width: usize,
    height: usize,
    tileset_id: u32,
    metadata_count: u32,
    metadata: Vec<u8>,
    data_offset: usize,
    sections: Vec<MapSection>,
}

impl MapNavigationMap {
    pub fn parse(bytes: &[u8]) -> Result<Self, MapNavigationError> {
        Self::parse_expanded(bytes)
    }

    pub fn parse_zt1(bytes: &[u8]) -> Result<Self, MapNavigationError> {
        if bytes.len() < 8 {
            return Err(MapNavigationError::Truncated {
                format: "ZT1",
                offset: 0,
                needed: 8,
                actual: bytes.len(),
            });
        }
        let stored_size = read_u32(bytes, 0);
        let expanded_size = read_u32(bytes, 4);
        if stored_size as usize != bytes.len() {
            return Err(MapNavigationError::Invalid {
                format: "ZT1",
                reason: "stored size mismatch",
            });
        }
        let mut decoder = ZlibDecoder::new(&bytes[8..]);
        let mut expanded = Vec::with_capacity(expanded_size as usize);
        decoder
            .read_to_end(&mut expanded)
            .map_err(MapNavigationError::Decompression)?;
        if expanded.len() != expanded_size as usize {
            return Err(MapNavigationError::Invalid {
                format: "ZT1",
                reason: "expanded size mismatch",
            });
        }
        Self::parse_expanded(&expanded)
    }

    pub fn parse_expanded(bytes: &[u8]) -> Result<Self, MapNavigationError> {
        const HEADER_SIZE: usize = 24;
        if bytes.len() < HEADER_SIZE {
            return Err(MapNavigationError::Truncated {
                format: "map header",
                offset: 0,
                needed: HEADER_SIZE,
                actual: bytes.len(),
            });
        }

        let version = read_u32(bytes, 0);
        let layer_count =
            usize::try_from(read_u32(bytes, 4)).map_err(|_| MapNavigationError::Invalid {
                format: "map header",
                reason: "layer count overflow",
            })?;
        let width =
            usize::try_from(read_u32(bytes, 8)).map_err(|_| MapNavigationError::Invalid {
                format: "map header",
                reason: "width overflow",
            })?;
        let height =
            usize::try_from(read_u32(bytes, 12)).map_err(|_| MapNavigationError::Invalid {
                format: "map header",
                reason: "height overflow",
            })?;
        let tileset_id = read_u32(bytes, 16);
        let metadata_count = read_u32(bytes, 20);
        if layer_count == 0 || width == 0 || height == 0 {
            return Err(MapNavigationError::Invalid {
                format: "map header",
                reason: "zero dimensions or sections",
            });
        }

        let metadata_len = usize::try_from(metadata_count)
            .ok()
            .and_then(|count| count.checked_mul(10))
            .ok_or(MapNavigationError::Invalid {
                format: "map metadata",
                reason: "metadata size overflow",
            })?;
        let data_offset =
            HEADER_SIZE
                .checked_add(metadata_len)
                .ok_or(MapNavigationError::Invalid {
                    format: "map metadata",
                    reason: "metadata offset overflow",
                })?;
        let metadata_end = data_offset;
        if metadata_end > bytes.len() {
            return Err(MapNavigationError::Truncated {
                format: "map metadata",
                offset: HEADER_SIZE,
                needed: metadata_len,
                actual: bytes.len(),
            });
        }

        let cell_count = width
            .checked_mul(height)
            .ok_or(MapNavigationError::Invalid {
                format: "map cells",
                reason: "cell count overflow",
            })?;
        let cell_bytes = cell_count
            .checked_mul(2)
            .ok_or(MapNavigationError::Invalid {
                format: "map cells",
                reason: "cell size overflow",
            })?;
        let mut section_offset = data_offset;
        let mut sections = Vec::with_capacity(layer_count);
        for _ in 0..layer_count {
            let section_header_end = checked_end(bytes, section_offset, 8, "map section header")?;
            let record_count_19 = read_u32(bytes, section_offset);
            let record_count_20 = read_u32(bytes, section_offset + 4);
            let cell_offset = section_header_end;
            let cells_end = checked_end(bytes, cell_offset, cell_bytes, "map cells")?;
            let records_19_len = usize::try_from(record_count_19)
                .ok()
                .and_then(|count| count.checked_mul(19))
                .ok_or(MapNavigationError::Invalid {
                    format: "map records",
                    reason: "19-byte record size overflow",
                })?;
            let records_19_end = checked_end(bytes, cells_end, records_19_len, "map records")?;
            let records_20_len = usize::try_from(record_count_20)
                .ok()
                .and_then(|count| count.checked_mul(20))
                .ok_or(MapNavigationError::Invalid {
                    format: "map records",
                    reason: "20-byte record size overflow",
                })?;
            let section_end = checked_end(bytes, records_19_end, records_20_len, "map records")?;

            let cells = bytes[cell_offset..cells_end]
                .chunks_exact(2)
                .map(|value| u16::from_le_bytes([value[0], value[1]]))
                .collect::<Vec<_>>();
            let records_19 = parse_records(
                &bytes[cells_end..records_19_end],
                record_count_19 as usize,
                19,
                MapRecordKind::Bytes19,
                cells_end,
            );
            let records_20 = parse_records(
                &bytes[records_19_end..section_end],
                record_count_20 as usize,
                20,
                MapRecordKind::Bytes20,
                records_19_end,
            );
            sections.push(MapSection {
                section_offset,
                cell_offset,
                end_offset: section_end,
                record_count_19,
                record_count_20,
                cells,
                records_19,
                records_20,
            });
            section_offset = section_end;
        }

        Ok(Self {
            map_id: None,
            version,
            width,
            height,
            tileset_id,
            metadata_count,
            metadata: bytes[HEADER_SIZE..metadata_end].to_vec(),
            data_offset,
            sections,
        })
    }

    pub fn with_map_id(mut self, map_id: u16) -> Self {
        self.map_id = Some(map_id);
        self
    }

    pub fn map_id(&self) -> Option<u16> {
        self.map_id
    }

    pub fn version(&self) -> u32 {
        self.version
    }

    pub fn width(&self) -> usize {
        self.width
    }

    pub fn height(&self) -> usize {
        self.height
    }

    pub fn tileset_id(&self) -> u32 {
        self.tileset_id
    }

    pub fn metadata_count(&self) -> u32 {
        self.metadata_count
    }

    pub fn metadata(&self) -> &[u8] {
        &self.metadata
    }

    pub fn data_offset(&self) -> usize {
        self.data_offset
    }

    pub fn layer_count(&self) -> usize {
        self.sections.len()
    }

    pub fn sections(&self) -> &[MapSection] {
        &self.sections
    }

    pub fn cell(&self, layer: usize, x: usize, y: usize) -> Option<MapCell> {
        if x >= self.width || y >= self.height {
            return None;
        }
        let raw = self.sections.get(layer)?.cells[y * self.width + x];
        Some(MapCell {
            coordinate: CellCoordinate { x, y },
            layer,
            raw,
        })
    }

    pub fn footprint(&self) -> MapFootprint {
        MapFootprint::from_map(self)
    }

    pub fn occupied_cells(&self) -> Vec<CellCoordinate> {
        self.footprint().occupied_cells().to_vec()
    }

    pub fn traversable_cells(&self) -> Vec<CellCoordinate> {
        self.footprint().traversable_cells().to_vec()
    }

    pub fn scenery_objects(&self) -> Vec<MapPlacement> {
        let mut out = Vec::new();
        for (layer, section) in self.sections.iter().enumerate() {
            for record in section.records_19() {
                let cell = record.cell();
                if cell.x >= self.width || cell.y >= self.height {
                    continue;
                }
                out.push(MapPlacement {
                    kind: MapPlacementKind::Scenery,
                    layer,
                    sprite_id: record.sprite_id(),
                    variant: record.variant(),
                    cell,
                    position: record.world_position(),
                    anchor: record.anchor(),
                });
            }
        }
        out
    }

    pub fn character_record_for_selector(&self, selector: u32) -> Option<&MapRecord> {
        let index = selector.checked_sub(1)? as usize;
        self.sections.iter().flat_map(|section| section.records_20()).nth(index)
    }

    pub fn character_placements(&self) -> Vec<MapPlacement> {
        let mut out = Vec::new();
        for (layer, section) in self.sections.iter().enumerate() {
            for record in section.records_20() {
                let cell = record.cell();
                if cell.x >= self.width || cell.y >= self.height {
                    continue;
                }
                out.push(MapPlacement {
                    kind: MapPlacementKind::Character,
                    layer,
                    sprite_id: record.sprite_id(),
                    variant: record.variant(),
                    cell,
                    position: record.world_position(),
                    anchor: record.anchor(),
                });
            }
        }
        out
    }

    pub fn portal_candidates(&self) -> Vec<PortalTrigger> {
        let mut candidates = Vec::new();
        for layer in 0..self.layer_count() {
            for y in 0..self.height {
                for x in 0..self.width {
                    let Some(cell) = self.cell(layer, x, y) else {
                        continue;
                    };
                    let attribute = cell.attribute();
                    let kind = if upstair_door_attribute(attribute) {
                        Some(PortalTriggerKind::UpstairDoorAttribute)
                    } else if upstair_bridge_attribute(attribute) {
                        Some(PortalTriggerKind::UpstairBridgeAttribute)
                    } else {
                        None
                    };
                    if let Some(kind) = kind {
                        candidates.push(PortalTrigger {
                            layer,
                            coordinate: CellCoordinate { x, y },
                            raw: cell.raw(),
                            kind,
                        });
                    }
                }
            }
        }
        candidates
    }

    pub fn exit_records(&self) -> Vec<MapExitRecord> {
        self.exit_iter().collect()
    }

    pub fn exit_at_cell(&self, cell: CellCoordinate) -> Option<(usize, MapExitRecord)> {
        self.exit_iter().enumerate().find(|(_, exit)| exit.contains(cell))
    }

    fn exit_iter(&self) -> impl Iterator<Item = MapExitRecord> + '_ {
        self.metadata.chunks_exact(10).map(|bytes| MapExitRecord {
            source: CellCoordinate { x: bytes[0] as usize, y: bytes[1] as usize },
            extent: CellCoordinate { x: bytes[2] as usize, y: bytes[3] as usize },
            destination_map: i16::from_le_bytes([bytes[4], bytes[5]]),
            arrival_mode: bytes[6],
            gate: bytes[7],
            destination: CellCoordinate { x: bytes[8] as usize, y: bytes[9] as usize },
        })
    }

    pub fn portal_transition_records(&self) -> Result<Vec<PortalTransition>, UnknownPortalReason> {
        Err(self.unknown_portal_reason())
    }

    pub fn detect_portal_exit(
        &self,
        layer: usize,
        x: usize,
        y: usize,
    ) -> Result<Option<PortalTransition>, UnknownPortalReason> {
        let Some(cell) = self.cell(layer, x, y) else {
            return Ok(None);
        };
        if let Some(trigger) = self
            .portal_candidates()
            .into_iter()
            .find(|candidate| candidate.layer == layer && candidate.coordinate == cell.coordinate())
        {
            return Err(UnknownPortalReason::TransitionTargetNotEncoded {
                map_id: self.map_id,
                layer,
                coordinate: trigger.coordinate,
                raw: trigger.raw,
                kind: trigger.kind,
            });
        }
        Ok(None)
    }

    pub fn step(
        &self,
        position: WorldPoint,
        velocity: WorldPoint,
        delta_seconds: f32,
        radius: f32,
    ) -> MovementStep {
        self.footprint()
            .step(position, velocity, delta_seconds, radius)
    }

    fn unknown_portal_reason(&self) -> UnknownPortalReason {
        let candidates = self.portal_candidates().len();
        let records_19 = self
            .sections
            .iter()
            .map(|section| section.record_count_19 as usize)
            .sum();
        let records_20 = self
            .sections
            .iter()
            .map(|section| section.record_count_20 as usize)
            .sum();
        UnknownPortalReason::NoRecoveredTransitionEncoding {
            map_id: self.map_id,
            candidate_count: candidates,
            record_count_19: records_19,
            record_count_20: records_20,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MapFootprint {
    width: usize,
    height: usize,
    occupied: Vec<bool>,
    occupied_cells: Vec<CellCoordinate>,
    traversable_cells: Vec<CellCoordinate>,
    margin_px: f32,
}

impl MapFootprint {
    fn from_map(map: &MapNavigationMap) -> Self {
        let mut occupied = vec![false; map.width * map.height];
        if let Some(layer) = map.sections.first() {
            for y in 0..map.height {
                for x in 0..map.width {
                    let raw = layer.cells[y * map.width + x];
                    occupied[y * map.width + x] = occupied_attribute((raw >> 8) as u8);
                }
            }
        }
        let mut occupied_cells = Vec::new();
        let mut traversable_cells = Vec::new();
        for y in 0..map.height {
            for x in 0..map.width {
                let coordinate = CellCoordinate { x, y };
                if occupied[y * map.width + x] {
                    occupied_cells.push(coordinate);
                } else {
                    traversable_cells.push(coordinate);
                }
            }
        }
        Self {
            width: map.width,
            height: map.height,
            occupied,
            occupied_cells,
            traversable_cells,
            margin_px: COLLISION_MARGIN_PX,
        }
    }

    pub fn width(&self) -> usize {
        self.width
    }

    pub fn height(&self) -> usize {
        self.height
    }

    pub fn cell_size_px(&self) -> f32 {
        MAP_CELL_SIZE_PX
    }

    pub fn margin_px(&self) -> f32 {
        self.margin_px
    }

    pub fn world_size_px(&self) -> WorldPoint {
        WorldPoint::new(
            self.width as f32 * MAP_CELL_SIZE_PX,
            self.height as f32 * MAP_CELL_SIZE_PX,
        )
    }

    pub fn bounds(&self) -> WorldBounds {
        let size = self.world_size_px();
        WorldBounds {
            min: WorldPoint::new(self.margin_px, self.margin_px),
            max: WorldPoint::new(size.x - self.margin_px, size.y - self.margin_px),
        }
    }

    pub fn occupied_cells(&self) -> &[CellCoordinate] {
        &self.occupied_cells
    }

    pub fn traversable_cells(&self) -> &[CellCoordinate] {
        &self.traversable_cells
    }

    pub fn is_occupied(&self, coordinate: CellCoordinate) -> bool {
        if coordinate.x >= self.width || coordinate.y >= self.height {
            return false;
        }
        self.occupied[coordinate.y * self.width + coordinate.x]
    }

    pub fn cell_rect(&self, coordinate: CellCoordinate) -> Option<WorldBounds> {
        if coordinate.x >= self.width || coordinate.y >= self.height {
            return None;
        }
        let min = WorldPoint::new(
            coordinate.x as f32 * MAP_CELL_SIZE_PX,
            coordinate.y as f32 * MAP_CELL_SIZE_PX,
        );
        Some(WorldBounds {
            min,
            max: WorldPoint::new(min.x + MAP_CELL_SIZE_PX, min.y + MAP_CELL_SIZE_PX),
        })
    }

    pub fn point_collision(&self, point: WorldPoint) -> Option<CollisionHit> {
        self.circle_collision(point, 0.0)
    }

    pub fn circle_collision(&self, center: WorldPoint, radius: f32) -> Option<CollisionHit> {
        let radius = if radius.is_finite() {
            radius.max(0.0)
        } else {
            return Some(CollisionHit::InvalidRadius);
        };
        if !self.bounds().contains_circle(center, radius) {
            return Some(CollisionHit::Bounds);
        }
        for &coordinate in &self.occupied_cells {
            let Some(rect) = self.cell_rect(coordinate) else {
                continue;
            };
            let closest_x = center.x.clamp(rect.min.x, rect.max.x);
            let closest_y = center.y.clamp(rect.min.y, rect.max.y);
            let delta_x = center.x - closest_x;
            let delta_y = center.y - closest_y;
            if delta_x * delta_x + delta_y * delta_y <= radius * radius {
                return Some(CollisionHit::OccupiedCell(coordinate));
            }
        }
        None
    }

    pub fn can_occupy(&self, center: WorldPoint, radius: f32) -> bool {
        self.circle_collision(center, radius).is_none()
    }

    pub fn step(
        &self,
        position: WorldPoint,
        velocity: WorldPoint,
        delta_seconds: f32,
        radius: f32,
    ) -> MovementStep {
        let delta_seconds = if delta_seconds.is_finite() {
            delta_seconds.max(0.0)
        } else {
            0.0
        };
        let requested_position = WorldPoint::new(
            position.x + velocity.x * delta_seconds,
            position.y + velocity.y * delta_seconds,
        );
        let mut current = position;
        let mut applied_velocity = velocity;
        let mut collisions = Vec::new();

        let x_candidate = WorldPoint::new(requested_position.x, current.y);
        if self.circle_collision(x_candidate, radius).is_none() {
            current.x = x_candidate.x;
        } else {
            applied_velocity.x = 0.0;
            if let Some(hit) = self.circle_collision(x_candidate, radius) {
                collisions.push(hit);
            }
        }

        let y_candidate = WorldPoint::new(current.x, requested_position.y);
        if self.circle_collision(y_candidate, radius).is_none() {
            current.y = y_candidate.y;
        } else {
            applied_velocity.y = 0.0;
            if let Some(hit) = self.circle_collision(y_candidate, radius) {
                collisions.push(hit);
            }
        }

        MovementStep {
            position: current,
            requested_position,
            velocity: applied_velocity,
            collisions,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum CollisionHit {
    Bounds,
    OccupiedCell(CellCoordinate),
    InvalidRadius,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MovementStep {
    pub position: WorldPoint,
    pub requested_position: WorldPoint,
    pub velocity: WorldPoint,
    pub collisions: Vec<CollisionHit>,
}

impl MovementStep {
    pub fn collided(&self) -> bool {
        !self.collisions.is_empty()
    }
}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub enum PortalTriggerKind {
    UpstairDoorAttribute,
    UpstairBridgeAttribute,
}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub struct PortalTrigger {
    pub layer: usize,
    pub coordinate: CellCoordinate,
    pub raw: u16,
    pub kind: PortalTriggerKind,
}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub struct PortalTransition {
    pub source_layer: usize,
    pub source: CellCoordinate,
    pub destination_map: u16,
    pub destination: CellCoordinate,
}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub enum UnknownPortalReason {
    NoRecoveredTransitionEncoding {
        map_id: Option<u16>,
        candidate_count: usize,
        record_count_19: usize,
        record_count_20: usize,
    },
    TransitionTargetNotEncoded {
        map_id: Option<u16>,
        layer: usize,
        coordinate: CellCoordinate,
        raw: u16,
        kind: PortalTriggerKind,
    },
}

pub fn occupied_attribute(attribute: u8) -> bool {
    attribute & (STATIC_BLOCKED_ATTRIBUTE | OCCUPIED_ATTRIBUTE_MASK) != 0
}

pub fn ice_attribute(attribute: u8) -> bool {
    attribute & ICE_ATTRIBUTE_LOWER_BIT != 0 && attribute & ICE_ATTRIBUTE_UPPER_BIT != 0
}

pub fn water_attribute(attribute: u8) -> bool {
    attribute & WATER_ATTRIBUTE_LOWER_BIT != 0 && attribute & WATER_ATTRIBUTE_UPPER_BIT == 0
}

pub fn upstair_door_attribute(attribute: u8) -> bool {
    attribute & UPSTAIR_ATTRIBUTE_BIT != 0 && attribute & BRIDGE_ATTRIBUTE_BIT == 0
}

pub fn upstair_bridge_attribute(attribute: u8) -> bool {
    attribute & UPSTAIR_ATTRIBUTE_BIT != 0 && attribute & BRIDGE_ATTRIBUTE_BIT != 0
}

pub fn automatic_actor_layer(current: u8, attribute: u8) -> u8 {
    if upstair_door_attribute(attribute) { 2 }
    else if attribute & UPSTAIR_ATTRIBUTE_BIT == 0 { 1 }
    else { current }
}

pub fn movable_attribute(attribute: u8, check_ice: bool) -> bool {
    !occupied_attribute(attribute)
        && attribute & STATIC_BLOCKED_ATTRIBUTE == 0
        && (!check_ice || !ice_attribute(attribute))
}

fn parse_records(
    bytes: &[u8],
    count: usize,
    stride: usize,
    kind: MapRecordKind,
    offset: usize,
) -> Vec<MapRecord> {
    bytes
        .chunks_exact(stride)
        .take(count)
        .enumerate()
        .map(|(index, bytes)| MapRecord {
            kind,
            offset: offset + index * stride,
            bytes: bytes.to_vec(),
        })
        .collect()
}

fn read_u32(bytes: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes([
        bytes[offset],
        bytes[offset + 1],
        bytes[offset + 2],
        bytes[offset + 3],
    ])
}

fn checked_end(
    bytes: &[u8],
    offset: usize,
    length: usize,
    format: &'static str,
) -> Result<usize, MapNavigationError> {
    let end = offset
        .checked_add(length)
        .ok_or(MapNavigationError::Invalid {
            format,
            reason: "offset overflow",
        })?;
    if end > bytes.len() {
        return Err(MapNavigationError::Truncated {
            format,
            offset,
            needed: length,
            actual: bytes.len(),
        });
    }
    Ok(end)
}
