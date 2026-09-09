use crate::tables::XlsPCAction;
use crate::{PzaEntry, PzaResource};

pub const CMV_OBJECT_TYPE_OFFSET: usize = 0x04;
pub const CMV_OBJECT_ACTION_OFFSET: usize = 0x10;
pub const CMV_OBJECT_DEAD_BODY_OFFSET: usize = 0x20;
pub const CMV_OBJECT_ALIVE_OFFSET: usize = 0x24;
pub const CMV_CHARACTER_MOVING_COUNT_OFFSET: usize = 0x4db;
pub const CMV_CHARACTER_HP_OFFSET: usize = 0x4f8;
pub const CMV_CHARACTER_SP_OFFSET: usize = 0x500;
pub const CMV_CHARACTER_DEAD_BODY_OFFSET: usize = 0x688;
pub const CMV_PLAYER_CURRENT_FRAME_HEIGHT_OFFSET: usize = 0x6ba;
pub const CMV_PLAYER_COMBO_OFFSET: usize = 0xce0;
pub const CMV_CRITICAL_ADD_PERCENT: i32 = 100;
pub const CMV_WEAPON_DEFAULT_HIT_RATE: i32 = 0;

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub struct ObjectCombatState {
    object_type: i8,
    object_hp: i16,
    dead_body_state: u8,
    action_id: u32,
}

impl ObjectCombatState {
    pub fn new(object_type: i8, object_hp: i16, dead_body_state: u8) -> Self {
        Self {
            object_type,
            object_hp,
            dead_body_state,
            action_id: 0,
        }
    }

    pub fn object_type(&self) -> i8 {
        self.object_type
    }

    pub fn set_object_type(&mut self, object_type: i8) {
        self.object_type = object_type;
    }

    pub fn object_hp(&self) -> i16 {
        self.object_hp
    }

    pub fn set_object_hp(&mut self, object_hp: i16) {
        self.object_hp = object_hp;
    }

    pub fn is_alive(&self) -> bool {
        self.object_hp != 0
    }

    pub fn kill_myself(&mut self) {
        self.object_hp = 0;
    }

    pub fn dead_body_state(&self) -> u8 {
        self.dead_body_state
    }

    pub fn set_dead_body_state(&mut self, dead_body_state: u8) {
        self.dead_body_state = dead_body_state;
    }

    pub fn is_dead_body(&self) -> bool {
        self.dead_body_state == 0
    }

    pub fn is_battle_object(&self) -> bool {
        matches!(self.object_type, 0 | 1 | 4 | 5 | 12)
    }

    pub fn action_id(&self) -> u32 {
        self.action_id
    }

    pub fn set_action_id(&mut self, action_id: u32) {
        self.action_id = action_id;
    }
}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub struct AnimationCursor {
    frame: usize,
}

impl AnimationCursor {
    pub fn new() -> Self {
        Self { frame: 0 }
    }

    pub fn frame(&self) -> usize {
        self.frame
    }

    pub fn reset(&mut self) {
        self.frame = 0;
    }

    pub fn advance(&mut self, frame_count: usize) -> usize {
        if frame_count == 0 || self.frame >= frame_count.saturating_sub(1) {
            self.frame = 0;
        } else {
            self.frame += 1;
        }
        self.frame
    }
}

impl Default for AnimationCursor {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ActionClip {
    action_table_row: usize,
    pza_action_index: usize,
    action_type: u8,
    sound_id: u8,
    entries: Vec<PzaEntry>,
}

impl ActionClip {
    pub fn from_resources(
        action_table: &XlsPCAction,
        action_table_row: usize,
        pza: &PzaResource,
        pza_action_index: usize,
    ) -> Option<Self> {
        let action = pza.action(pza_action_index)?;
        let entries = (0..action.entry_count())
            .map(|index| action.entry(index).copied())
            .collect::<Option<Vec<_>>>()?;
        Some(Self {
            action_table_row,
            pza_action_index,
            action_type: action_table.action_type(action_table_row)?,
            sound_id: action_table.sound_id(action_table_row)?,
            entries,
        })
    }

    pub fn action_table_row(&self) -> usize {
        self.action_table_row
    }

    pub fn pza_action_index(&self) -> usize {
        self.pza_action_index
    }

    pub fn action_type(&self) -> u8 {
        self.action_type
    }

    pub fn sound_id(&self) -> u8 {
        self.sound_id
    }

    pub fn frame_count(&self) -> usize {
        self.entries.len()
    }

    pub fn frame(&self, index: usize) -> Option<PzaEntry> {
        self.entries.get(index).copied()
    }

    pub fn frame_for(&self, cursor: &AnimationCursor) -> Option<PzaEntry> {
        self.frame(cursor.frame())
    }
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct CharacterCombatState {
    object: ObjectCombatState,
    hp: i32,
    max_hp: i32,
    sp: i32,
    max_sp: i32,
    dead_body_state: i8,
    status_mask: u64,
    moving_cursor: AnimationCursor,
}

impl CharacterCombatState {
    pub fn new(object_type: i8, max_hp: i32, max_sp: i32) -> Self {
        Self::from_object(ObjectCombatState::new(object_type, 1, 1), max_hp, max_sp)
    }

    pub fn from_object(object: ObjectCombatState, max_hp: i32, max_sp: i32) -> Self {
        let max_hp = max_hp.max(0);
        let max_sp = max_sp.max(0);
        Self {
            object,
            hp: max_hp,
            max_hp,
            sp: max_sp,
            max_sp,
            dead_body_state: -1,
            status_mask: 0,
            moving_cursor: AnimationCursor::new(),
        }
    }

    pub fn object(&self) -> &ObjectCombatState {
        &self.object
    }

    pub fn object_mut(&mut self) -> &mut ObjectCombatState {
        &mut self.object
    }

    pub fn hp(&self) -> i32 {
        self.hp
    }

    pub fn max_hp(&self) -> i32 {
        self.max_hp
    }

    pub fn update_resource_caps(&mut self, max_hp: i32, max_sp: i32) -> bool {
        if max_hp < 0 || max_sp < 0 { return false; }
        self.max_hp = max_hp;
        self.max_sp = max_sp;
        self.check_limit_hp();
        self.check_limit_sp();
        true
    }

    pub fn damage(&mut self, amount: i32) -> bool {
        if amount < 0 { return false; }
        self.set_hp(self.hp.saturating_sub(amount));
        true
    }

    pub fn spend_sp(&mut self, amount: i32) -> bool {
        if amount < 0 || amount > self.sp { return false; }
        self.set_sp(self.sp - amount);
        true
    }

    pub fn set_hp(&mut self, hp: i32) -> i32 {
        self.hp = hp.clamp(0, self.max_hp);
        self.hp
    }

    pub fn is_alive(&self) -> bool {
        self.hp != 0
    }

    pub fn object_is_alive(&self) -> bool {
        self.object.is_alive()
    }

