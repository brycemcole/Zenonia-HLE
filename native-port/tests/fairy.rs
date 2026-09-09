use zenonia3_native_core::{combat, GxlTable};

#[path = "../src/fairy.rs"]
mod fairy;
use fairy::*;

fn rules() -> FairyProgressionRules {
    FairyProgressionRules { mode_level_caps: [30, 40], stat_growth: [[2, 3, 1]; 5], meter_coefficient: 5 }
}

#[test]
fn fresh_class_mapping_and_source_rune_fields() {
    for (class, selected) in [0, 2, 1, 3].into_iter().enumerate() {
        let f = FairyProgression::fresh(class as u8).unwrap();
        assert_eq!((f.level, f.experience, f.meter, f.rune_kind), (1, 0, 0, 2));
        assert_eq!(f.selected_stat, selected);
        assert_eq!(f.base_stats[selected as usize], 7);
        assert_eq!(f.limit_stats.iter().sum::<u16>(), 10);
        assert!(f.alive());
    }
    assert!(FairyProgression::fresh(4).is_none());
}

#[test]
fn ordered_award_uses_new_level_for_meter_and_only_one_level() {
    let mut f = FairyProgression::fresh(0).unwrap();
    let outcome = f.apply_kill_award(12000, 8, 2, 3, &rules()).unwrap();
    assert_eq!(outcome.experience_input, 6000);
    assert!(outcome.level_raised);
    assert_eq!((f.level, f.experience, f.meter), (2, 1600, 50));
    assert_eq!(f.base_stats, [9, 0, 0, 0]);
    assert_eq!(f.limit_stats, [10, 2, 2, 2]);
    assert_eq!(f.apply_experience(0, 2, &rules()), Some(false));
    assert_eq!(f.apply_experience(1, 2, &rules()), Some(true));
    assert_eq!((f.level, f.experience), (3, 1000));
}

#[test]
fn caps_zero_experience_but_do_not_block_second_helper() {
    for (mode, level) in [(0, 30), (1, 40), (2, 50)] {
        let mut f = FairyProgression::fresh(0).unwrap();
        f.level = level;
        f.experience = 123;
        f.apply_kill_award(1, 7, mode, 3, &rules()).unwrap();
        assert_eq!(f.experience, 0);
        assert_eq!(f.meter, (i32::from(level) + 7) * 5);
    }
}

#[test]
fn hidden_zero_level_and_invalid_configs_do_not_mutate() {
    for (level, active, kind) in [(1, false, 2), (0, true, 2), (51, true, 2), (1, true, 5)] {
        let mut f = FairyProgression::fresh(0).unwrap();
        f.level = level; f.active = active; f.rune_kind = kind;
        let before = f;
        f.apply_kill_award(10000, 10, 2, 3, &rules());
        assert_eq!(f, before);
    }
}

#[test]
fn integer_thresholds_wrapping_stats_and_experience() {
    let mut f = FairyProgression::fresh(0).unwrap();
    for (level, threshold) in [(1, 400), (5, 1320), (49, 93000), (50, 93000)] {
        f.level = level;
        assert_eq!(f.next_level_experience(), threshold);
    }
    f.level = 1; f.experience = u32::MAX;
    f.apply_experience(6, 2, &rules());
    assert_eq!(f.experience, 1);
    f.base_stats[0] = u16::MAX;
    f.limit_stats[0] = u16::MAX;
    f.apply_experience(1200, 2, &rules());
    assert_eq!((f.base_stats[0], f.limit_stats[0]), (1, 2));
}

#[test]
fn meter_signed_overflow_clipping_and_non_three_reset() {
    let mut f = FairyProgression::fresh(0).unwrap();
    f.apply_mob_level(1000, 3, &rules());
    assert_eq!(f.meter, 200);
    f.apply_mob_level(1000, 0, &rules());
    assert_eq!(f.meter, 2);
    f.apply_mob_level(-1000, 3, &rules());
    assert_eq!(f.meter, 0);
    f.apply_mob_level(i32::MAX, 3, &rules());
    assert_eq!(f.meter, 0);
}

