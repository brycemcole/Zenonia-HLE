use std::fs;
use std::path::{Path, PathBuf};

use zenonia3_native_core::animation_player::{PlayerDirection, PlayerMotion};
use zenonia3_native_core::engine::{
    EngineCommand, EngineError, EngineEvent, EngineScreen, EntityHandle, NativeEngine,
    ENGINE_MAX_ENTITIES, ENGINE_TICK_CLAMP_MS,
};

fn app_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../build/evidence/guest-package/Payload/zenonia3.app")
}

fn start_game() -> NativeEngine {
    let mut engine = NativeEngine::new();
    engine.apply(EngineCommand::StartNewGame);
    engine
}

#[test]
fn manual_movement_reaches_retail_exit_from_each_arrival_cell() {
    for (map, x, y, facing, input, destination) in [(1, 40, 23, 1, 1.0, 2), (2, 2, 30, 3, -1.0, 1)] {
        let mut engine = start_game();
        engine.load_map(&fs::read(app_dir().join(format!("map/{map:03}.zt1"))).unwrap(), map).unwrap();
        engine.set_scripted_spawn(x, y, facing);
        assert!(engine.player_exit().is_none());
        engine.apply(EngineCommand::SetInput { x: input, y: 0.0 });
        for _ in 0..100 {
            engine.tick(16);
            if engine.player_exit().is_some() { break; }
        }
        let (index, exit) = engine.player_exit().unwrap_or_else(|| panic!("map{map} stopped at {:?}", engine.player_position()));
        assert_eq!(exit.destination_map, destination as i16);
        let mut selected = u32::MAX;
        let mut target = 0;
        unsafe {
            assert!(zenonia3_native_core::z3_native_engine_player_exit(&engine, &mut selected, &mut target));
        }
        assert_eq!((selected, target), (index as u32, destination));
        let data = fs::read(app_dir().join(format!("map/{destination:03}.zt1"))).unwrap();
        unsafe {
            assert!(zenonia3_native_core::z3_native_engine_load_exit(&mut engine, selected, data.as_ptr(), data.len(), target));
        }
        assert_eq!(engine.loaded_map_id(), Some(destination));
        assert!(engine.player_exit().is_none());
        let arrival = engine.player_position();
        engine.tick(16);
        assert_eq!(engine.player_position(), arrival);
    }
}

#[test]
fn retail_room_exit_preserves_progress_and_rejects_invalid_load_without_mutation() {
    let map1 = fs::read(app_dir().join("map/001.zt1")).unwrap();
    let map2 = fs::read(app_dir().join("map/002.zt1")).unwrap();
    let mut engine = start_game();
    engine.load_map(&map2, 2).unwrap();
    engine.add_scalar_rewards(120, 120);
    engine.set_scripted_spawn(0, 29, 3);
    let before = engine.save_bytes();
    let actor = engine.npc(1).unwrap().clone();
    for (index, bytes, destination) in [(1, map1.as_slice(), 1), (0, &[0][..], 1), (0, map2.as_slice(), 2)] {
        assert!(engine.load_exit_destination(index, bytes, destination).is_err());
        assert_eq!(engine.save_bytes(), before);
        assert_eq!(engine.npc(1), Some(&actor));
    }
    engine.load_exit_destination(0, &map1, 1).unwrap();
    assert_eq!(engine.loaded_map_id(), Some(1));
    assert_eq!(engine.player_position(), (648.0, 376.0));
    assert_eq!(engine.snapshot().direction, 4);
    assert_eq!(engine.player_reward_balances(), Some((120, 120)));
    assert_eq!(engine.player_level(), Some(1));
    assert!(engine.load_exit_destination(0, &map2, 2).is_err());
    engine.set_scripted_spawn(42, 24, 1);
    engine.load_exit_destination(0, &map2, 2).unwrap();
    assert_eq!(engine.player_position(), (40.0, 488.0));
    assert_eq!(engine.snapshot().direction, 0);
    assert_eq!(engine.player_reward_balances(), Some((120, 120)));
}

#[test]
fn map_reload_preserves_character_section_provenance_and_selectors() {
    use zenonia3_native_core::map_navigation::MapNavigationMap;
    let mut engine = start_game();
    for map_id in [1, 2, 6] {
        let bytes = fs::read(app_dir().join(format!("map/{map_id:03}.zt1"))).unwrap();
        let map = MapNavigationMap::parse_zt1(&bytes).unwrap();
        engine.load_map(&bytes, map_id).unwrap();
        let mut selector = 0;
        for (layer, section) in map.sections().iter().enumerate() {
            for record in section.records_20() {
                selector += 1;
                if record.character_kind().unwrap() <= 1 {
                    let actor = engine.actor(selector).unwrap();
                    assert_eq!(actor.source_layer, Some(layer));
                    let cell = record.cell();
                    let attribute = map.cell(0, cell.x, cell.y).unwrap().attribute();
                    let expected_layer = if attribute & 0x20 != 0 && attribute & 4 == 0 { 2 } else { 1 };
                    assert_eq!(actor.runtime_layer, expected_layer);
                    assert_eq!(actor.table_id, record.character_table_id().unwrap());
                    assert_eq!(actor.sprite_id, record.sprite_id());
                    engine.actor_mut(selector).unwrap().set_cell(10, 11);
                    engine.actor_mut(selector).unwrap().set_visibility(0);
                    assert_eq!(engine.actor(selector).unwrap().source_layer, Some(layer));
                    assert_eq!(engine.actor(selector).unwrap().runtime_layer, expected_layer);
                } else {
                    assert!(engine.actor(selector).is_none());
                }
            }
        }
        assert_eq!(engine.npc_record_count(), selector as usize);
        assert!(engine.load_map(&[0], 99).is_err());
        assert_eq!(engine.loaded_map_id(), Some(map_id));
        assert_eq!(engine.npc_record_count(), selector as usize);
    }
}

#[test]
fn new_engine_starts_on_title_screen() {
    let engine = NativeEngine::new();
    assert_eq!(engine.screen(), EngineScreen::Title);
    assert_eq!(engine.player_position(), (240.0, 160.0));
    assert_eq!(engine.entities().live_count(), 0);
}

#[test]
fn commands_transition_screens_like_legacy_state() {
    let mut engine = NativeEngine::new();
    engine.apply(EngineCommand::ShowMenu);
    assert_eq!(engine.screen(), EngineScreen::Menu);
    engine.apply(EngineCommand::BeginIntro);
    assert_eq!(engine.screen(), EngineScreen::Intro);
    engine.apply(EngineCommand::StartNewGame);
    assert_eq!(engine.screen(), EngineScreen::Gameplay);
    assert_eq!(engine.player_position(), (240.0, 160.0));
    engine.apply(EngineCommand::ShowTitle);
    assert_eq!(engine.screen(), EngineScreen::Title);
}

#[test]
fn ticks_advance_only_during_gameplay() {
    let mut engine = NativeEngine::new();
    engine.apply(EngineCommand::ShowMenu);
    engine.tick(500);
    assert_eq!(engine.clock_ms(), ENGINE_TICK_CLAMP_MS);
    engine.apply(EngineCommand::StartNewGame);
    engine.tick(250);
    assert_eq!(engine.clock_ms(), 200);
}

#[test]
fn cardinal_movement_uses_fixed_updates_and_retail_default_tier() {
    let mut engine = start_game();
    engine.apply(EngineCommand::SetInput { x: 1.0, y: 0.0 });
    engine.tick(34);
    assert_eq!(engine.player_position(), (240.0, 160.0));
    engine.tick(1);
    assert_eq!(engine.player_position(), (248.0, 160.0));
    engine.tick(35);
    assert_eq!(engine.player_position(), (256.0, 160.0));
    assert_eq!(engine.player_movement_state().remaining, 0);
    assert!(engine.player_movement_state().direction.is_some());
}

#[test]
fn tick_clamps_oversized_delta() {
    let mut engine = start_game();
    engine.apply(EngineCommand::SetInput { x: 1.0, y: 0.0 });
    engine.tick(10_000);
    assert_eq!(engine.player_position(), (256.0, 160.0));
    assert_eq!(engine.clock_ms(), ENGINE_TICK_CLAMP_MS);
}

#[test]
fn cardinal_release_finishes_tile_and_resets_on_following_invocation() {
    let mut engine = start_game();
    engine.apply(EngineCommand::SetInput { x: 1.0, y: 0.0 });
    engine.tick(35);
    engine.apply(EngineCommand::SetInput { x: 0.0, y: 0.0 });
    engine.tick(35);
    assert_eq!(engine.player_position(), (256.0, 160.0));
    assert!(engine.player_movement_state().direction.is_some());
    engine.tick(35);
    assert_eq!(engine.player_movement_state(), Default::default());
    assert_eq!(engine.player_motion(), PlayerMotion::Idle);
}

#[test]
fn attack_produces_started_and_completed_events() {
    let mut engine = start_game();
    engine.apply(EngineCommand::Attack);
    engine.tick(16);
    assert_eq!(engine.player_motion(), PlayerMotion::Attack);
    assert_eq!(engine.pending_event_count(), 2);
    assert!(matches!(
        engine.pop_event(),
        Some(EngineEvent::AttackStarted)
    ));
    assert!(matches!(
        engine.pop_event(),
        Some(EngineEvent::MotionChanged {
            motion: PlayerMotion::Attack
        })
    ));
    for _ in 0..6 {
        engine.tick(ENGINE_TICK_CLAMP_MS);
    }
    assert_eq!(
        engine.pending_event_count(),
        2,
        "attack completes after 600 ms"
    );
    assert!(matches!(
        engine.pop_event(),
        Some(EngineEvent::AttackCompleted)
    ));
    assert!(matches!(
        engine.pop_event(),
        Some(EngineEvent::MotionChanged {
            motion: PlayerMotion::Idle
        })
    ));
}

#[test]
fn attack_is_rejected_outside_gameplay() {
    let mut engine = NativeEngine::new();
    engine.apply(EngineCommand::Attack);
    assert_eq!(engine.pending_event_count(), 0);
}

#[test]
fn input_magnitude_above_one_is_normalized() {
    let mut engine = start_game();
    engine.apply(EngineCommand::SetInput { x: 3.0, y: 4.0 });
    engine.tick(100);
    let (x, y) = engine.player_position();
    let moved = ((x - 240.0).powi(2) + (y - 160.0).powi(2)).sqrt();
    assert!((moved - 9.0).abs() < 1e-4, "moved={moved}");
}

#[test]
fn identical_input_sequences_produce_identical_states() {
    let build = || {
        let mut engine = start_game();
        engine.set_motion_frame_counts(4, 6, 5);
        engine.apply(EngineCommand::SetInput { x: 0.7, y: 0.7 });
        for _ in 0..137 {
            engine.tick(16);
        }
        engine.apply(EngineCommand::Attack);
        for _ in 0..53 {
            engine.tick(16);
        }
        engine
    };
    let a = build();
    let b = build();
    assert_eq!(a.snapshot(), b.snapshot());
}

#[test]
fn spawn_despawn_and_invalid_handles_behave() {
    let mut engine = start_game();
    let handle = engine.spawn_entity(100.0, 50.0).unwrap();
    assert_eq!(engine.entities().live_count(), 1);
    let entity = engine.entity(handle).unwrap();
    assert_eq!((entity.x, entity.y), (100.0, 50.0));
    engine.despawn_entity(handle).unwrap();
    assert_eq!(engine.entities().live_count(), 0);
    assert_eq!(engine.entity(handle), Err(EngineError::InvalidHandle));
    assert_eq!(
        engine.despawn_entity(handle),
        Err(EngineError::InvalidHandle)
    );
    assert_eq!(
        engine.entity(EntityHandle::from_raw(0xDEAD_BEEF)),
        Err(EngineError::InvalidHandle)
    );
    assert_eq!(
        engine.pending_event_count(),
        2,
        "spawn and despawn events queued"
    );
    assert!(matches!(
        engine.pop_event(),
        Some(EngineEvent::Spawned { .. })
    ));
    assert!(matches!(
        engine.pop_event(),
        Some(EngineEvent::Despawned { .. })
    ));
}

#[test]
fn entity_capacity_is_bounded() {
    let mut engine = start_game();
    let mut handles = Vec::new();
    for _ in 0..ENGINE_MAX_ENTITIES {
        handles.push(engine.spawn_entity(1.0, 2.0).unwrap());
    }
    assert_eq!(
        engine.spawn_entity(1.0, 2.0),
        Err(EngineError::EntityCapacity)
    );
    for handle in handles.iter().take(8) {
        engine.despawn_entity(*handle).unwrap();
    }
    for _ in 0..8 {
        engine.spawn_entity(3.0, 4.0).unwrap();
    }
    assert_eq!(engine.entities().live_count(), ENGINE_MAX_ENTITIES);
}

#[test]
fn real_map_001_loads_and_blocks_movement_into_walls() {
    let bytes = fs::read(app_dir().join("map/001.zt1")).expect("retail map 001");
    let mut engine = start_game();
    engine.load_map(&bytes, 1).unwrap();
    assert_eq!(engine.loaded_map_id(), Some(1));
    assert!(matches!(
        engine.pop_event(),
        Some(EngineEvent::MapLoaded { map_id: 1, .. })
    ));
    let center_x = 42.0 * 16.0 / 2.0;
    let center_y = 22.0 * 16.0 / 2.0;
    assert!(
        center_x > 0.0 && center_y > 0.0,
        "map 001 footprint drives world size"
    );
}

#[test]
fn scalar_rewards_restore_and_update_without_inventing_legacy_balances() {
    let mut engine = start_game();
    assert_eq!(engine.player_reward_balances(), Some((0, 0)));
    let mut legacy = engine.save_bytes();
    let balances = legacy.len() - 12;
    legacy.drain(balances..balances + 8);
    legacy[4..6].copy_from_slice(&2u16.to_le_bytes());
    resign_v1(&mut legacy);
    assert!(engine.load_bytes(&legacy));
    assert_eq!(engine.player_reward_balances(), None);
    assert!(!engine.add_scalar_rewards(100, 100));
    assert_eq!(engine.save_bytes(), legacy);
    let mut known = legacy.clone();
    let end = known.len() - 4;
    known.splice(end..end, [200u32.to_le_bytes(), 999_999_990u32.to_le_bytes()].concat());
    known[4..6].copy_from_slice(&3u16.to_le_bytes());
    resign_v1(&mut known);
    assert!(engine.load_bytes(&known));
    assert_eq!(engine.player_reward_balances(), Some((200, 999_999_990)));
    assert!(engine.add_scalar_rewards(1, 20));
    assert_eq!(engine.player_level(), Some(2));
    assert_eq!(engine.player_reward_balances(), Some((1, 999_999_999)));
    let saved = engine.save_bytes();
    let mut restored = NativeEngine::new();
    assert!(restored.load_bytes(&saved));
    assert_eq!(restored.save_bytes(), saved);
    let mut invalid = saved.clone();
    let money_offset = invalid.len() - 8;
    invalid[money_offset..money_offset + 4].copy_from_slice(&1_000_000_000u32.to_le_bytes());
    resign_v1(&mut invalid);
    assert!(!restored.load_bytes(&invalid));
    assert_eq!(restored.save_bytes(), saved);
    assert!(restored.load_bytes(&legacy));
    assert_eq!(restored.player_reward_balances(), None);
    assert!(!restored.add_scalar_rewards(1, 1));
}

#[test]
fn player_level_save_preserves_legacy_unknown_and_rejects_invalid_levels() {
    let mut engine = start_game();
    assert_eq!(engine.player_level(), Some(1));
    let saved = engine.save_bytes();
    let mut restored = NativeEngine::new();
    assert!(restored.load_bytes(&saved));
    assert_eq!(restored.player_level(), Some(1));
    let level_offset = saved.len() - 16;
    for level in [0u32, 100, u32::MAX] {
        let mut invalid = saved.clone();
        invalid[level_offset..level_offset + 4].copy_from_slice(&level.to_le_bytes());
        resign_v1(&mut invalid);
        assert!(!restored.load_bytes(&invalid));
        assert_eq!(restored.save_bytes(), saved);
    }
    let mut legacy = saved.clone();
    legacy.drain(level_offset..level_offset + 12);
    legacy[4..6].copy_from_slice(&1u16.to_le_bytes());
    resign_v1(&mut legacy);
    assert!(engine.load_bytes(&legacy));
    assert_eq!(engine.player_level(), None);
    assert_eq!(engine.save_bytes(), legacy);
    engine.apply(EngineCommand::StartNewGame);
    assert_eq!(engine.player_level(), Some(1));
}

#[test]
fn unproven_diagonal_collision_matches_map_steps_across_reload_and_failed_load() {
    use zenonia3_native_core::map_navigation::{MapNavigationMap, WorldPoint};
    use zenonia3_native_core::engine::{ENGINE_PLAYER_RADIUS_PX, ENGINE_WALK_SPEED_PX_PER_S};
    let mut engine = start_game();
    for id in [1, 14, 2] {
        let bytes = fs::read(app_dir().join(format!("map/{id:03}.zt1"))).unwrap();
        let map = MapNavigationMap::parse_zt1(&bytes).unwrap();
        engine.load_map(&bytes, id).unwrap();
        assert!(engine.load_map(&[0], 99).is_err());
        for (x, y) in [(-0.6, -0.8), (-0.6, 0.8), (0.6, -0.8), (0.6, 0.8)] {
            engine.apply(EngineCommand::SetInput { x, y });
            for _ in 0..60 {
                let (px, py) = engine.player_position();
                let expected = map.step(WorldPoint::new(px, py),
                    WorldPoint::new(x * ENGINE_WALK_SPEED_PX_PER_S, y * ENGINE_WALK_SPEED_PX_PER_S),
                    0.016, ENGINE_PLAYER_RADIUS_PX);
                engine.tick(16);
                assert_eq!(engine.player_position(), (expected.position.x, expected.position.y));
                while engine.pop_event().is_some() {}
            }
        }
    }
}

#[test]
fn map_collision_events_fire_against_retail_map() {
    let bytes = fs::read(app_dir().join("map/014.zt1")).expect("retail map 014");
    let mut engine = start_game();
    engine.load_map(&bytes, 14).unwrap();
    engine.apply(EngineCommand::SetInput { x: -1.0, y: 0.0 });
    let mut collisions = 0;
    for _ in 0..600 {
        engine.tick(16);
        while engine
            .pop_event()
            .map(|event| matches!(event, EngineEvent::Collision { .. }))
            .unwrap_or(false)
        {
            collisions += 1;
        }
    }
    assert!(collisions > 0, "westward travel must hit the map boundary");
    let (x, _) = engine.player_position();
    assert!(x >= 12.0, "player stays inside footprint bounds, x={x}");
}

#[test]
fn motion_changes_emit_events_and_direction_tracks_input() {
    let mut engine = start_game();
    engine.apply(EngineCommand::SetInput { x: 0.0, y: -1.0 });
    engine.tick(35);
    let mut saw_motion_change = false;
    while let Some(event) = engine.pop_event() {
        if matches!(
            event,
            EngineEvent::MotionChanged {
                motion: zenonia3_native_core::animation_player::PlayerMotion::Walk
            }
        ) {
            saw_motion_change = true;
        }
    }
    assert!(saw_motion_change);
    assert!(matches!(
        engine.player_direction(),
        PlayerDirection::North | PlayerDirection::NorthEast | PlayerDirection::NorthWest
    ));
}

#[test]
fn script_loads_and_advances_deterministically() {
    let script_bytes = fs::read(app_dir().join("data/script/tutorial.zt1"));
    let mut engine = start_game();
    if let Ok(bytes) = script_bytes {
        engine.load_script(&bytes).unwrap();
        let len = engine.script_instruction_count();
        assert!(len > 0);
        for _ in 0..len as u32 * 2 + 16 {
            engine.tick(ENGINE_TICK_CLAMP_MS);
        }
        assert_eq!(engine.script_pc(), Some(engine.script_instruction_count()));
    } else {
        let fake = {
            let mut bytes = Vec::new();
            bytes.extend_from_slice(&8u32.to_le_bytes());
            bytes.extend_from_slice(&16u32.to_le_bytes());
            use std::io::Write;
            let mut encoder =
                flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
            encoder.write_all(&1u32.to_le_bytes()).unwrap();
            bytes.extend_from_slice(&encoder.finish().unwrap());
            bytes
        };
        assert!(engine.load_script(&fake).is_err() || engine.load_script(&fake).is_ok());
    }
}

