use std::collections::VecDeque;
use std::fmt;

use crate::animation_player::{PlayerAnimationCursor, PlayerDirection, PlayerMotion};
use crate::map_navigation::{MapNavigationMap, NpcPlacementState, WorldPoint, MAP_CELL_SIZE_PX};
use crate::script::{ScriptError, ScriptEvent, ScriptEventKind, ScriptProgram};

pub const ENGINE_MAX_ENTITIES: usize = 256;
pub const ENGINE_TICK_CLAMP_MS: u32 = 100;
pub const ENGINE_WALK_SPEED_PX_PER_S: f32 = 90.0;
pub const ENGINE_MOVEMENT_UPDATE_MS: u32 = 35;
pub const ENGINE_PLAYER_RADIUS_PX: f32 = 0.0;
pub const ENGINE_ATTACK_DURATION_MS: u32 = 600;
pub const ENGINE_WALK_FRAME_PERIOD_MS: u32 = 40;
pub const ENGINE_SCRIPT_STEP_MS: u32 = 80;

#[derive(Debug)]
pub enum EngineError {
    InvalidHandle,
    EntityCapacity,
    Map(Box<crate::map_navigation::MapNavigationError>),
    Script(Box<ScriptError>),
    InvalidData,
}

impl fmt::Display for EngineError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidHandle => write!(formatter, "invalid engine handle"),
            Self::EntityCapacity => write!(formatter, "engine entity capacity exceeded"),
            Self::Map(error) => write!(formatter, "engine map rejected: {error}"),
            Self::Script(error) => write!(formatter, "engine script rejected: {error}"),
            Self::InvalidData => write!(formatter, "engine data rejected"),
        }
    }
}

impl std::error::Error for EngineError {}

impl PartialEq for EngineError {
    fn eq(&self, other: &Self) -> bool {
        use EngineError as E;
        match (self, other) {
            (E::InvalidHandle, E::InvalidHandle)
            | (E::EntityCapacity, E::EntityCapacity)
            | (E::InvalidData, E::InvalidData) => true,
            (E::Map(_), E::Map(_)) | (E::Script(_), E::Script(_)) => {
                self.to_string() == other.to_string()
            }
            _ => false,
        }
    }
}

#[repr(u32)]
#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub enum EngineScreen {
    Title = 0,
    Menu = 1,
    Intro = 2,
    Gameplay = 3,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EngineInput {
    pub x: f32,
    pub y: f32,
}

impl Default for EngineInput {
    fn default() -> Self {
        Self { x: 0.0, y: 0.0 }
    }
}

impl EngineInput {
    fn normalized(x: f32, y: f32) -> Self {
        if !x.is_finite() || !y.is_finite() {
            return Self::default();
        }
        let magnitude = (x * x + y * y).sqrt();
        if magnitude > 1.0 {
            Self {
                x: x / magnitude,
                y: y / magnitude,
            }
        } else {
            Self { x, y }
        }
    }