#[test]
fn decoded_balance_fixture_drives_growth() {
    let bytes = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../build/evidence/guest-package/Payload/zenonia3.app/XlsBalance.zt1")).unwrap();
    let zt = zenonia3_native_core::Zt1Table::parse(&bytes).unwrap();
    let table = zenonia3_native_core::GxlTable::parse(zt.bytes()).unwrap();
    let rules = FairyProgressionRules::from_balance(&table).unwrap();
    assert_eq!(rules.mode_level_caps, [30, 45]);
    assert_eq!(rules.stat_growth, [[10, 2, 1], [6, 2, 2], [4, 3, 2], [1, 4, 3], [1, 8, 2]]);
    assert_eq!(rules.meter_coefficient, 10);
    let mut f = FairyProgression::fresh(0).unwrap();
    f.apply_experience(1200, 2, &rules).unwrap();
    assert_eq!(f.base_stats[0], 7 + table.field_u16(0x141, 0).unwrap());
}

#[test]
fn observation_and_tiny_awards_do_not_invent_experience_or_rewards() {
    let mut f = FairyProgression::fresh(1).unwrap();
    let before = f;
    for _ in 0..10 {
        assert!(f.alive());
        assert_eq!(f.next_level_experience(), 400);
        assert_eq!(f.meter_limit(), 200);
    }
    assert_eq!(f, before);
    let event = f.apply_kill_award(0, 1, 0, 3, &rules()).unwrap();
    assert_eq!(event.experience_input, 1);
    assert!(!event.level_raised);
    assert_eq!((f.level, f.experience, f.meter), (1, 0, 10));
}

fn follow_gates() -> FairyFollowGates {
    FairyFollowGates { resource_ready: true, parent_alive: true, script_depth: 0,
        parent_update_enabled: true, item_target_present: false }
}

#[test]
fn follow_rng_order_and_inclusive_asymmetric_box() {
    for ground in [[80, 90], [100, 100], [79, 90], [101, 100]] {
        let mut f = FairyFollowState::from_spawn_ground(ground, 0).unwrap();
        let mut rng = combat::CombatRng::new(1);
        let mut expected = combat::CombatRng::new(1);
        for bound in [3, 3, 2, 2] { expected.roll(bound); }
        expected.roll(if ground[0] >= 80 && ground[0] <= 100 { 10 } else { 3 });
        let out = f.eligible_player_follow_step([100, 100], false, 3, follow_gates(), &mut rng).unwrap();
        assert_eq!(rng.seed(), expected.seed());
        let dy = if ground == [79, 90] { 4 } else { -4 };
        assert_eq!(out.velocity, [4, dy]);
        assert_eq!(f.ground, [ground[0] + 4, ground[1] + i16::from(dy)]);
        assert_eq!((f.height, f.frame, out.trail_effect), (45, 1, Some(56)));
    }
}

#[test]
fn distant_follow_signed_byte_velocity_and_movement_threshold() {
    for (moving, expected) in [(false, [4, 4]), (true, [11, 3])] {
        let mut f = FairyFollowState::from_spawn_ground([40, 40], 2).unwrap();
        let mut rng = combat::CombatRng::new(1);
        let out = f.eligible_player_follow_step([100, 100], moving, 1, follow_gates(), &mut rng).unwrap();
        assert_eq!(out.velocity, expected);
    }
    let mut f = FairyFollowState::from_spawn_ground([i16::MIN, 0], 0).unwrap();
    let mut rng = combat::CombatRng::new(1);
    let out = f.eligible_player_follow_step([i16::MAX, 0], true, 1, follow_gates(), &mut rng).unwrap();
    assert_eq!(out.velocity[0], 3);
    assert_eq!(f.ground[0], i16::MIN + 3);
}

#[test]
fn follow_pause_visibility_readonly_camera_and_unsupported_target() {
    let mut f = FairyFollowState::from_spawn_ground([100, 100], 1).unwrap();
    let before = f;
    let mut rng = combat::CombatRng::new(1);
    for gates in [FairyFollowGates { script_depth: 1, ..follow_gates() },
        FairyFollowGates { parent_alive: false, ..follow_gates() },
        FairyFollowGates { resource_ready: false, ..follow_gates() }] {
        f.eligible_player_follow_step([0, 0], false, 0, gates, &mut rng).unwrap();
        assert!(f.draw_record([0, 0], gates).is_none());
        assert_eq!(f, before);
        assert_eq!(rng.seed(), 1);
    }
    assert!(f.eligible_player_follow_step([0, 0], false, 0,
        FairyFollowGates { item_target_present: true, ..follow_gates() }, &mut rng).is_none());
    assert_eq!(f, before);
    let draw = f.draw_record([13, -7], follow_gates()).unwrap();
    assert_eq!(draw.anchor, [87, 77]);
    assert_eq!(draw.palette, 2);
    assert_eq!(f, before);
    f.eligible_player_follow_step([0, 0], false, 0,
        FairyFollowGates { parent_update_enabled: false, ..follow_gates() }, &mut rng).unwrap();
    assert_eq!(f.frame, 1);
    assert_eq!(f.ground, before.ground);
    assert_eq!(rng.seed(), 1);
}