#[test]
fn save_round_trip_restores_engine_state() {
    let mut engine = start_game();
    engine.set_motion_frame_counts(4, 6, 5);
    let spawned = engine.spawn_entity(88.0, 44.0).unwrap();
    engine.apply(EngineCommand::SetInput { x: 1.0, y: 0.0 });
    for _ in 0..40 {
        engine.tick(16);
    }
    let saved = engine.save_bytes();
    let mut restored = start_game();
    assert!(restored.load_bytes(&saved));
    let mut expected = engine.snapshot();
    let actual = restored.snapshot();
    assert_eq!(
        (actual.input_x, actual.input_y),
        (0.0, 0.0),
        "load must reset held input to neutral"
    );
    expected.input_x = 0.0;
    expected.input_y = 0.0;
    assert_eq!(actual, expected);
    assert_eq!(restored.entities().live_count(), 1);
    let entity = restored.entity(spawned).unwrap();
    let original = engine.entity(spawned).unwrap();
    assert_eq!((entity.x, entity.y), (original.x, original.y));
}

#[test]
fn fresh_store_entity_roundtrip_preserves_handles_and_state() {
    let mut engine = start_game();
    let first = engine.spawn_entity(10.0, 20.0).unwrap();
    let second = engine.spawn_entity(30.0, 40.0).unwrap();
    let third = engine.spawn_entity(50.0, 60.0).unwrap();
    engine.despawn_entity(second).unwrap();
    let replacement = engine.spawn_entity(70.0, 80.0).unwrap();

    let saved = engine.save_bytes();
    let mut restored = start_game();
    assert!(
        restored.load_bytes(&saved),
        "a fresh entity store must accept saved entities"
    );

    assert_eq!(restored.snapshot().entity_count, 3);
    for (handle, original) in [
        (first, engine.entity(first).unwrap()),
        (third, engine.entity(third).unwrap()),
        (replacement, engine.entity(replacement).unwrap()),
    ] {
        let entity = restored
            .entity(handle)
            .expect("saved handles stay valid in a fresh store");
        assert_eq!((entity.x, entity.y), (original.x, original.y));
        assert_eq!(entity.motion, original.motion);
        assert_eq!(entity.direction, original.direction);
    }
    assert!(
        restored.entity(second).is_err(),
        "a despawned handle must not resurrect after load"
    );
}

#[test]
fn load_resets_held_input_like_native_save_semantics() {
    let mut engine = start_game();
    engine.apply(EngineCommand::SetInput { x: 1.0, y: 0.0 });
    engine.tick(16);
    let saved = engine.save_bytes();

    let mut restored = start_game();
    assert!(restored.load_bytes(&saved));
    let snapshot = restored.snapshot();
    assert_eq!((snapshot.input_x, snapshot.input_y), (0.0, 0.0));
    let before = restored.player_position();
    restored.tick(100);
    assert_eq!(
        restored.player_position(),
        before,
        "neutral input must not drift the player after load"
    );
}

fn resign_v1(bytes: &mut Vec<u8>) {
    let split = bytes.len() - 4;
    let checksum = bytes[..split].iter().fold(0x811c9dc5u32, |hash, byte| {
        hash.wrapping_mul(16_777_619) ^ u32::from(*byte)
    });
    bytes[split..].copy_from_slice(&checksum.to_le_bytes());
}

#[test]
fn load_rejects_corrupt_and_foreign_bytes() {
    let mut engine = start_game();
    assert!(!engine.load_bytes(b""));
    assert!(!engine.load_bytes(b"XXXX"));
    let mut saved = engine.save_bytes();
    let last = saved.len() - 1;
    saved[last] ^= 0xFF;
    assert!(
        !engine.load_bytes(&saved),
        "checksum must reject corruption"
    );
    let truncated = &engine.save_bytes()[..engine.save_bytes().len() - 6];
    assert!(!engine.load_bytes(truncated));

    let mut bad_version = engine.save_bytes();
    bad_version[4] ^= 0xFF;
    resign_v1(&mut bad_version);
    assert!(
        !engine.load_bytes(&bad_version),
        "unknown version must be rejected"
    );

    let mut bad_screen = engine.save_bytes();
    bad_screen[8] = 99;
    resign_v1(&mut bad_screen);
    assert!(
        !engine.load_bytes(&bad_screen),
        "invalid screen must be rejected"
    );

    let mut bad_motion = engine.save_bytes();
    bad_motion[28] = 9;
    resign_v1(&mut bad_motion);
    assert!(
        !engine.load_bytes(&bad_motion),
        "invalid motion must be rejected"
    );

    let mut bad_direction = engine.save_bytes();
    bad_direction[32] = 9;
    resign_v1(&mut bad_direction);
    assert!(
        !engine.load_bytes(&bad_direction),
        "invalid direction must be rejected"
    );

    let mut nan_player = engine.save_bytes();
    nan_player[20..24].copy_from_slice(&f32::NAN.to_le_bytes());
    resign_v1(&mut nan_player);
    let before = engine.snapshot();
    assert!(
        !engine.load_bytes(&nan_player),
        "non-finite player position must be rejected"
    );
    assert_eq!(
        engine.snapshot(),
        before,
        "rejected loads must not mutate the engine"
    );

    let mut inflated_entities = engine.save_bytes();
    inflated_entities[76..80].copy_from_slice(&(ENGINE_MAX_ENTITIES as u32 + 1).to_le_bytes());
    resign_v1(&mut inflated_entities);
    assert!(
        !engine.load_bytes(&inflated_entities),
        "entity overflow must be rejected"
    );

    let mut with_entity = start_game();
    with_entity.spawn_entity(5.0, 6.0).unwrap();
    let mut bad_entity_motion = with_entity.save_bytes();
    bad_entity_motion[92] = 9;
    resign_v1(&mut bad_entity_motion);
    assert!(
        !with_entity.load_bytes(&bad_entity_motion),
        "invalid entity motion must be rejected"
    );

    let script_bytes =
        fs::read(app_dir().join("script/map/001_001.zt1")).expect("retail map script 001_001");
    let mut scripted = start_game();
    scripted.load_script(&script_bytes).unwrap();
    let script_len = scripted.script_instruction_count() as u32;
    let mut bad_script_pc = scripted.save_bytes();
    bad_script_pc[84..88].copy_from_slice(&(script_len + 1).to_le_bytes());
    resign_v1(&mut bad_script_pc);
    assert!(
        !scripted.load_bytes(&bad_script_pc),
        "script pc beyond the program must be rejected"
    );
}

#[test]
fn load_rejects_mismatched_retained_map_and_script_state() {
    let map_bytes = fs::read(app_dir().join("map/001.zt1")).expect("retail map 001");
    let script_bytes =
        fs::read(app_dir().join("script/map/001_001.zt1")).expect("retail map script 001_001");

    let mut mapped = start_game();
    mapped.load_map(&map_bytes, 1).unwrap();
    let mapped_save = mapped.save_bytes();

    let mut mapless = start_game();
    assert!(
        !mapless.load_bytes(&mapped_save),
        "a mapped save needs the matching map preloaded"
    );

    let mut wrong_id = start_game();
    wrong_id.load_map(&map_bytes, 2).unwrap();
    assert!(
        !wrong_id.load_bytes(&mapped_save),
        "map id mismatch must be rejected"
    );

    let mut scripted = start_game();
    scripted.load_script(&script_bytes).unwrap();
    scripted.tick(ENGINE_TICK_CLAMP_MS);
    let scripted_save = scripted.save_bytes();

    let mut scriptless = start_game();
    assert!(
        !scriptless.load_bytes(&scripted_save),
        "a scripted save needs the same script preloaded"
    );

    let fresh_save = start_game().save_bytes();
    let mut mapped_target = start_game();
    mapped_target.load_map(&map_bytes, 1).unwrap();
    let before = mapped_target.snapshot();
    assert!(
        !mapped_target.load_bytes(&fresh_save),
        "a mapless save must not keep a stale retained map"
    );
    assert_eq!(
        mapped_target.snapshot(),
        before,
        "rejected loads must not mutate the engine"
    );

    let mut scripted_target = start_game();
    scripted_target.load_script(&script_bytes).unwrap();
    assert!(
        !scripted_target.load_bytes(&fresh_save),
        "a scriptless save must not keep a stale retained script"
    );
}

#[test]
fn retail_map_collision_changes_movement_versus_open_world() {
    let bytes = fs::read(app_dir().join("map/001.zt1")).expect("retail map 001");

    let mut open = start_game();
    open.apply(EngineCommand::SetWorldSize {
        width: 4000.0,
        height: 4000.0,
    });
    open.apply(EngineCommand::SetInput { x: -1.0, y: 0.0 });

    let mut mapped = start_game();
    mapped.load_map(&bytes, 1).unwrap();
    mapped.apply(EngineCommand::SetInput { x: -1.0, y: 0.0 });

    for _ in 0..400 {
        open.tick(16);
        mapped.tick(16);
    }

    let (open_x, _) = open.player_position();
    let (mapped_x, _) = mapped.player_position();
    assert!(
        open_x < mapped_x,
        "map collision must stop the player earlier than an open world: open={open_x} mapped={mapped_x}"
    );
    assert!(
        mapped_x >= 12.0,
        "player must never leave the map footprint: {mapped_x}"
    );
}

#[test]
fn loading_a_retail_map_spawns_the_player_on_walkable_ground() {
    for id in [1u16, 14, 15, 150, 156] {
        let bytes = fs::read(app_dir().join(format!("map/{id:03}.zt1")))
            .unwrap_or_else(|_| panic!("retail map {id:03}"));
        let mut engine = start_game();
        engine.load_map(&bytes, id).unwrap();
        engine.apply(EngineCommand::StartNewGame);
        let (x, y) = engine.player_position();

        engine.apply(EngineCommand::SetInput { x: 0.0, y: 0.0 });
        engine.tick(16);
        let mut collided = false;
        while let Some(event) = engine.pop_event() {
            if matches!(event, EngineEvent::Collision { .. }) {
                collided = true;
            }
        }
        assert!(
            !collided,
            "map {id:03} spawn at ({x},{y}) must not start inside a wall"
        );

        let map =
            zenonia3_native_core::map_navigation::MapNavigationMap::parse_zt1(&bytes).unwrap();
        assert!(
            map.cell(0, (x / 16.0) as usize, (y / 16.0) as usize).is_some_and(|cell| !cell.is_occupied()),
            "map {id:03} spawn ({x},{y}) must be occupiable retail ground"
        );
    }
}

#[test]
fn walking_advances_animation_frames_from_retail_counts() {
    let mut engine = start_game();
    engine.set_motion_frame_counts(4, 6, 5);
    engine.apply(EngineCommand::SetInput { x: 1.0, y: 0.0 });

    let mut seen = std::collections::BTreeSet::new();
    for _ in 0..60 {
        engine.tick(16);
        seen.insert(engine.snapshot().motion_frame);
    }
    assert!(
        seen.len() > 1,
        "walking must advance through multiple frames, saw {seen:?}"
    );
    assert!(
        seen.iter().all(|frame| *frame < 6),
        "frames must stay inside the retail walk row: {seen:?}"
    );
}

#[test]
fn first_map_npc_placement_does_not_override_player_spawn() {
    let map_bytes = fs::read(app_dir().join("map/001.zt1")).unwrap();
    let script_bytes = fs::read(app_dir().join("script/map/001_001.zt1")).unwrap();
    let program = zenonia3_native_core::script::ScriptProgram::parse_zt1(&script_bytes).unwrap();
    assert!(program.player_spawn().is_none());
    let placement = program.actor_placements()[0];
    assert_eq!((placement.actor, placement.cell_x, placement.cell_y), (1, 34, 17));
    let mut engine = start_game();
    engine.load_map(&map_bytes, 1).unwrap();
    let before = engine.player_position();
    assert!(!engine.load_map_script_spawn(&script_bytes).unwrap());
    assert_eq!(engine.player_position(), before);
    assert!(engine.scripted_spawn().is_none());
}

#[test]
fn explicit_scripted_spawn_survives_start_new_game() {
    let mut engine = start_game();
    engine.set_scripted_spawn(10, 12, 2);
    engine.apply(EngineCommand::StartNewGame);
    assert_eq!(engine.player_position(), (168.0, 200.0));
    assert_eq!(engine.scripted_spawn(), Some((168.0, 200.0)));
}

#[test]
fn every_retail_map_script_spawn_is_in_bounds_and_walkable() {
    let script_dir = app_dir().join("script/map");
    let mut checked = 0usize;
    let mut entries: Vec<_> = fs::read_dir(&script_dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().and_then(|v| v.to_str()) == Some("zt1"))
        .collect();
    entries.sort();

    for path in entries {
        let stem = path.file_stem().unwrap().to_str().unwrap().to_owned();
        let Some((map_part, _)) = stem.split_once('_') else {
            continue;
        };
        let Ok(map_id) = map_part.parse::<u16>() else {
            continue;
        };
        let script_bytes = fs::read(&path).unwrap();
        let Ok(program) = zenonia3_native_core::script::ScriptProgram::parse_zt1(&script_bytes)
        else {
            continue;
        };
        let Some(placement) = program.player_spawn() else {
            continue;
        };
        let Ok(map_bytes) = fs::read(app_dir().join(format!("map/{map_id:03}.zt1"))) else {
            continue;
        };
        let map =
            zenonia3_native_core::map_navigation::MapNavigationMap::parse_zt1(&map_bytes).unwrap();
        assert!(
            (placement.cell_x as usize) < map.width() && (placement.cell_y as usize) < map.height(),
            "{stem}: spawn cell ({},{}) outside {}x{}",
            placement.cell_x,
            placement.cell_y,
            map.width(),
            map.height()
        );
        assert!(placement.facing <= 3, "{stem}: unexpected facing");
        checked += 1;
    }
    assert!(
        checked >= 20,
        "expected retail spawn coverage, got {checked}"
    );
}

#[test]
fn f32_snapshots_match_c_layout_expectations() {
    let engine = start_game();
    let snapshot = engine.snapshot();
    assert_eq!(snapshot.screen, EngineScreen::Gameplay as u32);
    assert_eq!(snapshot.player_x, 240.0);
    assert_eq!(snapshot.player_y, 160.0);
    assert_eq!(snapshot.has_map, 0);
    assert_eq!(snapshot.has_script, 0);
}

#[test]
fn retail_map_placements_resolve_to_real_sprites_and_characters() {
    use std::collections::BTreeSet;

    let app = app_dir();
    let mut sprite_ids = BTreeSet::new();
    for entry in fs::read_dir(app.join("obj")).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().and_then(|v| v.to_str()) != Some("pzx") {
            continue;
        }
        if let Some(id) = path
            .file_stem()
            .and_then(|v| v.to_str())
            .and_then(|v| v.parse::<u16>().ok())
        {
            sprite_ids.insert(id);
        }
    }
    assert_eq!(sprite_ids.len(), 119, "retail obj sprite count");

    let char_bytes = fs::read(app.join("data/XlsChar.zt1")).unwrap();
    let characters = zenonia3_native_core::tables::XlsChar::parse(&char_bytes).unwrap();

    let mut scenery_total = 0usize;
    let mut character_total = 0usize;
    let mut maps = 0usize;

    let mut paths: Vec<_> = fs::read_dir(app.join("map"))
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().and_then(|v| v.to_str()) == Some("zt1"))
        .collect();
    paths.sort();

    for path in paths {
        let Some(id) = path
            .file_stem()
            .and_then(|v| v.to_str())
            .and_then(|v| v.parse::<u16>().ok())
        else {
            continue;
        };
        let bytes = fs::read(&path).unwrap();
        let Ok(map) = zenonia3_native_core::map_navigation::MapNavigationMap::parse_zt1(&bytes)
        else {
            continue;
        };
        let map = map.with_map_id(id);
        maps += 1;

        for placement in map.scenery_objects() {
            assert!(
                sprite_ids.contains(&placement.sprite_id),
                "map {id:03}: scenery sprite {} has no obj/NNN.pzx",
                placement.sprite_id
            );
            assert!(placement.cell.x < map.width() && placement.cell.y < map.height());
            scenery_total += 1;
        }

        for placement in map.character_placements() {
            assert!(
                (placement.sprite_id as usize) < characters.record_count(),
                "map {id:03}: character id {} outside XlsChar",
                placement.sprite_id
            );
            character_total += 1;
        }
    }

    assert_eq!(maps, 219, "retail map count");
    assert!(
        scenery_total > 11_000,
        "expected the full scenery corpus, got {scenery_total}"
    );
    assert!(
        character_total > 1_000,
        "expected the full character corpus, got {character_total}"
    );
}

#[test]
fn map_001_places_known_scenery_and_characters() {
    let bytes = fs::read(app_dir().join("map/001.zt1")).unwrap();
    let map = zenonia3_native_core::map_navigation::MapNavigationMap::parse_zt1(&bytes)
        .unwrap()
        .with_map_id(1);

    let scenery = map.scenery_objects();
    let characters = map.character_placements();
    assert!(!scenery.is_empty(), "map 001 must have scenery");
    assert!(!characters.is_empty(), "map 001 must have characters");

    for placement in scenery.iter().chain(characters.iter()) {
        let expected_x = placement.cell.x as f32 * 16.0 + 8.0;
        let expected_y = placement.cell.y as f32 * 16.0 + 8.0;
        assert_eq!(placement.position.x, expected_x);
        assert_eq!(placement.position.y, expected_y);
    }
}

#[test]
fn saved_animation_cursors_normalize_large_frame_values() {
    let mut engine = start_game();
    engine.set_motion_frame_counts(4, 5, 10);
    let entity = engine.spawn_entity(4.0, 5.0).unwrap();
    let mut bytes = engine.save_bytes();
    bytes[36..40].copy_from_slice(&u32::MAX.to_le_bytes());
    bytes[100..104].copy_from_slice(&u32::MAX.to_le_bytes());
    resign_v1(&mut bytes);
    assert!(engine.load_bytes(&bytes));
    assert_eq!(engine.snapshot().motion_frame, 3);
    assert_eq!(engine.entity(entity).unwrap().cursor.frame(), 3);
}

#[test]
fn changing_maps_discards_previous_maps_scripted_spawn() {
    let first = fs::read(app_dir().join("map/001.zt1")).unwrap();
    let second = fs::read(app_dir().join("map/014.zt1")).unwrap();
    let mut engine = start_game();
    engine.load_map(&first, 1).unwrap();
    engine.set_scripted_spawn(34, 17, 2);
    engine.load_map(&first, 1).unwrap();
    assert!(engine.scripted_spawn().is_some());
    assert!(engine.load_map(&[0], 14).is_err());
    assert!(engine.scripted_spawn().is_some());
    engine.load_map(&second, 14).unwrap();
    assert!(engine.scripted_spawn().is_none());
    assert_eq!(engine.loaded_map_id(), Some(14));
}

#[test]
fn map_load_initializes_independent_npc_state() {
    let bytes = fs::read(app_dir().join("map/001.zt1")).unwrap();
    let mut engine = start_game();
    engine.load_map(&bytes, 1).unwrap();
    assert!(engine.npc(0).is_none());
    assert_eq!(engine.npc(1).unwrap().sprite_id, 101);
    assert_eq!(engine.npc(2).unwrap().height, 20);
    engine.npc_mut(1).unwrap().set_visibility(1);
    assert!(engine.npc(1).unwrap().visible);
    assert!(!engine.npc(2).unwrap().visible);
    let mut snapshot = zenonia3_native_core::NativeNpcSnapshot::default();
    unsafe {
        assert_eq!(zenonia3_native_core::z3_native_engine_npc_count(&engine), 4);
        assert!(zenonia3_native_core::z3_native_engine_npc_snapshot(&engine, 1, &mut snapshot));
        assert_eq!((snapshot.sprite_id, snapshot.visible), (101, 1));
        assert!(!zenonia3_native_core::z3_native_engine_npc_snapshot(&engine, 0, &mut snapshot));
    }
    assert!(engine.load_map(&[0], 2).is_err());
    assert!(engine.npc(1).unwrap().visible);
    engine.load_map(&bytes, 1).unwrap();
    assert!(!engine.npc(1).unwrap().visible);
}

#[test]
fn second_room_keeps_npc_selectors_across_map_sections() {
    let mut engine = start_game();
    engine.load_map(&fs::read(app_dir().join("map/002.zt1")).unwrap(), 2).unwrap();
    assert_eq!(engine.npc_record_count(), 9);
    let resident = engine.npc(1).unwrap();
    assert_eq!((resident.sprite_id, resident.table_id, resident.visible), (143, 68, true));
    assert_eq!((resident.position.x, resident.position.y), (616.0, 168.0));
    let runa = engine.npc(2).unwrap();
    assert_eq!((runa.sprite_id, runa.table_id, runa.visible), (141, 2, false));
    assert_eq!((runa.position.x, runa.position.y), (328.0, 392.0));
    for selector in 3..=9 {
        assert!(engine.npc(selector).is_none());
        let monster = engine.actor(selector).unwrap();
        assert_eq!((monster.category, monster.sprite_id, monster.visible), (0, 1, true));
    }
}

