use flate2::read::ZlibDecoder;
use sha2::{Digest, Sha256};
use std::fmt;
use std::io::{Cursor, Read};
use zip::ZipArchive;

pub mod animation_player;
pub mod combat;
pub mod engine;
pub mod fairy;
pub mod font;
pub mod inventory;
pub mod map_navigation;
pub mod mpl;
pub mod ptc;
pub mod quests;
pub mod script;
pub mod tables;
pub mod titles;

pub struct NativeTitlePresentation(titles::TitlePresentation);

#[no_mangle]
pub extern "C" fn z3_native_title_presentation_create() -> *mut NativeTitlePresentation {
    Box::into_raw(Box::new(NativeTitlePresentation(titles::TitlePresentation::default())))
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_title_presentation_destroy(state: *mut NativeTitlePresentation) {
    if !state.is_null() { drop(unsafe { Box::from_raw(state) }); }
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_title_presentation_present(state: *mut NativeTitlePresentation) {
    if let Some(state) = unsafe { state.as_mut() } { state.0.present(); }
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_title_presentation_update(state: *mut NativeTitlePresentation) {
    if let Some(state) = unsafe { state.as_mut() } { state.0.manager_update_before_pause(); }
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_title_presentation_lockout(state: *const NativeTitlePresentation) -> u32 {
    unsafe { state.as_ref() }.map_or(0, |state| u32::from(state.0.lockout_updates()))
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_title_presentation_callback(state: *const NativeTitlePresentation,
    event: u32, script_state: i32) -> u32 {
    let Some(state) = (unsafe { state.as_ref() }) else { return 0; };
    let result = state.0.callback(event, script_state);
    if !result.accepted { return 0; }
    result.actions.iter().fold(1, |flags, action| flags | match action {
        titles::TitlePresentationAction::ClearAllPopups => 2,
        titles::TitlePresentationAction::SetPause(false) => 4,
        titles::TitlePresentationAction::RestoreController => 8,
        _ => 0,
    })
}

#[repr(C)]
#[derive(Default)]
pub struct NativePlayerAttackState {
    pub pza_action: u32,
    pub frame: u32,
    pub frame_count: u32,
    pub combo: u32,
    pub basic_active: u32,
    pub contact_armed: u32,
    pub pending: u32,
    pub commit_id: u64,
}

#[repr(C)]
#[derive(Default)]
pub struct NativeMobCombatState {
    pub hp: i32,
    pub max_hp: i32,
    pub sp: i32,
    pub max_sp: i32,
    pub action: u32,
    pub frame: u32,
    pub death_phase: u32,
    pub reaction_height: i32,
}

pub struct NativeCombatEvent {
    pub(crate) event: Option<engine::EngineCombatEvent>,
    pub(crate) notification_cursor: usize,
}

#[repr(C)]
#[derive(Default)]
pub struct NativeFairyProgression {
    pub experience: u32,
    pub meter: i32,
    pub level: u8,
    pub active: u8,
    pub rune_kind: u8,
    pub selected_stat: u8,
    pub base_stats: [u16; 4],
    pub limit_stats: [u16; 4],
}

#[repr(C)]
pub struct NativeTitleItemGrant {
    pub item: [u8; inventory::ITEM_RECORD_SIZE],
    pub slot: i32,
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_engine_quest_ready_feedback(engine: *mut engine::NativeEngine) -> bool {
    unsafe { engine.as_mut() }.is_some_and(|engine| engine.apply_ordinary_quest_ready_feedback())
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_engine_title_rewards_supported(engine: *const engine::NativeEngine) -> bool {
    unsafe { engine.as_ref() }.is_some_and(|engine| engine.title_rewards_supported())
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_engine_grant_title_reward(engine: *mut engine::NativeEngine,
    item_id: i16, quality: i32, output: *mut NativeTitleItemGrant) -> u32 {
    let Some(output) = (unsafe { output.as_mut() }) else { return 0; };
    *output = NativeTitleItemGrant { item: [0; inventory::ITEM_RECORD_SIZE], slot: -1 };
    let Some(engine) = (unsafe { engine.as_mut() }) else { return 0; };
    match engine.grant_title_reward(item_id, quality) {
        Ok(grant) => {
            output.item = *grant.item.raw();
            output.slot = grant.slot.map_or(-1, |slot| slot as i32);
            if grant.slot.is_some() { 1 } else { 2 }
        }
        Err(_) => 0,
    }
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_engine_fairy_progression(engine: *const engine::NativeEngine,
    output: *mut NativeFairyProgression) -> bool {
    let Some(output) = (unsafe { output.as_mut() }) else { return false; };
    *output = NativeFairyProgression::default();
    let Some(fairy) = (unsafe { engine.as_ref() }).and_then(|engine| engine.fairy_progression()) else { return false; };
    *output = NativeFairyProgression { experience: fairy.experience, meter: fairy.meter,
        level: fairy.level, active: u8::from(fairy.active), rune_kind: fairy.rune_kind,
        selected_stat: fairy.selected_stat, base_stats: fairy.base_stats, limit_stats: fairy.limit_stats };
    true
}

#[repr(C)]
#[derive(Default)]
pub struct NativeCombatDamage {
    pub contact: u64,
    pub generation: u64,
    pub record: u32,
    pub nominal_damage: i32,
    pub applied_damage: i32,
    pub hp_after: i32,
    pub critical: u32,
    pub receive_accepted: u32,
    pub became_dead: u32,
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_combat_event_damage(event: *const NativeCombatEvent, output: *mut NativeCombatDamage) -> bool {
    let Some(output) = (unsafe { output.as_mut() }) else { return false; };
    *output = NativeCombatDamage::default();
    let Some(engine::EngineCombatEvent::ContactDamage { contact, target, outgoing, application, receive_accepted }) =
        (unsafe { event.as_ref() }).and_then(|event| event.event.as_ref()) else { return false; };
    *output = NativeCombatDamage { contact: *contact, generation: target.generation, record: target.slot,
        nominal_damage: application.nominal_damage, applied_damage: application.applied_damage,
        hp_after: application.hp_after, critical: u32::from(outgoing.critical),
        receive_accepted: u32::from(*receive_accepted), became_dead: u32::from(application.became_dead) };
    true
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_engine_pop_combat_event(engine: *mut engine::NativeEngine) -> *mut NativeCombatEvent {
    let Some(engine) = (unsafe { engine.as_mut() }) else { return std::ptr::null_mut(); };
    engine.pop_combat_event().map_or(std::ptr::null_mut(), |event|
        Box::into_raw(Box::new(NativeCombatEvent { event: Some(event), notification_cursor: 0 })))
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_combat_event_destroy(event: *mut NativeCombatEvent) {
    if !event.is_null() { drop(unsafe { Box::from_raw(event) }); }
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_combat_event_kind(event: *const NativeCombatEvent) -> u32 {
    let Some(event) = (unsafe { event.as_ref() }).and_then(|event| event.event.as_ref()) else { return 0; };
    match event {
        engine::EngineCombatEvent::Unsupported(_) => 1,
        engine::EngineCombatEvent::ContactDamage { .. } => 2,
        engine::EngineCombatEvent::ContactResult { .. } => 3,
        engine::EngineCombatEvent::HitFx(_) => 4,
        engine::EngineCombatEvent::DeathQueued(_) => 5,
        engine::EngineCombatEvent::DeathDrop(_) => 6,
        engine::EngineCombatEvent::DeathFinalized(_) => 7,
        engine::EngineCombatEvent::RewardsApplied { .. } => 8,
        engine::EngineCombatEvent::MobAttackStarted { .. } => 9,
        engine::EngineCombatEvent::PlayerDamaged { .. } => 10,
        engine::EngineCombatEvent::PlayerHitFx { .. } => 11,
        engine::EngineCombatEvent::PlayerKnockRequested { .. } => 12,
    }
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_engine_set_fairy_quest_state(engine: *mut engine::NativeEngine, state: i8) -> bool {
    let Some(engine) = (unsafe { engine.as_mut() }) else { return false; };
    engine.set_fairy_quest_six_state(state);
    true
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_engine_set_combat_viewport(engine: *mut engine::NativeEngine,
    x: f32, y: f32, width: i32, height: i32) -> bool {
    let Some(engine) = (unsafe { engine.as_mut() }) else { return false; };
    engine.set_combat_viewport(map_navigation::WorldPoint { x, y }, width, height)
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_engine_combat_support(engine: *const engine::NativeEngine) -> u32 {
    let Some(engine) = (unsafe { engine.as_ref() }) else { return 4; };
    native_combat_support(engine.ordinary_combat_support())
}

fn native_combat_support(support: engine::OrdinaryCombatSupport) -> u32 {
    match support {
        engine::OrdinaryCombatSupport::NotInitialized => 0,
        engine::OrdinaryCombatSupport::Ready => 1,
        engine::OrdinaryCombatSupport::MissingData => 2,
        engine::OrdinaryCombatSupport::UnsupportedRestore => 3,
        engine::OrdinaryCombatSupport::UnsupportedContext => 4,
    }
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_engine_initialize_fresh_combat(engine: *mut engine::NativeEngine,
    fairy_present: bool, graphics_quality: i32) -> u32 {
    let Some(engine) = (unsafe { engine.as_mut() }) else { return 4; };
    if engine.ordinary_combat_support() == engine::OrdinaryCombatSupport::Ready { return 4; }
    engine.set_ordinary_fairy_present(fairy_present);
    engine.set_combat_graphics_quality(graphics_quality);
    match engine.initialize_fresh_normal_combat() {
        Ok(()) => 1,
        Err(reason) => native_combat_support(reason),
    }
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_engine_load_combat_tables(engine: *mut engine::NativeEngine,
    chars: *const u8, chars_len: usize, balance: *const u8, balance_len: usize,
    maps: *const u8, maps_len: usize) -> bool {
    let Some(engine) = (unsafe { engine.as_mut() }) else { return false; };
    if chars.is_null() || balance.is_null() || maps.is_null() { return false; }
    engine.load_ordinary_combat_tables(unsafe { std::slice::from_raw_parts(chars, chars_len) },
        unsafe { std::slice::from_raw_parts(balance, balance_len) },
        unsafe { std::slice::from_raw_parts(maps, maps_len) }).is_ok()
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_engine_load_mob_animation(engine: *mut engine::NativeEngine, sprite_id: u16, data: *const u8, len: usize) -> bool {
    let Some(engine) = (unsafe { engine.as_mut() }) else { return false; };
    if data.is_null() { return false; }
    engine.load_mob_animation(sprite_id, unsafe { std::slice::from_raw_parts(data, len) }).is_ok()
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_engine_mob_combat_state(engine: *const engine::NativeEngine, record: u32, output: *mut NativeMobCombatState) -> bool {
    let (Some(engine), Some(output)) = (unsafe { engine.as_ref() }, unsafe { output.as_mut() }) else { return false; };
    *output = NativeMobCombatState::default();
    let Some(mob) = engine.mob_combat_snapshot(record) else { return false; };
    let phase = match mob.death_phase {
        combat::MobDeathPhase::Living => 0, combat::MobDeathPhase::QueueRewards => 1,
        combat::MobDeathPhase::WaitAnimation => 2, combat::MobDeathPhase::InstallCorpseTimer => 3,
        combat::MobDeathPhase::WaitCorpseTimer => 4, combat::MobDeathPhase::Finalized => 5,
    };
    *output = NativeMobCombatState { hp: mob.hp, max_hp: mob.max_hp, sp: mob.sp, max_sp: mob.max_sp,
        action: u32::from(mob.action), frame: mob.frame as u32, death_phase: phase,
        reaction_height: i32::from(mob.reaction_height) };
    true
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_engine_load_player_attack_data(engine: *mut engine::NativeEngine,
    pc_new: *const u8, new_len: usize, pc_action: *const u8, action_len: usize,
    pza: *const u8, pza_len: usize, class: u8) -> bool {
    let Some(engine) = (unsafe { engine.as_mut() }) else { return false; };
    if pc_new.is_null() || pc_action.is_null() || pza.is_null() { return false; }
    engine.load_player_attack_data(unsafe { std::slice::from_raw_parts(pc_new, new_len) },
        unsafe { std::slice::from_raw_parts(pc_action, action_len) },
        unsafe { std::slice::from_raw_parts(pza, pza_len) }, class).is_ok()
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_engine_player_attack_state(engine: *const engine::NativeEngine, output: *mut NativePlayerAttackState) -> bool {
    let (Some(engine), Some(output)) = (unsafe { engine.as_ref() }, unsafe { output.as_mut() }) else { return false; };
    *output = NativePlayerAttackState::default();
    let Some(state) = engine.player_attack_state() else { return false; };
    *output = NativePlayerAttackState { pza_action: state.pza_action as u32, frame: state.frame as u32,
        frame_count: state.frame_count as u32, combo: u32::from(state.committed_combo),
        basic_active: u32::from(state.basic_active), contact_armed: u32::from(state.contact_armed),
        pending: u32::from(state.pending), commit_id: state.commit_id };
    true
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_engine_attack_input_at(engine: *mut engine::NativeEngine, pressed: bool, timestamp_ms: u64) -> bool {
    let Some(engine) = (unsafe { engine.as_mut() }) else { return false; };
    engine.set_attack_input_at(pressed, timestamp_ms);
    true
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_engine_set_ordinary_attack_context(engine: *mut engine::NativeEngine, battle_map: bool, input_enabled: bool, animation_enabled: bool) -> bool {
    let Some(engine) = (unsafe { engine.as_mut() }) else { return false; };
    engine.set_player_attack_context(engine::PlayerAttackContext {
        battle_map, input_enabled, animation_updates_enabled: animation_enabled,
        ..engine::PlayerAttackContext::default()
    });
    true
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct NativeParticleDraw {
    pub x: i32,
    pub y: i32,
    pub strength: i32,
    pub bitmap: u16,
    pub mode: u16,
}

#[repr(C)]
#[derive(Default)]
pub struct NativeHitLineDraw {
    pub x0: i32,
    pub y0: i32,
    pub x1: i32,
    pub y1: i32,
    pub argb: u32,
}

#[no_mangle]
pub extern "C" fn z3_native_hit_line_create(x: i16, y: i16, hit_height: i32, angle: i16,
    shift: u8, budget: i32, length: i16, thickness: i16) -> *mut combat::HitLineState {
    combat::HitLineState::from_hit([x, y], hit_height, angle, shift, budget, length, thickness)
        .map_or(std::ptr::null_mut(), |line| Box::into_raw(Box::new(line)))
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_combat_event_hit_line_count(event: *const NativeCombatEvent) -> usize {
    match (unsafe { event.as_ref() }).and_then(|event| event.event.as_ref()) {
        Some(engine::EngineCombatEvent::HitFx(fx)) => fx.lines.len(),
        _ => 0,
    }
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_combat_event_create_hit_line(event: *const NativeCombatEvent,
    index: usize) -> *mut combat::HitLineState {
    let Some(engine::EngineCombatEvent::HitFx(fx)) = (unsafe { event.as_ref() }).and_then(|event| event.event.as_ref())
        else { return std::ptr::null_mut(); };
    let Some(line) = fx.lines.get(index) else { return std::ptr::null_mut(); };
    z3_native_hit_line_create(fx.origin.x as i16, fx.origin.y as i16, fx.origin_height,
        line.angle as i16, fx.radius_shift, i32::from(line.budget), i16::from(line.length), i16::from(line.thickness))
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_hit_line_destroy(line: *mut combat::HitLineState) {
    if !line.is_null() { drop(unsafe { Box::from_raw(line) }); }
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_hit_line_step(line: *mut combat::HitLineState,
    application_byte_24: u8, script_manager_state: i32) -> bool {
    let Some(line) = (unsafe { line.as_mut() }) else { return false; };
    line.step_if_unpaused(application_byte_24, script_manager_state);
    line.alive()
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_hit_line_draws(line: *const combat::HitLineState,
    camera_x: i16, camera_y: i16, height_offset: i16, output: *mut NativeHitLineDraw, capacity: usize) -> usize {
    let Some(line) = (unsafe { line.as_ref() }) else { return 0; };
    let draws = line.draw_endpoints([camera_x, camera_y], height_offset);
    if !output.is_null() && capacity >= draws.len() {
        for (index, draw) in draws.iter().enumerate() {
            unsafe { output.add(index).write(NativeHitLineDraw { x0: draw.start[0], y0: draw.start[1],
                x1: draw.end[0], y1: draw.end[1], argb: draw.argb }); }
        }
    }
    draws.len()
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_engine_seed_gameplay_rng(engine: *mut engine::NativeEngine, seed: u32) -> bool {
    let Some(engine) = (unsafe { engine.as_mut() }) else { return false; };
    engine.seed_gameplay_rng(seed);
    true
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_particle_step(emitter: *mut ptc::Ptc001Emitter, engine: *mut engine::NativeEngine, camera_x: i16, camera_y: i16, pool_available: *mut usize) -> bool {
    let (Some(emitter), Some(engine), Some(pool)) = (unsafe { emitter.as_mut() }, unsafe { engine.as_mut() }, unsafe { pool_available.as_mut() }) else { return false; };
    emitter.eligible_step([camera_x, camera_y], engine.gameplay_rng_mut(), pool).is_ok()
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_particle_create(data: *const u8, len: usize) -> *mut ptc::Ptc001Emitter {
    if data.is_null() { return std::ptr::null_mut(); }
    let bytes = unsafe { std::slice::from_raw_parts(data, len) };
    let Ok(config) = ptc::PtcFile::parse(bytes) else { return std::ptr::null_mut(); };
    let Ok(emitter) = ptc::Ptc001Emitter::new(&config, [240, 160]) else { return std::ptr::null_mut(); };
    Box::into_raw(Box::new(emitter))
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_particle_destroy(emitter: *mut ptc::Ptc001Emitter) {
    if !emitter.is_null() { drop(unsafe { Box::from_raw(emitter) }); }
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_particle_draws(emitter: *const ptc::Ptc001Emitter, camera_x: i16, camera_y: i16, output: *mut NativeParticleDraw, capacity: usize) -> usize {
    let Some(emitter) = (unsafe { emitter.as_ref() }) else { return 0; };
    let records = emitter.draw_records_at([camera_x, camera_y]);
    if output.is_null() { return records.len(); }
    let count = capacity.min(records.len());
    for (index, record) in records.iter().take(count).enumerate() {
        unsafe { output.add(index).write(NativeParticleDraw { x: record.position[0], y: record.position[1], strength: record.strength, bitmap: record.bitmap, mode: record.mode }); }
    }
    count
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_engine_cancel_direction_input(engine: *mut engine::NativeEngine) -> bool {
    let Some(engine) = (unsafe { engine.as_mut() }) else { return false; };
    engine.cancel_direction_input();
    true
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_engine_restore_direction_input_at(engine: *mut engine::NativeEngine, x: f32, y: f32, timestamp_ms: u64) -> bool {
    let Some(engine) = (unsafe { engine.as_mut() }) else { return false; };
    if !x.is_finite() || !y.is_finite() { return false; }
    engine.restore_direction_input_at(x, y, timestamp_ms);
    true
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_engine_direction_input_at(engine: *mut engine::NativeEngine, x: f32, y: f32, timestamp_ms: u64) -> bool {
    let Some(engine) = (unsafe { engine.as_mut() }) else { return false; };
    if !x.is_finite() || !y.is_finite() { return false; }
    engine.set_direction_input_at(x, y, timestamp_ms);
    true
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_script_player_take_world_effect_flags(player: *mut script::ScriptPlayer, flags: *mut u8) -> bool {
    let (Some(player), Some(flags)) = (unsafe { player.as_mut() }, unsafe { flags.as_mut() }) else { return false; };
    player.consume_host_events(|event| {
        if let (48, [value]) = (event.opcode, event.operands.as_slice()) {
            *flags = *value as u8;
            true
        } else { false }
    }) > 0
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_engine_player_surface_attribute(engine: *const engine::NativeEngine) -> u8 {
    (unsafe { engine.as_ref() }).map_or(1, engine::NativeEngine::player_map_attribute)
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_engine_actor_surface_attribute(engine: *const engine::NativeEngine, selector: u32) -> u8 {
    (unsafe { engine.as_ref() }).map_or(1, |engine| engine.actor_map_attribute(selector))
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_engine_actor_is_flying(engine: *const engine::NativeEngine, selector: u32, table_data: *const u8, table_len: usize) -> bool {
    let Some(actor) = (unsafe { engine.as_ref() }).and_then(|engine| engine.actor(selector)) else { return true; };
    if actor.category == 0 { return false; }
    if actor.category != 1 || table_data.is_null() { return true; }
    let Ok(table) = tables::XlsNPC::parse(unsafe { std::slice::from_raw_parts(table_data, table_len) }) else { return true; };
    table.unknown_2(actor.table_id as usize).is_none_or(|kind| kind == 3)
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_engine_actor_shadow_frame(engine: *const engine::NativeEngine, selector: u32, table_data: *const u8, table_len: usize) -> i32 {
    let Some(actor) = (unsafe { engine.as_ref() }).and_then(|engine| engine.actor(selector)) else { return -1; };
    if actor.category != 0 || actor.table_id == 0xc0 || table_data.is_null() { return -1; }
    let Ok(table) = tables::XlsChar::parse(unsafe { std::slice::from_raw_parts(table_data, table_len) }) else { return -1; };
    if table.unknown_1(actor.table_id as usize) == Some(6) { return -1; }
    table.unknown_4(actor.table_id as usize).map_or(-1, i32::from)
}

#[repr(C)]
#[derive(Default)]
pub struct NativePlayerResources { pub hp: i32, pub max_hp: i32, pub sp: i32, pub max_sp: i32 }

#[no_mangle]
pub unsafe extern "C" fn z3_native_engine_resources(engine: *const engine::NativeEngine, output: *mut NativePlayerResources) -> bool {
    let Some(output) = (unsafe { output.as_mut() }) else { return false; };
    *output = NativePlayerResources::default();
    let Some(state) = (unsafe { engine.as_ref() }).and_then(engine::NativeEngine::resources) else { return false; };
    *output = NativePlayerResources { hp: state.hp, max_hp: state.max_hp, sp: state.sp, max_sp: state.max_sp };
    true
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_engine_load_player_stat_tables(engine: *mut engine::NativeEngine, new_data: *const u8, new_len: usize, up_data: *const u8, up_len: usize) -> bool {
    let Some(engine) = (unsafe { engine.as_mut() }) else { return false; };
    if new_data.is_null() || up_data.is_null() { return false; }
    engine.load_player_stat_tables(unsafe { std::slice::from_raw_parts(new_data, new_len) }, unsafe { std::slice::from_raw_parts(up_data, up_len) })
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_engine_initialize_resources(engine: *mut engine::NativeEngine, class: u8) -> bool {
    (unsafe { engine.as_mut() }).is_some_and(|engine| engine.initialize_player_resources(class))
}

#[repr(C)]
#[derive(Default)]
pub struct NativeDialogueSpeaker {
    pub kind: u32,
    pub table_id: u32,
    pub direction: u32,
    pub expression: i32,
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_dialogue_speaker(
    player: *const script::ScriptPlayer,
    engine: *const engine::NativeEngine,
    output: *mut NativeDialogueSpeaker,
) -> bool {
    let Some(output) = (unsafe { output.as_mut() }) else { return false; };
    *output = NativeDialogueSpeaker::default();
    let (Some(player), Some(engine)) = (unsafe { player.as_ref() }, unsafe { engine.as_ref() }) else { return false; };
    let Some((Some(selector), expression, false)) = player.dialogue_context() else { return false; };
    output.expression = expression;
    if selector == 0 {
        output.kind = 1;
        output.direction = match engine.player_direction() {
            animation_player::PlayerDirection::North => 0,
            animation_player::PlayerDirection::East => 1,
            animation_player::PlayerDirection::West => 3,
            _ => 2,
        };
        return true;
    }
    let Some(actor) = engine.script_actor_record(selector).and_then(|record| engine.actor(record)) else { return false; };
    if actor.category != 1 { return false; }
    output.kind = 2;
    output.table_id = u32::from(actor.table_id);
    output.direction = u32::from(actor.direction);
    true
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_pzf_frame_count(resource: *const animation_player::PzfResource) -> u32 {
    unsafe { resource.as_ref() }.map_or(0, |resource| resource.frame_count() as u32)
}

pub const OPTIONS_SIZE: usize = 712;
pub const NATIVE_SAVE_SIZE: usize = 20;

#[repr(u32)]
#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub enum NativeScreen {
    Title = 0,
    Menu = 1,
    Intro = 2,
    Gameplay = 3,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NativeGameState {
    screen: NativeScreen,
    player_x: f32,
    player_y: f32,
    input_x: f32,
    input_y: f32,
    attack_timer: f32,
    world_width: f32,
    world_height: f32,
}

impl Default for NativeGameState {
    fn default() -> Self {
        Self {
            screen: NativeScreen::Title,
            player_x: 240.0,
            player_y: 160.0,
            input_x: 0.0,
            input_y: 0.0,
            attack_timer: 0.0,
            world_width: 480.0,
            world_height: 320.0,
        }
    }
}

impl NativeGameState {
    pub fn show_title(&mut self) {
        self.screen = NativeScreen::Title;
        self.input_x = 0.0;
        self.input_y = 0.0;
        self.attack_timer = 0.0;
    }

    pub fn show_menu(&mut self) {
        self.screen = NativeScreen::Menu;
        self.input_x = 0.0;
        self.input_y = 0.0;
        self.attack_timer = 0.0;
    }

    pub fn start_new_game(&mut self) {
        self.screen = NativeScreen::Gameplay;
        self.player_x = 240.0;
        self.player_y = 160.0;
        self.input_x = 0.0;
        self.input_y = 0.0;
        self.attack_timer = 0.0;
    }

    pub fn begin_intro(&mut self) {
        self.screen = NativeScreen::Intro;
        self.input_x = 0.0;
        self.input_y = 0.0;
        self.attack_timer = 0.0;
    }

    pub fn set_input(&mut self, x: f32, y: f32) {
        let magnitude = (x * x + y * y).sqrt();
        if magnitude > 1.0 {
            self.input_x = x / magnitude;
            self.input_y = y / magnitude;
        } else {
            self.input_x = x;
            self.input_y = y;
        }
    }

    pub fn tick(&mut self, seconds: f32) {
        if self.screen != NativeScreen::Gameplay {
            return;
        }
        let seconds = seconds.clamp(0.0, 0.1);
        self.player_x = (self.player_x + self.input_x * 90.0 * seconds)
            .clamp(12.0, (self.world_width - 12.0).max(12.0));
        self.player_y = (self.player_y + self.input_y * 90.0 * seconds)
            .clamp(12.0, (self.world_height - 12.0).max(12.0));
        self.attack_timer = if self.attack_timer <= seconds + f32::EPSILON {
            0.0
        } else {
            self.attack_timer - seconds
        };
    }

    pub fn attack(&mut self) {
        if self.screen == NativeScreen::Gameplay {
            self.attack_timer = 0.6;
        }
    }

    pub fn set_world_size(&mut self, width: f32, height: f32) {
        if width.is_finite() && height.is_finite() && width > 0.0 && height > 0.0 {
            self.world_width = width;
            self.world_height = height;
        }
    }

    pub fn screen(&self) -> NativeScreen {
        self.screen
    }

    pub fn player_position(&self) -> (f32, f32) {
        (self.player_x, self.player_y)
    }

    pub fn attack_active(&self) -> bool {
        self.attack_timer > 0.0
    }

    pub fn save_bytes(&self) -> [u8; NATIVE_SAVE_SIZE] {
        let mut bytes = [0u8; NATIVE_SAVE_SIZE];
        bytes[0..4].copy_from_slice(b"Z3NS");
        bytes[4..6].copy_from_slice(&1u16.to_le_bytes());
        bytes[8..12].copy_from_slice(&self.player_x.to_le_bytes());
        bytes[12..16].copy_from_slice(&self.player_y.to_le_bytes());
        let checksum = save_checksum(&bytes[0..16]);
        bytes[16..20].copy_from_slice(&checksum.to_le_bytes());
        bytes
    }

    pub fn load_bytes(&mut self, bytes: &[u8]) -> bool {
        if bytes.len() != NATIVE_SAVE_SIZE
            || &bytes[0..4] != b"Z3NS"
            || u16::from_le_bytes(bytes[4..6].try_into().unwrap()) != 1
            || u32::from_le_bytes(bytes[16..20].try_into().unwrap()) != save_checksum(&bytes[0..16])
        {
            return false;
        }
        let player_x = f32::from_le_bytes(bytes[8..12].try_into().unwrap());
        let player_y = f32::from_le_bytes(bytes[12..16].try_into().unwrap());
        if !player_x.is_finite() || !player_y.is_finite() {
            return false;
        }
        self.screen = NativeScreen::Gameplay;
        self.player_x = player_x.clamp(12.0, (self.world_width - 12.0).max(12.0));
        self.player_y = player_y.clamp(12.0, (self.world_height - 12.0).max(12.0));
        self.input_x = 0.0;
        self.input_y = 0.0;
        true
    }
}

fn save_checksum(bytes: &[u8]) -> u32 {
    bytes.iter().fold(0x811c9dc5u32, |hash, byte| {
        hash.wrapping_mul(16_777_619) ^ u32::from(*byte)
    })
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct NativeGameSnapshot {
    pub screen: u32,
    pub player_x: f32,
    pub player_y: f32,
    pub attack_active: u32,
}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub enum GraphicsMode {
    Low,
    Medium,
    High,
    Unknown(u8),
}

impl From<u8> for GraphicsMode {
    fn from(value: u8) -> Self {
        match value {
            0 => Self::Low,
            1 => Self::Medium,
            2 => Self::High,
            value => Self::Unknown(value),
        }
    }
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct OptionsFile {
    bytes: Vec<u8>,
}

impl OptionsFile {
    pub fn parse(bytes: &[u8]) -> Result<Self, NativeDataError> {
        if bytes.len() != OPTIONS_SIZE {
            return Err(NativeDataError::InvalidOptionsLength {
                expected: OPTIONS_SIZE,
                actual: bytes.len(),
            });
        }
        Ok(Self {
            bytes: bytes.to_vec(),
        })
    }

    pub fn graphics_mode(&self) -> GraphicsMode {
        GraphicsMode::from(self.bytes[3])
    }

    pub fn requested_frames_per_second(&self) -> u32 {
        (8 + 2 * i32::from(self.bytes[2] as i8)).max(1) as u32
    }

    pub fn frame_period_ms(&self) -> u32 {
        1000 / self.requested_frames_per_second()
    }

    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Zt1Table {
    stored_size: u32,
    expanded_size: u32,
    expanded: Vec<u8>,
}

impl Zt1Table {
    pub fn parse(bytes: &[u8]) -> Result<Self, NativeDataError> {
        if bytes.len() < 8 {
            return Err(NativeDataError::Truncated {
                format: "ZT1",
                actual: bytes.len(),
            });
        }

        let stored_size = u32::from_le_bytes(bytes[0..4].try_into().unwrap());
        let expanded_size = u32::from_le_bytes(bytes[4..8].try_into().unwrap());
        if stored_size as usize != bytes.len() {
            return Err(NativeDataError::HeaderSizeMismatch {
                format: "ZT1",
                declared: stored_size,
                actual: bytes.len(),
            });
        }

        let mut decoder = ZlibDecoder::new(&bytes[8..]);
        let mut expanded = Vec::with_capacity(expanded_size as usize);
        decoder
            .read_to_end(&mut expanded)
            .map_err(|source| NativeDataError::Decompression { source })?;
        if expanded.len() != expanded_size as usize {
            return Err(NativeDataError::ExpandedSizeMismatch {
                format: "ZT1",
                declared: expanded_size,
                actual: expanded.len(),
            });
        }

        Ok(Self {
            stored_size,
            expanded_size,
            expanded,
        })
    }

    pub fn stored_size(&self) -> u32 {
        self.stored_size
    }

    pub fn expanded_size(&self) -> u32 {
        self.expanded_size
    }

    pub fn bytes(&self) -> &[u8] {
        &self.expanded
    }
}

#[derive(Debug, Clone, Eq, PartialEq)]
struct NativeScriptVmInstruction {
    end: usize,
    opcode: u32,
    operand: Option<u32>,
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct NativeScriptVm {
    words: Vec<u32>,
    instructions: Vec<NativeScriptVmInstruction>,
    program_counter: usize,
    elapsed: u32,
    done: bool,
}

impl NativeScriptVm {
    pub fn parse(bytes: &[u8]) -> Result<Self, NativeDataError> {
        let table = Zt1Table::parse(bytes)?;
        if table.bytes().len() < 4 || table.bytes().len() % 4 != 0 {
            return Err(NativeDataError::InvalidIndexedImage {
                format: "script",
                reason: "word stream",
            });
        }
        let words = table.bytes()[4..]
            .chunks_exact(4)
            .map(|word| u32::from_le_bytes(word.try_into().unwrap()))
            .collect::<Vec<_>>();
        if words.is_empty() {
            return Err(NativeDataError::InvalidIndexedImage {
                format: "script",
                reason: "empty word stream",
            });
        }
        let mut instructions = Vec::new();
        let mut cursor = 0usize;
        while cursor + 1 < words.len() {
            let opcode = words[cursor];
            let Some(end) = (words[cursor + 1] as usize)
                .checked_mul(2)
                .and_then(|span| cursor.checked_add(2 + span))
            else {
                break;
            };
            if end > words.len() {
                break;
            }
            instructions.push(NativeScriptVmInstruction {
                end,
                opcode,
                operand: words.get(cursor + 2).copied(),
            });
            cursor = end;
        }
        Ok(Self {
            words,
            instructions,
            program_counter: 0,
            elapsed: 0,
            done: false,
        })
    }

    pub fn step(&mut self, seconds: f32) -> usize {
        if self.done {
            return self.program_counter;
        }
        self.elapsed = self
            .elapsed
            .saturating_add((seconds.clamp(0.0, 0.1) * 1000.0) as u32);
        while self.elapsed >= 80 {
            self.elapsed -= 80;
            self.program_counter += 1;
            if self.program_counter >= self.words.len() {
                self.program_counter = self.words.len();
                self.done = true;
                break;
            }
        }
        self.program_counter
    }

    pub fn program_counter(&self) -> usize {
        self.program_counter
    }

    pub fn opcode(&self) -> Option<u32> {
        self.words.get(self.program_counter).copied()
    }

    pub fn done(&self) -> bool {
        self.done
    }

    fn consumed_skip_target(&self) -> Option<u32> {
        self.instructions
            .iter()
            .rev()
            .find(|instruction| instruction.end <= self.program_counter && instruction.opcode == 10)
            .and_then(|instruction| instruction.operand)
            .filter(|label| *label != 0)
    }

    fn skip_destination(&self, label: u32) -> Option<usize> {
        let target = if label != 0 {
            Some(label)
        } else {
            self.consumed_skip_target()
        }?;
        self.instructions
            .iter()
            .find(|instruction| instruction.opcode == 9 && instruction.operand == Some(target))
            .map(|instruction| instruction.end)
    }

    pub fn skip_able(&self) -> bool {
        self.consumed_skip_target().is_some()
    }

    pub fn skip(&mut self, label: u32) -> bool {
        let Some(destination) = self.skip_destination(label) else {
            return false;
        };
        self.program_counter = destination.min(self.words.len());
        self.done = self.program_counter == self.words.len();
        true
    }
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct GxlTable {
    record_size: u16,
    column_count: u16,
    row_count: u16,
    column_types: Vec<u8>,
    column_offsets: Vec<usize>,
    records: Vec<u8>,
}

impl GxlTable {
    pub fn parse(bytes: &[u8]) -> Result<Self, NativeDataError> {
        if bytes.len() < 10 {
            return Err(NativeDataError::Truncated {
                format: "GXL",
                actual: bytes.len(),
            });
        }
        if &bytes[0..4] != b"GXL\x01" {
            return Err(NativeDataError::InvalidMagic { format: "GXL" });
        }

        let record_size = u16::from_le_bytes(bytes[4..6].try_into().unwrap());
        let column_count = u16::from_le_bytes(bytes[6..8].try_into().unwrap());
        let row_count = u16::from_le_bytes(bytes[8..10].try_into().unwrap());
        let type_table_end = 10usize
            .checked_add(column_count as usize)
            .ok_or(NativeDataError::InvalidTableHeader { format: "GXL" })?;
        if record_size == 0 || type_table_end > bytes.len() {
            return Err(NativeDataError::InvalidTableHeader { format: "GXL" });
        }

        let column_types = bytes[10..type_table_end].to_vec();
        let mut column_offsets = Vec::with_capacity(column_count as usize);
        let mut offset = 0usize;
        for &kind in &column_types {
            let size =
                column_size(kind).ok_or(NativeDataError::InvalidTableHeader { format: "GXL" })?;
            column_offsets.push(offset);
            offset = offset
                .checked_add(size)
                .ok_or(NativeDataError::InvalidTableHeader { format: "GXL" })?;
        }
        if offset != record_size as usize {
            return Err(NativeDataError::InvalidTableHeader { format: "GXL" });
        }

        let records_end = type_table_end
            .checked_add(record_size as usize * row_count as usize)
            .ok_or(NativeDataError::InvalidTableHeader { format: "GXL" })?;
        if records_end != bytes.len() {
            return Err(NativeDataError::InvalidTableHeader { format: "GXL" });
        }

        Ok(Self {
            record_size,
            column_count,
            row_count,
            column_types,
            column_offsets,
            records: bytes[type_table_end..].to_vec(),
        })
    }

    pub fn record_size(&self) -> u16 {
        self.record_size
    }

    pub fn column_count(&self) -> u16 {
        self.column_count
    }

    pub fn row_count(&self) -> u16 {
        self.row_count
    }

    pub fn record_count(&self) -> usize {
        self.row_count as usize
    }

    pub fn column_types(&self) -> &[u8] {
        &self.column_types
    }

    pub fn column_offsets(&self) -> &[usize] {
        &self.column_offsets
    }

    pub fn record(&self, index: usize) -> Option<&[u8]> {
        if index >= self.row_count as usize {
            return None;
        }
        let start = index * self.record_size as usize;
        Some(&self.records[start..start + self.record_size as usize])
    }

    pub fn column_kind(&self, column: usize) -> Option<XlsFieldType> {
        self.column_types.get(column).and_then(|kind| {
            if *kind >= 11 {
                Some(XlsFieldType::Str((*kind - 10) as usize))
            } else {
                column_size(*kind).map(XlsFieldType::from_size)
            }
        })
    }

    fn field_slice(&self, row: usize, column: usize) -> Option<&[u8]> {
        if row >= self.row_count as usize || column >= self.column_count as usize {
            return None;
        }
        let size = column_size(self.column_types[column])?;
        let offset = self.column_offsets[column];
        let record = self.record(row)?;
        record.get(offset..offset + size)
    }

    pub fn field_u8(&self, row: usize, column: usize) -> Option<u8> {
        let slice = self.field_slice(row, column)?;
        Some(slice[0])
    }

    pub fn field_u16(&self, row: usize, column: usize) -> Option<u16> {
        let slice = self.field_slice(row, column)?;
        Some(u16::from_le_bytes(slice.try_into().ok()?))
    }

    pub fn field_u32(&self, row: usize, column: usize) -> Option<u32> {
        let slice = self.field_slice(row, column)?;
        Some(u32::from_le_bytes(slice.try_into().ok()?))
    }

    pub fn field_i8(&self, row: usize, column: usize) -> Option<i8> {
        self.field_u8(row, column).map(|value| value as i8)
    }

    pub fn field_i16(&self, row: usize, column: usize) -> Option<i16> {
        self.field_u16(row, column).map(|value| value as i16)
    }

    pub fn field_i32(&self, row: usize, column: usize) -> Option<i32> {
        self.field_u32(row, column).map(|value| value as i32)
    }

    pub fn field_str(&self, row: usize, column: usize) -> Option<&[u8]> {
        let slice = self.field_slice(row, column)?;
        Some(slice.split(|byte| *byte == 0).next().unwrap_or(slice))
    }
}

fn column_size(kind: u8) -> Option<usize> {
    match kind {
        0 | 1 => Some(1),
        2 | 3 => Some(2),
        4 => Some(4),
        5..=10 => None,
        _ => Some((kind - 10) as usize),
    }
}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub enum XlsFieldType {
    Byte,
    Short,
    Word,
    Str(usize),
}

impl XlsFieldType {
    fn from_size(size: usize) -> Self {
        match size {
            1 => Self::Byte,
            2 => Self::Short,
            _ => Self::Word,
        }
    }
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct GstTable {
    count: u16,
    data_offset: u16,
    offsets: Vec<u16>,
    bytes: Vec<u8>,
}

impl GstTable {
    pub fn parse(bytes: &[u8]) -> Result<Self, NativeDataError> {
        if bytes.len() < 8 {
            return Err(NativeDataError::Truncated {
                format: "GST",
                actual: bytes.len(),
            });
        }
        if &bytes[0..4] != b"GST\x01" {
            return Err(NativeDataError::InvalidMagic { format: "GST" });
        }

        let count = u16::from_le_bytes(bytes[4..6].try_into().unwrap());
        let data_offset = u16::from_le_bytes(bytes[6..8].try_into().unwrap());
        let table_end = 8usize
            .checked_add(count as usize * 2)
            .ok_or(NativeDataError::InvalidTableHeader { format: "GST" })?;
        if data_offset as usize != table_end || data_offset as usize > bytes.len() {
            return Err(NativeDataError::InvalidTableHeader { format: "GST" });
        }

        let count = count.checked_add(1).ok_or(NativeDataError::InvalidTableHeader { format: "GST" })?;
        let mut offsets = Vec::with_capacity(count as usize);
        for index in 0..count as usize {
            let start = 6 + index * 2;
            let offset = u16::from_le_bytes(bytes[start..start + 2].try_into().unwrap());
            if offset as usize > bytes.len() || (index > 0 && offset < offsets[index - 1]) {
                return Err(NativeDataError::InvalidTableHeader { format: "GST" });
            }
            offsets.push(offset);
        }

        Ok(Self {
            count,
            data_offset,
            offsets,
            bytes: bytes.to_vec(),
        })
    }

    pub fn count(&self) -> u16 {
        self.count
    }

    pub fn data_offset(&self) -> u16 {
        self.data_offset
    }

    pub fn entry(&self, index: usize) -> Option<&[u8]> {
        let start = *self.offsets.get(index)? as usize;
        let end = self
            .offsets
            .get(index + 1)
            .map_or(self.bytes.len(), |offset| *offset as usize);
        let value = &self.bytes[start..end];
        Some(value.split(|byte| *byte == 0).next().unwrap_or(value))
    }
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct PzdFrame {
    width: u16,
    height: u16,
    rgba: Vec<u8>,
}

impl PzdFrame {
    pub fn width(&self) -> u16 {
        self.width
    }

    pub fn height(&self) -> u16 {
        self.height
    }

    pub fn rgba(&self) -> &[u8] {
        &self.rgba
    }
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct PzdResource {
    palette: Vec<u16>,
    frames: Vec<PzdFrame>,
}

impl PzdResource {
    pub fn parse(bytes: &[u8]) -> Result<Self, NativeDataError> {
        if bytes.len() < 17 {
            return Err(NativeDataError::Truncated {
                format: "PZD",
                actual: bytes.len(),
            });
        }
        if &bytes[0..4] != b"PZD\x02" {
            return Err(NativeDataError::InvalidMagic { format: "PZD" });
        }

        let palette_count = bytes[8] as usize;
        let palette_end = 9usize
            .checked_add(palette_count.checked_mul(2).ok_or(
                NativeDataError::InvalidIndexedImage {
                    format: "PZD",
                    reason: "palette size overflow",
                },
            )?)
            .ok_or(NativeDataError::InvalidIndexedImage {
                format: "PZD",
                reason: "palette header overflow",
            })?;
        if palette_end.checked_add(8).is_none() || palette_end + 8 > bytes.len() {
            return Err(NativeDataError::Truncated {
                format: "PZD",
                actual: bytes.len(),
            });
        }

        let palette = (0..palette_count)
            .map(|index| {
                let start = 9 + index * 2;
                u16::from_le_bytes(bytes[start..start + 2].try_into().unwrap())
            })
            .collect::<Vec<_>>();
        let expanded_size =
            u32::from_le_bytes(bytes[palette_end..palette_end + 4].try_into().unwrap()) as usize;
        let compressed_size =
            u32::from_le_bytes(bytes[palette_end + 4..palette_end + 8].try_into().unwrap())
                as usize;
        let compressed = &bytes[palette_end + 8..];
        if compressed.len() != compressed_size {
            return Err(NativeDataError::InvalidIndexedImage {
                format: "PZD",
                reason: "compressed size mismatch",
            });
        }

        let mut decoder = ZlibDecoder::new(compressed);
        let mut expanded = Vec::with_capacity(expanded_size);
        decoder.read_to_end(&mut expanded).map_err(|source| {
            NativeDataError::IndexedImageDecompression {
                format: "PZD",
                source,
            }
        })?;
        if expanded.len() != expanded_size {
            return Err(NativeDataError::ExpandedSizeMismatch {
                format: "PZD",
                declared: expanded_size as u32,
                actual: expanded.len(),
            });
        }
        if expanded.len() < 4 {
            return Err(NativeDataError::Truncated {
                format: "PZD frame table",
                actual: expanded.len(),
            });
        }

        let table_size = u32::from_le_bytes(expanded[0..4].try_into().unwrap()) as usize;
        if table_size < 4 || table_size % 4 != 0 || table_size > expanded.len() {
            return Err(NativeDataError::InvalidIndexedImage {
                format: "PZD",
                reason: "frame table size",
            });
        }
        let mut offsets = Vec::with_capacity(table_size / 4);
        for index in 0..table_size / 4 {
            let start = index * 4;
            let offset =
                u32::from_le_bytes(expanded[start..start + 4].try_into().unwrap()) as usize;
            if offset < table_size
                || offset > expanded.len()
                || offsets.last().is_some_and(|previous| offset < *previous)
            {
                return Err(NativeDataError::InvalidIndexedImage {
                    format: "PZD",
                    reason: "frame offset table",
                });
            }
            offsets.push(offset);
        }

        let mut frames = Vec::with_capacity(offsets.len());
        for (index, start) in offsets.iter().copied().enumerate() {
            let end = offsets.get(index + 1).copied().unwrap_or(expanded.len());
            let frame = &expanded[start..end];
            frames.push(decode_indexed_frame(frame, &palette, "PZD")?);
        }

        Ok(Self { palette, frames })
    }

    pub fn palette(&self) -> &[u16] {
        &self.palette
    }

    pub fn frame_count(&self) -> usize {
        self.frames.len()
    }

    pub fn frame(&self, index: usize) -> Option<&PzdFrame> {
        self.frames.get(index)
    }
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct PzxResource {
    palette: Vec<u16>,
    frames: Vec<PzdFrame>,
}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub struct PzaEntry {
    image_index: u16,
    dx: i16,
    dy: i16,
    flags: [u8; 2],
}

impl PzaEntry {
    pub fn image_index(&self) -> u16 {
        self.image_index
    }

    pub fn dx(&self) -> i16 {
        self.dx
    }

    pub fn dy(&self) -> i16 {
        self.dy
    }

    pub fn flags(&self) -> [u8; 2] {
        self.flags
    }
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct PzaAction {
    entries: Vec<PzaEntry>,
}

impl PzaAction {
    pub fn entry_count(&self) -> usize {
        self.entries.len()
    }

    pub fn entry(&self, index: usize) -> Option<&PzaEntry> {
        self.entries.get(index)
    }
}

fn parse_pza_payload(
    expanded: &[u8],
    offsets: &[usize],
) -> Result<Vec<PzaAction>, NativeDataError> {
    let action_count = offsets.len().saturating_sub(1);
    let mut actions = Vec::with_capacity(action_count);
    for index in 0..action_count {
        let start = offsets[index];
        let Some(end) = expanded.len().min(offsets[index + 1]).checked_sub(start) else {
            return Err(NativeDataError::InvalidIndexedImage {
                format: "PZA",
                reason: "action offset",
            });
        };
        let end = start + end;
        if end < start || end > expanded.len() {
            return Err(NativeDataError::InvalidIndexedImage {
                format: "PZA",
                reason: "action offset",
            });
        }
        let span = end - start;
        if span < 1 || (span - 1) % 8 != 0 {
            return Err(NativeDataError::InvalidIndexedImage {
                format: "PZA",
                reason: "action entry span",
            });
        }
        if span == 1 {
            actions.push(PzaAction { entries: Vec::new() });
            continue;
        }
        let declared_count = expanded[start] as usize;
        let count = (span - 1) / 8;
        if declared_count != count {
            return Err(NativeDataError::InvalidIndexedImage {
                format: "PZA",
                reason: "action entry span",
            });
        }
        let mut entries = Vec::with_capacity(count);
        for entry_index in 0..count {
            let cursor = start + 1 + entry_index * 8;
            entries.push(PzaEntry {
                image_index: u16::from_le_bytes(expanded[cursor..cursor + 2].try_into().unwrap()),
                dx: i16::from_le_bytes(expanded[cursor + 3..cursor + 5].try_into().unwrap()),
                dy: i16::from_le_bytes(expanded[cursor + 5..cursor + 7].try_into().unwrap()),
                flags: [expanded[cursor + 2], expanded[cursor + 7]],
            });
        }
        actions.push(PzaAction { entries });
    }
    Ok(actions)
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct PzaResource {
    class_id: u8,
    declared_length: u32,
    actions: Vec<PzaAction>,
}

impl PzaResource {
    pub fn parse(bytes: &[u8]) -> Result<Self, NativeDataError> {
        if bytes.len() < 15 {
            return Err(NativeDataError::Truncated {
                format: "PZA",
                actual: bytes.len(),
            });
        }
        if &bytes[0..4] != b"PZA\x01" {
            return Err(NativeDataError::InvalidMagic { format: "PZA" });
        }
        let class_id = bytes[4];
        let (offsets, expanded) = crate::animation_player::decode_indexed_container(bytes, "PZA")
            .map_err(|_| NativeDataError::InvalidIndexedImage {
            format: "PZA",
            reason: "indexed container",
        })?;
        let count = offsets.len();
        let declared_length = (count - 1) as u32;
        let actions = parse_pza_payload(&expanded, &offsets)?;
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

    pub fn action(&self, index: usize) -> Option<&PzaAction> {
        self.actions.get(index)
    }
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct PzfResource {
    class_id: u8,
    declared_length: u32,
    frames: Vec<Vec<u8>>,
    global_table: Vec<u8>,
}

impl PzfResource {
    pub fn parse(bytes: &[u8]) -> Result<Self, NativeDataError> {
        if bytes.len() < 15 {
            return Err(NativeDataError::Truncated {
                format: "PZF",
                actual: bytes.len(),
            });
        }
        if &bytes[0..4] != b"PZF\x01" {
            return Err(NativeDataError::InvalidMagic { format: "PZF" });
        }
        let decoded = crate::animation_player::PzfResource::parse(bytes).map_err(|_| {
            NativeDataError::InvalidIndexedImage {
                format: "PZF",
                reason: "indexed frame layout",
            }
        })?;
        let frames = (0..decoded.frame_count())
            .map(|index| decoded.frame(index).unwrap().bytes().to_vec())
            .collect();
        Ok(Self {
            class_id: decoded.class_id(),
            declared_length: decoded.declared_length(),
            frames,
            global_table: Vec::new(),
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

    pub fn frame(&self, index: usize) -> Option<&[u8]> {
        self.frames.get(index).map(Vec::as_slice)
    }

    pub fn global_table(&self) -> &[u8] {
        &self.global_table
    }
}

impl PzxResource {
    pub fn parse(bytes: &[u8]) -> Result<Self, NativeDataError> {
        Self::parse_with_palette(bytes, None)
    }

    pub fn parse_with_palette(bytes: &[u8], override_palette: Option<&[u16]>) -> Result<Self, NativeDataError> {
        if bytes.len() < 21 {
            return Err(NativeDataError::Truncated {
                format: "PZX",
                actual: bytes.len(),
            });
        }
        if &bytes[0..4] != b"PZX\x01" {
            return Err(NativeDataError::InvalidMagic { format: "PZX" });
        }

        let is_legacy_container =
            u32::from_le_bytes(bytes[4..8].try_into().unwrap()) == 0x10 && matches!(bytes[19], 0 | 1);
        if !is_legacy_container {
            let image_header_offset = u32::from_le_bytes(bytes[4..8].try_into().unwrap()) as usize;
            if image_header_offset < 20 || image_header_offset >= bytes.len() {
                return Err(NativeDataError::InvalidIndexedImage {
                    format: "PZX",
                    reason: "image-variant header",
                });
            }
            let image_header = &bytes[image_header_offset..];
            if image_header.len() < 12 || image_header[0] != 8 {
                return Err(NativeDataError::InvalidIndexedImage {
                    format: "PZX",
                    reason: "image-variant header",
                });
            }
            let declared_frame_count =
                u16::from_le_bytes(image_header[1..3].try_into().unwrap()) as usize;
            if declared_frame_count == 0 {
                return Err(NativeDataError::InvalidIndexedImage {
                    format: "PZX",
                    reason: "image-variant frame count",
                });
            }
            let palette_mode = image_header[3];
            let (palette, sizes_offset, image_variant) = match palette_mode {
                0 => (Vec::new(), 4usize, true),
                1 => {
                    let palette_count = image_header[4] as usize;
                    let palette_end = 5usize
                        .checked_add(palette_count.checked_mul(2).ok_or(
                            NativeDataError::InvalidIndexedImage {
                                format: "PZX",
                                reason: "image-variant palette size",
                            },
                        )?)
                        .ok_or(NativeDataError::InvalidIndexedImage {
                            format: "PZX",
                            reason: "image-variant palette size",
                        })?;
                    if palette_end > image_header.len() {
                        return Err(NativeDataError::Truncated {
                            format: "PZX image-variant palette",
                            actual: image_header.len(),
                        });
                    }
                    let palette = image_header[5..palette_end]
                        .chunks_exact(2)
                        .map(|entry| u16::from_le_bytes(entry.try_into().unwrap()))
                        .collect::<Vec<_>>();
                    (palette, palette_end, false)
                }
                _ => {
                    return Err(NativeDataError::InvalidIndexedImage {
                        format: "PZX",
                        reason: "image-variant palette mode",
                    });
                }
            };
            let sizes_end =
                sizes_offset
                    .checked_add(8)
                    .ok_or(NativeDataError::InvalidIndexedImage {
                        format: "PZX",
                        reason: "image-variant size header",
                    })?;
            if sizes_end > image_header.len() {
                return Err(NativeDataError::Truncated {
                    format: "PZX image-variant size header",
                    actual: image_header.len(),
                });
            }
            let expanded_size = u32::from_le_bytes(
                image_header[sizes_offset..sizes_offset + 4]
                    .try_into()
                    .unwrap(),
            ) as usize;
            let compressed_size = u32::from_le_bytes(
                image_header[sizes_offset + 4..sizes_end]
                    .try_into()
                    .unwrap(),
            ) as usize;
            let stream_start = image_header_offset + sizes_end;
            let stream_end = stream_start.checked_add(compressed_size).ok_or(
                NativeDataError::InvalidIndexedImage {
                    format: "PZX",
                    reason: "image-variant stream size",
                },
            )?;
            if stream_end != bytes.len() {
                return Err(NativeDataError::InvalidIndexedImage {
                    format: "PZX",
                    reason: "image-variant stream size",
                });
            }
            let mut decoder = ZlibDecoder::new(&bytes[stream_start..stream_end]);
            let mut expanded = Vec::with_capacity(expanded_size);
            decoder.read_to_end(&mut expanded).map_err(|source| {
                NativeDataError::IndexedImageDecompression {
                    format: "PZX",
                    source,
                }
            })?;
            if !decoder.get_ref().is_empty() || expanded.len() != expanded_size {
                return Err(NativeDataError::InvalidIndexedImage {
                    format: "PZX",
                    reason: "image-variant stream",
                });
            }
            let palette = match override_palette {
                Some(values) if !image_variant && !values.is_empty() && values.len() <= 256 => values.to_vec(),
                Some(_) => return Err(NativeDataError::InvalidIndexedImage {
                    format: "PZX",
                    reason: "unsupported palette override",
                }),
                None => palette,
            };
            let frames = decode_pzx_frames(&expanded, &palette, image_variant)?;
            if frames.len() != declared_frame_count {
                return Err(NativeDataError::InvalidIndexedImage {
                    format: "PZX",
                    reason: "image-variant frame count",
                });
            }
            return Ok(Self { palette, frames });
        }

        let compressed_end = u32::from_le_bytes(bytes[8..12].try_into().unwrap()) as usize;
        let aligned_end = u32::from_le_bytes(bytes[12..16].try_into().unwrap()) as usize;
        let declared_frame_count = u16::from_le_bytes(bytes[17..19].try_into().unwrap()) as usize;
        if compressed_end > bytes.len()
            || compressed_end <= 20
            || aligned_end < compressed_end
            || aligned_end > bytes.len()
            || declared_frame_count == 0
        {
            return Err(NativeDataError::InvalidIndexedImage {
                format: "PZX",
                reason: "container header",
            });
        }

        let image_variant = bytes[19] == 0;
        let palette_count = if image_variant { 0 } else { bytes[20] as usize };
        let palette_start = if image_variant { 20usize } else { 21usize };
        let palette_end = palette_start
            .checked_add(palette_count.checked_mul(2).ok_or(
                NativeDataError::InvalidIndexedImage {
                    format: "PZX",
                    reason: "palette size overflow",
                },
            )?)
            .ok_or(NativeDataError::InvalidIndexedImage {
                format: "PZX",
                reason: "palette header overflow",
            })?;
        let stream_start =
            palette_end
                .checked_add(8)
                .ok_or(NativeDataError::InvalidIndexedImage {
                    format: "PZX",
                    reason: "compressed stream offset overflow",
                })?;
        if stream_start > compressed_end || palette_end + 8 > bytes.len() {
            return Err(NativeDataError::Truncated {
                format: "PZX palette",
                actual: bytes.len(),
            });
        }
        let expanded_size =
            u32::from_le_bytes(bytes[palette_end..palette_end + 4].try_into().unwrap()) as usize;
        let compressed_size =
            u32::from_le_bytes(bytes[palette_end + 4..palette_end + 8].try_into().unwrap())
                as usize;
        if stream_start + compressed_size != compressed_end {
            return Err(NativeDataError::InvalidIndexedImage {
                format: "PZX",
                reason: "compressed size mismatch",
            });
        }
        let palette = bytes[palette_start..palette_end]
            .chunks_exact(2)
            .map(|entry| u16::from_le_bytes(entry.try_into().unwrap()))
            .collect::<Vec<_>>();
        let mut decoder = ZlibDecoder::new(&bytes[stream_start..compressed_end]);
        let mut expanded = Vec::with_capacity(expanded_size);
        decoder.read_to_end(&mut expanded).map_err(|source| {
            NativeDataError::IndexedImageDecompression {
                format: "PZX",
                source,
            }
        })?;
        if !decoder.get_ref().is_empty() || expanded.len() != expanded_size {
            return Err(NativeDataError::InvalidIndexedImage {
                format: "PZX",
                reason: "zlib stream or frame table",
            });
        }
        let palette = match override_palette {
            Some(values) if !image_variant && !values.is_empty() && values.len() <= 256 => values.to_vec(),
            Some(_) => return Err(NativeDataError::InvalidIndexedImage {
                format: "PZX",
                reason: "unsupported palette override",
            }),
            None => palette,
        };
        let frames = decode_pzx_frames(&expanded, &palette, image_variant)?;
        if frames.len() != declared_frame_count {
            return Err(NativeDataError::InvalidIndexedImage {
                format: "PZX",
                reason: "declared frame count",
            });
        }
        Ok(Self { palette, frames })
    }

    pub fn palette(&self) -> &[u16] {
        &self.palette
    }

    pub fn frame_count(&self) -> usize {
        self.frames.len()
    }

    pub fn frame(&self, index: usize) -> Option<&PzdFrame> {
        self.frames.get(index)
    }
}

fn decode_pzx_frames(
    expanded: &[u8],
    palette: &[u16],
    image_variant: bool,
) -> Result<Vec<PzdFrame>, NativeDataError> {
    if expanded.len() < 4 {
        return Err(NativeDataError::Truncated {
            format: "PZX frame table",
            actual: expanded.len(),
        });
    }
    let table_size = u32::from_le_bytes(expanded[0..4].try_into().unwrap()) as usize;
    if table_size < 4 || table_size % 4 != 0 || table_size > expanded.len() {
        return Err(NativeDataError::InvalidIndexedImage {
            format: "PZX",
            reason: "frame table size",
        });
    }
    let frame_count = table_size / 4;
    let mut offsets = Vec::with_capacity(frame_count);
    for index in 0..frame_count {
        let start = index * 4;
        let offset = u32::from_le_bytes(expanded[start..start + 4].try_into().unwrap()) as usize;
        if offset < table_size
            || offset > expanded.len()
            || offsets.last().is_some_and(|previous| offset < *previous)
        {
            return Err(NativeDataError::InvalidIndexedImage {
                format: "PZX",
                reason: "frame offset table",
            });
        }
        offsets.push(offset);
    }

    let mut frames = Vec::with_capacity(offsets.len());
    for (index, start) in offsets.iter().copied().enumerate() {
        let end = offsets.get(index + 1).copied().unwrap_or(expanded.len());
        let record = &expanded[start..end];
        if !image_variant {
            frames.push(decode_indexed_frame(record, palette, "PZX")?);
            continue;
        }
        let palette_count = *record.get(0).ok_or(NativeDataError::Truncated {
            format: "PZX image-variant palette",
            actual: record.len(),
        })? as usize;
        let palette_end = 1usize
            .checked_add(palette_count.checked_mul(2).ok_or(
                NativeDataError::InvalidIndexedImage {
                    format: "PZX",
                    reason: "image-variant palette size",
                },
            )?)
            .ok_or(NativeDataError::InvalidIndexedImage {
                format: "PZX",
                reason: "image-variant palette size",
            })?;
        if palette_end > record.len() {
            return Err(NativeDataError::Truncated {
                format: "PZX image-variant palette",
                actual: record.len(),
            });
        }
        let local_palette = record[1..palette_end]
            .chunks_exact(2)
            .map(|entry| u16::from_le_bytes(entry.try_into().unwrap()))
            .collect::<Vec<_>>();
        frames.push(decode_indexed_frame(
            &record[palette_end..],
            &local_palette,
            "PZX",
        )?);
    }
    Ok(frames)
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MapLayout {
    version: u32,
    width: u16,
    height: u16,
    geometry_hint: u32,
    section_spacing: u32,
    metadata_count: u32,
    metadata: Vec<u8>,
    data_offset: usize,
    footer_offset: usize,
    footer: [u8; 4],
    layers: Vec<MapLayer>,
    section_offsets: Vec<usize>,
    section_end_offsets: Vec<usize>,
    tail: Vec<u8>,
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MapLayer {
    values: Vec<u16>,
    record_count_19: u32,
    record_count_20: u32,
    section_offset: usize,
    cell_offset: usize,
    end_offset: usize,
}

impl MapLayout {
    pub fn parse(bytes: &[u8]) -> Result<Self, NativeDataError> {
        const HEADER_SIZE: usize = 24;
        if bytes.len() < HEADER_SIZE {
            return Err(NativeDataError::Truncated {
                format: "map ZT1 header",
                actual: bytes.len(),
            });
        }

        let read_u32 = |offset| u32::from_le_bytes(bytes[offset..offset + 4].try_into().unwrap());
        let version = read_u32(0);
        let layer_count =
            usize::try_from(read_u32(4)).map_err(|_| NativeDataError::InvalidMap {
                reason: "map layer count overflow",
            })?;
        let width = usize::try_from(read_u32(8)).map_err(|_| NativeDataError::InvalidMap {
            reason: "map dimensions overflow",
        })?;
        let height = usize::try_from(read_u32(12)).map_err(|_| NativeDataError::InvalidMap {
            reason: "map dimensions overflow",
        })?;
        let geometry_hint = read_u32(16);
        let metadata_count = read_u32(20);
        if layer_count == 0 || width == 0 || height == 0 {
            return Err(NativeDataError::InvalidMap {
                reason: "map header",
            });
        }
        if width > usize::from(u16::MAX) || height > usize::from(u16::MAX) {
            return Err(NativeDataError::InvalidMap {
                reason: "map dimensions overflow",
            });
        }

        let metadata_len = usize::try_from(metadata_count)
            .ok()
            .and_then(|count| count.checked_mul(10))
            .ok_or(NativeDataError::InvalidMap {
                reason: "map metadata size overflow",
            })?;
        let data_offset =
            HEADER_SIZE
                .checked_add(metadata_len)
                .ok_or(NativeDataError::InvalidMap {
                    reason: "map metadata offset overflow",
                })?;
        if data_offset > bytes.len() {
            return Err(NativeDataError::Truncated {
                format: "map metadata",
                actual: bytes.len(),
            });
        }
        let minimum_sections_len =
            layer_count
                .checked_mul(8)
                .ok_or(NativeDataError::InvalidMap {
                    reason: "map section count overflow",
                })?;
        if data_offset
            .checked_add(minimum_sections_len)
            .is_none_or(|end| end > bytes.len())
        {
            return Err(NativeDataError::Truncated {
                format: "map sections",
                actual: bytes.len(),
            });
        }

        let cell_count = width
            .checked_mul(height)
            .ok_or(NativeDataError::InvalidMap {
                reason: "map dimensions overflow",
            })?;
        let cell_bytes = cell_count
            .checked_mul(2)
            .ok_or(NativeDataError::InvalidMap {
                reason: "map layer size overflow",
            })?;

        let mut layers = Vec::with_capacity(layer_count);
        let mut section_offsets = Vec::with_capacity(layer_count);
        let mut section_end_offsets = Vec::with_capacity(layer_count);
        let mut section_offset = data_offset;
        for _ in 0..layer_count {
            let header_end = section_offset
                .checked_add(8)
                .ok_or(NativeDataError::InvalidMap {
                    reason: "map section header overflow",
                })?;
            if header_end > bytes.len() {
                return Err(NativeDataError::Truncated {
                    format: "map section header",
                    actual: bytes.len(),
                });
            }
            let record_count_19 = u32::from_le_bytes(
                bytes[section_offset..section_offset + 4]
                    .try_into()
                    .unwrap(),
            );
            let record_count_20 = u32::from_le_bytes(
                bytes[section_offset + 4..section_offset + 8]
                    .try_into()
                    .unwrap(),
            );
            let cells_end =
                header_end
                    .checked_add(cell_bytes)
                    .ok_or(NativeDataError::InvalidMap {
                        reason: "map cell data overflow",
                    })?;
            let records_19_len = usize::try_from(record_count_19)
                .ok()
                .and_then(|count| count.checked_mul(19))
                .ok_or(NativeDataError::InvalidMap {
                    reason: "map 19-byte record size overflow",
                })?;
            let records_20_len = usize::try_from(record_count_20)
                .ok()
                .and_then(|count| count.checked_mul(20))
                .ok_or(NativeDataError::InvalidMap {
                    reason: "map 20-byte record size overflow",
                })?;
            let records_19_end =
                cells_end
                    .checked_add(records_19_len)
                    .ok_or(NativeDataError::InvalidMap {
                        reason: "map 19-byte record offset overflow",
                    })?;
            let section_end =
                records_19_end
                    .checked_add(records_20_len)
                    .ok_or(NativeDataError::InvalidMap {
                        reason: "map 20-byte record offset overflow",
                    })?;
            if section_end > bytes.len() {
                return Err(NativeDataError::Truncated {
                    format: "map section",
                    actual: bytes.len(),
                });
            }
            layers.push(MapLayer::parse(
                &bytes[header_end..cells_end],
                width,
                height,
                record_count_19,
                record_count_20,
                section_offset,
                header_end,
                section_end,
            )?);
            section_offsets.push(section_offset);
            section_end_offsets.push(section_end);
            section_offset = section_end;
        }

        if section_offset != bytes.len() {
            return Err(NativeDataError::InvalidMap {
                reason: "map section EOF",
            });
        }

        Ok(Self {
            version,
            width: u16::try_from(width).map_err(|_| NativeDataError::InvalidMap {
                reason: "map width overflow",
            })?,
            height: u16::try_from(height).map_err(|_| NativeDataError::InvalidMap {
                reason: "map height overflow",
            })?,
            layers,
            geometry_hint,
            section_spacing: metadata_count,
            metadata_count,
            metadata: bytes[HEADER_SIZE..data_offset].to_vec(),
            data_offset,
            footer_offset: section_offset,
            footer: [0; 4],
            section_offsets,
            section_end_offsets,
            tail: Vec::new(),
        })
    }

    pub fn version(&self) -> u32 {
        self.version
    }

    pub fn geometry_hint(&self) -> u32 {
        self.geometry_hint
    }

    pub fn data_offset(&self) -> usize {
        self.data_offset
    }

    pub fn footer_offset(&self) -> usize {
        self.footer_offset
    }

    pub fn footer(&self) -> [u8; 4] {
        self.footer
    }

    pub fn tail(&self) -> &[u8] {
        &self.tail
    }

    pub fn metadata_count(&self) -> u32 {
        self.metadata_count
    }

    pub fn metadata(&self) -> &[u8] {
        &self.metadata
    }

    pub fn section_offsets(&self) -> &[usize] {
        &self.section_offsets
    }

    pub fn section_end_offsets(&self) -> &[usize] {
        &self.section_end_offsets
    }

    pub fn layer_data_len(&self) -> usize {
        self.layers.first().map_or(0, MapLayer::len)
    }

    pub fn section_spacing(&self) -> u32 {
        self.section_spacing
    }

    pub fn width(&self) -> u16 {
        self.width
    }

    pub fn height(&self) -> u16 {
        self.height
    }

    pub fn layer_count(&self) -> usize {
        self.layers.len()
    }

    pub fn tileset_id(&self) -> u32 {
        self.geometry_hint
    }

    pub fn layers(&self) -> &[MapLayer] {
        &self.layers
    }

    pub fn tile(&self, layer: usize, x: usize, y: usize) -> Option<u16> {
        if x >= usize::from(self.width) || y >= usize::from(self.height) {
            return None;
        }
        self.layers
            .get(layer)
            .and_then(|layer| layer.values().get(y * usize::from(self.width) + x).copied())
    }

    pub fn attribute(&self, layer: usize, x: usize, y: usize) -> Option<u8> {
        self.tile(layer, x, y).map(|value| (value >> 8) as u8)
    }
}

impl MapLayer {
    fn parse(
        bytes: &[u8],
        width: usize,
        height: usize,
        record_count_19: u32,
        record_count_20: u32,
        section_offset: usize,
        cell_offset: usize,
        end_offset: usize,
    ) -> Result<Self, NativeDataError> {
        let expected = width
            .checked_mul(height)
            .and_then(|count| count.checked_mul(2));
        let Some(expected) = expected.filter(|expected| *expected == bytes.len()) else {
            return Err(NativeDataError::Truncated {
                format: "map layer",
                actual: bytes.len(),
            });
        };
        Ok(Self {
            values: bytes[..expected]
                .chunks_exact(2)
                .map(|value| u16::from_le_bytes(value.try_into().unwrap()))
                .collect(),
            record_count_19,
            record_count_20,
            section_offset,
            cell_offset,
            end_offset,
        })
    }

    pub fn len(&self) -> usize {
        self.values.len()
    }

    pub fn is_empty(&self) -> bool {
        self.values.is_empty()
    }

    pub fn values(&self) -> &[u16] {
        &self.values
    }

    pub fn attribute(&self, index: usize) -> Option<u8> {
        self.values.get(index).map(|value| (value >> 8) as u8)
    }

    pub fn record_count_19(&self) -> u32 {
        self.record_count_19
    }

    pub fn record_count_20(&self) -> u32 {
        self.record_count_20
    }

    pub fn section_offset(&self) -> usize {
        self.section_offset
    }

    pub fn cell_offset(&self) -> usize {
        self.cell_offset
    }

    pub fn end_offset(&self) -> usize {
        self.end_offset
    }
}

fn blend_map_tile(
    rgba: &mut [u8],
    tile: &PzdFrame,
    tile_width: usize,
    tile_height: usize,
    x: usize,
    y: usize,
    width: usize,
) -> Result<(), NativeDataError> {
    if tile.width() as usize != tile_width || tile.height() as usize != tile_height {
        return Err(NativeDataError::InvalidMap {
            reason: "map tile dimensions",
        });
    }
    for tile_y in 0..tile_height {
        for tile_x in 0..tile_width {
            let source_offset = (tile_y * tile_width + tile_x) * 4;
            let target_x = x * tile_width + tile_x;
            let target_y = y * tile_height + tile_y;
            let target_offset = (target_y * width + target_x) * 4;
            let alpha = tile.rgba()[source_offset + 3];
            if alpha == 0 {
                continue;
            }
            if alpha == 255 {
                rgba[target_offset..target_offset + 4]
                    .copy_from_slice(&tile.rgba()[source_offset..source_offset + 4]);
                continue;
            }
            let inverse_alpha = u16::from(255 - alpha);
            for channel in 0..3 {
                let source = u16::from(tile.rgba()[source_offset + channel]);
                let target = u16::from(rgba[target_offset + channel]);
                rgba[target_offset + channel] =
                    ((source * u16::from(alpha) + target * inverse_alpha) / 255) as u8;
            }
            rgba[target_offset + 3] = 255;
        }
    }
    Ok(())
}

pub fn render_map_rgba(map: &MapLayout, tiles: &PzxResource) -> Result<Vec<u8>, NativeDataError> {
    render_map_rgba_mode(map, tiles, 0, map.layer_count(), map.layer_count() == 2)
}

pub fn render_map_rgba_layer0(
    map: &MapLayout,
    tiles: &PzxResource,
) -> Result<Vec<u8>, NativeDataError> {
    render_map_rgba_mode(map, tiles, 0, 1, false)
}

pub fn render_map_rgba_all_layers(
    map: &MapLayout,
    tiles: &PzxResource,
) -> Result<Vec<u8>, NativeDataError> {
    render_map_rgba_mode(map, tiles, 0, map.layer_count(), map.layer_count() == 2)
}

pub fn render_base_map_rgba(
    map: &MapLayout,
    tiles: &PzxResource,
) -> Result<Vec<u8>, NativeDataError> {
    render_map_rgba_mode(map, tiles, 0, map.layer_count(), map.layer_count() == 2)
}

pub fn render_overlay_map_rgba(
    map: &MapLayout,
    tiles: &PzxResource,
) -> Result<Vec<u8>, NativeDataError> {
    render_map_rgba_mode(map, tiles, 0, map.layer_count(), false)
}

pub fn render_map_rgba_sections(
    map: &MapLayout,
    tiles: &PzxResource,
    first: usize,
    count: usize,
) -> Result<Vec<u8>, NativeDataError> {
    let first = first.min(map.layer_count());
    let end = first.saturating_add(count).min(map.layer_count());
    render_map_rgba_mode(map, tiles, first, end, first == 0 && map.layer_count() == 2)
}

fn render_map_rgba_mode(
    map: &MapLayout,
    tiles: &PzxResource,
    first_layer: usize,
    layer_end: usize,
    draw_zero_in_base_layer: bool,
) -> Result<Vec<u8>, NativeDataError> {
    let Some(first_tile) = tiles.frame(0) else {
        return Err(NativeDataError::InvalidMap {
            reason: "missing first map tile",
        });
    };
    let tile_width = usize::from(first_tile.width());
    let tile_height = usize::from(first_tile.height());
    if tile_width == 0 || tile_height == 0 {
        return Err(NativeDataError::InvalidMap {
            reason: "zero map tile dimensions",
        });
    }
    let width = usize::from(map.width()) * tile_width;
    let height = usize::from(map.height()) * tile_height;
    let pixel_count = width
        .checked_mul(height)
        .ok_or(NativeDataError::InvalidMap {
            reason: "render dimensions overflow",
        })?;
    let rgba_size = pixel_count
        .checked_mul(4)
        .ok_or(NativeDataError::InvalidMap {
            reason: "render buffer size overflow",
        })?;
    let mut rgba = vec![0u8; rgba_size];

    for layer in first_layer..layer_end.min(map.layer_count()) {
        for y in 0..(height / tile_height) {
            for x in 0..(width / tile_width) {
                let value = map.tile(layer, x, y).unwrap_or(0);
                if draw_zero_in_base_layer && layer == 0 {
                    blend_map_tile(&mut rgba, first_tile, tile_width, tile_height, x, y, width)?;
                }
                let Some(tile_index) = map_frame_index(value) else {
                    continue;
                };
                let Some(tile) = tiles.frame(tile_index) else {
                    continue;
                };
                blend_map_tile(&mut rgba, tile, tile_width, tile_height, x, y, width)?;
            }
        }
    }
    Ok(rgba)
}

pub fn render_map_composite_rgba(
    background_map: &MapLayout,
    background_tiles: &PzxResource,
    foreground_map: &MapLayout,
    foreground_tiles: &PzxResource,
) -> Result<Vec<u8>, NativeDataError> {
    if background_map.width() != foreground_map.width()
        || background_map.height() != foreground_map.height()
    {
        return Err(NativeDataError::InvalidMap {
            reason: "background and foreground dimensions",
        });
    }
    let background = render_base_map_rgba(background_map, background_tiles)?;
    let foreground = render_overlay_map_rgba(foreground_map, foreground_tiles)?;
    if background.len() != foreground.len() {
        return Err(NativeDataError::InvalidMap {
            reason: "background and foreground render sizes",
        });
    }
    let mut rgba = background;
    for (destination, source) in rgba.chunks_exact_mut(4).zip(foreground.chunks_exact(4)) {
        let alpha = source[3];
        if alpha == 0 {
            continue;
        }
        if alpha == 255 || destination[3] == 0 {
            destination.copy_from_slice(source);
            continue;
        }
        let inverse_alpha = u16::from(255 - alpha);
        for channel in 0..3 {
            let source_channel = u16::from(source[channel]);
            let destination_channel = u16::from(destination[channel]);
            destination[channel] = ((source_channel * u16::from(alpha)
                + destination_channel * inverse_alpha)
                / 255) as u8;
        }
        destination[3] = 255;
    }
    Ok(rgba)
}

fn map_frame_index(value: u16) -> Option<usize> {
    usize::from(value & 0xff).checked_sub(1)
}

fn decode_indexed_frame(
    bytes: &[u8],
    palette: &[u16],
    format: &'static str,
) -> Result<PzdFrame, NativeDataError> {
    if bytes.len() < 16 {
        return Err(NativeDataError::Truncated {
            format,
            actual: bytes.len(),
        });
    }
    let width = u16::from_le_bytes(bytes[0..2].try_into().unwrap());
    let height = u16::from_le_bytes(bytes[2..4].try_into().unwrap());
    let data_size = u32::from_le_bytes(bytes[8..12].try_into().unwrap()) as usize;
    let data_end = 16usize
        .checked_add(data_size)
        .ok_or(NativeDataError::InvalidIndexedImage {
            format,
            reason: "frame data size overflow",
        })?;
    if data_end > bytes.len() {
        return Err(NativeDataError::Truncated {
            format,
            actual: bytes.len(),
        });
    }

    let width_usize = width as usize;
    let height_usize = height as usize;
    let rgba_size = width_usize
        .checked_mul(height_usize)
        .and_then(|size| size.checked_mul(4))
        .ok_or(NativeDataError::InvalidIndexedImage {
            format,
            reason: "frame dimensions overflow",
        })?;
    let mut rgba = vec![0u8; rgba_size];
    let data = &bytes[16..data_end];
    let mut cursor = 0usize;
    for y in 0..height_usize {
        let mut x = 0usize;
        loop {
            if cursor + 2 > data.len() {
                return Err(NativeDataError::Truncated {
                    format,
                    actual: data.len(),
                });
            }
            let command = u16::from_le_bytes(data[cursor..cursor + 2].try_into().unwrap());
            cursor += 2;
            if command == 0xfffe {
                if x != width_usize {
                    return Err(NativeDataError::InvalidIndexedImage {
                        format,
                        reason: "row width",
                    });
                }
                break;
            }
            if command == 0xffff {
                return Err(NativeDataError::InvalidIndexedImage {
                    format,
                    reason: "early frame terminator",
                });
            }
            let count = (command & 0x7fff) as usize;
            if count == 0 {
                if command & 0x8000 != 0 {
                    return Err(NativeDataError::InvalidIndexedImage {
                        format,
                        reason: "empty draw run",
                    });
                }
                continue;
            }
            if x.checked_add(count).is_none() || x + count > width_usize {
                return Err(NativeDataError::InvalidIndexedImage {
                    format,
                    reason: "row command width",
                });
            }
            if command & 0x8000 == 0 {
                x += count;
                continue;
            }
            if cursor + count > data.len() {
                return Err(NativeDataError::Truncated {
                    format,
                    actual: data.len(),
                });
            }
            for pixel in 0..count {
                let palette_index = data[cursor + pixel] as usize;
                let color =
                    *palette
                        .get(palette_index)
                        .ok_or(NativeDataError::InvalidIndexedImage {
                            format,
                            reason: "palette index",
                        })?;
                let pixel_offset = (y * width_usize + x + pixel) * 4;
                let mut rgba_pixel = rgb565_rgba(color);
                if palette_index == 0 {
                    rgba_pixel[3] = 0;
                }
                rgba[pixel_offset..pixel_offset + 4].copy_from_slice(&rgba_pixel);
            }
            cursor += count;
            x += count;
        }
    }
    if cursor + 2 > data.len()
        || u16::from_le_bytes(data[cursor..cursor + 2].try_into().unwrap()) != 0xffff
    {
        return Err(NativeDataError::InvalidIndexedImage {
            format,
            reason: "missing frame terminator",
        });
    }

    Ok(PzdFrame {
        width,
        height,
        rgba,
    })
}

fn rgb565_rgba(color: u16) -> [u8; 4] {
    let red = ((color >> 11) & 0x1f) as u8;
    let green = ((color >> 5) & 0x3f) as u8;
    let blue = (color & 0x1f) as u8;
    let alpha = 255u8;
    [
        (red << 3) | (red >> 2),
        (green << 2) | (green >> 4),
        (blue << 3) | (blue >> 2),
        alpha,
    ]
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_string_count(data: *const u8, len: usize) -> u32 {
    if data.is_null() {
        return 0;
    }
    let bytes = unsafe { std::slice::from_raw_parts(data, len) };
    let Ok(table) = Zt1Table::parse(bytes).and_then(|table| GstTable::parse(table.bytes())) else {
        return 0;
    };
    u32::from(table.count())
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_string_copy(
    data: *const u8,
    len: usize,
    index: u32,
    output: *mut u8,
    output_len: usize,
) -> usize {
    if data.is_null() {
        return 0;
    }
    let bytes = unsafe { std::slice::from_raw_parts(data, len) };
    let Ok(table) = Zt1Table::parse(bytes).and_then(|table| GstTable::parse(table.bytes())) else {
        return 0;
    };
    let Some(value) = table.entry(index as usize) else {
        return 0;
    };
    let copy_len = value.len().min(output_len);
    if copy_len > 0 && !output.is_null() {
        unsafe { std::ptr::copy_nonoverlapping(value.as_ptr(), output, copy_len) };
    }
    value.len()
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_gxl_record_count(data: *const u8, len: usize) -> u32 {
    if data.is_null() {
        return 0;
    }
    let bytes = unsafe { std::slice::from_raw_parts(data, len) };
    let Ok(table) = Zt1Table::parse(bytes).and_then(|table| GxlTable::parse(table.bytes())) else {
        return 0;
    };
    table.record_count() as u32
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_gxl_field_copy(
    data: *const u8,
    len: usize,
    record_index: u32,
    field_offset: usize,
    field_len: usize,
    output: *mut u8,
    output_len: usize,
) -> usize {
    if data.is_null() {
        return 0;
    }
    let bytes = unsafe { std::slice::from_raw_parts(data, len) };
    let Ok(table) = Zt1Table::parse(bytes).and_then(|table| GxlTable::parse(table.bytes())) else {
        return 0;
    };
    let Some(record) = table.record(record_index as usize) else {
        return 0;
    };
    let Some(field_end) = field_offset.checked_add(field_len) else {
        return 0;
    };
    if field_end > record.len() {
        return 0;
    }
    let field = &record[field_offset..field_end];
    let copy_len = field.len().min(output_len);
    if copy_len > 0 && !output.is_null() {
        unsafe { std::ptr::copy_nonoverlapping(field.as_ptr(), output, copy_len) };
    }
    field.len()
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_pzd_create(data: *const u8, len: usize) -> *mut PzdResource {
    if data.is_null() {
        return std::ptr::null_mut();
    }
    PzdResource::parse(unsafe { std::slice::from_raw_parts(data, len) })
        .map(|resource| Box::into_raw(Box::new(resource)))
        .unwrap_or(std::ptr::null_mut())
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_pzd_destroy(resource: *mut PzdResource) {
    if !resource.is_null() {
        drop(unsafe { Box::from_raw(resource) });
    }
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_pzd_count(resource: *const PzdResource) -> u32 {
    unsafe { resource.as_ref() }.map_or(0, |resource| resource.frame_count() as u32)
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_pzd_pixels(
    resource: *const PzdResource,
    index: u32,
    width: *mut u32,
    height: *mut u32,
    length: *mut usize,
) -> *const u8 {
    if width.is_null() || height.is_null() || length.is_null() {
        return std::ptr::null();
    }
    let Some(frame) =
        (unsafe { resource.as_ref() }).and_then(|resource| resource.frame(index as usize))
    else {
        return std::ptr::null();
    };
    unsafe {
        *width = u32::from(frame.width());
        *height = u32::from(frame.height());
        *length = frame.rgba().len();
    }
    frame.rgba().as_ptr()
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_pzd_frame_info(
    data: *const u8,
    len: usize,
    frame_index: u32,
    width: *mut u32,
    height: *mut u32,
) -> bool {
    if data.is_null() || width.is_null() || height.is_null() {
        return false;
    }
    let bytes = unsafe { std::slice::from_raw_parts(data, len) };
    let Ok(resource) = PzdResource::parse(bytes) else {
        return false;
    };
    let Some(frame) = resource.frame(frame_index as usize) else {
        return false;
    };
    unsafe {
        *width = u32::from(frame.width());
        *height = u32::from(frame.height());
    }
    true
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_pzd_frame_rgba(
    data: *const u8,
    len: usize,
    frame_index: u32,
    output: *mut u8,
    output_len: usize,
) -> usize {
    if data.is_null() {
        return 0;
    }
    let bytes = unsafe { std::slice::from_raw_parts(data, len) };
    let Ok(resource) = PzdResource::parse(bytes) else {
        return 0;
    };
    let Some(frame) = resource.frame(frame_index as usize) else {
        return 0;
    };
    let rgba = frame.rgba();
    if rgba.len() <= output_len && !output.is_null() {
        unsafe { std::ptr::copy_nonoverlapping(rgba.as_ptr(), output, rgba.len()) };
    }
    rgba.len()
}

#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct NativePzaEntry {
    pub image_index: u16,
    pub dx: i16,
    pub dy: i16,
}

pub struct NativeAnimation {
    resource: animation_player::PzaResource,
    cursor: animation_player::PlayerAnimationCursor,
    action: usize,
    remainder_ms: u32,
    tick_ms: u32,
    looping: bool,
    elapsed_ms: u64,
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_animation_create(data: *const u8, len: usize, tick_ms: u32) -> *mut NativeAnimation {
    if data.is_null() || tick_ms == 0 { return std::ptr::null_mut(); }
    let bytes = unsafe { std::slice::from_raw_parts(data, len) };
    let Ok(resource) = animation_player::PzaResource::parse(bytes) else { return std::ptr::null_mut(); };
    if resource.action(0).is_none_or(|entries| entries.is_empty()) { return std::ptr::null_mut(); }
    Box::into_raw(Box::new(NativeAnimation {
        resource, cursor: animation_player::PlayerAnimationCursor::new(),
        action: 0, remainder_ms: 0, tick_ms, looping: true, elapsed_ms: 0,
    }))
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_animation_destroy(player: *mut NativeAnimation) {
    if !player.is_null() { unsafe { drop(Box::from_raw(player)); } }
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_animation_select(player: *mut NativeAnimation, action: u32) -> bool {
    unsafe { z3_native_animation_select_playback(player, action, true) }
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_animation_select_playback(player: *mut NativeAnimation, action: u32, looping: bool) -> bool {
    let Some(player) = (unsafe { player.as_mut() }) else { return false; };
    if player.resource.action(action as usize).is_none_or(|entries| entries.is_empty()) { return false; }
    if player.action != action as usize || player.looping != looping {
        player.action = action as usize;
        player.cursor.reset();
        player.remainder_ms = 0;
        player.elapsed_ms = 0;
        player.looping = looping;
    }
    true
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_animation_advance(player: *mut NativeAnimation, elapsed_ms: u32) {
    let Some(player) = (unsafe { player.as_mut() }) else { return; };
    if let Some(entries) = player.resource.action(player.action) {
        if !player.looping {
            let duration = entries.iter().map(|entry| u64::from(entry.hold_byte()).max(1)).sum::<u64>() * u64::from(player.tick_ms);
            player.elapsed_ms = player.elapsed_ms.saturating_add(u64::from(elapsed_ms));
            if player.elapsed_ms >= duration {
                player.cursor = animation_player::PlayerAnimationCursor::restored(entries.len() - 1, entries.len());
                player.remainder_ms = 0;
                return;
            }
        }
        let _ = animation_player::advance_by_milliseconds(entries, &mut player.cursor, elapsed_ms, player.tick_ms, &mut player.remainder_ms);
    }
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_animation_entry_at(player: *const NativeAnimation, action: u32, frame: u32, output: *mut NativePzaEntry) -> bool {
    let (Some(player), Some(output)) = (unsafe { player.as_ref() }, unsafe { output.as_mut() }) else { return false; };
    let Some(entry) = player.resource.action(action as usize).and_then(|entries| entries.get(frame as usize)) else { return false; };
    *output = NativePzaEntry { image_index: entry.image_index(), dx: entry.dx(), dy: entry.dy() };
    true
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_animation_entry(player: *const NativeAnimation, output: *mut NativePzaEntry) -> bool {
    let Some(player) = (unsafe { player.as_ref() }) else { return false; };
    let Some(output) = (unsafe { output.as_mut() }) else { return false; };
    let Some(entry) = player.resource.action(player.action).and_then(|entries| entries.get(player.cursor.frame())) else { return false; };
    *output = NativePzaEntry { image_index: entry.image_index(), dx: entry.dx(), dy: entry.dy() };
    true
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct NativePzfPiece {
    pub image_index: u16,
    pub dx: i16,
    pub dy: i16,
    pub effect_count: u16,
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_pzf_create(
    data: *const u8,
    len: usize,
) -> *mut animation_player::PzfResource {
    if data.is_null() {
        return std::ptr::null_mut();
    }
    let bytes = unsafe { std::slice::from_raw_parts(data, len) };
    animation_player::PzfResource::parse(bytes)
        .map(|resource| Box::into_raw(Box::new(resource)))
        .unwrap_or(std::ptr::null_mut())
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_pzf_destroy(resource: *mut animation_player::PzfResource) {
    if !resource.is_null() {
        drop(unsafe { Box::from_raw(resource) });
    }
}

fn pzx_embedded_section(bytes: &[u8], field: usize) -> Option<Vec<u8>> {
    if bytes.get(..4)? != b"PZX\x01" { return None; }
    let start = u32::from_le_bytes(bytes.get(field..field + 4)?.try_into().ok()?) as usize;
    let mut end = bytes.len();
    for offset in [4, 8, 12] {
        let next = u32::from_le_bytes(bytes.get(offset..offset + 4)?.try_into().ok()?) as usize;
        if next > start { end = end.min(next); }
    }
    if start < 16 || end < start { return None; }
    Some(bytes.get(start..end)?.to_vec())
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_pzx_layout_create(data: *const u8, len: usize) -> *mut animation_player::PzfResource {
    if data.is_null() { return std::ptr::null_mut(); }
    let bytes = unsafe { std::slice::from_raw_parts(data, len) };
    let Some(section) = pzx_embedded_section(bytes, 8) else { return std::ptr::null_mut(); };
    let mut wrapped = b"PZF\x01".to_vec();
    wrapped.extend_from_slice(&section);
    animation_player::PzfResource::parse(&wrapped).map(|resource| Box::into_raw(Box::new(resource))).unwrap_or(std::ptr::null_mut())
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_pzx_animation_create(data: *const u8, len: usize, tick_ms: u32) -> *mut NativeAnimation {
    if data.is_null() { return std::ptr::null_mut(); }
    let bytes = unsafe { std::slice::from_raw_parts(data, len) };
    let Some(section) = pzx_embedded_section(bytes, 12) else { return std::ptr::null_mut(); };
    if section.get(1..3) == Some(&[0, 0]) { return std::ptr::null_mut(); }
    let mut wrapped = b"PZA\x01".to_vec();
    wrapped.extend_from_slice(&section);
    unsafe { z3_native_animation_create(wrapped.as_ptr(), wrapped.len(), tick_ms) }
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_pzx_action_entry(data: *const u8, len: usize, action: u32, output: *mut NativePzaEntry) -> bool {
    if data.is_null() || output.is_null() { return false; }
    let bytes = unsafe { std::slice::from_raw_parts(data, len) };
    let Some(section) = pzx_embedded_section(bytes, 12) else { return false; };
    if section.get(1..3) == Some(&[0, 0]) {
        let Ok(image_index) = u16::try_from(action) else { return false; };
        unsafe { *output = NativePzaEntry { image_index, dx: 0, dy: 0 }; }
        return true;
    }
    let mut wrapped = b"PZA\x01".to_vec();
    wrapped.extend_from_slice(&section);
    let Ok(resource) = PzaResource::parse(&wrapped) else { return false; };
    let Some(entry) = resource.action(action as usize).and_then(|action| action.entry(0)) else { return false; };
    unsafe { *output = NativePzaEntry { image_index: entry.image_index(), dx: entry.dx(), dy: entry.dy() }; }
    true
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_pzf_depth(resource: *const animation_player::PzfResource, frame: u32) -> u8 {
    unsafe { resource.as_ref() }.and_then(|resource| resource.frame(frame as usize)).map_or(0, |frame| frame.depth())
}

#[no_mangle]
pub extern "C" fn z3_native_player_layer_rank(head_depth: u8, weapon_depth: u8, hand_depth: u8, layer: u8) -> u32 {
    animation_player::player_layer_order(head_depth, weapon_depth, hand_depth)
        .iter().position(|&value| value == layer).map_or(u32::MAX, |rank| rank as u32)
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_player_layer_order(head_depth: u8, weapon_depth: u8, hand_depth: u8, output: *mut u8) -> bool {
    if output.is_null() { return false; }
    let order = animation_player::player_layer_order(head_depth, weapon_depth, hand_depth);
    unsafe { std::ptr::copy_nonoverlapping(order.as_ptr(), output, order.len()) };
    true
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct NativeCostumeLayerFrame {
    pub visible: bool,
    pub pzf_frame: u16,
    pub piece_count: u16,
    pub depth: u8,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct NativeCostumeSnapshot {
    pub action_row: u32,
    pub frame: u32,
    pub frame_count: u32,
    pub image_index: u16,
    pub dx: i16,
    pub dy: i16,
    pub hold_byte: u8,
    pub layers: [NativeCostumeLayerFrame; animation_player::CostumeLayer::COUNT],
}

impl NativeCostumeSnapshot {
    fn from_snapshot(snapshot: animation_player::CostumeFrameSnapshot) -> Self {
        Self {
            action_row: snapshot.action_row as u32,
            frame: snapshot.frame as u32,
            frame_count: snapshot.frame_count as u32,
            image_index: snapshot.image_index,
            dx: snapshot.dx,
            dy: snapshot.dy,
            hold_byte: snapshot.hold_byte,
            layers: snapshot.layers.map(|layer| NativeCostumeLayerFrame {
                visible: layer.visible,
                pzf_frame: layer.pzf_frame,
                piece_count: layer.piece_count,
                depth: layer.depth,
            }),
        }
    }

    fn layer_frames_at(player: &animation_player::CostumePlayer, image_index: u16) -> [NativeCostumeLayerFrame; animation_player::CostumeLayer::COUNT] {
        std::array::from_fn(|index| {
            let layer = animation_player::CostumeLayer::from_index(index);
            let frame = layer
                .and_then(|layer| player.part(layer))
                .and_then(|resource| resource.frame(usize::from(image_index)));
            match frame {
                Some(frame) => NativeCostumeLayerFrame {
                    visible: true,
                    pzf_frame: image_index,
                    piece_count: frame.entry_count(),
                    depth: frame.depth(),
                },
                None => NativeCostumeLayerFrame {
                    visible: false,
                    pzf_frame: image_index,
                    piece_count: 0,
                    depth: 0,
                },
            }
        })
    }
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_costume_create(data: *const u8, len: usize) -> *mut animation_player::CostumePlayer {
    if data.is_null() { return std::ptr::null_mut(); }
    let bytes = unsafe { std::slice::from_raw_parts(data, len) };
    animation_player::PzaResource::parse(bytes)
        .map(|pza| Box::into_raw(Box::new(animation_player::CostumePlayer::new(pza))))
        .unwrap_or(std::ptr::null_mut())
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_costume_destroy(player: *mut animation_player::CostumePlayer) {
    if !player.is_null() { drop(unsafe { Box::from_raw(player) }); }
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_costume_set_part(
    player: *mut animation_player::CostumePlayer,
    layer: u32,
    resource: *const animation_player::PzfResource,
) -> bool {
    let Some(player) = (unsafe { player.as_mut() }) else { return false; };
    let Some(layer) = animation_player::CostumeLayer::from_index(layer as usize) else { return false; };
    let Some(resource) = (unsafe { resource.as_ref() }) else { return false; };
    player.set_part(layer, Some(resource.clone()));
    true
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_costume_select_action_row(player: *mut animation_player::CostumePlayer, action_row: u32) -> bool {
    unsafe { player.as_mut() }.is_some_and(|player| player.select_action_row(action_row as usize))
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_costume_advance_ticks(player: *mut animation_player::CostumePlayer, ticks: u32) -> u32 {
    unsafe { player.as_mut() }.map_or(0, |player| player.advance_ticks(ticks).frame as u32)
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_costume_snapshot(
    player: *const animation_player::CostumePlayer,
    output: *mut NativeCostumeSnapshot,
) -> bool {
    let snapshot = unsafe { player.as_ref() }.and_then(animation_player::CostumePlayer::snapshot);
    let Some(output) = (unsafe { output.as_mut() }) else { return false; };
    match snapshot {
        Some(snapshot) => {
            *output = NativeCostumeSnapshot::from_snapshot(snapshot);
            true
        }
        None => false,
    }
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_costume_snapshot_at(
    player: *const animation_player::CostumePlayer,
    image_index: u32,
    output: *mut NativeCostumeSnapshot,
) -> bool {
    let Some(player) = (unsafe { player.as_ref() }) else { return false; };
    let Some(output) = (unsafe { output.as_mut() }) else { return false; };
    let Ok(image_index) = u16::try_from(image_index) else { return false; };
    *output = NativeCostumeSnapshot {
        action_row: player.action_row() as u32,
        frame: player.cursor().frame() as u32,
        frame_count: player.pza().action(player.action_row()).map_or(0, <[animation_player::PzaEntry]>::len) as u32,
        image_index,
        dx: 0,
        dy: 0,
        hold_byte: 0,
        layers: NativeCostumeSnapshot::layer_frames_at(player, image_index),
    };
    true
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_pzf_piece_count(
    resource: *const animation_player::PzfResource,
    frame: u32,
) -> u32 {
    unsafe { resource.as_ref() }
        .and_then(|resource| resource.frame(frame as usize))
        .map_or(0, |frame| frame.pieces().len() as u32)
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_pzf_piece(
    resource: *const animation_player::PzfResource,
    frame: u32,
    piece: u32,
    output: *mut NativePzfPiece,
) -> bool {
    let Some(output) = (unsafe { output.as_mut() }) else {
        return false;
    };
    let Some(piece) = (unsafe { resource.as_ref() })
        .and_then(|resource| resource.frame(frame as usize))
        .and_then(|frame| frame.pieces().get(piece as usize))
    else {
        return false;
    };
    *output = NativePzfPiece {
        image_index: piece.image_index,
        dx: piece.dx,
        dy: piece.dy,
        effect_count: piece.effects.len() as u16,
    };
    true
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_pzf_effect(
    resource: *const animation_player::PzfResource,
    frame: u32,
    piece: u32,
    effect: u32,
    opcode: *mut u8,
    payload: *mut u32,
    has_payload: *mut bool,
) -> bool {
    if opcode.is_null() || payload.is_null() || has_payload.is_null() {
        return false;
    }
    let Some(effect) = (unsafe { resource.as_ref() })
        .and_then(|resource| resource.frame(frame as usize))
        .and_then(|frame| frame.pieces().get(piece as usize))
        .and_then(|piece| piece.effects.get(effect as usize))
    else {
        return false;
    };
    unsafe {
        *opcode = effect.opcode;
        *has_payload = effect.payload.is_some();
        *payload = effect.payload.map(u32::from_le_bytes).unwrap_or(0);
    }
    true
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_pza_action_count(data: *const u8, len: usize) -> u32 {
    if data.is_null() {
        return 0;
    }
    let bytes = unsafe { std::slice::from_raw_parts(data, len) };
    let Ok(resource) = PzaResource::parse(bytes) else {
        return 0;
    };
    resource.action_count() as u32
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_pza_entry_count(
    data: *const u8,
    len: usize,
    action_index: u32,
) -> u32 {
    if data.is_null() {
        return 0;
    }
    let bytes = unsafe { std::slice::from_raw_parts(data, len) };
    let Ok(resource) = PzaResource::parse(bytes) else {
        return 0;
    };
    resource
        .action(action_index as usize)
        .map_or(0, |action| action.entry_count() as u32)
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_pza_entry(
    data: *const u8,
    len: usize,
    action_index: u32,
    entry_index: u32,
    output: *mut NativePzaEntry,
) -> bool {
    if data.is_null() || output.is_null() {
        return false;
    }
    let bytes = unsafe { std::slice::from_raw_parts(data, len) };
    let Ok(resource) = PzaResource::parse(bytes) else {
        return false;
    };
    let Some(entry) = resource
        .action(action_index as usize)
        .and_then(|action| action.entry(entry_index as usize))
    else {
        return false;
    };
    unsafe {
        *output = NativePzaEntry {
            image_index: entry.image_index(),
            dx: entry.dx(),
            dy: entry.dy(),
        };
    }
    true
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_pzx_frame_info(
    data: *const u8,
    len: usize,
    frame_index: u32,
    width: *mut u32,
    height: *mut u32,
) -> bool {
    if data.is_null() || width.is_null() || height.is_null() {
        return false;
    }
    let bytes = unsafe { std::slice::from_raw_parts(data, len) };
    let Ok(resource) = PzxResource::parse(bytes) else {
        return false;
    };
    let Some(frame) = resource.frame(frame_index as usize) else {
        return false;
    };
    unsafe {
        *width = u32::from(frame.width());
        *height = u32::from(frame.height());
    }
    true
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_pzx_frame_count(data: *const u8, len: usize) -> u32 {
    if data.is_null() {
        return 0;
    }
    let bytes = unsafe { std::slice::from_raw_parts(data, len) };
    let Ok(resource) = PzxResource::parse(bytes) else {
        return 0;
    };
    resource.frame_count() as u32
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_pzx_frame_rgba(
    data: *const u8,
    len: usize,
    frame_index: u32,
    output: *mut u8,
    output_len: usize,
) -> usize {
    if data.is_null() {
        return 0;
    }
    let bytes = unsafe { std::slice::from_raw_parts(data, len) };
    let Ok(resource) = PzxResource::parse(bytes) else {
        return 0;
    };
    let Some(frame) = resource.frame(frame_index as usize) else {
        return 0;
    };
    let rgba = frame.rgba();
    if rgba.len() <= output_len && !output.is_null() {
        unsafe { std::ptr::copy_nonoverlapping(rgba.as_ptr(), output, rgba.len()) };
    }
    rgba.len()
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_pzx_palette_frame_rgba(
    data: *const u8,
    len: usize,
    mpl_data: *const u8,
    mpl_len: usize,
    variant: u32,
    frame_index: u32,
    output: *mut u8,
    output_len: usize,
) -> usize {
    if data.is_null() || mpl_data.is_null() {
        return 0;
    }
    let bytes = unsafe { std::slice::from_raw_parts(data, len) };
    let mpl_bytes = unsafe { std::slice::from_raw_parts(mpl_data, mpl_len) };
    let Ok(palettes) = mpl::MplPalettes::parse(mpl_bytes) else { return 0; };
    let Some(palette) = palettes.palette(variant as usize) else { return 0; };
    let Ok(resource) = PzxResource::parse_with_palette(bytes, Some(palette)) else { return 0; };
    let Some(frame) = resource.frame(frame_index as usize) else { return 0; };
    let rgba = frame.rgba();
    if rgba.len() <= output_len && !output.is_null() {
        unsafe { std::ptr::copy_nonoverlapping(rgba.as_ptr(), output, rgba.len()) };
    }
    rgba.len()
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_map_rgba(
    pzx_data: *const u8,
    pzx_len: usize,
    map_data: *const u8,
    map_len: usize,
    output: *mut u8,
    output_len: usize,
    width: *mut u32,
    height: *mut u32,
) -> usize {
    if pzx_data.is_null() || map_data.is_null() || width.is_null() || height.is_null() {
        return 0;
    }
    let pzx_bytes = unsafe { std::slice::from_raw_parts(pzx_data, pzx_len) };
    let map_bytes = unsafe { std::slice::from_raw_parts(map_data, map_len) };
    let Ok(tiles) = PzxResource::parse(pzx_bytes) else {
        return 0;
    };
    let Ok(map_table) = Zt1Table::parse(map_bytes) else {
        return 0;
    };
    let Ok(map) = MapLayout::parse(map_table.bytes()) else {
        return 0;
    };
    let Ok(rgba) = render_map_rgba(&map, &tiles) else {
        return 0;
    };
    unsafe {
        *width = u32::from(map.width()) * 16;
        *height = u32::from(map.height()) * 16;
    }
    if rgba.len() <= output_len && !output.is_null() {
        unsafe { std::ptr::copy_nonoverlapping(rgba.as_ptr(), output, rgba.len()) };
    }
    rgba.len()
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_map_composite_rgba(
    background_pzx_data: *const u8,
    background_pzx_len: usize,
    background_map_data: *const u8,
    background_map_len: usize,
    foreground_pzx_data: *const u8,
    foreground_pzx_len: usize,
    foreground_map_data: *const u8,
    foreground_map_len: usize,
    output: *mut u8,
    output_len: usize,
    width: *mut u32,
    height: *mut u32,
) -> usize {
    if background_pzx_data.is_null()
        || background_map_data.is_null()
        || foreground_pzx_data.is_null()
        || foreground_map_data.is_null()
        || width.is_null()
        || height.is_null()
    {
        return 0;
    }
    let background_pzx_bytes =
        unsafe { std::slice::from_raw_parts(background_pzx_data, background_pzx_len) };
    let background_map_bytes =
        unsafe { std::slice::from_raw_parts(background_map_data, background_map_len) };
    let foreground_pzx_bytes =
        unsafe { std::slice::from_raw_parts(foreground_pzx_data, foreground_pzx_len) };
    let foreground_map_bytes =
        unsafe { std::slice::from_raw_parts(foreground_map_data, foreground_map_len) };
    let Ok(background_tiles) = PzxResource::parse(background_pzx_bytes) else {
        return 0;
    };
    let Ok(background_table) = Zt1Table::parse(background_map_bytes) else {
        return 0;
    };
    let Ok(background_map) = MapLayout::parse(background_table.bytes()) else {
        return 0;
    };
    let Ok(foreground_tiles) = PzxResource::parse(foreground_pzx_bytes) else {
        return 0;
    };
    let Ok(foreground_table) = Zt1Table::parse(foreground_map_bytes) else {
        return 0;
    };
    let Ok(foreground_map) = MapLayout::parse(foreground_table.bytes()) else {
        return 0;
    };
    let Ok(rgba) = render_map_composite_rgba(
        &background_map,
        &background_tiles,
        &foreground_map,
        &foreground_tiles,
    ) else {
        return 0;
    };
    unsafe {
        *width = u32::from(background_map.width()) * 16;
        *height = u32::from(background_map.height()) * 16;
    }
    if rgba.len() <= output_len && !output.is_null() {
        unsafe { std::ptr::copy_nonoverlapping(rgba.as_ptr(), output, rgba.len()) };
    }
    rgba.len()
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_map_sections_rgba(
    pzx_data: *const u8,
    pzx_len: usize,
    map_data: *const u8,
    map_len: usize,
    first_section: u32,
    section_count: u32,
    output: *mut u8,
    output_len: usize,
    width: *mut u32,
    height: *mut u32,
) -> usize {
    if pzx_data.is_null() || map_data.is_null() || width.is_null() || height.is_null() {
        return 0;
    }
    let pzx_bytes = unsafe { std::slice::from_raw_parts(pzx_data, pzx_len) };
    let map_bytes = unsafe { std::slice::from_raw_parts(map_data, map_len) };
    let Ok(tiles) = PzxResource::parse(pzx_bytes) else {
        return 0;
    };
    let Ok(map_table) = Zt1Table::parse(map_bytes) else {
        return 0;
    };
    let Ok(map) = MapLayout::parse(map_table.bytes()) else {
        return 0;
    };
    let Ok(rgba) = render_map_rgba_sections(
        &map,
        &tiles,
        first_section as usize,
        section_count as usize,
    ) else {
        return 0;
    };
    unsafe {
        *width = u32::from(map.width()) * 16;
        *height = u32::from(map.height()) * 16;
    }
    if rgba.len() <= output_len && !output.is_null() {
        unsafe { std::ptr::copy_nonoverlapping(rgba.as_ptr(), output, rgba.len()) };
    }
    rgba.len()
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_map_tileset_id(
    map_data: *const u8,
    map_len: usize,
    out: *mut u32,
) -> bool {
    if map_data.is_null() || out.is_null() {
        return false;
    }
    let map_bytes = unsafe { std::slice::from_raw_parts(map_data, map_len) };
    let Ok(map_table) = Zt1Table::parse(map_bytes) else {
        return false;
    };
    let Ok(map) = MapLayout::parse(map_table.bytes()) else {
        return false;
    };
    unsafe {
        *out = map.tileset_id();
    }
    true
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_script_vm_create(
    data: *const u8,
    len: usize,
) -> *mut NativeScriptVm {
    if data.is_null() {
        return std::ptr::null_mut();
    }
    let bytes = unsafe { std::slice::from_raw_parts(data, len) };
    let Ok(vm) = NativeScriptVm::parse(bytes) else {
        return std::ptr::null_mut();
    };
    Box::into_raw(Box::new(vm))
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_script_vm_destroy(vm: *mut NativeScriptVm) {
    if !vm.is_null() {
        drop(unsafe { Box::from_raw(vm) });
    }
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_script_vm_step(
    vm: *mut NativeScriptVm,
    seconds: f32,
    program_counter: *mut u32,
) -> bool {
    let Some(vm) = (unsafe { vm.as_mut() }) else {
        return true;
    };
    let counter = vm.step(seconds);
    if !program_counter.is_null() {
        unsafe {
            *program_counter = counter as u32;
        }
    }
    vm.done()
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_script_vm_skip_able(vm: *mut NativeScriptVm) -> bool {
    unsafe { vm.as_ref() }.is_some_and(NativeScriptVm::skip_able)
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_script_vm_skip(vm: *mut NativeScriptVm, label: u32) -> bool {
    unsafe { vm.as_mut() }.is_some_and(|vm| vm.skip(label))
}

#[no_mangle]
pub extern "C" fn z3_native_game_create() -> *mut NativeGameState {
    Box::into_raw(Box::new(NativeGameState::default()))
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_game_destroy(state: *mut NativeGameState) {
    if !state.is_null() {
        drop(unsafe { Box::from_raw(state) });
    }
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_game_show_title(state: *mut NativeGameState) {
    if let Some(state) = unsafe { state.as_mut() } {
        state.show_title();
    }
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_game_show_menu(state: *mut NativeGameState) {
    if let Some(state) = unsafe { state.as_mut() } {
        state.show_menu();
    }
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_game_begin_intro(state: *mut NativeGameState) {
    if let Some(state) = unsafe { state.as_mut() } {
        state.begin_intro();
    }
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_game_start_new(state: *mut NativeGameState) {
    if let Some(state) = unsafe { state.as_mut() } {
        state.start_new_game();
    }
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_game_set_input(state: *mut NativeGameState, x: f32, y: f32) {
    if let Some(state) = unsafe { state.as_mut() } {
        state.set_input(x, y);
    }
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_game_attack(state: *mut NativeGameState) {
    if let Some(state) = unsafe { state.as_mut() } {
        state.attack();
    }
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_game_set_world_size(
    state: *mut NativeGameState,
    width: f32,
    height: f32,
) {
    if let Some(state) = unsafe { state.as_mut() } {
        state.set_world_size(width, height);
    }
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_game_tick(state: *mut NativeGameState, seconds: f32) {
    if let Some(state) = unsafe { state.as_mut() } {
        state.tick(seconds);
    }
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_game_snapshot(
    state: *const NativeGameState,
    snapshot: *mut NativeGameSnapshot,
) -> bool {
    let (Some(state), Some(snapshot)) = (unsafe { state.as_ref() }, unsafe { snapshot.as_mut() })
    else {
        return false;
    };
    let (player_x, player_y) = state.player_position();
    *snapshot = NativeGameSnapshot {
        screen: state.screen() as u32,
        player_x,
        player_y,
        attack_active: u32::from(state.attack_active()),
    };
    true
}

#[no_mangle]
pub extern "C" fn z3_native_game_save_size() -> usize {
    NATIVE_SAVE_SIZE
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_game_save(
    state: *const NativeGameState,
    output: *mut u8,
    output_len: usize,
) -> usize {
    let Some(state) = (unsafe { state.as_ref() }) else {
        return 0;
    };
    let bytes = state.save_bytes();
    let copy_len = bytes.len().min(output_len);
    if copy_len > 0 && !output.is_null() {
        unsafe { std::ptr::copy_nonoverlapping(bytes.as_ptr(), output, copy_len) };
    }
    bytes.len()
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_game_load(
    state: *mut NativeGameState,
    data: *const u8,
    data_len: usize,
) -> bool {
    let (Some(state), false) = (unsafe { state.as_mut() }, data.is_null()) else {
        return false;
    };
    let bytes = unsafe { std::slice::from_raw_parts(data, data_len) };
    state.load_bytes(bytes)
}

use crate::engine::EntityHandle;
use crate::engine::{EngineCommandFfi, EngineEventRecord, EngineSnapshot, NativeEngine};

#[no_mangle]
pub extern "C" fn z3_native_engine_create() -> *mut NativeEngine {
    Box::into_raw(Box::new(NativeEngine::new()))
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_engine_destroy(engine: *mut NativeEngine) {
    if !engine.is_null() {
        drop(unsafe { Box::from_raw(engine) });
    }
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_engine_command(
    engine: *mut NativeEngine,
    kind: u32,
    x: f32,
    y: f32,
    width: f32,
    height: f32,
) -> bool {
    let Some(engine) = (unsafe { engine.as_mut() }) else {
        return false;
    };
    let command = EngineCommandFfi {
        kind,
        x,
        y,
        width,
        height,
    };
    match command.command() {
        Some(command) => {
            engine.apply(command);
            true
        }
        None => false,
    }
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_engine_tick(engine: *mut NativeEngine, delta_ms: u32) {
    if let Some(engine) = unsafe { engine.as_mut() } {
        engine.tick(delta_ms);
    }
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_engine_snapshot(
    engine: *const NativeEngine,
    snapshot: *mut EngineSnapshot,
) -> bool {
    let (Some(engine), Some(snapshot)) = (unsafe { engine.as_ref() }, unsafe { snapshot.as_mut() })
    else {
        return false;
    };
    *snapshot = engine.snapshot();
    true
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_engine_pop_event(
    engine: *mut NativeEngine,
    record: *mut EngineEventRecord,
) -> bool {
    let (Some(engine), Some(record)) = (unsafe { engine.as_mut() }, unsafe { record.as_mut() })
    else {
        return false;
    };
    match engine.pop_event() {
        Some(event) => {
            *record = event.record();
            true
        }
        None => false,
    }
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_engine_pending_event_count(engine: *const NativeEngine) -> u32 {
    match unsafe { engine.as_ref() } {
        Some(engine) => engine.pending_event_count() as u32,
        None => 0,
    }
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_engine_set_motion_frame_counts(
    engine: *mut NativeEngine,
    idle: u32,
    walk: u32,
    attack: u32,
) {
    if let Some(engine) = unsafe { engine.as_mut() } {
        engine.set_motion_frame_counts(idle as usize, walk as usize, attack as usize);
    }
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_engine_load_map(
    engine: *mut NativeEngine,
    data: *const u8,
    data_len: usize,
    map_id: u32,
) -> bool {
    let (Some(engine), false) = (unsafe { engine.as_mut() }, data.is_null()) else {
        return false;
    };
    if map_id > u32::from(u16::MAX) {
        return false;
    }
    let bytes = unsafe { std::slice::from_raw_parts(data, data_len) };
    engine.load_map(bytes, map_id as u16).is_ok()
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_engine_load_script(
    engine: *mut NativeEngine,
    data: *const u8,
    data_len: usize,
) -> bool {
    let (Some(engine), false) = (unsafe { engine.as_mut() }, data.is_null()) else {
        return false;
    };
    let bytes = unsafe { std::slice::from_raw_parts(data, data_len) };
    engine.load_script(bytes).is_ok()
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_engine_spawn_entity(
    engine: *mut NativeEngine,
    x: f32,
    y: f32,
) -> u32 {
    match unsafe { engine.as_mut() } {
        Some(engine) => match engine.spawn_entity(x, y) {
            Ok(handle) => handle.raw(),
            Err(_) => u32::MAX,
        },
        None => u32::MAX,
    }
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_engine_load_map_script_spawn(
    engine: *mut NativeEngine,
    data: *const u8,
    data_len: usize,
) -> bool {
    let (Some(engine), false) = (unsafe { engine.as_mut() }, data.is_null()) else {
        return false;
    };
    let bytes = unsafe { std::slice::from_raw_parts(data, data_len) };
    engine.load_map_script_spawn(bytes).unwrap_or(false)
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct NativeMapPlacement {
    pub kind: u32,
    pub layer: u32,
    pub sprite_id: u32,
    pub variant: u32,
    pub x: f32,
    pub y: f32,
    pub anchor_x: f32,
    pub anchor_y: f32,
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_map_placement_count(
    map_data: *const u8,
    map_len: usize,
    kind: u32,
) -> u32 {
    if map_data.is_null() {
        return 0;
    }
    let bytes = unsafe { std::slice::from_raw_parts(map_data, map_len) };
    let Ok(map) = crate::map_navigation::MapNavigationMap::parse_zt1(bytes) else {
        return 0;
    };
    let placements = if kind == 0 {
        map.scenery_objects()
    } else {
        map.character_placements()
    };
    placements.len() as u32
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_minimap_rgba(
    map_data: *const u8,
    map_len: usize,
    output: *mut u8,
    output_len: usize,
    width: *mut u32,
    height: *mut u32,
) -> usize {
    if map_data.is_null() {
        return 0;
    }
    let bytes = unsafe { std::slice::from_raw_parts(map_data, map_len) };
    let Ok(map) = crate::map_navigation::MapNavigationMap::parse_zt1(bytes) else {
        return 0;
    };
    let (map_w, map_h) = (map.width(), map.height());
    if map_w == 0 || map_h == 0 {
        return 0;
    }
    let scale = 1u32;
    let out_w = map_w as u32 * scale;
    let out_h = map_h as u32 * scale;
    if let (Some(w), Some(h)) = (unsafe { width.as_mut() }, unsafe { height.as_mut() }) {
        *w = out_w;
        *h = out_h;
    }
    let needed = (out_w * out_h * 4) as usize;
    if output.is_null() || output_len < needed {
        return needed;
    }
    let out = unsafe { std::slice::from_raw_parts_mut(output, output_len) };
    for py in 0..out_h {
        for px in 0..out_w {
            let cell_x = (px / scale) as usize;
            let cell_y = (py / scale) as usize;
            let dst = ((py * out_w + px) * 4) as usize;
            let attribute = map.cell(0, cell_x, cell_y).map_or(1, |cell| cell.attribute());
            let color = if attribute & 1 != 0 {
                0
            } else if attribute & 2 != 0 && attribute & 8 == 0 {
                0x3190
            } else if attribute & 4 != 0 && attribute & 0x20 == 0 {
                0x0ddf
            } else {
                0xb5b6
            };
            out[dst..dst + 4].copy_from_slice(&rgb565_rgba(color));
        }
    }
    needed
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_engine_apply_actor_script_events(engine: *mut NativeEngine, player: *mut script::ScriptPlayer) -> u32 {
    let (Some(engine), Some(player)) = (unsafe { engine.as_mut() }, unsafe { player.as_mut() }) else { return 0; };
    player.consume_host_events(|event| engine.apply_actor_script_event(event)) as u32
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_engine_apply_npc_script_events(engine: *mut NativeEngine, player: *mut script::ScriptPlayer) -> u32 {
    let (Some(engine), Some(player)) = (unsafe { engine.as_mut() }, unsafe { player.as_mut() }) else { return 0; };
    player.consume_host_events(|event| engine.apply_npc_script_event(event)) as u32
}

#[repr(C)]
#[derive(Default)]
pub struct NativeNpcSnapshot {
    pub sprite_id: u32,
    pub direction: u32,
    pub height: u32,
    pub visible: u32,
    pub x: f32,
    pub y: f32,
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_engine_group_walk_status(engine: *const NativeEngine) -> u32 {
    unsafe { engine.as_ref() }.map_or(0, NativeEngine::group_walk_status)
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_engine_actor_is_walking(engine: *const NativeEngine, actor: u32) -> bool {
    unsafe { engine.as_ref() }.is_some_and(|engine| engine.actor_is_walking(actor))
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_engine_set_scripted_spawn(engine: *mut NativeEngine, cell_x: u32, cell_y: u32, facing: u32) -> bool {
    let Some(engine) = (unsafe { engine.as_mut() }) else { return false; };
    if facing > 3 || cell_x > 255 || cell_y > 255 { return false; }
    engine.set_scripted_spawn(cell_x, cell_y, facing);
    true
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_engine_player_exit(engine: *const NativeEngine, exit_index: *mut u32, map_id: *mut u16) -> bool {
    let (Some(index), Some(map)) = (unsafe { exit_index.as_mut() }, unsafe { map_id.as_mut() }) else { return false; };
    *index = 0;
    *map = 0;
    let Some((selected, exit)) = (unsafe { engine.as_ref() }).and_then(NativeEngine::player_exit) else { return false; };
    if exit.destination_map <= 0 || exit.arrival_mode > 3 { return false; }
    *index = selected as u32;
    *map = exit.destination_map as u16;
    true
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_engine_load_exit(engine: *mut NativeEngine, exit_index: u32, bytes: *const u8, length: usize, map_id: u16) -> bool {
    let Some(engine) = (unsafe { engine.as_mut() }) else { return false; };
    if bytes.is_null() { return false; }
    engine.load_exit_destination(exit_index as usize, unsafe { std::slice::from_raw_parts(bytes, length) }, map_id).is_ok()
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_engine_facing_npc_base_cell(engine: *const NativeEngine, runtime_layer: u8, npc_id: *mut u16) -> bool {
    let Some(output) = (unsafe { npc_id.as_mut() }) else { return false; };
    *output = 0;
    let Some(engine) = (unsafe { engine.as_ref() }) else { return false; };
    let Some(selector) = engine.player_facing_npc_base_cell_target(if runtime_layer == u8::MAX { engine.player_runtime_layer() } else { runtime_layer }) else { return false; };
    let Some(npc) = engine.npc(selector) else { return false; };
    *output = npc.table_id;
    true
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_engine_npc_count(engine: *const NativeEngine) -> u32 {
    unsafe { engine.as_ref() }.map_or(0, |engine| engine.npc_record_count() as u32)
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_engine_npc_snapshot(engine: *const NativeEngine, selector: u32, out: *mut NativeNpcSnapshot) -> bool {
    let (Some(npc), Some(out)) = (unsafe { engine.as_ref() }.and_then(|engine| engine.npc(selector)), unsafe { out.as_mut() }) else { return false; };
    *out = NativeNpcSnapshot { sprite_id: npc.sprite_id as u32, direction: npc.direction as u32, height: npc.height as u32, visible: u32::from(npc.visible), x: npc.position.x, y: npc.position.y };
    true
}

#[repr(C)]
#[derive(Default)]
pub struct NativeMapCharacterState {
    pub category: u32,
    pub table_id: u32,
    pub direction: u32,
    pub height: u32,
    pub initially_hidden: u32,
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_engine_actor_snapshot(engine: *const NativeEngine, selector: u32, out: *mut NativeNpcSnapshot) -> bool {
    let (Some(actor), Some(out)) = (unsafe { engine.as_ref() }.and_then(|engine| engine.actor(selector)), unsafe { out.as_mut() }) else { return false; };
    *out = NativeNpcSnapshot { sprite_id: actor.sprite_id as u32, direction: actor.direction as u32, height: actor.height as u32, visible: u32::from(actor.visible), x: actor.position.x, y: actor.position.y };
    true
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_map_character_state(
    map_data: *const u8,
    map_len: usize,
    index: u32,
    out: *mut NativeMapCharacterState,
) -> bool {
    let (false, Some(out)) = (map_data.is_null(), unsafe { out.as_mut() }) else {
        return false;
    };
    let bytes = unsafe { std::slice::from_raw_parts(map_data, map_len) };
    let Ok(map) = crate::map_navigation::MapNavigationMap::parse_zt1(bytes) else {
        return false;
    };
    let Some(record) = map.sections().iter().flat_map(|section| section.records_20())
        .filter(|record| record.cell().x < map.width() && record.cell().y < map.height())
        .nth(index as usize) else {
        return false;
    };
    *out = NativeMapCharacterState {
        category: record.character_kind().unwrap(),
        table_id: record.character_table_id().unwrap() as u32,
        direction: record.character_direction().unwrap() as u32,
        height: record.character_height().unwrap() as u32,
        initially_hidden: u32::from(record.character_initially_hidden().unwrap()),
    };
    true
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_map_placement_at(
    map_data: *const u8,
    map_len: usize,
    kind: u32,
    index: u32,
    out: *mut NativeMapPlacement,
) -> bool {
    let (false, Some(out)) = (map_data.is_null(), unsafe { out.as_mut() }) else {
        return false;
    };
    let bytes = unsafe { std::slice::from_raw_parts(map_data, map_len) };
    let Ok(map) = crate::map_navigation::MapNavigationMap::parse_zt1(bytes) else {
        return false;
    };
    let placements = if kind == 0 {
        map.scenery_objects()
    } else {
        map.character_placements()
    };
    let Some(placement) = placements.get(index as usize) else {
        return false;
    };
    *out = NativeMapPlacement {
        kind: kind,
        layer: placement.layer as u32,
        sprite_id: u32::from(placement.sprite_id),
        variant: u32::from(if kind == 0 { placement.variant & 0xff } else { placement.variant }),
        x: placement.position.x,
        y: placement.position.y,
        anchor_x: placement.anchor.x as f32,
        anchor_y: placement.anchor.y as f32,
    };
    true
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_engine_despawn_entity(
    engine: *mut NativeEngine,
    handle: u32,
) -> bool {
    match unsafe { engine.as_mut() } {
        Some(engine) => engine
            .despawn_entity(EntityHandle::from_raw(handle))
            .is_ok(),
        None => false,
    }
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_engine_save_size(engine: *const NativeEngine) -> usize {
    match unsafe { engine.as_ref() } {
        Some(engine) => engine.save_bytes().len(),
        None => 0,
    }
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_engine_save(
    engine: *const NativeEngine,
    output: *mut u8,
    output_len: usize,
) -> usize {
    let Some(engine) = (unsafe { engine.as_ref() }) else {
        return 0;
    };
    let bytes = engine.save_bytes();
    let copy_len = bytes.len().min(output_len);
    if copy_len > 0 && !output.is_null() {
        unsafe { std::ptr::copy_nonoverlapping(bytes.as_ptr(), output, copy_len) };
    }
    bytes.len()
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_engine_load(
    engine: *mut NativeEngine,
    data: *const u8,
    data_len: usize,
) -> bool {
    let (Some(engine), false) = (unsafe { engine.as_mut() }, data.is_null()) else {
        return false;
    };
    let bytes = unsafe { std::slice::from_raw_parts(data, data_len) };
    engine.load_bytes(bytes)
}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub enum ResourceKind {
    Png,
    Zt1,
    Pzx,
    Mp3,
    Other,
}

impl ResourceKind {
    fn from_path(path: &str) -> Self {
        match path.rsplit_once('.').map(|(_, extension)| extension) {
            Some("png") => Self::Png,
            Some("zt1") => Self::Zt1,
            Some("pzx") => Self::Pzx,
            Some("mp3") => Self::Mp3,
            _ => Self::Other,
        }
    }
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ResourceEntry {
    pub path: String,
    pub kind: ResourceKind,
    pub size: u64,
    pub sha256: [u8; 32],
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ResourceIndex {
    entries: Vec<ResourceEntry>,
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ResourceArchive {
    bytes: Vec<u8>,
    index: ResourceIndex,
}

impl ResourceArchive {
    pub fn open(bytes: &[u8]) -> Result<Self, NativeDataError> {
        Ok(Self {
            bytes: bytes.to_vec(),
            index: ResourceIndex::from_zip_bytes(bytes)?,
        })
    }

    pub fn index(&self) -> &ResourceIndex {
        &self.index
    }

    pub fn read(&self, path: &str) -> Result<Vec<u8>, NativeDataError> {
        let mut archive = ZipArchive::new(Cursor::new(&self.bytes))
            .map_err(|source| NativeDataError::Archive { source })?;
        let mut file = archive
            .by_name(path)
            .map_err(|source| NativeDataError::Archive { source })?;
        let mut data = Vec::with_capacity(file.size() as usize);
        file.read_to_end(&mut data)
            .map_err(|source| NativeDataError::ArchiveIo { source })?;
        Ok(data)
    }
}

impl ResourceIndex {
    pub fn from_zip_bytes(bytes: &[u8]) -> Result<Self, NativeDataError> {
        let mut archive = ZipArchive::new(Cursor::new(bytes))
            .map_err(|source| NativeDataError::Archive { source })?;
        let mut entries = Vec::with_capacity(archive.len());
        for index in 0..archive.len() {
            let mut file = archive
                .by_index(index)
                .map_err(|source| NativeDataError::Archive { source })?;
            if file.is_dir() {
                continue;
            }
            let path = file.name().to_owned();
            let kind = ResourceKind::from_path(&path);
            let mut data = Vec::with_capacity(file.size() as usize);
            file.read_to_end(&mut data)
                .map_err(|source| NativeDataError::ArchiveIo { source })?;
            let digest = Sha256::digest(&data);
            entries.push(ResourceEntry {
                path,
                kind,
                size: data.len() as u64,
                sha256: digest.into(),
            });
        }
        Ok(Self { entries })
    }

    pub fn entries(&self) -> &[ResourceEntry] {
        &self.entries
    }

    pub fn find(&self, path: &str) -> Option<&ResourceEntry> {
        self.entries.iter().find(|entry| entry.path == path)
    }
}

#[derive(Debug)]
pub enum NativeDataError {
    InvalidOptionsLength {
        expected: usize,
        actual: usize,
    },
    Truncated {
        format: &'static str,
        actual: usize,
    },
    HeaderSizeMismatch {
        format: &'static str,
        declared: u32,
        actual: usize,
    },
    ExpandedSizeMismatch {
        format: &'static str,
        declared: u32,
        actual: usize,
    },
    Decompression {
        source: std::io::Error,
    },
    IndexedImageDecompression {
        format: &'static str,
        source: std::io::Error,
    },
    Archive {
        source: zip::result::ZipError,
    },
    ArchiveIo {
        source: std::io::Error,
    },
    InvalidMagic {
        format: &'static str,
    },
    InvalidTableHeader {
        format: &'static str,
    },
    InvalidIndexedImage {
        format: &'static str,
        reason: &'static str,
    },
    InvalidMap {
        reason: &'static str,
    },
}

impl fmt::Display for NativeDataError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidOptionsLength { expected, actual } => {
                write!(formatter, "option.sav length {actual}, expected {expected}")
            }
            Self::Truncated { format, actual } => {
                write!(formatter, "{format} record is truncated at {actual} bytes")
            }
            Self::HeaderSizeMismatch {
                format,
                declared,
                actual,
            } => write!(
                formatter,
                "{format} stored size declares {declared} bytes, found {actual}"
            ),
            Self::ExpandedSizeMismatch {
                format,
                declared,
                actual,
            } => write!(
                formatter,
                "{format} expanded size declares {declared} bytes, decoded {actual}"
            ),
            Self::Decompression { source } => {
                write!(formatter, "ZT1 decompression failed: {source}")
            }
            Self::IndexedImageDecompression { format, source } => {
                write!(formatter, "{format} decompression failed: {source}")
            }
            Self::Archive { source } => write!(formatter, "resource archive is invalid: {source}"),
            Self::ArchiveIo { source } => {
                write!(formatter, "resource archive read failed: {source}")
            }
            Self::InvalidMagic { format } => write!(formatter, "{format} magic is invalid"),
            Self::InvalidTableHeader { format } => {
                write!(formatter, "{format} table header is invalid")
            }
            Self::InvalidIndexedImage { format, reason } => {
                write!(formatter, "{format} data is invalid: {reason}")
            }
            Self::InvalidMap { reason } => write!(formatter, "map data is invalid: {reason}"),
        }
    }
}

impl std::error::Error for NativeDataError {}

#[cfg(test)]
mod tests {
    #[test]
    fn title_presentation_bridge_preserves_lockout_and_script_pause() {
        unsafe {
            assert_eq!(super::z3_native_title_presentation_callback(std::ptr::null(), 0, 0), 0);
            let state = super::z3_native_title_presentation_create();
            super::z3_native_title_presentation_present(state);
            for expected in (1..=15).rev() {
                assert_eq!(super::z3_native_title_presentation_lockout(state), expected);
                assert_eq!(super::z3_native_title_presentation_callback(state, 0, 0), 0);
                super::z3_native_title_presentation_update(state);
            }
            assert_eq!(super::z3_native_title_presentation_callback(state, 0, 0), 15);
            assert_eq!(super::z3_native_title_presentation_callback(state, 0x10000, -1), 15);
            assert_eq!(super::z3_native_title_presentation_callback(state, 1, 0), 11);
            assert_eq!(super::z3_native_title_presentation_callback(state, 0, 1), 11);
            super::z3_native_title_presentation_present(state);
            assert_eq!(super::z3_native_title_presentation_callback(state, 0, 0), 0);
            super::z3_native_title_presentation_destroy(state);
        }
    }

    use super::*;

    #[test]
    fn fairy_bridge_clears_missing_state_and_rejects_null_output() {
        let engine = engine::NativeEngine::new();
        let mut state = NativeFairyProgression { level: 49, experience: 999,
            base_stats: [77; 4], ..Default::default() };
        unsafe {
            assert!(!z3_native_engine_fairy_progression(&engine, &mut state));
            assert_eq!((state.level, state.experience, state.base_stats), (0, 0, [0; 4]));
            assert!(!z3_native_engine_fairy_progression(&engine, std::ptr::null_mut()));
            assert!(!z3_native_engine_set_fairy_quest_state(std::ptr::null_mut(), -1));
        }
    }

    #[test]
    fn title_grant_bridge_rejects_missing_inventory_without_success_output() {
        let mut engine = engine::NativeEngine::new();
        let mut output = NativeTitleItemGrant { item: [99; 28], slot: 12 };
        unsafe {
            assert_eq!(z3_native_engine_grant_title_reward(&mut engine, 724, 4, &mut output), 0);
            assert_eq!(output.item, [0; 28]);
            assert_eq!(output.slot, -1);
            assert_eq!(z3_native_engine_grant_title_reward(&mut engine, 724, 4, std::ptr::null_mut()), 0);
        }
    }

    #[test]
    fn hit_line_bridge_preserves_pause_capacity_and_lifetime() {
        unsafe {
            let line = z3_native_hit_line_create(0, 0, 0, 0, 2, 55, 11, 2);
            assert!(!line.is_null());
            let mut draws: [NativeHitLineDraw; 3] = std::array::from_fn(|_| NativeHitLineDraw::default());
            draws[0].argb = 7;
            assert_eq!(z3_native_hit_line_draws(line, 0, 0, 0, draws.as_mut_ptr(), 2), 3);
            assert_eq!(draws[0].argb, 7);
            assert!(z3_native_hit_line_step(line, 1, 0));
            assert_eq!(z3_native_hit_line_draws(line, 0, 0, 0, draws.as_mut_ptr(), 3), 3);
            assert_eq!((draws[0].x0, draws[0].y0, draws[0].x1, draws[0].y1), (3, -1, 11, -1));
            assert_eq!(draws[0].argb, 0x00ff_ffff);
            assert!(z3_native_hit_line_step(line, 0, 0));
            z3_native_hit_line_draws(line, 1, 2, 0, draws.as_mut_ptr(), 3);
            assert_eq!((draws[0].x0, draws[0].y0, draws[0].x1), (2, -3, 19));
            assert_eq!(draws[0].argb >> 24, 213);
            for _ in 0..3 { assert!(z3_native_hit_line_step(line, 0, 0)); }
            assert!(!z3_native_hit_line_step(line, 0, 0));
            assert_eq!(z3_native_hit_line_draws(line, 0, 0, 0, draws.as_mut_ptr(), 3), 0);
            z3_native_hit_line_destroy(line);
        }
    }

    #[test]
    fn combat_event_line_bridge_uses_authored_hit_height_without_consuming_event() {
        let event = Box::into_raw(Box::new(NativeCombatEvent {
            event: Some(engine::EngineCombatEvent::HitFx(engine::HitFxRecipe {
                contact: 1, target: combat::MobSpawnIdentity { slot: 1, generation: 1 },
                origin: map_navigation::WorldPoint { x: 100.0, y: 120.0 }, origin_height: 40,
                critical: false, radius_shift: 2, object_group: 2, color: 0xffffff,
                lines: vec![engine::HitLineRecipe { angle: 0, budget: 55, lifetime: 5, length: 11, thickness: 1 }],
            })), notification_cursor: 0,
        }));
        unsafe {
            assert_eq!(z3_native_combat_event_kind(event), 4);
            assert_eq!(z3_native_combat_event_hit_line_count(event), 1);
            assert!(z3_native_combat_event_create_hit_line(event, 1).is_null());
            let line = z3_native_combat_event_create_hit_line(event, 0);
            let mut draw = NativeHitLineDraw::default();
            assert_eq!(z3_native_hit_line_draws(line, 0, 0, 0, &mut draw, 1), 1);
            assert_eq!((draw.x0, draw.y0, draw.x1, draw.y1), (103, 100, 111, 100));
            assert_eq!(z3_native_combat_event_kind(event), 4);
            z3_native_hit_line_destroy(line);
            z3_native_combat_event_destroy(event);
        }
    }
    use flate2::{write::ZlibEncoder, Compression};
    use std::io::Write;
    use zip::write::FileOptions;

    #[test]
    fn options_preserves_bytes_and_reads_graphics_mode() {
        let mut bytes = vec![0u8; OPTIONS_SIZE];
        bytes[3] = 2;
        let options = OptionsFile::parse(&bytes).unwrap();
        assert_eq!(options.graphics_mode(), GraphicsMode::High);
        assert_eq!(options.bytes(), bytes);
    }

    #[test]
    fn native_game_state_starts_and_moves_inside_logical_canvas() {
        let mut game = NativeGameState::default();
        game.start_new_game();
        game.set_input(1.0, 0.0);
        game.tick(0.1);
        assert_eq!(game.screen(), NativeScreen::Gameplay);
        assert_eq!(game.player_position(), (249.0, 160.0));
        game.set_input(-1.0, 0.0);
        for _ in 0..30 {
            game.tick(0.1);
        }
        assert_eq!(game.player_position().0, 12.0);
    }

    #[test]
    fn native_game_state_attack_has_a_bounded_active_window() {
        let mut game = NativeGameState::default();
        game.attack();
        assert!(!game.attack_active());
        game.start_new_game();
        game.attack();
        assert!(game.attack_active());
        game.tick(0.1);
        assert!(game.attack_active());
        game.tick(0.1);
        game.tick(0.1);
        game.tick(0.1);
        game.tick(0.1);
        game.tick(0.1);
        assert!(!game.attack_active());
    }

    #[test]
    fn native_game_state_save_round_trips_and_rejects_corruption() {
        let mut game = NativeGameState::default();
        game.start_new_game();
        game.set_input(1.0, 0.0);
        game.tick(0.1);
        let bytes = game.save_bytes();
        let mut restored = NativeGameState::default();
        assert!(restored.load_bytes(&bytes));
        assert_eq!(restored.screen(), NativeScreen::Gameplay);
        assert_eq!(restored.player_position(), game.player_position());
        let mut corrupted = bytes;
        corrupted[12] ^= 1;
        assert!(!restored.load_bytes(&corrupted));
    }

    #[test]
    fn options_rejects_wrong_size() {
        let error = OptionsFile::parse(&[0; OPTIONS_SIZE - 1]).unwrap_err();
        assert!(matches!(
            error,
            NativeDataError::InvalidOptionsLength {
                expected: OPTIONS_SIZE,
                actual: 711
            }
        ));
    }

    #[test]
    fn zt1_decodes_and_checks_both_lengths() {
        let payload = b"observed native table payload";
        let mut compressed = ZlibEncoder::new(Vec::new(), Compression::default());
        compressed.write_all(payload).unwrap();
        let compressed = compressed.finish().unwrap();
        let stored_size = 8 + compressed.len() as u32;
        let mut bytes = Vec::new();
        bytes.extend_from_slice(&stored_size.to_le_bytes());
        bytes.extend_from_slice(&(payload.len() as u32).to_le_bytes());
        bytes.extend_from_slice(&compressed);

        let table = Zt1Table::parse(&bytes).unwrap();
        assert_eq!(table.stored_size(), stored_size);
        assert_eq!(table.expanded_size(), payload.len() as u32);
        assert_eq!(table.bytes(), payload);
    }

    #[test]
    fn pzd_decodes_palette_and_skip_draw_rows() {
        let mut frame = Vec::new();
        frame.extend_from_slice(&4u16.to_le_bytes());
        frame.extend_from_slice(&2u16.to_le_bytes());
        frame.extend_from_slice(&[0, 0, 0, 0]);
        let mut pixels = Vec::new();
        pixels.extend_from_slice(&0u16.to_le_bytes());
        pixels.extend_from_slice(&1u16.to_le_bytes());
        pixels.extend_from_slice(&0x8002u16.to_le_bytes());
        pixels.extend_from_slice(&[1, 1]);
        pixels.extend_from_slice(&1u16.to_le_bytes());
        pixels.extend_from_slice(&0xfffeu16.to_le_bytes());
        pixels.extend_from_slice(&4u16.to_le_bytes());
        pixels.extend_from_slice(&0xfffeu16.to_le_bytes());
        pixels.extend_from_slice(&0xffffu16.to_le_bytes());
        frame.extend_from_slice(&(pixels.len() as u32).to_le_bytes());
        frame.extend_from_slice(&[0; 4]);
        frame.extend_from_slice(&pixels);

        let mut expanded = Vec::new();
        expanded.extend_from_slice(&4u32.to_le_bytes());
        expanded.extend_from_slice(&frame);
        let mut compressed = ZlibEncoder::new(Vec::new(), Compression::default());
        compressed.write_all(&expanded).unwrap();
        let compressed = compressed.finish().unwrap();

        let mut bytes = b"PZD\x02".to_vec();
        bytes.extend_from_slice(&[8, 0, 0, 1, 2]);
        bytes.extend_from_slice(&0xfbdfu16.to_le_bytes());
        bytes.extend_from_slice(&0xf800u16.to_le_bytes());
        bytes.extend_from_slice(&(expanded.len() as u32).to_le_bytes());
        bytes.extend_from_slice(&(compressed.len() as u32).to_le_bytes());
        bytes.extend_from_slice(&compressed);

        let resource = PzdResource::parse(&bytes).unwrap();
        assert_eq!(resource.frame_count(), 1);
        let frame = resource.frame(0).unwrap();
        assert_eq!((frame.width(), frame.height()), (4, 2));
        assert_eq!(frame.rgba()[0..4], [0, 0, 0, 0]);
        assert_eq!(frame.rgba()[4..8], [255, 0, 0, 255]);
        assert_eq!(frame.rgba()[8..12], [255, 0, 0, 255]);
        assert_eq!(frame.rgba()[12..16], [0, 0, 0, 0]);
        assert!(frame.rgba()[16..32].iter().all(|byte| *byte == 0));
    }

    #[test]
    fn pzx_decodes_map_frame_table_and_palette() {
        let mut frame = Vec::new();
        frame.extend_from_slice(&2u16.to_le_bytes());
        frame.extend_from_slice(&1u16.to_le_bytes());
        frame.extend_from_slice(&[1, 0xcd, 0xcd, 0xcd]);
        let mut pixels = Vec::new();
        pixels.extend_from_slice(&1u16.to_le_bytes());
        pixels.extend_from_slice(&0x8001u16.to_le_bytes());
        pixels.extend_from_slice(&[1]);
        pixels.extend_from_slice(&0xfffeu16.to_le_bytes());
        pixels.extend_from_slice(&0xffffu16.to_le_bytes());
        frame.extend_from_slice(&(pixels.len() as u32).to_le_bytes());
        frame.extend_from_slice(&[0; 4]);
        frame.extend_from_slice(&pixels);

        let mut expanded = Vec::new();
        expanded.extend_from_slice(&4u32.to_le_bytes());
        expanded.extend_from_slice(&frame);
        let mut compressed = ZlibEncoder::new(Vec::new(), Compression::default());
        compressed.write_all(&expanded).unwrap();
        let compressed = compressed.finish().unwrap();

        let mut bytes = b"PZX\x01".to_vec();
        bytes.extend_from_slice(&16u32.to_le_bytes());
        bytes.extend_from_slice(&0u32.to_le_bytes());
        bytes.extend_from_slice(&0u32.to_le_bytes());
        bytes.extend_from_slice(&[8, 1, 0, 1, 2]);
        bytes.extend_from_slice(&0xf81fu16.to_le_bytes());
        bytes.extend_from_slice(&0xf800u16.to_le_bytes());
        bytes.extend_from_slice(&(expanded.len() as u32).to_le_bytes());
        bytes.extend_from_slice(&(compressed.len() as u32).to_le_bytes());
        let compressed_end = bytes.len() + compressed.len();
        bytes[8..12].copy_from_slice(&(compressed_end as u32).to_le_bytes());
        bytes[12..16].copy_from_slice(&((compressed_end + 3) as u32).to_le_bytes());
        bytes.extend_from_slice(&compressed);
        bytes.extend_from_slice(&[0; 6]);

        let resource = PzxResource::parse(&bytes).unwrap();
        assert_eq!(resource.frame_count(), 1);
        assert_eq!(resource.palette().len(), 2);
        let frame = resource.frame(0).unwrap();
        assert_eq!((frame.width(), frame.height()), (2, 1));
        assert_eq!(frame.rgba()[0..4], [0, 0, 0, 0]);
        assert_eq!(frame.rgba()[4..8], [255, 0, 0, 255]);
    }

    #[test]
    fn number_sheet_decodes_embedded_per_image_palettes() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../build/evidence/guest-package/Payload/zenonia3.app/com/Number.pzx");
        let bytes = std::fs::read(path).unwrap();
        let resource = PzxResource::parse(&bytes).unwrap();
        assert_eq!(resource.frame_count(), 92);
        assert!(resource.palette().is_empty());
        for digit in 10..20 {
            let frame = resource.frame(digit).unwrap();
            assert_eq!((frame.width(), frame.height()), (5, 7));
            assert!(frame.rgba().chunks_exact(4).any(|pixel| pixel[3] == 0));
            assert!(frame.rgba().chunks_exact(4).any(|pixel| pixel[3] == 255));
        }
        let mut damaged = bytes.clone();
        damaged[24] ^= 1;
        assert!(PzxResource::parse(&damaged).is_err());
    }

    #[test]
    fn menu_pzx_assets_decode_global_and_image_variant_palettes() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../build/evidence/guest-package/Payload/zenonia3.app/menu");
        let assets = [
            ("logo.pzx", 30usize),
            ("TeamLogo.pzx", 1),
            ("Title.pzx", 65),
            ("opening.pzx", 17),
            ("certi.pzx", 8),
            ("ZeroGrade.pzx", 1),
        ];

        for (name, expected_frames) in assets {
            let bytes = std::fs::read(root.join(name)).unwrap();
            let resource =
                PzxResource::parse(&bytes).unwrap_or_else(|error| panic!("{name}: {error:?}"));
            assert_eq!(resource.frame_count(), expected_frames, "{name}");
            for frame_index in 0..resource.frame_count() {
                let frame = resource.frame(frame_index).unwrap();
                assert!(
                    frame.width() > 0 && frame.height() > 0,
                    "{name} frame {frame_index}"
                );
                assert_eq!(
                    frame.rgba().len(),
                    usize::from(frame.width()) * usize::from(frame.height()) * 4
                );
            }
        }
    }

    #[test]
    fn intro_script_vm_advances_the_real_map_script_stream() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../build/evidence/guest-package/Payload/zenonia3.app/script");
        let bytes = std::fs::read(root.join("map/001_001.zt1")).unwrap();
        let dialogue = std::fs::read(root.join("output_dlg.dlg")).unwrap();
        let events = script::timeline_from_bytes(&bytes, &dialogue).unwrap();
        assert_eq!(events.len(), 8);
        assert_eq!(
            events
                .iter()
                .filter(|event| event.kind == script::ScriptEventKind::State)
                .count(),
            3
        );
        assert_eq!(
            events
                .iter()
                .filter(|event| event.kind == script::ScriptEventKind::Branch)
                .count(),
            4
        );
        assert!(events
            .iter()
            .any(|event| event.kind == script::ScriptEventKind::Fade));
        let mut vm = NativeScriptVm::parse(&bytes).unwrap();
        let mut previous = 0;
        while !vm.done() {
            let current = vm.step(0.08);
            assert!(current >= previous);
            previous = current;
        }
        assert!(vm.program_counter() > 0);
        assert!(vm.opcode().is_none());
    }

    #[test]
    fn map_parses_43x32_geometry_three_layers_and_high_byte_attributes() {
        let mut bytes = Vec::new();
        bytes.extend_from_slice(&1u32.to_le_bytes());
        bytes.extend_from_slice(&3u32.to_le_bytes());
        bytes.extend_from_slice(&43u32.to_le_bytes());
        bytes.extend_from_slice(&32u32.to_le_bytes());
        bytes.extend_from_slice(&3u32.to_le_bytes());
        bytes.extend_from_slice(&1u32.to_le_bytes());
        bytes.extend_from_slice(&[0; 10]);
        let mut append_section = |layer: u16| {
            bytes.extend_from_slice(&0u32.to_le_bytes());
            bytes.extend_from_slice(&0u32.to_le_bytes());
            for index in 0..(43 * 32) as u16 {
                bytes.extend_from_slice(&(index | (0x80 + layer) << 8).to_le_bytes());
            }
        };
        for layer in 0..3u16 {
            append_section(layer);
        }

        let map = MapLayout::parse(&bytes).unwrap();
        assert_eq!((map.width(), map.height(), map.layer_count()), (43, 32, 3));
        assert_eq!(map.layers().len(), 3);
        assert_eq!(map.version(), 1);
        assert_eq!(map.metadata_count(), 1);
        assert_eq!(map.metadata().len(), 10);
        assert_eq!(map.section_offsets(), &[34, 2794, 5554]);
        assert_eq!(map.section_end_offsets(), &[2794, 5554, 8314]);
        assert_eq!(map.tile(2, 42, 31), Some((42 * 32 + 31) | 0x8200));
        assert_eq!(map.attribute(0, 0, 0), Some(0x80));
    }

    #[test]
    fn map_rejects_bytes_after_the_last_section() {
        let mut bytes = Vec::new();
        bytes.extend_from_slice(&1u32.to_le_bytes());
        bytes.extend_from_slice(&2u32.to_le_bytes());
        bytes.extend_from_slice(&1u32.to_le_bytes());
        bytes.extend_from_slice(&2u32.to_le_bytes());
        bytes.extend_from_slice(&0u32.to_le_bytes());
        bytes.extend_from_slice(&0u32.to_le_bytes());
        for layer in 0..2u16 {
            bytes.extend_from_slice(&0u32.to_le_bytes());
            bytes.extend_from_slice(&0u32.to_le_bytes());
            for index in 0..2u16 {
                bytes.extend_from_slice(&(index + layer * 2).to_le_bytes());
            }
        }
        bytes.extend_from_slice(&[1, 2, 3]);

        assert!(matches!(
            MapLayout::parse(&bytes),
            Err(NativeDataError::InvalidMap {
                reason: "map section EOF"
            })
        ));
    }

    #[test]
    fn map_renderer_uses_one_based_tile_ids_and_skips_zero_low() {
        let tiles = PzxResource {
            palette: Vec::new(),
            frames: vec![
                PzdFrame {
                    width: 1,
                    height: 1,
                    rgba: vec![255, 0, 0, 255],
                },
                PzdFrame {
                    width: 1,
                    height: 1,
                    rgba: vec![0, 255, 0, 255],
                },
                PzdFrame {
                    width: 1,
                    height: 1,
                    rgba: vec![0, 0, 255, 255],
                },
            ],
        };

        let mut map_bytes = Vec::new();
        map_bytes.extend_from_slice(&1u32.to_le_bytes());
        map_bytes.extend_from_slice(&3u32.to_le_bytes());
        map_bytes.extend_from_slice(&3u32.to_le_bytes());
        map_bytes.extend_from_slice(&1u32.to_le_bytes());
        map_bytes.extend_from_slice(&0u32.to_le_bytes());
        map_bytes.extend_from_slice(&0u32.to_le_bytes());
        let mut append_section = |values: &[u16]| {
            map_bytes.extend_from_slice(&0u32.to_le_bytes());
            map_bytes.extend_from_slice(&0u32.to_le_bytes());
            for value in values {
                map_bytes.extend_from_slice(&value.to_le_bytes());
            }
        };
        append_section(&[0x0100, 0x0101, 0x0102]);
        append_section(&[0, 0, 0]);
        append_section(&[0, 0, 0]);

        let map = MapLayout::parse(&map_bytes).unwrap();
        let rgba = render_map_rgba(&map, &tiles).unwrap();
        assert_eq!(map_frame_index(0x0100), None);
        assert_eq!(map_frame_index(0x0101), Some(0));
        assert_eq!(map_frame_index(0x0102), Some(1));
        assert_eq!(&rgba[0..4], &[0, 0, 0, 0]);
        assert_eq!(&rgba[4..8], &[255, 0, 0, 255]);
        assert_eq!(&rgba[8..12], &[0, 255, 0, 255]);
    }

    fn indexed_container(magic: &[u8; 4], class_id: u8, spans: &[Vec<u8>]) -> Vec<u8> {
        let mut expanded = Vec::new();
        let mut offsets = vec![0u32];
        for span in spans {
            expanded.extend_from_slice(span);
            offsets.push(expanded.len() as u32);
        }
        let mut compressed = ZlibEncoder::new(Vec::new(), Compression::default());
        compressed.write_all(&expanded).unwrap();
        let compressed = compressed.finish().unwrap();
        let mut bytes = Vec::new();
        bytes.extend_from_slice(magic);
        bytes.push(class_id);
        bytes.extend_from_slice(&(spans.len() as u16).to_le_bytes());
        for offset in offsets {
            bytes.extend_from_slice(&offset.to_le_bytes());
        }
        bytes.extend_from_slice(&(compressed.len() as u32).to_le_bytes());
        bytes.extend_from_slice(&compressed);
        bytes
    }

    fn solid_tile(color: [u8; 3]) -> PzdFrame {
        PzdFrame { width: 1, height: 1, rgba: vec![color[0], color[1], color[2], 255] }
    }

    #[test]
    fn map_sections_render_splits_background_from_upper_tiles() {
        let tiles = PzxResource {
            palette: Vec::new(),
            frames: vec![solid_tile([255, 0, 0]), solid_tile([0, 255, 0]), solid_tile([0, 0, 255])],
        };
        let mut map_bytes = Vec::new();
        map_bytes.extend_from_slice(&1u32.to_le_bytes());
        map_bytes.extend_from_slice(&3u32.to_le_bytes());
        map_bytes.extend_from_slice(&3u32.to_le_bytes());
        map_bytes.extend_from_slice(&1u32.to_le_bytes());
        map_bytes.extend_from_slice(&0u32.to_le_bytes());
        map_bytes.extend_from_slice(&0u32.to_le_bytes());
        let mut append_section = |values: &[u16]| {
            map_bytes.extend_from_slice(&0u32.to_le_bytes());
            map_bytes.extend_from_slice(&0u32.to_le_bytes());
            for value in values {
                map_bytes.extend_from_slice(&value.to_le_bytes());
            }
        };
        append_section(&[0x0100, 0x0101, 0x0102]);
        append_section(&[0, 0, 0]);
        append_section(&[0x0102, 0, 0x0101]);

        let map = MapLayout::parse(&map_bytes).unwrap();
        let background = render_map_rgba_sections(&map, &tiles, 0, 2).unwrap();
        let upper = render_map_rgba_sections(&map, &tiles, 2, 1).unwrap();
        let flattened = render_map_rgba(&map, &tiles).unwrap();
        assert_eq!(&background[0..4], &[0, 0, 0, 0]);
        assert_eq!(&background[4..8], &[255, 0, 0, 255]);
        assert_eq!(&background[8..12], &[0, 255, 0, 255]);
        assert_eq!(&upper[0..4], &[0, 255, 0, 255]);
        assert_eq!(&upper[4..8], &[0, 0, 0, 0]);
        assert_eq!(&upper[8..12], &[255, 0, 0, 255]);
        assert_eq!(&flattened[0..4], &[0, 255, 0, 255]);
        assert_eq!(background.len(), flattened.len());
        assert_eq!(upper.len(), flattened.len());
    }

    #[test]
    fn map_sections_bridge_sizes_copies_and_clamps_ranges() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../build/evidence/guest-package/Payload/zenonia3.app");
        let pzx_bytes = std::fs::read(root.join("map/003.pzx")).unwrap();
        let map_bytes = std::fs::read(root.join("map/001.zt1")).unwrap();
        let map_table = Zt1Table::parse(&map_bytes).unwrap();
        let map = MapLayout::parse(map_table.bytes()).unwrap();
        let tiles = PzxResource::parse(&pzx_bytes).unwrap();
        let background = render_map_rgba_sections(&map, &tiles, 0, 2).unwrap();
        let upper = render_map_rgba_sections(&map, &tiles, 2, 1).unwrap();
        assert_eq!(background.len(), upper.len());
        assert!(
            background.chunks_exact(4).zip(upper.chunks_exact(4)).any(|(back, top)| back[3] == 0 && top[3] != 0),
            "upper-only pixels must exist on map_001"
        );

        unsafe {
            let mut width = 0u32;
            let mut height = 0u32;
            assert_eq!(u32::from(map.width()) * 16, 688);
            let full = z3_native_map_sections_rgba(
                pzx_bytes.as_ptr(), pzx_bytes.len(), map_bytes.as_ptr(), map_bytes.len(), 0, 2,
                std::ptr::null_mut(), 0, &mut width, &mut height,
            );
            assert_eq!((width, height), (688, u32::from(map.height()) * 16));
            assert_eq!(full, background.len());
            let mut output = vec![1u8; full + 16];
            assert_eq!(
                z3_native_map_sections_rgba(
                    pzx_bytes.as_ptr(), pzx_bytes.len(), map_bytes.as_ptr(), map_bytes.len(), 0, 2,
                    output.as_mut_ptr(), output.len(), &mut width, &mut height,
                ),
                full
            );
            assert_eq!(&output[..full], &background[..]);
            assert!(output[full..].iter().all(|&byte| byte == 1));
            assert_eq!(
                z3_native_map_sections_rgba(
                    pzx_bytes.as_ptr(), pzx_bytes.len(), map_bytes.as_ptr(), map_bytes.len(), 2, 1,
                    std::ptr::null_mut(), usize::MAX, &mut width, &mut height,
                ),
                upper.len()
            );
            let mut beyond = vec![0u8; full];
            assert_eq!(
                z3_native_map_sections_rgba(
                    pzx_bytes.as_ptr(), pzx_bytes.len(), map_bytes.as_ptr(), map_bytes.len(), 9, 4,
                    beyond.as_mut_ptr(), beyond.len(), &mut width, &mut height,
                ),
                full
            );
            assert!(beyond.chunks_exact(4).all(|pixel| pixel[3] == 0));
            assert_eq!(
                z3_native_map_sections_rgba(
                    pzx_bytes.as_ptr(), pzx_bytes.len(), map_bytes.as_ptr(), map_bytes.len(), 0, 2,
                    output.as_mut_ptr(), full - 1, &mut width, &mut height,
                ),
                full
            );
            assert_eq!(
                z3_native_map_sections_rgba(
                    std::ptr::null(), 0, map_bytes.as_ptr(), map_bytes.len(), 0, 2,
                    output.as_mut_ptr(), output.len(), &mut width, &mut height,
                ),
                0
            );
        }
    }

    fn costume_pza_bytes() -> Vec<u8> {
        let spans: Vec<Vec<u8>> = (0..104u16)
            .map(|action| {
                let mut span = vec![2u8];
                for entry in 0..2u16 {
                    span.extend_from_slice(&(action * 2 + entry).to_le_bytes());
                    span.extend_from_slice(&[1u8, 0, 0, 0, 0, 0]);
                }
                span
            })
            .collect();
        indexed_container(b"PZA\x01", 0, &spans)
    }

    fn costume_pzf_bytes(frame_count: usize, depth_for: impl Fn(usize) -> u8) -> Vec<u8> {
        let spans: Vec<Vec<u8>> = (0..frame_count)
            .map(|frame| {
                let depth = depth_for(frame);
                let mut span = vec![1u8, 0u8];
                span.extend_from_slice(&0u16.to_le_bytes());
                span.extend_from_slice(&0i16.to_le_bytes());
                span.extend_from_slice(&0i16.to_le_bytes());
                span.push(u8::from(depth != 0));
                if depth != 0 {
                    span.push(116 + depth);
                }
                span
            })
            .collect();
        indexed_container(b"PZF\x01", 0x11, &spans)
    }

    #[test]
    fn costume_bridge_reports_per_layer_visibility_depth_and_order() {
        let pza_bytes = costume_pza_bytes();
        let head_bytes = costume_pzf_bytes(2, |frame| 1 + frame as u8);
        let weapon_bytes = costume_pzf_bytes(2, |_| 0);
        let hand_bytes = costume_pzf_bytes(1, |_| 1);
        unsafe {
            let costume = z3_native_costume_create(pza_bytes.as_ptr(), pza_bytes.len());
            assert!(!costume.is_null());
            let head = z3_native_pzf_create(head_bytes.as_ptr(), head_bytes.len());
            let weapon = z3_native_pzf_create(weapon_bytes.as_ptr(), weapon_bytes.len());
            let hand = z3_native_pzf_create(hand_bytes.as_ptr(), hand_bytes.len());
            assert!(!z3_native_costume_set_part(costume, 5, head));
            assert!(!z3_native_costume_set_part(costume, 0, std::ptr::null()));
            assert!(z3_native_costume_set_part(costume, 0, head));
            assert!(z3_native_costume_set_part(costume, 2, weapon));
            assert!(z3_native_costume_set_part(costume, 3, hand));

            let mut snapshot = NativeCostumeSnapshot::default();
            assert!(z3_native_costume_snapshot_at(costume, 1, &mut snapshot));
            assert_eq!(snapshot.image_index, 1);
            assert!(snapshot.layers[0].visible && snapshot.layers[0].depth == 2);
            assert!(!snapshot.layers[1].visible);
            assert!(snapshot.layers[2].visible && snapshot.layers[2].depth == 0);
            assert!(!snapshot.layers[3].visible && snapshot.layers[3].piece_count == 0);
            assert!(!snapshot.layers[4].visible);
            assert!(!z3_native_costume_snapshot_at(costume, u32::from(u16::MAX) + 1, &mut snapshot));
            assert!(!z3_native_costume_snapshot_at(std::ptr::null(), 1, &mut snapshot));

            assert!(z3_native_costume_select_action_row(costume, 3));
            assert!(!z3_native_costume_select_action_row(costume, 104));
            assert_eq!(z3_native_costume_advance_ticks(costume, 1), 1);
            assert!(z3_native_costume_snapshot(costume, &mut snapshot));
            assert_eq!(snapshot.action_row, 3);
            assert_eq!(snapshot.frame, 1);
            assert_eq!(snapshot.frame_count, 2);
            assert_eq!(snapshot.image_index, 7);
            assert!(snapshot.layers.iter().all(|layer| layer.pzf_frame == 7));

            let mut order = [9u8; 5];
            assert!(z3_native_player_layer_order(1, 0, 1, order.as_mut_ptr()));
            assert_eq!(order, [3, 1, 0, 2, 4]);
            assert!(!z3_native_player_layer_order(1, 0, 1, std::ptr::null_mut()));
            assert_eq!(z3_native_player_layer_rank(1, 0, 1, 3), 0);

            z3_native_pzf_destroy(hand);
            z3_native_pzf_destroy(weapon);
            z3_native_pzf_destroy(head);
            z3_native_costume_destroy(costume);
        }
    }

    #[test]
    fn canvas_blit_applies_mode10_grayscale_payload() {
        unsafe {
            let canvas = z3_native_canvas_create(1, 1);
            assert!(!canvas.is_null());
            let red = [255u8, 0, 0, 255];
            let expected = animation_player::composite_rgb565_with_payload(0xf800, 0, 10, 8).unwrap();
            assert!(z3_native_canvas_blit(canvas, red.as_ptr(), red.len(), 1, 1, 0, 0, 10, 8, false, false));
            let mut output = [0u8; 4];
            assert_eq!(z3_native_canvas_rgba(canvas, output.as_mut_ptr(), output.len()), 4);
            let pixel = (u16::from(output[0] >> 3) << 11) | (u16::from(output[1] >> 2) << 5) | u16::from(output[2] >> 3);
            assert_eq!(pixel, expected);
            assert!(z3_native_canvas_blit(canvas, red.as_ptr(), red.len(), 1, 1, 0, 0, 10, 0, false, false));
            z3_native_canvas_rgba(canvas, output.as_mut_ptr(), output.len());
            let pixel = (u16::from(output[0] >> 3) << 11) | (u16::from(output[1] >> 2) << 5) | u16::from(output[2] >> 3);
            assert_eq!(pixel, 0x528a);
            z3_native_canvas_destroy(canvas);
        }
    }

    #[test]
    fn engine_map_grayscale_bridge_defaults_off_and_follows_opcode81() {
        use script::{ScriptEvent, ScriptEventKind};
        let mut engine = engine::NativeEngine::new();
        unsafe {
            assert_eq!(z3_native_engine_map_grayscale(&engine), -1);
            assert_eq!(z3_native_engine_map_grayscale(std::ptr::null()), -1);
        }
        assert!(engine.apply_actor_script_event(&ScriptEvent {
            kind: ScriptEventKind::Unknown,
            opcode: 81,
            actor: None,
            values: [0; 4],
            operands: vec![16],
            word_offset: 0,
            dialogue_index: None,
            text: Vec::new(),
        }));
        assert_eq!(engine.map_grayscale(), 0);
        assert!(engine.apply_actor_script_event(&ScriptEvent {
            kind: ScriptEventKind::Unknown,
            opcode: 81,
            actor: None,
            values: [0; 4],
            operands: vec![7],
            word_offset: 0,
            dialogue_index: None,
            text: Vec::new(),
        }));
        assert_eq!(engine.map_grayscale(), 7);
        unsafe {
            assert_eq!(z3_native_engine_map_grayscale(&engine), 7);
        }
    }

    #[test]
    fn map_tilesets_and_indices_fit_the_recovered_assets() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../build/evidence/guest-package/Payload/zenonia3.app");
        let map_table = Zt1Table::parse(&std::fs::read(root.join("map/001.zt1")).unwrap()).unwrap();
        let map = MapLayout::parse(map_table.bytes()).unwrap();
        assert_eq!(
            map.tileset_id(),
            3,
            "map_001 header field 4 names its tileset"
        );
        let tiles = PzxResource::parse(&std::fs::read(root.join("map/003.pzx")).unwrap()).unwrap();
        assert!(
            tiles.frame_count() >= 145,
            "tileset 3 must cover the max index"
        );
        for (layer, cell) in
            map.layers().iter().enumerate().flat_map(|(layer, values)| {
                values.values().iter().map(move |value| (layer, *value))
            })
        {
            if map_frame_index(cell).is_none() {
                continue;
            }
            assert!(
                map_frame_index(cell).is_some_and(|index| index < tiles.frame_count()),
                "map_001 layer {layer} cell {cell:#06x} must fit tileset 3"
            );
        }

        let bg_table = Zt1Table::parse(&std::fs::read(root.join("map/202.zt1")).unwrap()).unwrap();
        let bg = MapLayout::parse(bg_table.bytes()).unwrap();
        assert_eq!(bg.tileset_id(), 40, "background floor names tileset 40");
        let bg_tiles =
            PzxResource::parse(&std::fs::read(root.join("map/040.pzx")).unwrap()).unwrap();
        let mut drawn = 0usize;
        for &cell in bg.layers()[0].values() {
            if let Some(index) = map_frame_index(cell) {
                assert!(index < bg_tiles.frame_count());
                drawn += 1;
            }
        }
        assert!(
            drawn as f64 / (usize::from(bg.width()) * usize::from(bg.height())) as f64 > 0.99,
            "ground floor layer must be nearly fully covered"
        );
    }

    #[test]
    fn gxl_parses_type_table_and_typed_fields() {
        let mut bytes = b"GXL\x01".to_vec();
        bytes.extend_from_slice(&3u16.to_le_bytes()); // record_size
        bytes.extend_from_slice(&2u16.to_le_bytes()); // column_count
        bytes.extend_from_slice(&2u16.to_le_bytes()); // row_count
        bytes.extend_from_slice(&[0x00, 0x02]); // type table: u8, u16
        bytes.extend_from_slice(&[0x41, 0x34, 0x12]); // record 0
        bytes.extend_from_slice(&[0x42, 0x56, 0x78]); // record 1

        let table = GxlTable::parse(&bytes).unwrap();
        assert_eq!(table.record_size(), 3);
        assert_eq!(table.column_count(), 2);
        assert_eq!(table.row_count(), 2);
        assert_eq!(table.record_count(), 2);
        assert_eq!(table.record(1), Some(&b"\x42\x56\x78"[..]));
        assert_eq!(table.field_u8(0, 0), Some(0x41));
        assert_eq!(table.field_u16(0, 1), Some(0x1234));
        assert_eq!(table.field_u8(1, 0), Some(0x42));
        assert_eq!(table.field_u16(1, 1), Some(0x7856));
        assert_eq!(table.column_offsets(), &[0, 1]);
    }

    #[test]
    fn gst_reads_indexed_nul_terminated_strings() {
        let mut bytes = b"GST\x01\x02\x00\x0c\x00".to_vec();
        bytes.extend_from_slice(&14u16.to_le_bytes());
        bytes.extend_from_slice(&20u16.to_le_bytes());
        bytes.extend_from_slice(b"xxfirst\0second\0");

        let table = GstTable::parse(&bytes).unwrap();
        assert_eq!(table.count(), 3);
        assert_eq!(table.data_offset(), 12);
        assert_eq!(table.entry(0), Some(&b"xx"[..]));
        assert_eq!(table.entry(1), Some(&b"first"[..]));
        assert_eq!(table.entry(2), Some(&b"second"[..]));
        assert_eq!(table.entry(3), None);
    }

    #[test]
    fn gst_ffi_reports_and_copies_entries() {
        let mut bytes = b"GST\x01\x02\x00\x0c\x00".to_vec();
        bytes.extend_from_slice(&14u16.to_le_bytes());
        bytes.extend_from_slice(&20u16.to_le_bytes());
        bytes.extend_from_slice(b"xxfirst\0second\0");
        let mut compressed = ZlibEncoder::new(Vec::new(), Compression::default());
        compressed.write_all(&bytes).unwrap();
        let compressed = compressed.finish().unwrap();
        let mut zt1 = Vec::new();
        zt1.extend_from_slice(&(8 + compressed.len() as u32).to_le_bytes());
        zt1.extend_from_slice(&(bytes.len() as u32).to_le_bytes());
        zt1.extend_from_slice(&compressed);
        let mut output = [0u8; 6];

        assert_eq!(
            unsafe { z3_native_string_count(zt1.as_ptr(), zt1.len()) },
            3
        );
        assert_eq!(
            unsafe {
                z3_native_string_copy(
                    zt1.as_ptr(),
                    zt1.len(),
                    2,
                    output.as_mut_ptr(),
                    output.len(),
                )
            },
            6
        );
        assert_eq!(&output, b"second");
    }

    #[test]
    fn resource_index_is_path_typed_and_hashed() {
        let mut archive = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        let options = FileOptions::default();
        archive.start_file("data/XlsTitle.zt1", options).unwrap();
        archive.write_all(b"table").unwrap();
        archive.start_file("ui_title_logo0.png", options).unwrap();
        archive.write_all(b"png").unwrap();
        let bytes = archive.finish().unwrap().into_inner();

        let index = ResourceIndex::from_zip_bytes(&bytes).unwrap();
        assert_eq!(index.entries().len(), 2);
        assert_eq!(
            index.find("data/XlsTitle.zt1").unwrap().kind,
            ResourceKind::Zt1
        );
        assert_eq!(
            index.find("ui_title_logo0.png").unwrap().kind,
            ResourceKind::Png
        );
        assert_ne!(index.find("ui_title_logo0.png").unwrap().sha256, [0; 32]);
    }

    #[test]
    fn resource_archive_reads_the_exact_entry() {
        let mut archive = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        let options = FileOptions::default();
        archive.start_file("data/XlsTitle.zt1", options).unwrap();
        archive.write_all(b"table").unwrap();
        let bytes = archive.finish().unwrap().into_inner();

        let archive = ResourceArchive::open(&bytes).unwrap();
        assert_eq!(archive.read("data/XlsTitle.zt1").unwrap(), b"table");
    }

    #[test]
    fn player_movement_uses_full_map_bounds_not_the_screen_box() {
        let mut state = NativeGameState::default();
        state.screen = NativeScreen::Gameplay;
        state.set_world_size(688.0, 512.0);
        state.set_input(1.0, 1.0);
        for _ in 0..400 {
            state.tick(0.1);
        }
        let (x, y) = state.player_position();
        assert!(
            x > 468.0,
            "player should pass the old 480-wide clamp, got {x}"
        );
        assert!(
            y > 308.0,
            "player should pass the old 320-tall clamp, got {y}"
        );
        assert!(x <= 676.0 && y <= 500.0, "player must stay inside the map");
    }

    #[test]
    fn world_size_rejects_nonsense_values() {
        let mut state = NativeGameState::default();
        state.set_world_size(688.0, 512.0);
        state.set_world_size(0.0, -5.0);
        state.screen = NativeScreen::Gameplay;
        state.set_input(1.0, 0.0);
        for _ in 0..400 {
            state.tick(0.1);
        }
        assert!(state.player_position().0 > 468.0);
    }
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_engine_player_level(engine: *const NativeEngine) -> u32 {
    unsafe { engine.as_ref() }.and_then(NativeEngine::player_level).map_or(0, u32::from)
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_engine_player_visible(engine: *const NativeEngine) -> bool {
    unsafe { engine.as_ref() }.is_some_and(NativeEngine::player_visible)
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_engine_map_grayscale(engine: *const NativeEngine) -> i32 {
    unsafe { engine.as_ref() }.map_or(-1, |engine| i32::from(engine.map_grayscale()))
}

#[no_mangle]
pub extern "C" fn z3_native_canvas_create(width: u32, height: u32) -> *mut animation_player::Rgb565Canvas {
    animation_player::Rgb565Canvas::new(width as usize, height as usize).map_or(std::ptr::null_mut(), |canvas| Box::into_raw(Box::new(canvas)))
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_canvas_destroy(canvas: *mut animation_player::Rgb565Canvas) {
    if !canvas.is_null() { drop(unsafe { Box::from_raw(canvas) }); }
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_canvas_ordinary_line(canvas: *mut animation_player::Rgb565Canvas,
    x0: i32, y0: i32, x1: i32, y1: i32, argb: u32) -> bool {
    let Some(canvas) = (unsafe { canvas.as_mut() }) else { return false; };
    canvas.draw_ordinary_nonadditive_line([x0, y0], [x1, y1], argb).is_some()
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_canvas_clear(canvas: *mut animation_player::Rgb565Canvas, color: u16) {
    if let Some(canvas) = unsafe { canvas.as_mut() } { canvas.clear(color); }
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_canvas_blit(canvas: *mut animation_player::Rgb565Canvas, rgba: *const u8, length: usize, width: u32, height: u32, x: i32, y: i32, mode: u8, payload: u32, flip_x: bool, flip_y: bool) -> bool {
    let Some(canvas) = (unsafe { canvas.as_mut() }) else { return false; };
    if rgba.is_null() { return false; }
    canvas.blit_rgba(unsafe { std::slice::from_raw_parts(rgba, length) }, width as usize, height as usize, x, y, mode, payload, flip_x, flip_y)
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_canvas_rgba(canvas: *const animation_player::Rgb565Canvas, output: *mut u8, capacity: usize) -> usize {
    let Some(canvas) = (unsafe { canvas.as_ref() }) else { return 0; };
    let rgba = canvas.rgba();
    if !output.is_null() && capacity >= rgba.len() { unsafe { std::ptr::copy_nonoverlapping(rgba.as_ptr(), output, rgba.len()) }; }
    rgba.len()
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_canvas_screen_blend(canvas: *mut animation_player::Rgb565Canvas, engine: *const NativeEngine) -> bool {
    let (Some(canvas), Some(engine)) = (unsafe { canvas.as_mut() }, unsafe { engine.as_ref() }) else { return false; };
    let (color, strength) = engine.screen_blend();
    canvas.screen_blend(color, strength)
}

#[repr(C)]
#[derive(Default, Clone, Copy)]
pub struct NativeScreenEffects {
    pub blend_color: u32,
    pub blend_strength: u32,
    pub transition_mode: u32,
    pub transition_color: u32,
    pub transition_phase: u32,
    pub transition_busy: u32,
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_engine_screen_effects(engine: *const NativeEngine, effects: *mut NativeScreenEffects) -> bool {
    let (Some(engine), Some(effects)) = (unsafe { engine.as_ref() }, unsafe { effects.as_mut() }) else { return false; };
    let (color, strength) = engine.screen_blend();
    let (mode, transition_color, phase, busy) = engine.transition_snapshot().unwrap_or((0, 0, 0, false));
    *effects = NativeScreenEffects {
        blend_color: u32::from(color), blend_strength: u32::from(strength),
        transition_mode: u32::from(mode), transition_color: u32::from(transition_color),
        transition_phase: u32::from(phase), transition_busy: u32::from(busy),
    };
    true
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_engine_transition_rendered(engine: *mut NativeEngine) {
    if let Some(engine) = unsafe { engine.as_mut() } { engine.transition_rendered(); }
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_canvas_screen_effects(canvas: *mut animation_player::Rgb565Canvas, effects: *const NativeScreenEffects) -> bool {
    let (Some(canvas), Some(effects)) = (unsafe { canvas.as_mut() }, unsafe { effects.as_ref() }) else { return false; };
    if effects.blend_strength > 15 || effects.transition_mode > 2 || effects.transition_phase > 15 { return false; }
    canvas.screen_blend(effects.blend_color as u16, effects.blend_strength as u8);
    effects.transition_mode == 0 || canvas.transition_blend(effects.transition_color as u16, effects.transition_phase as u8)
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_engine_camera_position(engine: *const NativeEngine, x: *mut f32, y: *mut f32) -> bool {
    let (Some(engine), Some(x), Some(y)) = (unsafe { engine.as_ref() }, unsafe { x.as_mut() }, unsafe { y.as_mut() }) else { return false; };
    let point = engine.camera_position();
    *x = point.x;
    *y = point.y;
    true
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_engine_finish_script_scene(engine: *mut NativeEngine) {
    if let Some(engine) = unsafe { engine.as_mut() } { engine.finish_script_scene(); }
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_engine_scripted_walk_status(engine: *const NativeEngine) -> u32 {
    unsafe { engine.as_ref() }.map_or(0, NativeEngine::scripted_walk_status)
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_engine_load_npc_movement_table(engine: *mut NativeEngine, bytes: *const u8, length: usize) -> bool {
    let Some(engine) = (unsafe { engine.as_mut() }) else { return false; };
    if bytes.is_null() { return false; }
    engine.load_npc_movement_table(unsafe { std::slice::from_raw_parts(bytes, length) })
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_engine_load_monster_movement_table(engine: *mut NativeEngine, bytes: *const u8, length: usize) -> bool {
    let Some(engine) = (unsafe { engine.as_mut() }) else { return false; };
    if bytes.is_null() { return false; }
    engine.load_monster_movement_table(unsafe { std::slice::from_raw_parts(bytes, length) })
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_engine_scripted_walk_actor(engine: *const NativeEngine) -> u32 {
    unsafe { engine.as_ref() }.map_or(u32::MAX, NativeEngine::scripted_walk_actor)
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_engine_load_item_table(engine: *mut NativeEngine, bytes: *const u8, length: usize) -> bool {
    let Some(engine) = (unsafe { engine.as_mut() }) else { return false; };
    if bytes.is_null() { return false; }
    engine.load_item_table(unsafe { std::slice::from_raw_parts(bytes, length) })
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_engine_initialize_inventory(engine: *mut NativeEngine, bytes: *const u8, length: usize, player_class: u8) -> bool {
    let Some(engine) = (unsafe { engine.as_mut() }) else { return false; };
    if bytes.is_null() { return false; }
    engine.initialize_player_inventory(unsafe { std::slice::from_raw_parts(bytes, length) }, player_class)
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_engine_load_script_destination(engine: *mut NativeEngine, bytes: *const u8, length: usize, map: u16, x: u8, y: u8, facing: u8) -> bool {
    let Some(engine) = (unsafe { engine.as_mut() }) else { return false; };
    if bytes.is_null() { return false; }
    engine.load_script_destination(unsafe { std::slice::from_raw_parts(bytes, length) }, map, x, y, facing).is_ok()
}

#[no_mangle]
pub extern "C" fn z3_native_scheduler_create(deadline_ms: u64) -> *mut animation_player::OneShotScheduler {
    Box::into_raw(Box::new(animation_player::OneShotScheduler::new(deadline_ms)))
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_scheduler_destroy(scheduler: *mut animation_player::OneShotScheduler) {
    if !scheduler.is_null() { drop(unsafe { Box::from_raw(scheduler) }); }
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_scheduler_begin(scheduler: *mut animation_player::OneShotScheduler, now_ms: u64) -> bool {
    unsafe { scheduler.as_mut() }.is_some_and(|scheduler| scheduler.try_begin(now_ms))
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_scheduler_finish(scheduler: *mut animation_player::OneShotScheduler, now_ms: u64, period_ms: u32, deadline_ms: *mut u64) -> bool {
    let (Some(scheduler), Some(deadline)) = (unsafe { scheduler.as_mut() }, unsafe { deadline_ms.as_mut() }) else { return false; };
    let Some(next) = scheduler.finish(now_ms, period_ms) else { return false; };
    *deadline = next;
    true
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_engine_tick_original_update(engine: *mut NativeEngine, period_ms: u32) {
    if let Some(engine) = unsafe { engine.as_mut() } { engine.tick_original_update(period_ms); }
}
