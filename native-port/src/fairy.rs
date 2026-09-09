use crate::GxlTable;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FairyProgressionRules {
    pub mode_level_caps: [i32; 2],
    pub stat_growth: [[u16; 3]; 5],
    pub meter_coefficient: i32,
}

impl FairyProgressionRules {
    pub fn from_balance(table: &GxlTable) -> Option<Self> {
        let mut stat_growth = [[0; 3]; 5];
        for (kind, growth) in stat_growth.iter_mut().enumerate() {
            *growth = [table.field_u16(0x13f + kind, 0)?,
                table.field_u16(0x144 + kind, 0)?, table.field_u16(0x149 + kind, 0)?];
        }
        Some(Self {
            mode_level_caps: [i32::from(table.field_u16(0x9f, 0)?), i32::from(table.field_u16(0xa0, 0)?)],
            stat_growth,
            meter_coefficient: i32::from(table.field_u16(0x156, 0)?),
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FairyProgression {
    pub level: u8,
    pub experience: u32,
    pub meter: i32,
    pub active: bool,
    pub rune_kind: u8,
    pub selected_stat: u8,
    pub base_stats: [u16; 4],
    pub limit_stats: [u16; 4],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FairyKillProgression {
    pub experience_input: u32,
    pub level_raised: bool,
    pub meter_before: i32,
    pub meter_after: i32,
}

impl FairyProgression {
    pub fn fresh(player_class: u8) -> Option<Self> {
        let selected_stat = *[0, 2, 1, 3].get(usize::from(player_class))?;
        let mut base_stats = [0; 4];
        let mut limit_stats = [1; 4];
        base_stats[selected_stat as usize] = 7;
        limit_stats[selected_stat as usize] = 7;
        Some(Self { level: 1, experience: 0, meter: 0, active: true,
            rune_kind: 2, selected_stat, base_stats, limit_stats })
    }

    pub fn supported(&self) -> bool {
        self.level <= 50 && self.rune_kind < 5 && self.selected_stat < 4
    }

    pub fn alive(&self) -> bool { self.active && self.level != 0 }

    pub fn next_level_experience(&self) -> u32 {
        let n = (u32::from(self.level) + 1).min(50);
        n * (200 + 20 * (n * n / 30))
    }

    pub fn meter_limit(&self) -> i32 {
        let n = i32::from(self.level) * 10;
        100 + n * n
    }

    pub fn apply_experience(&mut self, input: u32, save_mode: u8, rules: &FairyProgressionRules) -> Option<bool> {
        if !self.supported() { return None; }
        if !self.alive() || input == 0 { return Some(false); }
        if self.level == 50 || rules.mode_level_caps.get(usize::from(save_mode))
            .is_some_and(|cap| i32::from(self.level) >= *cap) {
            self.experience = 0;
            return Some(false);
        }
        self.experience = self.experience.wrapping_add(input / 3);
        let threshold = self.next_level_experience();
        if self.experience < threshold { return Some(false); }
        self.experience = self.experience.wrapping_sub(threshold);
        self.level += 1;
        let growth = rules.stat_growth[usize::from(self.rune_kind)];
        let selected = usize::from(self.selected_stat);
        self.base_stats[selected] = self.base_stats[selected].wrapping_add(growth[0]);
        for (index, stat) in self.limit_stats.iter_mut().enumerate() {
            *stat = stat.wrapping_add(growth[if index == selected { 1 } else { 2 }]);
        }
        self.active = true;
        Some(true)
    }

    pub fn apply_mob_level(&mut self, mob_runtime_level: i32, quest_manager_state: i8, rules: &FairyProgressionRules) -> Option<()> {
        if !self.supported() { return None; }
        if self.alive() {
            let value = if quest_manager_state == 3 {
                mob_runtime_level.wrapping_add(i32::from(self.level))
                    .wrapping_mul(rules.meter_coefficient).wrapping_add(self.meter)
            } else { 2 };
            self.meter = value.min(self.meter_limit()).max(0);
        }
        Some(())
    }

    pub fn apply_kill_award(&mut self, award: u32, mob_runtime_level: i32, save_mode: u8,
        quest_manager_state: i8, rules: &FairyProgressionRules) -> Option<FairyKillProgression> {
        if !self.supported() { return None; }
        let experience_input = (award >> 1).max(1);
        let meter_before = self.meter;
        let level_raised = self.apply_experience(experience_input, save_mode, rules)?;
        self.apply_mob_level(mob_runtime_level, quest_manager_state, rules)?;
        Some(FairyKillProgression { experience_input, level_raised, meter_before, meter_after: self.meter })
    }
}

pub const FAIRY_SPRITE_ASSET: &str = "com/Fairy.pzx";
pub const FAIRY_PALETTE_ASSET: &str = "com/Fairy.mpl";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FairySkillSlot {
    pub kind: i16,
    pub skill_type: i32,
    pub stone_bonus: i16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FairySkillRules {
    pub base_threshold: i32,
    pub level_step: i32,
}

impl FairySkillRules {
    pub fn from_balance(table: &GxlTable) -> Option<Self> {
        Some(Self {
            base_threshold: i32::from(table.field_u16(0x12f, 0)?),
            level_step: i32::from(table.field_u16(0x132, 0)?),
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FairySkillContext {
    pub skill_level: u8,
    pub hp: i32,
    pub max_hp: i32,
    pub sp: i32,
    pub max_sp: i32,
    pub skill_active: bool,
    pub parent_ready: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FairySkillOutcome {
    pub slot: usize,
    pub fired: bool,
    pub executed: bool,
}

pub const FAIRY_SKILL_LOW_RESOURCE_PERCENT: i32 = 0x50;
pub const FAIRY_SKILL_HP_HOLD_TYPE: i32 = 0x1d;
pub const FAIRY_SKILL_SP_HOLD_TYPE: i32 = 0x22;

pub fn fairy_pre_follow_skill_gates(rng: &mut crate::combat::CombatRng,
    slots: &[FairySkillSlot], context: FairySkillContext, rules: FairySkillRules) -> Vec<FairySkillOutcome> {
    let mut outcomes = Vec::new();
    if context.skill_active || !context.parent_ready {
        return outcomes;
    }
    let low_hp = crate::combat::stat_percent_adjust(context.max_hp, FAIRY_SKILL_LOW_RESOURCE_PERCENT, true) > context.hp;
    let low_sp = crate::combat::stat_percent_adjust(context.max_sp, FAIRY_SKILL_LOW_RESOURCE_PERCENT, true) > context.sp;
    for (slot, record) in slots.iter().enumerate() {
        if record.kind <= -1 {
            outcomes.push(FairySkillOutcome { slot, fired: false, executed: false });
            continue;
        }
        let threshold = (i32::from(context.skill_level) - 1)
            * (rules.level_step + i32::from(record.stone_bonus))
            + rules.base_threshold;
        let roll = rng.roll(100);
        let fired = threshold >= roll + 1;
        let executed = fired
            && (low_hp
                || (record.skill_type != FAIRY_SKILL_HP_HOLD_TYPE
                    && (low_sp || record.skill_type != FAIRY_SKILL_SP_HOLD_TYPE)));
        outcomes.push(FairySkillOutcome { slot, fired, executed });
    }
    outcomes
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FairyFollowGates {
    pub resource_ready: bool,
    pub parent_alive: bool,
    pub script_depth: i32,
    pub parent_update_enabled: bool,
    pub item_target_present: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FairyFollowState {
    pub ground: [i16; 2],
    pub height: i16,
    pub frame: u8,
    pub palette: u8,
    pub draw_enabled: bool,
    pub update_enabled: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FairyFollowStep {
    pub velocity: [i8; 2],
    pub trail_effect: Option<u8>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FairyDrawRecord {
    pub frame: u8,
    pub palette: u8,
    pub anchor: [i16; 2],
}

impl FairyFollowState {
    pub fn from_spawn_ground(ground: [i16; 2], player_class: u8) -> Option<Self> {
        let palette = *[0, 2, 1, 3].get(usize::from(player_class))?;
        Some(Self { ground, height: 30, frame: 0, palette, draw_enabled: true, update_enabled: true })
    }

    pub fn visible(&self, gates: FairyFollowGates) -> bool {
        self.draw_enabled && gates.resource_ready && gates.parent_alive && gates.script_depth <= 0
    }

    pub fn draw_record(&self, camera: [i16; 2], gates: FairyFollowGates) -> Option<FairyDrawRecord> {
        if self.palette >= 4 || self.frame >= 3 || !self.visible(gates) { return None; }
        Some(FairyDrawRecord { frame: self.frame, palette: self.palette,
            anchor: [self.ground[0].wrapping_sub(camera[0]),
                self.ground[1].wrapping_sub(camera[1]).wrapping_sub(self.height)] })
    }

    pub fn eligible_player_follow_step(&mut self, player_ground: [i16; 2], player_moving: bool,
        global_clock: i32, gates: FairyFollowGates, rng: &mut crate::combat::CombatRng) -> Option<FairyFollowStep> {
        if self.palette >= 4 || self.frame >= 3 || gates.item_target_present { return None; }
        let mut result = FairyFollowStep { velocity: [0, 0], trail_effect: None };
        if !self.update_enabled || !gates.resource_ready || !gates.parent_alive || gates.script_depth > 0 {
            return Some(result);
        }
        self.frame = (self.frame + 1) % 3;
        if !gates.parent_update_enabled { return Some(result); }
        self.height = 45;
        let mut vx = rng.roll(3) + 2;
        let mut vy = rng.roll(3) + 2;
        vx *= [1, -1][rng.roll(2) as usize];
        vy *= [-1, 1][rng.roll(2) as usize];
        let left = player_ground[0].wrapping_sub(20) as i32;
        let top = player_ground[1].wrapping_sub(10) as i32;
        let x = i32::from(self.ground[0]);
        let y = i32::from(self.ground[1]);
        let inside = x >= left && x <= left + 20 && y >= top && y <= top + 10;
        if inside {
            if rng.roll(10) == 0 { vx = 1; vy = 1; }
        } else {
            let shift = rng.roll(3) + 1;
            let threshold = if player_moving { 35 } else { 80 };
            for (velocity, delta, dead_zone) in [
                (&mut vx, i32::from(player_ground[0]) - x, 10),
                (&mut vy, i32::from(player_ground[1]) - y, 5),
            ] {
                if delta.abs() > dead_zone {
                    if delta.abs() >= threshold { *velocity += delta.abs() >> shift; }
                    if (delta > 0 && *velocity < 0) || (delta < 0 && *velocity > 0) { *velocity = -*velocity; }
                }
            }
        }
        result.velocity = [vx as i8, vy as i8];
        if global_clock % 3 == 0 { result.trail_effect = Some(56 + self.palette); }
        self.ground[0] = self.ground[0].wrapping_add(i16::from(result.velocity[0]));
        self.ground[1] = self.ground[1].wrapping_add(i16::from(result.velocity[1]));
        Some(result)
    }
}