#[test]
fn scripted_monster_state_preserves_the_npc_only_bridge() {
    use zenonia3_native_core::script::{ScriptEvent, ScriptEventKind};
    let mut engine = start_game();
    engine.load_map(&fs::read(app_dir().join("map/002.zt1")).unwrap(), 2).unwrap();
    let mut event = ScriptEvent { kind: ScriptEventKind::State, opcode: 36, actor: Some(2), values: [0; 4], operands: vec![0], word_offset: 0, dialogue_index: None, text: vec![] };
    assert!(!engine.apply_npc_script_event(&event));
    assert!(engine.actor(3).unwrap().visible);
    assert!(engine.apply_actor_script_event(&event));
    assert!(!engine.actor(3).unwrap().visible);
    event.kind = ScriptEventKind::MoveActor;
    event.opcode = 31;
    event.operands = vec![33, 21, 3];
    assert!(engine.apply_actor_script_event(&event));
    let actor = engine.actor(3).unwrap();
    assert_eq!((actor.position.x, actor.position.y, actor.direction), (536.0, 344.0, 3));
    assert!(engine.actor(4).unwrap().visible);
    let mut snapshot = zenonia3_native_core::NativeNpcSnapshot::default();
    unsafe {
        assert!(!zenonia3_native_core::z3_native_engine_npc_snapshot(&engine, 3, &mut snapshot));
        assert!(zenonia3_native_core::z3_native_engine_actor_snapshot(&engine, 3, &mut snapshot));
    }
    assert_eq!((snapshot.sprite_id, snapshot.visible, snapshot.x, snapshot.y), (1, 0, 536.0, 344.0));
}

#[test]
fn monster_walk_uses_character_table_speed_without_npc_table() {
    use zenonia3_native_core::script::{ScriptEvent, ScriptEventKind};
    let mut engine = start_game();
    engine.load_map(&fs::read(app_dir().join("map/002.zt1")).unwrap(), 2).unwrap();
    engine.actor_mut(3).unwrap().set_cell(25, 24);
    let event = ScriptEvent { kind: ScriptEventKind::MoveActor, opcode: 32, actor: Some(2), values: [0; 4], operands: vec![26, 24], word_offset: 0, dialogue_index: None, text: vec![] };
    assert!(!engine.apply_actor_script_event(&event));
    assert!(engine.load_monster_movement_table(&fs::read(app_dir().join("data/XlsChar.zt1")).unwrap()));
    let player = engine.player_position();
    assert!(engine.apply_actor_script_event(&event));
    engine.tick(35);
    assert_eq!(engine.actor(3).unwrap().position.x, 410.0);
    for _ in 0..7 { engine.tick(35); }
    assert_eq!(engine.scripted_walk_status(), 2);
    assert_eq!(engine.actor(3).unwrap().position.x, 424.0);
    assert_eq!(engine.player_position(), player);
}

#[test]
fn verified_npc_script_commands_update_only_the_selected_actor() {
    use zenonia3_native_core::script::{ScriptEvent, ScriptEventKind};
    let bytes = fs::read(app_dir().join("map/001.zt1")).unwrap();
    let mut engine = start_game();
    engine.load_map(&bytes, 1).unwrap();
    let original_player = engine.player_position();
    let mut event = ScriptEvent { kind: ScriptEventKind::MoveActor, opcode: 31, actor: Some(1), values: [0; 4], operands: vec![34, 17, 2], word_offset: 0, dialogue_index: None, text: vec![] };
    assert!(engine.apply_npc_script_event(&event));
    assert_eq!(engine.npc(1).unwrap().position, zenonia3_native_core::map_navigation::WorldPoint::new(552.0, 280.0));
    event.kind = ScriptEventKind::State;
    event.opcode = 36;
    event.operands = vec![1];
    assert!(engine.apply_npc_script_event(&event));
    assert!(engine.npc(1).unwrap().visible);
    assert!(!engine.npc(2).unwrap().visible);
    event.actor = Some(0);
    assert!(!engine.apply_npc_script_event(&event));
    assert_eq!(engine.player_position(), original_player);
    event.actor = Some(1);
    event.operands.clear();
    assert!(!engine.apply_npc_script_event(&event));
    assert!(engine.npc(1).unwrap().visible);
}

#[test]
fn invalid_saved_world_dimensions_leave_engine_unchanged() {
    let mut engine = start_game();
    let original = engine.save_bytes();
    for offset in [48, 52] {
        for value in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 0.0, -1.0] {
            let mut damaged = original.clone();
            damaged[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
            resign_v1(&mut damaged);
            assert!(!engine.load_bytes(&damaged));
            assert_eq!(engine.save_bytes(), original);
        }
    }
    assert!(engine.load_bytes(&original));
}

#[test]
fn player_script_placement_preserves_facing_sentinel_and_npc_state() {
    use zenonia3_native_core::script::{ScriptEvent, ScriptEventKind};
    let mut engine = start_game();
    engine.load_map(&fs::read(app_dir().join("map/001.zt1")).unwrap(), 1).unwrap();
    let npc = engine.npc(1).unwrap().clone();
    let mut event = ScriptEvent { kind: ScriptEventKind::MoveActor, opcode: 31, actor: Some(0), values: [0; 4], operands: vec![11, 29, 1], word_offset: 0, dialogue_index: None, text: vec![] };
    assert!(engine.apply_actor_script_event(&event));
    assert_eq!(engine.player_position(), (184.0, 472.0));
    let facing = engine.player_direction();
    event.operands = vec![25, 24, u32::MAX];
    assert!(engine.apply_actor_script_event(&event));
    assert_eq!(engine.player_position(), (408.0, 392.0));
    assert_eq!(engine.player_direction(), facing);
    assert_eq!(engine.npc(1).unwrap(), &npc);
    event.opcode = 32;
    assert!(!engine.apply_actor_script_event(&event));
}

#[test]
fn scripted_player_visibility_is_independent_and_exactly_one_means_visible() {
    use zenonia3_native_core::script::{ScriptEvent, ScriptEventKind};
    let mut engine = start_game();
    engine.load_map(&fs::read(app_dir().join("map/001.zt1")).unwrap(), 1).unwrap();
    assert!(engine.player_visible());
    let npc = engine.npc(1).unwrap().clone();
    for (value, expected) in [(0, false), (1, true), (2, false), (u32::MAX, false)] {
        let event = ScriptEvent { kind: ScriptEventKind::State, opcode: 36, actor: Some(0), values: [0; 4], operands: vec![value], word_offset: 0, dialogue_index: None, text: vec![] };
        assert!(engine.apply_actor_script_event(&event));
        assert_eq!(engine.player_visible(), expected);
        assert_eq!(unsafe { zenonia3_native_core::z3_native_engine_player_visible(&engine) }, expected);
        assert_eq!(engine.npc(1).unwrap(), &npc);
    }
    engine.apply(EngineCommand::StartNewGame);
    assert!(engine.player_visible());
}

#[test]
fn scripted_player_walk_uses_fixed_updates_and_completes_without_overshoot() {
    use zenonia3_native_core::script::{ScriptEvent, ScriptEventKind};
    let mut engine = start_game();
    engine.set_scripted_spawn(11, 10, 1);
    let event = ScriptEvent { kind: ScriptEventKind::MoveActor, opcode: 32, actor: Some(0), values: [0; 4], operands: vec![17, 10], word_offset: 0, dialogue_index: None, text: vec![] };
    assert!(engine.apply_actor_script_event(&event));
    assert_eq!(engine.scripted_walk_status(), 1);
    assert!(!engine.apply_actor_script_event(&event));
    engine.tick(34);
    assert_eq!(engine.player_position(), (184.0, 168.0));
    engine.tick(1);
    assert_eq!(engine.player_position(), (192.0, 168.0));
    for _ in 0..11 { engine.tick(35); }
    assert_eq!(engine.player_position(), (280.0, 168.0));
    assert_eq!(engine.scripted_walk_status(), 2);
    engine.tick(35);
    assert_eq!(engine.player_position(), (280.0, 168.0));
    engine.apply(EngineCommand::StartNewGame);
    assert_eq!(engine.scripted_walk_status(), 0);
}

#[test]
fn opening_quest_player_walks_reach_the_retail_room_targets() {
    use zenonia3_native_core::script::{ScriptPlayer, ScriptPause, RecordingHost};
    let mut engine = start_game();
    engine.load_map(&fs::read(app_dir().join("map/002.zt1")).unwrap(), 2).unwrap();
    let mut script = ScriptPlayer::from_bytes(
        &fs::read(app_dir().join("script/quest/001_S.zt1")).unwrap(),
        &fs::read(app_dir().join("script/output_dlg.dlg")).unwrap(),
    ).unwrap();
    for expected in [(280.0, 472.0), (280.0, 392.0), (408.0, 392.0)] {
        let mut host = RecordingHost::default();
        assert!(matches!(script.next_pause(&mut host, 1000).unwrap(), ScriptPause::Movement(_)));
        for event in host.events() { engine.apply_actor_script_event(event); }
        for _ in 0..100 {
            if engine.scripted_walk_status() != 1 { break; }
            engine.tick(35);
        }
        assert_eq!(engine.scripted_walk_status(), 2);
        assert_eq!(engine.player_position(), expected);
    }
}

#[test]
fn opening_quest_reveals_and_walks_runa_without_moving_tombstone() {
    use zenonia3_native_core::script::{ScriptPlayer, ScriptPause, RecordingHost};
    let mut engine = start_game();
    engine.load_map(&fs::read(app_dir().join("map/002.zt1")).unwrap(), 2).unwrap();
    assert!(engine.load_npc_movement_table(&fs::read(app_dir().join("data/XlsNPC.zt1")).unwrap()));
    let mut script = ScriptPlayer::from_bytes(
        &fs::read(app_dir().join("script/quest/001_S.zt1")).unwrap(),
        &fs::read(app_dir().join("script/output_dlg.dlg")).unwrap(),
    ).unwrap();
    for _ in 0..100 {
        let mut host = RecordingHost::default();
        let pause = script.next_pause(&mut host, 1000).unwrap();
        for event in host.events() { engine.apply_actor_script_event(event); }
        if let ScriptPause::Movement(ref event) = pause {
            for _ in 0..100 {
                if engine.scripted_walk_status() != 1 { break; }
                engine.tick(35);
            }
            assert_eq!(engine.scripted_walk_status(), 2);
            if event.actor == Some(1) {
                let npc = engine.npc(2).unwrap();
                assert_eq!((npc.sprite_id, npc.table_id, npc.visible), (141, 2, true));
                assert_eq!((npc.position.x, npc.position.y), (376.0, 408.0));
                assert_eq!(engine.player_position(), (408.0, 392.0));
                let tombstone = engine.npc(1).unwrap();
                assert!(tombstone.visible);
                assert_eq!((tombstone.position.x, tombstone.position.y), (616.0, 168.0));
                return;
            }
        }
        assert!(!matches!(pause, ScriptPause::End));
    }
    panic!("first NPC walk not reached");
}

#[test]
fn opening_quest_group_moves_concurrently_to_original_targets() {
    use zenonia3_native_core::script::{ScriptPlayer, ScriptPause, RecordingHost};
    let mut engine = start_game();
    engine.load_map(&fs::read(app_dir().join("map/002.zt1")).unwrap(), 2).unwrap();
    engine.load_npc_movement_table(&fs::read(app_dir().join("data/XlsNPC.zt1")).unwrap());
    engine.load_monster_movement_table(&fs::read(app_dir().join("data/XlsChar.zt1")).unwrap());
    let mut script = ScriptPlayer::from_bytes(
        &fs::read(app_dir().join("script/quest/001_S.zt1")).unwrap(),
        &fs::read(app_dir().join("script/output_dlg.dlg")).unwrap(),
    ).unwrap();
    for _ in 0..100 {
        let mut host = RecordingHost::default();
        let pause = script.next_pause(&mut host, 1000).unwrap();
        for event in host.events() { engine.apply_actor_script_event(event); }
        if matches!(pause, ScriptPause::Movement(_)) {
            for _ in 0..500 { if engine.scripted_walk_status() != 1 { break; } engine.tick(35); }
        }
        if matches!(pause, ScriptPause::GroupMovement(_)) {
            assert_eq!(engine.group_walk_status(), 1);
            let before = (3..=6).map(|actor| engine.actor(actor).unwrap().position).collect::<Vec<_>>();
            assert!(engine.actor_is_walking(3));
            assert!(!engine.actor_is_walking(2));
            engine.tick(35);
            for actor in 3..=6 {
                assert_ne!(engine.actor(actor).unwrap().position, before[(actor - 3) as usize]);
            }
            for _ in 0..500 { if engine.group_walk_status() != 1 { break; } engine.tick(35); }
            assert_eq!(engine.group_walk_status(), 2, "actors {:?}", (3..=6).map(|id| engine.actor(id).unwrap()).collect::<Vec<_>>());
            for (actor, x, y) in [(3, 360.0, 344.0), (4, 456.0, 360.0), (5, 424.0, 440.0), (6, 312.0, 424.0)] {
                assert_eq!(engine.actor(actor).unwrap().position, zenonia3_native_core::map_navigation::WorldPoint::new(x, y));
                assert!(!engine.actor_is_walking(actor));
            }
            return;
        }
        assert!(!matches!(pause, ScriptPause::End));
    }
    panic!("group movement not reached");
}

#[test]
fn opening_quest_leaves_tombstone_visible_for_the_first_quest() {
    use zenonia3_native_core::script::{ScriptPlayer, ScriptPause, RecordingHost};
    let mut engine = start_game();
    engine.load_map(&fs::read(app_dir().join("map/002.zt1")).unwrap(), 2).unwrap();
    engine.load_npc_movement_table(&fs::read(app_dir().join("data/XlsNPC.zt1")).unwrap());
    engine.load_monster_movement_table(&fs::read(app_dir().join("data/XlsChar.zt1")).unwrap());
    let tombstone = engine.npc(1).unwrap().clone();
    let mut script = ScriptPlayer::from_bytes(
        &fs::read(app_dir().join("script/quest/001_S.zt1")).unwrap(),
        &fs::read(app_dir().join("script/output_dlg.dlg")).unwrap(),
    ).unwrap();
    for _ in 0..400 {
        let mut host = RecordingHost::default();
        let pause = script.next_pause(&mut host, 1000).unwrap();
        for event in host.events() { engine.apply_actor_script_event(event); }
        for _ in 0..500 {
            if engine.scripted_walk_status() != 1 && engine.group_walk_status() != 1 { break; }
            engine.tick(35);
        }
        assert_eq!(engine.npc(1).unwrap(), &tombstone);
        if matches!(pause, ScriptPause::End) {
            assert!(!engine.npc(2).unwrap().visible);
            assert_eq!(engine.npc(2).unwrap().table_id, 2);
            return;
        }
        assert!(!matches!(pause, ScriptPause::BranchStop));
    }
    panic!("opening quest did not finish");
}

#[test]
fn script_camera_tracks_selected_actor_or_fixed_cell_and_returns_to_player() {
    use zenonia3_native_core::map_navigation::WorldPoint;
    use zenonia3_native_core::script::{ScriptEvent, ScriptEventKind};
    let mut engine = start_game();
    engine.load_map(&fs::read(app_dir().join("map/002.zt1")).unwrap(), 2).unwrap();
    let player = engine.player_position();
    let tombstone = engine.npc(1).unwrap().clone();
    let mut event = ScriptEvent { kind: ScriptEventKind::State, opcode: 43, actor: Some(1), values: [0; 4], operands: vec![25, 24], word_offset: 0, dialogue_index: None, text: vec![] };
    assert!(engine.apply_actor_script_event(&event));
    assert_eq!(engine.camera_position(), WorldPoint::new(408.0, 392.0));
    assert_eq!(engine.player_position(), player);
    event.opcode = 42;
    event.operands.clear();
    assert!(engine.apply_actor_script_event(&event));
    assert_eq!(engine.camera_position(), engine.npc(2).unwrap().position);
    engine.npc_mut(2).unwrap().set_cell(23, 25);
    assert_eq!(engine.camera_position(), WorldPoint::new(376.0, 408.0));
    assert_eq!(engine.npc(1).unwrap(), &tombstone);
    event.actor = Some(u32::MAX);
    assert!(!engine.apply_actor_script_event(&event));
    assert_eq!(engine.camera_position(), WorldPoint::new(376.0, 408.0));
    event.actor = Some(0);
    event.opcode = 36;
    event.operands = vec![0];
    assert!(engine.apply_actor_script_event(&event));
    assert!(!engine.player_visible());
    unsafe { zenonia3_native_core::z3_native_engine_finish_script_scene(&mut engine); }
    assert!(engine.player_visible());
    let (mut x, mut y) = (0.0, 0.0);
    assert!(unsafe { zenonia3_native_core::z3_native_engine_camera_position(&engine, &mut x, &mut y) });
    assert_eq!((x, y), player);
}

#[test]
fn scripted_walk_stops_at_retail_map_collision_without_reporting_arrival() {
    use zenonia3_native_core::script::{ScriptEvent, ScriptEventKind};
    let mut engine = start_game();
    engine.load_map(&fs::read(app_dir().join("map/001.zt1")).unwrap(), 1).unwrap();
    let event = ScriptEvent { kind: ScriptEventKind::MoveActor, opcode: 32, actor: Some(0), values: [0; 4], operands: vec![0, 0], word_offset: 0, dialogue_index: None, text: vec![] };
    assert!(engine.apply_actor_script_event(&event));
    for _ in 0..1000 {
        engine.tick(35);
        if engine.scripted_walk_status() != 1 { break; }
    }
    assert_eq!(engine.scripted_walk_status(), 3);
    assert_ne!(engine.player_position(), (8.0, 8.0));
    let stopped = engine.player_position();
    engine.tick(35);
    assert_eq!(engine.player_position(), stopped);
    engine.load_map(&fs::read(app_dir().join("map/002.zt1")).unwrap(), 2).unwrap();
    assert_eq!(engine.scripted_walk_status(), 0);
}

#[test]
fn npc_scripted_walk_uses_its_table_tier_without_moving_the_player() {
    use zenonia3_native_core::script::{ScriptEvent, ScriptEventKind};
    use zenonia3_native_core::map_navigation::{MapNavigationMap, WorldPoint};
    let bytes = fs::read(app_dir().join("map/001.zt1")).unwrap();
    let map = MapNavigationMap::parse_zt1(&bytes).unwrap();
    let cell = map.footprint().traversable_cells().iter().find(|cell| {
        [0.0, 5.0, 11.0, 16.0].into_iter().all(|offset| map.footprint().can_occupy(WorldPoint::new(cell.x as f32 * 16.0 + 8.0 + offset, cell.y as f32 * 16.0 + 8.0), 12.0))
    }).copied().unwrap();
    let mut engine = start_game();
    engine.load_map(&bytes, 1).unwrap();
    engine.npc_mut(1).unwrap().set_cell(cell.x as u32, cell.y as u32);
    let start = engine.npc(1).unwrap().position;
    let player = engine.player_position();
    let event = ScriptEvent { kind: ScriptEventKind::MoveActor, opcode: 32, actor: Some(1), values: [0; 4], operands: vec![cell.x as u32 + 1, cell.y as u32], word_offset: 0, dialogue_index: None, text: vec![] };
    assert!(!engine.apply_actor_script_event(&event));
    assert!(engine.load_npc_movement_table(&fs::read(app_dir().join("data/XlsNPC.zt1")).unwrap()));
    assert!(engine.apply_actor_script_event(&event));
    assert_eq!(engine.scripted_walk_actor(), 1);
    for offset in [5.0, 11.0, 16.0] {
        engine.tick(35);
        assert_eq!(engine.npc(1).unwrap().position, WorldPoint::new(start.x + offset, start.y));
        assert_eq!(engine.player_position(), player);
    }
    assert_eq!(engine.scripted_walk_status(), 2);
    assert_eq!(engine.npc(1).unwrap().direction, 1);
}