    pub fn kill_myself(&mut self) {
        self.set_hp(0);
        self.object.kill_myself();
    }

    pub fn sp(&self) -> i32 {
        self.sp
    }

    pub fn max_sp(&self) -> i32 {
        self.max_sp
    }

    pub fn set_sp(&mut self, sp: i32) -> i32 {
        self.sp = sp.clamp(0, self.max_sp);
        self.sp
    }

    pub fn add_sp(&mut self, amount: i32) -> i32 {
        self.set_sp(self.sp.saturating_add(amount))
    }

    pub fn full_sp(&mut self) -> i32 {
        self.set_sp(self.max_sp)
    }

    pub fn check_limit_hp(&mut self) -> i32 {
        self.set_hp(self.hp)
    }

    pub fn check_limit_sp(&mut self) -> i32 {
        self.set_sp(self.sp)
    }

    pub fn dead_body_state(&self) -> i8 {
        self.dead_body_state
    }

    pub fn set_dead_body_state(&mut self, dead_body_state: i8) {
        self.dead_body_state = dead_body_state;
    }

    pub fn is_dead_body(&self) -> bool {
        self.dead_body_state != -1
    }

    pub fn set_status(&mut self, status_id: u8, active: bool) {
        if status_id < 64 {
            let bit = 1u64 << status_id;
            if active {
                self.status_mask |= bit;
            } else {
                self.status_mask &= !bit;
            }
        }
    }

    pub fn status_active(&self, status_id: u8) -> bool {
        status_id < 64 && (self.status_mask & (1u64 << status_id)) != 0
    }

    pub fn is_do_not_attack_status(&self) -> bool {
        (self.object.object_type() != 0 && self.status_active(3))
            || self.status_active(4)
            || self.status_active(0)
            || self.status_active(0x23)
            || self.status_active(0x20)
            || self.status_active(0x21)
    }

    pub fn action_id(&self) -> u32 {
        self.object.action_id()
    }

    pub fn set_action_id(&mut self, action_id: u32) {
        self.object.set_action_id(action_id);
    }

    pub fn moving_cursor(&self) -> &AnimationCursor {
        &self.moving_cursor
    }

    pub fn moving_cursor_mut(&mut self) -> &mut AnimationCursor {
        &mut self.moving_cursor
    }

    pub fn advance_moving_count(&mut self, frame_count: usize) -> usize {
        self.moving_cursor.advance(frame_count)
    }

    pub fn critical_add_percent(&self) -> i32 {
        CMV_CRITICAL_ADD_PERCENT
    }

    pub fn weapon_default_hit_rate(&self) -> i32 {
        CMV_WEAPON_DEFAULT_HIT_RATE
    }
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct PlayerCombatState {
    character: CharacterCombatState,
    combo_index: u8,
    final_combo_boundary: u8,
    combo_difference: i32,
}

impl PlayerCombatState {
    pub fn new(character: CharacterCombatState, final_combo_boundary: u8) -> Self {
        Self {
            character,
            combo_index: 0,
            final_combo_boundary,
            combo_difference: 0,
        }
    }

    pub fn character(&self) -> &CharacterCombatState {
        &self.character
    }

    pub fn character_mut(&mut self) -> &mut CharacterCombatState {
        &mut self.character
    }

    pub fn is_alive(&self) -> bool {
        self.character.is_alive()
    }

    pub fn combo_index(&self) -> u8 {
        self.combo_index
    }

    pub fn set_combo_index(&mut self, combo_index: u8) {
        self.combo_index = combo_index;
    }

    pub fn final_combo_boundary(&self) -> u8 {
        self.final_combo_boundary
    }

    pub fn set_final_combo_boundary(&mut self, final_combo_boundary: u8) {
        self.final_combo_boundary = final_combo_boundary;
    }

    pub fn is_final_combo(&self) -> bool {
        self.combo_index >= self.final_combo_boundary
    }

    pub fn combo_difference(&self) -> i32 {
        self.combo_difference
    }

    pub fn set_combo_difference(&mut self, combo_difference: i32) {
        self.combo_difference = combo_difference;
    }

    pub fn is_last_basic_combo(&self, combo: i32) -> bool {
        self.combo_difference == combo
    }

    pub fn is_final_combo_range(&self, combo: i32) -> bool {
        self.combo_difference < combo
    }
}

impl crate::tables::XlsPCNew {
    pub fn base_stats(&self, row: usize) -> Option<[u8; 4]> {
        Some([
            self.table().field_u8(row, 4)?,
            self.table().field_u8(row, 5)?,
            self.table().field_u8(row, 6)?,
            self.table().field_u8(row, 7)?,
        ])
    }

    pub fn base_stat_growth(&self, row: usize, attribute: usize, from_level: u8, to_level: u8) -> Option<u16> {
        if attribute >= 4 || from_level == 0 || to_level < from_level {
            return None;
        }
        let divisor = self.table().field_u8(row, 8 + attribute)?;
        let growth = if divisor > 1 {
            to_level / divisor - from_level / divisor
        } else {
            to_level - from_level
        };
        Some(u16::from(growth))
    }

}

pub fn player_experience_threshold(level: i32) -> u32 {
    let level = if level >= 99 { 98 } else { level.max(1) } as u32;
    level * (200 + 20 * (level * level / 30))
}

pub fn player_experience_rollover(level: u8, accumulated: u32) -> Option<(u8, u32)> {
    if !(1..=99).contains(&level) {
        return None;
    }
    let mut level = level;
    let mut remaining = accumulated;
    while level < 99 {
        let threshold = player_experience_threshold(i32::from(level));
        if remaining <= threshold {
            break;
        }
        remaining -= threshold;
        level += 1;
    }
    Some((level, remaining))
}

pub fn class_resource_base(
    class: usize,
    attributes: [i32; 4],
    stat_up: &crate::tables::XlsPCStatUp,
) -> Option<(i32, i32)> {
    if class >= 4 {
        return None;
    }
    let mut resources = [0i32; 2];
    for (resource, ordinal) in resources.iter_mut().zip([6, 7]) {
        for (attribute, value) in attributes.iter().enumerate() {
            let coefficient = i32::from(stat_up.table().field_u8(class * 10 + ordinal, attribute)?);
            *resource = resource.wrapping_add(value.wrapping_mul(coefficient));
        }
    }
    Some((resources[0], resources[1]))
}

pub fn stat_percent_adjust(value: i32, percent: i32, minimum_unit: bool) -> i32 {
    if value == 0 || percent == 0 {
        return 0;
    }
    let product = value.wrapping_mul(percent);
    let quotient = product / 100;
    if quotient == 0 && minimum_unit {
        if product < 0 { -1 } else { 1 }
    } else {
        quotient
    }
}

pub fn resource_stat_total(base: i32, banks: [i32; 4], extra: i32, include_secondary: bool) -> i32 {
    let mut flat = base.wrapping_add(banks[0]).wrapping_add(extra);
    let mut percent = banks[1];
    if include_secondary {
        flat = flat.wrapping_add(banks[2]);
        percent = percent.wrapping_add(banks[3]);
    }
    flat.wrapping_add(stat_percent_adjust(flat, percent, true))
}

pub fn class_resources_with_modifiers(
    class: usize,
    attributes: [i32; 4],
    stat_up: &crate::tables::XlsPCStatUp,
    modifiers: &[crate::inventory::ItemStatModifier],
) -> Option<(i32, i32)> {
    let mut primary = [[0i32; 4]; 4];
    let mut resources = [[0i32; 4]; 2];
    for modifier in modifiers {
        if modifier.stat == -1 {
            continue;
        }
        let bank = usize::try_from(modifier.bank).ok().filter(|bank| *bank < 4)?;
        let value = i32::from(modifier.value);
        match modifier.stat {
            0..=3 => {
                let slot = &mut primary[modifier.stat as usize][bank];
                *slot = slot.wrapping_add(value);
            }
            36 => {
                for attribute in &mut primary {
                    attribute[bank] = attribute[bank].wrapping_add(value);
                }
            }
            20 | 21 => {
                let slot = &mut resources[(modifier.stat - 20) as usize][bank];
                *slot = slot.wrapping_add(value);
            }
            4..=35 => {}
            _ => return None,
        }
    }
    let attributes = std::array::from_fn(|index| resource_stat_total(attributes[index], primary[index], 0, true));
    let (hp, sp) = class_resource_base(class, attributes, stat_up)?;
    Some((resource_stat_total(hp, resources[0], 0, true), resource_stat_total(sp, resources[1], 0, true)))
}

pub fn player_base_movement_tier(balance: &crate::GxlTable, class: usize) -> Option<u8> {
    if class >= 4 { return None; }
    let tier = balance.field_u16(66 + class, 0)? as u8;
    crate::map_navigation::movement_step_pattern(tier).map(|_| tier)
}


#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub struct CombatRng {
    seed: u32,
}

impl CombatRng {
    pub fn new(seed: u32) -> Self { Self { seed } }