#[test]
fn authored_fairy_animation_fixture_is_single_three_frame_loop() {
    use std::io::Read;
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../build/evidence/guest-package/Payload/zenonia3.app/");
    let bytes = std::fs::read(format!("{root}{FAIRY_SPRITE_ASSET}")).unwrap();
    let start = u32::from_le_bytes(bytes[12..16].try_into().unwrap()) as usize;
    let mut wrapped = b"PZA\x01".to_vec();
    wrapped.extend_from_slice(&bytes[start..]);
    let pza = zenonia3_native_core::PzaResource::parse(&wrapped).unwrap();
    let action = pza.action(0).unwrap();
    assert!(pza.action(1).is_none());
    assert_eq!(action.entry_count(), 3);
    for index in 0..3 {
        let e = action.entry(index).unwrap();
        assert_eq!((e.image_index(), e.dx(), e.dy(), e.flags()), (index as u16, 0, 0, [1, 0]));
    }
    let palettes = std::fs::read(format!("{root}{FAIRY_PALETTE_ASSET}")).unwrap();
    assert_eq!(&palettes[..2], &[0x30, 4]);
    let mut expanded = Vec::new();
    flate2::read::ZlibDecoder::new(&bytes[766..]).read_to_end(&mut expanded).unwrap();
    assert_eq!(expanded.len(), 25);
    let mut f = FairyFollowState::from_spawn_ground([0, 0], 0).unwrap();
    let mut rng = combat::CombatRng::new(1);
    for expected in [1, 2, 0, 1] {
        f.eligible_player_follow_step([0, 0], false, 1,
            FairyFollowGates { parent_update_enabled: false, ..follow_gates() }, &mut rng).unwrap();
        assert_eq!(f.frame, expected);
    }
}

#[test]
fn near_player_one_in_ten_override_and_separate_visibility_bits() {
    let mut f = FairyFollowState::from_spawn_ground([100, 100], 3).unwrap();
    let mut rng = combat::CombatRng::new(5);
    let out = f.eligible_player_follow_step([100, 100], false, 6, follow_gates(), &mut rng).unwrap();
    assert_eq!(out.velocity, [1, 1]);
    assert_eq!(out.trail_effect, Some(59));
    assert_eq!(f.ground, [101, 101]);
    f.update_enabled = false;
    let before = f;
    let seed = rng.seed();
    f.eligible_player_follow_step([0, 0], true, 7, follow_gates(), &mut rng).unwrap();
    assert_eq!(f, before);
    assert_eq!(rng.seed(), seed);
    assert!(f.draw_record([0, 0], follow_gates()).is_some());
    f.draw_enabled = false;
    assert!(f.draw_record([0, 0], follow_gates()).is_none());
}

fn skill_rules() -> FairySkillRules {
    FairySkillRules { base_threshold: 30, level_step: 1 }
}

fn skill_context() -> FairySkillContext {
    FairySkillContext { skill_level: 0, hp: 100, max_hp: 100, sp: 50, max_sp: 100,
        skill_active: false, parent_ready: true }
}

#[test]
fn fresh_fairy_skill_phase_is_empty_and_consumes_no_rng() {
    let mut rng = combat::CombatRng::new(7);
    let outcomes = fairy_pre_follow_skill_gates(&mut rng, &[], skill_context(), skill_rules());
    assert!(outcomes.is_empty());
    assert_eq!(rng.seed(), 7);
    for context in [FairySkillContext { skill_active: true, ..skill_context() },
        FairySkillContext { parent_ready: false, ..skill_context() }] {
        let slots = [FairySkillSlot { kind: 5, skill_type: 0, stone_bonus: -100 }];
        assert!(fairy_pre_follow_skill_gates(&mut rng, &slots, context, skill_rules()).is_empty());
        assert_eq!(rng.seed(), 7);
    }
}