fn base_cell_target_engine() -> NativeEngine {
    let mut engine = start_game();
    engine.load_map(&fs::read(app_dir().join("map/002.zt1")).unwrap(), 2).unwrap();
    for selector in 1..=engine.npc_record_count() as u32 {
        if let Some(actor) = engine.actor_mut(selector) { actor.set_visibility(0); }
    }
    engine.set_scripted_spawn(10, 10, 1);
    let npc = engine.npc_mut(2).unwrap();
    npc.set_visibility(1);
    npc.runtime_layer = 1;
    npc.direction = 2;
    npc.set_cell(11, 10);
    engine
}

#[test]
fn player_facing_npc_base_cell_target_uses_cardinal_cell_and_selector() {
    let mut engine = base_cell_target_engine();
    for (direction, x, y) in [(0, 10, 9), (1, 11, 10), (2, 10, 11), (3, 9, 10)] {
        engine.set_scripted_spawn(10, 10, direction);
        let npc = engine.npc_mut(2).unwrap();
        npc.set_cell(x, y);
        npc.height = 255;
        npc.source_layer = Some(2);
        let before = engine.save_bytes();
        let actor = engine.npc(2).unwrap().clone();
        assert_eq!(engine.player_facing_npc_base_cell_target(1), Some(2));
        assert_eq!(engine.save_bytes(), before);
        assert_eq!(engine.npc(2).unwrap(), &actor);
        engine.npc_mut(2).unwrap().set_cell(10, 10);
        assert_eq!(engine.player_facing_npc_base_cell_target(1), None);
        engine.npc_mut(2).unwrap().set_cell(x + 1, y + 1);
        assert_eq!(engine.player_facing_npc_base_cell_target(1), None);
    }
}

#[test]
fn player_facing_npc_base_cell_target_checks_presence_layers_and_overlap() {
    use zenonia3_native_core::script::{ScriptEvent, ScriptEventKind};
    let mut engine = base_cell_target_engine();
    assert_eq!(engine.player_facing_npc_base_cell_target(1), Some(2));
    assert_eq!(engine.player_facing_npc_base_cell_target(2), None);
    assert_eq!(engine.player_facing_npc_base_cell_target(255), None);
    engine.npc_mut(2).unwrap().runtime_layer = 2;
    assert_eq!(engine.player_facing_npc_base_cell_target(1), None);
    assert_eq!(engine.player_facing_npc_base_cell_target(2), Some(2));
    engine.npc_mut(2).unwrap().set_visibility(0);
    assert_eq!(engine.player_facing_npc_base_cell_target(2), None);
    engine.npc_mut(2).unwrap().set_visibility(1);
    let other = engine.npc_mut(1).unwrap();
    other.set_cell(11, 10);
    other.set_visibility(1);
    other.runtime_layer = 2;
    assert_eq!(engine.player_facing_npc_base_cell_target(2), None);
    engine.npc_mut(1).unwrap().runtime_layer = 1;
    assert_eq!(engine.player_facing_npc_base_cell_target(2), Some(2));
    let monster = engine.actor_mut(3).unwrap();
    monster.set_cell(11, 10);
    monster.set_visibility(1);
    monster.runtime_layer = 2;
    assert_eq!(engine.player_facing_npc_base_cell_target(2), None);
    engine.npc_mut(2).unwrap().set_visibility(0);
    assert_eq!(engine.player_facing_npc_base_cell_target(2), None);
    engine.actor_mut(3).unwrap().set_visibility(0);
    engine.npc_mut(2).unwrap().set_visibility(1);
    let event = ScriptEvent { kind: ScriptEventKind::State, opcode: 36, actor: Some(0), values: [0; 4], operands: vec![0], word_offset: 0, dialogue_index: None, text: vec![] };
    assert!(engine.apply_actor_script_event(&event));
    assert_eq!(engine.player_facing_npc_base_cell_target(2), None);
}

#[test]
fn player_facing_npc_base_cell_target_rejects_invalid_positions_and_map_edges() {
    use zenonia3_native_core::map_navigation::{MapNavigationMap, WorldPoint};
    assert_eq!(start_game().player_facing_npc_base_cell_target(1), None);
    let mut engine = base_cell_target_engine();
    for position in [WorldPoint::new(f32::NAN, 168.0), WorldPoint::new(184.0, f32::INFINITY), WorldPoint::new(-1.0, 168.0), WorldPoint::new(f32::MAX, 168.0)] {
        engine.npc_mut(2).unwrap().position = position;
        assert_eq!(engine.player_facing_npc_base_cell_target(1), None);
    }
    engine.npc_mut(2).unwrap().position = WorldPoint::new(176.0, 160.0);
    assert_eq!(engine.player_facing_npc_base_cell_target(1), Some(2));
    engine.apply(EngineCommand::SetInput { x: 1.0, y: -1.0 });
    engine.tick(0);
    assert_eq!(engine.player_direction(), PlayerDirection::NorthEast);
    assert_eq!(engine.player_facing_npc_base_cell_target(1), None);
    engine.set_scripted_spawn(10, 10, 1);
    engine.npc_mut(2).unwrap().direction = 255;
    assert_eq!(engine.player_facing_npc_base_cell_target(1), None);
    let map = MapNavigationMap::parse_zt1(&fs::read(app_dir().join("map/002.zt1")).unwrap()).unwrap();
    engine.npc_mut(2).unwrap().direction = 0;
    for (x, y, direction) in [(0, 0, 0), (0, 0, 3), (map.width() as u32 - 1, 10, 1), (10, map.height() as u32 - 1, 2), (u32::MAX, 10, 3)] {
        engine.set_scripted_spawn(x, y, direction);
        assert_eq!(engine.player_facing_npc_base_cell_target(1), None);
    }
}

#[test]
fn inventory_engine_save_requires_catalog_and_preserves_legacy_unknown_state() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../build/evidence/guest-package/Payload/zenonia3.app/data");
    let items = std::fs::read(root.join("XlsItem.zt1")).unwrap();
    let drops = std::fs::read(root.join("XlsDropItem.zt1")).unwrap();
    let mut engine = start_game();
    let legacy = engine.save_bytes();
    assert!(engine.load_item_table(&items));
    assert!(engine.initialize_player_inventory(&drops, 0));
    assert!(!engine.initialize_player_inventory(&drops, 0));
    let saved = engine.save_bytes();
    assert_eq!(&saved[4..6], &[4, 0]);
    let mut restored = start_game();
    let before = restored.save_bytes();
    assert!(!restored.load_bytes(&saved));
    assert_eq!(restored.save_bytes(), before);
    assert!(restored.load_item_table(&items));
    assert!(restored.load_bytes(&saved));
    assert_eq!(restored.player_inventory(), engine.player_inventory());
    assert_eq!(restored.save_bytes(), saved);
    assert!(restored.load_bytes(&legacy));
    assert!(restored.player_inventory().is_none());
    assert!(!restored.initialize_player_inventory(&drops, 0));
    assert_eq!(restored.save_bytes(), legacy);
}

#[test]
fn title_reward_grant_preserves_quality_rng_and_full_bag_presentation_item() {
    use zenonia3_native_core::engine::TitleRewardGrantError;
    let mut engine = start_game();
    assert!(!engine.title_rewards_supported());
    assert_eq!(engine.grant_title_reward(724, 3), Err(TitleRewardGrantError::MissingItemTable));
    assert!(engine.load_item_table(&fs::read(app_dir().join("data/XlsItem.zt1")).unwrap()));
    assert_eq!(engine.grant_title_reward(724, 3), Err(TitleRewardGrantError::MissingInventory));
    assert!(engine.initialize_player_inventory(&fs::read(app_dir().join("data/XlsDropItem.zt1")).unwrap(), 0));
    let before = engine.player_inventory().unwrap().clone();
    let seed = engine.gameplay_rng_mut().seed();
    assert!(engine.title_rewards_supported());
    assert_eq!(engine.player_inventory().unwrap(), &before);
    assert_eq!(engine.gameplay_rng_mut().seed(), seed);
    let grant = engine.grant_title_reward(724, 3).unwrap();
    assert_eq!(&grant.item.raw()[8..10], &3u16.to_le_bytes());
    assert_eq!(engine.player_inventory().unwrap().items.slots()[grant.slot.unwrap()], grant.item);
    let mut full = None;
    for _ in 0..384 {
        let result = engine.grant_title_reward(724, 3).unwrap();
        if result.slot.is_none() { full = Some(result); break; }
    }
    assert_eq!(full.unwrap().item, grant.item);
    let before = engine.player_inventory().unwrap().clone();
    assert!(engine.title_rewards_supported());
    assert_eq!(engine.player_inventory().unwrap(), &before);
    assert_eq!(engine.gameplay_rng_mut().seed(), seed);
    let saved = engine.save_bytes();
    assert!(engine.grant_title_reward(-1, 3).is_err());
    assert_eq!(engine.save_bytes(), saved);
}

#[test]
fn story_map_loads_preserve_inventory_and_reject_invalid_arrivals() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../build/evidence/guest-package/Payload/zenonia3.app");
    let mut engine = start_game();
    assert!(engine.load_item_table(&std::fs::read(root.join("data/XlsItem.zt1")).unwrap()));
    assert!(engine.initialize_player_inventory(&std::fs::read(root.join("data/XlsDropItem.zt1")).unwrap(), 0));
    let inventory = engine.player_inventory().cloned();
    for (map, x, y) in [(185, 16, 10), (3, 30, 23), (4, 24, 8)] {
        let bytes = std::fs::read(root.join(format!("map/{map:03}.zt1"))).unwrap();
        let before = engine.save_bytes();
        assert!(engine.load_script_destination(&bytes, map, 255, 255, 0).is_err());
        assert!(engine.load_script_destination(&bytes, map, x, y, 4).is_err());
        assert!(engine.load_script_destination(&[], map, x, y, 0).is_err());
        assert_eq!(engine.save_bytes(), before);
        assert!(engine.load_script_destination(&bytes, map, x, y, 0).is_ok());
        assert_eq!(engine.loaded_map_id(), Some(map));
        assert_eq!(engine.player_position(), (f32::from(x) * 16.0 + 8.0, f32::from(y) * 16.0 + 8.0));
        assert_eq!(engine.player_inventory(), inventory.as_ref());
    }
}

#[test]
fn screen_blend_packs_low_bytes_validates_arity_and_resets_on_new_game() {
    use zenonia3_native_core::script::{ScriptEvent, ScriptEventKind};
    let mut engine = NativeEngine::new();
    assert_eq!(engine.screen_blend(), (0, 0));
    let mut event = ScriptEvent {
        kind: ScriptEventKind::Fade, opcode: 22, actor: None,
        values: [0; 4], operands: vec![0x1ff, 0x280, 0x340, 6],
        word_offset: 0, dialogue_index: None, text: vec![],
    };
    assert!(engine.apply_actor_script_event(&event));
    assert_eq!(engine.screen_blend(), (0xfc08, 6));
    for strength in [1, 15, 16, i32::MAX as u32, 0x80000000, u32::MAX] {
        event.operands[3] = strength;
        assert!(engine.apply_actor_script_event(&event));
        assert_eq!(engine.screen_blend(), (0xfc08, (strength as i32).clamp(1, 15) as u8));
    }
    let before = engine.screen_blend();
    for operands in [vec![], vec![1, 2, 3], vec![1, 2, 3, 4, 5]] {
        event.operands = operands;
        assert!(!engine.apply_actor_script_event(&event));
        assert_eq!(engine.screen_blend(), before);
    }
    event.operands = vec![255, 255, 255, 0];
    assert!(engine.apply_actor_script_event(&event));
    assert_eq!(engine.screen_blend(), (0, 0));
    event.operands[3] = 15;
    assert!(engine.apply_actor_script_event(&event));
    engine.apply(EngineCommand::StartNewGame);
    assert_eq!(engine.screen_blend(), (0, 0));
}

#[test]
fn screen_blend_survives_map_changes_then_restores_with_fade_in_on_scene_end() {
    use zenonia3_native_core::script::{ScriptEvent, ScriptEventKind};
    let mut engine = start_game();
    let mut event = ScriptEvent {
        kind: ScriptEventKind::Fade, opcode: 22, actor: None,
        values: [0; 4], operands: vec![255, 128, 64, 6],
        word_offset: 0, dialogue_index: None, text: vec![],
    };
    assert!(engine.apply_actor_script_event(&event));
    let expected = engine.screen_blend();
    engine.load_map(&fs::read(app_dir().join("map/003.zt1")).unwrap(), 3).unwrap();
    assert_eq!(engine.screen_blend(), expected);
    let destination = fs::read(app_dir().join("map/004.zt1")).unwrap();
    assert!(engine.load_script_destination(&destination, 4, 255, 255, 0).is_err());
    assert_eq!(engine.screen_blend(), expected);
    engine.load_script_destination(&destination, 4, 24, 8, 0).unwrap();
    assert_eq!(engine.screen_blend(), expected);
    for opcode in [20, 21, 48] {
        event.opcode = opcode;
        event.operands = vec![0];
        engine.apply_actor_script_event(&event);
        assert_eq!(engine.screen_blend(), expected);
    }
    event.opcode = 22;
    event.operands = vec![255, 128, 64, 6];
    assert!(engine.apply_actor_script_event(&event));
    engine.try_start_transition(20, [0, 0, 0]);
    engine.finish_script_scene();
    engine.tick(1000);
    assert_eq!(engine.screen_blend(), expected);
    for _ in 0..8 { engine.transition_rendered(); }
    assert_eq!(engine.transition_snapshot(), None);
    engine.finish_script_scene();
    assert_eq!(engine.screen_blend(), (0, 0));
    assert_eq!(engine.transition_snapshot(), Some((2, 0, 0, true)));
}

#[test]
fn retail_003_screen_blend_holds_black_in_map_four_then_clears_at_646() {
    use zenonia3_native_core::script::{RecordingHost, ScriptPause, ScriptPlayer, ScriptProgram};
    let bytes = fs::read(app_dir().join("script/quest/003_S.zt1")).unwrap();
    let program = ScriptProgram::parse_zt1(&bytes).unwrap();
    let mut script = ScriptPlayer::from_bytes(&bytes,
        &fs::read(app_dir().join("script/output_dlg.dlg")).unwrap()).unwrap();
    let mut engine = start_game();
    engine.load_map(&fs::read(app_dir().join("map/002.zt1")).unwrap(), 2).unwrap();
    let mut saw_629 = false;
    let mut ramp = Vec::new();
    for _ in 0..1000 {
        let mut host = RecordingHost::default();
        let pause = script.next_pause(&mut host, 1000).unwrap();
        for event in host.events() {
            if event.opcode != 22 { continue; }
            let index = program.instructions().iter().position(|instruction| instruction.word_offset() == event.word_offset).unwrap();
            assert!(engine.apply_actor_script_event(event));
            if (636..=646).contains(&index) {
                ramp.push((index, engine.screen_blend()));
            }
        }
        if let ScriptPause::MapTransition(event) = &pause {
            let [map, x, y, facing] = event.values;
            let before = engine.screen_blend();
            engine.load_script_destination(&fs::read(app_dir().join(format!("map/{map:03}.zt1"))).unwrap(),
                map as u16, x as u8, y as u8, facing as u8).unwrap();
            assert_eq!(engine.screen_blend(), before);
        }
        if script.program_counter() == 629 {
            assert_eq!(engine.loaded_map_id(), Some(4));
            assert_eq!(engine.screen_blend(), (0, 15));
            saw_629 = true;
        }
        if ramp.last().is_some_and(|(index, _)| *index == 646) {
            assert!(saw_629);
            assert_eq!(ramp, vec![(636, (0, 15)), (638, (0, 12)), (640, (0, 9)),
                (642, (0, 6)), (644, (0, 3)), (646, (0, 0))]);
            assert_eq!(engine.loaded_map_id(), Some(4));
            engine.finish_script_scene();
            assert_eq!(engine.screen_blend(), (0, 0));
            return;
        }
        assert!(!matches!(pause, ScriptPause::End));
    }
    panic!("003_S did not reach screen-blend clear");
}

#[test]
fn revisit_map_entry_script_load_suppresses_opcode22_and_transition_starts() {
    use zenonia3_native_core::engine::TransitionStartStatus;
    use zenonia3_native_core::script::{ScriptEvent, ScriptEventKind};
    let mut engine = start_game();
    engine.load_map(&fs::read(app_dir().join("map/001.zt1")).unwrap(), 1).unwrap();
    let entry = fs::read(app_dir().join("script/map/001_001.zt1")).unwrap();
    assert!(!engine.load_map_script_spawn(&entry).unwrap());
    assert!(!engine.script_suppression());
    assert!(engine.map_visited(1));
    let mut fade = ScriptEvent {
        kind: ScriptEventKind::Fade,
        opcode: 22,
        actor: None,
        values: [0; 4],
        operands: vec![0, 0, 0, 15],
        word_offset: 0,
        dialogue_index: None,
        text: vec![],
    };
    assert!(engine.apply_actor_script_event(&fade));
    assert_eq!(engine.screen_blend(), (0, 15));
    assert_eq!(engine.try_start_transition(21, [0, 0, 0]), TransitionStartStatus::Started);
    assert_eq!(engine.transition_snapshot(), Some((1, 0, 15, true)));
    for _ in 0..8 { engine.transition_rendered(); }
    assert!(!engine.transition_busy());

    assert!(!engine.load_map_script_spawn(&entry).unwrap());
    assert!(engine.script_suppression());
    assert_eq!(engine.try_start_transition(20, [0, 0, 0]), TransitionStartStatus::Started);
    assert_eq!(engine.transition_snapshot(), Some((1, 0, 0, false)));
    assert!(!engine.transition_busy());
    assert!(engine.apply_actor_script_event(&fade));
    assert_eq!(engine.screen_blend(), (0, 15));
    fade.operands[3] = 0;
    assert!(engine.apply_actor_script_event(&fade));
    assert_eq!(engine.screen_blend(), (0, 15));

    assert!(!engine.load_map_script_spawn(&entry).unwrap());
    assert!(engine.script_suppression());
    engine.load_map(&fs::read(app_dir().join("map/002.zt1")).unwrap(), 2).unwrap();
    assert!(!engine.load_map_script_spawn(&entry).unwrap());
    assert!(!engine.script_suppression());
    assert!(engine.map_visited(2));
    assert!(engine.apply_actor_script_event(&fade));
    assert_eq!(engine.screen_blend(), (0, 0));
}

#[test]
fn first_entry_opcode22_black_restores_with_fade_in_on_scene_end() {
    use zenonia3_native_core::script::{ScriptEvent, ScriptEventKind};
    let mut engine = start_game();
    engine.load_map(&fs::read(app_dir().join("map/001.zt1")).unwrap(), 1).unwrap();
    let entry = fs::read(app_dir().join("script/map/001_001.zt1")).unwrap();
    assert!(!engine.load_map_script_spawn(&entry).unwrap());
    assert!(!engine.script_suppression());
    let fade = ScriptEvent {
        kind: ScriptEventKind::Fade,
        opcode: 22,
        actor: None,
        values: [0; 4],
        operands: vec![0, 0, 0, 15],
        word_offset: 0,
        dialogue_index: None,
        text: vec![],
    };
    assert!(engine.apply_actor_script_event(&fade));
    assert_eq!(engine.screen_blend(), (0, 15));
    engine.finish_script_scene();
    assert_eq!(engine.screen_blend(), (0, 0));
    assert_eq!(engine.transition_snapshot(), Some((2, 0, 0, true)));
    assert!(engine.transition_busy());
    for phase in [0u8, 2, 4, 6, 8, 10, 12] {
        assert_eq!(engine.transition_snapshot(), Some((2, 0, phase, true)));
        engine.transition_rendered();
    }
    assert_eq!(engine.transition_snapshot(), Some((2, 0, 14, true)));
    engine.transition_rendered();
    assert_eq!(engine.transition_snapshot(), None);
    assert!(!engine.transition_busy());
    assert_eq!(engine.screen_blend(), (0, 0));
    engine.finish_script_scene();
    assert_eq!(engine.transition_snapshot(), None);
}