    fn magnitude(&self) -> f32 {
        (self.x * self.x + self.y * self.y).sqrt()
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum EngineCommand {
    ShowTitle,
    ShowMenu,
    BeginIntro,
    StartNewGame,
    SetInput { x: f32, y: f32 },
    Attack,
    SetWorldSize { width: f32, height: f32 },
}

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EngineCommandFfi {
    pub kind: u32,
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

pub const ENGINE_COMMAND_SHOW_TITLE: u32 = 0;
pub const ENGINE_COMMAND_SHOW_MENU: u32 = 1;
pub const ENGINE_COMMAND_BEGIN_INTRO: u32 = 2;
pub const ENGINE_COMMAND_START_NEW_GAME: u32 = 3;
pub const ENGINE_COMMAND_SET_INPUT: u32 = 4;
pub const ENGINE_COMMAND_ATTACK: u32 = 5;
pub const ENGINE_COMMAND_SET_WORLD_SIZE: u32 = 6;

impl EngineCommandFfi {
    pub fn command(&self) -> Option<EngineCommand> {
        match self.kind {
            ENGINE_COMMAND_SHOW_TITLE => Some(EngineCommand::ShowTitle),
            ENGINE_COMMAND_SHOW_MENU => Some(EngineCommand::ShowMenu),
            ENGINE_COMMAND_BEGIN_INTRO => Some(EngineCommand::BeginIntro),
            ENGINE_COMMAND_START_NEW_GAME => Some(EngineCommand::StartNewGame),
            ENGINE_COMMAND_SET_INPUT => Some(EngineCommand::SetInput {
                x: self.x,
                y: self.y,
            }),
            ENGINE_COMMAND_ATTACK => Some(EngineCommand::Attack),
            ENGINE_COMMAND_SET_WORLD_SIZE => Some(EngineCommand::SetWorldSize {
                width: self.width,
                height: self.height,
            }),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EngineEntity {
    pub x: f32,
    pub y: f32,
    pub motion: PlayerMotion,
    pub direction: PlayerDirection,
    pub cursor: PlayerAnimationCursor,
}

#[derive(Debug)]
struct EntitySlot {
    generation: u32,
    entity: Option<EngineEntity>,
}

#[derive(Debug, Clone, Copy, Eq, PartialEq, Hash)]
pub struct EntityHandle(u32);

impl EntityHandle {
    fn from_parts(index: usize, generation: u32) -> Self {
        Self(((generation & 0x00FF_FFFF) << 8) | (index as u32 & 0xFF))
    }

    fn index(self) -> usize {
        (self.0 & 0xFF) as usize
    }

    fn generation(self) -> u32 {
        self.0 >> 8
    }

    pub fn raw(self) -> u32 {
        self.0
    }

    pub fn from_raw(raw: u32) -> Self {
        Self(raw)
    }
}

#[derive(Debug)]
pub struct EntityStore {
    slots: Vec<EntitySlot>,
    free: Vec<usize>,
    live: usize,
}

impl Default for EntityStore {
    fn default() -> Self {
        Self {
            slots: Vec::new(),
            free: Vec::new(),
            live: 0,
        }
    }
}

impl EntityStore {
    pub fn spawn(&mut self, entity: EngineEntity) -> Result<EntityHandle, EngineError> {
        if let Some(index) = self.free.pop() {
            let slot = &mut self.slots[index];
            slot.generation = slot.generation.wrapping_add(1);
            slot.entity = Some(entity);
            self.live += 1;
            return Ok(EntityHandle::from_parts(index, slot.generation));
        }
        if self.slots.len() >= ENGINE_MAX_ENTITIES {
            return Err(EngineError::EntityCapacity);
        }
        let index = self.slots.len();
        self.slots.push(EntitySlot {
            generation: 0,
            entity: Some(entity),
        });
        self.live += 1;
        Ok(EntityHandle::from_parts(index, 0))
    }

    pub fn get(&self, handle: EntityHandle) -> Result<&EngineEntity, EngineError> {
        let slot = self
            .slots
            .get(handle.index())
            .ok_or(EngineError::InvalidHandle)?;
        if slot.generation != handle.generation() {
            return Err(EngineError::InvalidHandle);
        }
        slot.entity.as_ref().ok_or(EngineError::InvalidHandle)
    }

    pub fn get_mut(&mut self, handle: EntityHandle) -> Result<&mut EngineEntity, EngineError> {
        let slot = self
            .slots
            .get_mut(handle.index())
            .ok_or(EngineError::InvalidHandle)?;
        if slot.generation != handle.generation() {
            return Err(EngineError::InvalidHandle);
        }
        slot.entity.as_mut().ok_or(EngineError::InvalidHandle)
    }

    pub fn despawn(&mut self, handle: EntityHandle) -> Result<EngineEntity, EngineError> {
        let slot = self
            .slots
            .get_mut(handle.index())
            .ok_or(EngineError::InvalidHandle)?;
        if slot.generation != handle.generation() {
            return Err(EngineError::InvalidHandle);
        }
        let entity = slot.entity.take().ok_or(EngineError::InvalidHandle)?;
        self.free.push(handle.index());
        self.live -= 1;
        Ok(entity)
    }

    pub fn live_count(&self) -> usize {
        self.live
    }

    fn restore_entries(&mut self, entries: &[(EntityHandle, EngineEntity)]) {
        self.slots.clear();
        self.free.clear();
        self.live = entries.len();
        let mut next_index = 0usize;
        for (handle, entity) in entries {
            let index = handle.index();
            while next_index < index {
                self.free.push(next_index);
                self.slots.push(EntitySlot {
                    generation: 0,
                    entity: None,
                });
                next_index += 1;
            }
            self.slots.push(EntitySlot {
                generation: handle.generation(),
                entity: Some(*entity),
            });
            next_index += 1;
        }
    }

    fn handles(&self) -> Vec<EntityHandle> {
        self.slots
            .iter()
            .enumerate()
            .filter(|(_, slot)| slot.entity.is_some())
            .map(|(index, slot)| EntityHandle::from_parts(index, slot.generation))
            .collect()
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum EngineEvent {
    AttackStarted,
    AttackCompleted,
    Collision {
        x: f32,
        y: f32,
    },
    MotionChanged {
        motion: PlayerMotion,
    },
    MapLoaded {
        map_id: u16,
        width: u32,
        height: u32,
    },
    Spawned {
        handle: u32,
    },
    Despawned {
        handle: u32,
    },
    ScriptStepped {
        pc: u32,
    },
    ScriptFinished {
        pc: u32,
    },
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct EngineEventRecord {
    pub kind: u32,
    pub value0: u32,
    pub value1: u32,
    pub x: f32,
    pub y: f32,
}

pub const ENGINE_EVENT_ATTACK_STARTED: u32 = 0;
pub const ENGINE_EVENT_ATTACK_COMPLETED: u32 = 1;
pub const ENGINE_EVENT_COLLISION: u32 = 2;
pub const ENGINE_EVENT_MOTION_CHANGED: u32 = 3;
pub const ENGINE_EVENT_MAP_LOADED: u32 = 4;
pub const ENGINE_EVENT_SPAWNED: u32 = 5;
pub const ENGINE_EVENT_DESPAWNED: u32 = 6;
pub const ENGINE_EVENT_SCRIPT_STEPPED: u32 = 7;
pub const ENGINE_EVENT_SCRIPT_FINISHED: u32 = 8;

impl EngineEvent {
    pub fn record(self) -> EngineEventRecord {
        match self {
            Self::AttackStarted => EngineEventRecord {
                kind: ENGINE_EVENT_ATTACK_STARTED,
                ..Default::default()
            },
            Self::AttackCompleted => EngineEventRecord {
                kind: ENGINE_EVENT_ATTACK_COMPLETED,
                ..Default::default()
            },
            Self::Collision { x, y } => EngineEventRecord {
                kind: ENGINE_EVENT_COLLISION,
                x,
                y,
                ..Default::default()
            },
            Self::MotionChanged { motion } => EngineEventRecord {
                kind: ENGINE_EVENT_MOTION_CHANGED,
                value0: motion as u32,
                ..Default::default()
            },
            Self::MapLoaded {
                map_id,
                width,
                height,
            } => EngineEventRecord {
                kind: ENGINE_EVENT_MAP_LOADED,
                value0: u32::from(map_id),
                value1: width,
                x: height as f32,
                ..Default::default()
            },
            Self::Spawned { handle } => EngineEventRecord {
                kind: ENGINE_EVENT_SPAWNED,
                value0: handle,
                ..Default::default()
            },
            Self::Despawned { handle } => EngineEventRecord {
                kind: ENGINE_EVENT_DESPAWNED,
                value0: handle,
                ..Default::default()
            },
            Self::ScriptStepped { pc } => EngineEventRecord {
                kind: ENGINE_EVENT_SCRIPT_STEPPED,
                value0: pc,
                ..Default::default()
            },
            Self::ScriptFinished { pc } => EngineEventRecord {
                kind: ENGINE_EVENT_SCRIPT_FINISHED,
                value0: pc,
                ..Default::default()
            },
        }
    }
}

#[derive(Debug)]
struct LoadedScript {
    program: ScriptProgram,
    pc: usize,
    elapsed_ms: u32,
    finished: bool,
}

#[derive(Debug, Clone)]
struct ScriptedWalk {
    target: Option<WorldPoint>,
    waypoint: Option<WorldPoint>,
    elapsed: u32,
    status: u32,
    actor: u32,
    tier: u8,
    step: u8,
}

impl Default for ScriptedWalk {
    fn default() -> Self {
        Self { target: None, waypoint: None, elapsed: 0, status: 0, actor: u32::MAX, tier: 6, step: 0 }
    }
}

#[derive(Debug)]
enum CameraTarget {
    Actor(u32),
    Fixed(WorldPoint),
}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub enum TransitionStartStatus {
    Started,
    Busy,
    Invalid,
}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub enum PlayerResourceContext {
    OrdinaryNoTitleNoSkills = 1,
}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub struct PlayerResources {
    pub class: u8,
    pub base_attributes: [i32; 4],
    pub hp: i32,
    pub max_hp: i32,
    pub sp: i32,
    pub max_sp: i32,
    pub context: PlayerResourceContext,
    pub unspent_stat_points: Option<u32>,
    pub unspent_skill_points: Option<u32>,
    pub awarded_stat_points: u32,
    pub awarded_skill_points: u32,
}

#[derive(Debug, Clone)]
struct LivePlayerResources {
    class: u8,
    base_attributes: [i32; 4],
    character: crate::combat::CharacterCombatState,
    awarded_stat_points: u32,
    awarded_skill_points: u32,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PlayerMovementState {
    pub direction: Option<PlayerDirection>,
    pub remaining: u8,
    pub dash: bool,
    pub pending_dash: bool,
    pub step: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PlayerAttackContext {
    pub battle_map: bool,
    pub input_enabled: bool,
    pub animation_updates_enabled: bool,
    pub interaction_blocks: bool,
    pub acceptance_blocked: bool,
    pub lift: bool,
    pub ladder: bool,
    pub word_6c8: u32,
    pub special_pointer_present: bool,
    pub do_not_move: bool,
    pub contact_guard_blocks: bool,
    pub interval_exception: bool,
    pub animation_bias: u8,
}

impl Default for PlayerAttackContext {
    fn default() -> Self {
        Self { battle_map: false, input_enabled: true, animation_updates_enabled: true,
            interaction_blocks: false, acceptance_blocked: false, lift: false, ladder: false,
            word_6c8: 0, special_pointer_present: false, do_not_move: false,
            contact_guard_blocks: false, interval_exception: false, animation_bias: 0 }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PlayerAttackState {
    pub action: u8,
    pub action_row: usize,
    pub pza_action: usize,
    pub direction: PlayerDirection,
    pub combo: u8,
    pub committed_combo: u8,
    pub frame: usize,
    pub frame_count: usize,
    pub frame_counter: u8,
    pub animation_flags: u8,
    pub basic_active: bool,
    pub contact_armed: bool,
    pub previous_contact_frame: i8,
    pub pending: bool,
    pub commit_id: u64,
}

impl Default for PlayerAttackState {
    fn default() -> Self {
        Self { action: 0, action_row: 0, pza_action: 0, direction: PlayerDirection::South,
            combo: 0, committed_combo: 0, frame: 0, frame_count: 0, frame_counter: 0,
            animation_flags: 5, basic_active: false, contact_armed: false,
            previous_contact_frame: 0, pending: false, commit_id: 0 }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PlayerAttackContact {
    pub id: u64,
    pub state: PlayerAttackState,
    pub shape: i16,
    pub target_mode: u8,
}

#[derive(Debug)]
struct PlayerAttackData {
    actions: crate::tables::XlsPCAction,
    pza: crate::animation_player::PzaResource,
    class: u8,
    final_combo: u8,
    basic_combo: u8,
}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub enum OrdinaryCombatSupport {
    NotInitialized,
    Ready,
    MissingData,
    UnsupportedRestore,
    UnsupportedContext,
}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub enum TitleRewardGrantError {
    MissingInventory,
    MissingItemTable,
    Item(crate::inventory::TitleGrantError),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MobCombatSnapshot {
    pub spawn: crate::combat::MobSpawnIdentity,
    pub row: u16,
    pub object_type: i8,
    pub variant: u8,
    pub ai_type: i32,
    pub level: u8,
    pub hp: i32,
    pub max_hp: i32,
    pub sp: i32,
    pub max_sp: i32,
    pub death_phase: crate::combat::MobDeathPhase,
    pub last_attacker: Option<ScriptActorIdentity>,
    pub action: u8,
    pub frame: usize,
    pub animation_complete: bool,
    pub reaction_state: i32,
    pub reaction_height: i16,
    pub corpse_elapsed: u16,
    pub corpse_duration: u16,
    pub death_remaining: u8,
    pub death_moving: bool,
    pub basic_active: bool,
    pub basic_cooldown: i32,
    pub attack_direction: i32,
    pub action_word: i32,
    pub walking: bool,
    pub walk_direction: u8,
    pub walk_remaining: u8,
}

#[derive(Debug)]
struct OrdinaryCombatTables {
    chars: crate::tables::XlsChar,
    balance: crate::GxlTable,
    maps: crate::tables::XlsMap,
}

#[derive(Debug)]
struct LiveMobCombat {
    update_enabled: bool,
    spawn: crate::combat::MobSpawnIdentity,
    row: u16,
    variant: u8,
    ai_type: i32,
    stats: crate::combat::MobCombatStats,
    character: crate::combat::CharacterCombatState,
    death: crate::combat::MobDeathLifecycle,
    last_attacker: Option<ScriptActorIdentity>,
    action: u8,
    frame: usize,
    frame_counter: u8,
    animation_complete: bool,
    reaction_state: i32,
    reaction_height: i16,
    trajectory: MobReactionTrajectory,
    corpse_elapsed: u16,
    corpse_duration: u16,
    death_movement: Option<OrdinaryReactionMovement>,
    last_attack_direction: u8,
    reserved_cell: Option<[i32; 2]>,
    basic_active: bool,
    contact_armed: bool,
    previous_contact_frame: i8,
    attack_direction: i32,
    basic_cooldown: i32,
    first_target: Option<u32>,
    action_word: i32,
    walking: bool,
    walk_direction: u8,
    walk_remaining: u8,
    walk_speed_tier: u8,
    walk_pattern_index: u8,
    turn_active: bool,
    home_anchor: [u8; 2],
}

impl LiveMobCombat {
    fn apply_receive_override(&mut self, damage: i32) {
        if self.ai_type == 4 { self.ai_type = 1; }
        if damage == 0 { self.reaction_state = -1; }
    }

    fn cancel_basic_attack(&mut self) {
        self.basic_active = false;
        self.contact_armed = false;
    }

    fn reset_movement(&mut self) {
        self.walking = false;
        self.walk_direction = 0;
        self.walk_remaining = 0;
        self.walk_pattern_index = 0;
        self.turn_active = false;
    }
}

const MOB_WALK_PATTERNS: [&[u8]; 8] = [
    &[1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1],
    &[2, 1, 1, 2, 1, 1, 2, 1, 1, 2, 1, 1],
    &[2, 2, 2, 2, 2, 2, 2, 2],
    &[2, 3, 3, 2, 3, 3],
    &[4, 4, 4, 4],
    &[5, 6, 5],
    &[8, 8],
    &[16],
];

fn mob_walk_pattern(tier: u8) -> &'static [u8] {
    MOB_WALK_PATTERNS.get(usize::from(tier.max(1)) - 1).copied().unwrap_or(&MOB_WALK_PATTERNS[7])
}

fn cardinal_delta(direction: usize) -> (i32, i32) {
    match direction { 0 => (0, -1), 1 => (1, 0), 2 => (0, 1), _ => (-1, 0) }
}

fn terrain_admits_walk(attribute: u8) -> bool {
    attribute & 0xc1 == 0
}

#[derive(Debug, Clone, Copy, Default)]
struct MobReactionTrajectory {
    magnitude: i32,
    angle: i32,
    time: i32,
}

impl MobReactionTrajectory {
    fn advance(&mut self, rng: &mut crate::combat::CombatRng) -> i16 {
        if self.magnitude <= 0 { return 0; }
        self.time = self.time.wrapping_add(1);
        let x = self.magnitude.wrapping_mul(crate::combat::hit_line_sin100(90 - self.angle));
        let y = self.magnitude.wrapping_mul(crate::combat::hit_line_sin100(self.angle)).wrapping_sub(98i32.wrapping_mul(self.time));
        let mut result = [x / 10, y / 10];
        for (index, numerator) in [x, y].into_iter().enumerate() {
            if numerator > 0 && result[index] == 0 && rng.roll(50) == 0 { result[index] = 1; }
        }
        if result[1] > 0 { result[1] as i16 } else { *self = Self::default(); 0 }
    }
}

fn ordinary_player_reaction(balance: &crate::GxlTable, class: usize, combo: u8, basic_combo: u8,
    contact_armed: bool, critical: bool, stat32: crate::combat::CombatStat, rng: &mut crate::combat::CombatRng) -> Option<u8> {
    if critical { return Some(3); }
    if contact_armed { return Some(1); }
    let base = if combo == basic_combo { 0x6e } else if combo > basic_combo { 0x76 } else { 0x66 };
    let rate3 = stat32.with_extra(i32::from(balance.field_u16(base + class, 0)?));
    let rate2 = i32::from(balance.field_u16(base - 4 + class, 0)?);
    Some(if rng.roll(100) + 1 <= rate3 { 3 } else if rng.roll(100) + 1 <= rate2 { 2 } else { 1 })
}

fn reaction_chain_occupied(map: &MapNavigationMap, pointers: &[Option<u32>], alive: &[bool],
    position: WorldPoint, facing: u8, footprint: [u8; 2], record: u32) -> bool {
    let x = (position.x / 16.0) as i32;
    let y = (position.y / 16.0) as i32;
    let [w, h] = footprint.map(i32::from);
    let direction = (facing + 2) & 3;
    let (left, top, width, height) = match direction {
        0 => (x - ((w - 1) >> 1), y - 2 * ((h - 1) >> 1) - 1, w, 1),
        1 => (x + 2 * (w >> 1) + 1, y - ((h - 1) >> 1), 1, h),
        2 => (x - ((w - 1) >> 1), y + 2 * (h >> 1) + 1, w, 1),
        _ => (x - 2 * ((w - 1) >> 1) - 1, y - ((h - 1) >> 1), 1, h),
    };
    (top..top + height).any(|cy| (left..left + width).any(|cx| {
        if cx < 0 || cy < 0 || cx >= map.width() as i32 || cy >= map.height() as i32 { return false; }
        pointers[cy as usize * map.width() + cx as usize].is_some_and(|other|
            other != record && alive.get(other as usize).copied().unwrap_or(true))
    }))

}

fn write_combat_footprint(map: &MapNavigationMap, attributes: &mut [u8], pointers: &mut [Option<u32>],
    origin: [i32; 2], footprint: [u8; 2], record: u32, set: bool) {
    let left = origin[0] - ((i32::from(footprint[0]) - 1) >> 1);
    let top = origin[1] - ((i32::from(footprint[1]) - 1) >> 1);
    for y in top..top + i32::from(footprint[1]) {
        for x in left..left + i32::from(footprint[0]) {
            if x < 0 || y < 0 || x >= map.width() as i32 || y >= map.height() as i32 { continue; }
            let cell = y as usize * map.width() + x as usize;
            if set { attributes[cell] |= 0x80; pointers[cell] = Some(record); }
            else { attributes[cell] &= !0x80; pointers[cell] = None; }
        }
    }
}

fn ordinary_facing_gap(a: i32, b: i32, size_a: i32, size_b: i32, map_size: i32) -> i32 {
    let mut gap = a - b;
    let lower_a = a - ((size_a - 1) >> 1);
    let upper_b = (b + (size_b >> 1)).min(map_size);
    let candidates = [if lower_a >= 0 { lower_a - upper_b } else { upper_b },
        (a + (size_a >> 1)).min(map_size) - (b - ((size_b - 1) >> 1)).max(0)];
    for candidate in candidates { if candidate.abs() < gap.abs() { gap = candidate; } }
    gap
}

fn ordinary_viewport_contains(viewport: [i16; 4], x: i16, y: i16) -> bool {
    let [left, top, width, height] = viewport.map(i32::from);
    left <= i32::from(x) && i32::from(x) <= left + width
        && top <= i32::from(y) && i32::from(y) <= top + height
}

#[derive(Debug, Clone, Copy)]
struct OrdinaryReactionMovement {
    direction: u8,
    remaining: u8,
    slowdown: i16,
    speed: i16,
    origin: [i32; 2],
    reservation_cells: u8,
}

impl OrdinaryReactionMovement {
    fn step(&mut self) -> u8 { self.step_for_reaction(4) }

    fn step_for_reaction(&mut self, reaction: i32) -> u8 {
        let candidate = self.speed + if reaction > 0 { self.slowdown } else { 0 };
        let mut step = i16::from(self.remaining);
        if candidate > 0 && step > candidate { step = candidate; }
        let step = step.min(16) as u8;
        self.remaining -= step;
        if reaction > 0 { self.slowdown = i16::from((self.slowdown as i8).wrapping_sub(1)); }
        step
    }
}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub struct HitLineRecipe {
    pub angle: u16,
    pub budget: u16,
    pub lifetime: u16,
    pub length: u8,
    pub thickness: u8,
}

#[derive(Debug, Clone, PartialEq)]
pub struct HitFxRecipe {
    pub contact: u64,
    pub target: crate::combat::MobSpawnIdentity,
    pub origin: WorldPoint,
    pub origin_height: i32,
    pub critical: bool,
    pub radius_shift: u8,
    pub object_group: u8,
    pub color: u32,
    pub lines: Vec<HitLineRecipe>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EngineFairyKillProgression {
    pub spawn: crate::combat::MobSpawnIdentity,
    pub mob_level: u8,
    pub result: crate::fairy::FairyKillProgression,
    pub after: crate::fairy::FairyProgression,
}

#[derive(Debug)]
pub enum EngineCombatEvent {
    Unsupported(OrdinaryCombatSupport),
    ContactDamage { contact: u64, target: crate::combat::MobSpawnIdentity,
        outgoing: crate::combat::OutgoingDamageResult, application: crate::combat::DamageApplication, receive_accepted: bool },
    ContactResult { contact: u64, mode: u8 },
    HitFx(HitFxRecipe),
    DeathQueued(crate::combat::MobDeathQueued),
    DeathDrop(crate::combat::MobSpawnIdentity),
    DeathFinalized(crate::combat::MobDeathFinalized),
    RewardsApplied { experience: u32, gold: u32, feedback: bool },
    MobAttackStarted { spawn: crate::combat::MobSpawnIdentity, direction: u8 },
    PlayerDamaged { attacker: crate::combat::MobSpawnIdentity,
        outgoing: crate::combat::OutgoingDamageResult, application: crate::combat::DamageApplication, receive_accepted: bool },
    PlayerHitFx { origin: WorldPoint, origin_height: i32, critical: bool, radius_shift: u8, lines: Vec<HitLineRecipe> },
    PlayerKnockRequested { attacker: crate::combat::MobSpawnIdentity, reaction: u8, admitted: bool, direction: i32 },
}

#[derive(Debug, Default)]
struct DirectionPressState {
    physical: EngineInput,
    key_state: u8,
    press_since_update: bool,
    deferred_release: bool,
    held: Option<PlayerDirection>,
    released: Option<PlayerDirection>,
    last_press_ms: Option<u64>,
    double_press: bool,
}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub struct ScriptActorIdentity {
    record: u32,
    generation: u64,
}

impl ScriptActorIdentity {
    pub fn record(self) -> u32 { self.record }
}

#[derive(Debug)]
pub struct NativeEngine {
    screen: EngineScreen,
    clock_ms: u32,
    input: EngineInput,
    input_clock_ms: u64,
    direction_press: DirectionPressState,
    player_movement: PlayerMovementState,
    movement_elapsed_ms: u32,
    player_movement_tier: u8,
    player_movement_shift: u8,
    player_dash_blocked: bool,
    attack_timer_ms: u32,
    attack_data: Option<PlayerAttackData>,
    ordinary_combat_tables: Option<OrdinaryCombatTables>,
    ordinary_combat_support: OrdinaryCombatSupport,
    fresh_normal_combat_eligible: bool,
    ordinary_combat_initialized: bool,
    mobs: Vec<Option<LiveMobCombat>>,
    combat_occupancy: Vec<Option<u32>>,
    combat_map_attributes: Vec<u8>,
    combat_viewport: Option<[i16; 4]>,
    mob_animations: std::collections::BTreeMap<u16, crate::PzaResource>,
    mob_frame_tops: std::collections::BTreeMap<u16, Vec<i16>>,
    ordinary_fairy_present: Option<bool>,
    fairy_progression: Option<crate::fairy::FairyProgression>,
    fairy_quest_six_state: Option<i8>,
    fairy_kill_results: VecDeque<EngineFairyKillProgression>,
    combat_graphics_quality: Option<i32>,
    combat_events: VecDeque<EngineCombatEvent>,
    kill_pending: crate::combat::PlayerKillPending,
    attack_context: PlayerAttackContext,
    attack_state: PlayerAttackState,
    attack_physical: bool,
    attack_pulse: bool,
    attack_contacts: VecDeque<PlayerAttackContact>,
    attack_candidates: Vec<crate::combat::MobSpawnIdentity>,
    attack_contact_id: u64,
    attack_result_pending: Option<PlayerAttackContact>,
    world_width: f32,
    world_height: f32,
    player_level: Option<u8>,
    player_reward_balances: Option<(u32, u32)>,
    player_inventory: Option<crate::inventory::PlayerInventory>,
    item_table: Option<crate::tables::XlsItem>,
    inventory_initialization_pending: bool,
    resource_initialization_pending: bool,
    fresh_inventory_class: Option<u8>,
    player_stat_tables: Option<(crate::tables::XlsPCNew, crate::tables::XlsPCStatUp)>,
    player_resources: Option<LivePlayerResources>,
    map: Option<MapNavigationMap>,
    map_footprint: Option<crate::map_navigation::MapFootprint>,
    npcs: Vec<Option<NpcPlacementState>>,
    map_actor_generation: u64,
    player_actor_generation: u64,
    special_actor_designation: Option<ScriptActorIdentity>,
    player_x: f32,
    player_y: f32,
    player_visible: bool,
    quest_ready_feedback: bool,
    camera_target: CameraTarget,
    screen_blend: (u16, u8),
    script_suppression: bool,
    visited_maps: std::collections::BTreeSet<u16>,
    map_grayscale: i8,
    transition: Option<(u8, u16, u8, bool)>,
    player_runtime_layer: u8,
    gameplay_rng: crate::combat::CombatRng,
    scripted_walk: ScriptedWalk,
    group_targets: Vec<(u32, u32, u32)>,
    group_walks: Vec<ScriptedWalk>,
    group_status: u32,
    npc_movement_tiers: Vec<u8>,
    monster_movement_tiers: Vec<u8>,
    player_cached_frame_height: i8,
    scripted_spawn: Option<(f32, f32, PlayerDirection)>,
    player_motion: PlayerMotion,
    player_direction: PlayerDirection,
    player_cursor: PlayerAnimationCursor,
    walk_phase_ms: u32,
    idle_frame_count: usize,
    walk_frame_count: usize,
    attack_frame_count: usize,
    entities: EntityStore,
    script: Option<LoadedScript>,
    events: VecDeque<EngineEvent>,
}

impl Default for NativeEngine {
    fn default() -> Self {
        Self {
            screen: EngineScreen::Title,
            clock_ms: 0,
            input: EngineInput::default(),
            input_clock_ms: 0,
            direction_press: DirectionPressState::default(),
            player_movement: PlayerMovementState::default(),
            movement_elapsed_ms: 0,
            player_movement_tier: 6,
            player_movement_shift: 0,
            player_dash_blocked: false,
            attack_timer_ms: 0,
            attack_data: None,
            ordinary_combat_tables: None,
            ordinary_combat_support: OrdinaryCombatSupport::NotInitialized,
            fresh_normal_combat_eligible: false,
            ordinary_combat_initialized: false,
            mobs: Vec::new(),
            combat_occupancy: Vec::new(),
            combat_map_attributes: Vec::new(),
            combat_viewport: None,
            mob_animations: std::collections::BTreeMap::new(),
            mob_frame_tops: std::collections::BTreeMap::new(),
            ordinary_fairy_present: None,
            fairy_progression: None,
            fairy_quest_six_state: None,
            fairy_kill_results: VecDeque::new(),
            combat_graphics_quality: None,
            combat_events: VecDeque::new(),
            kill_pending: crate::combat::PlayerKillPending::default(),
            attack_context: PlayerAttackContext::default(),
            attack_state: PlayerAttackState::default(),
            attack_physical: false,
            attack_pulse: false,
            attack_contacts: VecDeque::new(),
            attack_candidates: Vec::new(),
            attack_contact_id: 0,
            attack_result_pending: None,
            world_width: 480.0,
            world_height: 320.0,
            player_level: None,
            player_reward_balances: None,
            player_inventory: None,
            item_table: None,
            inventory_initialization_pending: false,
            resource_initialization_pending: false,
            fresh_inventory_class: None,
            player_stat_tables: None,
            player_resources: None,
            map: None,
            map_footprint: None,
            npcs: Vec::new(),
            map_actor_generation: 0,
            player_actor_generation: 0,
            special_actor_designation: None,
            player_x: 240.0,
            player_y: 160.0,
            player_visible: true,
            quest_ready_feedback: false,
            camera_target: CameraTarget::Actor(0),
            screen_blend: (0, 0),
            script_suppression: false,
            visited_maps: std::collections::BTreeSet::new(),
            map_grayscale: -1,
            transition: None,
            player_runtime_layer: 1,
            gameplay_rng: crate::combat::CombatRng::new(0),
            scripted_walk: ScriptedWalk::default(),
            group_targets: Vec::new(),
            group_walks: Vec::new(),
            group_status: 0,
            npc_movement_tiers: Vec::new(),
            monster_movement_tiers: Vec::new(),
            player_cached_frame_height: 0,
            scripted_spawn: None,
            player_motion: PlayerMotion::Idle,
            player_direction: PlayerDirection::South,
            player_cursor: PlayerAnimationCursor::new(),
            walk_phase_ms: 0,
            idle_frame_count: 0,
            walk_frame_count: 0,
            attack_frame_count: 0,
            entities: EntityStore::default(),
            script: None,
            events: VecDeque::new(),
        }
    }
}

impl NativeEngine {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn screen(&self) -> EngineScreen {
        self.screen
    }

    pub fn clock_ms(&self) -> u32 {
        self.clock_ms
    }

    pub fn player_level(&self) -> Option<u8> { self.player_level }

    pub fn player_reward_balances(&self) -> Option<(u32, u32)> { self.player_reward_balances }

    pub fn add_consumable_quest_reward(&mut self, item_id: u16, quantity: u8, experience: u32, money: u32) -> bool {
        let (Some(table), Some(inventory)) = (self.item_table.as_ref(), self.player_inventory.as_ref()) else { return false; };
        let catalog = crate::inventory::ItemCatalog::new(table);
        let Ok(item_id) = i16::try_from(item_id) else { return false; };
        let Some(definition) = catalog.definition(item_id) else { return false; };
        if definition.item_category() != Some(2) || definition.is_stackable() != Some(true) || quantity == 0 || quantity > 99 { return false; }
        let Some(item) = crate::inventory::ItemInstance::from_definition(&definition, i32::from(quantity)) else { return false; };
        let mut updated = inventory.clone();
        if updated.items.insert_in_bag(item, &catalog).is_none() { return false; }
        if !self.add_scalar_rewards(experience, money) { return false; }
        self.player_inventory = Some(updated);
        true
    }

    pub fn add_scalar_rewards(&mut self, experience: u32, money: u32) -> bool {
        let (Some(old_level), Some((current_experience, current_money))) = (self.player_level, self.player_reward_balances) else { return false; };
        let Some((level, remaining)) = crate::combat::player_experience_rollover(old_level, current_experience.wrapping_add(experience)) else { return false; };
        let mut resources = self.player_resources.clone();
        if let Some(state) = resources.as_mut() {
            let Some((new, up)) = self.player_stat_tables.as_ref() else { return false; };
            if level > old_level {
                for attribute in 0..4 {
                    let Some(growth) = new.base_stat_growth(state.class as usize, attribute, old_level, level) else { return false; };
                    let Some(value) = state.base_attributes[attribute].checked_add(i32::from(growth)) else { return false; };
                    state.base_attributes[attribute] = value;
                }
            }
            let Some(caps) = Self::resource_caps(state.class, state.base_attributes, up, self.item_table.as_ref(), self.player_inventory.as_ref()) else { return false; };
            if !state.character.update_resource_caps(caps.0, caps.1) { return false; }
            if level > old_level {
                let delta = u32::from(level - old_level);
                let Some(stat) = state.awarded_stat_points.checked_add(6 * delta) else { return false; };
                let Some(skill) = state.awarded_skill_points.checked_add(2 * delta) else { return false; };
                state.awarded_stat_points = stat;
                state.awarded_skill_points = skill;
                state.character.set_hp(caps.0);
                state.character.full_sp();
            }
        }
        let money = (current_money.wrapping_add(money) as i32).clamp(0, 999_999_999) as u32;
        self.player_resources = resources;
        self.player_level = Some(level);
        self.player_reward_balances = Some((remaining, money));
        true
    }

    fn resource_caps(class: u8, attributes: [i32; 4], up: &crate::tables::XlsPCStatUp,
        items: Option<&crate::tables::XlsItem>, inventory: Option<&crate::inventory::PlayerInventory>) -> Option<(i32, i32)> {
        if attributes.iter().any(|value| *value < 0) { return None; }
        let inventory = inventory?;
        let modifiers = inventory.items.equipped_modifiers(&inventory.equipment, &crate::inventory::ItemCatalog::new(items?))?;
        let caps = crate::combat::class_resources_with_modifiers(class as usize, attributes, up, &modifiers)?;
        (caps.0 > 0 && caps.1 >= 0).then_some(caps)
    }

    pub fn load_player_stat_tables(&mut self, new_bytes: &[u8], up_bytes: &[u8]) -> bool {
        let (Ok(new), Ok(up)) = (crate::tables::XlsPCNew::parse(new_bytes), crate::tables::XlsPCStatUp::parse(up_bytes)) else { return false; };
        for class in 0..4 {
            let Some(base) = new.base_stats(class) else { return false; };
            for attribute in 0..4 {
                if new.base_stat_growth(class, attribute, 1, 99).is_none() { return false; }
            }
            if crate::combat::class_resource_base(class, base.map(i32::from), &up).is_none() { return false; }
        }
        if let Some(state) = self.player_resources.as_ref() {
            let caps = Self::resource_caps(state.class, state.base_attributes, &up, self.item_table.as_ref(), self.player_inventory.as_ref());
            if caps != Some((state.character.max_hp(), state.character.max_sp())) { return false; }
        }
        self.player_stat_tables = Some((new, up));
        true
    }

    pub fn initialize_player_resources(&mut self, class: u8) -> bool {
        if !self.resource_initialization_pending || self.player_resources.is_some()
            || self.fresh_inventory_class != Some(class) || self.player_level != Some(1)
            || self.player_reward_balances != Some((0, 0)) { return false; }
        let Some((new, up)) = self.player_stat_tables.as_ref() else { return false; };
        let Some(attributes) = new.base_stats(class as usize) else { return false; };
        let attributes = attributes.map(i32::from);
        let Some((hp, sp)) = Self::resource_caps(class, attributes, up, self.item_table.as_ref(), self.player_inventory.as_ref()) else { return false; };
        self.player_resources = Some(LivePlayerResources {
            class, base_attributes: attributes,
            character: crate::combat::CharacterCombatState::new(0, hp, sp),
            awarded_stat_points: 0, awarded_skill_points: 0,
        });
        self.resource_initialization_pending = false;
        true
    }

    pub fn resources(&self) -> Option<PlayerResources> {
        let state = self.player_resources.as_ref()?;
        Some(PlayerResources {
            class: state.class, base_attributes: state.base_attributes,
            hp: state.character.hp(), max_hp: state.character.max_hp(),
            sp: state.character.sp(), max_sp: state.character.max_sp(),
            context: PlayerResourceContext::OrdinaryNoTitleNoSkills,
            unspent_stat_points: Some(state.awarded_stat_points), unspent_skill_points: Some(state.awarded_skill_points),
            awarded_stat_points: state.awarded_stat_points, awarded_skill_points: state.awarded_skill_points,
        })
    }

    pub fn set_player_hp(&mut self, hp: i32) -> bool {
        let Some(state) = self.player_resources.as_mut() else { return false; };
        state.character.set_hp(hp);
        true
    }

    pub fn set_player_sp(&mut self, sp: i32) -> bool {
        let Some(state) = self.player_resources.as_mut() else { return false; };
        state.character.set_sp(sp);
        true
    }

    pub fn damage_player(&mut self, amount: i32) -> bool {
        self.player_resources.as_mut().is_some_and(|state| state.character.damage(amount))
    }

    pub fn spend_player_sp(&mut self, amount: i32) -> bool {
        self.player_resources.as_mut().is_some_and(|state| state.character.spend_sp(amount))
    }

    pub fn player_position(&self) -> (f32, f32) {
        (self.player_x, self.player_y)
    }

    pub fn player_motion(&self) -> PlayerMotion {
        self.player_motion
    }

    pub fn player_visible(&self) -> bool { self.player_visible }

    pub fn map_grayscale(&self) -> i8 { self.map_grayscale }

    pub fn screen_blend(&self) -> (u16, u8) { self.screen_blend }

    pub fn script_suppression(&self) -> bool { self.script_suppression }

    pub fn map_visited(&self, map_id: u16) -> bool { self.visited_maps.contains(&map_id) }

    pub fn transition_snapshot(&self) -> Option<(u8, u16, u8, bool)> {
        self.transition
    }

    pub fn transition_busy(&self) -> bool {
        self.transition.is_some_and(|(_, _, _, busy)| busy)
    }

    pub fn try_start_transition(&mut self, opcode: u32, rgb: [u32; 3]) -> TransitionStartStatus {
        let (mode, phase) = match opcode {
            20 => (2, 0),
            21 => (1, 15),
            _ => return TransitionStartStatus::Invalid,
        };
        if self.transition_busy() {
            return TransitionStartStatus::Busy;
        }
        if self.script_suppression {
            return TransitionStartStatus::Started;
        }
        let color = (u16::from(rgb[0] as u8 >> 3) << 11)
            | (u16::from(rgb[1] as u8 >> 2) << 5)
            | u16::from(rgb[2] as u8 >> 3);
        self.transition = Some((mode, color, phase, true));
        TransitionStartStatus::Started
    }

    pub fn transition_rendered(&mut self) {
        let Some((mode, color, phase, true)) = self.transition else { return; };
        self.transition = match mode {
            2 if phase >= 14 => None,
            2 => Some((mode, color, phase + 2, true)),
            1 if phase <= 2 => Some((mode, color, 0, false)),
            1 => Some((mode, color, phase - 2, true)),
            _ => self.transition,
        };
    }


    pub fn camera_position(&self) -> WorldPoint {
        match self.camera_target {
            CameraTarget::Fixed(point) => point,
            CameraTarget::Actor(record) if record != 0 => self.actor(record).map_or(WorldPoint::new(self.player_x, self.player_y), |actor| actor.position),
            _ => WorldPoint::new(self.player_x, self.player_y),
        }
    }

    pub fn finish_script_scene(&mut self) {
        self.camera_target = CameraTarget::Actor(0);
        self.player_visible = true;
        self.quest_ready_feedback = false;
        self.reset_frame_input();
        if self.screen_blend.1 != 0 && !self.transition_busy() {
            self.screen_blend = (0, 0);
            self.transition = Some((2, 0, 0, true));
        }
    }

    pub fn player_direction(&self) -> PlayerDirection {
        self.player_direction
    }

    pub fn entities(&self) -> &EntityStore {
        &self.entities
    }

    pub fn apply(&mut self, command: EngineCommand) {
        match command {
            EngineCommand::ShowTitle => {
                self.screen = EngineScreen::Title;
                self.reset_frame_input();
            }
            EngineCommand::ShowMenu => {
                self.screen = EngineScreen::Menu;
                self.reset_frame_input();
            }
            EngineCommand::BeginIntro => {
                self.screen = EngineScreen::Intro;
                self.reset_frame_input();
            }
            EngineCommand::StartNewGame => {
                self.invalidate_script_actor_identities();
                self.player_movement_tier = 6;
                self.player_movement_shift = 0;
                self.player_dash_blocked = false;
                self.screen_blend = (0, 0);
                self.script_suppression = false;
                self.visited_maps.clear();
                self.transition = None;
                self.player_inventory = None;
                self.inventory_initialization_pending = true;
                self.resource_initialization_pending = true;
                self.reset_player_attack();
                self.fresh_normal_combat_eligible = true;
                self.ordinary_combat_initialized = false;
                self.ordinary_combat_support = OrdinaryCombatSupport::NotInitialized;
                self.mobs.clear();
                self.combat_events.clear();
                self.kill_pending = Default::default();
                self.ordinary_fairy_present = None;
                self.fairy_progression = None;
                self.fairy_quest_six_state = None;
                self.fairy_kill_results.clear();
                self.combat_viewport = None;
                self.fresh_inventory_class = None;
                self.player_resources = None;
                self.player_level = Some(1);
                self.player_reward_balances = Some((0, 0));
                self.cancel_scripted_walk();
                self.player_visible = true;
                self.camera_target = CameraTarget::Actor(0);
                self.screen = EngineScreen::Gameplay;
                self.player_x = 240.0;
                self.player_y = 160.0;
                self.reset_frame_input();
                self.apply_spawn_placement();
            }
            EngineCommand::SetInput { x, y } => {
                self.set_direction_input_at(x, y, self.input_clock_ms);
            }
            EngineCommand::Attack => {
                if self.attack_data.is_some() {
                    self.pulse_player_attack();
                } else if self.screen == EngineScreen::Gameplay && self.attack_timer_ms == 0 {
                    self.attack_timer_ms = ENGINE_ATTACK_DURATION_MS;
                    self.push_event(EngineEvent::AttackStarted);
                }
            }
            EngineCommand::SetWorldSize { width, height } => {
                if width.is_finite() && height.is_finite() && width > 0.0 && height > 0.0 {
                    self.world_width = width;
                    self.world_height = height;
                }
            }
        }
    }

    fn reset_frame_input(&mut self) {
        self.cancel_direction_input();
        self.player_movement = PlayerMovementState::default();
        self.movement_elapsed_ms = 0;
        self.attack_timer_ms = 0;
        self.cancel_player_attack();
    }

    fn push_event(&mut self, event: EngineEvent) {
        if self.events.len() >= 1024 {
            self.events.pop_front();
        }
        self.events.push_back(event);
    }

    pub fn pop_event(&mut self) -> Option<EngineEvent> {
        self.events.pop_front()
    }

    pub fn pending_event_count(&self) -> usize {
        self.events.len()
    }

    pub fn set_motion_frame_counts(&mut self, idle: usize, walk: usize, attack: usize) {
        self.idle_frame_count = idle;
        self.walk_frame_count = walk;
        self.attack_frame_count = attack;
    }

    pub fn load_map(&mut self, bytes: &[u8], map_id: u16) -> Result<(), EngineError> {
        let parsed = MapNavigationMap::parse_zt1(bytes)
            .map_err(|error| EngineError::Map(Box::new(error)))?
            .with_map_id(map_id);
        self.install_map(parsed, map_id);
        Ok(())
    }

    pub fn player_exit(&self) -> Option<(usize, crate::map_navigation::MapExitRecord)> {
        let map = self.map.as_ref()?;
        if !self.player_x.is_finite() || !self.player_y.is_finite() || self.player_x < 0.0 || self.player_y < 0.0 { return None; }
        map.exit_at_cell(crate::map_navigation::CellCoordinate {
            x: (self.player_x / MAP_CELL_SIZE_PX) as usize,
            y: (self.player_y / MAP_CELL_SIZE_PX) as usize,
        })
    }

    pub fn load_exit_destination(&mut self, exit_index: usize, bytes: &[u8], map_id: u16) -> Result<(), EngineError> {
        let source = self.map.as_ref().ok_or(EngineError::InvalidData)?;
        let exit = *source.exit_records().get(exit_index).ok_or(EngineError::InvalidData)?;
        if exit.destination_map <= 0 || exit.destination_map as u16 != map_id || exit.arrival_mode > 3
            || !self.player_x.is_finite() || !self.player_y.is_finite() || self.player_x < 0.0 || self.player_y < 0.0 {
            return Err(EngineError::InvalidData);
        }
        let cell = crate::map_navigation::CellCoordinate {
            x: (self.player_x / MAP_CELL_SIZE_PX) as usize,
            y: (self.player_y / MAP_CELL_SIZE_PX) as usize,
        };
        if !exit.contains(cell) { return Err(EngineError::InvalidData); }
        let parsed = MapNavigationMap::parse_zt1(bytes).map_err(|error| EngineError::Map(Box::new(error)))?.with_map_id(map_id);
        if exit.destination.x >= parsed.width() || exit.destination.y >= parsed.height() {
            return Err(EngineError::InvalidData);
        }
        self.install_map(parsed, map_id);
        self.set_scripted_spawn(exit.destination.x as u32, exit.destination.y as u32, u32::from(exit.arrival_mode));
        self.reset_frame_input();
        Ok(())
    }

    pub fn load_script_destination(&mut self, bytes: &[u8], map_id: u16, x: u8, y: u8, facing: u8) -> Result<(), EngineError> {
        if map_id == 0 || facing > 3 { return Err(EngineError::InvalidData); }
        let parsed = MapNavigationMap::parse_zt1(bytes).map_err(|error| EngineError::Map(Box::new(error)))?.with_map_id(map_id);
        if usize::from(x) >= parsed.width() || usize::from(y) >= parsed.height() { return Err(EngineError::InvalidData); }
        self.install_map(parsed, map_id);
        self.set_scripted_spawn(u32::from(x), u32::from(y), u32::from(facing));
        self.reset_frame_input();
        Ok(())
    }

    fn install_map(&mut self, parsed: MapNavigationMap, map_id: u16) {
        self.map_actor_generation = self.map_actor_generation.checked_add(1).expect("actor generation exhausted");
        if self.special_actor_designation.is_some_and(|identity| identity.record != 0) {
            self.special_actor_designation = None;
        }
        self.camera_target = CameraTarget::Actor(0);
        if self.loaded_map_id() != Some(map_id) {
            self.scripted_spawn = None;
        }
        self.cancel_scripted_walk();
        let map = &parsed;
        self.npcs = parsed.sections().iter().enumerate().flat_map(|(layer, section)| {
            section.records_20().iter().map(move |record| {
                NpcPlacementState::from_character_record(record).map(|mut actor| {
                    actor.source_layer = Some(layer);
                    let cell = record.cell();
                    let attribute = map.cell(0, cell.x, cell.y).map_or(1, |cell| cell.attribute());
                    if crate::map_navigation::upstair_door_attribute(attribute) {
                        actor.runtime_layer = 2;
                    }
                    actor
                })
            })
        }).collect();
        self.map_footprint = Some(parsed.footprint());
        self.combat_map_attributes = (0..parsed.height()).flat_map(|y| (0..parsed.width()).map(move |x| (x, y)))
            .map(|(x, y)| parsed.cell(0, x, y).map_or(1, |cell| cell.attribute())).collect();
        self.map = Some(parsed);
        self.map_grayscale = -1;
        self.combat_viewport = None;
        self.mobs.clear();
        self.combat_occupancy.clear();
        if self.ordinary_combat_support == OrdinaryCombatSupport::Ready {
            if let Err(reason) = self.rebuild_ordinary_mobs() {
                self.ordinary_combat_support = reason;
                self.mobs.clear();
                self.combat_events.push_back(EngineCombatEvent::Unsupported(reason));
            }
        }
        self.player_runtime_layer = 1;
        self.apply_spawn_placement();
        let (width, height) = self.map_world_size();
        self.push_event(EngineEvent::MapLoaded {
            map_id,
            width,
            height,
        });
    }

    pub fn npc_record_count(&self) -> usize { self.npcs.len() }

    pub fn npc(&self, selector: u32) -> Option<&NpcPlacementState> {
        self.actor(selector).filter(|actor| actor.category == 1)
    }

    pub fn npc_mut(&mut self, selector: u32) -> Option<&mut NpcPlacementState> {
        self.actor_mut(selector).filter(|actor| actor.category == 1)
    }

    pub fn player_runtime_layer(&self) -> u8 { self.player_runtime_layer }

    fn refresh_player_runtime_layer(&mut self) {
        let Some(map) = self.map.as_ref() else { return; };
        if !self.player_x.is_finite() || !self.player_y.is_finite() || self.player_x < 0.0 || self.player_y < 0.0 { return; }
        if let Some(cell) = map.cell(0, (self.player_x / MAP_CELL_SIZE_PX) as usize, (self.player_y / MAP_CELL_SIZE_PX) as usize) {
            self.player_runtime_layer = crate::map_navigation::automatic_actor_layer(self.player_runtime_layer, cell.attribute());
        }
    }

    pub fn player_facing_npc_base_cell_target(&self, runtime_layer: u8) -> Option<u32> {
        use crate::map_navigation::{actor_occupies_cell, interaction_cell, CellCoordinate};
        if !self.player_visible || runtime_layer > 2 { return None; }
        let map = self.map.as_ref()?;
        let cell_at = |point: WorldPoint| {
            if !point.x.is_finite() || !point.y.is_finite() || point.x < 0.0 || point.y < 0.0 {
                return None;
            }
            let cell = CellCoordinate {
                x: (point.x / MAP_CELL_SIZE_PX) as usize,
                y: (point.y / MAP_CELL_SIZE_PX) as usize,
            };
            (cell.x < map.width() && cell.y < map.height()).then_some(cell)
        };
        let direction = match self.player_direction {
            PlayerDirection::North => 0,
            PlayerDirection::East => 1,
            PlayerDirection::South => 2,
            PlayerDirection::West => 3,
            _ => return None,
        };
        let origin = cell_at(WorldPoint::new(self.player_x, self.player_y))?;
        let target = interaction_cell(origin, direction, 1, 1)?;
        if target.x >= map.width() || target.y >= map.height() { return None; }
        let mut occupant = None;
        for (index, actor) in self.npcs.iter().enumerate() {
            let Some(actor) = actor else { continue; };
            if !actor.visible || actor.runtime_layer != runtime_layer { continue; }
            let Some(cell) = cell_at(actor.position) else { continue; };
            if !actor_occupies_cell(cell, 1, 1, actor.direction, 0, target) { continue; }
            if actor.category != 1 || occupant.is_some() { return None; }
            occupant = u32::try_from(index + 1).ok();
        }
        occupant
    }

    pub fn actor(&self, selector: u32) -> Option<&NpcPlacementState> {
        self.npcs.get(selector.checked_sub(1)? as usize)?.as_ref()
    }

    pub fn actor_mut(&mut self, selector: u32) -> Option<&mut NpcPlacementState> {
        self.npcs.get_mut(selector.checked_sub(1)? as usize)?.as_mut()
    }

    fn invalidate_script_actor_identities(&mut self) {
        self.map_actor_generation = self.map_actor_generation.checked_add(1).expect("actor generation exhausted");
        self.player_actor_generation = self.player_actor_generation.checked_add(1).expect("actor generation exhausted");
        self.special_actor_designation = None;
    }

    pub fn script_actor_identity_is_live(&self, identity: ScriptActorIdentity) -> bool {
        if identity.record == 0 {
            identity.generation == self.player_actor_generation
        } else {
            identity.generation == self.map_actor_generation && self.actor(identity.record).is_some()
        }
    }

    pub fn seed_gameplay_rng(&mut self, seed: u32) {
        self.gameplay_rng = crate::combat::CombatRng::new(seed);
    }

    pub fn gameplay_rng_mut(&mut self) -> &mut crate::combat::CombatRng {
        &mut self.gameplay_rng
    }

    pub fn special_actor_designation(&self) -> Option<ScriptActorIdentity> {
        self.special_actor_designation.filter(|&identity| self.script_actor_identity_is_live(identity))
    }

    pub(crate) fn script_actor_record(&self, selector: u32) -> Option<u32> {
        if selector == 0 { return Some(0); }
        if selector >= 1000 { return None; }
        let base = self.map.as_ref()?.sections().first()?.records_20().len();
        selector.checked_add(u32::try_from(base).ok()?)
    }

    pub fn load_item_table(&mut self, bytes: &[u8]) -> bool {
        let Ok(table) = crate::tables::XlsItem::parse(bytes) else { return false; };
        if let Some(state) = self.player_resources.as_ref() {
            let Some((_, up)) = self.player_stat_tables.as_ref() else { return false; };
            let caps = Self::resource_caps(state.class, state.base_attributes, up, Some(&table), self.player_inventory.as_ref());
            if caps != Some((state.character.max_hp(), state.character.max_sp())) { return false; }
        }
        self.item_table = Some(table);
        true
    }

    pub fn initialize_player_inventory(&mut self, drops: &[u8], player_class: u8) -> bool {
        if !self.inventory_initialization_pending || self.player_inventory.is_some() || self.player_reward_balances != Some((0, 0)) || self.player_level != Some(1) { return false; }
        let Some(table) = self.item_table.as_ref() else { return false; };
        let Ok(drops) = crate::tables::XlsDropItem::parse(drops) else { return false; };
        let Some(inventory) = crate::inventory::PlayerInventory::new_game(&crate::inventory::ItemCatalog::new(table), &drops, player_class) else { return false; };
        self.player_inventory = Some(inventory);
        self.fresh_inventory_class = Some(player_class);
        self.inventory_initialization_pending = false;
        true
    }

    pub fn player_inventory(&self) -> Option<&crate::inventory::PlayerInventory> { self.player_inventory.as_ref() }

    pub fn title_rewards_supported(&self) -> bool {
        let Some(table) = self.item_table.as_ref() else { return false; };
        let Some(inventory) = self.player_inventory.as_ref() else { return false; };
        let catalog = crate::inventory::ItemCatalog::new(table);
        (724..=771).all(|item| {
            let mut probe = inventory.items.clone();
            probe.grant_title_item(&catalog, item, 4, None).is_ok()
        })
    }

    pub fn grant_title_reward(&mut self, item_id: i16, quality: i32) -> Result<crate::inventory::TitleItemGrant, TitleRewardGrantError> {
        let table = self.item_table.as_ref().ok_or(TitleRewardGrantError::MissingItemTable)?;
        let inventory = self.player_inventory.as_mut().ok_or(TitleRewardGrantError::MissingInventory)?;
        inventory.items.grant_title_item(&crate::inventory::ItemCatalog::new(table), item_id, quality, None)
            .map_err(TitleRewardGrantError::Item)
    }

    pub fn load_npc_movement_table(&mut self, bytes: &[u8]) -> bool {
        let Ok(table) = crate::tables::XlsNPC::parse(bytes) else { return false; };
        self.npc_movement_tiers = (0..table.record_count()).map(|row| table.movement_tier(row).unwrap_or(255)).collect();
        true
    }

    pub fn load_monster_movement_table(&mut self, bytes: &[u8]) -> bool {
        let Ok(table) = crate::tables::XlsChar::parse(bytes) else { return false; };
        self.monster_movement_tiers = (0..table.record_count()).map(|row| table.unknown_5(row).unwrap_or(255)).collect();
        true
    }

    pub fn scripted_walk_actor(&self) -> u32 { self.scripted_walk.actor }

    fn cancel_scripted_walk(&mut self) {
        self.group_targets.clear();
        self.group_walks.clear();
        self.group_status = 0;
        self.scripted_walk.actor = u32::MAX;
        self.scripted_walk.target = None;
        self.scripted_walk.waypoint = None;
        self.scripted_walk.elapsed = 0;
        self.scripted_walk.status = 0;
    }

    pub fn scripted_walk_status(&self) -> u32 { self.scripted_walk.status }

    fn begin_scripted_walk(&mut self, actor: u32, x: u32, y: u32) -> bool {
        if self.scripted_walk.target.is_some() { return false; }
        self.scripted_walk.status = 0;
        if x > 255 || y > 255 { return false; }
        let tier = if actor == 0 { 6 } else {
            let Some(npc) = self.script_actor_record(actor).and_then(|record| self.actor(record)) else { return false; };
            let tiers = if npc.category == 0 { &self.monster_movement_tiers } else { &self.npc_movement_tiers };
            let Some(tier) = tiers.get(npc.table_id as usize) else { return false; };
            *tier
        };
        if crate::map_navigation::movement_step_pattern(tier).is_none() { return false; }
        self.scripted_walk.actor = actor;
        self.scripted_walk.tier = tier;
        self.scripted_walk.step = 0;
        self.scripted_walk.target = Some(WorldPoint::new(x as f32 * 16.0 + 8.0, y as f32 * 16.0 + 8.0));
        self.scripted_walk.waypoint = None;
        self.scripted_walk.elapsed = 0;
        self.scripted_walk.status = 1;
        self.reset_frame_input();
        true
    }

    fn advance_scripted_walk(&mut self, delta_ms: u32) {
        self.scripted_walk.elapsed += delta_ms;
        while self.scripted_walk.elapsed >= 35 {
            self.scripted_walk.elapsed -= 35;
            let Some(target) = self.scripted_walk.target else { break; };
            let actor = self.scripted_walk.actor;
            let Some(record) = self.script_actor_record(actor) else { self.cancel_scripted_walk(); break; };
            let current = if actor == 0 { WorldPoint::new(self.player_x, self.player_y) } else {
                let Some(npc) = self.actor(record) else { self.cancel_scripted_walk(); break; };
                npc.position
            };
            if self.scripted_walk.waypoint.is_none() {
                let dx = target.x - current.x;
                let dy = target.y - current.y;
                let mut seed = self.gameplay_rng.seed();
                let direction = crate::map_navigation::scripted_move_direction(dx as i32, dy as i32, &mut seed);
                self.gameplay_rng = crate::combat::CombatRng::new(seed);
                let Some(direction) = direction else {
                    self.scripted_walk.status = 2;
                    self.scripted_walk.target = None;
                    if actor == 0 { self.player_motion = PlayerMotion::Idle; }
                    break;
                };
                let (x, y, facing) = match direction {
                    0 => (current.x, (current.y - 16.0).max(target.y), PlayerDirection::North),
                    1 => ((current.x + 16.0).min(target.x), current.y, PlayerDirection::East),
                    2 => (current.x, (current.y + 16.0).min(target.y), PlayerDirection::South),
                    _ => ((current.x - 16.0).max(target.x), current.y, PlayerDirection::West),
                };
                if self.map.is_some() && !self.movement_cell_clear(WorldPoint::new(x, y)) {
                    self.scripted_walk.status = 3;
                    self.scripted_walk.target = None;
                    if actor == 0 { self.player_motion = PlayerMotion::Idle; }
                    break;
                }
                if actor == 0 { self.player_direction = facing; }
                else if let Some(npc) = self.actor_mut(record) { npc.direction = direction; }
                self.scripted_walk.waypoint = Some(WorldPoint::new(x, y));
            }
            let waypoint = self.scripted_walk.waypoint.unwrap();
            let pattern = crate::map_navigation::movement_step_pattern(self.scripted_walk.tier).unwrap();
            let distance = pattern[self.scripted_walk.step as usize] as f32;
            self.scripted_walk.step = crate::map_navigation::next_movement_step(self.scripted_walk.tier, self.scripted_walk.step).unwrap();
            let velocity = WorldPoint::new((waypoint.x - current.x).clamp(-distance, distance), (waypoint.y - current.y).clamp(-distance, distance));
            let position = WorldPoint::new(current.x + velocity.x, current.y + velocity.y);
            if actor == 0 {
                self.player_x = position.x;
                self.player_y = position.y;
                self.player_motion = PlayerMotion::Walk;
            } else if let Some(npc) = self.actor_mut(record) { npc.position = position; }
            if position == target {
                self.scripted_walk.status = 2;
                self.scripted_walk.target = None;
                self.scripted_walk.waypoint = None;
                if actor == 0 { self.player_motion = PlayerMotion::Idle; }
                break;
            }
            if position == waypoint { self.scripted_walk.waypoint = None; }
        }
    }

    pub fn group_walk_status(&self) -> u32 { self.group_status }

    pub fn actor_is_walking(&self, actor: u32) -> bool {
        (self.script_actor_record(self.scripted_walk.actor) == Some(actor) && self.scripted_walk.status == 1)
            || self.group_walks.iter().any(|walk| self.script_actor_record(walk.actor) == Some(actor) && walk.status == 1)
    }

    fn start_group_walks(&mut self) -> bool {
        if self.group_status == 1 || self.scripted_walk.target.is_some() { return false; }
        let primary = std::mem::take(&mut self.scripted_walk);
        let mut walks = Vec::new();
        for (actor, x, y) in self.group_targets.clone() {
            if actor != 0 && self.script_actor_record(actor).and_then(|record| self.actor(record)).is_none() { continue; }
            if !self.begin_scripted_walk(actor, x, y) {
                self.scripted_walk = primary;
                return false;
            }
            walks.push(std::mem::take(&mut self.scripted_walk));
        }
        self.scripted_walk = primary;
        self.group_status = if walks.is_empty() { 2 } else { 1 };
        self.group_walks = walks;
        true
    }

    fn advance_group_walks(&mut self, delta_ms: u32) {
        let primary = std::mem::take(&mut self.scripted_walk);
        let mut walks = std::mem::take(&mut self.group_walks);
        for walk in &mut walks {
            std::mem::swap(&mut self.scripted_walk, walk);
            if self.scripted_walk.status == 1 { self.advance_scripted_walk(delta_ms); }
            std::mem::swap(&mut self.scripted_walk, walk);
        }
        self.scripted_walk = primary;
        if walks.iter().all(|walk| walk.status == 2) { self.group_status = 2; }
        else if walks.iter().any(|walk| walk.status == 3) { self.group_status = 3; }
        self.group_walks = walks;
    }

    pub fn apply_actor_script_event(&mut self, event: &ScriptEvent) -> bool {
        match (event.opcode, event.operands.as_slice()) {
            (81, [value]) => {
                self.map_grayscale = match *value {
                    0 => -1,
                    16 => 0,
                    value => value as i8,
                };
                return true;
            }
            (72, [selector]) => {
                self.special_actor_designation = self.script_actor_record(*selector)
                    .filter(|&record| record == 0 || self.actor(record).is_some())
                    .map(|record| ScriptActorIdentity {
                        record,
                        generation: if record == 0 { self.player_actor_generation } else { self.map_actor_generation },
                    });
                return true;
            }
            (71, _) => return false,
            (22, [red, green, blue, strength]) => {
                if self.script_suppression {
                    return true;
                }
                self.screen_blend = if *strength == 0 {
                    (0, 0)
                } else {
                    let color = (u16::from(*red as u8 >> 3) << 11)
                        | (u16::from(*green as u8 >> 2) << 5)
                        | u16::from(*blue as u8 >> 3);
                    (color, (*strength as i32).clamp(1, 15) as u8)
                };
                return true;
            }
            (42, []) => {
                let Some(record) = event.actor.and_then(|selector| self.script_actor_record(selector)) else { return false; };
                if record != 0 && self.actor(record).is_none() { return false; }
                self.camera_target = CameraTarget::Actor(record);
                return true;
            }
            (43, [x, y]) => {
                self.camera_target = CameraTarget::Fixed(WorldPoint::new(
                    (*x as i32).wrapping_shl(4).wrapping_add(8) as f32,
                    (*y as i32).wrapping_shl(4).wrapping_add(8) as f32,
                ));
                return true;
            }
            (68, [x, y, actor]) if *x <= 255 && *y <= 255 && self.group_status != 1 => {
                self.group_targets.push((*actor, *x, *y));
                return true;
            }
            (37, []) => return self.start_group_walks(),
            (69, []) => {
                self.group_targets.clear();
                self.group_walks.clear();
                self.group_status = 0;
                return true;
            }
            _ => {}
        }
        if let (Some(actor), 32, ScriptEventKind::MoveActor, [x, y]) = (event.actor, event.opcode, event.kind, event.operands.as_slice()) {
            return self.begin_scripted_walk(actor, *x, *y);
        }
        if event.actor != Some(0) {
            return self.apply_placement_script_event(event);
        }
        match (event.opcode, event.kind, event.operands.as_slice()) {
            (31, ScriptEventKind::MoveActor, [x, y, facing])
                if *facing < 4 || (*facing as i32) < 0 => {
                self.cancel_scripted_walk();
                self.set_scripted_spawn(*x, *y, *facing);
                true
            }
            (36, ScriptEventKind::State, [visible]) => {
                self.player_visible = *visible == 1;
                true
            }
            _ => false,
        }
    }

    pub fn apply_npc_script_event(&mut self, event: &ScriptEvent) -> bool {
        if event.actor.and_then(|selector| self.script_actor_record(selector)).and_then(|record| self.npc(record)).is_none() { return false; }
        self.apply_placement_script_event(event)
    }

    fn apply_placement_script_event(&mut self, event: &ScriptEvent) -> bool {
        let Some(record) = event.actor.and_then(|selector| self.script_actor_record(selector)) else { return false; };
        let Some(npc) = self.actor_mut(record) else {
            return false;
        };
        match (event.opcode, event.kind, event.operands.as_slice()) {
            (36, ScriptEventKind::State, [visible]) => {
                npc.set_visibility(*visible);
                if let Some(mob) = self.mobs.get_mut(record as usize - 1).and_then(Option::as_mut) {
                    mob.update_enabled = *visible == 1;
                }
                true
            }
            (31, ScriptEventKind::MoveActor, [x, y, direction])
                if *direction < 4 || *direction == u32::MAX => {
                npc.set_cell(*x, *y);
                if *direction != u32::MAX { npc.direction = *direction as u8; }
                true
            }
            _ => false,
        }
    }

    fn nearest_traversable_spawn(&self, from_x: f32, from_y: f32) -> Option<WorldPoint> {
        let map = self.map.as_ref()?;
        let footprint = map.footprint();
        let half = MAP_CELL_SIZE_PX / 2.0;
        let mut best: Option<(f32, WorldPoint)> = None;
        for cell in footprint.traversable_cells() {
            let center = WorldPoint::new(
                cell.x as f32 * MAP_CELL_SIZE_PX + half,
                cell.y as f32 * MAP_CELL_SIZE_PX + half,
            );
            if !footprint.can_occupy(center, ENGINE_PLAYER_RADIUS_PX) {
                continue;
            }
            let dx = center.x - from_x;
            let dy = center.y - from_y;
            let distance = dx * dx + dy * dy;
            if best.map(|(current, _)| distance < current).unwrap_or(true) {
                best = Some((distance, center));
            }
        }
        best.map(|(_, point)| point)
    }

    pub fn set_scripted_spawn(&mut self, cell_x: u32, cell_y: u32, facing: u32) {
        let half = MAP_CELL_SIZE_PX / 2.0;
        let direction = match facing {
            value if (value as i32) < 0 => self.player_direction,
            0 => PlayerDirection::North,
            1 => PlayerDirection::East,
            2 => PlayerDirection::South,
            _ => PlayerDirection::West,
        };
        self.scripted_spawn = Some((
            cell_x as f32 * MAP_CELL_SIZE_PX + half,
            cell_y as f32 * MAP_CELL_SIZE_PX + half,
            direction,
        ));
        self.apply_spawn_placement();
    }

    pub fn scripted_spawn(&self) -> Option<(f32, f32)> {
        self.scripted_spawn.map(|(x, y, _)| (x, y))
    }

    pub fn load_map_script_spawn(&mut self, bytes: &[u8]) -> Result<bool, EngineError> {
        self.script_suppression = false;
        let revisit = self.loaded_map_id().is_some_and(|map_id| {
            let visited = self.visited_maps.contains(&map_id);
            self.visited_maps.insert(map_id);
            visited
        });
        let program = ScriptProgram::parse_zt1(bytes)
            .map_err(|error| EngineError::Script(Box::new(error)))?;
        if revisit {
            self.script_suppression = true;
        }
        match program.player_spawn() {
            Some(placement) => {
                self.set_scripted_spawn(placement.cell_x, placement.cell_y, placement.facing);
                Ok(true)
            }
            None => Ok(false),
        }
    }

    fn apply_spawn_placement(&mut self) {
        self.reset_frame_input();
        if let Some((x, y, direction)) = self.scripted_spawn {
            self.player_x = x;
            self.player_y = y;
            self.player_direction = direction;
            self.refresh_player_runtime_layer();
            return;
        }
        if let Some(spawn) = self.nearest_traversable_spawn(self.player_x, self.player_y) {
            self.player_x = spawn.x;
            self.player_y = spawn.y;
            self.refresh_player_runtime_layer();
        }
    }

    pub fn loaded_map_id(&self) -> Option<u16> {
        self.map.as_ref().and_then(|map| map.map_id())
    }

    fn map_world_size(&self) -> (u32, u32) {
        match &self.map {
            Some(map) => {
                let size = map.footprint().world_size_px();
                (size.x as u32, size.y as u32)
            }
            None => (self.world_width as u32, self.world_height as u32),
        }
    }

    pub fn load_script(&mut self, bytes: &[u8]) -> Result<(), EngineError> {
        let program = ScriptProgram::parse_zt1(bytes)
            .map_err(|error| EngineError::Script(Box::new(error)))?;
        self.script = Some(LoadedScript {
            program,
            pc: 0,
            elapsed_ms: 0,
            finished: false,
        });
        Ok(())
    }

    pub fn script_instruction_count(&self) -> usize {
        self.script
            .as_ref()
            .map(|script| script.program.instructions().len())
            .unwrap_or(0)
    }

    pub fn script_pc(&self) -> Option<usize> {
        self.script.as_ref().map(|script| script.pc)
    }

    pub fn spawn_entity(&mut self, x: f32, y: f32) -> Result<EntityHandle, EngineError> {
        if !x.is_finite() || !y.is_finite() {
            return Err(EngineError::InvalidData);
        }
        let handle = self.entities.spawn(EngineEntity {
            x,
            y,
            motion: PlayerMotion::Idle,
            direction: PlayerDirection::South,
            cursor: PlayerAnimationCursor::new(),
        })?;
        self.push_event(EngineEvent::Spawned {
            handle: handle.raw(),
        });
        Ok(handle)
    }

    pub fn despawn_entity(&mut self, handle: EntityHandle) -> Result<(), EngineError> {
        self.entities.despawn(handle)?;
        self.push_event(EngineEvent::Despawned {
            handle: handle.raw(),
        });
        Ok(())
    }

    pub fn entity(&self, handle: EntityHandle) -> Result<&EngineEntity, EngineError> {
        self.entities.get(handle)
    }

    pub fn load_ordinary_combat_tables(&mut self, chars: &[u8], balance: &[u8], maps: &[u8]) -> Result<(), EngineError> {
        if self.ordinary_combat_support == OrdinaryCombatSupport::Ready { return Err(EngineError::InvalidData); }
        let chars = crate::tables::XlsChar::parse(chars).map_err(|_| EngineError::InvalidData)?;
        let expanded = crate::Zt1Table::parse(balance).map_err(|_| EngineError::InvalidData)?;
        let balance = crate::GxlTable::parse(expanded.bytes()).map_err(|_| EngineError::InvalidData)?;
        let maps = crate::tables::XlsMap::parse(maps).map_err(|_| EngineError::InvalidData)?;
        if balance.field_u16(0xb4, 0).is_none() || maps.table().field_u8(2, 1).is_none() {
            return Err(EngineError::InvalidData);
        }
        self.ordinary_combat_tables = Some(OrdinaryCombatTables { chars, balance, maps });
        Ok(())
    }

    pub fn apply_ordinary_quest_ready_feedback(&mut self) -> bool {
        if self.ordinary_combat_support != OrdinaryCombatSupport::Ready || self.special_actor_designation.is_some()
            || !self.player_resources.as_ref().is_some_and(|player| player.character.is_alive()) { return false; }
        let Some(map) = self.map.as_ref() else { return false; };
        let Some(tables) = self.ordinary_combat_tables.as_ref() else { return false; };
        let mut clears = Vec::new();
        for (index, actor) in self.npcs.iter().enumerate() {
            let Some(actor) = actor.as_ref().filter(|actor| actor.category == 0) else { continue; };
            let Some(mob) = self.mobs.get(index).and_then(Option::as_ref) else { return false; };
            if mob.character.object().object_type() != 4 || actor.runtime_layer != 1 || mob.ai_type == 10 { return false; }
            let Some(size) = tables.chars.table().field_u8(usize::from(mob.row), 4) else { return false; };
            let origin = if mob.death_movement.is_some() {
                let Some(reserved) = mob.reserved_cell else { return false; };
                reserved
            } else { [(actor.position.x / 16.0) as i32, (actor.position.y / 16.0) as i32] };
            clears.push((index, origin, [(size + 1).min(3), if size <= 1 { 1 } else { 2 }]));
        }
        self.quest_ready_feedback = true;
        for (index, origin, footprint) in clears {
            self.npcs[index].as_mut().unwrap().visible = false;
            self.mobs[index].as_mut().unwrap().update_enabled = false;
            write_combat_footprint(map, &mut self.combat_map_attributes, &mut self.combat_occupancy,
                origin, footprint, index as u32 + 1, false);
        }
        true
    }

    pub fn quest_ready_feedback(&self) -> bool { self.quest_ready_feedback }

    pub fn ordinary_combat_support(&self) -> OrdinaryCombatSupport { self.ordinary_combat_support }

    pub fn fresh_normal_combat_eligible(&self) -> bool { self.fresh_normal_combat_eligible }

    pub fn set_ordinary_fairy_present(&mut self, present: bool) { self.ordinary_fairy_present = Some(present); }

    pub fn fairy_progression(&self) -> Option<crate::fairy::FairyProgression> { self.fairy_progression }

    pub fn set_fairy_quest_six_state(&mut self, state: i8) { self.fairy_quest_six_state = Some(state); }

    pub fn set_fairy_quest_manager_state(&mut self, state: i8) { self.set_fairy_quest_six_state(state); }

    pub fn fairy_fresh_update(&mut self, skill_slots: &[crate::fairy::FairySkillSlot],
        skill_context: crate::fairy::FairySkillContext,
        follow_gates: crate::fairy::FairyFollowGates,
        player_ground: [i16; 2], player_moving: bool, global_clock: i32,
        follow: &mut crate::fairy::FairyFollowState,
    ) -> Option<(Vec<crate::fairy::FairySkillOutcome>, Option<crate::fairy::FairyFollowStep>)> {
        if self.ordinary_fairy_present != Some(true) || self.fairy_progression.is_none() {
            return None;
        }
        let skill_rules = crate::fairy::FairySkillRules::from_balance(
            &self.ordinary_combat_tables.as_ref()?.balance,
        )?;
        let skills = crate::fairy::fairy_pre_follow_skill_gates(
            &mut self.gameplay_rng, skill_slots, skill_context, skill_rules,
        );
        let step = follow.eligible_player_follow_step(
            player_ground, player_moving, global_clock, follow_gates, &mut self.gameplay_rng,
        );
        Some((skills, step))
    }

    pub fn pop_fairy_kill_progression(&mut self) -> Option<EngineFairyKillProgression> { self.fairy_kill_results.pop_front() }


    pub fn set_combat_graphics_quality(&mut self, quality: i32) { self.combat_graphics_quality = Some(quality); }

    pub fn load_mob_animation(&mut self, sprite_id: u16, pzx: &[u8]) -> Result<(), EngineError> {
        let section = crate::pzx_embedded_section(pzx, 12).ok_or(EngineError::InvalidData)?;
        let mut wrapped = b"PZA\x01".to_vec();
        wrapped.extend_from_slice(&section);
        let resource = crate::PzaResource::parse(&wrapped).map_err(|_| EngineError::InvalidData)?;
        for index in 16..20 {
            if resource.action(index).is_none_or(|action| action.entry_count() == 0) { return Err(EngineError::InvalidData); }
        }
        let section = crate::pzx_embedded_section(pzx, 8).ok_or(EngineError::InvalidData)?;
        let mut wrapped = b"PZF\x01".to_vec();
        wrapped.extend_from_slice(&section);
        let frames = crate::animation_player::PzfResource::parse(&wrapped).map_err(|_| EngineError::InvalidData)?;
        let tops: Vec<i16> = (0..frames.frame_count()).map(|index| frames.frame(index).unwrap().pieces().iter()
            .map(|piece| piece.dy).min().unwrap_or(0)).collect();
        if self.mobs.iter().flatten().any(|mob| mob.action == 4)
            && self.mob_animations.contains_key(&sprite_id)
            && (self.mob_animations.get(&sprite_id) != Some(&resource)
                || self.mob_frame_tops.get(&sprite_id) != Some(&tops)) {
            return Err(EngineError::InvalidData);
        }
        self.mob_frame_tops.insert(sprite_id, tops);
        self.mob_animations.insert(sprite_id, resource);
        Ok(())
    }

    pub fn pending_combat_rewards(&self) -> (u32, u32, bool) {
        (self.kill_pending.experience(), self.kill_pending.gold(), self.kill_pending.feedback())
    }


    pub fn player_combat_stats(&self) -> Result<crate::combat::CombatStats, OrdinaryCombatSupport> {
        use crate::combat::{player_combat_stats, PlayerStatContext};
        if !self.fresh_normal_combat_eligible { return Err(OrdinaryCombatSupport::UnsupportedRestore); }
        let tables = self.ordinary_combat_tables.as_ref().ok_or(OrdinaryCombatSupport::MissingData)?;
        let resources = self.player_resources.as_ref().ok_or(OrdinaryCombatSupport::MissingData)?;
        let (_, up) = self.player_stat_tables.as_ref().ok_or(OrdinaryCombatSupport::MissingData)?;
        let items = self.player_inventory.as_ref().ok_or(OrdinaryCombatSupport::MissingData)?;
        let catalog = crate::inventory::ItemCatalog::new(self.item_table.as_ref().ok_or(OrdinaryCombatSupport::MissingData)?);
        player_combat_stats(resources.class as usize, resources.base_attributes, up, &tables.balance,
            &items.items, &items.equipment, &catalog, PlayerStatContext { skills_active: false,
                title_modifiers_active: false, equipment_set_active: false, special_hp_mode: false, hp_override: 0 })
            .map_err(|_| OrdinaryCombatSupport::UnsupportedContext)
    }

    pub fn initialize_fresh_normal_combat(&mut self) -> Result<(), OrdinaryCombatSupport> {
        if !self.fresh_normal_combat_eligible { return Err(OrdinaryCombatSupport::UnsupportedRestore); }
        if self.ordinary_combat_initialized { return Err(OrdinaryCombatSupport::UnsupportedContext); }
        if self.special_actor_designation.is_some() || self.screen != EngineScreen::Gameplay {
            return Err(OrdinaryCombatSupport::UnsupportedContext);
        }
        self.player_combat_stats()?;
        if self.ordinary_fairy_present.is_none() || self.combat_graphics_quality.is_none() { return Err(OrdinaryCombatSupport::MissingData); }
        if self.attack_data.as_ref().map(|data| data.class) != self.player_resources.as_ref().map(|data| data.class) {
            return Err(OrdinaryCombatSupport::MissingData);
        }
        let fairy = if self.ordinary_fairy_present == Some(true) {
            crate::fairy::FairyProgressionRules::from_balance(&self.ordinary_combat_tables.as_ref()
                .ok_or(OrdinaryCombatSupport::MissingData)?.balance).ok_or(OrdinaryCombatSupport::MissingData)?;
            Some(crate::fairy::FairyProgression::fresh(self.player_resources.as_ref().unwrap().class)
                .ok_or(OrdinaryCombatSupport::UnsupportedContext)?)
        } else { None };
        self.rebuild_ordinary_mobs()?;
        self.fairy_progression = fairy;
        self.ordinary_combat_support = OrdinaryCombatSupport::Ready;
        self.ordinary_combat_initialized = true;
        Ok(())
    }

    fn rebuild_ordinary_mobs(&mut self) -> Result<(), OrdinaryCombatSupport> {
        use crate::combat::{MobSpawnIdentity, MobStatContext, MobDeathLifecycle, CharacterCombatState, ordinary_mob_combat_stats};
        let tables = self.ordinary_combat_tables.as_ref().ok_or(OrdinaryCombatSupport::MissingData)?;
        let map_id = self.loaded_map_id().ok_or(OrdinaryCombatSupport::MissingData)?;
        let map_type = tables.maps.table().field_u8(usize::from(map_id), 1).ok_or(OrdinaryCombatSupport::MissingData)?;
        if map_type == 6 || map_id == 137 || self.special_actor_designation.is_some() {
            return Err(OrdinaryCombatSupport::UnsupportedContext);
        }
        let player_level = self.player_level.ok_or(OrdinaryCombatSupport::MissingData)?;
        let mut mobs = Vec::with_capacity(self.npcs.len());
        for (index, placement) in self.npcs.iter().enumerate() {
            let Some(actor) = placement.as_ref().filter(|actor| actor.category == 0) else { mobs.push(None); continue; };
            if !matches!(actor.table_id, 1 | 2 | 5) { return Err(OrdinaryCombatSupport::UnsupportedContext); }
            if !self.mob_animations.contains_key(&actor.sprite_id) { return Err(OrdinaryCombatSupport::MissingData); }
            let row = usize::from(actor.table_id);
            let variant = tables.chars.table().field_u8(row, 1).ok_or(OrdinaryCombatSupport::MissingData)?;
            let raw_ai = tables.chars.table().field_u8(row, 23).ok_or(OrdinaryCombatSupport::MissingData)?;
            let ai_type = if raw_ai == 15 { 2 } else { i32::from(raw_ai) };
            let object_type = if matches!(variant, 5 | 6) { 5 } else { 4 };
            let stats = ordinary_mob_combat_stats(&tables.chars, &tables.balance, row, 1, player_level,
                MobStatContext { selected_record_byte68: 0, training_map: false, object_type,
                    slave: false, special_object: false, ai_type, special_hp_mode: false, hp_override: 0 })
                .map_err(|_| OrdinaryCombatSupport::UnsupportedContext)?;
            let character = CharacterCombatState::new(object_type, stats.combat.total(20).unwrap(), stats.combat.total(21).unwrap());
            let spawn = MobSpawnIdentity { slot: index as u32 + 1, generation: self.map_actor_generation };
            mobs.push(Some(LiveMobCombat { update_enabled: actor.visible, spawn, row: actor.table_id, variant, ai_type, stats,
                character, death: MobDeathLifecycle::new(spawn, actor.table_id as i16), last_attacker: None,
                action: 0, frame: 0, frame_counter: 0, animation_complete: true, reaction_state: -1, reaction_height: i16::from(actor.height), trajectory: MobReactionTrajectory::default(),
                corpse_elapsed: 0, corpse_duration: 0, death_movement: None, last_attack_direction: 2, reserved_cell: None,
                basic_active: false, contact_armed: false, previous_contact_frame: 0, attack_direction: -1,
                basic_cooldown: 0, first_target: None, action_word: 0, walking: false, walk_direction: 0,
                walk_remaining: 0, walk_speed_tier: tables.chars.unknown_5(row).ok_or(OrdinaryCombatSupport::MissingData)?,
                walk_pattern_index: 0, turn_active: false,
                home_anchor: [(actor.position.x / 16.0) as u8, (actor.position.y / 16.0) as u8] }));
        }
        self.mobs = mobs;
        let map = self.map.as_ref().ok_or(OrdinaryCombatSupport::MissingData)?;
        self.combat_occupancy.resize(map.width() * map.height(), None);
        for (index, actor) in self.npcs.iter().enumerate() {
            let Some(actor) = actor.as_ref().filter(|actor| actor.visible) else { continue; };
            let size = if actor.category == 0 { tables.chars.table().field_u8(usize::from(actor.table_id), 4)
                .ok_or(OrdinaryCombatSupport::MissingData)? } else { 0 };
            write_combat_footprint(map, &mut self.combat_map_attributes, &mut self.combat_occupancy,
                [(actor.position.x / 16.0) as i32, (actor.position.y / 16.0) as i32],
                [(size + 1).min(3), if size <= 1 { 1 } else { 2 }], index as u32 + 1, true);
        }
        Ok(())
    }

    pub fn mob_combat_snapshot(&self, record: u32) -> Option<MobCombatSnapshot> {
        let mob = self.mobs.get(record.checked_sub(1)? as usize)?.as_ref()?;
        Some(MobCombatSnapshot { spawn: mob.spawn, row: mob.row, object_type: mob.character.object().object_type(),
            variant: mob.variant, ai_type: mob.ai_type, level: mob.stats.runtime_level,
            hp: mob.character.hp(), max_hp: mob.character.max_hp(), sp: mob.character.sp(), max_sp: mob.character.max_sp(),
            death_phase: mob.death.phase(), last_attacker: mob.last_attacker, action: mob.action,
            frame: mob.frame, animation_complete: mob.animation_complete, reaction_state: mob.reaction_state, reaction_height: mob.reaction_height,
            corpse_elapsed: mob.corpse_elapsed, corpse_duration: mob.corpse_duration,
            death_remaining: mob.death_movement.map_or(0, |movement| movement.remaining),
            death_moving: mob.death_movement.is_some(),
            basic_active: mob.basic_active, basic_cooldown: mob.basic_cooldown,
            attack_direction: mob.attack_direction,
            action_word: mob.action_word, walking: mob.walking,
            walk_direction: mob.walk_direction, walk_remaining: mob.walk_remaining })
    }

    pub fn mob_combat_stats(&self, record: u32) -> Option<&crate::combat::MobCombatStats> {
        Some(&self.mobs.get(record.checked_sub(1)? as usize)?.as_ref()?.stats)
    }

    pub fn pop_combat_event(&mut self) -> Option<EngineCombatEvent> { self.combat_events.pop_front() }

    pub fn set_player_cached_frame_height(&mut self, frame_top_byte: u8) {
        self.player_cached_frame_height = (frame_top_byte as i8).wrapping_neg();
    }

    fn flush_ordinary_kill_rewards(&mut self) -> Result<(), OrdinaryCombatSupport> {
        use crate::combat::{PlayerKillFlushGate, pending_kill_experience};
        if self.ordinary_combat_support != OrdinaryCombatSupport::Ready { return Ok(()); }
        if self.pending_combat_rewards() == (0, 0, false) { return Ok(()); }
        let resources = self.player_resources.as_ref().ok_or(OrdinaryCombatSupport::MissingData)?;
        let gate = PlayerKillFlushGate { ordinary_type_zero: true, action: u32::from(self.attack_state.action),
            animation_complete: self.attack_state.animation_flags & 4 != 0, alive: resources.character.is_alive() };
        if !gate.animation_complete || gate.action == 5 { return Ok(()); }
        let balance = &self.ordinary_combat_tables.as_ref().ok_or(OrdinaryCombatSupport::MissingData)?.balance;
        let experience = if gate.alive && self.player_level != Some(99) {
            pending_kill_experience(self.kill_pending.experience(), 0, balance).ok_or(OrdinaryCombatSupport::MissingData)?
        } else { 0 };
        let gold = if gate.alive { self.kill_pending.gold() } else { 0 };
        if !self.add_scalar_rewards(experience, gold) { return Err(OrdinaryCombatSupport::UnsupportedContext); }
        let result = self.kill_pending.flush(gate).ok_or(OrdinaryCombatSupport::UnsupportedContext)?;
        if result.feedback || experience != 0 || gold != 0 {
            self.combat_events.push_back(EngineCombatEvent::RewardsApplied { experience, gold, feedback: result.feedback });
        }
        Ok(())
    }

    pub fn set_combat_viewport(&mut self, origin: WorldPoint, width: i32, height: i32) -> bool {
        if !origin.x.is_finite() || !origin.y.is_finite() { return false; }
        self.combat_viewport = Some([origin.x as i32 as i16, origin.y as i32 as i16, width as i16, height as i16]);
        true
    }

    fn ordinary_death_plan(&self, index: usize) -> Result<(u8, OrdinaryReactionMovement), OrdinaryCombatSupport> {
        self.ordinary_reaction_plan(index, 4)
    }

    fn ordinary_reaction_plan(&self, index: usize, reaction: usize) -> Result<(u8, OrdinaryReactionMovement), OrdinaryCombatSupport> {
        let actor = self.npcs[index].as_ref().ok_or(OrdinaryCombatSupport::UnsupportedContext)?;
        let mob = self.mobs[index].as_ref().ok_or(OrdinaryCombatSupport::UnsupportedContext)?;
        let (_, width, height, _) = self.ordinary_actor_geometry(index as u32 + 1)?;
        if actor.runtime_layer != 1 || actor.height != 0 || mob.last_attack_direction > 3 {
            return Err(OrdinaryCombatSupport::UnsupportedContext);
        }
        if let Some(movement) = mob.death_movement {
            if reaction != 4 || mob.reaction_state <= 0 || movement.direction != mob.last_attack_direction {
                return Err(OrdinaryCombatSupport::UnsupportedContext);
            }
            return Ok((actor.direction, movement));
        }
        let map = self.map.as_ref().ok_or(OrdinaryCombatSupport::MissingData)?;
        let x = (actor.position.x / 16.0) as i32;
        let y = (actor.position.y / 16.0) as i32;
        let (axis, size, world) = if matches!(mob.last_attack_direction, 1 | 3) {
            (x, width, actor.position.x)
        } else { (y, height, actor.position.y) };
        if world.fract() != 0.0 { return Err(OrdinaryCombatSupport::UnsupportedContext); }
        let aligned = (axis * 16 + if size & 1 != 0 { 8 } else { 15 }) as i16;
        let travel = *[0, 7, 16, 48, 32].get(reaction).ok_or(OrdinaryCombatSupport::UnsupportedContext)?;
        let speed = [0, 7, 8, 10, 8][reaction];
        let requested = travel - (i32::from(aligned) - i32::from(world as i32 as i16)).abs();
        if requested < 0 { return Err(OrdinaryCombatSupport::UnsupportedContext); }
        let rounded = (requested + 15) & !15;
        let dx = ordinary_facing_gap(x, (self.player_x / 16.0) as i32, i32::from(width), 1, map.width() as i32);
        let dy = ordinary_facing_gap(y, (self.player_y / 16.0) as i32, i32::from(height), 1, map.height() as i32);
        let facing = if dx.abs() == dy.abs() { if actor.direction < 4 { actor.direction } else { 2 } }
            else if dx.abs() > dy.abs() { if dx > 0 { 3 } else { 1 } }
            else if dy > 0 { 0 } else { 2 };
        let (step_x, step_y) = match mob.last_attack_direction { 0 => (0, -1), 1 => (1, 0), 2 => (0, 1), _ => (-1, 0) };
        let left = x - ((i32::from(width) - 1) >> 1);
        let top = y - ((i32::from(height) - 1) >> 1);
        let (edge_x, edge_y, edge_width, edge_height) = match mob.last_attack_direction {
            0 => (left, top, width, 1),
            1 => (x + i32::from(width >> 1), top, 1, height),
            2 => (left, y + i32::from(height >> 1), width, 1),
            _ => (left, top, 1, height),
        };
        let occupant = |cx: i32, cy: i32| {
            if cx < 0 || cy < 0 || cx >= map.width() as i32 || cy >= map.height() as i32 { return None; }
            self.combat_occupancy.get(cy as usize * map.width() + cx as usize).copied().flatten()
        };
        let mut permitted = 0;
        'strips: for distance in 1..=rounded / 16 {
            let cells: Vec<_> = (0..edge_height).flat_map(|row| (0..edge_width).map(move |column|
                (edge_x + i32::from(column) + step_x * distance, edge_y + i32::from(row) + step_y * distance))).collect();
            let first = cells.iter().find_map(|&(cx, cy)| occupant(cx, cy));
            for (cx, cy) in cells {
                if cx < 0 || cy < 0 || cx >= map.width() as i32 || cy >= map.height() as i32 { break 'strips; }
                let attribute = self.combat_map_attributes[cy as usize * map.width() + cx as usize];
                if attribute & 0x19 == 0x10 || attribute & 0x25 == 4 { break 'strips; }
                if attribute & 0xc0 != 0 {
                    let viewport = self.combat_viewport.ok_or(OrdinaryCombatSupport::UnsupportedContext)?;
                    let px = (actor.position.x as i32 as u16).wrapping_add((step_x * distance) as u16) as i16;
                    let py = (actor.position.y as i32 as u16).wrapping_add((step_y * distance) as u16) as i16;
                    if !ordinary_viewport_contains(viewport, px, py) { break 'strips; }
                    if let Some(other) = first {
                        if other != index as u32 + 1 {
                            let layer = if other == 0 { self.player_runtime_layer } else {
                                self.actor(other).ok_or(OrdinaryCombatSupport::UnsupportedContext)?.runtime_layer
                            };
                            if layer == actor.runtime_layer { break 'strips; }
                        }
                    }
                }
                if attribute & 1 != 0 { break 'strips; }
            }
            permitted += 16;
        }
        let remaining = (permitted - (rounded - requested)).max(0) as u8;
        Ok((facing, OrdinaryReactionMovement { direction: mob.last_attack_direction, remaining, slowdown: 0, speed, origin: [x, y], reservation_cells: (permitted / 16) as u8 }))
    }

    fn mob_acquisition_range_cells(&self) -> i32 {
        let (width, height) = self.combat_viewport.map_or((480i32, 320i32), |v| (i32::from(v[2]), i32::from(v[3])));
        (width >> 4).max(height >> 4)
    }

    fn player_cell_safe_zone(&self) -> bool {
        let attribute = self.map.as_ref()
            .and_then(|map| map.cell(0, (self.player_x / 16.0) as usize, (self.player_y / 16.0) as usize))
            .map_or(1, |cell| cell.attribute());
        attribute & 0x10 != 0 && attribute & 9 == 0
    }

    fn facing_between(&self, from: [i32; 2], from_size: [u8; 2], to: [i32; 2], to_size: [u8; 2]) -> i32 {
        let (map_width, map_height) = self.map_world_size_cells();
        let dx = ordinary_facing_gap(from[0], to[0], i32::from(from_size[0]), i32::from(to_size[0]), map_width);
        let dy = ordinary_facing_gap(from[1], to[1], i32::from(from_size[1]), i32::from(to_size[1]), map_height);
        if dx.abs() == dy.abs() { -1 }
        else if dx.abs() > dy.abs() { if dx > 0 { 3 } else { 1 } }
        else if dy > 0 { 0 } else { 2 }
    }

    fn map_world_size_cells(&self) -> (i32, i32) {
        let (width, height) = self.map_world_size();
        ((width / 16) as i32, (height / 16) as i32)
    }

    fn mob_footprint(&self, index: usize) -> Result<([i32; 2], [u8; 2], u8), OrdinaryCombatSupport> {
        let tables = self.ordinary_combat_tables.as_ref().ok_or(OrdinaryCombatSupport::MissingData)?;
        let actor = self.actor(index as u32 + 1).ok_or(OrdinaryCombatSupport::UnsupportedContext)?;
        let size = tables.chars.table().field_u8(usize::from(actor.table_id), 4).ok_or(OrdinaryCombatSupport::MissingData)?;
        let footprint = [(size + 1).min(3), if size <= 1 { 1 } else { 2 }];
        Ok(([(actor.position.x / 16.0) as i32, (actor.position.y / 16.0) as i32], footprint, actor.runtime_layer))
    }

    fn attack_target_actor(&self, record: u32) -> Option<crate::map_navigation::AttackCellOccupant<u32>> {
        self.ordinary_actor_geometry(record).ok()?;
        if record == 0 {
            let resources = self.player_resources.as_ref()?;
            return Some(crate::map_navigation::AttackCellOccupant { id: 0, runtime_layer: self.player_runtime_layer,
                alive: resources.character.is_alive(),
                eligible: resources.character.is_alive() && !self.player_cell_safe_zone()
                    && !resources.character.status_active(0x1b) && !resources.character.status_active(0x1c) });
        }
        let actor = self.actor(record)?;
        let mob = self.mobs.get(record as usize - 1)?.as_ref()?;
        Some(crate::map_navigation::AttackCellOccupant { id: record, runtime_layer: actor.runtime_layer,
            alive: mob.character.is_alive(), eligible: false })
    }

    fn mob_collect_targets(&mut self, index: usize, shape: i32, direction: i32) -> Result<Vec<u32>, OrdinaryCombatSupport> {
        use crate::map_navigation::{attack_shape_cells, collect_attack_targets, CellCoordinate};
        let map = self.map.as_ref().ok_or(OrdinaryCombatSupport::MissingData)?;
        let (first_target, last_attacker_present) = {
            let mob = self.mobs[index].as_ref().ok_or(OrdinaryCombatSupport::UnsupportedContext)?;
            if mob.stats.combat.total(26) != Some(0) { return Err(OrdinaryCombatSupport::UnsupportedContext); }
            (mob.first_target, mob.last_attacker.is_some())
        };
        let (cell, footprint, layer) = self.mob_footprint(index)?;
        let cells = attack_shape_cells(CellCoordinate { x: cell[0] as usize, y: cell[1] as usize },
            footprint[0] as u8, footprint[1] as u8, direction as u8, shape, map.width(), map.height())
            .ok_or(OrdinaryCombatSupport::UnsupportedContext)?;
        let remembered: Vec<u32> = first_target.into_iter().collect();
        let last_attacker = last_attacker_present.then_some(0u32);
        let scan = collect_attack_targets(&cells, layer, 1, &remembered, last_attacker, |cell| {
            let record = self.combat_occupancy.get(cell.y * map.width() + cell.x).copied().flatten()?;
            self.attack_target_actor(record)
        }).map_err(|_| OrdinaryCombatSupport::UnsupportedContext)?;
        let targets: Vec<u32> = scan.candidates.into_iter().take(scan.returned_count).collect();
        if let Some(mob) = self.mobs[index].as_mut() { mob.first_target = targets.first().copied(); }
        Ok(targets)
    }

    fn mob_resolve_attack_facing(&mut self, index: usize, shape: i32) -> Result<(i32, usize), OrdinaryCombatSupport> {
        let (preferred, current_facing) = {
            let mob = self.mobs[index].as_ref().ok_or(OrdinaryCombatSupport::UnsupportedContext)?;
            let actor = self.actor(index as u32 + 1).ok_or(OrdinaryCombatSupport::UnsupportedContext)?;
            (mob.first_target.or(mob.last_attacker.map(|_| 0u32)), i32::from(actor.direction))
        };
        let mut dir: i32 = -1;
        let mut count = 0usize;
        if let Some(target) = preferred {
            if self.attack_target_actor(target).is_some_and(|occupant| occupant.alive) {
                let face = self.mob_facing_toward_target(index, target)?;
                if face != -1 {
                    dir = face;
                    count = self.mob_collect_targets(index, shape, face)?.len();
                }
            }
        }
        if count == 0 && dir == -1 {
            dir = current_facing;
            if dir != -1 { count = self.mob_collect_targets(index, shape, dir)?.len(); }
        }
        if count == 0 {
            let mob = self.mobs[index].as_mut().ok_or(OrdinaryCombatSupport::UnsupportedContext)?;
            if mob.last_attacker.is_some() { mob.last_attacker = None; mob.first_target = None; }
            for candidate in 0..4i32 {
                count = self.mob_collect_targets(index, shape, candidate)?.len();
                if count > 0 { return Ok((candidate, count)); }
            }
            return Ok((-1, 0));
        }
        Ok((dir, count))
    }

    fn mob_facing_toward_target(&self, index: usize, target: u32) -> Result<i32, OrdinaryCombatSupport> {
        let (from, from_size, _) = self.mob_footprint(index)?;
        let (to, to_size) = if target == 0 {
            ([(self.player_x / 16.0) as i32, (self.player_y / 16.0) as i32], [1, 1])
        } else {
            let (cell, size, _) = self.mob_footprint(target as usize - 1)?;
            (cell, size)
        };
        Ok(self.facing_between(from, from_size, to, to_size))
    }

    fn mob_launch_basic_attack(&mut self, index: usize, direction: i32) -> Result<bool, OrdinaryCombatSupport> {
        let tables = self.ordinary_combat_tables.as_ref().ok_or(OrdinaryCombatSupport::MissingData)?;
        let mob = self.mobs[index].as_ref().ok_or(OrdinaryCombatSupport::UnsupportedContext)?;
        if mob.basic_active || !mob.character.is_alive() || mob.character.is_do_not_attack_status()
            || mob.death_movement.is_some() || mob.reaction_state > 0 {
            return Ok(false);
        }
        if mob.action == 3 || mob.action == 4
            || (mob.action > 1 && !mob.animation_complete && !mob.character.status_active(0x2a)) {
            return Ok(false);
        }
        if mob.basic_cooldown != 0 { return Ok(true); }
        let row = usize::from(mob.row);
        if mob.character.status_active(0x29) { return Err(OrdinaryCombatSupport::UnsupportedContext); }
        let cooldown = i32::from(tables.chars.unknown_20(row).ok_or(OrdinaryCombatSupport::MissingData)?);
        let sprite_id = self.actor(index as u32 + 1).ok_or(OrdinaryCombatSupport::UnsupportedContext)?.sprite_id;
        let frame_count = self.mob_animations.get(&sprite_id)
            .and_then(|resource| resource.action(2 * 4 + direction.max(0) as usize))
            .map(|action| action.entry_count())
            .ok_or(OrdinaryCombatSupport::MissingData)?;
        if frame_count == 0 { return Err(OrdinaryCombatSupport::MissingData); }
        let spawn = mob.spawn;
        let mob = self.mobs[index].as_mut().unwrap();
        mob.basic_cooldown = cooldown;
        mob.action = 2;
        mob.frame = 0;
        mob.frame_counter = 0;
        mob.animation_complete = false;
        mob.basic_active = true;
        mob.contact_armed = true;
        mob.previous_contact_frame = 0;
        mob.attack_direction = direction;
        let actor = self.npcs[index].as_mut().ok_or(OrdinaryCombatSupport::UnsupportedContext)?;
        actor.direction = direction as u8;
        self.combat_events.push_back(EngineCombatEvent::MobAttackStarted { spawn, direction: direction as u8 });
        Ok(true)
    }

    fn mob_basic_decision(&mut self, index: usize) -> Result<bool, OrdinaryCombatSupport> {
        let tables = self.ordinary_combat_tables.as_ref().ok_or(OrdinaryCombatSupport::MissingData)?;
        let (row, ai, last_attacker, first_target, alive, passive_blocks, status29) = {
            let mob = self.mobs[index].as_ref().ok_or(OrdinaryCombatSupport::UnsupportedContext)?;
            (usize::from(mob.row), mob.ai_type, mob.last_attacker.is_some(), mob.first_target.is_some(),
                mob.character.is_alive(), false, mob.character.status_active(0x2b))
        };
        if status29 { return Err(OrdinaryCombatSupport::UnsupportedContext); }
        let mut range = i32::from(tables.chars.unknown_21(row).ok_or(OrdinaryCombatSupport::MissingData)?);
        if range > 0 && last_attacker { range += 4; }
        if range <= 0 { return Ok(false); }
        if ai == 0 && !last_attacker && !first_target { return Ok(false); }
        if !alive || passive_blocks { return Ok(false); }
        let shape = i32::from(tables.chars.unknown_10(row).ok_or(OrdinaryCombatSupport::MissingData)? as i16);
        if shape == -1 { return Ok(false); }
        let (direction, count) = self.mob_resolve_attack_facing(index, shape)?;
        if ai != 3 && count == 0 { return Ok(false); }
        self.mob_launch_basic_attack(index, direction)
    }

    fn mob_skill_slots_present(&self, index: usize) -> Result<bool, OrdinaryCombatSupport> {
        let tables = self.ordinary_combat_tables.as_ref().ok_or(OrdinaryCombatSupport::MissingData)?;
        let row = usize::from(self.mobs[index].as_ref().ok_or(OrdinaryCombatSupport::UnsupportedContext)?.row);
        let slots: Option<Vec<u8>> = (15..=17).map(|column| tables.chars.table().field_u8(row, column)).collect();
        let slots = slots.ok_or(OrdinaryCombatSupport::MissingData)?;
        if slots.iter().any(|slot| *slot != 255) { return Err(OrdinaryCombatSupport::UnsupportedContext); }
        Ok(false)
    }

    fn mob_step_cell_clear(&self, index: usize, cell: [i32; 2], layer: u8, footprint: [u8; 2],
        direction: usize, distance: i32) -> Result<bool, OrdinaryCombatSupport> {
        use crate::map_navigation::MapCell;
        let map = self.map.as_ref().ok_or(OrdinaryCombatSupport::MissingData)?;
        let (dx, dy) = cardinal_delta(direction);
        let width = i32::from(footprint[0]);
        let height = i32::from(footprint[1]);
        let left = cell[0] - ((width - 1) >> 1) + dx * distance;
        let top = cell[1] - ((height - 1) >> 1) + dy * distance;
        for y in top..top + height {
            for x in left..left + width {
                if x < 0 || y < 0 || x >= map.width() as i32 || y >= map.height() as i32 { return Ok(false); }
                let Some(cell) = map.cell(0, x as usize, y as usize) else { return Ok(false) };
                if !terrain_admits_walk(cell.attribute()) { return Ok(false); }
                if let Some(record) = self.combat_occupancy.get(y as usize * map.width() + x as usize).copied().flatten() {
                    if record != index as u32 + 1 {
                        let other_layer = if record == 0 { self.player_runtime_layer }
                            else { self.actor(record).map_or(layer, |actor| actor.runtime_layer) };
                        if other_layer == layer { return Ok(false); }
                    }
                }
            }
        }
        Ok(true)
    }

    fn mob_bfs_direction(&self, index: usize, target: [i32; 2]) -> Result<i32, OrdinaryCombatSupport> {
        use crate::map_navigation::MapCell;
        let map = self.map.as_ref().ok_or(OrdinaryCombatSupport::MissingData)?;
        let (cell, _, layer) = self.mob_footprint(index)?;
        let mut grid = vec![100u8; map.width() * map.height()];
        let mut admit = |x: i32, y: i32, grid: &mut [u8]| -> bool {
            if x <= 0 || y <= 0 || x >= map.width() as i32 || y >= map.height() as i32 { return false; }
            let slot = y as usize * map.width() + x as usize;
            if grid[slot] != 100 { return false; }
            let Some(cell) = map.cell(0, x as usize, y as usize) else { return false };
            if !terrain_admits_walk(cell.attribute()) { return false; }
            match self.combat_occupancy.get(slot).copied().flatten() {
                Some(record) if record != index as u32 + 1 => {
                    let other_layer = if record == 0 { self.player_runtime_layer }
                        else { self.actor(record).map_or(layer, |actor| actor.runtime_layer) };
                    other_layer != layer
                }
                _ => true,
            }
        };
        if target[0] < 0 || target[1] < 0 || target[0] >= map.width() as i32 || target[1] >= map.height() as i32 {
            return Ok(-1);
        }
        grid[target[1] as usize * map.width() + target[0] as usize] = 0;
        let mut frontier = vec![target];
        for _depth in 1..=8i32 {
            let mut next = Vec::new();
            for node in &frontier {
                for direction in 0..4usize {
                    let (dx, dy) = cardinal_delta(direction);
                    let (x, y) = (node[0] + dx, node[1] + dy);
                    if admit(x, y, &mut grid) {
                        grid[y as usize * map.width() + x as usize] = _depth as u8;
                        next.push([x, y]);
                    }
                }
            }
            if next.is_empty() { break; }
            frontier = next;
        }
        let my_value = if cell[0] < 0 || cell[1] < 0
            || cell[0] >= map.width() as i32 || cell[1] >= map.height() as i32 { 100 }
            else { grid[cell[1] as usize * map.width() + cell[0] as usize] };
        let mut best = -1i32;
        let mut best_value = my_value;
        for direction in 0..4usize {
            let (dx, dy) = cardinal_delta(direction);
            let (x, y) = (cell[0] + dx, cell[1] + dy);
            if x < 0 || y < 0 || x >= map.width() as i32 || y >= map.height() as i32 { continue; }
            let value = grid[y as usize * map.width() + x as usize];
            if value < best_value { best_value = value; best = direction as i32; }
        }
        Ok(best)
    }

    fn mob_movement_decision(&mut self, index: usize) -> Result<bool, OrdinaryCombatSupport> {
        let tables = self.ordinary_combat_tables.as_ref().ok_or(OrdinaryCombatSupport::MissingData)?;
        let mob = self.mobs[index].as_ref().ok_or(OrdinaryCombatSupport::UnsupportedContext)?;
        if !mob.character.is_alive() { return Ok(false); }
        let row = usize::from(mob.row);
        let fixed = matches!(mob.ai_type, 7 | 4 | 3)
            || tables.chars.unknown_22(row).ok_or(OrdinaryCombatSupport::MissingData)? == 0;
        if fixed || mob.character.status_active(0x2b) { return Err(OrdinaryCombatSupport::UnsupportedContext); }
        drop(mob);
        let (has_target, range, ai) = {
            let mob = self.mobs[index].as_ref().unwrap();
            let range = i32::from(tables.chars.unknown_21(row).ok_or(OrdinaryCombatSupport::MissingData)?)
                + if mob.last_attacker.is_some() { 4 } else { 0 };
            (mob.first_target.is_some() || mob.last_attacker.is_some(), range, mob.ai_type)
        };
        if !has_target || range <= 0 {
            if let Some(mob) = self.mobs[index].as_mut() { mob.action_word = 1; }
            return Ok(false);
        }
        let (cell, footprint, layer) = self.mob_footprint(index)?;
        let mut clearance = [false; 4];
        for direction in 0..4usize {
            clearance[direction] = self.mob_step_cell_clear(index, cell, layer, footprint, direction, 1)?;
        }
        let clear_count = clearance.iter().filter(|clear| **clear).count();
        if clear_count == 0 {
            if let Some(mob) = self.mobs[index].as_mut() { mob.action_word = 1; }
            return Ok(false);
        }
        let opposite = (i32::from(self.actor(index as u32 + 1).ok_or(OrdinaryCombatSupport::UnsupportedContext)?.direction) + 2) & 3;
        let player_cell = [(self.player_x / 16.0) as i32, (self.player_y / 16.0) as i32];
        let direction = self.mob_bfs_direction(index, player_cell)?;
        let probability = if has_target { 100 } else if ai == 0 { 0 } else if direction != -1 { 80 } else { 40 };
        if self.gameplay_rng.roll(100) + 1 > probability {
            if let Some(mob) = self.mobs[index].as_mut() { mob.action_word = 1; }
            return Ok(false);
        }
        if direction == -1 {
            if let Some(mob) = self.mobs[index].as_mut() { mob.action_word = 1; }
            return Ok(false);
        }
        if !clearance[direction as usize] || direction == opposite { return Ok(false); }
        let direction = direction as u8;
        let allowed = if self.mob_step_cell_clear(index, cell, layer, footprint, direction as usize, 1)? { 16 } else { 0 };
        self.mob_walk_startup(index, direction, allowed)?;
        Ok(true)
    }

    fn mob_walk_startup(&mut self, index: usize, direction: u8, allowed: u8) -> Result<(), OrdinaryCombatSupport> {
        let Some(mob) = self.mobs[index].as_mut() else { return Err(OrdinaryCombatSupport::UnsupportedContext); };
        if !mob.character.is_alive() || mob.reaction_state > 0 { return Ok(()); }
        mob.action = 1;
        mob.frame = 0;
        mob.frame_counter = 0;
        mob.animation_complete = false;
        mob.walking = true;
        mob.walk_direction = direction;
        mob.walk_remaining = allowed;
        mob.walk_pattern_index = 0;
        mob.turn_active = false;
        mob.action_word = 2;
        drop(mob);
        let actor = self.npcs[index].as_mut().ok_or(OrdinaryCombatSupport::UnsupportedContext)?;
        actor.direction = direction;
        if allowed > 0 { self.mob_displace_step(index)?; }
        Ok(())
    }

    fn mob_displace_step(&mut self, index: usize) -> Result<(), OrdinaryCombatSupport> {
        let Some(mob) = self.mobs[index].as_ref() else { return Err(OrdinaryCombatSupport::UnsupportedContext); };
        let remaining = mob.walk_remaining;
        if remaining == 0 { return Ok(()); }
        let pattern = mob_walk_pattern(mob.walk_speed_tier);
        let mut step = i32::from(pattern[usize::from(mob.walk_pattern_index) % pattern.len()]);
        if step > 0 && i32::from(remaining) < step { step = i32::from(remaining); }
        let step = step.min(16).min(i32::from(remaining));
        drop(mob);
        let actor = self.npcs[index].as_mut().ok_or(OrdinaryCombatSupport::UnsupportedContext)?;
        let (dx, dy) = cardinal_delta(usize::from(actor.direction));
        actor.position.x += dx as f32 * step as f32;
        actor.position.y += dy as f32 * step as f32;
        let Some(mob) = self.mobs[index].as_mut() else { return Err(OrdinaryCombatSupport::UnsupportedContext); };
        mob.walk_remaining -= step as u8;
        mob.walk_pattern_index = mob.walk_pattern_index.wrapping_add(1);
        Ok(())
    }

    fn advance_mob_walk(&mut self, index: usize) -> Result<(), OrdinaryCombatSupport> {
        let Some(mob) = self.mobs[index].as_ref() else { return Err(OrdinaryCombatSupport::UnsupportedContext); };
        if !mob.walking { return Ok(()); }
        let remaining = mob.walk_remaining;
        drop(mob);
        if remaining > 0 {
            self.mob_displace_step(index)?;
        }
        if remaining == 0 {
            let Some(mob) = self.mobs[index].as_mut() else { return Err(OrdinaryCombatSupport::UnsupportedContext); };
            if mob.reaction_state > 0 { return Ok(()); }
            mob.reset_movement();
            mob.action = 0;
            mob.action_word = 0;
            drop(mob);
            let (cell, footprint, _) = self.mob_footprint(index)?;
            let actor = self.npcs[index].as_mut().ok_or(OrdinaryCombatSupport::UnsupportedContext)?;
            let arrangement_x = if footprint[0] & 1 != 0 { 8.0 } else { 15.0 };
            let arrangement_y = if footprint[1] & 1 != 0 { 8.0 } else { 15.0 };
            actor.position.x = (cell[0] * 16) as f32 + arrangement_x;
            actor.position.y = (cell[1] * 16) as f32 + arrangement_y;
        }
        Ok(())
    }

    fn mob_wander_tail(&mut self, index: usize) -> Result<(), OrdinaryCombatSupport> {
        let tables = self.ordinary_combat_tables.as_ref().ok_or(OrdinaryCombatSupport::MissingData)?;
        let mob = self.mobs[index].as_ref().ok_or(OrdinaryCombatSupport::UnsupportedContext)?;
        if !mob.character.is_alive() || !matches!(mob.action_word, 1 | 5) { return Ok(()); }
        let row = usize::from(mob.row);
        let fixed = matches!(mob.ai_type, 7 | 4 | 3)
            || tables.chars.unknown_22(row).ok_or(OrdinaryCombatSupport::MissingData)? == 0;
        if fixed || mob.character.status_active(0x2b) { return Err(OrdinaryCombatSupport::UnsupportedContext); }
        let mobility = i32::from(tables.chars.unknown_22(row).ok_or(OrdinaryCombatSupport::MissingData)?);
        drop(mob);
        let (cell, footprint, layer) = self.mob_footprint(index)?;
        let mut clearance = [false; 4];
        for direction in 0..4usize {
            clearance[direction] = self.mob_step_cell_clear(index, cell, layer, footprint, direction, 1)?;
        }
        if clearance.iter().all(|clear| !clear) { return Ok(()); }
        let anchor = self.mobs[index].as_ref().ok_or(OrdinaryCombatSupport::UnsupportedContext)?.home_anchor;
        let (dx, dy) = (i32::from(anchor[0]) - cell[0], i32::from(anchor[1]) - cell[1]);
        let home_direction = if dx.abs().max(dy.abs()) <= mobility && (dx != 0 || dy != 0) {
            Some(if dy.abs() > dx.abs() { if dy > 0 { 2 } else { 0 } }
                else if dx.abs() > dy.abs() { if dx > 0 { 1 } else { 3 } }
                else { -1 })
        } else { None };
        if let Some(home_direction) = home_direction {
            if home_direction >= 0 && clearance[home_direction as usize] {
                let mob = self.mobs[index].as_mut().ok_or(OrdinaryCombatSupport::UnsupportedContext)?;
                mob.last_attacker = None;
                mob.first_target = None;
                mob.action_word = 3;
            }
        }
        if self.gameplay_rng.roll(100) + 1 > 20 { return Ok(()); }
        let opposite = if clearance.iter().filter(|&&clear| clear).count() == 1 { -1 } else {
            (i32::from(self.actor(index as u32 + 1).ok_or(OrdinaryCombatSupport::UnsupportedContext)?.direction) + 2) & 3
        };
        loop {
            let direction = self.gameplay_rng.roll(4);
            if clearance[direction as usize] && direction as i32 != opposite {
                let allowed = self.mob_step_cell_clear(index, cell, layer, footprint, direction as usize, 1)?;
                self.mob_walk_startup(index, direction as u8, if allowed { 16 } else { 0 })?;
                break;
            }
        }
        Ok(())
    }

    fn mob_acquisition_and_aggro(&mut self, index: usize) -> Result<bool, OrdinaryCombatSupport> {
        let player_alive = self.player_resources.as_ref().is_some_and(|resources| resources.character.is_alive());
        let player_blocks = self.player_resources.as_ref()
            .is_some_and(|resources| resources.character.status_active(0x1b) || resources.character.status_active(0x1c));
        let mut acquired = self.mobs[index].as_ref().is_some_and(|mob| mob.last_attacker.is_some()) && player_alive;
        if !acquired {
            let player = self.attack_target_actor(0).ok_or(OrdinaryCombatSupport::UnsupportedContext)?;
            let (cell, _, layer) = self.mob_footprint(index)?;
            let player_cell = [(self.player_x / 16.0) as i32, (self.player_y / 16.0) as i32];
            let distance = (player_cell[0] - cell[0]).abs() + (player_cell[1] - cell[1]).abs();
            let cap = self.mob_acquisition_range_cells();
            acquired = player.alive && player.eligible && player.runtime_layer == layer
                && distance > 0 && cap > distance;
        }
        if !acquired { return Ok(false); }
        if let Some(mob) = self.mobs[index].as_mut() { mob.first_target = Some(0); }
        let ai = self.mobs[index].as_ref().map_or(0, |mob| mob.ai_type);
        if ai != 14 {
            let _roll = self.gameplay_rng.roll(100);
        }
        Ok(player_blocks)
    }

    fn mob_contact_transaction(&mut self, index: usize) -> Result<u8, OrdinaryCombatSupport> {
        use crate::combat::*;
        let tables = self.ordinary_combat_tables.as_ref().ok_or(OrdinaryCombatSupport::MissingData)?;
        let mob_stats = self.mobs[index].as_ref().ok_or(OrdinaryCombatSupport::UnsupportedContext)?.stats.clone();
        let row = usize::from(mob_stats.resolved_row);
        let element = tables.chars.unknown_9(row).ok_or(OrdinaryCombatSupport::MissingData)?;
        if element < 4 { return Err(OrdinaryCombatSupport::UnsupportedContext); }
        let balance = &tables.balance;
        let player_stats = self.player_combat_stats()?;
        if (9..13).any(|stat| player_stats.total(stat) != Some(0))
            || (25..38).any(|stat| player_stats.stats[stat].base != 0 || player_stats.stats[stat].banks != [0; 4]) {
            return Err(OrdinaryCombatSupport::UnsupportedContext);
        }
        let player_level = self.player_level.ok_or(OrdinaryCombatSupport::MissingData)?;
        let shape = i32::from(tables.chars.unknown_10(row).ok_or(OrdinaryCombatSupport::MissingData)? as i16);
        let receive_percent = i32::from(balance.field_u16(0x15e, 0).ok_or(OrdinaryCombatSupport::MissingData)?);
        let reflect_chance = i32::from(balance.field_u16(0x33, 0).ok_or(OrdinaryCombatSupport::MissingData)?);
        let leech_chance = i32::from(balance.field_u16(0x31, 0).ok_or(OrdinaryCombatSupport::MissingData)?);
        let add_percent = mob_critical_add_percent(balance).ok_or(OrdinaryCombatSupport::MissingData)?;
        let attack_roll = BasicAttackRoll::mob(mob_stats.combat.total(4).unwrap(), balance)
            .ok_or(OrdinaryCombatSupport::MissingData)?;
        let direction = i32::from(self.actor(index as u32 + 1).ok_or(OrdinaryCombatSupport::UnsupportedContext)?.direction);
        let targets = self.mob_collect_targets(index, shape, direction)?;
        let mut mode = 0u8;
        for target in targets {
            if target != 0 { return Err(OrdinaryCombatSupport::UnsupportedContext); }
            let attacker_alive = self.mobs[index].as_ref().is_some_and(|mob| mob.character.is_alive());
            let resources = self.player_resources.as_ref().ok_or(OrdinaryCombatSupport::MissingData)?;
            if !resources.character.is_alive() { break; }
            let safe_zone = self.player_cell_safe_zone();
            let input = OutgoingDamageInput {
                eligibility: OrdinaryTargetContext { attacker_alive, attacker_group: 2,
                    target: Some(OrdinaryTarget { alive: resources.character.is_alive(), object_type: 0, group: 1,
                        flags_1c0: 0, row: 0, byte56: 0,
                        status1b: resources.character.status_active(0x1b), status1c: resources.character.status_active(0x1c),
                        safe_zone, is_attacker: false }),
                    target_mode: 1, game_ui_mode_1130: 0 },
                basic: BasicDamageInput { root_attacker_hit: mob_stats.combat.total(6).unwrap(),
                    root_attacker_level: mob_stats.runtime_level, target_evasion: player_stats.total(7).unwrap(),
                    target_level: player_level,
                    attack_roll,
                    scale_percent: 100, target_defense: player_stats.total(5).unwrap(),
                    attacker_byte_17b_is_zero: true, status11: None,
                    current_sp: mob_stats.combat.total(21).unwrap_or(0), max_sp: mob_stats.combat.total(21).unwrap_or(0),
                    status19: None },
                element: OutgoingElementContext::None,
                critical: CriticalDamageInput { forced: false, attacker_critical: mob_stats.combat.total(8).unwrap(),
                    target_critical_resistance: player_stats.total(24).unwrap(), final_combo: false, final_combo_floor: 0,
                    add_percent, stat18: mob_stats.combat.stats[18] },
                stat17: mob_stats.combat.stats[17],
            };
            let Some(outgoing) = ordinary_outgoing_damage(input, &mut self.gameplay_rng)
                .map_err(|_| OrdinaryCombatSupport::UnsupportedContext)? else { continue; };
            let attacker_spawn = self.mobs[index].as_ref().unwrap().spawn;
            let status21 = resources.character.status_active(0x21);
            let action = u32::from(self.attack_state.action);
            let gate = PlayerReceiveGate { invulnerable: false, globally_blocked: false, action,
                attacker_present: true, attacker_present_percent: receive_percent };
            let stat31 = player_stats.total(31).unwrap_or(0);
            let leech_banks = 0i32;
            let resources = self.player_resources.as_mut().ok_or(OrdinaryCombatSupport::MissingData)?;
            let Some(receive) = receive_attack_on_player(&mut resources.character, outgoing.damage, gate, status21,
                stat31, leech_banks, reflect_chance, leech_chance, &mut self.gameplay_rng) else {
                mode = 0;
                continue;
            };
            if receive.reflect_chance_triggered || receive.leech_heal_triggered {
                return Err(OrdinaryCombatSupport::UnsupportedContext);
            }
            if receive.accepted { mode = if outgoing.critical { 2 } else { 1 }; }
            if receive.application.became_dead { resources.character.set_dead_body_state(0); }
            self.combat_events.push_back(EngineCombatEvent::PlayerDamaged { attacker: attacker_spawn,
                outgoing, application: receive.application, receive_accepted: receive.accepted });
            if receive.accepted && self.combat_graphics_quality.is_some_and(|quality| quality > 1) {
                let radius_shift = 2 + self.gameplay_rng.roll(3) as u8;
                let mut lines = Vec::new();
                for _ in 0..if outgoing.critical { 6 } else { 5 } {
                    let angle = self.gameplay_rng.roll(360) as u16;
                    let budget = (if outgoing.critical { 90 } else { 50 }) + self.gameplay_rng.roll(if outgoing.critical { 91 } else { 51 }) as u16;
                    let length = 11 + self.gameplay_rng.roll(if outgoing.critical { 12 } else { 6 }) as u8;
                    let thickness = 1 + self.gameplay_rng.roll(if outgoing.critical { 5 } else { 3 }) as u8;
                    lines.push(HitLineRecipe { angle, budget, length, thickness, lifetime: (budget / u16::from(length)).max(1) });
                }
                let origin = WorldPoint { x: self.player_x, y: self.player_y };
                let origin_height = i32::from(self.player_cached_frame_height);
                self.combat_events.push_back(EngineCombatEvent::PlayerHitFx { origin, origin_height,
                    critical: outgoing.critical, radius_shift, lines });
            }
            if receive.accepted {
                let victim_alive = self.player_resources.as_ref().is_some_and(|resources| resources.character.is_alive());
                let armed = self.mobs[index].as_ref().map_or(false, |mob| mob.contact_armed);
                let knock = mob_knock_when_attack(victim_alive, outgoing.critical, armed, 0, &mut self.gameplay_rng);
                if knock.reaction != 0 {
                    let admitted = player_reaction_admitted(knock.reaction).is_some();
                    self.combat_events.push_back(EngineCombatEvent::PlayerKnockRequested { attacker: attacker_spawn,
                        reaction: knock.reaction, admitted, direction: -1 });
                }
            }
        }
        Ok(mode)
    }

    fn advance_mob_attack(&mut self, index: usize) -> Result<(), OrdinaryCombatSupport> {
        use crate::animation_player::{AttackContactFrame, AttackContactLatch};
        let tables = self.ordinary_combat_tables.as_ref().ok_or(OrdinaryCombatSupport::MissingData)?;
        let row = usize::from(self.mobs[index].as_ref().ok_or(OrdinaryCombatSupport::UnsupportedContext)?.row);
        let crash_frames = [tables.chars.unknown_11(row).ok_or(OrdinaryCombatSupport::MissingData)? as i8,
            tables.chars.unknown_12(row).ok_or(OrdinaryCombatSupport::MissingData)? as i8,
            tables.chars.unknown_13(row).ok_or(OrdinaryCombatSupport::MissingData)? as i8];
        let (sprite_id, direction) = {
            let actor = self.actor(index as u32 + 1).ok_or(OrdinaryCombatSupport::UnsupportedContext)?;
            (actor.sprite_id, usize::from(actor.direction))
        };
        let animation = self.mob_animations.get(&sprite_id)
            .and_then(|resource| resource.action(2 * 4 + direction))
            .ok_or(OrdinaryCombatSupport::MissingData)?;
        let frame_count = animation.entry_count();
        if frame_count == 0 { return Err(OrdinaryCombatSupport::MissingData); }
        let mob = self.mobs[index].as_mut().ok_or(OrdinaryCombatSupport::UnsupportedContext)?;
        let old_frame = mob.frame;
        let hold = animation.entry(mob.frame).ok_or(OrdinaryCombatSupport::MissingData)?.flags()[0];
        mob.frame_counter = if hold == 0 { 0 } else { mob.frame_counter.wrapping_add(1) % hold };
        if mob.frame_counter == 0 {
            if mob.frame + 1 == frame_count { mob.animation_complete = true; }
            else { mob.frame += 1; }
        }
        let status_blocks = mob.character.is_do_not_attack_status();
        let mut latch = AttackContactLatch::new(mob.previous_contact_frame);
        if mob.contact_armed { latch.arm(); }
        let accepted = latch.evaluate(AttackContactFrame { frame: mob.frame as i32, frame_count: frame_count as i32,
            crash_frames, interval: 1,
            frame_updated: frame_count <= 1 || mob.frame != old_frame,
            indirect_guard_blocks: status_blocks,
            interval_exception: mob.frame + 1 == frame_count, check_only: false }) == Some(true);
        mob.contact_armed = latch.armed();
        mob.previous_contact_frame = latch.previous_accepted_frame();
        let completed = mob.animation_complete;
        if completed { mob.cancel_basic_attack(); }
        drop(mob);
        if accepted { self.mob_contact_transaction(index)?; }
        Ok(())
    }

    fn advance_ordinary_mobs(&mut self) -> Result<(), OrdinaryCombatSupport> {
        if self.ordinary_combat_support != OrdinaryCombatSupport::Ready { return Ok(()); }
        if self.special_actor_designation.is_some() { return Err(OrdinaryCombatSupport::UnsupportedContext); }
        for index in 0..self.mobs.len() {
            if self.mobs[index].as_ref().is_some_and(|mob| !mob.update_enabled) { continue; }
            let Some(mob) = self.mobs[index].as_ref() else { continue; };
            if !mob.character.is_alive() { continue; }
            let basic_active = mob.basic_active;
            let walking = mob.walking;
            let blocked_by_motion = mob.death_movement.is_some() || mob.reaction_state > 0;
            drop(mob);
            if basic_active {
                self.advance_mob_attack(index)?;
            }
            if walking {
                self.advance_mob_walk(index)?;
                continue;
            }
            if blocked_by_motion { continue; }
            if !self.mobs[index].as_ref().map_or(true, |mob| mob.character.is_alive()) { continue; }
            let status_blocks = self.mobs[index].as_ref()
                .is_some_and(|mob| mob.character.status_active(0x23) || mob.character.status_active(3));
            let mut decisions_blocked = status_blocks;
            if !decisions_blocked {
                decisions_blocked = self.mob_acquisition_and_aggro(index)?;
            }
            if !decisions_blocked && !self.mob_skill_slots_present(index)? {
                if self.mob_basic_decision(index)? {
                    let mob = self.mobs[index].as_mut().unwrap();
                    if mob.basic_cooldown != 0 && !mob.basic_active { mob.basic_cooldown -= 1; }
                    if !mob.basic_active { mob.action = 0; }
                    continue;
                }
                self.mob_movement_decision(index)?;
            }
            self.mob_wander_tail(index)?;
            let mob = self.mobs[index].as_mut().unwrap();
            if mob.basic_cooldown != 0 && !mob.basic_active { mob.basic_cooldown -= 1; }
            if !mob.basic_active && !mob.walking { mob.action = 0; }
        }
        Ok(())
    }

    fn advance_ordinary_mob_deaths(&mut self) -> Result<(), OrdinaryCombatSupport> {
        use crate::combat::*;
        if self.special_actor_designation.is_some() { return Err(OrdinaryCombatSupport::UnsupportedContext); }
        let tables = self.ordinary_combat_tables.as_ref().ok_or(OrdinaryCombatSupport::MissingData)?;
        let player = self.player_resources.as_ref().ok_or(OrdinaryCombatSupport::MissingData)?;
        let player_level = self.player_level.ok_or(OrdinaryCombatSupport::MissingData)?;
        let fairy_present = self.ordinary_fairy_present.ok_or(OrdinaryCombatSupport::MissingData)?;
        let value = |row| tables.balance.field_u16(row, 0).map(i32::from).ok_or(OrdinaryCombatSupport::MissingData);
        let gold_per_level = value(0x17)?;
        let gold_range = value(0x18)?;
        let variant_percent = value(0x154)?;
        let progression_limit = value(0x9c)?;
        let map_type = tables.maps.table().field_u8(usize::from(self.loaded_map_id().ok_or(OrdinaryCombatSupport::MissingData)?), 1)
            .ok_or(OrdinaryCombatSupport::MissingData)?;
        let fairy_rules = if fairy_present {
            Some(crate::fairy::FairyProgressionRules::from_balance(&tables.balance).ok_or(OrdinaryCombatSupport::MissingData)?)
        } else { None };
        let alive: Vec<_> = std::iter::once(player.character.is_alive()).chain(self.mobs.iter()
            .map(|mob| mob.as_ref().is_none_or(|mob| mob.character.is_alive()))).collect();
        for index in 0..self.mobs.len() {
            if self.mobs[index].as_ref().is_some_and(|mob| !mob.update_enabled) { continue; }
            let Some(mob) = self.mobs[index].as_mut() else { continue; };
            if mob.death.phase() == MobDeathPhase::Finalized || mob.death.phase() == MobDeathPhase::Living
                && mob.death_movement.is_none() { continue; }
            let actor = self.npcs[index].as_mut().ok_or(OrdinaryCombatSupport::UnsupportedContext)?;
            let map = self.map.as_ref().ok_or(OrdinaryCombatSupport::MissingData)?;
            let size = tables.chars.table().field_u8(usize::from(mob.row), 4).ok_or(OrdinaryCombatSupport::MissingData)?;
            let footprint = [(size + 1).min(3), if size <= 1 { 1 } else { 2 }];
            let animation = self.mob_animations.get(&actor.sprite_id).and_then(|resource| resource.action(usize::from(mob.action) * 4 + usize::from(actor.direction)))
                .ok_or(OrdinaryCombatSupport::MissingData)?;
            if !mob.animation_complete {
                let hold = animation.entry(mob.frame).ok_or(OrdinaryCombatSupport::MissingData)?.flags()[0];
                mob.frame_counter = if hold == 0 { 0 } else { mob.frame_counter.wrapping_add(1) % hold };
                if mob.frame_counter == 0 {
                    if mob.frame + 1 == animation.entry_count() { mob.animation_complete = true; }
                    else { mob.frame += 1; }
                }
            }
            if mob.reaction_state == 3 { mob.reaction_height = mob.trajectory.advance(&mut self.gameplay_rng); }
            if let Some(movement) = mob.death_movement.as_mut() {
                if movement.remaining == 0 {
                    if matches!(mob.reaction_state, 2 | 3) && !(mob.reaction_height <= 0 && mob.animation_complete)
                        && reaction_chain_occupied(map, &self.combat_occupancy, &alive, actor.position, actor.direction, footprint, mob.spawn.slot) {
                        return Err(OrdinaryCombatSupport::UnsupportedContext);
                    }
                    if mob.animation_complete {
                        for origin in mob.reserved_cell.into_iter().chain(std::iter::once(movement.origin)) {
                            write_combat_footprint(map, &mut self.combat_map_attributes, &mut self.combat_occupancy,
                                origin, footprint, mob.spawn.slot, false);
                        }
                        write_combat_footprint(map, &mut self.combat_map_attributes, &mut self.combat_occupancy,
                            [(actor.position.x / 16.0) as i32, (actor.position.y / 16.0) as i32], footprint, mob.spawn.slot, true);
                        mob.reserved_cell = None;
                        mob.death_movement = None;
                        mob.reaction_state = -1;
                        mob.reaction_height = i16::from(actor.height);
                        if mob.character.is_alive() {
                            actor.position.x = (((actor.position.x / 16.0) as i32 * 16) + if footprint[0] & 1 != 0 { 8 } else { 15 }) as i16 as f32;
                            actor.position.y = (((actor.position.y / 16.0) as i32 * 16) + if footprint[1] & 1 != 0 { 8 } else { 15 }) as i16 as f32;
                        }
                    }
                } else {
                    let step = f32::from(movement.step_for_reaction(mob.reaction_state));
                    match movement.direction { 0 => actor.position.y -= step, 1 => actor.position.x += step,
                        2 => actor.position.y += step, _ => actor.position.x -= step }
                }
            }
            let plan = if mob.death.phase() == MobDeathPhase::QueueRewards {
                Some(self.ordinary_death_plan(index)?)
            } else { None };
            let mob = self.mobs[index].as_mut().unwrap();
            let actor = self.npcs[index].as_mut().unwrap();
            if let Some((facing, _)) = plan { actor.direction = facing; }
            let animation = self.mob_animations.get(&actor.sprite_id).and_then(|resource| resource.action(
                if plan.is_some() { 16 + usize::from(actor.direction) } else { usize::from(mob.action) * 4 + usize::from(actor.direction) }))
                .ok_or(OrdinaryCombatSupport::MissingData)?;
            if mob.death.phase() == MobDeathPhase::WaitCorpseTimer { mob.corpse_elapsed = mob.corpse_elapsed.wrapping_add(1); }
            let attributed = mob.last_attacker.is_none_or(|identity| identity.record == 0 && identity.generation == self.player_actor_generation);
            if mob.death.phase() == MobDeathPhase::QueueRewards && fairy_present && player.character.is_alive()
                && attributed && map_type != 5 {
                if self.fairy_quest_six_state.is_none() || self.fairy_progression.is_none() {
                    return Err(OrdinaryCombatSupport::MissingData);
                }
                if !self.fairy_progression.unwrap().supported() { return Err(OrdinaryCombatSupport::UnsupportedContext); }
            }
            let update = MobDeathUpdate { eligible_update: true, enabled: true, ordinary_path_supported: true,
                reaction_counter: mob.reaction_state, animation_complete: mob.animation_complete,
                corpse_duration: mob.corpse_duration, corpse_elapsed: mob.corpse_elapsed };
            match mob.death.advance(update) {
                MobDeathStep::QueueRewards(token) => {
                    let mut gold = 0;
                    if attributed && map_type != 5 {
                        let base = i32::from(mob.stats.runtime_level).wrapping_mul(gold_per_level);
                        let delta = self.gameplay_rng.roll(gold_range.wrapping_mul(2).wrapping_add(1)) - gold_range;
                        gold = base.wrapping_add(stat_percent_adjust(base, delta, true));
                        if mob.variant == 4 { gold = stat_percent_adjust(gold, variant_percent, true); }
                    }
                    let experience = mob_kill_experience(MobKillExperienceInput { effective_mob_level: mob.stats.effective_level,
                        mob_runtime_level: mob.stats.runtime_level, player_runtime_level: player_level,
                        selected_record_byte68: 0, object_type: 4, resolved_variant: i32::from(mob.variant) }, &tables.balance)
                        .ok_or(OrdinaryCombatSupport::MissingData)?;
                    let queued = token.queue(&mut self.kill_pending, gold.max(0) as u32, experience,
                        MobKillGates { death_body_state_zero: true, slave: false, virtual178_is_six: false,
                            player_alive: player.character.is_alive(), attributed_to_player: attributed,
                            mode_helper_is_five: map_type == 5, training_map: false,
                            player_progression_blocked: i32::from(player_level) >= progression_limit, fairy_present });
                    if queued.fairy_input.is_some() {
                        let fairy = self.fairy_progression.as_mut().ok_or(OrdinaryCombatSupport::MissingData)?;
                        let result = fairy.apply_kill_award(experience, i32::from(mob.stats.runtime_level), 0,
                            self.fairy_quest_six_state.ok_or(OrdinaryCombatSupport::MissingData)?,
                            fairy_rules.as_ref().ok_or(OrdinaryCombatSupport::MissingData)?)
                            .ok_or(OrdinaryCombatSupport::UnsupportedContext)?;
                        self.fairy_kill_results.push_back(EngineFairyKillProgression { spawn: mob.spawn,
                            mob_level: mob.stats.runtime_level, result, after: *fairy });
                    }
                    mob.action = 4;
                    mob.frame = 0;
                    mob.frame_counter = 0;
                    mob.animation_complete = false;
                    mob.reaction_state = 4;
                    let mut movement = plan.ok_or(OrdinaryCombatSupport::UnsupportedContext)?.1;
                    let continuing = mob.death_movement.is_some();
                    if !continuing && movement.reservation_cells != 0 {
                        let (dx, dy) = match movement.direction { 0 => (0, -1), 1 => (1, 0), 2 => (0, 1), _ => (-1, 0) };
                        let destination = [movement.origin[0] + dx * i32::from(movement.reservation_cells),
                            movement.origin[1] + dy * i32::from(movement.reservation_cells)];
                        write_combat_footprint(map, &mut self.combat_map_attributes, &mut self.combat_occupancy,
                            movement.origin, footprint, mob.spawn.slot, false);
                        write_combat_footprint(map, &mut self.combat_map_attributes, &mut self.combat_occupancy,
                            destination, footprint, mob.spawn.slot, true);
                        mob.reserved_cell = Some(destination);
                    }
                    if movement.remaining != 0 {
                        let retained_speed = movement.speed;
                        if continuing { movement.speed = 8; }
                        let step = f32::from(movement.step_for_reaction(mob.reaction_state));
                        movement.speed = retained_speed;
                        match movement.direction { 0 => actor.position.y -= step, 1 => actor.position.x += step,
                            2 => actor.position.y += step, _ => actor.position.x -= step }
                    }
                    mob.death_movement = Some(movement);
                    self.combat_events.push_back(EngineCombatEvent::DeathQueued(queued));
                }
                MobDeathStep::DisableAndDrop => {
                    actor.visible = false;
                    self.combat_events.push_back(EngineCombatEvent::DeathDrop(mob.spawn));
                }
                MobDeathStep::InstallCorpseTimer => {
                    let duration: i32 = (0..animation.entry_count()).map(|i| i32::from(animation.entry(i).unwrap().flags()[0].max(1))).sum();
                    mob.corpse_duration = (duration >> 1).max(10) as u16;
                    mob.corpse_elapsed = 0;
                }
                MobDeathStep::Finalize(token) => {
                    mob.character.set_dead_body_state(-1);
                    let result = token.finish(MobKillNotificationContext { training_map: false, slave: false,
                        attributed_to_player: attributed, selected_record_byte68: 0, row_variant_predicate: false,
                        object_type: 4, resolved_variant: i32::from(mob.variant) });
                    self.combat_events.push_back(EngineCombatEvent::DeathFinalized(result));
                }
                MobDeathStep::None => {}
                MobDeathStep::Unsupported => return Err(OrdinaryCombatSupport::UnsupportedContext),
            }
        }
        Ok(())
    }

    pub fn complete_mob_death_reaction(&mut self, spawn: crate::combat::MobSpawnIdentity) -> bool {
        let Some(mob) = spawn.slot.checked_sub(1).and_then(|i| self.mobs.get_mut(i as usize)).and_then(Option::as_mut) else { return false; };
        if mob.spawn != spawn || mob.death.phase() != crate::combat::MobDeathPhase::WaitAnimation || !mob.animation_complete { return false; }
        if mob.death_movement.is_some() { return false; }
        mob.reaction_state = -1;
        true
    }

    fn ordinary_actor_geometry(&self, record: u32) -> Result<(i32, u8, u8, bool), OrdinaryCombatSupport> {
        if record == 0 { return Ok((1, 1, 1, false)); }
        let actor = self.actor(record).ok_or(OrdinaryCombatSupport::UnsupportedContext)?;
        if self.mobs.get(record as usize - 1).and_then(Option::as_ref).is_some_and(|mob| mob.row != actor.table_id || actor.category != 0) {
            return Err(OrdinaryCombatSupport::UnsupportedContext);
        }
        let (width, height) = if actor.category == 0 {
            if !matches!(actor.table_id, 1 | 2 | 5) { return Err(OrdinaryCombatSupport::UnsupportedContext); }
            let table = &self.ordinary_combat_tables.as_ref().ok_or(OrdinaryCombatSupport::MissingData)?.chars;
            let size = table.table().field_u8(usize::from(actor.table_id), 4).ok_or(OrdinaryCombatSupport::MissingData)?;
            (size.saturating_add(1).min(3), if size <= 1 { 1 } else { 2 })
        } else { (1, 1) };
        let attribute = self.map.as_ref().and_then(|map| map.cell(0, (actor.position.x / 16.0) as usize,
            (actor.position.y / 16.0) as usize)).map_or(1, |cell| cell.attribute());
        Ok((2, width, height, attribute & 0x10 != 0 && attribute & 9 == 0))
    }

    fn rebuild_combat_occupancy(&mut self) -> Result<(), OrdinaryCombatSupport> {
        use crate::map_navigation::{actor_occupies_cell, CellCoordinate};
        if self.special_actor_designation.is_some() { return Err(OrdinaryCombatSupport::UnsupportedContext); }
        let map = self.map.as_ref().ok_or(OrdinaryCombatSupport::MissingData)?;
        let mut grid = vec![None; map.width() * map.height()];
        for record in 0..=self.npcs.len() as u32 {
            let (x, y) = if record == 0 {
                if !self.player_resources.as_ref().is_some_and(|r| r.character.is_alive()) { continue; }
                (self.player_x, self.player_y)
            } else {
                let Some(actor) = self.actor(record) else { continue; };
                if !actor.visible { continue; }
                if self.mobs.get(record as usize - 1).and_then(Option::as_ref).is_some_and(|mob| !mob.character.is_alive() || mob.ai_type == 10) { continue; }
                let reserved = self.mobs.get(record as usize - 1).and_then(Option::as_ref)
                    .filter(|mob| mob.death_movement.is_some()).and_then(|mob| mob.reserved_cell)
                    .filter(|cell| cell[0] != 0 && cell[1] != 0);
                reserved.map_or((actor.position.x, actor.position.y), |cell| (cell[0] as f32 * 16.0, cell[1] as f32 * 16.0))
            };
            let (_, width, height, _) = self.ordinary_actor_geometry(record)?;
            let origin = CellCoordinate { x: (x / 16.0) as usize, y: (y / 16.0) as usize };
            for y in origin.y.saturating_sub(usize::from(height))..(origin.y + usize::from(height) + 1).min(map.height()) {
                for x in origin.x.saturating_sub(usize::from(width))..(origin.x + usize::from(width) + 1).min(map.width()) {
                    if actor_occupies_cell(origin, width, height, 0, 0, CellCoordinate { x, y }) { grid[y * map.width() + x] = Some(record); }
                }
            }
        }
        self.combat_occupancy = grid;
        Ok(())
    }

    fn ordinary_contact_targets(&mut self, contact: PlayerAttackContact, stats: &crate::combat::CombatStats) -> Result<Vec<u32>, OrdinaryCombatSupport> {
        use crate::map_navigation::{attack_shape_cells, collect_attack_targets, AttackCellOccupant, CellCoordinate};
        if contact.target_mode > 1 || self.special_actor_designation.is_some() {
            return Err(OrdinaryCombatSupport::UnsupportedContext);
        }
        let map = self.map.as_ref().ok_or(OrdinaryCombatSupport::MissingData)?;
        let (_, width, height, _) = self.ordinary_actor_geometry(0)?;
        let direction = match contact.state.direction {
            PlayerDirection::North => 0, PlayerDirection::East => 1,
            PlayerDirection::South => 2, PlayerDirection::West => 3, _ => return Err(OrdinaryCombatSupport::UnsupportedContext),
        };
        let origin = CellCoordinate { x: (self.player_x / 16.0) as usize, y: (self.player_y / 16.0) as usize };
        let shape = i32::from(contact.shape).wrapping_add(stats.total(26).ok_or(OrdinaryCombatSupport::MissingData)?);
        let cells = attack_shape_cells(origin, width, height, direction, shape, map.width(), map.height())
            .ok_or(OrdinaryCombatSupport::UnsupportedContext)?;
        let scan = collect_attack_targets(&cells, self.player_runtime_layer, u32::from(contact.target_mode),
            &self.attack_candidates, None, |cell| {
                let record = self.combat_occupancy.get(cell.y * map.width() + cell.x).copied().flatten()?;
                let index = record.checked_sub(1)? as usize;
                let actor = self.npcs.get(index)?.as_ref()?;
                let mob = self.mobs.get(index)?.as_ref()?;
                let (_, _, _, safe_zone) = self.ordinary_actor_geometry(record).ok()?;
                Some(AttackCellOccupant { id: mob.spawn, runtime_layer: actor.runtime_layer,
                    alive: mob.character.is_alive(), eligible: !safe_zone })
            }).map_err(|_| OrdinaryCombatSupport::UnsupportedContext)?;
        let targets = scan.candidates.iter().take(scan.returned_count).map(|spawn| spawn.slot).collect();
        self.attack_candidates = scan.candidates;
        Ok(targets)
    }

    fn apply_player_knock(&mut self, contact: PlayerAttackContact, record: u32, critical: bool,
        stats: &crate::combat::CombatStats) -> Result<(), OrdinaryCombatSupport> {
        let index = record as usize - 1;
        if !self.mobs[index].as_ref().unwrap().character.is_alive() { return Ok(()); }
        let tables = self.ordinary_combat_tables.as_ref().ok_or(OrdinaryCombatSupport::MissingData)?;
        let data = self.attack_data.as_ref().ok_or(OrdinaryCombatSupport::MissingData)?;
        let reaction = ordinary_player_reaction(&tables.balance, usize::from(data.class), contact.state.combo,
            data.basic_combo, contact.state.contact_armed, critical, stats.stats[32], &mut self.gameplay_rng)
            .ok_or(OrdinaryCombatSupport::MissingData)?;
        let mob = self.mobs[index].as_ref().unwrap();
        if [4, 0, 2, 0x20, 0x21, 0x29].iter().any(|id| mob.character.status_active(*id)) { return Ok(()); }
        if reaction <= 2 {
            let resistance = tables.chars.table().field_u8(usize::from(mob.row), 6).ok_or(OrdinaryCombatSupport::MissingData)?;
            if i32::from(resistance) >= self.gameplay_rng.roll(100) + 1 { return Ok(()); }
        }
        let mobility = tables.chars.table().field_u8(usize::from(mob.row), 22).ok_or(OrdinaryCombatSupport::MissingData)?;
        if mobility == 0 || matches!(mob.ai_type, 7 | 4 | 3) || mob.ai_type == 15 && mob.action == 5 { return Ok(()); }
        let row = mob.row;
        drop(mob);
        self.mobs[index].as_mut().unwrap().cancel_basic_attack();
        let size = tables.chars.table().field_u8(usize::from(row), 4).ok_or(OrdinaryCombatSupport::MissingData)?;
        let reaction_was_idle = self.mobs[index].as_ref().unwrap().reaction_state <= 0;
        if reaction_was_idle {
            let footprint = [(size + 1).min(3), if size <= 1 { 1 } else { 2 }];
            let mob = self.mobs[index].as_mut().unwrap();
            let actor = self.npcs[index].as_mut().unwrap();
            let map = self.map.as_ref().unwrap();
            for origin in mob.reserved_cell.into_iter().chain(std::iter::once(mob.death_movement.map_or([0, 0], |movement| movement.origin))) {
                write_combat_footprint(map, &mut self.combat_map_attributes, &mut self.combat_occupancy, origin, footprint, record, false);
            }
            let current = [(actor.position.x / 16.0) as i32, (actor.position.y / 16.0) as i32];
            write_combat_footprint(map, &mut self.combat_map_attributes, &mut self.combat_occupancy, current, footprint, record, true);
            actor.position.x = (current[0] * 16 + if footprint[0] & 1 != 0 { 8 } else { 15 }) as i16 as f32;
            actor.position.y = (current[1] * 16 + if footprint[1] & 1 != 0 { 8 } else { 15 }) as i16 as f32;
            mob.death_movement = None;
            mob.reserved_cell = None;
            mob.reaction_state = -1;
        }
        let (facing, mut movement) = self.ordinary_reaction_plan(index, usize::from(reaction))?;
        let actor = self.npcs[index].as_ref().unwrap();
        if reaction == 1 {
            let aligned_x = movement.origin[0] * 16 + if (size + 1).min(3) & 1 != 0 { 8 } else { 15 };
            let aligned_y = movement.origin[1] * 16 + if size <= 1 { 8 } else { 15 };
            if actor.position.x != aligned_x as i16 as f32 || actor.position.y != aligned_y as i16 as f32 {
                return Err(OrdinaryCombatSupport::UnsupportedContext);
            }
        }
        let mut trajectory = MobReactionTrajectory::default();
        if reaction == 3 {
            let body = usize::from(size);
            let base = *[5, 5, 3, 3].get(body).ok_or(OrdinaryCombatSupport::UnsupportedContext)?;
            trajectory.magnitude = base + self.gameplay_rng.roll([2, 2, 1, 1][body] + 1);
            trajectory.angle = [25, 20, 0, 0][body] + self.gameplay_rng.roll(6);
        }
        let chain_alive: Vec<_> = std::iter::once(true).chain(self.mobs.iter()
            .map(|mob| mob.as_ref().is_none_or(|mob| mob.character.is_alive()))).collect();
        let mob = self.mobs[index].as_mut().unwrap();
        let actor = self.npcs[index].as_mut().unwrap();
        mob.action = if reaction <= 2 { 3 } else { 4 };
        mob.frame = 0;
        mob.frame_counter = 0;
        mob.animation_complete = false;
        mob.reaction_state = i32::from(reaction);
        mob.trajectory = trajectory;
        actor.direction = facing;
        if reaction == 3 { mob.reaction_height = mob.trajectory.advance(&mut self.gameplay_rng); }
        if movement.reservation_cells != 0 {
            let (dx, dy) = match movement.direction { 0 => (0, -1), 1 => (1, 0), 2 => (0, 1), _ => (-1, 0) };
            let destination = [movement.origin[0] + dx * i32::from(movement.reservation_cells),
                movement.origin[1] + dy * i32::from(movement.reservation_cells)];
            let map = self.map.as_ref().unwrap();
            let footprint = [(size + 1).min(3), if size <= 1 { 1 } else { 2 }];
            write_combat_footprint(map, &mut self.combat_map_attributes, &mut self.combat_occupancy, movement.origin, footprint, record, false);
            write_combat_footprint(map, &mut self.combat_map_attributes, &mut self.combat_occupancy, destination, footprint, record, true);
            mob.reserved_cell = Some(destination);
        }
        if movement.remaining != 0 {
            let step = f32::from(movement.step_for_reaction(mob.reaction_state));
            match movement.direction { 0 => actor.position.y -= step, 1 => actor.position.x += step,
                2 => actor.position.y += step, _ => actor.position.x -= step }
        }
        if movement.remaining == 0 && movement.reservation_cells == 0 {
            if matches!(reaction, 2 | 3) && reaction_chain_occupied(self.map.as_ref().unwrap(), &self.combat_occupancy,
                &chain_alive, actor.position, actor.direction, [(size + 1).min(3), if size <= 1 { 1 } else { 2 }], record) {
                return Err(OrdinaryCombatSupport::UnsupportedContext);
            }
            mob.trajectory.magnitude = if mob.trajectory.magnitude == 1 { 1 } else { mob.trajectory.magnitude >> 1 };
            mob.trajectory.time = 0;
        }
        mob.death_movement = Some(movement);
        Ok(())
    }

    fn apply_ordinary_contact(&mut self, contact: PlayerAttackContact) -> Result<u8, OrdinaryCombatSupport> {
        use crate::combat::*;
        if self.ordinary_combat_support != OrdinaryCombatSupport::Ready { return Err(self.ordinary_combat_support); }
        let stats = self.player_combat_stats()?;
        if (9..13).any(|stat| stats.total(stat) != Some(0))
            || (25..38).any(|stat| stats.stats[stat].base != 0 || stats.stats[stat].banks != [0; 4]) {
            return Err(OrdinaryCombatSupport::UnsupportedContext);
        }
        let targets = self.ordinary_contact_targets(contact, &stats)?;
        let (player_group, _, _, _) = self.ordinary_actor_geometry(0)?;
        let resources = self.player_resources.as_ref().ok_or(OrdinaryCombatSupport::MissingData)?;
        let player_level = self.player_level.ok_or(OrdinaryCombatSupport::MissingData)?;
        let data = self.attack_data.as_ref().ok_or(OrdinaryCombatSupport::MissingData)?;
        let balance = &self.ordinary_combat_tables.as_ref().ok_or(OrdinaryCombatSupport::MissingData)?.balance;
        let (add_percent, final_combo_floor) = player_critical_parameters(balance, data.class).ok_or(OrdinaryCombatSupport::MissingData)?;
        let scale_percent = player_basic_attack_scale(balance, data.class, contact.state.combo.max(1)).ok_or(OrdinaryCombatSupport::MissingData)?;
        let attack_roll = BasicAttackRoll::player(stats.total(4).unwrap(), stats.total(1).unwrap(), balance).ok_or(OrdinaryCombatSupport::MissingData)?;
        let mut inputs = Vec::new();
        for record in targets {
            let (group, _, _, safe_zone) = self.ordinary_actor_geometry(record)?;
            let mob = self.mobs[record as usize - 1].as_ref().ok_or(OrdinaryCombatSupport::UnsupportedContext)?;
            let target = OrdinaryTarget { alive: mob.character.is_alive(), object_type: 4, group, flags_1c0: 0,
                row: i32::from(mob.row), byte56: 0, status1b: false, status1c: false, safe_zone, is_attacker: false };
            let input = OutgoingDamageInput {
                eligibility: OrdinaryTargetContext { attacker_alive: resources.character.is_alive(), attacker_group: player_group,
                    target: Some(target), target_mode: u32::from(contact.target_mode), game_ui_mode_1130: 0 },
                basic: BasicDamageInput { root_attacker_hit: stats.total(6).unwrap(), root_attacker_level: player_level,
                    target_evasion: mob.stats.combat.total(7).unwrap(), target_level: mob.stats.runtime_level,
                    attack_roll, scale_percent, target_defense: mob.stats.combat.total(5).unwrap(), attacker_byte_17b_is_zero: true,
                    status11: None, current_sp: resources.character.sp(), max_sp: resources.character.max_sp(), status19: None },
                element: OutgoingElementContext::None,
                critical: CriticalDamageInput { forced: false, attacker_critical: stats.total(8).unwrap(),
                    target_critical_resistance: mob.stats.combat.total(24).unwrap(), final_combo: contact.state.combo >= data.final_combo,
                    final_combo_floor, add_percent, stat18: stats.stats[18] }, stat17: stats.stats[17],
            };
            inputs.push((record, input));
        }
        let mut mode = 0;
        for (record, input) in inputs {
            let Some(outgoing) = ordinary_outgoing_damage(input, &mut self.gameplay_rng).map_err(|_| OrdinaryCombatSupport::UnsupportedContext)? else { continue; };
            let actor = self.npcs[record as usize - 1].as_ref().ok_or(OrdinaryCombatSupport::UnsupportedContext)?;
            let current = self.mobs[record as usize - 1].as_ref().unwrap();
            let image = self.mob_animations.get(&actor.sprite_id)
                .and_then(|resource| resource.action(usize::from(current.action) * 4 + usize::from(actor.direction)))
                .and_then(|action| action.entry(current.frame)).map(|entry| entry.image_index());
            let top = image.and_then(|image| self.mob_frame_tops.get(&actor.sprite_id)?.get(usize::from(image))).copied().unwrap_or(0);
            let origin_height = i32::from(current.reaction_height) - i32::from(top);
            let mob = self.mobs[record as usize - 1].as_mut().unwrap();
            mob.apply_receive_override(outgoing.damage);
            let status21 = mob.character.status_active(0x21);
            if !status21 {
                mob.last_attacker = Some(ScriptActorIdentity { record: 0, generation: self.player_actor_generation });
            }
            if !status21 { mob.last_attack_direction = match contact.state.direction { PlayerDirection::North => 0, PlayerDirection::East => 1, PlayerDirection::South => 2, PlayerDirection::West => 3, _ => 255 }; }
            let receive_accepted = !status21 && outgoing.damage > 0;
            if receive_accepted {
                mob.character.set_status(4, false);
                mob.character.set_status(0x1b, false);
                self.gameplay_rng.roll(100);
                self.gameplay_rng.roll(100);
            }
            if !status21 && self.combat_graphics_quality.is_some_and(|quality| quality > 1) {
                let radius_shift = 2 + self.gameplay_rng.roll(3) as u8;
                let mut lines = Vec::new();
                for _ in 0..if outgoing.critical { 6 } else { 5 } {
                    let angle = self.gameplay_rng.roll(360) as u16;
                    let budget = (if outgoing.critical { 90 } else { 50 }) + self.gameplay_rng.roll(if outgoing.critical { 91 } else { 51 }) as u16;
                    let length = 11 + self.gameplay_rng.roll(if outgoing.critical { 12 } else { 6 }) as u8;
                    let thickness = 1 + self.gameplay_rng.roll(if outgoing.critical { 5 } else { 3 }) as u8;
                    lines.push(HitLineRecipe { angle, budget, length, thickness, lifetime: (budget / u16::from(length)).max(1) });
                }
                self.combat_events.push_back(EngineCombatEvent::HitFx(HitFxRecipe { contact: contact.id,
                    target: mob.spawn, origin: self.npcs[record as usize - 1].as_ref().unwrap().position, origin_height,
                    critical: outgoing.critical, radius_shift, object_group: 2, color: 0xffffff, lines }));
            }
            let Some(application) = mob.death.receive(&mut mob.character, outgoing.damage, status21, false, &mut self.gameplay_rng) else { continue; };
            mode = if receive_accepted { if outgoing.critical { 2 } else { 1 } } else { 0 };
            self.combat_events.push_back(EngineCombatEvent::ContactDamage { contact: contact.id, target: mob.spawn, outgoing, application, receive_accepted });
            if receive_accepted { self.apply_player_knock(contact, record, outgoing.critical, &stats)?; }
        }
        self.combat_events.push_back(EngineCombatEvent::ContactResult { contact: contact.id, mode });
        Ok(mode)
    }


    pub fn load_player_attack_data(&mut self, pc_new: &[u8], pc_action: &[u8], pza: &[u8], class: u8) -> Result<(), EngineError> {
        let new = crate::tables::XlsPCNew::parse(pc_new).map_err(|_| EngineError::InvalidData)?;
        let actions = crate::tables::XlsPCAction::parse(pc_action).map_err(|_| EngineError::InvalidData)?;
        let pza = crate::animation_player::PzaResource::parse(pza).map_err(|_| EngineError::InvalidData)?;
        let final_combo = new.unknown_1(class as usize).ok_or(EngineError::InvalidData)?;
        let final_steps = new.unknown_2(class as usize).ok_or(EngineError::InvalidData)?;
        if class > 3 || final_combo == 0 || final_steps >= final_combo {
            return Err(EngineError::InvalidData);
        }
        let data = PlayerAttackData { actions, pza, class, final_combo, basic_combo: final_combo - final_steps };
        for combo in 1..=final_combo {
            let row = Self::attack_row(&data, combo);
            let action = data.actions.action_type(row).ok_or(EngineError::InvalidData)?;
            for direction in 0..4 {
                let frames = data.pza.action(action as usize * 4 + direction).ok_or(EngineError::InvalidData)?;
                if frames.is_empty() { return Err(EngineError::InvalidData); }
            }
            for crash in [data.actions.unknown_1(row), data.actions.unknown_2(row), data.actions.unknown_3(row)] {
                if (crash.ok_or(EngineError::InvalidData)? as i8) < -1 { return Err(EngineError::InvalidData); }
            }
        }
        self.attack_data = Some(data);
        self.reset_player_attack();
        self.attack_timer_ms = 0;
        Ok(())
    }

    fn attack_row(data: &PlayerAttackData, combo: u8) -> usize {
        let offset = if combo <= data.basic_combo { combo.saturating_sub(1).min(data.basic_combo) }
            else { combo + 3 - data.basic_combo };
        usize::from(data.class) * 16 + usize::from(offset)
    }

    pub fn player_attack_state(&self) -> Option<PlayerAttackState> {
        self.attack_data.as_ref().map(|_| self.attack_state)
    }

    pub fn set_player_attack_context(&mut self, context: PlayerAttackContext) { self.attack_context = context; }

    pub fn restore_direction_input_at(&mut self, x: f32, y: f32, timestamp_ms: u64) {
        self.direction_press.physical = EngineInput::default();
        self.set_direction_input_at(x, y, timestamp_ms);
    }

    pub fn set_attack_input_at(&mut self, pressed: bool, _timestamp_ms: u64) {
        if pressed && !self.attack_physical { self.pulse_player_attack(); }
        self.attack_physical = pressed;
    }

    fn pulse_player_attack(&mut self) {
        if self.screen != EngineScreen::Gameplay { return; }
        if self.attack_data.is_none() {
            self.apply(EngineCommand::Attack);
            return;
        }
        self.attack_pulse = true;
        self.release_direction_input();
        self.direction_press.last_press_ms = None;
        self.direction_press.released = None;
        self.direction_press.double_press = false;
    }

    pub fn pop_player_attack_contact(&mut self) -> Option<PlayerAttackContact> { self.attack_contacts.pop_front() }

    pub fn report_player_attack_result(&mut self, contact_id: u64, mode: u8) -> bool {
        if mode > 2 { return false; }
        let Some(contact) = self.attack_result_pending else { return false; };
        if contact.id != contact_id || contact.state.commit_id != self.attack_state.commit_id { return false; }
        self.attack_result_pending = None;
        if mode == 0 && !contact.state.contact_armed
            && self.attack_data.as_ref().is_some_and(|data| self.attack_state.combo == data.basic_combo) {
            self.attack_state.combo = 0;
        }
        true
    }

    pub fn cancel_player_attack(&mut self) {
        self.attack_candidates.clear();
        self.attack_state.basic_active = false;
        self.attack_state.contact_armed = false;
        self.attack_result_pending = None;
    }

    fn reset_player_attack(&mut self) {
        let commit_id = self.attack_state.commit_id.wrapping_add(1);
        self.attack_state = PlayerAttackState { commit_id, ..Default::default() };
        self.attack_physical = false;
        self.attack_pulse = false;
        self.attack_contacts.clear();
        self.attack_candidates.clear();
        self.attack_result_pending = None;
    }

    fn attack_status_blocks(&self) -> bool {
        self.player_resources.as_ref().is_some_and(|resources|
            resources.character.hp() <= 0 || resources.character.is_do_not_attack_status())
    }

    fn request_player_attack(&mut self) -> bool {
        let Some(data) = &self.attack_data else { return false; };
        let context = self.attack_context;
        if self.attack_state.basic_active || self.player_movement.direction.is_some()
            || self.attack_status_blocks() || context.acceptance_blocked || context.lift || context.ladder
            || self.player_map_attribute() & 0x25 == 4
            || context.word_6c8 != 0 || (context.special_pointer_present && self.attack_state.combo > data.basic_combo) {
            return false;
        }
        let unfinished_allowed = self.player_resources.as_ref().is_some_and(|r| r.character.status_active(0x2a));
        if self.attack_state.action == 3 || self.attack_state.action == 4
            || (self.attack_state.action > 1 && self.attack_state.animation_flags & 4 == 0 && !unfinished_allowed) {
            return false;
        }
        let direction = self.player_direction;
        let direction_index = match direction {
            PlayerDirection::North => 0, PlayerDirection::East => 1,
            PlayerDirection::South => 2, PlayerDirection::West => 3,
            _ => return false,
        };
        let combo = if self.attack_state.combo >= data.final_combo
            || (context.do_not_move && self.attack_state.combo == data.basic_combo) { 1 }
            else { self.attack_state.combo + 1 };
        let row = Self::attack_row(data, combo);
        let action = data.actions.action_type(row).unwrap();
        let pza_action = usize::from(action) * 4 + direction_index;
        let frame_count = data.pza.action(pza_action).unwrap().len();
        let arm = !unfinished_allowed || (context.special_pointer_present && combo > data.basic_combo);
        self.attack_state = PlayerAttackState { action, action_row: row, pza_action, direction,
            combo, committed_combo: combo, frame: 0, frame_count, frame_counter: 0, animation_flags: 2,
            basic_active: arm, contact_armed: arm,
            previous_contact_frame: 0, pending: self.attack_state.pending,
            commit_id: self.attack_state.commit_id.wrapping_add(1) };
        self.attack_result_pending = None;
        self.push_event(EngineEvent::AttackStarted);
        arm
    }

    fn advance_attack_animation(&mut self, resolve: &mut impl FnMut(PlayerAttackContact) -> Option<u8>) {
        use crate::animation_player::{AttackContactFrame, AttackContactLatch};
        let Some(data) = &self.attack_data else { return; };
        if self.attack_state.frame_count == 0 || !self.attack_context.animation_updates_enabled { return; }
        let state = &mut self.attack_state;
        let old_frame = state.frame;
        if state.animation_flags & 1 == 0 && state.animation_flags & 0x0a == 2 {
            let hold = data.pza.action(state.pza_action).unwrap()[state.frame].hold_byte()
                .wrapping_add(self.attack_context.animation_bias);
            state.frame_counter = if hold == 0 { 0 } else { state.frame_counter.wrapping_add(1) % hold };
            if state.frame_counter == 0 {
                state.animation_flags &= !4;
                state.frame += 1;
                if state.frame == state.frame_count {
                    state.frame -= 1;
                    state.animation_flags = (state.animation_flags & !0x0b) | 5;
                }
            }
        }
        if self.player_movement.direction.is_some() || !self.attack_state.basic_active { return; }
        let status_blocks = self.attack_status_blocks();
        let data = self.attack_data.as_ref().unwrap();
        let state = &mut self.attack_state;
        let mut latch = AttackContactLatch::new(state.previous_contact_frame);
        if state.contact_armed { latch.arm(); }
        let row = state.action_row;
        let accepted = latch.evaluate(AttackContactFrame { frame: state.frame as i32, frame_count: state.frame_count as i32,
            crash_frames: [data.actions.unknown_1(row).unwrap() as i8, data.actions.unknown_2(row).unwrap() as i8,
                data.actions.unknown_3(row).unwrap() as i8], interval: data.actions.unknown_4(row).unwrap() as i8,
            frame_updated: state.frame_count <= 1 || state.frame != old_frame,
            indirect_guard_blocks: status_blocks || self.attack_context.contact_guard_blocks,
            interval_exception: self.attack_context.interval_exception || state.frame + 1 == state.frame_count, check_only: false }) == Some(true);
        state.contact_armed = latch.armed();
        state.previous_contact_frame = latch.previous_accepted_frame();
        if accepted {
            self.attack_contact_id = self.attack_contact_id.wrapping_add(1);
            let contact = PlayerAttackContact { id: self.attack_contact_id, state: *state,
                shape: data.actions.unknown_6(row).unwrap() as i16, target_mode: data.actions.unknown_7(row).unwrap() };
            if self.attack_contacts.len() == 1024 { self.attack_contacts.pop_front(); }
            self.attack_contacts.push_back(contact);
            self.attack_result_pending = Some(contact);
            if self.ordinary_combat_support == OrdinaryCombatSupport::Ready {
                match self.apply_ordinary_contact(contact) {
                    Ok(mode) => { self.report_player_attack_result(contact.id, mode); }
                    Err(reason) => {
                        self.ordinary_combat_support = reason;
                        self.combat_events.push_back(EngineCombatEvent::Unsupported(reason));
                    }
                }
            } else if let Some(mode) = resolve(contact) { self.report_player_attack_result(contact.id, mode); }
        }
        if self.attack_state.animation_flags & 4 != 0 {
            self.cancel_player_attack();
            self.push_event(EngineEvent::AttackCompleted);
        }
    }

    fn advance_attack_update(&mut self, manual: bool, resolve: &mut impl FnMut(PlayerAttackContact) -> Option<u8>) {
        if manual {
            self.advance_attack_animation(resolve);
            if let Err(reason) = self.flush_ordinary_kill_rewards() {
                self.ordinary_combat_support = reason;
                self.combat_events.push_back(EngineCombatEvent::Unsupported(reason));
            }
            if !self.attack_state.basic_active { self.step_cardinal_movement(); }
            if self.player_movement.direction.is_none() && !self.attack_state.basic_active
                && self.attack_state.animation_flags & 4 != 0 {
                self.attack_state.action = 0;
                if self.attack_state.pending {
                    let final_combo = self.attack_data.as_ref().unwrap().final_combo;
                    if self.attack_state.combo < final_combo { self.request_player_attack(); }
                    self.attack_state.pending = false;
                } else {
                    self.attack_state.combo = 0;
                }
            }
        }
        if !manual || !self.attack_context.input_enabled { return; }
        if self.attack_pulse {
            if self.attack_context.battle_map && !self.attack_context.interaction_blocks
                && !self.player_resources.as_ref().is_some_and(|r| r.character.status_active(0x23)) {
                if self.player_movement.direction.is_some() || self.attack_state.basic_active {
                    self.attack_state.pending = true;
                } else {
                    self.request_player_attack();
                }
            }
        } else if self.direction_press.held.is_some() {
            self.attack_state.pending = false;
            if !self.attack_state.basic_active {
                self.dispatch_cardinal_movement();
            }
        }
    }

    pub fn tick(&mut self, delta_ms: u32) {
        self.tick_with_attack_contacts(delta_ms, |_| None);
    }

    pub fn tick_with_attack_contacts(&mut self, delta_ms: u32, resolve: impl FnMut(PlayerAttackContact) -> Option<u8>) {
        self.tick_internal(delta_ms, false, resolve);
    }

    pub fn tick_original_update(&mut self, delta_ms: u32) {
        self.tick_original_update_with_attack_contacts(delta_ms, |_| None);
    }

    pub fn tick_original_update_with_attack_contacts(&mut self, delta_ms: u32, resolve: impl FnMut(PlayerAttackContact) -> Option<u8>) {
        self.tick_internal(delta_ms, true, resolve);
    }

    fn tick_internal(&mut self, delta_ms: u32, admitted_update: bool, mut resolve: impl FnMut(PlayerAttackContact) -> Option<u8>) {
        self.input_clock_ms = self.input_clock_ms.saturating_add(u64::from(delta_ms));
        let delta_ms = delta_ms.min(ENGINE_TICK_CLAMP_MS);
        self.clock_ms = self.clock_ms.saturating_add(delta_ms);
        if self.screen != EngineScreen::Gameplay {
            return;
        }
        let manual = self.group_status != 1 && self.group_status != 3 && self.scripted_walk.target.is_none();
        if self.group_status == 1 || self.group_status == 3 {
            self.advance_group_walks(delta_ms);
        } else if self.scripted_walk.target.is_some() {
            self.advance_scripted_walk(delta_ms);
        } else if self.attack_data.is_none() && self.attack_timer_ms > 0 {
            self.attack_timer_ms = self.attack_timer_ms.saturating_sub(delta_ms);
            if self.attack_timer_ms == 0 {
                self.push_event(EngineEvent::AttackCompleted);
            }
        }
        self.advance_script(delta_ms);
        self.movement_elapsed_ms = if admitted_update { ENGINE_MOVEMENT_UPDATE_MS } else { self.movement_elapsed_ms + delta_ms };
        while self.movement_elapsed_ms >= ENGINE_MOVEMENT_UPDATE_MS {
            self.movement_elapsed_ms -= ENGINE_MOVEMENT_UPDATE_MS;
            if self.ordinary_combat_support == OrdinaryCombatSupport::Ready {
                if let Err(reason) = self.rebuild_combat_occupancy() {
                    self.ordinary_combat_support = reason;
                    self.combat_events.push_back(EngineCombatEvent::Unsupported(reason));
                }
            }
            if self.attack_data.is_some() {
                self.advance_attack_update(manual, &mut resolve);
            } else if manual && self.attack_timer_ms == 0 {
                self.advance_cardinal_movement();
            }
            if self.ordinary_combat_support == OrdinaryCombatSupport::Ready {
                if let Err(reason) = self.advance_ordinary_mobs() {
                    self.ordinary_combat_support = reason;
                    self.combat_events.push_back(EngineCombatEvent::Unsupported(reason));
                }
                if let Err(reason) = self.advance_ordinary_mob_deaths() {
                    self.ordinary_combat_support = reason;
                    self.combat_events.push_back(EngineCombatEvent::Unsupported(reason));
                }
            }
            self.attack_pulse = false;
            self.finalize_direction_input();
        }
        if manual { self.advance_player(delta_ms); }
        self.refresh_player_runtime_layer();
    }

    fn cardinal_input(input: EngineInput) -> Option<PlayerDirection> {
        match (input.x, input.y) {
            (x, 0.0) if x > 0.01 => Some(PlayerDirection::East),
            (x, 0.0) if x < -0.01 => Some(PlayerDirection::West),
            (0.0, y) if y > 0.01 => Some(PlayerDirection::South),
            (0.0, y) if y < -0.01 => Some(PlayerDirection::North),
            _ => None,
        }
    }

    pub fn set_direction_input_at(&mut self, x: f32, y: f32, timestamp_ms: u64) {
        let input = EngineInput::normalized(x, y);
        let physical = self.direction_press.physical;
        let direction = Self::cardinal_input(input);
        self.direction_press.physical = input;
        if input.magnitude() <= 0.01 {
            if physical.magnitude() <= 0.01 { return; }
            if self.direction_press.press_since_update {
                self.direction_press.deferred_release = true;
            } else {
                self.release_direction_input();
            }
        } else if let Some(direction) = direction {
            if Self::cardinal_input(physical) == Some(direction) { return; }
            self.attack_pulse = false;
            self.direction_press.press_since_update = true;
            if self.direction_press.key_state == 0
                && self.direction_press.released == Some(direction)
                && !self.direction_press.double_press
                && self.direction_press.last_press_ms.is_some_and(|last| timestamp_ms.checked_sub(last).is_some_and(|elapsed| elapsed < 600)) {
                self.direction_press.double_press = true;
            }
            self.direction_press.last_press_ms = Some(timestamp_ms);
            self.direction_press.key_state = if self.direction_press.key_state == 0 { 1 } else { 2 };
            self.direction_press.held = Some(direction);
            self.input = input;
        } else {
            self.direction_press.last_press_ms = None;
            self.direction_press.released = None;
            self.direction_press.held = None;
            self.direction_press.key_state = 0;
            self.input = input;
        }
    }

    pub fn cancel_direction_input(&mut self) {
        self.attack_physical = false;
        self.attack_pulse = false;
        self.attack_state.pending = false;
        self.direction_press = DirectionPressState::default();
        self.input = EngineInput::default();
    }

    fn release_direction_input(&mut self) {
        self.direction_press.released = self.direction_press.held.take();
        self.direction_press.key_state = 0;
        self.input = EngineInput::default();
    }

    fn finalize_direction_input(&mut self) {
        if self.direction_press.key_state == 1 { self.direction_press.key_state = 2; }
        if self.direction_press.double_press { self.direction_press.last_press_ms = None; }
        self.direction_press.double_press = false;
        self.direction_press.press_since_update = false;
        if self.direction_press.deferred_release {
            self.direction_press.deferred_release = false;
            self.release_direction_input();
        }
    }

    pub fn player_movement_state(&self) -> PlayerMovementState { self.player_movement }

    pub fn set_player_movement_tier(&mut self, tier: u8) -> bool {
        if crate::map_navigation::movement_step_pattern(tier).is_none() { return false; }
        self.player_movement_tier = tier;
        self.player_movement.step = 0;
        true
    }

    pub fn set_player_movement_shift(&mut self, shift: u8) { self.player_movement_shift = shift; }

    pub fn set_player_dash_blocked(&mut self, blocked: bool) { self.player_dash_blocked = blocked; }

    fn movement_cell_clear(&self, point: WorldPoint) -> bool {
        if let Some(map) = &self.map {
            let cell = crate::map_navigation::CellCoordinate { x: (point.x / 16.0) as usize, y: (point.y / 16.0) as usize };
            point.x >= 0.0 && point.y >= 0.0 && cell.x < map.width() && cell.y < map.height()
                && !self.map_footprint.as_ref().is_some_and(|footprint| footprint.is_occupied(cell))
        } else {
            point.x >= 12.0 && point.y >= 12.0 && point.x <= self.world_width && point.y <= self.world_height
        }
    }

    pub fn actor_map_attribute(&self, selector: u32) -> u8 {
        let Some(actor) = self.actor(selector) else { return 1; };
        self.map.as_ref().and_then(|map| map.cell(0, (actor.position.x / 16.0) as usize,
            (actor.position.y / 16.0) as usize)).map_or(1, |cell| cell.attribute())
    }

    pub fn player_map_attribute(&self) -> u8 {
        self.map.as_ref().and_then(|map| map.cell(0, (self.player_x / 16.0) as usize, (self.player_y / 16.0) as usize)).map_or(1, |cell| cell.attribute())
    }

    fn cardinal_destination(&self, direction: PlayerDirection, distance: u8) -> WorldPoint {
        let distance = f32::from(distance);
        match direction {
            PlayerDirection::North => WorldPoint::new(self.player_x, self.player_y - distance),
            PlayerDirection::East => WorldPoint::new(self.player_x + distance, self.player_y),
            PlayerDirection::South => WorldPoint::new(self.player_x, self.player_y + distance),
            PlayerDirection::West => WorldPoint::new(self.player_x - distance, self.player_y),
            _ => WorldPoint::new(self.player_x, self.player_y),
        }
    }

    fn begin_cardinal_movement(&mut self, direction: PlayerDirection, dash: bool) -> bool {
        if dash {
            if self.player_movement.dash {
                self.player_movement.dash = false;
                self.player_movement.pending_dash = false;
                return false;
            }
            let attribute = self.player_map_attribute();
            if self.player_dash_blocked || crate::map_navigation::ice_attribute(attribute) || attribute & 0x25 == 4 { return false; }
        }
        let mut remaining = 0;
        for distance in (16..=if dash { 64 } else { 16 }).step_by(16) {
            if !self.movement_cell_clear(self.cardinal_destination(direction, distance)) { break; }
            remaining = distance;
        }
        self.player_direction = direction;
        if remaining == 0 {
            if dash {
                self.player_movement.dash = false;
                self.player_movement.pending_dash = false;
            }
            self.push_event(EngineEvent::Collision { x: self.player_x, y: self.player_y });
            return false;
        }
        self.player_movement.direction = Some(direction);
        self.player_movement.remaining = remaining;
        self.player_movement.dash = dash;
        if dash { self.player_movement.pending_dash = false; }
        self.step_cardinal_movement();
        true
    }

    fn step_cardinal_movement(&mut self) {
        let Some(direction) = self.player_movement.direction else { return; };
        if self.player_movement.remaining == 0 {
            let pending = self.player_movement.pending_dash;
            let dash = self.player_movement.dash;
            self.player_movement = PlayerMovementState { pending_dash: pending, dash: pending && dash, ..PlayerMovementState::default() };
            if pending { self.begin_cardinal_movement(direction, true); }
            return;
        }
        let amount = if self.player_movement.dash { 16 } else {
            let pattern = crate::map_navigation::movement_step_pattern(self.player_movement_tier).unwrap();
            let amount = pattern[self.player_movement.step as usize];
            self.player_movement.step = crate::map_navigation::next_movement_step(self.player_movement_tier, self.player_movement.step).unwrap();
            amount
        };
        let mut amount = amount.checked_shr(u32::from(self.player_movement_shift)).unwrap_or(0).max(1);
        if self.player_map_attribute() & 0x25 == 4 { amount = 4; }
        let step = self.player_movement.remaining.min(amount).min(16);
        let position = self.cardinal_destination(direction, step);
        if !self.movement_cell_clear(position) {
            self.player_movement.remaining = 0;
            self.push_event(EngineEvent::Collision { x: self.player_x, y: self.player_y });
            return;
        }
        self.player_x = position.x;
        self.player_y = position.y;
        self.player_movement.remaining -= step;
    }

    fn advance_cardinal_movement(&mut self) {
        self.step_cardinal_movement();
        self.dispatch_cardinal_movement();
    }

    fn dispatch_cardinal_movement(&mut self) {
        let Some(direction) = self.direction_press.held else { return; };
        if self.player_movement.direction.is_some() {
            if self.direction_press.double_press { self.player_movement.pending_dash = true; }
            return;
        }
        let dash_direction = if self.direction_press.key_state == 1 { direction } else { self.player_direction };
        if self.direction_press.double_press && self.begin_cardinal_movement(dash_direction, true) { return; }
        self.begin_cardinal_movement(direction, false);
    }

    fn advance_player(&mut self, delta_ms: u32) {
        let diagonal_unproven = self.input.x != 0.0 && self.input.y != 0.0;
        let moving = self.player_movement.direction.is_some() || self.input.magnitude() > 0.01;
        let next_motion = if if self.attack_data.is_some() { self.attack_state.basic_active } else { self.attack_timer_ms > 0 } {
            PlayerMotion::Attack
        } else if moving {
            PlayerMotion::Walk
        } else {
            PlayerMotion::Idle
        };
        if next_motion != self.player_motion {
            self.player_motion = next_motion;
            self.player_cursor.reset();
            self.walk_phase_ms = 0;
            self.push_event(EngineEvent::MotionChanged {
                motion: next_motion,
            });
        }

        if diagonal_unproven && self.player_movement.direction.is_none() {
            self.player_direction = PlayerDirection::from_vector(self.input.x, self.input.y);
        }

        if next_motion == PlayerMotion::Walk && diagonal_unproven && self.player_movement.direction.is_none() {
            let velocity = WorldPoint::new(
                self.input.x * ENGINE_WALK_SPEED_PX_PER_S,
                self.input.y * ENGINE_WALK_SPEED_PX_PER_S,
            );
            let seconds = delta_ms as f32 / 1000.0;
            let position = WorldPoint::new(self.player_x, self.player_y);
            if let Some(footprint) = &self.map_footprint {
                let step = footprint.step(position, velocity, seconds, ENGINE_PLAYER_RADIUS_PX);
                self.player_x = step.position.x;
                self.player_y = step.position.y;
                if step.collided() {
                    self.push_event(EngineEvent::Collision {
                        x: self.player_x,
                        y: self.player_y,
                    });
                }
            } else {
                let candidate = WorldPoint::new(
                    position.x + velocity.x * seconds,
                    position.y + velocity.y * seconds,
                );
                let max_x = (self.world_width - ENGINE_PLAYER_RADIUS_PX).max(12.0);
                let max_y = (self.world_height - ENGINE_PLAYER_RADIUS_PX).max(12.0);
                let clamped = WorldPoint::new(
                    candidate.x.clamp(12.0, max_x),
                    candidate.y.clamp(12.0, max_y),
                );
                if clamped != candidate {
                    self.push_event(EngineEvent::Collision {
                        x: clamped.x,
                        y: clamped.y,
                    });
                }
                self.player_x = clamped.x;
                self.player_y = clamped.y;
            }
        }
        if next_motion == PlayerMotion::Walk {
            self.walk_phase_ms = self.walk_phase_ms.saturating_add(delta_ms);
            if self.walk_phase_ms >= ENGINE_WALK_FRAME_PERIOD_MS {
                self.walk_phase_ms %= ENGINE_WALK_FRAME_PERIOD_MS;
                self.player_cursor.advance(self.walk_frame_count);
            }
        }
    }

    fn advance_script(&mut self, delta_ms: u32) {
        let (script_len, finished_before, script_active) = match &self.script {
            Some(script) => (script.program.instructions().len(), script.finished, true),
            None => (0, true, false),
        };
        if !script_active || finished_before {
            return;
        }
        let script = self.script.as_mut().expect("script active");
        script.elapsed_ms = script.elapsed_ms.saturating_add(delta_ms);
        let mut completions: Vec<(u32, bool)> = Vec::new();
        let mut completed = false;
        while script.elapsed_ms >= ENGINE_SCRIPT_STEP_MS {
            script.elapsed_ms -= ENGINE_SCRIPT_STEP_MS;
            script.pc += 1;
            let finished = script.pc >= script_len;
            if finished {
                script.pc = script_len;
                script.finished = true;
                completed = true;
            }
            completions.push((script.pc as u32, finished));
            if finished {
                break;
            }
        }
        if completed {
            self.script_suppression = false;
        }
        for (pc, finished) in completions {
            self.push_event(if finished {
                EngineEvent::ScriptFinished { pc }
            } else {
                EngineEvent::ScriptStepped { pc }
            });
        }
    }

    pub fn snapshot(&self) -> EngineSnapshot {
        EngineSnapshot {
            screen: self.screen as u32,
            clock_ms: self.clock_ms,
            attack_timer_ms: self.attack_timer_ms,
            player_x: self.player_x,
            player_y: self.player_y,
            input_x: self.input.x,
            input_y: self.input.y,
            motion: self.player_motion as u32,
            direction: direction_index(self.player_direction),
            motion_frame: self.player_cursor.frame() as u32,
            walk_phase_ms: self.walk_phase_ms,
            world_width: self.world_width,
            world_height: self.world_height,
            has_map: u32::from(self.map.is_some()),
            map_id: self.loaded_map_id().map(u32::from).unwrap_or(0),
            entity_count: self.entities.live_count() as u32,
            has_script: u32::from(self.script.is_some()),
            script_pc: self.script_pc().map(|pc| pc as u32).unwrap_or(0),
            script_len: self.script_instruction_count() as u32,
        }
    }

    pub fn save_bytes(&self) -> Vec<u8> {
        let mut bytes = Vec::with_capacity(160);
        bytes.extend_from_slice(b"Z3NE");
        bytes.extend_from_slice(&(if self.player_resources.is_some() { 6u16 } else if self.player_inventory.is_some() { 4u16 } else if self.player_reward_balances.is_some() { 3u16 } else if self.player_level.is_some() { 2u16 } else { 1u16 }).to_le_bytes());
        bytes.extend_from_slice(&0u16.to_le_bytes());
        bytes.extend_from_slice(&(self.screen as u32).to_le_bytes());
        bytes.extend_from_slice(&self.clock_ms.to_le_bytes());
        bytes.extend_from_slice(&self.attack_timer_ms.to_le_bytes());
        bytes.extend_from_slice(&self.player_x.to_le_bytes());
        bytes.extend_from_slice(&self.player_y.to_le_bytes());
        bytes.extend_from_slice(&(self.player_motion as u32).to_le_bytes());
        bytes.extend_from_slice(&direction_index(self.player_direction).to_le_bytes());
        bytes.extend_from_slice(&(self.player_cursor.frame() as u32).to_le_bytes());
        bytes.extend_from_slice(&self.input.x.to_le_bytes());
        bytes.extend_from_slice(&self.input.y.to_le_bytes());
        bytes.extend_from_slice(&self.world_width.to_le_bytes());
        bytes.extend_from_slice(&self.world_height.to_le_bytes());
        bytes.extend_from_slice(&u32::from(self.map.is_some()).to_le_bytes());
        bytes.extend_from_slice(
            &self
                .loaded_map_id()
                .map(u32::from)
                .unwrap_or(0)
                .to_le_bytes(),
        );
        bytes.extend_from_slice(&(self.idle_frame_count as u32).to_le_bytes());
        bytes.extend_from_slice(&(self.walk_frame_count as u32).to_le_bytes());
        bytes.extend_from_slice(&(self.attack_frame_count as u32).to_le_bytes());
        bytes.extend_from_slice(&(self.entities.live_count() as u32).to_le_bytes());
        for handle in self.entities.handles() {
            let entity = self
                .entities
                .get(handle)
                .expect("live handle from store enumeration");
            bytes.extend_from_slice(&handle.raw().to_le_bytes());
            bytes.extend_from_slice(&entity.x.to_le_bytes());
            bytes.extend_from_slice(&entity.y.to_le_bytes());
            bytes.extend_from_slice(&(entity.motion as u32).to_le_bytes());
            bytes.extend_from_slice(&direction_index(entity.direction).to_le_bytes());
            bytes.extend_from_slice(&(entity.cursor.frame() as u32).to_le_bytes());
        }
        match &self.script {
            Some(script) => {
                bytes.extend_from_slice(&1u32.to_le_bytes());
                bytes.extend_from_slice(&(script.pc as u32).to_le_bytes());
                bytes
                    .extend_from_slice(&(script.program.instructions().len() as u32).to_le_bytes());
                bytes.extend_from_slice(&script.elapsed_ms.to_le_bytes());
                bytes.extend_from_slice(&u32::from(script.finished).to_le_bytes());
            }
            None => bytes.extend_from_slice(&0u32.to_le_bytes()),
        }
        if let Some(level) = self.player_level { bytes.extend_from_slice(&u32::from(level).to_le_bytes()); }
        if let Some((experience, money)) = self.player_reward_balances {
            bytes.extend_from_slice(&experience.to_le_bytes());
            bytes.extend_from_slice(&money.to_le_bytes());
        }
        if let Some(inventory) = &self.player_inventory {
            let payload = inventory.save_bytes();
            bytes.extend_from_slice(&(payload.len() as u32).to_le_bytes());
            bytes.extend_from_slice(&payload);
        }
        if let Some(state) = self.player_resources.as_ref() {
            bytes.extend_from_slice(&(PlayerResourceContext::OrdinaryNoTitleNoSkills as u32).to_le_bytes());
            bytes.extend_from_slice(&u32::from(state.class).to_le_bytes());
            for attribute in state.base_attributes { bytes.extend_from_slice(&attribute.to_le_bytes()); }
            for value in [state.character.hp(), state.character.max_hp(), state.character.sp(), state.character.max_sp()] {
                bytes.extend_from_slice(&value.to_le_bytes());
            }
            bytes.extend_from_slice(&state.awarded_stat_points.to_le_bytes());
            bytes.extend_from_slice(&state.awarded_skill_points.to_le_bytes());
            bytes.extend_from_slice(&(self.visited_maps.len() as u16).to_le_bytes());
            for map_id in &self.visited_maps {
                bytes.extend_from_slice(&map_id.to_le_bytes());
            }
        }
        let checksum = save_checksum(&bytes);
        bytes.extend_from_slice(&checksum.to_le_bytes());
        bytes
    }

    pub fn load_bytes(&mut self, bytes: &[u8]) -> bool {
        if bytes.len() < 24 || &bytes[0..4] != b"Z3NE" {
            return false;
        }
        let version = u16::from_le_bytes(bytes[4..6].try_into().expect("version slice"));
        if !matches!(version, 1 | 2 | 3 | 4 | 5 | 6) {
            return false;
        }
        let checksum_offset = bytes.len() - 4;
        if u32::from_le_bytes(bytes[checksum_offset..].try_into().expect("checksum slice"))
            != save_checksum(&bytes[..checksum_offset])
        {
            return false;
        }
        let mut cursor = 8usize;
        macro_rules! read_u32 {
            () => {{
                if cursor + 4 > checksum_offset {
                    return false;
                }
                let value =
                    u32::from_le_bytes(bytes[cursor..cursor + 4].try_into().expect("u32 slice"));
                cursor += 4;
                value
            }};
        }
        macro_rules! read_f32 {
            () => {
                f32::from_bits(read_u32!())
            };
        }
        let screen_raw = read_u32!();
        let Some(screen) = decode_screen(screen_raw) else {
            return false;
        };
        let clock_ms = read_u32!();
        let attack_timer_ms = read_u32!();
        let player_x = read_f32!();
        let player_y = read_f32!();
        let Some(motion) = decode_motion(read_u32!()) else {
            return false;
        };
        let Some(direction) = decode_direction(read_u32!()) else {
            return false;
        };
        let frame = read_u32!();
        let _input_x = read_f32!();
        let _input_y = read_f32!();
        let world_width = read_f32!();
        let world_height = read_f32!();
        if !world_width.is_finite() || !world_height.is_finite()
            || world_width <= 0.0 || world_height <= 0.0
        {
            return false;
        }
        let has_map = read_u32!();
        let map_id = read_u32!();
        let idle_frames = read_u32!();
        let walk_frames = read_u32!();
        let attack_frames = read_u32!();
        let entity_count = read_u32!();
        if has_map > 1 || map_id > u32::from(u16::MAX) {
            return false;
        }
        if has_map == 1 && self.loaded_map_id() != Some(map_id as u16) {
            return false;
        }
        if has_map == 0 && self.map.is_some() {
            return false;
        }
        if entity_count as usize > ENGINE_MAX_ENTITIES {
            return false;
        }
        let mut restored_entities = Vec::with_capacity(entity_count as usize);
        let mut last_entity_index: Option<usize> = None;
        for _ in 0..entity_count {
            let handle_raw = read_u32!();
            let entity_x = read_f32!();
            let entity_y = read_f32!();
            let Some(entity_motion) = decode_motion(read_u32!()) else {
                return false;
            };
            let Some(entity_direction) = decode_direction(read_u32!()) else {
                return false;
            };
            let entity_frame = read_u32!();
            if !entity_x.is_finite() || !entity_y.is_finite() {
                return false;
            }
            let handle = EntityHandle::from_raw(handle_raw);
            let entity_index = handle.index();
            if last_entity_index.is_some_and(|previous| entity_index <= previous) {
                return false;
            }
            last_entity_index = Some(entity_index);
            let entity = EngineEntity {
                x: entity_x,
                y: entity_y,
                motion: entity_motion,
                direction: entity_direction,
                cursor: restore_cursor(
                    entity_frame,
                    frame_count_for(
                        entity_motion,
                        idle_frames as usize,
                        walk_frames as usize,
                        attack_frames as usize,
                    ),
                ),
            };
            restored_entities.push((handle, entity));
        }
        let mut restored_script: Option<(usize, u32, bool)> = None;
        let has_script = read_u32!();
        if has_script > 1 {
            return false;
        }
        if has_script == 0 && self.script.is_some() {
            return false;
        }
        if has_script == 1 {
            let script_pc = read_u32!();
            let script_len = read_u32!();
            let script_elapsed = read_u32!();
            let script_finished = read_u32!();
            let Some(current) = self.script.as_ref() else {
                return false;
            };
            if current.program.instructions().len() != script_len as usize
                || script_pc as usize > script_len as usize
                || script_finished > 1
            {
                return false;
            }
            restored_script = Some((script_pc as usize, script_elapsed, script_finished == 1));
        }
        let player_level = if version >= 2 {
            let level = read_u32!();
            if !(1..=99).contains(&level) { return false; }
            Some(level as u8)
        } else { None };
        let player_reward_balances = if version >= 3 {
            let experience = read_u32!();
            let money = read_u32!();
            if money > 999_999_999 { return false; }
            Some((experience, money))
        } else { None };
        let player_inventory = if version >= 4 {
            let length = read_u32!() as usize;
            let Some(end) = cursor.checked_add(length).filter(|end| *end <= checksum_offset) else { return false; };
            let Some(table) = self.item_table.as_ref() else { return false; };
            let Some(inventory) = crate::inventory::PlayerInventory::from_save(&bytes[cursor..end], &crate::inventory::ItemCatalog::new(table)) else { return false; };
            cursor = end;
            Some(inventory)
        } else { None };
        let player_resources = if version >= 5 {
            if read_u32!() != PlayerResourceContext::OrdinaryNoTitleNoSkills as u32 { return false; }
            let class = read_u32!();
            if class >= 4 { return false; }
            let mut attributes = [0; 4];
            for attribute in &mut attributes { *attribute = read_u32!() as i32; }
            let hp = read_u32!() as i32;
            let max_hp = read_u32!() as i32;
            let sp = read_u32!() as i32;
            let max_sp = read_u32!() as i32;
            let awarded_stat_points = read_u32!();
            let awarded_skill_points = read_u32!();
            let Some((new, up)) = self.player_stat_tables.as_ref() else { return false; };
            let Some(base) = new.base_stats(class as usize) else { return false; };
            for attribute in 0..4 {
                let Some(growth) = new.base_stat_growth(class as usize, attribute, 1, player_level.unwrap()) else { return false; };
                if attributes[attribute] < i32::from(base[attribute]) + i32::from(growth) { return false; }
            }
            let caps = Self::resource_caps(class as u8, attributes, up, self.item_table.as_ref(), player_inventory.as_ref());
            if caps != Some((max_hp, max_sp)) || hp < 0 || hp > max_hp || sp < 0 || sp > max_sp { return false; }
            let levels = u32::from(player_level.unwrap() - 1);
            if awarded_stat_points != levels * 6 || awarded_skill_points != levels * 2 { return false; }
            let mut character = crate::combat::CharacterCombatState::new(0, max_hp, max_sp);
            character.set_hp(hp);
            character.set_sp(sp);
            Some(LivePlayerResources { class: class as u8, base_attributes: attributes, character, awarded_stat_points, awarded_skill_points })
        } else { None };
        let restored_visited = if version >= 6 {
            if cursor + 2 > checksum_offset { return false; }
            let visited_count = u16::from_le_bytes(bytes[cursor..cursor + 2].try_into().expect("visited count slice")) as usize;
            cursor += 2;
            if visited_count > 256 { return false; }
            let mut visited = std::collections::BTreeSet::new();
            for _ in 0..visited_count {
                if cursor + 2 > checksum_offset { return false; }
                let map_id = u16::from_le_bytes(bytes[cursor..cursor + 2].try_into().expect("visited map slice"));
                cursor += 2;
                visited.insert(map_id);
            }
            Some(visited)
        } else { None };
        if cursor != checksum_offset {
            return false;
        }
        if !player_x.is_finite() || !player_y.is_finite() {
            return false;
        }
        self.invalidate_script_actor_identities();
        self.player_level = player_level;
        self.player_reward_balances = player_reward_balances;
        self.player_inventory = player_inventory;
        self.inventory_initialization_pending = false;
        self.resource_initialization_pending = false;
        self.fresh_inventory_class = None;
        self.player_resources = player_resources;
        self.visited_maps = restored_visited.unwrap_or_else(|| {
            (has_map == 1).then_some(map_id as u16).into_iter().collect()
        });
        self.script_suppression = false;
        self.screen = screen;
        self.clock_ms = clock_ms;
        self.attack_timer_ms = attack_timer_ms;
        self.player_x = player_x;
        self.player_y = player_y;
        self.player_runtime_layer = 1;
        self.refresh_player_runtime_layer();
        self.player_motion = motion;
        self.player_direction = direction;
        self.player_cursor = restore_cursor(
            frame,
            frame_count_for(
                motion,
                idle_frames as usize,
                walk_frames as usize,
                attack_frames as usize,
            ),
        );
        self.cancel_direction_input();
        self.player_movement = PlayerMovementState::default();
        self.movement_elapsed_ms = 0;
        self.reset_player_attack();
        self.fresh_normal_combat_eligible = false;
        self.ordinary_combat_support = OrdinaryCombatSupport::UnsupportedRestore;
        self.mobs.clear();
        self.combat_events.clear();
        self.kill_pending = Default::default();
        self.ordinary_fairy_present = None;
        self.fairy_progression = None;
        self.fairy_quest_six_state = None;
        self.fairy_kill_results.clear();
        self.combat_viewport = None;
        self.world_width = world_width;
        self.world_height = world_height;
        self.idle_frame_count = idle_frames as usize;
        self.walk_frame_count = walk_frames as usize;
        self.attack_frame_count = attack_frames as usize;
        self.entities.restore_entries(&restored_entities);
        if let Some((script_pc, script_elapsed, script_finished)) = restored_script {
            if let Some(script) = self.script.as_mut() {
                script.pc = script_pc;
                script.elapsed_ms = script_elapsed;
                script.finished = script_finished;
            }
        }
        self.events.clear();
        true
    }
}

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EngineSnapshot {
    pub screen: u32,
    pub clock_ms: u32,
    pub attack_timer_ms: u32,
    pub player_x: f32,
    pub player_y: f32,
    pub input_x: f32,
    pub input_y: f32,
    pub motion: u32,
    pub direction: u32,
    pub motion_frame: u32,
    pub walk_phase_ms: u32,
    pub world_width: f32,
    pub world_height: f32,
    pub has_map: u32,
    pub map_id: u32,
    pub entity_count: u32,
    pub has_script: u32,
    pub script_pc: u32,
    pub script_len: u32,
}

fn frame_count_for(motion: PlayerMotion, idle: usize, walk: usize, attack: usize) -> usize {
    match motion {
        PlayerMotion::Idle => idle,
        PlayerMotion::Walk => walk,
        PlayerMotion::Attack => attack,
    }
}

fn restore_cursor(frame: u32, frame_count: usize) -> PlayerAnimationCursor {
    PlayerAnimationCursor::restored(frame as usize, frame_count)
}

fn decode_screen(raw: u32) -> Option<EngineScreen> {
    match raw {
        0 => Some(EngineScreen::Title),
        1 => Some(EngineScreen::Menu),
        2 => Some(EngineScreen::Intro),
        3 => Some(EngineScreen::Gameplay),
        _ => None,
    }
}

fn decode_motion(raw: u32) -> Option<PlayerMotion> {
    match raw {
        0 => Some(PlayerMotion::Idle),
        1 => Some(PlayerMotion::Walk),
        2 => Some(PlayerMotion::Attack),
        _ => None,
    }
}

fn direction_index(direction: PlayerDirection) -> u32 {
    match direction {
        PlayerDirection::East => 0,
        PlayerDirection::NorthEast => 1,
        PlayerDirection::North => 2,
        PlayerDirection::NorthWest => 3,
        PlayerDirection::West => 4,
        PlayerDirection::SouthWest => 5,
        PlayerDirection::South => 6,
        PlayerDirection::SouthEast => 7,
    }
}

fn decode_direction(raw: u32) -> Option<PlayerDirection> {
    match raw {
        0 => Some(PlayerDirection::East),
        1 => Some(PlayerDirection::NorthEast),
        2 => Some(PlayerDirection::North),
        3 => Some(PlayerDirection::NorthWest),
        4 => Some(PlayerDirection::West),
        5 => Some(PlayerDirection::SouthWest),
        6 => Some(PlayerDirection::South),
        7 => Some(PlayerDirection::SouthEast),
        _ => None,
    }
}

fn save_checksum(bytes: &[u8]) -> u32 {
    bytes.iter().fold(0x811c9dc5u32, |hash, byte| {
        hash.wrapping_mul(16_777_619) ^ u32::from(*byte)
    })
}

#[cfg(test)]
mod ordinary_death_movement_tests {
    use super::OrdinaryReactionMovement;

    fn movement_fixture() -> (super::NativeEngine, usize, i32, i32) {
        use super::*;
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../build/evidence/guest-package/Payload/zenonia3.app");
        let read = |path: &str| std::fs::read(root.join(path)).unwrap();
        let mut engine = NativeEngine::new();
        engine.load_map(&read("map/002.zt1"), 2).unwrap();
        engine.load_ordinary_combat_tables(&read("data/XlsChar.zt1"), &read("XlsBalance.zt1"), &read("data/XlsMap.zt1")).unwrap();
        for id in [1, 2] { engine.load_mob_animation(id, &read(&format!("char/{id:03}.pzx"))).unwrap(); }
        engine.player_level = Some(1);
        engine.rebuild_ordinary_mobs().unwrap();
        let index = engine.mobs.iter().position(Option::is_some).unwrap();
        let map = engine.map.as_ref().unwrap();
        let (x, y) = (4..map.height()-4).flat_map(|y| (3..map.width()-3).map(move |x| (x, y)))
            .find(|&(x, y)| (y-3..=y+3).all(|cy| (x..=x+2).all(|cx| map.cell(0, cx, cy).is_some_and(|cell| {
                let a = cell.attribute(); a & 0xc1 == 0 && a & 0x19 != 0x10 && a & 0x25 != 4
            })))).unwrap();
        engine.combat_occupancy = vec![None; map.width() * map.height()];
        for attribute in &mut engine.combat_map_attributes { *attribute &= !0xc0; }
        let actor = engine.npcs[index].as_mut().unwrap();
        actor.set_cell(x as u32, y as u32);
        actor.runtime_layer = 1;
        actor.height = 0;
        engine.mobs[index].as_mut().unwrap().last_attack_direction = 0;
        engine.player_x = x as f32 * 16.0 + 8.0;
        engine.player_y = (y + 3) as f32 * 16.0 + 8.0;
        (engine, index, x as i32, y as i32)
    }

    #[test]
    fn quest_readiness_disables_updates_and_clears_reserved_footprint() {
        use super::*;
        let (mut engine, index, x, y) = movement_fixture();
        engine.player_resources = Some(LivePlayerResources { class: 0, base_attributes: [1; 4],
            character: crate::combat::CharacterCombatState::new(0, 100, 100), awarded_stat_points: 0, awarded_skill_points: 0 });
        engine.ordinary_combat_support = OrdinaryCombatSupport::Ready;
        engine.ordinary_fairy_present = Some(false);
        for other in 0..engine.mobs.len() {
            if other != index && engine.mobs[other].is_some() {
                engine.mobs[other] = None;
                engine.npcs[other] = None;
            }
        }
        let mob = engine.mobs[index].as_mut().unwrap();
        mob.death_movement = Some(OrdinaryReactionMovement { direction: 1, remaining: 16, slowdown: 0,
            speed: 8, origin: [x, y], reservation_cells: 1 });
        mob.reserved_cell = None;
        let before = engine.combat_map_attributes.clone();
        assert!(!engine.apply_ordinary_quest_ready_feedback());
        assert_eq!(engine.combat_map_attributes, before);
        assert!(engine.npcs[index].as_ref().unwrap().visible);
        assert!(!engine.quest_ready_feedback());
        engine.mobs[index].as_mut().unwrap().reserved_cell = Some([x + 1, y]);
        let map = engine.map.as_ref().unwrap();
        write_combat_footprint(map, &mut engine.combat_map_attributes, &mut engine.combat_occupancy,
            [x, y], [1, 1], index as u32 + 1, true);
        write_combat_footprint(map, &mut engine.combat_map_attributes, &mut engine.combat_occupancy,
            [x + 1, y], [1, 1], index as u32 + 1, true);
        let current_cell = y as usize * map.width() + x as usize;
        let reserved_cell = current_cell + 1;
        let seed = engine.gameplay_rng.seed();
        assert!(engine.apply_ordinary_quest_ready_feedback());
        assert!(engine.quest_ready_feedback());
        assert!(!engine.npcs[index].as_ref().unwrap().visible);
        assert!(!engine.mobs[index].as_ref().unwrap().update_enabled);
        assert_eq!(engine.combat_map_attributes[reserved_cell] & 0x80, 0);
        assert_eq!(engine.combat_occupancy[reserved_cell], None);
        assert_ne!(engine.combat_map_attributes[current_cell] & 0x80, 0);
        let position = engine.npcs[index].as_ref().unwrap().position;
        engine.advance_ordinary_mob_deaths().unwrap();
        assert_eq!(engine.npcs[index].as_ref().unwrap().position, position);
        assert_eq!(engine.mobs[index].as_ref().unwrap().death_movement.unwrap().remaining, 16);
        assert_eq!(engine.gameplay_rng.seed(), seed);
    }

    #[test]
    fn live_critical_knock_uses_action_four_and_finishes_without_death() {
        use super::*;
        let (mut engine, index, _, _) = movement_fixture();
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../build/evidence/guest-package/Payload/zenonia3.app");
        let read = |path: &str| std::fs::read(root.join(path)).unwrap();
        engine.load_player_attack_data(&read("data/XlsPCNew.zt1"), &read("data/XlsPCAction.zt1"), &read("pc/000.pza"), 0).unwrap();
        engine.player_resources = Some(LivePlayerResources { class: 0, base_attributes: [1; 4],
            character: crate::combat::CharacterCombatState::new(0, 100, 100), awarded_stat_points: 0, awarded_skill_points: 0 });
        engine.ordinary_fairy_present = Some(true);
        engine.fairy_progression = crate::fairy::FairyProgression::fresh(0);
        engine.fairy_quest_six_state = Some(0);
        let stats = engine.mobs[index].as_ref().unwrap().stats.combat.clone();
        let contact = PlayerAttackContact { id: 1, state: PlayerAttackState { combo: 1, contact_armed: false,
            direction: PlayerDirection::North, ..Default::default() }, shape: 74, target_mode: 0 };
        engine.seed_gameplay_rng(0);
        engine.apply_player_knock(contact, index as u32 + 1, true, &stats).unwrap();
        let mob = engine.mobs[index].as_ref().unwrap();
        assert_eq!((mob.action, mob.reaction_state), (4, 3));
        assert!(mob.character.is_alive());
        assert!(mob.reaction_height > 0);
        assert_eq!(mob.death_movement.unwrap().remaining, 38);
        let mut expected = crate::combat::CombatRng::new(0);
        let magnitude = 5 + expected.roll(3);
        let angle = 20 + expected.roll(6);
        assert_eq!(i32::from(mob.reaction_height), (magnitude * crate::combat::hit_line_sin100(angle) - 98) / 10);
        assert_eq!(engine.gameplay_rng.seed(), expected.seed());
        for _ in 0..20 { engine.advance_ordinary_mob_deaths().unwrap(); }
        let mob = engine.mobs[index].as_ref().unwrap();
        assert_eq!(mob.reaction_state, -1);
        assert_eq!(mob.death.phase(), crate::combat::MobDeathPhase::Living);
        assert!(mob.death_movement.is_none());
        assert_eq!(mob.reaction_height, 0);
    }

    #[test]
    fn trajectory_assigns_height_and_consumes_both_tiny_component_rolls() {
        use super::MobReactionTrajectory;
        use crate::combat::CombatRng;
        let mut rng = CombatRng::new(0);
        let mut trajectory = MobReactionTrajectory { magnitude: 5, angle: 20, time: 0 };
        assert_eq!(trajectory.advance(&mut rng), 7);
        assert_eq!(trajectory.advance(&mut rng), 0);
        assert_eq!(trajectory.magnitude, 0);
        assert_eq!(rng.seed(), 0);
        trajectory = MobReactionTrajectory { magnitude: 1, angle: 89, time: 0 };
        trajectory.advance(&mut rng);
        let mut expected = CombatRng::new(0);
        expected.roll(50);
        expected.roll(50);
        assert_eq!(rng.seed(), expected.seed());
    }

    #[test]
    fn player_reaction_uses_post_contact_latch_and_independent_rates() {
        use super::ordinary_player_reaction;
        use crate::combat::{CombatRng, CombatStat};
        let (engine, _, _, _) = movement_fixture();
        let balance = &engine.ordinary_combat_tables.as_ref().unwrap().balance;
        let mut rng = CombatRng::new(0);
        assert_eq!(ordinary_player_reaction(balance, 0, 1, 3, true, false, CombatStat { base: 0, banks: [0; 4] }, &mut rng), Some(1));
        assert_eq!(ordinary_player_reaction(balance, 0, 1, 3, true, true, CombatStat { base: 0, banks: [0; 4] }, &mut rng), Some(3));
        assert_eq!(rng.seed(), 0);
        for combo in [1, 3, 4] {
            let mut expected = CombatRng::new(0);
            let rate3 = if combo == 1 { 5 } else { 60 };
            let rate2 = match combo { 1 => 0, 3 => 20, _ => 40 };
            let result = if expected.roll(100) + 1 <= rate3 { 3 } else if expected.roll(100) + 1 <= rate2 { 2 } else { 1 };
            rng = CombatRng::new(0);
            assert_eq!(ordinary_player_reaction(balance, 0, combo, 3, false, false, CombatStat { base: 0, banks: [0; 4] }, &mut rng), Some(result));
            assert_eq!(rng.seed(), expected.seed());
        }
    }

    #[test]
    fn zero_receive_resets_reaction_without_clearing_movement_or_animation() {
        let (mut engine, index, _, _) = movement_fixture();
        let mob = engine.mobs[index].as_mut().unwrap();
        mob.ai_type = 4;
        mob.reaction_state = 3;
        mob.action = 3;
        mob.frame = 2;
        mob.animation_complete = false;
        mob.death_movement = Some(OrdinaryReactionMovement { direction: 0, remaining: 7, slowdown: -1, speed: 8, origin: [0, 0], reservation_cells: 0 });
        mob.character.set_status(0x21, true);
        mob.apply_receive_override(-1);
        assert_eq!((mob.ai_type, mob.reaction_state), (1, 3));
        mob.apply_receive_override(0);
        assert_eq!(mob.reaction_state, -1);
        assert_eq!((mob.action, mob.frame, mob.animation_complete), (3, 2, false));
        assert_eq!(mob.death_movement.unwrap().remaining, 7);
    }

    #[test]
    fn occupied_edge_returns_first_pointer_before_layer_filter() {
        let (mut engine, index, x, y) = movement_fixture();
        let others: Vec<_> = engine.npcs.iter().enumerate().filter_map(|(i, a)| (i != index && a.is_some()).then_some(i)).take(2).collect();
        let width = engine.map.as_ref().unwrap().width();
        engine.combat_map_attributes[(y as usize - 1) * width + x as usize] |= 0x80;
        engine.combat_map_attributes[(y as usize - 1) * width + x as usize + 1] |= 0x80;
        engine.combat_occupancy[(y as usize - 1) * width + x as usize] = Some(others[0] as u32 + 1);
        engine.combat_occupancy[(y as usize - 1) * width + x as usize + 1] = Some(others[1] as u32 + 1);
        engine.npcs[others[0]].as_mut().unwrap().runtime_layer = 2;
        engine.npcs[others[1]].as_mut().unwrap().runtime_layer = 1;
        assert!(engine.ordinary_death_plan(index).is_err());
        let origin = engine.npcs[index].as_ref().unwrap().position;
        assert!(engine.set_combat_viewport(super::WorldPoint::new(origin.x, origin.y - 1.0), 0, 0));
        assert_eq!(engine.ordinary_death_plan(index).unwrap().1.remaining, 32);
        engine.npcs[others[0]].as_mut().unwrap().runtime_layer = 1;
        assert_eq!(engine.ordinary_death_plan(index).unwrap().1.remaining, 0);
        engine.combat_occupancy[(y as usize - 1) * width + x as usize] = Some(index as u32 + 1);
        assert_eq!(engine.ordinary_death_plan(index).unwrap().1.remaining, 32);
        engine.set_combat_viewport(super::WorldPoint::new(origin.x, origin.y - 16.0), 0, 0);
        assert_eq!(engine.ordinary_death_plan(index).unwrap().1.remaining, 0);
    }

    #[test]
    fn lethal_hit_during_recoil_preserves_motion_and_finishes_once() {
        use super::*;
        let (mut engine, index, x, y) = movement_fixture();
        engine.player_resources = Some(LivePlayerResources { class: 0, base_attributes: [1; 4],
            character: crate::combat::CharacterCombatState::new(0, 100, 100), awarded_stat_points: 0, awarded_skill_points: 0 });
        engine.ordinary_fairy_present = Some(false);
        let before = engine.npcs[index].as_ref().unwrap().position;
        let mob = engine.mobs[index].as_mut().unwrap();
        mob.action = 3;
        mob.frame = 0;
        mob.frame_counter = 0;
        mob.animation_complete = false;
        mob.reaction_state = 1;
        mob.death_movement = Some(OrdinaryReactionMovement { direction: 0, remaining: 20,
            slowdown: -1, speed: 7, origin: [x, y], reservation_cells: 2 });
        mob.reserved_cell = Some([x, y - 2]);
        mob.death.receive(&mut mob.character, 10000, false, false, &mut engine.gameplay_rng).unwrap();
        engine.advance_ordinary_mob_deaths().unwrap();
        let mob = engine.mobs[index].as_ref().unwrap();
        let movement = mob.death_movement.unwrap();
        assert_eq!(mob.action, 4);
        assert_eq!(mob.reaction_state, 4);
        assert_eq!(movement.remaining, 8);
        assert_eq!(movement.speed, 7);
        assert_eq!(movement.slowdown, -3);
        assert_eq!(movement.origin, [x, y]);
        assert_eq!(mob.reserved_cell, Some([x, y - 2]));
        assert_eq!(engine.npcs[index].as_ref().unwrap().position.y, before.y - 12.0);
        let queued = engine.pending_combat_rewards();
        assert!(queued.0 > 0);
        for _ in 0..40 { engine.advance_ordinary_mob_deaths().unwrap(); }
        assert_eq!(engine.pending_combat_rewards(), queued);
        assert_eq!(engine.mobs[index].as_ref().unwrap().death.phase(), crate::combat::MobDeathPhase::Finalized);
        assert!(!engine.npcs[index].as_ref().unwrap().visible);
        assert_eq!(engine.combat_events.iter().filter(|event| matches!(event, EngineCombatEvent::DeathQueued(_))).count(), 1);
        assert_eq!(engine.combat_events.iter().filter(|event| matches!(event, EngineCombatEvent::DeathFinalized(_))).count(), 1);
    }

    #[test]
    fn fairy_award_is_synchronous_once_and_uses_new_level_even_when_player_exp_blocked() {
        use super::*;
        for player_level in [1, 60] {
            let (mut engine, index, x, y) = movement_fixture();
            engine.player_level = Some(player_level);
            engine.player_resources = Some(LivePlayerResources { class: 0, base_attributes: [1; 4],
                character: crate::combat::CharacterCombatState::new(0, 100, 100), awarded_stat_points: 0, awarded_skill_points: 0 });
            engine.ordinary_fairy_present = Some(true);
            engine.fairy_progression = crate::fairy::FairyProgression::fresh(0);
            engine.fairy_quest_six_state = Some(3);
            engine.fairy_progression.as_mut().unwrap().experience = 5000;
            engine.fairy_progression.as_mut().unwrap().meter = 100;
            engine.set_combat_viewport(WorldPoint::new(x as f32 * 16.0 - 100.0, y as f32 * 16.0 - 100.0), 480, 320);
            let mob = engine.mobs[index].as_mut().unwrap();
            mob.death.receive(&mut mob.character, 10000, false, false, &mut engine.gameplay_rng).unwrap();
            engine.seed_gameplay_rng(0);
            engine.advance_ordinary_mob_deaths().unwrap();
            let award = engine.pop_fairy_kill_progression().unwrap();
            assert!(award.result.level_raised);
            assert_eq!(award.after.level, 2);
            assert_eq!(award.after.experience, 4600 + award.result.experience_input / 3);
            assert_eq!(award.after.meter, 130);
            assert_eq!(award.spawn.slot, index as u32 + 1);
            assert_eq!(engine.mobs[index].as_ref().unwrap().action, 4);
            assert_eq!(engine.mobs[index].as_ref().unwrap().death.phase(), crate::combat::MobDeathPhase::WaitAnimation);
            if player_level == 60 { assert_eq!(engine.pending_combat_rewards().0, 0); }
            else { assert_eq!(award.result.experience_input, (engine.pending_combat_rewards().0 >> 1).max(1)); }
            let balance = &engine.ordinary_combat_tables.as_ref().unwrap().balance;
            let mut expected = crate::combat::CombatRng::new(0);
            expected.roll(i32::from(balance.field_u16(0x18, 0).unwrap()) * 2 + 1);
            assert_eq!(engine.gameplay_rng.seed(), expected.seed());
            for _ in 0..30 { engine.advance_ordinary_mob_deaths().unwrap(); }
            assert!(engine.pop_fairy_kill_progression().is_none());
            assert_eq!(engine.fairy_progression(), Some(award.after));
        }
    }

    #[test]
    fn missing_fairy_meter_context_does_not_consume_death_queue_or_rng() {
        use super::*;
        let (mut engine, index, _, _) = movement_fixture();
        engine.player_resources = Some(LivePlayerResources { class: 0, base_attributes: [1; 4],
            character: crate::combat::CharacterCombatState::new(0, 100, 100), awarded_stat_points: 0, awarded_skill_points: 0 });
        engine.ordinary_fairy_present = Some(true);
        engine.fairy_progression = crate::fairy::FairyProgression::fresh(0);
        let mob = engine.mobs[index].as_mut().unwrap();
        mob.death.receive(&mut mob.character, 10000, false, false, &mut engine.gameplay_rng).unwrap();
        engine.seed_gameplay_rng(0);
        assert_eq!(engine.advance_ordinary_mob_deaths(), Err(OrdinaryCombatSupport::MissingData));
        assert_eq!(engine.gameplay_rng.seed(), 0);
        assert_eq!(engine.pending_combat_rewards(), (0, 0, false));
        assert_eq!(engine.mobs[index].as_ref().unwrap().death.phase(), crate::combat::MobDeathPhase::QueueRewards);
        assert!(engine.pop_fairy_kill_progression().is_none());
        engine.set_fairy_quest_six_state(-1);
        engine.advance_ordinary_mob_deaths().unwrap();
        assert_eq!(engine.fairy_progression().unwrap().meter, 2);
    }

    #[test]
    fn dying_reservations_affect_later_actors_but_raw_bits_outlive_pointer_rebuild() {
        use super::*;
        let (mut engine, first, x, y) = movement_fixture();
        let second = (first+1..engine.mobs.len()).find(|&i| engine.mobs[i].is_some()).unwrap();
        engine.npcs[second].as_mut().unwrap().set_cell((x + 5) as u32, y as u32);
        engine.npcs[second].as_mut().unwrap().runtime_layer = 1;
        engine.npcs[second].as_mut().unwrap().height = 0;
        engine.mobs[first].as_mut().unwrap().last_attack_direction = 1;
        engine.mobs[second].as_mut().unwrap().last_attack_direction = 3;
        for index in [first, second] {
            let mob = engine.mobs[index].as_mut().unwrap();
            mob.death.receive(&mut mob.character, 10000, false, false, &mut engine.gameplay_rng).unwrap();
        }
        engine.player_resources = Some(LivePlayerResources { class: 0, base_attributes: [1; 4],
            character: crate::combat::CharacterCombatState::new(0, 100, 100), awarded_stat_points: 0, awarded_skill_points: 0 });
        engine.ordinary_fairy_present = Some(true);
        engine.fairy_progression = crate::fairy::FairyProgression::fresh(0);
        engine.fairy_quest_six_state = Some(0);
        engine.set_combat_viewport(WorldPoint::new(x as f32 * 16.0 - 100.0, y as f32 * 16.0 - 100.0), 480, 320);
        engine.advance_ordinary_mob_deaths().unwrap();
        assert_eq!(engine.mobs[first].as_ref().unwrap().death_movement.unwrap().remaining, 17);
        assert_eq!(engine.mobs[second].as_ref().unwrap().death_movement.unwrap().remaining, 1);
        let map_width = engine.map.as_ref().unwrap().width();
        let reserved = y as usize * map_width + x as usize + 2;
        assert_eq!(engine.combat_occupancy[reserved], Some(first as u32 + 1));
        assert_ne!(engine.combat_map_attributes[reserved] & 0x80, 0);
        for (i, actor) in engine.npcs.iter_mut().enumerate() {
            if i != first && i != second { if let Some(actor) = actor { actor.set_cell(0, 0); } }
        }
        engine.rebuild_combat_occupancy().unwrap();
        assert_eq!(engine.combat_occupancy[reserved], None);
        assert_ne!(engine.combat_map_attributes[reserved] & 0x80, 0);
    }

    #[test]
    fn larger_arrangement_uses_fifteen_and_subtracts_rounding_discrepancy() {
        let (mut engine, index, x, _) = movement_fixture();
        engine.mobs[index].as_mut().unwrap().last_attack_direction = 1;
        assert_eq!(engine.ordinary_death_plan(index).unwrap().1.remaining, 25);
        engine.npcs[index].as_mut().unwrap().position.x = (x * 16 + 15) as f32;
        assert_eq!(engine.ordinary_death_plan(index).unwrap().1.remaining, 32);
        engine.npcs[index].as_mut().unwrap().position.x = (x * 16) as f32;
        assert_eq!(engine.ordinary_death_plan(index).unwrap().1.remaining, 17);
    }

    #[test]
    fn footprint_facing_keeps_strict_edge_gap_ties() {
        use super::ordinary_facing_gap as gap;
        assert_eq!(gap(10, 12, 2, 1, 30), -1);
        assert_eq!(gap(10, 11, 2, 1, 30), 0);
        assert_eq!(gap(10, 9, 2, 1, 30), 1);
        assert_eq!(gap(10, 12, 1, 1, 30), -2);
        assert_eq!(gap(0, 0, 3, 1, 30), 0);
    }

    #[test]
    fn occupied_viewport_includes_edges_and_uses_signed_extents() {
        use super::ordinary_viewport_contains as inside;
        for (x, y) in [(10, 20), (110, 20), (10, 220), (110, 220)] { assert!(inside([10, 20, 100, 200], x, y)); }
        for (x, y) in [(9, 20), (111, 20), (10, 19), (10, 221)] { assert!(!inside([10, 20, 100, 200], x, y)); }
        assert!(inside([-32768, -10, 20, 20], 32768u16 as i16, 0));
        assert!(!inside([0, 0, -1, 20], 0, 0));
    }

    #[test]
    fn death_movement_uses_signed_slowdown_and_remainder() {
        for (distance, expected) in [(32, vec![8, 7, 6, 5, 4, 2]), (16, vec![8, 7, 1]), (0, vec![])] {
            let mut movement = OrdinaryReactionMovement { direction: 1, remaining: distance, slowdown: 0, speed: 8, origin: [0, 0], reservation_cells: 0 };
            let mut actual = Vec::new();
            while movement.remaining != 0 { actual.push(movement.step()); }
            assert_eq!(actual, expected);
        }
    }
}