    pub fn seed(&self) -> u32 { self.seed }

    pub fn roll(&mut self, exclusive_bound: i32) -> i32 {
        if exclusive_bound <= 0 { return 0; }
        self.seed = self.seed.wrapping_mul(214013).wrapping_add(2531011);
        ((self.seed >> 16) & 32767) as i32 % exclusive_bound
    }
}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub struct CombatStat {
    pub base: i32,
    pub banks: [i32; 4],
}

impl CombatStat {
    pub fn with_extra(self, extra: i32) -> i32 {
        resource_stat_total(self.base, self.banks, extra, true)
    }

    pub fn hit_rate(self, weapon_default_hit_rate: i32) -> i32 {
        let flat = self.base.wrapping_add(self.banks[0]).wrapping_add(self.banks[2]);
        let percent = self.banks[1].wrapping_add(self.banks[3]);
        flat.wrapping_add(stat_percent_adjust(flat.wrapping_sub(weapon_default_hit_rate).max(0), percent, true))
    }
}

pub fn basic_hit_threshold(root_attacker_hit: i32, target_evasion: i32, root_attacker_level: u8, target_level: u8) -> i32 {
    root_attacker_hit.wrapping_sub(target_evasion)
        .wrapping_add(100 * (i32::from(root_attacker_level) - i32::from(target_level)))
        .clamp(1500, 9500)
}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub enum BasicAttackRoll {
    Player { attack: i32, attribute1: i32, lower_percent: i32, upper_percent: i32 },
    Mob { attack: i32, spread_percent: i32 },
}

impl BasicAttackRoll {
    pub fn player(attack: i32, attribute1: i32, balance: &crate::GxlTable) -> Option<Self> {
        Some(Self::Player { attack, attribute1, lower_percent: balance_value(balance, 0x83)?, upper_percent: balance_value(balance, 0x84)? })
    }

    pub fn mob(attack: i32, balance: &crate::GxlTable) -> Option<Self> {
        Some(Self::Mob { attack, spread_percent: balance_value(balance, 0x85)? })
    }

    pub fn endpoints(self) -> (i32, i32) {
        match self {
            Self::Player { attack, attribute1, lower_percent, upper_percent } if attack > 0 => (
                attack.wrapping_sub(stat_percent_adjust(attribute1, lower_percent, true).max(1)).max(0),
                attack.wrapping_add(stat_percent_adjust(attribute1, upper_percent, true).max(1)),
            ),
            Self::Mob { attack, spread_percent } if attack > 0 => {
                let spread = stat_percent_adjust(attack, spread_percent, true).max(1);
                (attack.wrapping_sub(spread).max(0), attack.wrapping_add(spread))
            }
            _ => (0, 0),
        }
    }