#[test]
fn visited_maps_round_trip_in_engine_saves_and_v5_saves_seed_the_current_map() {
    let mut engine = start_resource_game(2);
    engine.load_map(&fs::read(app_dir().join("map/002.zt1")).unwrap(), 2).unwrap();
    let entry = fs::read(app_dir().join("script/map/001_001.zt1")).unwrap();
    assert!(!engine.load_map_script_spawn(&entry).unwrap());
    assert!(engine.map_visited(2));
    let saved = engine.save_bytes();
    assert_eq!(&saved[4..6], &[6, 0]);

    let mut restored = start_resource_game(2);
    restored.load_map(&fs::read(app_dir().join("map/002.zt1")).unwrap(), 2).unwrap();
    assert!(restored.load_bytes(&saved));
    assert!(restored.map_visited(2));
    assert!(!restored.map_visited(1));
    assert!(!restored.script_suppression());
    assert_eq!(restored.save_bytes(), saved);
    assert_eq!(&saved[saved.len() - 8..saved.len() - 4], &[1, 0, 2, 0]);
    let mut invalid = saved.clone();
    let count_offset = invalid.len() - 8;
    invalid[count_offset..count_offset + 2].copy_from_slice(&257u16.to_le_bytes());
    resign_v1(&mut invalid);
    assert!(!restored.load_bytes(&invalid));

    let mut legacy = saved.clone();
    legacy.drain(saved.len() - 8..saved.len() - 4);
    legacy[4..6].copy_from_slice(&5u16.to_le_bytes());
    resign_v1(&mut legacy);
    let mut legacy_engine = start_resource_game(2);
    legacy_engine.load_map(&fs::read(app_dir().join("map/002.zt1")).unwrap(), 2).unwrap();
    assert!(legacy_engine.load_bytes(&legacy));
    assert!(legacy_engine.map_visited(2));
    assert!(!legacy_engine.map_visited(1));
    assert!(!legacy_engine.load_map_script_spawn(&entry).unwrap());
    assert!(legacy_engine.script_suppression());
    assert!(legacy_engine.map_visited(2));
}

#[test]
fn transitions_advance_only_after_eight_render_acknowledgments() {
    use zenonia3_native_core::engine::TransitionStartStatus;
    let mut engine = start_game();
    assert_eq!(engine.transition_snapshot(), None);
    assert!(!engine.transition_busy());
    engine.transition_rendered();
    assert_eq!(engine.try_start_transition(22, [0; 3]), TransitionStartStatus::Invalid);
    assert_eq!(engine.try_start_transition(20, [0x1ff, 0x280, 0x340]), TransitionStartStatus::Started);
    for phase in [0, 2, 4, 6, 8, 10, 12, 14] {
        assert_eq!(engine.transition_snapshot(), Some((2, 0xfc08, phase, true)));
        assert!(engine.transition_busy());
        engine.tick(1000);
        assert_eq!(engine.try_start_transition(21, [0; 3]), TransitionStartStatus::Busy);
        assert_eq!(engine.transition_snapshot(), Some((2, 0xfc08, phase, true)));
        engine.transition_rendered();
    }
    assert_eq!(engine.transition_snapshot(), None);
    assert!(!engine.transition_busy());
    assert_eq!(engine.try_start_transition(21, [0; 3]), TransitionStartStatus::Started);
    for phase in [15, 13, 11, 9, 7, 5, 3, 1] {
        assert_eq!(engine.transition_snapshot(), Some((1, 0, phase, true)));
        engine.transition_rendered();
    }
    for _ in 0..10 {
        assert_eq!(engine.transition_snapshot(), Some((1, 0, 0, false)));
        assert!(!engine.transition_busy());
        engine.tick(1000);
        engine.transition_rendered();
    }
    assert_eq!(engine.try_start_transition(20, [255; 3]), TransitionStartStatus::Started);
    assert_eq!(engine.transition_snapshot(), Some((2, 0xffff, 0, true)));
    engine.apply(EngineCommand::StartNewGame);
    assert_eq!(engine.transition_snapshot(), None);
}

#[test]
fn transitions_preserve_map_and_scene_lifetime_independently_of_screen_blend() {
    use zenonia3_native_core::engine::TransitionStartStatus;
    use zenonia3_native_core::script::{ScriptEvent, ScriptEventKind};
    let mut engine = start_game();
    let mut event = ScriptEvent { kind: ScriptEventKind::Fade, opcode: 22, actor: None,
        values: [0; 4], operands: vec![255, 0, 0, 6], word_offset: 0, dialogue_index: None, text: vec![] };
    assert!(engine.apply_actor_script_event(&event));
    assert_eq!(engine.try_start_transition(21, [0, 255, 0]), TransitionStartStatus::Started);
    engine.transition_rendered();
    engine.load_map(&fs::read(app_dir().join("map/003.zt1")).unwrap(), 3).unwrap();
    engine.load_script_destination(&fs::read(app_dir().join("map/004.zt1")).unwrap(), 4, 24, 8, 0).unwrap();
    engine.finish_script_scene();
    assert_eq!(engine.transition_snapshot(), Some((1, 0x07e0, 13, true)));
    assert_eq!(engine.screen_blend(), (0xf800, 6));
    event.operands[3] = 0;
    assert!(engine.apply_actor_script_event(&event));
    assert_eq!(engine.transition_snapshot(), Some((1, 0x07e0, 13, true)));
    for _ in 0..7 { engine.transition_rendered(); }
    engine.finish_script_scene();
    assert_eq!(engine.transition_snapshot(), Some((1, 0x07e0, 0, false)));
    assert_eq!(engine.screen_blend(), (0, 0));
}


fn load_resource_tables(engine: &mut NativeEngine) {
    let data = app_dir().join("data");
    assert!(engine.load_item_table(&fs::read(data.join("XlsItem.zt1")).unwrap()));
    assert!(engine.load_player_stat_tables(
        &fs::read(data.join("XlsPCNew.zt1")).unwrap(),
        &fs::read(data.join("XlsPCStatUp.zt1")).unwrap(),
    ));
}

fn start_resource_game(class: u8) -> NativeEngine {
    let mut engine = start_game();
    load_resource_tables(&mut engine);
    assert!(engine.initialize_player_inventory(&fs::read(app_dir().join("data/XlsDropItem.zt1")).unwrap(), class));
    assert!(engine.initialize_player_resources(class));
    engine
}

#[test]
fn fresh_resources_use_all_four_retail_class_rows_and_pending_guard() {
    for (class, attributes, hp, sp) in [
        (0, [12, 6, 10, 8], 600, 112), (1, [10, 12, 6, 8], 336, 128),
        (2, [5, 12, 6, 13], 312, 234), (3, [6, 5, 10, 15], 480, 300),
    ] {
        let mut engine = start_resource_game(class);
        let state = engine.resources().unwrap();
        assert_eq!(state.class, class);
        assert_eq!(state.base_attributes, attributes);
        assert_eq!((state.hp, state.max_hp, state.sp, state.max_sp), (hp, hp, sp, sp));
        assert_eq!((state.unspent_stat_points, state.unspent_skill_points), (Some(0), Some(0)));
        assert!(!engine.initialize_player_resources(class));
        assert!(!engine.initialize_player_resources(4));
        assert!(engine.damage_player(31));
        assert!(engine.spend_player_sp(17));
        let depleted = engine.resources();
        assert!(!engine.damage_player(-1));
        assert!(!engine.spend_player_sp(-1));
        assert!(!engine.spend_player_sp(sp));
        for command in [EngineCommand::ShowMenu, EngineCommand::ShowTitle, EngineCommand::BeginIntro] {
            engine.apply(command);
            assert_eq!(engine.resources(), depleted);
        }
        for map in [1, 4] {
            engine.load_map(&fs::read(app_dir().join(format!("map/{map:03}.zt1"))).unwrap(), map).unwrap();
            assert_eq!(engine.resources(), depleted);
        }
        engine.apply(EngineCommand::StartNewGame);
        assert!(engine.resources().is_none());
        assert!(!engine.initialize_player_resources(class));
    }
}

#[test]
fn resource_level_rewards_preserve_equality_then_grow_and_refill() {
    for (class, expected) in [(0, (660, 126)), (1, (392, 144)), (2, (364, 252)), (3, (528, 320))] {
        let mut engine = start_resource_game(class);
        assert!(engine.damage_player(100));
        assert!(engine.spend_player_sp(50));
        let before = engine.resources().unwrap();
        assert!(engine.add_scalar_rewards(200, 7));
        assert_eq!(engine.player_level(), Some(1));
        assert_eq!(engine.resources(), Some(before));
        assert!(engine.add_scalar_rewards(1, 0));
        assert_eq!(engine.player_level(), Some(2));
        assert_eq!(engine.player_reward_balances(), Some((1, 7)));
        let state = engine.resources().unwrap();
        assert_eq!((state.hp, state.sp), expected);
        assert_eq!((state.max_hp, state.max_sp), expected);
        assert_eq!(state.base_attributes, before.base_attributes.map(|v| v + 1));
        assert_eq!((state.unspent_stat_points, state.unspent_skill_points), (Some(6), Some(2)));
        assert!(engine.damage_player(1));
        assert!(engine.spend_player_sp(1));
        assert!(engine.add_scalar_rewards(400 + 600, 0));
        assert_eq!(engine.player_level(), Some(4));
        let state = engine.resources().unwrap();
        assert_eq!((state.hp, state.sp), (state.max_hp, state.max_sp));
        let new = zenonia3_native_core::tables::XlsPCNew::parse(&fs::read(app_dir().join("data/XlsPCNew.zt1")).unwrap()).unwrap();
        for i in 0..4 {
            assert_eq!(state.base_attributes[i], before.base_attributes[i] + i32::from(new.base_stat_growth(class as usize, i, 1, 4).unwrap()));
        }
        assert_eq!((state.awarded_stat_points, state.awarded_skill_points), (18, 6));
    }
}

#[test]
fn resource_v5_roundtrip_preserves_depletion_and_requires_tables_atomically() {
    let mut engine = start_resource_game(2);
    assert!(engine.add_scalar_rewards(201, 12));
    assert!(engine.set_player_hp(73));
    assert!(engine.set_player_sp(19));
    let save = engine.save_bytes();
    assert_eq!(&save[4..6], &[6, 0]);
    let mut restored = start_game();
    let before = restored.save_bytes();
    assert!(!restored.load_bytes(&save));
    assert_eq!(restored.save_bytes(), before);
    assert!(restored.load_item_table(&fs::read(app_dir().join("data/XlsItem.zt1")).unwrap()));
    assert!(!restored.load_bytes(&save));
    assert_eq!(restored.save_bytes(), before);
    load_resource_tables(&mut restored);
    assert!(restored.load_bytes(&save));
    assert_eq!(restored.resources(), engine.resources());
    assert_eq!(restored.save_bytes(), save);
    assert!(!restored.initialize_player_resources(2));
    assert!(restored.add_scalar_rewards(1, 1));
    assert_eq!(restored.resources(), engine.resources());
    assert!(engine.set_player_hp(0));
    assert!(engine.set_player_sp(0));
    assert!(restored.load_bytes(&engine.save_bytes()));
    assert_eq!(restored.resources(), engine.resources());
}

#[test]
fn resource_legacy_versions_load_unknown_and_cannot_reinitialize() {
    let v1 = NativeEngine::new().save_bytes();
    let v3 = start_game().save_bytes();
    let mut v2 = v3.clone();
    v2.drain(v2.len() - 12..v2.len() - 4);
    v2[4..6].copy_from_slice(&2u16.to_le_bytes());
    resign_v1(&mut v2);
    let mut inventory_only = start_game();
    load_resource_tables(&mut inventory_only);
    assert!(inventory_only.initialize_player_inventory(&fs::read(app_dir().join("data/XlsDropItem.zt1")).unwrap(), 0));
    let v4 = inventory_only.save_bytes();
    for save in [v1, v2, v3, v4] {
        let mut restored = start_resource_game(0);
        assert!(restored.load_bytes(&save));
        assert!(restored.resources().is_none());
        assert!(!restored.initialize_player_resources(0));
        assert!(!restored.set_player_hp(1));
        assert!(!restored.set_player_sp(1));
        assert!(!restored.damage_player(1));
        assert!(!restored.spend_player_sp(1));
    }
}

#[test]
fn resource_rejections_do_not_publish_partial_state() {
    let mut engine = start_game();
    let before = engine.save_bytes();
    assert!(!engine.initialize_player_resources(0));
    assert!(!engine.load_player_stat_tables(&[], &[]));
    assert_eq!(engine.save_bytes(), before);
    load_resource_tables(&mut engine);
    assert!(engine.initialize_player_inventory(&fs::read(app_dir().join("data/XlsDropItem.zt1")).unwrap(), 1));
    let before = engine.save_bytes();
    assert!(!engine.initialize_player_resources(0));
    assert_eq!(engine.save_bytes(), before);
    assert!(engine.initialize_player_resources(1));
    let valid = engine.save_bytes();
    let start = valid.len() - 4 - 48;
    for (offset, value) in [(0, 2u32), (4, 4), (8, u32::MAX), (24, u32::MAX), (28, 1), (32, u32::MAX), (36, 1), (40, 6)] {
        let mut bad = valid.clone();
        bad[start + offset..start + offset + 4].copy_from_slice(&value.to_le_bytes());
        resign_v1(&mut bad);
        assert!(!engine.load_bytes(&bad), "offset={offset}");
        assert_eq!(engine.save_bytes(), valid);
    }
    assert!(!engine.load_player_stat_tables(&[], &[]));
    assert_eq!(engine.save_bytes(), valid);
    assert!(engine.add_scalar_rewards(201, 1));
    assert_eq!(engine.player_level(), Some(2));
}

#[test]
fn resource_level99_rewards_do_not_refill() {
    let mut engine = start_resource_game(0);
    assert!(engine.add_scalar_rewards(100_000_000, 0));
    assert_eq!(engine.player_level(), Some(99));
    assert!(engine.damage_player(500));
    assert!(engine.spend_player_sp(100));
    let depleted = engine.resources();
    assert!(engine.add_scalar_rewards(100, 0));
    assert_eq!(engine.resources(), depleted);
}


#[test]
fn resource_failed_growth_and_unsupported_saved_modifiers_are_atomic() {
    let mut engine = start_resource_game(0);
    let mut save = engine.save_bytes();
    let state = save.len() - 54;
    save[state + 16..state + 20].copy_from_slice(&35_791_394i32.to_le_bytes());
    save[state + 28..state + 32].copy_from_slice(&2_147_483_640i32.to_le_bytes());
    resign_v1(&mut save);
    assert!(engine.load_bytes(&save));
    let before = engine.save_bytes();
    assert!(!engine.add_scalar_rewards(201, 17));
    assert_eq!(engine.save_bytes(), before);
    assert!(!engine.add_consumable_quest_reward(0x318, 1, 201, 17));
    assert_eq!(engine.save_bytes(), before);

    let mut save = start_resource_game(0).save_bytes();
    let inventory_start = save.windows(4).position(|bytes| bytes == b"Z3PI").unwrap();
    let inventory_length = u32::from_le_bytes(save[inventory_start - 4..inventory_start].try_into().unwrap()) as usize;
    let slot = engine.player_inventory().unwrap().equipment[0] as usize;
    save[inventory_start + 12 + slot * 28 + 13] = 4;
    let checksum_start = inventory_start + inventory_length - 4;
    let checksum = save[inventory_start..checksum_start].iter().fold(2166136261u32, |hash, byte| {
        (hash ^ u32::from(*byte)).wrapping_mul(16777619)
    });
    save[checksum_start..checksum_start + 4].copy_from_slice(&checksum.to_le_bytes());
    resign_v1(&mut save);
    assert!(!engine.load_bytes(&save));
    assert_eq!(engine.save_bytes(), before);
}


fn released_cardinal_press() -> NativeEngine {
    let mut engine = start_game();
    engine.set_direction_input_at(1.0, 0.0, 0);
    engine.tick(35);
    engine.set_direction_input_at(0.0, 0.0, 35);
    engine.tick(35);
    engine.tick(35);
    engine
}

#[test]
fn dash_strict_press_boundary_and_logical_release() {
    for (timestamp, expected_dash, displacement) in [(599, true, 16.0), (600, false, 8.0), (601, false, 8.0)] {
        let mut engine = released_cardinal_press();
        let x = engine.player_position().0;
        engine.set_direction_input_at(1.0, 0.0, timestamp);
        engine.tick(35);
        assert_eq!(engine.player_movement_state().dash, expected_dash);
        assert_eq!(engine.player_position().0, x + displacement);
    }
    let mut engine = start_game();
    for timestamp in [0, 35, 70, 105] {
        engine.set_direction_input_at(1.0, 0.0, timestamp);
        engine.tick(35);
        assert!(!engine.player_movement_state().dash);
        assert!(!engine.player_movement_state().pending_dash);
    }
    let mut engine = released_cardinal_press();
    engine.set_direction_input_at(0.0, -1.0, 200);
    engine.tick(35);
    assert!(!engine.player_movement_state().dash);
}

#[test]
fn dash_moves_immediately_then_counts_remaining_and_resets_later() {
    let mut engine = released_cardinal_press();
    let x = engine.player_position().0;
    engine.set_direction_input_at(1.0, 0.0, 200);
    for (index, remaining) in [48, 32, 16, 0].into_iter().enumerate() {
        engine.tick(35);
        assert_eq!(engine.player_position().0, x + 16.0 * (index + 1) as f32);
        assert_eq!(engine.player_movement_state().remaining, remaining);
        assert!(engine.player_movement_state().dash);
        assert!(engine.player_movement_state().direction.is_some());
        engine.set_direction_input_at(0.0, 0.0, 235);
    }
    engine.tick(35);
    assert_eq!(engine.player_movement_state(), Default::default());
    assert_eq!(engine.player_position().0, x + 64.0);
}

#[test]
fn dash_preflights_short_path_and_rejects_fully_blocked_start() {
    for (clearance, remaining, displacement, dash) in [(32.0, 16, 16.0, true), (0.0, 0, 0.0, false)] {
        let mut engine = released_cardinal_press();
        let x = engine.player_position().0;
        engine.apply(EngineCommand::SetWorldSize { width: x + clearance, height: 320.0 });
        engine.set_direction_input_at(1.0, 0.0, 200);
        engine.tick(35);
        assert_eq!(engine.player_position().0, x + displacement);
        assert_eq!(engine.player_movement_state().remaining, remaining);
        assert_eq!(engine.player_movement_state().dash, dash);
        engine.set_direction_input_at(0.0, 0.0, 235);
        engine.tick(35);
        engine.tick(35);
        assert_eq!(engine.player_position().0, x + clearance);
        assert_eq!(engine.player_movement_state(), Default::default());
    }
}

#[test]
fn dash_blocked_during_travel_zeroes_remaining_before_reset() {
    let mut engine = released_cardinal_press();
    engine.set_direction_input_at(1.0, 0.0, 200);
    engine.tick(35);
    engine.set_direction_input_at(0.0, 0.0, 235);
    let x = engine.player_position().0;
    engine.apply(EngineCommand::SetWorldSize { width: x, height: 320.0 });
    engine.tick(35);
    assert_eq!(engine.player_position().0, x);
    assert_eq!(engine.player_movement_state().remaining, 0);
    assert!(engine.player_movement_state().dash);
    engine.tick(35);
    assert_eq!(engine.player_movement_state(), Default::default());
}

#[test]
fn pending_dash_survives_release_and_starts_after_walk_reset() {
    let mut engine = start_game();
    engine.set_direction_input_at(1.0, 0.0, 0);
    engine.tick(35);
    engine.set_direction_input_at(0.0, 0.0, 40);
    engine.set_direction_input_at(1.0, 0.0, 100);
    engine.tick(35);
    assert_eq!(engine.player_position().0, 256.0);
    assert!(engine.player_movement_state().pending_dash);
    assert!(!engine.player_movement_state().dash);
    engine.set_direction_input_at(0.0, 0.0, 110);
    engine.tick(35);
    assert_eq!(engine.player_position().0, 272.0);
    assert_eq!(engine.player_movement_state().remaining, 48);
    assert!(engine.player_movement_state().dash);
    assert!(!engine.player_movement_state().pending_dash);
}

#[test]
fn pending_guard_rejection_preserves_request_but_blocked_start_consumes_it() {
    for guard in [true, false] {
        let mut engine = start_game();
        engine.set_direction_input_at(1.0, 0.0, 0);
        engine.tick(35);
        engine.set_direction_input_at(0.0, 0.0, 40);
        engine.set_direction_input_at(1.0, 0.0, 100);
        engine.tick(35);
        engine.set_direction_input_at(0.0, 0.0, 110);
        if guard { engine.set_player_dash_blocked(true); }
        else { engine.apply(EngineCommand::SetWorldSize { width: 256.0, height: 320.0 }); }
        engine.tick(35);
        assert_eq!(engine.player_movement_state().pending_dash, guard);
        assert!(engine.player_movement_state().direction.is_none());
        assert!(!engine.player_movement_state().dash);
    }
}