#[test]
fn skill_slots_roll_once_each_in_order_and_empty_slots_skip_without_rolls() {
    let slots = [
        FairySkillSlot { kind: 5, skill_type: 0, stone_bonus: -100 },
        FairySkillSlot { kind: -1, skill_type: 0, stone_bonus: 0 },
        FairySkillSlot { kind: 9, skill_type: 0, stone_bonus: 100 },
    ];
    let mut rng = combat::CombatRng::new(11);
    let mut reference = combat::CombatRng::new(11);
    let outcomes = fairy_pre_follow_skill_gates(&mut rng, &slots, skill_context(), skill_rules());
    assert_eq!(outcomes.len(), 3);
    assert_eq!((outcomes[0].slot, outcomes[0].fired, outcomes[0].executed), (0, true, true));
    assert_eq!((outcomes[1].fired, outcomes[1].executed), (false, false));
    assert_eq!((outcomes[2].fired, outcomes[2].executed), (false, false));
    for _ in 0..2 { reference.roll(100); }
    assert_eq!(rng.seed(), reference.seed());
    let empty = fairy_pre_follow_skill_gates(&mut rng,
        &[FairySkillSlot { kind: -1, skill_type: 0, stone_bonus: 0 }], skill_context(), skill_rules());
    assert_eq!(empty[0], FairySkillOutcome { slot: 0, fired: false, executed: false });
    assert_eq!(rng.seed(), reference.seed());
}

#[test]
fn skill_threshold_boundary_is_roll_plus_one_at_least_threshold() {
    let mut reference = combat::CombatRng::new(21);
    let first = reference.roll(100);
    for (bonus, expected) in [(first - 31, false), (first - 30, true)] {
        let slots = [FairySkillSlot { kind: 2, skill_type: 0, stone_bonus: bonus as i16 }];
        let context = FairySkillContext { skill_level: 2, ..skill_context() };
        let mut rng = combat::CombatRng::new(21);
        let outcomes = fairy_pre_follow_skill_gates(&mut rng, &slots, context, skill_rules());
        assert_eq!(outcomes[0].fired, expected, "threshold {} vs roll {}", 31 + bonus, first);
    }
}

#[test]
fn low_resources_decide_execution_and_hold_types_gate_each_resource() {
    let base = [FairySkillSlot { kind: 4, skill_type: 0x1d, stone_bonus: -100 },
        FairySkillSlot { kind: 6, skill_type: 0x22, stone_bonus: -100 },
        FairySkillSlot { kind: 8, skill_type: 7, stone_bonus: -100 }];
    let mut rng = combat::CombatRng::new(31);
    let healthy = FairySkillContext { hp: 100, max_hp: 100, sp: 100, max_sp: 100, ..skill_context() };
    let outcomes = fairy_pre_follow_skill_gates(&mut rng, &base, healthy, skill_rules());
    assert_eq!(outcomes.iter().map(|o| o.executed).collect::<Vec<_>>(), [false, false, true]);
    let low_sp = FairySkillContext { hp: 100, max_hp: 100, sp: 10, max_sp: 100, ..skill_context() };
    let outcomes = fairy_pre_follow_skill_gates(&mut rng, &base, low_sp, skill_rules());
    assert_eq!(outcomes.iter().map(|o| o.executed).collect::<Vec<_>>(), [false, true, true]);
    let low_hp = FairySkillContext { hp: 10, max_hp: 100, sp: 100, max_sp: 100, ..skill_context() };
    let outcomes = fairy_pre_follow_skill_gates(&mut rng, &base, low_hp, skill_rules());
    assert_eq!(outcomes.iter().map(|o| o.executed).collect::<Vec<_>>(), [true, true, true]);
    let boundary = FairySkillContext { hp: 80, max_hp: 100, sp: 80, max_sp: 100, ..skill_context() };
    let outcomes = fairy_pre_follow_skill_gates(&mut rng, &base, boundary, skill_rules());
    assert_eq!(outcomes.iter().map(|o| o.executed).collect::<Vec<_>>(), [false, false, true]);
    let minimum_unit = FairySkillContext { hp: 0, max_hp: 1, sp: 0, max_sp: 1, ..skill_context() };
    let outcomes = fairy_pre_follow_skill_gates(&mut rng, &base, minimum_unit, skill_rules());
    assert_eq!(outcomes.iter().map(|o| o.executed).collect::<Vec<_>>(), [true, true, true]);
}