    pub fn sample(self, rng: &mut CombatRng) -> i32 {
        if matches!(self, Self::Mob { attack, .. } if attack <= 0) { return 0; }
        let (low, high) = self.endpoints();
        low.wrapping_add(rng.roll(high.wrapping_add(1).wrapping_sub(low)))
    }
}

fn balance_value(balance: &crate::GxlTable, row: usize) -> Option<i32> {
    balance.field_u16(row, 0).map(i32::from)
}

pub fn player_basic_attack_scale(balance: &crate::GxlTable, class: u8, combo_byte: u8) -> Option<i32> {
    if class >= 4 { return None; }
    balance_value(balance, 0x49 + 6 * usize::from(class) + usize::from(combo_byte))
}

pub fn player_critical_parameters(balance: &crate::GxlTable, class: u8) -> Option<(i32, i32)> {
    if class >= 4 { return None; }
    Some((balance_value(balance, 0x7e + usize::from(class))?, balance_value(balance, 0x7a)?.wrapping_add(i32::from(class))))
}

pub fn mob_critical_add_percent(balance: &crate::GxlTable) -> Option<i32> {
    balance_value(balance, 0x82)
}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub enum StatusMagnitude {
    Flat(i32),
    Percent(i32),
}

impl StatusMagnitude {
    pub fn resolve(self, base: i32) -> i32 {
        match self {
            Self::Flat(value) => value,
            Self::Percent(value) => stat_percent_adjust(base, value, true),
        }
    }
}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub struct BasicDamageInput {
    pub root_attacker_hit: i32,
    pub root_attacker_level: u8,
    pub target_evasion: i32,
    pub target_level: u8,
    pub attack_roll: BasicAttackRoll,
    pub scale_percent: i32,
    pub target_defense: i32,
    pub attacker_byte_17b_is_zero: bool,
    pub status11: Option<StatusMagnitude>,
    pub current_sp: i32,
    pub max_sp: i32,
    pub status19: Option<StatusMagnitude>,
}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub struct BasicDamageResult {
    pub hit: bool,
    pub sample: Option<i32>,
    pub damage: i32,
    pub sp_delta: i32,
}

pub fn basic_damage(input: BasicDamageInput, rng: &mut CombatRng) -> BasicDamageResult {
    let threshold = basic_hit_threshold(input.root_attacker_hit, input.target_evasion, input.root_attacker_level, input.target_level);
    if rng.roll(10000) + 1 > threshold {
        return BasicDamageResult { hit: false, sample: None, damage: 0, sp_delta: 0 };
    }
    let sample = input.attack_roll.sample(rng);
    let mut scaled = stat_percent_adjust(sample, input.scale_percent, true);
    let mut sp_delta = 0;
    if input.attacker_byte_17b_is_zero {
        if let Some(status) = input.status11 {
            let cost = status.resolve(input.max_sp);
            if input.current_sp >= cost {
                sp_delta = cost.wrapping_neg();
                scaled = scaled.wrapping_mul(2);
            }
        }
    }
    let mut damage = scaled.wrapping_sub(input.target_defense).max(1);
    if let Some(status) = input.status19 {
        damage = damage.wrapping_sub(status.resolve(damage)).max(0);
    }
    BasicDamageResult { hit: true, sample: Some(sample), damage, sp_delta }
}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub struct ElementDamageInput {
    pub attacker_element_value: i32,
    pub target_element_resistance: i32,
    pub resolved_probability: i32,
}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub struct ElementDamageResult {
    pub damage: i32,
    pub triggered: bool,
}

pub fn element_damage(damage: i32, element: Option<ElementDamageInput>, rng: &mut CombatRng) -> ElementDamageResult {
    let Some(element) = element else { return ElementDamageResult { damage, triggered: false }; };
    let delta = element.attacker_element_value.wrapping_sub(element.target_element_resistance).max(1);
    let triggered = rng.roll(100) + 1 <= element.resolved_probability;
    let damage = if triggered {
        damage.wrapping_add(stat_percent_adjust(damage, delta, true).max(1) / 5)
    } else { damage };
    ElementDamageResult { damage, triggered }
}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub struct CriticalDamageInput {
    pub forced: bool,
    pub attacker_critical: i32,
    pub target_critical_resistance: i32,
    pub final_combo: bool,
    pub final_combo_floor: i32,
    pub add_percent: i32,
    pub stat18: CombatStat,
}

pub fn critical_damage(damage: i32, input: CriticalDamageInput, rng: &mut CombatRng) -> (i32, bool) {
    if damage <= 0 { return (0, false); }
    let floor = if input.final_combo { input.final_combo_floor } else { 0 };
    let threshold = if input.forced { 10000 } else { input.attacker_critical.wrapping_sub(input.target_critical_resistance).max(floor) };
    if rng.roll(10000) + 1 > threshold { return (damage, false); }
    (input.stat18.with_extra(damage.wrapping_add(stat_percent_adjust(damage, input.add_percent, true))), true)
}

pub fn final_outgoing_damage(damage: i32, stat17: CombatStat) -> i32 {
    if damage <= 0 { 0 } else { stat17.with_extra(damage) }
}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub struct OrdinaryTarget {
    pub alive: bool,
    pub object_type: i8,
    pub group: i32,
    pub flags_1c0: u8,
    pub row: i32,
    pub byte56: u8,
    pub status1b: bool,
    pub status1c: bool,
    pub safe_zone: bool,
    pub is_attacker: bool,
}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub struct OrdinaryTargetContext {
    pub attacker_alive: bool,
    pub attacker_group: i32,
    pub target: Option<OrdinaryTarget>,
    pub target_mode: u32,
    pub game_ui_mode_1130: u8,
}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub enum OutgoingDamageError {
    UnsupportedGlobalMode,
    UnsupportedElementStatusEffects,
}

pub fn ordinary_target_eligible(context: OrdinaryTargetContext) -> Result<bool, OutgoingDamageError> {
    if !context.attacker_alive || context.attacker_group == 3 { return Ok(false); }
    let Some(target) = context.target else { return Ok(false); };
    if !target.alive || !matches!(target.object_type, 0 | 1 | 4 | 5) { return Ok(false); }
    if context.game_ui_mode_1130 != 0 { return Err(OutgoingDamageError::UnsupportedGlobalMode); }
    if (target.flags_1c0 & 1 != 0 && target.row == 0xc2)
        || target.status1b || target.status1c || target.safe_zone || target.group == 3 {
        return Ok(false);
    }
    Ok(if context.target_mode <= 1 {
        target.flags_1c0 & 0x80 == 0 && target.byte56 == 0 && target.group != context.attacker_group
    } else {
        !(context.target_mode == 4 && target.is_attacker) && target.group == context.attacker_group
    })
}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub enum OutgoingElementContext {
    None,
    NumericOnly(ElementDamageInput),
    UnsupportedStatusEffects,
}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub struct OutgoingDamageInput {
    pub eligibility: OrdinaryTargetContext,
    pub basic: BasicDamageInput,
    pub element: OutgoingElementContext,
    pub critical: CriticalDamageInput,
    pub stat17: CombatStat,
}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub struct OutgoingDamageResult {
    pub basic: BasicDamageResult,
    pub element: ElementDamageResult,
    pub critical: bool,
    pub damage_before_stat17: i32,
    pub damage: i32,
}

pub fn ordinary_outgoing_damage(input: OutgoingDamageInput, rng: &mut CombatRng)
    -> Result<Option<OutgoingDamageResult>, OutgoingDamageError> {
    if !ordinary_target_eligible(input.eligibility)? { return Ok(None); }
    let element = match input.element {
        OutgoingElementContext::None => None,
        OutgoingElementContext::NumericOnly(element) => Some(element),
        OutgoingElementContext::UnsupportedStatusEffects => return Err(OutgoingDamageError::UnsupportedElementStatusEffects),
    };
    let basic = basic_damage(input.basic, rng);
    let element = element_damage(basic.damage, element, rng);
    let (damage_before_stat17, critical) = critical_damage(element.damage, input.critical, rng);
    let damage = final_outgoing_damage(damage_before_stat17, input.stat17);
    Ok(Some(OutgoingDamageResult { basic, element, critical, damage_before_stat17, damage }))
}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub struct PlayerReceiveGate {
    pub invulnerable: bool,
    pub globally_blocked: bool,
    pub action: u32,
    pub attacker_present: bool,
    pub attacker_present_percent: i32,
}

pub fn player_received_damage(damage: i32, gate: PlayerReceiveGate) -> Option<i32> {
    if damage <= 0 || gate.invulnerable || gate.globally_blocked || matches!(gate.action, 3 | 4) { return None; }
    Some(if gate.attacker_present { stat_percent_adjust(damage, gate.attacker_present_percent, true) } else { damage })
}

pub fn player_receive_percent(balance: &crate::GxlTable) -> Option<i32> {
    balance_value(balance, 0x15e)
}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub struct DamageApplication {
    pub nominal_damage: i32,
    pub applied_damage: i32,
    pub hp_after: i32,
    pub became_dead: bool,
}

pub fn apply_received_damage(character: &mut CharacterCombatState, nominal_damage: i32, status21_active: bool,
    byte_4eb_suppresses: bool, rng: &mut CombatRng) -> DamageApplication {
    let hp_before = character.hp();
    let applied_damage = if nominal_damage <= 0 || status21_active || byte_4eb_suppresses { 0 }
        else if nominal_damage <= 10 { 1 + rng.roll(10) } else { nominal_damage };
    if nominal_damage > 0 && !status21_active {
        character.set_hp(hp_before.wrapping_sub(applied_damage));
    }
    DamageApplication { nominal_damage, applied_damage, hp_after: character.hp(), became_dead: hp_before > 0 && character.hp() == 0 }
}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub struct MobKillExperienceInput {
    pub effective_mob_level: i32,
    pub mob_runtime_level: u8,
    pub player_runtime_level: u8,
    pub selected_record_byte68: u8,
    pub object_type: i8,
    pub resolved_variant: i32,
}

pub fn mob_level_experience_percent(mob_runtime_level: u8, player_runtime_level: u8) -> i32 {
    let delta = i32::from(mob_runtime_level) - i32::from(player_runtime_level);
    match delta {
        ..=-10 => 50, -9..=-8 => 60, -7..=-6 => 70, -5..=-4 => 80, -3..=-2 => 90,
        -1..=1 => 100, 2..=3 => 110, 4..=5 => 120, 6..=7 => 130, 8..=9 => 140, _ => 150,
    }
}

pub fn mob_kill_experience(input: MobKillExperienceInput, balance: &crate::GxlTable) -> Option<u32> {
    let level = input.effective_mob_level;
    let base = balance_value(balance, 0xb4)?.wrapping_mul(level.wrapping_add(1))
        .wrapping_add(level.wrapping_mul(level) >> 1);
    let mut award = stat_percent_adjust(base, mob_level_experience_percent(input.mob_runtime_level, input.player_runtime_level), true).max(1);
    if input.selected_record_byte68 != 0 {
        let row = if input.selected_record_byte68 == 1 { 0x10 } else { 0x13 };
        award = stat_percent_adjust(award, balance_value(balance, row)?, true);
    }
    if input.object_type == 5 {
        award = stat_percent_adjust(award, balance_value(balance, 0xae)?, true);
    } else if input.resolved_variant == 4 {
        award = stat_percent_adjust(award, balance_value(balance, 0x152)?, true);
    }
    Some(award as u32)
}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub struct MobKillGates {
    pub death_body_state_zero: bool,
    pub slave: bool,
    pub virtual178_is_six: bool,
    pub player_alive: bool,
    pub attributed_to_player: bool,
    pub mode_helper_is_five: bool,
    pub training_map: bool,
    pub player_progression_blocked: bool,
    pub fairy_present: bool,
}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub struct MobKillQueueResult {
    pub player_pending: u32,
    pub fairy_input: Option<u32>,
}

pub fn queue_mob_kill_experience(pending: u32, award: u32, gates: MobKillGates) -> MobKillQueueResult {
    if !gates.death_body_state_zero || gates.slave || gates.virtual178_is_six || !gates.player_alive
        || !gates.attributed_to_player || gates.mode_helper_is_five || gates.training_map {
        return MobKillQueueResult { player_pending: pending, fairy_input: None };
    }
    MobKillQueueResult {
        player_pending: if gates.player_progression_blocked { pending } else { pending.wrapping_add(award) },
        fairy_input: gates.fairy_present.then_some((award >> 1).max(1)),
    }
}

pub fn fairy_bonus_experience(input: u32) -> u32 { input / 3 }

pub fn pending_kill_experience(pending: u32, resolved_active_packed_bonus: i32, balance: &crate::GxlTable) -> Option<u32> {
    if pending == 0 { return Some(0); }
    let percent = balance_value(balance, 0x16)?.wrapping_add(resolved_active_packed_bonus);
    Some(stat_percent_adjust(pending as i32, percent, true).max(1) as u32)
}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub struct PendingKillExperienceResult {
    pub applied_experience: u32,
    pub level: u8,
    pub remaining_experience: u32,
}

pub fn consume_pending_kill_experience(level: u8, current: u32, pending: u32, resolved_active_packed_bonus: i32,
    balance: &crate::GxlTable) -> Option<PendingKillExperienceResult> {
    if !(1..=99).contains(&level) { return None; }
    if level == 99 { return Some(PendingKillExperienceResult { applied_experience: 0, level, remaining_experience: current }); }
    let award = pending_kill_experience(pending, resolved_active_packed_bonus, balance)?;
    let (level, remaining_experience) = player_experience_rollover(level, current.wrapping_add(award))?;
    Some(PendingKillExperienceResult { applied_experience: award, level, remaining_experience })
}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub enum StatProviderError {
    MissingTableField,
    InvalidClass,
    InvalidLevel,
    InvalidEquipment,
    InvalidModifier,
    UnsupportedContext,
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct CombatStats {
    pub stats: [CombatStat; 38],
    pub weapon_default_hit_rate: i32,
}

impl CombatStats {
    pub fn total(&self, stat: usize) -> Option<i32> {
        let value = *self.stats.get(stat)?;
        Some(if stat == 6 { value.hit_rate(self.weapon_default_hit_rate) } else { value.with_extra(0) })
    }
}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub struct PlayerStatContext {
    pub skills_active: bool,
    pub title_modifiers_active: bool,
    pub equipment_set_active: bool,
    pub special_hp_mode: bool,
    pub hp_override: i32,
}

pub fn player_combat_stats(
    class: usize,
    attributes: [i32; 4],
    stat_up: &crate::tables::XlsPCStatUp,
    balance: &crate::GxlTable,
    inventory: &crate::inventory::ItemInventory,
    equipment: &[i32; 10],
    catalog: &crate::inventory::ItemCatalog<'_>,
    context: PlayerStatContext,
) -> Result<CombatStats, StatProviderError> {
    if context.skills_active || context.title_modifiers_active || context.equipment_set_active
        || context.special_hp_mode || context.hp_override != 0 {
        return Err(StatProviderError::UnsupportedContext);
    }
    if class >= 4 { return Err(StatProviderError::InvalidClass); }
    let modifiers = inventory.equipped_modifiers(equipment, catalog).ok_or(StatProviderError::InvalidEquipment)?;
    let mut result = CombatStats {
        stats: [CombatStat { base: 0, banks: [0; 4] }; 38],
        weapon_default_hit_rate: i32::from(balance.field_u16(0x46 + class, 0).ok_or(StatProviderError::MissingTableField)?),
    };
    for (stat, value) in result.stats.iter_mut().zip(attributes) { stat.base = value; }
    for modifier in modifiers {
        if modifier.stat == -1 { continue; }
        let bank = usize::try_from(modifier.bank).ok().filter(|bank| *bank < 4).ok_or(StatProviderError::InvalidModifier)?;
        let ids = match modifier.stat {
            36 => 0..4,
            0..=35 | 37 => modifier.stat as usize..modifier.stat as usize + 1,
            _ => return Err(StatProviderError::InvalidModifier),
        };
        for id in ids {
            result.stats[id].banks[bank] = result.stats[id].banks[bank].wrapping_add(i32::from(modifier.value));
        }
    }
    for (ordinal, id) in [4, 5, 7, 8, 24, 6, 20, 21, 17, 23].into_iter().enumerate() {
        for attribute in 0..4 {
            let coefficient = i32::from(stat_up.table().field_u8(class * 10 + ordinal, attribute).ok_or(StatProviderError::MissingTableField)?);
            let product = result.stats[attribute].with_extra(0).wrapping_mul(coefficient);
            let contribution = if ordinal == 1 && product > 0 { product / 10 + i32::from(product % 10 != 0) } else { product };
            result.stats[id].base = result.stats[id].base.wrapping_add(contribution);
        }
    }
    result.stats[6].base = result.stats[6].base.wrapping_add(result.weapon_default_hit_rate);
    Ok(result)
}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub struct MobStatContext {
    pub selected_record_byte68: u8,
    pub training_map: bool,
    pub object_type: i8,
    pub slave: bool,
    pub special_object: bool,
    pub ai_type: i32,
    pub special_hp_mode: bool,
    pub hp_override: i32,
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MobCombatStats {
    pub combat: CombatStats,
    pub resolved_row: usize,
    pub runtime_level: u8,
    pub effective_level: i32,
}

pub fn mob_effective_level(
    table_level: u8,
    runtime_level: u8,
    selected_record_byte68: u8,
    bypass_mode_transform: bool,
) -> Result<i32, StatProviderError> {
    if runtime_level > 1 { return Ok(i32::from(runtime_level)); }
    if table_level == 0 { return Err(StatProviderError::InvalidLevel); }
    let level = i32::from(table_level);
    Ok(if bypass_mode_transform { level } else {
        match selected_record_byte68 {
            0 => level,
            1 => 55 + 30 * level / 55,
            _ => 85 + 10 * level / 85,
        }
    })
}

pub fn ordinary_mob_combat_stats(
    chars: &crate::tables::XlsChar,
    balance: &crate::GxlTable,
    resolved_row: usize,
    runtime_level: u8,
    player_level: u8,
    context: MobStatContext,
) -> Result<MobCombatStats, StatProviderError> {
    if context.selected_record_byte68 != 0 || context.training_map || context.object_type != 4
        || context.slave || context.special_object || matches!(context.ai_type, 6 | 12)
        || context.special_hp_mode || context.hp_override != 0 {
        return Err(StatProviderError::UnsupportedContext);
    }
    if player_level == 0 { return Err(StatProviderError::InvalidLevel); }
    let variant = chars.table().field_u8(resolved_row, 1).ok_or(StatProviderError::MissingTableField)?;
    if variant == 4 { return Err(StatProviderError::UnsupportedContext); }
    let level = mob_effective_level(chars.table().field_u8(resolved_row, 7).ok_or(StatProviderError::MissingTableField)?, runtime_level, 0, false)?;
    let attack = i32::from(chars.table().field_u16(resolved_row, 8).ok_or(StatProviderError::MissingTableField)?);
    let element = chars.table().field_u8(resolved_row, 9).ok_or(StatProviderError::MissingTableField)?;
    let value = |row| balance.field_u16(row, 0).map(i32::from).ok_or(StatProviderError::MissingTableField);
    let (attack_percent, hp_percent) = if player_level > 50 { (100, 100) } else {
        [(50,75), (50,75), (53,75), (56,75), (59,75), (62,75), (65,75), (69,75), (73,80), (75,85)][usize::from((player_level - 1) / 5)]
    };
    let mut combat = CombatStats { stats: [CombatStat { base: 0, banks: [0; 4] }; 38], weapon_default_hit_rate: 0 };
    for (id, base) in [
        (4, attack.wrapping_mul(attack_percent) / 100),
        (5, level + 5 + level * level / 10),
        (6, 8000 + 100 * level), (7, 100 * level),
        (8, value(0xb3)? + 50 * level), (24, value(0xb3)? + 50 * level),
        (20, level.wrapping_mul(value(0xb1)?).wrapping_mul(hp_percent) / 100),
        (21, level.wrapping_mul(value(0xb2)?)),
    ] { combat.stats[id].base = base; }
    for i in 0..4 {
        combat.stats[9 + i].base = if usize::from(element) == i { 4 * level } else { 0 };
        combat.stats[13 + i].base = if usize::from(element) == i { 4 * level } else { 2 * level };
    }
    Ok(MobCombatStats { combat, resolved_row, runtime_level: level as u8, effective_level: level })
}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub struct MobSpawnIdentity {
    pub slot: u32,
    pub generation: u64,
}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub enum MobDeathPhase {
    Living,
    QueueRewards,
    WaitAnimation,
    InstallCorpseTimer,
    WaitCorpseTimer,
    Finalized,
}

#[derive(Debug)]
pub struct MobDeathLifecycle {
    spawn: MobSpawnIdentity,
    raw_row: i16,
    phase: MobDeathPhase,
}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub struct MobDeathUpdate {
    pub eligible_update: bool,
    pub enabled: bool,
    pub ordinary_path_supported: bool,
    pub reaction_counter: i32,
    pub animation_complete: bool,
    pub corpse_duration: u16,
    pub corpse_elapsed: u16,
}

#[derive(Debug)]
pub enum MobDeathStep {
    None,
    Unsupported,
    QueueRewards(MobDeathQueueToken),
    DisableAndDrop,
    InstallCorpseTimer,
    Finalize(MobDeathFinalizeToken),
}

#[derive(Debug)]
pub struct MobDeathQueueToken {
    spawn: MobSpawnIdentity,
}

#[derive(Debug)]
pub struct MobDeathFinalizeToken {
    spawn: MobSpawnIdentity,
    raw_row: i16,
}

impl MobDeathLifecycle {
    pub fn new(spawn: MobSpawnIdentity, raw_row: i16) -> Self {
        Self { spawn, raw_row, phase: MobDeathPhase::Living }
    }

    pub fn phase(&self) -> MobDeathPhase { self.phase }

    pub fn receive(&mut self, character: &mut CharacterCombatState, damage: i32,
        status21_active: bool, byte_4eb_suppresses: bool, rng: &mut CombatRng) -> Option<DamageApplication> {
        if self.phase != MobDeathPhase::Living || !character.is_alive() { return None; }
        let result = apply_received_damage(character, damage, status21_active, byte_4eb_suppresses, rng);
        if result.became_dead {
            character.set_dead_body_state(0);
            self.phase = MobDeathPhase::QueueRewards;
        }
        Some(result)
    }

    pub fn advance(&mut self, input: MobDeathUpdate) -> MobDeathStep {
        if !input.eligible_update || !input.enabled { return MobDeathStep::None; }
        if !input.ordinary_path_supported { return MobDeathStep::Unsupported; }
        match self.phase {
            MobDeathPhase::Living | MobDeathPhase::Finalized => MobDeathStep::None,
            MobDeathPhase::QueueRewards => {
                self.phase = MobDeathPhase::WaitAnimation;
                MobDeathStep::QueueRewards(MobDeathQueueToken { spawn: self.spawn })
            }
            MobDeathPhase::WaitAnimation if input.reaction_counter <= 0 && input.animation_complete => {
                self.phase = MobDeathPhase::InstallCorpseTimer;
                MobDeathStep::DisableAndDrop
            }
            MobDeathPhase::InstallCorpseTimer => {
                self.phase = MobDeathPhase::WaitCorpseTimer;
                MobDeathStep::InstallCorpseTimer
            }
            MobDeathPhase::WaitCorpseTimer if input.corpse_duration != 0 && input.corpse_elapsed >= input.corpse_duration => {
                self.phase = MobDeathPhase::Finalized;
                MobDeathStep::Finalize(MobDeathFinalizeToken { spawn: self.spawn, raw_row: self.raw_row })
            }
            _ => MobDeathStep::None,
        }
    }
}

pub fn mob_kill_attributed(player_group: u8, mob_group: u8, last_attacker_group: Option<u8>) -> bool {
    last_attacker_group.map_or(mob_group != player_group, |group| group == player_group)
}

#[derive(Debug, Default, Eq, PartialEq)]
pub struct PlayerKillPending {
    experience: u32,
    gold: u32,
    feedback: bool,
}

#[derive(Debug, Eq, PartialEq)]
pub struct MobDeathQueued {
    pub after_queue: [MobDeathCommand; 2],
    pub spawn: MobSpawnIdentity,
    pub fairy_input: Option<u32>,
    pub reward_helpers_called: bool,
}

impl MobDeathQueueToken {
    pub fn queue(self, pending: &mut PlayerKillPending, resolved_gold: u32, resolved_experience: u32,
        mut gates: MobKillGates) -> MobDeathQueued {
        gates.death_body_state_zero = true;
        let reward_helpers_called = !gates.slave && !gates.virtual178_is_six;
        if reward_helpers_called {
            if gates.attributed_to_player && !gates.mode_helper_is_five && !gates.training_map {
                pending.gold = pending.gold.wrapping_add(resolved_gold);
            }
            pending.feedback = true;
        }
        let queued = queue_mob_kill_experience(pending.experience, resolved_experience, gates);
        pending.experience = queued.player_pending;
        MobDeathQueued { after_queue: [MobDeathCommand::CleanupReceiveState, MobDeathCommand::StartOrdinaryDeathReaction],
            spawn: self.spawn, fairy_input: queued.fairy_input, reward_helpers_called }
    }
}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub struct MobKillNotificationContext {
    pub training_map: bool,
    pub slave: bool,
    pub attributed_to_player: bool,
    pub selected_record_byte68: u8,
    pub row_variant_predicate: bool,
    pub object_type: i8,
    pub resolved_variant: i32,
}

#[derive(Debug, Eq, PartialEq)]
pub enum MobKillNotification {
    RawConditionEvent { kind: u8, target: i16 },
    QuestDispatch { target: i16 },
}

#[derive(Debug, Eq, PartialEq)]
pub enum MobDeathCommand {
    CleanupReceiveState,
    StartOrdinaryDeathReaction,
    CleanupCorpse,
    PrepareRespawn,
    ResetDeathState,
    ManagerCleanup,
}

#[derive(Debug, Eq, PartialEq)]
pub struct MobDeathFinalized {
    pub before_notifications: [MobDeathCommand; 4],
    pub spawn: MobSpawnIdentity,
    pub notifications: Vec<MobKillNotification>,
}

impl MobDeathFinalizeToken {
    pub fn finish(self, context: MobKillNotificationContext) -> MobDeathFinalized {
        let mut notifications = Vec::new();
        if !context.training_map && !context.slave && context.attributed_to_player {
            let mut target = self.raw_row;
            if context.selected_record_byte68 != 0 {
                if context.row_variant_predicate { target = target.wrapping_sub(2); }
                if context.object_type == 4 && context.resolved_variant == 4 { target = target.wrapping_add(1); }
            }
            notifications.push(MobKillNotification::RawConditionEvent { kind: 3, target: self.raw_row });
            notifications.push(MobKillNotification::QuestDispatch { target });
        }
        MobDeathFinalized { before_notifications: [MobDeathCommand::CleanupCorpse, MobDeathCommand::PrepareRespawn,
            MobDeathCommand::ResetDeathState, MobDeathCommand::ManagerCleanup], spawn: self.spawn, notifications }
    }
}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub struct PlayerKillFlushGate {
    pub ordinary_type_zero: bool,
    pub action: u32,
    pub animation_complete: bool,
    pub alive: bool,
}

#[derive(Debug, Eq, PartialEq)]
pub struct PlayerKillFlush {
    pub pending_experience: u32,
    pub gold: u32,
    pub feedback: bool,
}

impl PlayerKillPending {
    pub fn experience(&self) -> u32 { self.experience }
    pub fn gold(&self) -> u32 { self.gold }
    pub fn feedback(&self) -> bool { self.feedback }

    pub fn flush(&mut self, gate: PlayerKillFlushGate) -> Option<PlayerKillFlush> {
        if !gate.ordinary_type_zero || gate.action == 5 || !gate.animation_complete { return None; }
        let pending = std::mem::take(self);
        Some(if gate.alive {
            PlayerKillFlush { pending_experience: pending.experience, gold: pending.gold, feedback: pending.feedback }
        } else {
            PlayerKillFlush { pending_experience: 0, gold: 0, feedback: false }
        })
    }
}

#[derive(Debug, Eq, PartialEq)]
pub struct PlayerKillAppliedFlush {
    pub experience: Option<PendingKillExperienceResult>,
    pub gold: u32,
    pub feedback: bool,
}

impl PlayerKillPending {
    pub fn flush_with_experience(&mut self, gate: PlayerKillFlushGate, level: u8, current: u32,
        resolved_active_packed_bonus: i32, balance: &crate::GxlTable) -> Option<PlayerKillAppliedFlush> {
        if !gate.ordinary_type_zero || gate.action == 5 || !gate.animation_complete { return None; }
        let experience = if gate.alive && self.experience != 0 {
            Some(consume_pending_kill_experience(level, current, self.experience, resolved_active_packed_bonus, balance)?)
        } else { None };
        let flushed = self.flush(gate)?;
        Some(PlayerKillAppliedFlush { experience, gold: flushed.gold, feedback: flushed.feedback })
    }
}

pub fn hit_line_sin100(angle: i32) -> i32 {
    const QUARTER: [u8; 91] = [
        0, 2, 3, 5, 7, 9, 10, 12, 14, 16, 17, 19, 21, 22, 24, 26, 28, 29, 31,
        33, 34, 36, 37, 39, 41, 42, 44, 45, 47, 48, 50, 52, 53, 54, 56, 57,
        59, 60, 62, 63, 64, 66, 67, 68, 69, 71, 72, 73, 74, 75, 77, 78, 79,
        80, 81, 82, 83, 84, 85, 86, 87, 87, 88, 89, 90, 91, 91, 92, 93, 93,
        94, 95, 95, 96, 96, 97, 97, 97, 98, 98, 98, 99, 99, 99, 99, 100,
        100, 100, 100, 100, 100,
    ];
    let angle = angle.rem_euclid(360);
    let (angle, sign) = if angle > 180 { (angle - 180, -1) } else { (angle, 1) };
    let angle = if angle > 90 { 180 - angle } else { angle };
    i32::from(QUARTER[angle as usize]) * sign
}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub struct HitLineDraw {
    pub start: [i32; 2],
    pub end: [i32; 2],
    pub argb: u32,
}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub struct HitLineState {
    origin: [i16; 2],
    angle: i16,
    initial_life: i32,
    remaining: i16,
    extent: i16,
    increment: i16,
    thickness: i16,
    alpha: u8,
}

impl HitLineState {
    pub fn new(origin: [i16; 2], angle: i16, budget: i32, length: i16, thickness: i16) -> Option<Self> {
        if length <= 0 || thickness < 0 { return None; }
        let initial_life = (budget / i32::from(length)).max(1);
        let remaining = i16::try_from(initial_life).ok()?;
        Some(Self { origin, angle, initial_life, remaining, extent: length,
            increment: length, thickness, alpha: 0 })
    }

    pub fn from_hit(world: [i16; 2], hit_height: i32, angle: i16, shift: u8,
        budget: i32, length: i16, thickness: i16) -> Option<Self> {
        if shift > 31 { return None; }
        let sine = hit_line_sin100(i32::from(angle));
        let cosine = hit_line_sin100(90 - i32::from(angle));
        let x = i32::from(world[0]).wrapping_add(cosine.wrapping_shl(u32::from(shift)) >> 7);
        let y = i32::from(world[1]).wrapping_sub(hit_height >> 1)
            .wrapping_add(sine.wrapping_shl(u32::from(shift)) >> 7);
        Self::new([x as i16, y as i16], angle, budget, length, thickness)
    }

    pub fn origin(&self) -> [i16; 2] { self.origin }
    pub fn initial_life(&self) -> i32 { self.initial_life }
    pub fn remaining(&self) -> i16 { self.remaining }
    pub fn extent(&self) -> i16 { self.extent }
    pub fn alpha(&self) -> u8 { self.alpha }
    pub fn alive(&self) -> bool { self.remaining != 0 }

    pub fn eligible_step(&mut self) -> bool {
        if !self.alive() { return false; }
        if self.remaining > 0 { self.remaining -= 1; }
        if self.alive() {
            self.extent = self.extent.wrapping_add(self.increment);
            self.alpha = (48 + 207 * i32::from(self.remaining) / self.initial_life.max(1)) as u8;
        }
        true
    }

    pub fn step_if_unpaused(&mut self, application_byte_24: u8, script_manager_state: i32) -> bool {
        if application_byte_24 != 0 && script_manager_state <= 0 { return false; }
        self.eligible_step()
    }

    pub fn draw_endpoints(&self, camera: [i16; 2], height_offset: i16) -> Vec<HitLineDraw> {
        if !self.alive() { return Vec::new(); }
        let origin = [i32::from(self.origin[0].wrapping_sub(camera[0])),
            i32::from(self.origin[1].wrapping_sub(camera[1]).wrapping_sub(height_offset))];
        let dx = (i32::from(self.extent) * hit_line_sin100(90 - i32::from(self.angle))) >> 7;
        let dy = (i32::from(self.extent) * hit_line_sin100(i32::from(self.angle))) >> 7;
        let half = i32::from(self.thickness) >> 1;
        (-half..=half).map(|offset| {
            let start = if dx < dy { [origin[0] + offset, origin[1]] }
                else { [origin[0], origin[1] + offset] };
            HitLineDraw { start, end: [start[0] + dx, start[1] + dy],
                argb: (u32::from(self.alpha) << 24) | 0x00ff_ffff }
        }).collect()
    }
}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub struct MobKnockSelection {
    pub reaction: u8,
    pub roll_consumed: bool,
}

pub fn mob_knock_when_attack(target_alive: bool, critical: bool, attacker_contact_armed: bool,
    attacker_load_type: i32, rng: &mut CombatRng) -> MobKnockSelection {
    if !target_alive { return MobKnockSelection { reaction: 0, roll_consumed: false }; }
    if critical || attacker_load_type == 6 {
        return MobKnockSelection { reaction: if attacker_contact_armed { 2 } else { 3 }, roll_consumed: false };
    }
    let roll = rng.roll(100) + 1;
    MobKnockSelection { reaction: if roll <= 50 { 1 } else { 2 }, roll_consumed: true }
}

pub fn player_reaction_admitted(reaction: u8) -> Option<u8> {
    match reaction { 3..=4 => Some(reaction), _ => None }
}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub struct PlayerAttackReceiveResult {
    pub scaled_damage: i32,
    pub accepted: bool,
    pub reflect_chance_triggered: bool,
    pub leech_heal_triggered: bool,
    pub application: DamageApplication,
}

pub fn receive_attack_on_player(character: &mut CharacterCombatState, nominal_damage: i32,
    gate: PlayerReceiveGate, status21_active: bool,
    target_stat31_total: i32, attacker_leech_bank_sum: i32,
    reflect_chance: i32, leech_chance: i32, rng: &mut CombatRng) -> Option<PlayerAttackReceiveResult> {
    let scaled = player_received_damage(nominal_damage, gate)?;
    if status21_active {
        let application = apply_received_damage(character, scaled, true, false, rng);
        return Some(PlayerAttackReceiveResult { scaled_damage: scaled, accepted: false,
            reflect_chance_triggered: false, leech_heal_triggered: false, application });
    }
    let reflect_chance_triggered = if scaled > 0 {
        let roll = rng.roll(100) + 1;
        reflect_chance >= roll && target_stat31_total.wrapping_sub(scaled) > 0
    } else { false };
    let leech_heal_triggered = if scaled > 0 {
        let roll = rng.roll(100) + 1;
        leech_chance >= roll && attacker_leech_bank_sum > 0
    } else { false };
    let application = apply_received_damage(character, scaled, false, false, rng);
    Some(PlayerAttackReceiveResult { scaled_damage: scaled, accepted: scaled > 0,
        reflect_chance_triggered, leech_heal_triggered, application })
}