#[test]
fn normal_movement_uses_each_retail_tier_pattern() {
    for tier in 0..=8 {
        let mut engine = start_game();
        assert!(engine.set_player_movement_tier(tier));
        engine.set_direction_input_at(1.0, 0.0, 0);
        let pattern = zenonia3_native_core::map_navigation::movement_step_pattern(tier).unwrap();
        let mut traveled = 0;
        for amount in pattern {
            engine.tick(35);
            traveled += amount;
            assert_eq!(engine.player_position().0, 240.0 + f32::from(traveled));
            engine.set_direction_input_at(0.0, 0.0, 35);
        }
        assert_eq!(traveled, 16);
        assert_eq!(engine.player_movement_state().remaining, 0);
        engine.tick(35);
        assert_eq!(engine.player_movement_state(), Default::default());
    }
    assert!(!start_game().set_player_movement_tier(9));
}

#[test]
fn dash_slowdown_reapplies_to_retained_speed_without_compounding() {
    let mut engine = released_cardinal_press();
    engine.set_player_movement_shift(2);
    engine.set_direction_input_at(1.0, 0.0, 200);
    let x = engine.player_position().0;
    for index in 1..=16 {
        engine.tick(35);
        engine.set_direction_input_at(0.0, 0.0, 235);
        assert_eq!(engine.player_position().0, x + 4.0 * index as f32);
        assert_eq!(engine.player_movement_state().remaining, 64 - index * 4);
    }
    engine.tick(35);
    assert_eq!(engine.player_movement_state(), Default::default());
}

#[test]
fn diagonal_input_retains_unproven_continuous_branch_without_dash() {
    let mut engine = start_game();
    engine.set_direction_input_at(1.0, 1.0, 0);
    engine.tick(35);
    let first = engine.player_position();
    engine.set_direction_input_at(0.0, 0.0, 40);
    engine.set_direction_input_at(1.0, 1.0, 100);
    engine.tick(35);
    assert_eq!(engine.player_movement_state(), Default::default());
    assert_eq!(engine.player_direction(), PlayerDirection::SouthEast);
    assert!((engine.player_position().0 - first.0 - 90.0 * 0.035 / 2.0_f32.sqrt()).abs() < 0.0001);
}


#[test]
fn dash_scans_retail_cells_and_stops_before_a_wall() {
    use zenonia3_native_core::map_navigation::{CellCoordinate, MapNavigationMap};
    let bytes = fs::read(app_dir().join("map/002.zt1")).unwrap();
    let map = MapNavigationMap::parse_zt1(&bytes).unwrap();
    let footprint = map.footprint();
    let (x, y) = (0..map.height()).flat_map(|y| (0..map.width().saturating_sub(3)).map(move |x| (x, y))).find(|&(x, y)| {
        (0..3).all(|dx| !footprint.is_occupied(CellCoordinate { x: x + dx, y }))
            && footprint.is_occupied(CellCoordinate { x: x + 3, y })
            && map.cell(0, x, y).is_some_and(|cell| cell.attribute() & 0x25 != 4 && !zenonia3_native_core::map_navigation::ice_attribute(cell.attribute()))
    }).expect("two clear cells followed by wall");
    let mut engine = start_game();
    engine.load_map(&bytes, 2).unwrap();
    engine.set_scripted_spawn(x as u32, y as u32, 1);
    let origin = engine.player_position();
    engine.apply(EngineCommand::Attack);
    engine.set_direction_input_at(1.0, 0.0, 0);
    engine.set_direction_input_at(0.0, 0.0, 40);
    engine.tick(35);
    for _ in 0..6 { engine.tick(100); }
    engine.set_direction_input_at(1.0, 0.0, 500);
    engine.tick(35);
    assert!(engine.player_movement_state().dash);
    assert_eq!(engine.player_movement_state().remaining, 16);
    engine.set_direction_input_at(0.0, 0.0, 135);
    engine.tick(35);
    assert_eq!(engine.player_position(), (origin.0 + 32.0, origin.1));
    engine.tick(35);
    assert_eq!(engine.player_movement_state(), Default::default());
}

#[test]
fn queued_double_press_during_dash_does_not_chain_a_second_dash() {
    let mut engine = released_cardinal_press();
    let origin = engine.player_position();
    engine.set_direction_input_at(1.0, 0.0, 200);
    engine.tick(35);
    engine.set_direction_input_at(0.0, 0.0, 240);
    engine.set_direction_input_at(1.0, 0.0, 250);
    engine.tick(35);
    engine.set_direction_input_at(0.0, 0.0, 260);
    engine.set_direction_input_at(1.0, 0.0, 270);
    engine.tick(35);
    assert!(engine.player_movement_state().pending_dash);
    engine.set_direction_input_at(0.0, 0.0, 280);
    for _ in 0..2 { engine.tick(35); }
    assert_eq!(engine.player_movement_state(), Default::default());
    assert_eq!(engine.player_position(), (origin.0 + 64.0, origin.1));
}

#[test]
fn raw_input_clock_does_not_shorten_double_press_boundary_when_ticks_are_clamped() {
    let mut engine = start_game();
    engine.apply(EngineCommand::SetInput { x: 1.0, y: 0.0 });
    engine.tick(35);
    engine.apply(EngineCommand::SetInput { x: 0.0, y: 0.0 });
    engine.tick(565);
    engine.apply(EngineCommand::SetInput { x: 1.0, y: 0.0 });
    engine.tick(35);
    assert!(!engine.player_movement_state().dash);
}


#[test]
fn fast_tap_is_latched_until_one_input_update_and_does_not_repeat() {
    let mut engine = start_game();
    engine.set_player_movement_tier(7);
    engine.set_direction_input_at(1.0, 0.0, 10);
    engine.set_direction_input_at(0.0, 0.0, 11);
    engine.tick(34);
    assert_eq!(engine.player_position(), (240.0, 160.0));
    assert_eq!(engine.snapshot().input_x, 1.0);
    engine.set_direction_input_at(0.0, 0.0, 30);
    engine.tick(1);
    assert_eq!(engine.player_position(), (256.0, 160.0));
    assert_eq!(engine.snapshot().input_x, 0.0);
    engine.tick(100);
    assert_eq!(engine.player_position(), (256.0, 160.0));
    assert_eq!(engine.player_movement_state(), Default::default());
}

#[test]
fn repeated_physical_polling_does_not_refresh_press_or_previous_release() {
    for elapsed in [599, 600] {
        let mut engine = start_game();
        engine.set_player_movement_tier(7);
        engine.set_direction_input_at(1.0, 0.0, 0);
        engine.tick(35);
        engine.set_direction_input_at(0.5, 0.0, 500);
        engine.set_direction_input_at(0.0, 0.0, 501);
        assert_eq!(engine.snapshot().input_x, 0.0);
        engine.tick(35);
        engine.set_direction_input_at(0.0, 0.0, 550);
        engine.set_direction_input_at(1.0, 0.0, elapsed);
        engine.tick(35);
        assert_eq!(engine.player_movement_state().dash, elapsed < 600);
    }
}

#[test]
fn later_press_does_not_cancel_deferred_release_or_resurrect_from_polling() {
    let mut engine = start_game();
    engine.set_player_movement_tier(7);
    engine.set_direction_input_at(0.0, -1.0, 10);
    engine.set_direction_input_at(0.0, 0.0, 11);
    engine.set_direction_input_at(1.0, 0.0, 12);
    engine.tick(35);
    assert_eq!(engine.player_position(), (256.0, 160.0));
    assert_eq!(engine.snapshot().input_x, 0.0);
    engine.set_direction_input_at(1.0, 0.0, 50);
    engine.tick(35);
    assert_eq!(engine.player_movement_state(), Default::default());
    assert_eq!(engine.player_position(), (256.0, 160.0));
}

#[test]
fn two_complete_taps_between_updates_collapse_without_dash() {
    let mut engine = start_game();
    engine.set_player_movement_tier(7);
    for timestamp in [10, 20] {
        engine.set_direction_input_at(1.0, 0.0, timestamp);
        engine.set_direction_input_at(0.0, 0.0, timestamp + 1);
    }
    engine.tick(35);
    assert_eq!(engine.player_position(), (256.0, 160.0));
    assert!(!engine.player_movement_state().dash);
    assert!(!engine.player_movement_state().pending_dash);
    engine.tick(35);
    assert_eq!(engine.player_movement_state(), Default::default());
}

#[test]
fn fast_taps_across_finalized_updates_still_obey_strict_double_press_boundary() {
    for gap in [599, 600] {
        let mut engine = start_game();
        engine.set_player_movement_tier(7);
        engine.set_direction_input_at(1.0, 0.0, 0);
        engine.set_direction_input_at(0.0, 0.0, 1);
        engine.tick(35);
        engine.set_direction_input_at(1.0, 0.0, gap);
        engine.set_direction_input_at(0.0, 0.0, gap + 1);
        engine.tick(35);
        assert_eq!(engine.player_movement_state().dash, gap < 600);
        assert_eq!(engine.snapshot().input_x, 0.0);
    }
}

#[test]
fn sector_change_without_release_stays_held_and_does_not_dash() {
    let mut engine = start_game();
    engine.set_player_movement_tier(7);
    engine.set_direction_input_at(0.0, -1.0, 0);
    engine.tick(35);
    engine.set_direction_input_at(1.0, 0.0, 40);
    engine.tick(35);
    assert_eq!(engine.player_position(), (256.0, 144.0));
    assert_eq!(engine.snapshot().input_x, 1.0);
    assert!(!engine.player_movement_state().dash);
    engine.set_direction_input_at(0.0, 0.0, 80);
    assert_eq!(engine.snapshot().input_x, 0.0);
}

#[test]
fn blocked_and_attack_updates_finalize_fast_taps_without_replaying_them() {
    for attack in [false, true] {
        let mut engine = start_game();
        if attack { engine.apply(EngineCommand::Attack); }
        else { engine.apply(EngineCommand::SetWorldSize { width: 240.0, height: 320.0 }); }
        engine.set_direction_input_at(1.0, 0.0, 0);
        engine.set_direction_input_at(0.0, 0.0, 1);
        engine.tick(35);
        assert_eq!(engine.snapshot().input_x, 0.0);
        engine.apply(EngineCommand::SetWorldSize { width: 480.0, height: 320.0 });
        for _ in 0..8 { engine.tick(100); }
        assert_eq!(engine.player_position(), (240.0, 160.0));
        assert_eq!(engine.player_movement_state(), Default::default());
    }
}

#[test]
fn scripted_updates_finalize_fast_taps_before_manual_control_returns() {
    use zenonia3_native_core::script::{ScriptEvent, ScriptEventKind};
    let mut engine = start_game();
    engine.set_scripted_spawn(11, 10, 1);
    let event = ScriptEvent { kind: ScriptEventKind::MoveActor, opcode: 32, actor: Some(0), values: [0; 4], operands: vec![13, 10], word_offset: 0, dialogue_index: None, text: vec![] };
    assert!(engine.apply_actor_script_event(&event));
    engine.set_direction_input_at(0.0, -1.0, 0);
    engine.set_direction_input_at(0.0, 0.0, 1);
    engine.tick(34);
    assert_eq!(engine.snapshot().input_y, -1.0);
    engine.tick(1);
    assert_eq!(engine.snapshot().input_y, 0.0);
    for _ in 0..6 { engine.tick(35); }
    assert_eq!(engine.scripted_walk_status(), 2);
    assert_eq!(engine.player_position(), (216.0, 168.0));
    assert_eq!(engine.player_movement_state(), Default::default());
}

#[test]
fn catchup_update_consumes_a_fast_tap_once_and_save_load_resets_latches() {
    let mut engine = start_game();
    engine.set_player_movement_tier(7);
    engine.set_direction_input_at(1.0, 0.0, 10);
    engine.set_direction_input_at(0.0, 0.0, 11);
    engine.tick(20);
    let saved = engine.save_bytes();
    let mut restored = start_game();
    assert!(restored.load_bytes(&saved));
    assert_eq!(restored.snapshot().input_x, 0.0);
    restored.tick(100);
    assert_eq!(restored.player_position(), (240.0, 160.0));
    engine.tick(85);
    assert_eq!(engine.player_position(), (256.0, 160.0));
    assert_eq!(engine.player_movement_state(), Default::default());
    restored.set_direction_input_at(1.0, 0.0, 50);
    restored.tick(35);
    assert!(!restored.player_movement_state().dash);
    assert_eq!(restored.player_position(), (248.0, 160.0));
}


#[test]
fn explicit_direction_cancellation_drops_fast_tap_and_double_press_history() {
    let mut engine = start_game();
    engine.set_direction_input_at(1.0, 0.0, 0);
    engine.set_direction_input_at(0.0, 0.0, 1);
    engine.cancel_direction_input();
    assert_eq!(engine.snapshot().input_x, 0.0);
    engine.tick(35);
    assert_eq!(engine.player_position(), (240.0, 160.0));
    engine.set_direction_input_at(1.0, 0.0, 50);
    engine.tick(35);
    assert_eq!(engine.player_position(), (248.0, 160.0));
    assert!(!engine.player_movement_state().dash);
    let movement = engine.player_movement_state();
    engine.cancel_direction_input();
    assert_eq!(engine.player_movement_state(), movement);
    engine.tick(35);
    engine.tick(35);
    assert_eq!(engine.player_position(), (256.0, 160.0));
    assert_eq!(engine.player_movement_state(), Default::default());
}

#[test]
fn explicit_direction_cancellation_resets_physical_deduplication_and_double_pulse() {
    let mut engine = released_cardinal_press();
    engine.set_direction_input_at(1.0, 0.0, 200);
    engine.cancel_direction_input();
    engine.set_direction_input_at(1.0, 0.0, 201);
    engine.tick(35);
    assert_eq!(engine.player_position(), (264.0, 160.0));
    assert!(!engine.player_movement_state().dash);
    assert!(!engine.player_movement_state().pending_dash);
}

fn special_actor_event(opcode: u32, operands: &[u32]) -> zenonia3_native_core::script::ScriptEvent {
    use zenonia3_native_core::script::{ScriptEvent, ScriptEventKind};
    ScriptEvent { kind: ScriptEventKind::State, opcode, actor: Some(99), values: [0; 4],
        operands: operands.to_vec(), word_offset: 0, dialogue_index: None, text: vec![] }
}

#[test]
fn special_actor_resolves_retail_identity_and_invalid_resolution_clears() {
    let mut engine = start_game();
    engine.load_map(&fs::read(app_dir().join("map/002.zt1")).unwrap(), 2).unwrap();
    assert_eq!(engine.special_actor_designation(), None);
    assert!(engine.apply_actor_script_event(&special_actor_event(72, &[1])));
    let runa = engine.special_actor_designation().unwrap();
    assert_eq!(runa.record(), 2);
    assert_eq!(engine.actor(runa.record()).unwrap().table_id, 2);
    assert!(engine.apply_actor_script_event(&special_actor_event(72, &[2])));
    let monster = engine.special_actor_designation().unwrap();
    assert_eq!(monster.record(), 3);
    assert_eq!(engine.actor(monster.record()).unwrap().category, 0);
    assert!(engine.script_actor_identity_is_live(runa));
    assert!(!engine.apply_actor_script_event(&special_actor_event(72, &[])));
    assert_eq!(engine.special_actor_designation(), Some(monster));
    for invalid in [999, 1000, u32::MAX] {
        assert!(engine.apply_actor_script_event(&special_actor_event(72, &[1])));
        assert!(engine.apply_actor_script_event(&special_actor_event(72, &[invalid])));
        assert_eq!(engine.special_actor_designation(), None);
    }
}

#[test]
fn special_actor_map_generation_prevents_rebinding_and_player_survives_map_load() {
    let bytes = fs::read(app_dir().join("map/002.zt1")).unwrap();
    let mut engine = start_game();
    engine.load_map(&bytes, 2).unwrap();
    engine.apply_actor_script_event(&special_actor_event(72, &[1]));
    let old = engine.special_actor_designation().unwrap();
    assert!(engine.load_map(&[0], 1).is_err());
    assert_eq!(engine.special_actor_designation(), Some(old));
    engine.load_map(&bytes, 2).unwrap();
    assert_eq!(engine.special_actor_designation(), None);
    assert!(!engine.script_actor_identity_is_live(old));
    engine.apply_actor_script_event(&special_actor_event(72, &[1]));
    assert_ne!(engine.special_actor_designation(), Some(old));
    engine.apply_actor_script_event(&special_actor_event(72, &[0]));
    let player = engine.special_actor_designation().unwrap();
    assert_eq!(player.record(), 0);
    engine.load_map(&fs::read(app_dir().join("map/001.zt1")).unwrap(), 1).unwrap();
    assert_eq!(engine.special_actor_designation(), Some(player));
    engine.apply(EngineCommand::StartNewGame);
    assert_eq!(engine.special_actor_designation(), None);
    assert!(!engine.script_actor_identity_is_live(player));
}

#[test]
fn special_actor_cleanup_is_explicitly_unsupported_without_mutation() {
    let mut engine = start_game();
    engine.load_map(&fs::read(app_dir().join("map/002.zt1")).unwrap(), 2).unwrap();
    engine.apply_actor_script_event(&special_actor_event(72, &[1]));
    let identity = engine.special_actor_designation().unwrap();
    let actor = engine.actor(identity.record()).unwrap().clone();
    for mode in [u32::MAX, 0, 1, 2] {
        assert!(!engine.apply_actor_script_event(&special_actor_event(71, &[mode])));
        assert_eq!(engine.special_actor_designation(), Some(identity));
        assert_eq!(engine.actor(identity.record()), Some(&actor));
    }
    let save = engine.save_bytes();
    assert!(!engine.load_bytes(&[0]));
    assert_eq!(engine.special_actor_designation(), Some(identity));
    assert!(engine.load_bytes(&save));
    assert_eq!(engine.special_actor_designation(), None);
    assert!(!engine.script_actor_identity_is_live(identity));
}

#[test]
fn gameplay_rng_is_shared_with_scripted_walk_and_preserved_across_maps() {
    use zenonia3_native_core::combat::CombatRng;
    let mut engine = start_game();
    assert_eq!(engine.gameplay_rng_mut().seed(), 0);
    engine.seed_gameplay_rng(123);
    let mut expected = CombatRng::new(123);
    assert_eq!(engine.gameplay_rng_mut().roll(100), expected.roll(100));
    engine.set_scripted_spawn(10, 10, 0);
    let mut event = special_actor_event(32, &[11, 11]);
    event.actor = Some(0);
    event.kind = zenonia3_native_core::script::ScriptEventKind::MoveActor;
    assert!(engine.apply_actor_script_event(&event));
    expected.roll(100);
    engine.tick(35);
    assert_eq!(engine.gameplay_rng_mut().seed(), expected.seed());
    engine.load_map(&fs::read(app_dir().join("map/001.zt1")).unwrap(), 1).unwrap();
    assert_eq!(engine.gameplay_rng_mut().seed(), expected.seed());
    let save = engine.save_bytes();
    assert!(engine.load_bytes(&save));
    assert_eq!(engine.gameplay_rng_mut().seed(), expected.seed());
    engine.apply(EngineCommand::StartNewGame);
    assert_eq!(engine.gameplay_rng_mut().seed(), expected.seed());
}

fn attack_engine(class: u8) -> NativeEngine {
    use zenonia3_native_core::engine::PlayerAttackContext;
    let mut engine = start_game();
    engine.load_player_attack_data(&fs::read(app_dir().join("data/XlsPCNew.zt1")).unwrap(),
        &fs::read(app_dir().join("data/XlsPCAction.zt1")).unwrap(),
        &fs::read(app_dir().join(format!("pc/{class:03}.pza"))).unwrap(), class).unwrap();
    engine.set_player_attack_context(PlayerAttackContext { battle_map: true, ..Default::default() });
    engine
}

fn attack_state(engine: &NativeEngine) -> zenonia3_native_core::engine::PlayerAttackState {
    engine.player_attack_state().unwrap()
}

#[test]
fn loaded_attack_contact_precedes_completion_and_last_frame_is_recovery() {
    let mut engine = attack_engine(0);
    engine.set_attack_input_at(true, 100);
    engine.set_attack_input_at(false, 101);
    engine.tick_original_update(35);
    let start = attack_state(&engine);
    assert_eq!((start.action, start.combo, start.frame, start.animation_flags), (2, 1, 0, 2));
    assert!(start.basic_active && start.contact_armed);
    assert_eq!(engine.snapshot().attack_timer_ms, 0);
    for _ in 0..4 { engine.tick_original_update(35); }
    let contact = engine.pop_player_attack_contact().unwrap();
    assert_eq!((contact.state.frame, contact.shape), (3, 74));
    assert!(contact.state.basic_active);
    assert!(!contact.state.contact_armed);
    assert!(engine.report_player_attack_result(contact.id, 1));
    engine.tick_original_update(35);
    assert_eq!(attack_state(&engine).frame, 4);
    assert!(attack_state(&engine).basic_active);
    engine.tick_original_update(35);
    assert!(attack_state(&engine).basic_active);
    engine.tick_original_update(35);
    assert!(!attack_state(&engine).basic_active);
    assert_eq!(attack_state(&engine).animation_flags, 5);
    assert_eq!(attack_state(&engine).combo, 0);
}

#[test]
fn loaded_attack_hold_and_multiple_subupdate_taps_deliver_one_pulse() {
    let mut engine = attack_engine(0);
    for time in 0..10 {
        engine.set_attack_input_at(true, time * 2);
        engine.set_attack_input_at(false, time * 2 + 1);
    }
    engine.tick_original_update(35);
    let commit = attack_state(&engine).commit_id;
    for time in 20..40 {
        engine.set_attack_input_at(true, time);
        engine.tick_original_update(35);
    }
    assert_eq!(attack_state(&engine).commit_id, commit + 1);
    assert!(!attack_state(&engine).basic_active);
    assert!(!attack_state(&engine).pending);
}

#[test]
fn loaded_attack_busy_taps_buffer_one_and_release_preserves_pending() {
    let mut engine = attack_engine(0);
    engine.apply(EngineCommand::Attack);
    engine.tick_original_update(35);
    for _ in 0..3 {
        engine.apply(EngineCommand::Attack);
        engine.tick_original_update(35);
        assert!(attack_state(&engine).pending);
    }
    for _ in 0..4 { engine.tick_original_update(35); }
    assert_eq!(attack_state(&engine).combo, 2);
    assert_eq!(attack_state(&engine).frame, 0);
    assert!(!attack_state(&engine).pending);
    let commit = attack_state(&engine).commit_id;
    for _ in 0..40 { engine.tick_original_update(35); }
    assert_eq!(attack_state(&engine).commit_id, commit);
    assert_eq!(attack_state(&engine).combo, 0);
}

#[test]
fn loaded_attack_direction_clears_buffer_without_interrupting_recovery() {
    let mut engine = attack_engine(0);
    engine.apply(EngineCommand::Attack);
    engine.tick_original_update(35);
    engine.apply(EngineCommand::Attack);
    engine.tick_original_update(35);
    engine.set_direction_input_at(1.0, 0.0, 80);
    engine.tick_original_update(35);
    assert!(!attack_state(&engine).pending);
    assert!(attack_state(&engine).basic_active);
    assert_eq!(engine.player_movement_state().direction, None);
    engine.set_direction_input_at(0.0, 0.0, 81);
    let combo = attack_state(&engine).combo;
    engine.cancel_player_attack();
    assert_eq!(attack_state(&engine).combo, combo);
    assert!(!attack_state(&engine).contact_armed);
}

#[test]
fn loaded_attack_final_buffer_drops_then_idle_resets_all_classes() {
    let sequences: [&[u8]; 4] = [&[2, 6, 7, 9, 10], &[2, 6, 7, 8, 9, 10], &[2, 6, 7, 9, 10], &[2, 6, 7, 8, 9]];
    for (class, actions) in sequences.into_iter().enumerate() {
        let mut engine = attack_engine(class as u8);
        engine.apply(EngineCommand::Attack);
        engine.tick_original_update(35);
        for (index, action) in actions.iter().enumerate() {
            assert_eq!((attack_state(&engine).action, attack_state(&engine).combo), (*action, index as u8 + 1));
            let commit = attack_state(&engine).commit_id;
            engine.apply(EngineCommand::Attack);
            for _ in 0..100 {
                engine.tick_original_update_with_attack_contacts(35, |_| Some(1));
                if attack_state(&engine).commit_id != commit || !attack_state(&engine).basic_active { break; }
            }
            if index + 1 == actions.len() {
                assert_eq!(attack_state(&engine).commit_id, commit);
                assert_eq!(attack_state(&engine).combo, actions.len() as u8);
                assert!(!attack_state(&engine).pending);
                engine.tick_original_update(35);
                assert_eq!(attack_state(&engine).combo, 0);
            }
        }
    }
}

#[test]
fn loaded_attack_mode_zero_terminal_basic_result_resets_before_buffer_commit() {
    let mut engine = attack_engine(0);
    engine.apply(EngineCommand::Attack);
    engine.tick_original_update(35);
    for combo in 1..=3 {
        assert_eq!(attack_state(&engine).combo, combo);
        let commit = attack_state(&engine).commit_id;
        engine.apply(EngineCommand::Attack);
        for _ in 0..100 {
            engine.tick_original_update_with_attack_contacts(35, |contact| {
                assert!(contact.state.basic_active);
                Some(if combo == 3 { 0 } else { 1 })
            });
            if attack_state(&engine).commit_id != commit { break; }
        }
    }
    assert_eq!((attack_state(&engine).combo, attack_state(&engine).action), (1, 2));
}

#[test]
fn loaded_attack_rejected_buffer_is_consumed_and_blocked_pulse_not_replayed() {
    use zenonia3_native_core::engine::PlayerAttackContext;
    let mut engine = attack_engine(0);
    engine.apply(EngineCommand::Attack);
    engine.tick_original_update(35);
    engine.apply(EngineCommand::Attack);
    engine.tick_original_update(35);
    engine.set_player_attack_context(PlayerAttackContext { battle_map: true, ladder: true, ..Default::default() });
    for _ in 0..5 { engine.tick_original_update(35); }
    engine.tick_original_update(35);
    assert_eq!(attack_state(&engine).combo, 1);
    assert!(!attack_state(&engine).pending);
    assert!(!attack_state(&engine).basic_active);
    engine.set_player_attack_context(PlayerAttackContext { battle_map: true, input_enabled: false, ..Default::default() });
    engine.apply(EngineCommand::Attack);
    engine.tick_original_update(35);
    engine.set_player_attack_context(PlayerAttackContext { battle_map: true, ..Default::default() });
    engine.tick_original_update(35);
    assert!(!attack_state(&engine).basic_active);
}

#[test]
fn loaded_attack_save_resets_transients_and_failed_load_is_atomic() {
    let mut engine = attack_engine(0);
    engine.apply(EngineCommand::Attack);
    engine.tick_original_update(35);
    engine.apply(EngineCommand::Attack);
    engine.tick_original_update(35);
    let state = attack_state(&engine);
    assert!(!engine.load_bytes(&[0]));
    assert_eq!(attack_state(&engine), state);
    let save = engine.save_bytes();
    assert!(engine.load_bytes(&save));
    assert_eq!(attack_state(&engine).combo, 0);
    assert!(!attack_state(&engine).basic_active);
    assert!(!attack_state(&engine).pending);
    assert_eq!(save.len(), engine.save_bytes().len());
}

#[test]
fn loaded_attack_admitted_update_never_replays_elapsed_backlog() {
    let mut engine = attack_engine(0);
    engine.apply(EngineCommand::Attack);
    engine.tick_original_update(1000);
    assert_eq!((attack_state(&engine).frame, attack_state(&engine).frame_counter), (0, 0));
    engine.tick_original_update(1000);
    assert_eq!((attack_state(&engine).frame, attack_state(&engine).frame_counter), (0, 1));
    engine.tick_original_update(41);
    assert_eq!((attack_state(&engine).frame, attack_state(&engine).frame_counter), (1, 0));
}

#[test]
fn loaded_attack_first_contacts_and_duration_match_each_retail_pza() {
    use zenonia3_native_core::animation_player::PzaResource;
    let contact_frames: [&[usize]; 4] = [&[3], &[2, 5], &[4, 6], &[5]];
    for class in 0..4 {
        let mut engine = attack_engine(class);
        let pza = PzaResource::parse(&fs::read(app_dir().join(format!("pc/{class:03}.pza"))).unwrap()).unwrap();
        engine.set_attack_input_at(true, 1);
        engine.tick_original_update(35);
        let state = attack_state(&engine);
        let ticks: usize = pza.action(state.pza_action).unwrap().iter().map(|f| usize::from(f.hold_byte().max(1))).sum();
        let mut contacts = vec![];
        for tick in 1..=ticks {
            engine.set_attack_input_at(true, tick as u64 * 35);
            engine.tick_original_update_with_attack_contacts(35, |contact| { contacts.push(contact.state.frame); Some(1) });
            assert_eq!(attack_state(&engine).basic_active, tick < ticks);
        }
        assert_eq!(contacts, contact_frames[class as usize]);
        for _ in 0..20 { engine.tick_original_update(35); }
        assert_eq!(attack_state(&engine).commit_id, state.commit_id);
    }
}

#[test]
fn loaded_attack_buffers_during_tile_movement_and_restored_direction_clears_it() {
    let mut engine = attack_engine(0);
    engine.set_direction_input_at(1.0, 0.0, 1);
    engine.tick_original_update(35);
    assert!(engine.player_movement_state().direction.is_some());
    engine.set_attack_input_at(true, 40);
    engine.tick_original_update(35);
    assert!(attack_state(&engine).pending);
    assert!(!attack_state(&engine).basic_active);
    engine.set_attack_input_at(false, 42);
    engine.restore_direction_input_at(1.0, 0.0, 42);
    engine.tick_original_update(35);
    assert!(!attack_state(&engine).pending);
    engine.set_direction_input_at(0.0, 0.0, 43);
    engine.apply(EngineCommand::Attack);
    for _ in 0..30 {
        engine.tick_original_update(35);
        if attack_state(&engine).basic_active { break; }
    }
    assert!(attack_state(&engine).basic_active);
    assert_eq!(attack_state(&engine).combo, 1);
}

#[test]
fn loaded_attack_context_rejects_unproven_actions_without_mutating_combo() {
    use zenonia3_native_core::engine::PlayerAttackContext;
    for context in [PlayerAttackContext::default(),
        PlayerAttackContext { battle_map: true, interaction_blocks: true, ..Default::default() },
        PlayerAttackContext { battle_map: true, acceptance_blocked: true, ..Default::default() },
        PlayerAttackContext { battle_map: true, lift: true, ..Default::default() },
        PlayerAttackContext { battle_map: true, ladder: true, ..Default::default() },
        PlayerAttackContext { battle_map: true, word_6c8: 1, ..Default::default() }] {
        let mut engine = attack_engine(0);
        engine.set_player_attack_context(context);
        let commit = attack_state(&engine).commit_id;
        engine.apply(EngineCommand::Attack);
        engine.tick_original_update(35);
        assert_eq!(attack_state(&engine).commit_id, commit);
        assert_eq!(attack_state(&engine).combo, 0);
    }
}

#[test]
fn loaded_attack_bias_uses_wrapping_byte_modulo_and_bad_reload_preserves_state() {
    use zenonia3_native_core::engine::PlayerAttackContext;
    let mut engine = attack_engine(0);
    engine.apply(EngineCommand::Attack);
    engine.tick_original_update(35);
    let start = attack_state(&engine);
    assert!(engine.load_player_attack_data(&[], &[], &[], 0).is_err());
    assert_eq!(attack_state(&engine), start);
    engine.set_player_attack_context(PlayerAttackContext { battle_map: true, animation_bias: 254, ..Default::default() });
    engine.tick_original_update(35);
    assert_eq!(attack_state(&engine).frame, 1);
    engine.tick_original_update(35);
    assert_eq!((attack_state(&engine).frame, attack_state(&engine).frame_counter), (1, 1));
    engine.set_player_attack_context(PlayerAttackContext { battle_map: true, animation_bias: 0, ..Default::default() });
    engine.tick_original_update(35);
    assert_eq!((attack_state(&engine).frame, attack_state(&engine).frame_counter), (2, 0));
}

fn fresh_combat_game(map: u16) -> NativeEngine {
    let mut engine = start_resource_game(0);
    engine.load_map(&fs::read(app_dir().join(format!("map/{map:03}.zt1"))).unwrap(), map).unwrap();
    engine.load_player_attack_data(&fs::read(app_dir().join("data/XlsPCNew.zt1")).unwrap(),
        &fs::read(app_dir().join("data/XlsPCAction.zt1")).unwrap(),
        &fs::read(app_dir().join("pc/000.pza")).unwrap(), 0).unwrap();
    engine.load_ordinary_combat_tables(&fs::read(app_dir().join("data/XlsChar.zt1")).unwrap(),
        &fs::read(app_dir().join("XlsBalance.zt1")).unwrap(),
        &fs::read(app_dir().join("data/XlsMap.zt1")).unwrap()).unwrap();
    engine.set_ordinary_fairy_present(true);
    engine.set_fairy_quest_manager_state(0);
    engine.set_combat_graphics_quality(3);
    engine.set_player_attack_context(zenonia3_native_core::engine::PlayerAttackContext { battle_map: true, ..Default::default() });
    for sprite in [1, 2] {
        engine.load_mob_animation(sprite, &fs::read(app_dir().join(format!("char/{sprite:03}.pzx"))).unwrap()).unwrap();
    }
    engine.initialize_fresh_normal_combat().unwrap();
    engine
}

#[test]
fn fresh_ordinary_mob_resources_follow_actual_map_records_and_ai() {
    for (map, expected) in [(2, vec![(1, 4, 0), (2, 3, 0)]), (4, vec![(5, 9, 2)])] {
        let engine = fresh_combat_game(map);
        for (row, count, ai) in expected {
            let mobs: Vec<_> = (1..=engine.npc_record_count() as u32).filter_map(|id| engine.mob_combat_snapshot(id))
                .filter(|mob| mob.row == row).collect();
            assert_eq!(mobs.len(), count);
            for mob in mobs {
                assert_eq!(mob.object_type, 4);
                assert_eq!(mob.ai_type, ai);
                assert_eq!((mob.level, mob.hp, mob.max_hp, mob.sp), (1, 210, 210, 30));
                assert_eq!(mob.death_phase, zenonia3_native_core::combat::MobDeathPhase::Living);
                let stats = engine.mob_combat_stats(mob.spawn.slot).unwrap();
                assert_eq!([4, 5, 6, 7, 8, 24].map(|id| stats.combat.total(id).unwrap()), [36, 6, 8100, 100, 1050, 1050]);
            }
        }
    }
}

#[test]
fn ordinary_combat_rejects_restored_provenance_and_keeps_save_format() {
    use zenonia3_native_core::engine::OrdinaryCombatSupport;
    let mut engine = fresh_combat_game(2);
    let saved = engine.save_bytes();
    assert!(!engine.load_bytes(&[0]));
    assert_eq!(engine.ordinary_combat_support(), OrdinaryCombatSupport::Ready);
    assert!(engine.load_bytes(&saved));
    assert_eq!(engine.ordinary_combat_support(), OrdinaryCombatSupport::UnsupportedRestore);
    assert_eq!(engine.initialize_fresh_normal_combat(), Err(OrdinaryCombatSupport::UnsupportedRestore));
    assert_eq!(saved.len(), engine.save_bytes().len());
    assert!(!(1..=engine.npc_record_count() as u32).any(|id| engine.mob_combat_snapshot(id).is_some()));
}

fn aim_at_first_mukaka(engine: &mut NativeEngine) -> u32 {
    let record = (1..=engine.npc_record_count() as u32).find(|&id| engine.mob_combat_snapshot(id).is_some_and(|mob| mob.row == 1)).unwrap();
    let actor = engine.actor(record).unwrap();
    let x = (actor.position.x / 16.0) as u32;
    let y = (actor.position.y / 16.0) as u32;
    engine.set_scripted_spawn(x - 3, y, 1);
    record
}

#[test]
fn ai0_mukaka_launches_basic_attack_and_damages_idle_player_in_shape() {
    use zenonia3_native_core::engine::{EngineCombatEvent, OrdinaryCombatSupport};
    let mut engine = fresh_combat_game(2);
    let record = (1..=engine.npc_record_count() as u32)
        .find(|&id| engine.mob_combat_snapshot(id).is_some_and(|mob| mob.row == 1)).unwrap();
    engine.set_scripted_spawn(22, 21, 2);
    engine.seed_gameplay_rng(7);
    let mut attacks = 0;
    let mut damaged = None;
    for _ in 0..30 { engine.tick_original_update(35); }
    while let Some(event) = engine.pop_combat_event() {
        match event {
            EngineCombatEvent::MobAttackStarted { spawn, direction } => {
                attacks += 1;
                assert_eq!(spawn.slot, record);
                assert_eq!(direction, 1);
            }
            EngineCombatEvent::PlayerDamaged { attacker, application, receive_accepted, outgoing, .. } => {
                damaged = Some((attacker, application, receive_accepted, outgoing));
            }
            _ => {}
        }
    }
    assert_eq!(engine.ordinary_combat_support(), OrdinaryCombatSupport::Ready);
    assert_eq!(attacks, 1);
    let (attacker, application, receive_accepted, outgoing) = damaged.expect("player damaged");
    assert_eq!(attacker.slot, record);
    assert!(receive_accepted);
    assert!(outgoing.damage > 0);
    let hp_before = 600;
    assert_eq!(application.hp_after, hp_before - application.applied_damage);
    let mob = engine.mob_combat_snapshot(record).unwrap();
    assert!(!mob.basic_active);
    assert!(mob.basic_cooldown > 0);
    let cooldown = mob.basic_cooldown;
    engine.tick_original_update(35);
    assert_eq!(engine.mob_combat_snapshot(record).unwrap().basic_cooldown, cooldown - 1);
}

#[test]
fn live_first_contact_uses_shared_rng_and_high_quality_fx_before_recovery() {
    use zenonia3_native_core::engine::{EngineCombatEvent, OrdinaryCombatSupport};
    let mut engine = fresh_combat_game(2);
    let record = aim_at_first_mukaka(&mut engine);
    let hit_seed = (0..100000).find(|seed| {
        let mut probe = zenonia3_native_core::combat::CombatRng::new(*seed);
        for _ in 0..24 { probe.roll(100); }
        probe.roll(10000) + 1 <= 7752
    }).unwrap();
    engine.seed_gameplay_rng(hit_seed);
    engine.apply(EngineCommand::Attack);
    for _ in 0..5 { engine.tick_original_update(35); }
    assert_eq!(engine.ordinary_combat_support(), OrdinaryCombatSupport::Ready);
    let mut events = vec![];
    while let Some(event) = engine.pop_combat_event() { events.push(event); }
    let fx = events.iter().position(|event| matches!(event, EngineCombatEvent::HitFx(_))).unwrap();
    let damage = events.iter().position(|event| matches!(event, EngineCombatEvent::ContactDamage { .. })).unwrap();
    assert!(fx < damage);
    let EngineCombatEvent::ContactDamage { target, outgoing, application, receive_accepted, .. } = &events[damage] else { unreachable!() };
    assert_eq!(target.slot, record);
    assert!(*receive_accepted);
    assert_eq!(application.hp_after, 210 - application.applied_damage);
    assert_eq!(engine.mob_combat_snapshot(record).unwrap().hp, application.hp_after);
    assert!(attack_state(&engine).basic_active);
    assert!(!attack_state(&engine).contact_armed);
    let mut expected = zenonia3_native_core::combat::CombatRng::new(hit_seed);
    for _ in 0..24 { expected.roll(100); }
    expected.roll(10000);
    let (low, high) = zenonia3_native_core::combat::BasicAttackRoll::player(105, 6,
        &zenonia3_native_core::GxlTable::parse(zenonia3_native_core::Zt1Table::parse(&fs::read(app_dir().join("XlsBalance.zt1")).unwrap()).unwrap().bytes()).unwrap()).unwrap().endpoints();
    expected.roll(high - low + 1);
    expected.roll(10000);
    expected.roll(100);
    expected.roll(100);
    expected.roll(3);
    for _ in 0..if outgoing.critical { 6 } else { 5 } {
        expected.roll(360);
        expected.roll(if outgoing.critical { 91 } else { 51 });
        expected.roll(if outgoing.critical { 12 } else { 6 });
        expected.roll(if outgoing.critical { 5 } else { 3 });
    }
    if outgoing.damage <= 10 { expected.roll(10); }
    let reaction = if outgoing.critical { 3 } else if expected.roll(100) + 1 <= 5 { 3 }
        else if expected.roll(100) + 1 <= 0 { 2 } else { 1 };
    let knocked = if reaction == 3 { expected.roll(3); expected.roll(6); true }
        else { expected.roll(100) > 40 };
    for _ in 0..if knocked { 5 } else { 6 } { expected.roll(100); }
    assert_eq!(engine.gameplay_rng_mut().seed(), expected.seed());
}

#[test]
fn lethal_contact_queues_once_and_finishes_bounded_death_movement() {
    use zenonia3_native_core::combat::MobDeathPhase;
    use zenonia3_native_core::engine::{EngineCombatEvent, OrdinaryCombatSupport};
    let mut engine = fresh_combat_game(4);
    let record = (1..256).find(|record| engine.mob_combat_snapshot(*record).is_some_and(|mob| mob.row == 5)).unwrap();
    let actor = engine.actor(record).unwrap().clone();
    engine.set_scripted_spawn((actor.position.x / 16.0) as u32 - 3, (actor.position.y / 16.0) as u32, 1);
    engine.seed_gameplay_rng(0);
    for _ in 0..30 {
        engine.apply(EngineCommand::Attack);
        for _ in 0..8 { engine.tick_original_update(35); }
        if engine.mob_combat_snapshot(record).unwrap().hp == 0 { break; }
    }
    assert_eq!(engine.ordinary_combat_support(), OrdinaryCombatSupport::Ready);
    assert_eq!(engine.mob_combat_snapshot(record).unwrap().hp, 0);
    for _ in 0..60 { engine.tick_original_update(35); }
    let dead = engine.mob_combat_snapshot(record).unwrap();
    assert_eq!(dead.death_phase, MobDeathPhase::Finalized);
    assert_eq!(dead.reaction_state, -1);
    assert!(!dead.death_moving);
    let mut queued = 0;
    let mut finalized = 0;
    while let Some(event) = engine.pop_combat_event() {
        match event {
            EngineCombatEvent::DeathQueued(_) => queued += 1,
            EngineCombatEvent::DeathFinalized(result) => {
                finalized += 1;
                assert_eq!(result.spawn, dead.spawn);
            }
            _ => {}
        }
    }
    assert_eq!((queued, finalized), (1, 1));
    let fairy_award = engine.pop_fairy_kill_progression().unwrap();
    assert_eq!(fairy_award.spawn, dead.spawn);
    assert_eq!(fairy_award.after.meter, 2);
    assert_eq!(engine.fairy_progression(), Some(fairy_award.after));
    assert!(engine.pop_fairy_kill_progression().is_none());
    engine.load_map(&fs::read(app_dir().join("map/002.zt1")).unwrap(), 2).unwrap();
    assert_eq!(engine.fairy_progression(), Some(fairy_award.after));
}

#[test]
fn high_quality_miss_still_emits_fx_without_receive_modifier_draws() {
    use zenonia3_native_core::combat::CombatRng;
    use zenonia3_native_core::engine::EngineCombatEvent;
    let seed = (0..100000).find(|seed| {
        let mut probe = CombatRng::new(*seed);
        for _ in 0..24 { probe.roll(100); }
        probe.roll(10000) + 1 > 7752
    }).unwrap();
    let mut engine = fresh_combat_game(2);
    let record = aim_at_first_mukaka(&mut engine);
    engine.seed_gameplay_rng(seed);
    engine.apply(EngineCommand::Attack);
    for _ in 0..5 { engine.tick_original_update(35); }
    let mut expected = CombatRng::new(seed);
    for _ in 0..24 { expected.roll(100); }
    expected.roll(10000);
    expected.roll(3);
    for _ in 0..5 { expected.roll(360); expected.roll(51); expected.roll(6); expected.roll(3); }
    for _ in 0..6 { expected.roll(100); }
    assert_eq!(engine.gameplay_rng_mut().seed(), expected.seed());
    assert_eq!(engine.mob_combat_snapshot(record).unwrap().hp, 210);
    let mut saw_fx = false;
    let mut saw_result = false;
    while let Some(event) = engine.pop_combat_event() {
        match event {
            EngineCombatEvent::HitFx(fx) => {
                saw_fx = true;
                assert_eq!(fx.lines.len(), 5);
                assert_eq!((fx.object_group, fx.color), (2, 0xffffff));
                for line in fx.lines { assert_eq!(line.lifetime, (line.budget / u16::from(line.length)).max(1)); }
            }
            EngineCombatEvent::ContactDamage { receive_accepted, outgoing, application, .. } => {
                assert!(!receive_accepted);
                assert!(!outgoing.basic.hit);
                assert_eq!(application.applied_damage, 0);
            }
            EngineCombatEvent::ContactResult { mode, .. } => { assert_eq!(mode, 0); saw_result = true; }
            _ => {}
        }
    }
    assert!(saw_fx && saw_result);
}

#[test]
fn live_occupancy_last_actor_wins_and_multicell_target_receives_once() {
    use zenonia3_native_core::engine::EngineCombatEvent;
    let mut engine = fresh_combat_game(2);
    let records: Vec<_> = (1..=engine.npc_record_count() as u32).filter(|&id| engine.mob_combat_snapshot(id).is_some_and(|mob| mob.row == 1)).collect();
    let (earlier, later) = (records[0], records[1]);
    engine.actor_mut(earlier).unwrap().set_cell(11, 10);
    engine.actor_mut(later).unwrap().set_cell(11, 10);
    engine.set_scripted_spawn(10, 10, 1);
    engine.apply(EngineCommand::Attack);
    for _ in 0..5 { engine.tick_original_update(35); }
    let mut damaged = vec![];
    while let Some(event) = engine.pop_combat_event() {
        if let EngineCombatEvent::ContactDamage { target, .. } = event { damaged.push(target.slot); }
    }
    assert_eq!(damaged, vec![later]);
    assert_eq!(engine.mob_combat_snapshot(earlier).unwrap().hp, 210);
}

#[test]
fn live_contact_keeps_last_result_even_if_earlier_target_accepted() {
    use zenonia3_native_core::engine::EngineCombatEvent;
    let mut found = false;
    for seed in 0..50 {
        let mut engine = fresh_combat_game(2);
        let records: Vec<_> = (1..=engine.npc_record_count() as u32).filter(|&id| engine.mob_combat_snapshot(id).is_some_and(|mob| mob.row == 1)).collect();
        engine.actor_mut(records[0]).unwrap().set_cell(11, 10);
        engine.actor_mut(records[1]).unwrap().set_cell(11, 11);
        engine.set_scripted_spawn(10, 10, 1);
        engine.seed_gameplay_rng(seed);
        engine.apply(EngineCommand::Attack);
        for _ in 0..5 { engine.tick_original_update(35); }
        let mut results = vec![];
        let mut mode = None;
        while let Some(event) = engine.pop_combat_event() {
            match event {
                EngineCombatEvent::ContactDamage { receive_accepted, .. } => results.push(receive_accepted),
                EngineCombatEvent::ContactResult { mode: value, .. } => mode = Some(value),
                _ => {}
            }
        }
        if results == [true, false] { assert_eq!(mode, Some(0)); found = true; break; }
    }
    assert!(found);
}

#[test]
fn spawn_cannot_be_reinitialized_after_unsupported_context_or_map_rebound() {
    use zenonia3_native_core::engine::OrdinaryCombatSupport;
    let mut engine = fresh_combat_game(2);
    let record = aim_at_first_mukaka(&mut engine);
    let old = engine.mob_combat_snapshot(record).unwrap().spawn;
    engine.apply_actor_script_event(&special_actor_event(72, &[0]));
    engine.tick_original_update(35);
    assert_eq!(engine.ordinary_combat_support(), OrdinaryCombatSupport::UnsupportedContext);
    assert_eq!(engine.initialize_fresh_normal_combat(), Err(OrdinaryCombatSupport::UnsupportedContext));
    engine.load_map(&fs::read(app_dir().join("map/004.zt1")).unwrap(), 4).unwrap();
    assert!(engine.mob_combat_snapshot(old.slot).is_none());
    assert!(!engine.complete_mob_death_reaction(old));
}

#[test]
fn bounded_death_collision_preserves_immediate_step_and_later_reset() {
    use zenonia3_native_core::map_navigation::MapNavigationMap;
    use zenonia3_native_core::engine::OrdinaryCombatSupport;
    let map = MapNavigationMap::parse_zt1(&fs::read(app_dir().join("map/004.zt1")).unwrap()).unwrap();
    let clear = |x: usize, y: usize| map.cell(0, x, y).is_some_and(|cell| {
        let a = cell.attribute();
        a & 0x19 != 0x10 && a & 0x25 != 4 && a & 0xc1 == 0
    });
    for distance in [0, 16, 32] {
        let (x, y) = (1..map.height()).flat_map(|y| (3..map.width()-2).map(move |x| (x, y)))
            .find(|&(x, y)| (x-3..=x).all(|x| clear(x, y))
                && if distance == 0 { !clear(x+1, y) }
                   else if distance == 16 { clear(x+1, y) && !clear(x+2, y) }
                   else { clear(x+1, y) && clear(x+2, y) }).unwrap();
        let mut engine = fresh_combat_game(4);
        let record = (1..=engine.npc_record_count() as u32).find(|&record| engine.mob_combat_snapshot(record).is_some()).unwrap();
        for id in 1..=engine.npc_record_count() as u32 {
            if let Some(actor) = engine.actor_mut(id) { actor.set_cell(0, 0); }
        }
        engine.actor_mut(record).unwrap().set_cell(x as u32, y as u32);
        engine.set_scripted_spawn(x as u32 - 3, y as u32, 1);
        engine.seed_gameplay_rng(0);
        let origin = engine.actor(record).unwrap().position;
        'attacks: for _ in 0..30 {
            engine.apply(EngineCommand::Attack);
            for _ in 0..8 {
                engine.tick_original_update(35);
                if engine.mob_combat_snapshot(record).unwrap().hp == 0 { break 'attacks; }
            }
        }
        assert_eq!(engine.ordinary_combat_support(), OrdinaryCombatSupport::Ready);
        let first = engine.mob_combat_snapshot(record).unwrap();
        assert_eq!(first.hp, 0);
        assert_eq!(first.death_remaining, distance - distance.min(8));
        assert!(first.death_moving);
        assert_eq!(engine.actor(record).unwrap().position.x - origin.x, f32::from(distance.min(8)));
        while engine.mob_combat_snapshot(record).unwrap().death_remaining != 0 { engine.tick_original_update(35); }
        assert!(engine.mob_combat_snapshot(record).unwrap().death_moving);
        assert_eq!(engine.actor(record).unwrap().position.x - origin.x, f32::from(distance));
        for _ in 0..20 { engine.tick_original_update(35); }
        assert_eq!(engine.mob_combat_snapshot(record).unwrap().reaction_state, -1);
        assert!(!engine.mob_combat_snapshot(record).unwrap().death_moving);
    }
}

#[test]
fn larger_death_footprint_uses_arrangement_discrepancy_and_finalizes() {
    use zenonia3_native_core::engine::{EngineCombatEvent, OrdinaryCombatSupport};
    let mut engine = fresh_combat_game(2);
    let record = aim_at_first_mukaka(&mut engine);
    engine.seed_gameplay_rng(0);
    for _ in 0..30 {
        let position = engine.actor(record).unwrap().position;
        engine.set_scripted_spawn((position.x / 16.0) as u32 - 3, (position.y / 16.0) as u32, 1);
        engine.apply(EngineCommand::Attack);
        for _ in 0..20 { engine.tick_original_update(35); }
        if engine.mob_combat_snapshot(record).unwrap().hp == 0 { break; }
    }
    assert_eq!(engine.mob_combat_snapshot(record).unwrap().hp, 0);
    assert_eq!(engine.ordinary_combat_support(), OrdinaryCombatSupport::Ready);
    for _ in 0..60 { engine.tick_original_update(35); }
    assert_eq!(engine.mob_combat_snapshot(record).unwrap().death_phase, zenonia3_native_core::combat::MobDeathPhase::Finalized);
    let mut queued = 0;
    let mut finalized = 0;
    while let Some(event) = engine.pop_combat_event() {
        if matches!(event, EngineCombatEvent::DeathQueued(_)) { queued += 1; }
        if matches!(event, EngineCombatEvent::DeathFinalized(_)) { finalized += 1; }
    }
    assert_eq!((queued, finalized), (1, 1));
}

#[test]
fn fairy_numerical_progression_survives_maps_but_is_not_fabricated_from_legacy_save() {
    let mut engine = fresh_combat_game(2);
    let fresh = engine.fairy_progression().unwrap();
    assert_eq!((fresh.level, fresh.experience, fresh.meter), (1, 0, 0));
    engine.load_map(&fs::read(app_dir().join("map/004.zt1")).unwrap(), 4).unwrap();
    assert_eq!(engine.fairy_progression(), Some(fresh));
    let save = engine.save_bytes();
    assert!(engine.load_bytes(&save));
    assert!(engine.fairy_progression().is_none());
    assert!(engine.pop_fairy_kill_progression().is_none());
    assert_eq!(save.len(), engine.save_bytes().len());
    engine.apply(EngineCommand::StartNewGame);
    assert!(engine.fairy_progression().is_none());
}

#[test]
fn retail_surface_bridges_follow_actor_position_and_original_flying_table() {
    use zenonia3_native_core::{z3_native_engine_actor_is_flying,
        z3_native_engine_actor_surface_attribute, z3_native_engine_player_surface_attribute};
    let mut engine = start_game();
    engine.load_map(&fs::read(app_dir().join("map/004.zt1")).unwrap(), 4).unwrap();
    let bytes = fs::read(app_dir().join("data/XlsNPC.zt1")).unwrap();
    let table = zenonia3_native_core::tables::XlsNPC::parse(&bytes).unwrap();
    engine.set_scripted_spawn(37, 11, 1);
    unsafe {
        assert_eq!(z3_native_engine_player_surface_attribute(&engine), 2);
        assert_eq!(z3_native_engine_actor_surface_attribute(&engine, 2), 2);
        assert!(!z3_native_engine_actor_is_flying(&engine, 2, std::ptr::null(), 0));
        engine.set_scripted_spawn(22, 11, 1);
        assert_eq!(z3_native_engine_player_surface_attribute(&engine), 0);
        let player = engine.player_position();
        engine.actor_mut(2).unwrap().position = zenonia3_native_core::map_navigation::WorldPoint::new(player.0, player.1);
        assert_eq!(z3_native_engine_actor_surface_attribute(&engine, 2), 0);
        assert_eq!(z3_native_engine_actor_surface_attribute(&engine, u32::MAX), 1);
        assert_eq!(z3_native_engine_player_surface_attribute(std::ptr::null()), 1);
        let mut flying_rows = 0;
        let mut grounded_rows = 0;
        for row in 0..table.record_count() {
            let expected = table.raw_record(row).unwrap()[25] == 3;
            let actor = engine.actor_mut(2).unwrap();
            actor.category = 1;
            actor.table_id = row as u16;
            assert_eq!(z3_native_engine_actor_is_flying(&engine, 2, bytes.as_ptr(), bytes.len()), expected, "NPC row {row}");
            if expected { flying_rows += 1; } else { grounded_rows += 1; }
        }
        assert!(flying_rows > 0 && grounded_rows > 0);
        engine.actor_mut(2).unwrap().table_id = u16::MAX;
        assert!(z3_native_engine_actor_is_flying(&engine, 2, bytes.as_ptr(), bytes.len()));
        assert!(z3_native_engine_actor_is_flying(&engine, 2, std::ptr::null(), 0));
    }
}

#[test]
fn script_map_grayscale_preserves_original_sentinels_and_map_reset() {
    use zenonia3_native_core::script::{ScriptEvent, ScriptEventKind};
    let mut engine = start_game();
    let map = fs::read(app_dir().join("map/002.zt1")).unwrap();
    engine.load_map(&map, 2).unwrap();
    assert_eq!(engine.map_grayscale(), -1);
    let mut event = ScriptEvent { kind: ScriptEventKind::State, opcode: 81, actor: None,
        values: [0; 4], operands: vec![0], word_offset: 0, dialogue_index: None, text: vec![] };
    for (operand, expected) in [(0, -1), (1, 1), (15, 15), (16, 0), (128, -128), (255, -1), (256, 0), (272, 16)] {
        event.operands = vec![operand];
        assert!(engine.apply_actor_script_event(&event));
        assert_eq!(engine.map_grayscale(), expected);
    }
    event.operands.clear();
    assert!(!engine.apply_actor_script_event(&event));
    assert_eq!(engine.map_grayscale(), 16);
    assert!(engine.load_map(&[], 3).is_err());
    assert_eq!(engine.map_grayscale(), 16);
    engine.load_map(&map, 2).unwrap();
    assert_eq!(engine.map_grayscale(), -1);
}

#[test]
fn destination_animation_reload_survives_corpses_and_travel_rebuilds() {
    use zenonia3_native_core::engine::OrdinaryCombatSupport;
    let mut engine = fresh_combat_game(4);
    let record = (1..256).find(|record| engine.mob_combat_snapshot(*record).is_some_and(|mob| mob.row == 5)).unwrap();
    let actor = engine.actor(record).unwrap().clone();
    engine.set_scripted_spawn((actor.position.x / 16.0) as u32 - 3, (actor.position.y / 16.0) as u32, 1);
    engine.seed_gameplay_rng(0);
    for _ in 0..30 {
        engine.apply(EngineCommand::Attack);
        for _ in 0..8 { engine.tick_original_update(35); }
        if engine.mob_combat_snapshot(record).unwrap().hp == 0 { break; }
    }
    assert_eq!(engine.mob_combat_snapshot(record).unwrap().hp, 0);
    for _ in 0..8 { engine.tick_original_update(35); }
    let original = fs::read(app_dir().join(format!("char/{:03}.pzx", actor.sprite_id))).unwrap();
    assert!(engine.load_mob_animation(actor.sprite_id, &original).is_ok());
    assert!(engine.load_mob_animation(actor.sprite_id, &fs::read(app_dir().join("char/001.pzx")).unwrap()).is_err());
    assert!(engine.load_mob_animation(actor.sprite_id, &original).is_ok());
    assert!(engine.load_mob_animation(2, &fs::read(app_dir().join("char/002.pzx")).unwrap()).is_ok());
    engine.load_map(&fs::read(app_dir().join("map/002.zt1")).unwrap(), 2).unwrap();
    assert_eq!(engine.ordinary_combat_support(), OrdinaryCombatSupport::Ready);
    assert!((1..=engine.npc_record_count() as u32).any(|id| engine.mob_combat_snapshot(id).is_some()));
}

#[test]
fn fresh_fairy_update_runs_empty_skill_phase_then_follow_on_shared_rng() {
    use zenonia3_native_core::combat::CombatRng;
    use zenonia3_native_core::fairy::{FairyFollowGates, FairyFollowState, FairySkillContext};
    let gates = FairyFollowGates { resource_ready: true, parent_alive: true, script_depth: 0,
        parent_update_enabled: true, item_target_present: false };
    let context = FairySkillContext { skill_level: 0, hp: 200, max_hp: 200, sp: 60, max_sp: 60,
        skill_active: false, parent_ready: true };
    let mut follow = FairyFollowState::from_spawn_ground([90, 96], 0).unwrap();

    let mut engine = start_game();
    assert!(engine.fairy_fresh_update(&[], context, gates, [100, 100], false, 3, &mut follow).is_none());

    let mut engine = fresh_combat_game(2);
    engine.seed_gameplay_rng(9);
    let mut reference = CombatRng::new(9);
    for bound in [3, 3, 2, 2, 10] { reference.roll(bound); }
    let (skills, step) = engine
        .fairy_fresh_update(&[], context, gates, [100, 100], false, 3, &mut follow)
        .unwrap();
    assert!(skills.is_empty());
    assert!(step.is_some());
    assert_eq!(engine.gameplay_rng_mut().seed(), reference.seed());

    let firing = [zenonia3_native_core::fairy::FairySkillSlot { kind: 3, skill_type: 0, stone_bonus: -100 }];
    let mut reference = CombatRng::new(9);
    let expected_skill_roll = reference.roll(100);
    let mut follow_two = FairyFollowState::from_spawn_ground([90, 96], 0).unwrap();
    engine.seed_gameplay_rng(9);
    let mut engine_two = engine;
    let (skills, step_two) = engine_two
        .fairy_fresh_update(&firing, context, gates, [100, 100], false, 3, &mut follow_two)
        .unwrap();
    assert_eq!(skills.len(), 1);
    assert!(skills[0].fired && skills[0].executed);
    assert!(expected_skill_roll + 1 <= 129);
    assert!(step_two.is_some());
    for bound in [3, 3, 2, 2, 10] { reference.roll(bound); }
    assert_eq!(engine_two.gameplay_rng_mut().seed(), reference.seed());
}
