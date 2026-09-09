use std::fs;
use std::path::{Path, PathBuf};

use zenonia3_native_core::quests::{
    QuestCatalog, QuestConditionEvent, QuestProgression, QuestProgressionError, QuestRuntime,
    QuestScriptEvidence, QuestState, QuestType,
};
use zenonia3_native_core::script::ScriptProgram;
use zenonia3_native_core::tables::{StrQuestComplete, StrQuestDetail, StrQuestSum, XlsQUEST};

fn payload_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../build/evidence/guest-package/Payload/zenonia3.app")
}

fn data_dir() -> PathBuf {
    payload_dir().join("data")
}

fn read_data(name: &str) -> Vec<u8> {
    let path = data_dir().join(name);
    fs::read(&path).unwrap_or_else(|error| panic!("missing {}: {error}", path.display()))
}

fn catalog() -> QuestCatalog {
    let quests = XlsQUEST::parse(&read_data("XlsQUEST.zt1")).unwrap();
    let summaries = StrQuestSum::parse(&read_data("StrQuestSum.zt1")).unwrap();
    let details = StrQuestDetail::parse(&read_data("StrQuestDetail.zt1")).unwrap();
    let completions = StrQuestComplete::parse(&read_data("StrQuestComplete.zt1")).unwrap();
    QuestCatalog::from_tables(&quests, &summaries, &details, &completions).unwrap()
}

#[test]
fn destination_gate_uses_quest_started_state_not_completion() {
    let catalog = catalog();
    let bytes = read_data("XlsMap.zt1");
    let maps = zenonia3_native_core::tables::XlsMap::parse(&bytes).unwrap();
    let mut progression = QuestProgression::default();
    let (map, id) = (1..maps.record_count()).find_map(|map| {
        let id = maps.unknown_12(map)?;
        (id != 0 && catalog.get(id).is_some()).then_some((map as u16, id))
    }).unwrap();
    assert_eq!(progression.destination_quest_gate(&catalog, &maps, map), Some(true));
    let mut prerequisites = Vec::new();
    let mut parent = u16::from(catalog.get(id).unwrap().prerequisite_quest_id());
    while parent != 0 {
        assert!(prerequisites.len() < 140);
        prerequisites.push(parent);
        parent = u16::from(catalog.get(parent).unwrap().prerequisite_quest_id());
    }
    for prerequisite in prerequisites.into_iter().rev() {
        progression.start(&catalog, prerequisite).unwrap();
        progression.force_ready(&catalog, prerequisite).unwrap();
        progression.claim(&catalog, prerequisite).unwrap();
    }
    progression.start(&catalog, id).unwrap();
    assert_eq!(progression.destination_quest_gate(&catalog, &maps, map), Some(false));
    progression.force_ready(&catalog, id).unwrap();
    assert_eq!(progression.destination_quest_gate(&catalog, &maps, map), Some(false));
    progression.claim(&catalog, id).unwrap();
    assert_eq!(progression.destination_quest_gate(&catalog, &maps, map), Some(false));
    unsafe {
        use zenonia3_native_core::quests::z3_native_quests_map_gate;
        assert_eq!(z3_native_quests_map_gate(std::ptr::null(), bytes.as_ptr(), bytes.len(), map), -1);
        assert_eq!(z3_native_quests_map_gate(std::ptr::null(), bytes.as_ptr(), 1, map), -1);
        assert_eq!(z3_native_quests_map_gate(std::ptr::null(), bytes.as_ptr(), bytes.len(), u16::MAX), -1);
        let open = (1..maps.record_count()).find(|row| maps.unknown_12(*row) == Some(0)).unwrap();
        assert_eq!(z3_native_quests_map_gate(std::ptr::null(), bytes.as_ptr(), bytes.len(), open as u16), 0);
    }
}

#[test]
fn first_quest_scalar_claim_updates_both_states_once_and_selects_next_quest() {
    use zenonia3_native_core::quests::*;
    use zenonia3_native_core::engine::{NativeEngine, EngineCommand};
    let tables = ["XlsQUEST.zt1", "StrQuestSum.zt1", "StrQuestDetail.zt1", "StrQuestComplete.zt1"].map(read_data);
    unsafe {
        let session = z3_native_quests_create(tables[0].as_ptr(), tables[0].len(), tables[1].as_ptr(), tables[1].len(), tables[2].as_ptr(), tables[2].len(), tables[3].as_ptr(), tables[3].len());
        let mut engine = NativeEngine::new();
        let mut next = 0;
        assert_eq!(z3_native_quests_respond_to_offer(session, 1, 0), 1);
        assert!(!z3_native_quests_claim_scalar(session, &mut engine, 1, &mut next));
        assert!(z3_native_quests_condition_event(session, 5, 68, &mut next));
        assert!(!z3_native_quests_claim_scalar(session, &mut engine, 1, &mut next));
        engine.apply(EngineCommand::StartNewGame);
        assert!(engine.load_item_table(&read_data("XlsItem.zt1")));
        assert!(engine.initialize_player_inventory(&read_data("XlsDropItem.zt1"), 0));
        assert!(!z3_native_quests_claim_scalar(session, &mut engine, 1, std::ptr::null_mut()));
        assert_eq!(engine.player_reward_balances(), Some((0, 0)));
        assert!(z3_native_quests_claim_scalar(session, &mut engine, 1, &mut next));
        assert_eq!(next, 2);
        assert_eq!(engine.player_reward_balances(), Some((120, 120)));
        let saved = engine.save_bytes();
        assert!(!z3_native_quests_claim_scalar(session, &mut engine, 1, &mut next));
        assert_eq!(engine.save_bytes(), saved);
        assert_eq!(z3_native_quests_respond_to_offer(session, 2, 0), 1);
        assert!(z3_native_quests_condition_event(session, 5, 3, &mut next));
        assert_eq!(engine.player_inventory().unwrap().items.slot(97).unwrap().quantity(), 5);
        let before_full_bag = engine.save_bytes();
        while engine.add_consumable_quest_reward(772, 99, 0, 0) {}
        while engine.add_consumable_quest_reward(772, 1, 0, 0) {}
        let full_bag = engine.save_bytes();
        assert!(!z3_native_quests_claim_reward(session, &mut engine, 2, &mut next));
        assert_eq!(engine.save_bytes(), full_bag);
        let mut states = [0; 140];
        assert!(z3_native_quests_states(session, states.as_mut_ptr(), states.len()));
        assert_eq!(states[2], 2);
        assert!(engine.load_bytes(&before_full_bag));
        assert!(z3_native_quests_claim_reward(session, &mut engine, 2, &mut next));
        assert_eq!(next, 3);
        assert_eq!(engine.player_inventory().unwrap().items.slot(97).unwrap().quantity(), 15);
        let completed = engine.save_bytes();
        assert!(!z3_native_quests_claim_reward(session, &mut engine, 2, &mut next));
        assert_eq!(engine.save_bytes(), completed);
        let mut restored = NativeEngine::new();
        assert!(restored.load_item_table(&read_data("XlsItem.zt1")));
        assert!(restored.load_bytes(&completed));
        assert_eq!(restored.player_inventory(), engine.player_inventory());
        z3_native_quests_destroy(session);
    }
}

#[test]
fn claimed_rewards_preserve_retail_experience_money_and_item_fields() {
    let catalog = catalog();
    let table = XlsQUEST::parse(&read_data("XlsQUEST.zt1")).unwrap();
    let mut has_experience = false;
    let mut has_money = false;
    for definition in catalog.iter() {
        let row = definition.id() as usize;
        let reward = definition.reward();
        assert_eq!(Some(reward.experience_base()), table.unknown_11(row));
        assert_eq!(Some(reward.money_base()), table.unknown_12(row));
        has_experience |= reward.experience_base() != 0;
        has_money |= reward.money_base() != 0;
    }
    assert!(has_experience && has_money);
    let mut progression = QuestProgression::default();
    progression.start(&catalog, 1).unwrap();
    progression.dispatch_condition_event(&catalog, QuestConditionEvent::new(5, 68)).unwrap();
    let reward = progression.claim(&catalog, 1).unwrap();
    assert_eq!(&reward, catalog.get(1).unwrap().reward());
    assert_eq!(progression.state(1), QuestState::Completed);
    assert!(progression.claim(&catalog, 1).is_err());
}

#[test]
fn npc_dialogue_redirect_requires_indicator_and_different_turn_in() {
    use zenonia3_native_core::quests::{NpcQuestPhase, NpcQuestSelection};
    let catalog = catalog();
    let npcs = zenonia3_native_core::tables::XlsNPC::parse(&read_data("XlsNPC.zt1")).unwrap();
    let mut progression = QuestProgression::default();
    progression.start(&catalog, 1).unwrap();
    let other = catalog.iter().find(|quest| quest.id() != 0 && ![0, 68].contains(&quest.unknown().field_10)).unwrap().id();
    let before = progression.save_bytes();
    assert_eq!(progression.npc_dialogue_selection(&catalog, &npcs, 68, Some(other), 2), Some(NpcQuestSelection { quest_id: other, phase: NpcQuestPhase::Redirect }));
    for ready in [None, Some(0), Some(1), Some(u16::MAX)] {
        assert_eq!(progression.npc_dialogue_selection(&catalog, &npcs, 68, ready, 2), None);
    }
    assert_eq!(progression.npc_dialogue_selection(&catalog, &npcs, 68, Some(other), 1), None);
    assert_eq!(progression.npc_dialogue_selection(&catalog, &npcs, u16::MAX, Some(other), 2), None);
    assert_eq!(progression.save_bytes(), before);
}

#[test]
fn minimap_actor_bridge_filters_hidden_and_reloaded_actors() {
    use zenonia3_native_core::quests::*;
    use zenonia3_native_core::engine::NativeEngine;
    let tables = ["XlsQUEST.zt1", "StrQuestSum.zt1", "StrQuestDetail.zt1", "StrQuestComplete.zt1"].map(read_data);
    let npcs = read_data("XlsNPC.zt1");
    let mut engine = NativeEngine::new();
    engine.load_map(&fs::read(payload_dir().join("map/002.zt1")).unwrap(), 2).unwrap();
    let selector = (1..=engine.npc_record_count() as u32)
        .find(|selector| engine.npc(*selector).is_some_and(|npc| npc.table_id == 68)).unwrap();
    unsafe {
        let session = z3_native_quests_create(tables[0].as_ptr(), tables[0].len(), tables[1].as_ptr(), tables[1].len(), tables[2].as_ptr(), tables[2].len(), tables[3].as_ptr(), tables[3].len());
        assert!(!session.is_null());
        assert_eq!(z3_native_quests_respond_to_offer(session, 1, 0), 1);
        assert_eq!(z3_native_quests_actor_minimap_image(session, &engine, selector, npcs.as_ptr(), npcs.len(), 2), 13);
        engine.npc_mut(selector).unwrap().visible = false;
        assert_eq!(z3_native_quests_actor_minimap_image(session, &engine, selector, npcs.as_ptr(), npcs.len(), 2), -1);
        engine.npc_mut(selector).unwrap().visible = true;
        engine.npc_mut(selector).unwrap().runtime_layer = 0;
        assert_eq!(z3_native_quests_actor_minimap_image(session, &engine, selector, npcs.as_ptr(), npcs.len(), 2), -1);
        engine.npc_mut(selector).unwrap().runtime_layer = 2;
        assert_eq!(z3_native_quests_actor_minimap_image(session, &engine, selector, npcs.as_ptr(), npcs.len(), 2), 13);
        engine.load_map(&fs::read(payload_dir().join("map/001.zt1")).unwrap(), 1).unwrap();
        for selector in 1..=engine.npc_record_count() as u32 {
            let expected = engine.npc(selector).filter(|npc| npc.visible && (1..=2).contains(&npc.runtime_layer))
                .map_or(-1, |npc| z3_native_quests_minimap_image(session, npcs.as_ptr(), npcs.len(), npc.table_id, 2));
            assert_eq!(z3_native_quests_actor_minimap_image(session, &engine, selector, npcs.as_ptr(), npcs.len(), 2), expected);
        }
        assert_eq!(z3_native_quests_actor_minimap_image(session, &engine, u32::MAX, npcs.as_ptr(), npcs.len(), 2), -1);
        assert_eq!(z3_native_quests_actor_minimap_image(session, std::ptr::null(), selector, npcs.as_ptr(), npcs.len(), 2), -1);
        z3_native_quests_destroy(session);
    }
}

#[test]
fn npc_indicator_tracks_objectives_separately_from_dialogue_selection() {
    use zenonia3_native_core::quests::NpcQuestIndicator;
    use zenonia3_native_core::tables::XlsNPC;
    assert_eq!(NpcQuestIndicator::Available.minimap_game_ui_image_index(), 11);
    assert_eq!(NpcQuestIndicator::PendingTurnIn.minimap_game_ui_image_index(), 12);
    assert_eq!(NpcQuestIndicator::TalkObjective.minimap_game_ui_image_index(), 13);
    assert_eq!(NpcQuestIndicator::ReadyTurnIn.minimap_game_ui_image_index(), 13);
    let catalog = catalog();
    let npcs = XlsNPC::parse(&read_data("XlsNPC.zt1")).unwrap();
    let mut progression = QuestProgression::default();
    assert_eq!(progression.npc_quest_indicator(&catalog, &npcs, 3, 2), Some(NpcQuestIndicator::Available));
    assert_eq!(progression.npc_quest_indicator(&catalog, &npcs, 3, 0), None);
    assert_eq!(progression.npc_quest_indicator(&catalog, &npcs, 3, 1), None);
    assert_eq!(progression.npc_quest_indicator(&catalog, &npcs, u16::MAX, 2), None);
    progression.start(&catalog, 1).unwrap();
    assert_eq!(progression.npc_quest_indicator(&catalog, &npcs, 68, 2), Some(NpcQuestIndicator::TalkObjective));
    assert_eq!(progression.npc_quest(&catalog, &npcs, 68), None);
    let before = progression.save_bytes();
    assert_eq!(progression.npc_quest_indicator(&catalog, &npcs, 2, 2), None);
    assert_eq!(progression.save_bytes(), before);
    progression.dispatch_condition_event(&catalog, QuestConditionEvent::new(5, 68)).unwrap();
    assert_eq!(progression.npc_quest_indicator(&catalog, &npcs, 68, 2), Some(NpcQuestIndicator::ReadyTurnIn));
}

#[test]
fn retail_npc_quest_selection_distinguishes_offer_reminder_and_turn_in() {
    use zenonia3_native_core::quests::{NpcQuestPhase, NpcQuestSelection};
    use zenonia3_native_core::tables::XlsNPC;
    let catalog = catalog();
    let npcs = XlsNPC::parse(&read_data("XlsNPC.zt1")).unwrap();
    assert_eq!(npcs.quest_id(3, 0), Some(1));
    assert_eq!(npcs.quest_id(3, 6), None);
    assert_eq!(npcs.quest_id(npcs.record_count(), 0), None);
    let mut progression = QuestProgression::default();
    let selected = |phase| Some(NpcQuestSelection { quest_id: 1, phase });
    assert_eq!(progression.npc_quest(&catalog, &npcs, 3), selected(NpcQuestPhase::Offer));
    assert_eq!(progression.npc_quest(&catalog, &npcs, 68), None);
    progression.start(&catalog, 1).unwrap();
    assert_eq!(progression.npc_quest(&catalog, &npcs, 3), selected(NpcQuestPhase::Reminder));
    assert_eq!(progression.npc_quest(&catalog, &npcs, 2), None);
    assert_eq!(progression.dispatch_condition_event(&catalog, QuestConditionEvent::new(5, 3)).unwrap(), None);
    assert_eq!(progression.state(1), QuestState::Active);
    assert_eq!(progression.dispatch_condition_event(&catalog, QuestConditionEvent::new(5, 68)).unwrap(), Some(1));
    let ready_save = progression.save_bytes();
    assert_eq!(progression.dispatch_condition_event(&catalog, QuestConditionEvent::new(5, 68)).unwrap(), None);
    assert_eq!(progression.save_bytes(), ready_save);
    assert_eq!(catalog.get(1).unwrap().unknown().field_10, 68);
    assert_eq!(progression.npc_quest(&catalog, &npcs, 3), None);
    assert_eq!(progression.npc_quest(&catalog, &npcs, 68), selected(NpcQuestPhase::TurnIn));
    let saved = progression.save_bytes();
    let mut restored = QuestProgression::default();
    restored.restore_bytes(&catalog, &saved).unwrap();
    assert_eq!(restored.npc_quest(&catalog, &npcs, 68), selected(NpcQuestPhase::TurnIn));
    restored.claim(&catalog, 1).unwrap();
    assert_eq!(restored.npc_quest(&catalog, &npcs, 3), None);
    assert_eq!(restored.npc_quest(&catalog, &npcs, u16::MAX), None);
}

fn script(path: impl AsRef<Path>) -> ScriptProgram {
    let path = payload_dir().join(path);
    let bytes =
        fs::read(&path).unwrap_or_else(|error| panic!("missing {}: {error}", path.display()));
    ScriptProgram::parse_zt1(&bytes)
        .unwrap_or_else(|error| panic!("parse {}: {error}", path.display()))
}

#[test]
fn real_quest_tables_recover_definition_and_unknown_fields() {
    let quests = XlsQUEST::parse(&read_data("XlsQUEST.zt1")).unwrap();
    let summaries = StrQuestSum::parse(&read_data("StrQuestSum.zt1")).unwrap();
    let details = StrQuestDetail::parse(&read_data("StrQuestDetail.zt1")).unwrap();
    let completions = StrQuestComplete::parse(&read_data("StrQuestComplete.zt1")).unwrap();
    let catalog = QuestCatalog::from_tables(&quests, &summaries, &details, &completions).unwrap();

    assert_eq!(quests.record_count(), 138);
    assert_eq!(summaries.count(), 138);
    assert_eq!(details.count(), 138);
    assert_eq!(completions.count(), 138);
    assert_eq!(catalog.len(), 138);

    assert!(catalog.get(0).unwrap().text().summary().is_none());
    assert!(catalog.get(0).unwrap().text().detail().is_none());
    assert!(catalog.get(0).unwrap().text().complete().is_none());
    for id in 1..=137 {
        let text = catalog.get(id as u16).unwrap().text();
        assert_eq!(text.summary(), summaries.get(id - 1));
        assert_eq!(text.detail(), details.get(id - 1));
        assert_eq!(text.complete(), completions.get(id - 1));
    }

    let basic = catalog.get(1).unwrap();
    assert_eq!(basic.name(), b"Basic Training");
    assert_eq!(basic.quest_type(), QuestType::Main);
    assert_eq!(basic.next_quest_id(), 2);
    assert_eq!(basic.prerequisite_quest_id(), 0);
    assert_eq!(basic.condition().kind(), 5);
    assert_eq!(basic.condition().target_id(), 68);
    assert_eq!(basic.condition().required(), 1);
    assert_eq!(basic.text().summary_lossy().as_deref(), Some("Observe the inscriptions on the tombstone."));
    assert_eq!(
        basic.text().detail_lossy().as_deref(),
        Some("Father asked about the inscriptions. Runa will also join the fight.")
    );
    assert_eq!(
        basic.text().complete_lossy().as_deref(),
        Some("Writings of Lu... ")
    );

    let promise = catalog.get(2).unwrap();
    assert_eq!(promise.name(), b"Promise");
    assert_eq!(promise.text().summary(), Some(b"Return home.".as_slice()));
    assert_eq!(promise.text().detail(), Some(b"Report back to father.".as_slice()));
    assert_eq!(promise.text().complete(), Some(b"That was a piece of cake!".as_slice()));
    assert_eq!(promise.prerequisite_quest_id(), 1);
    assert_eq!(promise.condition().kind(), 5);
    assert_eq!(promise.condition().target_id(), 3);
    assert_eq!(promise.condition().required(), 1);
    assert_eq!(promise.reward().reward_type(), 0);
    assert_eq!(promise.reward().item_tid(), 772);
    assert_eq!(promise.reward().item_quantity(), 10);
    assert_eq!(promise.unknown().field_3, 65535);
    assert_eq!(promise.unknown().field_5, 255);
    assert_eq!(promise.unknown().field_9, 255);

    let vigilante = catalog.get(9).unwrap();
    assert_eq!(vigilante.condition().kind(), 4);
    assert_eq!(vigilante.condition().target_id(), 797);
    assert_eq!(vigilante.condition().required(), 5);
}

#[test]
fn real_quest_scripts_recover_state_write_commands() {
    let start = script("script/quest/072_S.zt1");
    let end = script("script/quest/072_E.zt1");
    let evidence = QuestScriptEvidence::from_programs(72, &start, &end);

    assert_eq!(evidence.quest_id(), 72);
    assert_eq!(evidence.start_commands(), 250);
    assert_eq!(evidence.end_commands(), 51);
    assert_eq!(evidence.start_state_writes().len(), 8);
    assert!(evidence.end_state_writes().is_empty());
    for (quest_id, state) in [
        (12, QuestState::Active),
        (21, QuestState::Active),
        (34, QuestState::Active),
        (43, QuestState::Active),
        (56, QuestState::Active),
        (65, QuestState::Active),
        (78, QuestState::Active),
        (87, QuestState::Active),
    ] {
        assert!(evidence
            .start_state_writes()
            .iter()
            .any(|write| write.quest_id() == quest_id && write.state() == state));
    }

    let start = script("script/quest/080_S.zt1");
    let end = script("script/quest/080_E.zt1");
    let evidence = QuestScriptEvidence::from_programs(80, &start, &end);
    assert_eq!(evidence.start_state_writes().len(), 8);
    assert!(evidence
        .start_state_writes()
        .iter()
        .all(|write| write.state() == QuestState::Ready && write.raw_state() == 2));
}

#[test]
fn every_real_quest_script_has_start_and_end_programs() {
    let file_count = fs::read_dir(payload_dir().join("script/quest"))
        .unwrap()
        .filter_map(Result::ok)
        .filter(|entry| entry.path().extension().and_then(|value| value.to_str()) == Some("zt1"))
        .count();
    assert_eq!(file_count, 272);
    for quest_id in 1..=137 {
        if quest_id == 78 {
            continue;
        }
        let start = script(format!("script/quest/{quest_id:03}_S.zt1"));
        let end = script(format!("script/quest/{quest_id:03}_E.zt1"));
        assert_eq!(start.instructions().len(), start.declared_count() as usize);
        assert_eq!(end.instructions().len(), end.declared_count() as usize);
        assert_eq!(start.instructions().last().unwrap().opcode(), 0);
        assert_eq!(end.instructions().last().unwrap().opcode(), 0);
    }
}

#[test]
fn progression_reproduces_active_ready_completed_and_prerequisite_states() {
    let catalog = catalog();
    let mut progression = QuestProgression::default();

    assert_eq!(progression.state(1), QuestState::Inactive);
    progression.start(&catalog, 2).unwrap_err();
    assert_eq!(
        progression.start(&catalog, 2),
        Err(QuestProgressionError::PrerequisiteIncomplete {
            quest_id: 2,
            prerequisite_id: 1,
        })
    );

    progression.start(&catalog, 1).unwrap();
    assert_eq!(progression.state(1), QuestState::Active);
    assert_eq!(
        progression.apply_event(&catalog, 1, QuestConditionEvent::new(99, 68)),
        Ok(false)
    );
    assert_eq!(
        progression.apply_event(&catalog, 1, QuestConditionEvent::new(5, 68)),
        Ok(true)
    );
    assert_eq!(progression.state(1), QuestState::Ready);
    progression.claim(&catalog, 1).unwrap();
    assert_eq!(progression.state(1), QuestState::Completed);
    assert!(progression.slots().iter().all(Option::is_none));
    assert_eq!(progression.start(&catalog, 1), Err(QuestProgressionError::AlreadyTracked(1)));

    progression.start(&catalog, 2).unwrap();
    progression
        .apply_event(&catalog, 2, QuestConditionEvent::new(5, 3))
        .unwrap();
    assert_eq!(progression.state(2), QuestState::Ready);
    let flags = progression.script_state_bytes();
    assert_eq!((flags[0], flags[1], flags[2], flags[139]), (255, 3, 2, 255));
    let reward = progression.claim(&catalog, 2).unwrap();
    assert_eq!(reward.item_tid(), 772);
    assert_eq!(reward.item_quantity(), 10);
    assert_eq!(progression.state(2), QuestState::Completed);
    assert_eq!(progression.script_state_bytes()[2], 3);
    assert!(progression.slots().iter().all(Option::is_none));
}

#[test]
fn runtime_caps_real_multi_count_condition_and_force_ready() {
    let catalog = catalog();
    let vigilante = catalog.get(9).unwrap();
    let mut runtime = QuestRuntime::new(vigilante);
    assert!(runtime.start());
    assert_eq!(runtime.state(), QuestState::Active);
    assert!(runtime.apply_event(vigilante, QuestConditionEvent::with_amount(4, 797, 4)));
    assert_eq!(runtime.current(), 4);
    assert_eq!(runtime.state(), QuestState::Active);
    assert!(runtime.apply_event(vigilante, QuestConditionEvent::with_amount(4, 797, 4)));
    assert_eq!(runtime.current(), 5);
    assert_eq!(runtime.state(), QuestState::Ready);
    assert_eq!(runtime.claim(), Some(QuestState::Completed));

    let mut forced = QuestRuntime::new(vigilante);
    assert!(forced.start());
    assert!(forced.force_ready(vigilante));
    assert_eq!(forced.current(), 5);
    assert_eq!(forced.state(), QuestState::Ready);
}

#[test]
fn completed_quest_history_does_not_exhaust_active_slots() {
    let catalog = catalog();
    let mut progression = QuestProgression::default();
    let mut completed = Vec::new();
    for _ in 0..catalog.len() {
        let mut advanced = false;
        for quest in catalog.iter() {
            let id = quest.id();
            if progression.state(id) != QuestState::Inactive || progression.start(&catalog, id).is_err() {
                continue;
            }
            progression.force_ready(&catalog, id).unwrap();
            progression.claim(&catalog, id).unwrap();
            completed.push(id);
            assert!(progression.slots().iter().all(Option::is_none));
            advanced = true;
        }
        if !advanced { break; }
    }
    assert!(completed.len() > zenonia3_native_core::quests::QUEST_SLOT_COUNT);
    for id in completed {
        assert_eq!(progression.state(id), QuestState::Completed);
    }
}

#[test]
fn first_map_actor_reveal_tracks_real_quest_progression() {
    use zenonia3_native_core::script::{DialogueTable, ScriptPlayer, ScriptPause};
    use zenonia3_native_core::engine::NativeEngine;
    let catalog = catalog();
    let mut progression = QuestProgression::default();
    for expected_visible in [false, true, true, false] {
        let program = script("script/map/001_001.zt1");
        let dialogue = DialogueTable::parse_any(&fs::read(payload_dir().join("script/output_dlg.dlg")).unwrap()).unwrap();
        let mut player = ScriptPlayer::new(program, dialogue);
        let mut engine = NativeEngine::new();
        engine.load_map(&fs::read(payload_dir().join("map/002.zt1")).unwrap(), 2).unwrap();
        engine.set_scripted_spawn(0, 29, 3);
        engine.load_exit_destination(0, &fs::read(payload_dir().join("map/001.zt1")).unwrap(), 1).unwrap();
        assert_eq!(engine.player_position(), (648.0, 376.0));
        assert!(matches!(player.advance_with_quests(&progression, 100).unwrap(), ScriptPause::End));
        player.consume_host_events(|event| engine.apply_npc_script_event(event));
        assert_eq!(engine.npc(1).unwrap().visible, expected_visible);
        if expected_visible {
            assert_eq!(engine.npc(1).unwrap().table_id, 3);
            assert_eq!(engine.npc(1).unwrap().position, zenonia3_native_core::map_navigation::WorldPoint::new(552.0, 280.0));
        }
        match progression.state(2) {
            QuestState::Inactive => {
                progression.start(&catalog, 1).unwrap();
                assert!(progression.apply_event(&catalog, 1, QuestConditionEvent::new(5, 68)).unwrap());
                progression.claim(&catalog, 1).unwrap();
                progression.start(&catalog, 2).unwrap();
            }
            QuestState::Active => {
                use zenonia3_native_core::quests::*;
                let tables = ["XlsQUEST.zt1", "StrQuestSum.zt1", "StrQuestDetail.zt1", "StrQuestComplete.zt1"].map(read_data);
                let npcs = read_data("XlsNPC.zt1");
                let saved = progression.save_bytes();
                engine.set_scripted_spawn(34, 18, 0);
                unsafe {
                    let session = z3_native_quests_create(tables[0].as_ptr(), tables[0].len(), tables[1].as_ptr(), tables[1].len(), tables[2].as_ptr(), tables[2].len(), tables[3].as_ptr(), tables[3].len());
                    assert!(!session.is_null());
                    assert!(z3_native_quests_load(session, saved.as_ptr(), saved.len()));
                    let mut npc_id = 0;
                    assert!(zenonia3_native_core::z3_native_engine_facing_npc_base_cell(&engine, u8::MAX, &mut npc_id));
                    assert_eq!(npc_id, 3);
                    let mut quest_id = 0;
                    assert_eq!(z3_native_quests_talk(session, npcs.as_ptr(), npcs.len(), npc_id, 2, &mut quest_id), 3);
                    assert_eq!(quest_id, 2);
                    z3_native_quests_destroy(session);
                }
                assert!(progression.apply_event(&catalog, 2, QuestConditionEvent::new(5, 3)).unwrap());
            }
            QuestState::Ready => { progression.claim(&catalog, 2).unwrap(); }
            QuestState::Completed => {}
            state => panic!("unexpected quest state {state:?}"),
        }
    }
}

#[test]
fn original_reset_and_map_start_triggers_use_signed_inactive_state() {
    use zenonia3_native_core::tables::XlsGameData;
    let game_data = XlsGameData::parse(&read_data("XlsGameData.zt1")).unwrap();
    let catalog = catalog();
    let mut progression = QuestProgression::default();
    assert_eq!(progression.script_state_bytes(), [255; 140]);
    assert_eq!(QuestState::from(255), QuestState::Inactive);
    assert_eq!(QuestState::from(0), QuestState::Unknown(0));
    assert_eq!(progression.map_start_quest(&catalog, &game_data, 1), None);
    assert_eq!(progression.map_start_quest(&catalog, &game_data, 2), Some(1));
    assert_eq!(progression.map_start_quest(&catalog, &game_data, 4), None);
    progression.start(&catalog, 1).unwrap();
    assert_eq!(progression.map_start_quest(&catalog, &game_data, 2), None);
    progression.force_ready(&catalog, 1).unwrap();
    progression.claim(&catalog, 1).unwrap();
    progression.start(&catalog, 2).unwrap();
    progression.force_ready(&catalog, 2).unwrap();
    progression.claim(&catalog, 2).unwrap();
    assert_eq!(progression.map_start_quest(&catalog, &game_data, 4), Some(3));
    progression.start(&catalog, 3).unwrap();
    assert_eq!(progression.map_start_quest(&catalog, &game_data, 4), None);
}

#[test]
fn native_quest_save_preserves_slots_history_and_rejects_corruption_transactionally() {
    let catalog = catalog();
    let mut progression = QuestProgression::default();
    progression.start(&catalog, 1).unwrap();
    progression.apply_event(&catalog, 1, QuestConditionEvent::new(5, 68)).unwrap();
    progression.claim(&catalog, 1).unwrap();
    progression.start(&catalog, 2).unwrap();
    let active = progression.save_bytes();
    let mut restored = QuestProgression::default();
    restored.restore_bytes(&catalog, &active).unwrap();
    assert_eq!(restored, progression);
    progression.apply_event(&catalog, 2, QuestConditionEvent::new(5, 3)).unwrap();
    let ready = progression.save_bytes();
    restored.restore_bytes(&catalog, &ready).unwrap();
    assert_eq!(restored, progression);
    assert_eq!(restored.script_state_bytes()[2], 2);
    let mut corruptions = Vec::new();
    for length in 0..ready.len() {
        corruptions.push(ready[..length].to_vec());
    }
    for (index, value) in [(4, 2), (8, 255), (14, 3), (15, 255), (48, 2)] {
        let mut bytes = ready.clone();
        bytes[index] = value;
        corruptions.push(bytes);
    }
    let mut duplicate = ready.clone();
    duplicate[16..20].copy_from_slice(&ready[12..16]);
    corruptions.push(duplicate);
    let mut trailing = ready.clone();
    trailing.push(0);
    corruptions.push(trailing);
    for bytes in corruptions {
        assert_eq!(restored.restore_bytes(&catalog, &bytes), Err(QuestProgressionError::InvalidSave));
        assert_eq!(restored, progression);
    }
}

#[test]
fn c_npc_condition_event_selects_turn_in_after_talking_to_target() {
    use zenonia3_native_core::quests::*;
    let tables = ["XlsQUEST.zt1", "StrQuestSum.zt1", "StrQuestDetail.zt1", "StrQuestComplete.zt1"].map(read_data);
    let npcs = read_data("XlsNPC.zt1");
    unsafe {
        let session = z3_native_quests_create(tables[0].as_ptr(), tables[0].len(), tables[1].as_ptr(), tables[1].len(), tables[2].as_ptr(), tables[2].len(), tables[3].as_ptr(), tables[3].len());
        assert!(!session.is_null());
        assert_eq!(z3_native_quests_respond_to_offer(session, 1, 0), 1);
        assert_eq!(z3_native_quests_minimap_image(session, npcs.as_ptr(), npcs.len(), 68, 2), 13);
        assert_eq!(z3_native_quests_minimap_image(session, npcs.as_ptr(), npcs.len(), 68, 1), -1);
        assert_eq!(z3_native_quests_minimap_image(session, npcs.as_ptr(), 1, 68, 2), -1);
        assert_eq!(z3_native_quests_minimap_image(session, std::ptr::null(), 0, 68, 2), -1);
        assert_eq!(z3_native_quests_minimap_image(std::ptr::null(), npcs.as_ptr(), npcs.len(), 68, 2), -1);
        let mut id = 999;
        assert!(!z3_native_quests_condition_event(std::ptr::null_mut(), 5, 68, &mut id));
        assert_eq!(id, 0);
        assert!(!z3_native_quests_condition_event(session, 5, 68, std::ptr::null_mut()));
        assert!(z3_native_quests_condition_event(session, 5, 3, &mut id));
        assert_eq!(id, 0);
        assert_eq!(z3_native_quests_npc_selection(session, npcs.as_ptr(), npcs.len(), 3, &mut id), 2);
        assert_eq!(id, 1);
        assert_eq!(z3_native_quests_talk(session, npcs.as_ptr(), 1, 68, 2, &mut id), -1);
        assert_eq!(z3_native_quests_talk(session, npcs.as_ptr(), npcs.len(), u16::MAX, 2, &mut id), -1);
        assert_eq!(z3_native_quests_talk(session, npcs.as_ptr(), npcs.len(), 68, 2, std::ptr::null_mut()), -1);
        assert_eq!(z3_native_quests_npc_selection(session, npcs.as_ptr(), npcs.len(), 3, &mut id), 2);
        let mut engine = zenonia3_native_core::engine::NativeEngine::new();
        engine.load_map(&fs::read(payload_dir().join("map/002.zt1")).unwrap(), 2).unwrap();
        engine.set_scripted_spawn(38, 11, 0);
        let mut npc_id = 0;
        assert_eq!(engine.player_runtime_layer(), 2);
        assert!(zenonia3_native_core::z3_native_engine_facing_npc_base_cell(&engine, u8::MAX, &mut npc_id));
        assert_eq!(npc_id, 68);
        assert!(!zenonia3_native_core::z3_native_engine_facing_npc_base_cell(&engine, 1, &mut npc_id));
        assert!(zenonia3_native_core::z3_native_engine_facing_npc_base_cell(&engine, u8::MAX, &mut npc_id));
        assert_eq!(z3_native_quests_talk(session, npcs.as_ptr(), npcs.len(), npc_id, 2, &mut id), 3);
        assert_eq!(id, 1);
        assert_eq!(z3_native_quests_npc_selection(session, npcs.as_ptr(), npcs.len(), 68, &mut id), 3);
        assert_eq!(id, 1);
        assert!(z3_native_quests_condition_event(session, 5, 68, &mut id));
        assert_eq!(id, 0);
        z3_native_quests_destroy(session);
    }
}

#[test]
fn c_quest_session_restores_progression_and_checks_output_capacity() {
    use zenonia3_native_core::quests::*;
    let tables = ["XlsQUEST.zt1", "StrQuestSum.zt1", "StrQuestDetail.zt1", "StrQuestComplete.zt1"].map(read_data);
    let catalog = catalog();
    let mut progression = QuestProgression::default();
    progression.start(&catalog, 1).unwrap();
    progression.apply_event(&catalog, 1, QuestConditionEvent::new(5, 68)).unwrap();
    progression.claim(&catalog, 1).unwrap();
    progression.start(&catalog, 2).unwrap();
    let saved = progression.save_bytes();
    unsafe {
        let session = z3_native_quests_create(tables[0].as_ptr(), tables[0].len(), tables[1].as_ptr(), tables[1].len(), tables[2].as_ptr(), tables[2].len(), tables[3].as_ptr(), tables[3].len());
        assert!(!session.is_null());
        for field in 0..4 {
            let quest = catalog.get(1).unwrap();
            let expected = match field {
                0 => quest.name(),
                1 => quest.text().summary().unwrap(),
                2 => quest.text().detail().unwrap(),
                _ => quest.text().complete().unwrap(),
            };
            let length = z3_native_quests_text(session, 1, field, std::ptr::null_mut(), 0);
            assert_eq!(length, expected.len());
            let mut text = vec![99; length + 1];
            if length > 0 {
                z3_native_quests_text(session, 1, field, text.as_mut_ptr(), length - 1);
                assert!(text.iter().all(|byte| *byte == 99));
            }
            z3_native_quests_text(session, 1, field, text.as_mut_ptr(), length);
            assert_eq!(&text[..length], expected);
            assert_eq!(text[length], 99);
        }
        let game_data = read_data("XlsGameData.zt1");
        let initial_length = z3_native_quests_save(session, std::ptr::null_mut(), 0);
        let mut initial = vec![0; initial_length];
        z3_native_quests_save(session, initial.as_mut_ptr(), initial_length);
        let npcs = read_data("XlsNPC.zt1");
        for (npc, expected) in [(3, 1), (68, 0), (u16::MAX, 0)] {
            let mut id = 999;
            assert_eq!(z3_native_quests_npc_selection(session, npcs.as_ptr(), npcs.len(), npc, &mut id), expected);
            assert_eq!(id, if expected == 1 { 1 } else { 0 });
        }
        let mut id = 999;
        assert_eq!(z3_native_quests_npc_selection(session, npcs.as_ptr(), 1, 3, &mut id), 0);
        assert_eq!(id, 0);
        assert_eq!(z3_native_quests_npc_selection(session, std::ptr::null(), 0, 3, &mut id), 0);
        assert_eq!(z3_native_quests_npc_selection(session, npcs.as_ptr(), npcs.len(), 3, std::ptr::null_mut()), 0);
        assert_eq!(z3_native_quests_npc_selection(std::ptr::null(), npcs.as_ptr(), npcs.len(), 3, &mut id), 0);
        for (map, expected) in [(0, 0), (1, 0), (2, 1), (4, 0), (258, 0)] {
            assert_eq!(z3_native_quests_map_start(session, game_data.as_ptr(), game_data.len(), map), expected);
        }
        assert_eq!(z3_native_quests_map_start(session, game_data.as_ptr(), 1, 2), 0);
        assert_eq!(z3_native_quests_map_start(session, std::ptr::null(), 0, 2), 0);
        let mut after_query = vec![0; initial_length];
        z3_native_quests_save(session, after_query.as_mut_ptr(), initial_length);
        assert_eq!(initial, after_query);
        assert!(z3_native_quests_load(session, saved.as_ptr(), saved.len()));
        assert_eq!(z3_native_quests_map_start(session, game_data.as_ptr(), game_data.len(), 2), 0);
        let mut states = [99; 142];
        assert!(!z3_native_quests_states(session, states.as_mut_ptr(), 139));
        assert_eq!(states, [99; 142]);
        assert!(z3_native_quests_states(session, states.as_mut_ptr(), 140));
        assert_eq!(&states[..140], &progression.script_state_bytes());
        assert_eq!(&states[140..], &[99, 99]);
        assert!(!z3_native_quests_load(session, saved.as_ptr(), saved.len() - 1));
        let length = z3_native_quests_save(session, std::ptr::null_mut(), 0);
        let mut output = vec![99; length + 1];
        assert_eq!(z3_native_quests_save(session, output.as_mut_ptr(), length - 1), length);
        assert!(output.iter().all(|byte| *byte == 99));
        assert_eq!(z3_native_quests_save(session, output.as_mut_ptr(), length), length);
        assert_eq!(&output[..length], &saved);
        assert_eq!(output[length], 99);
        z3_native_quests_destroy(session);
    }
}

#[test]
fn original_offer_callback_distinguishes_main_dismissal_and_optional_decline() {
    let catalog = catalog();
    let mut progression = QuestProgression::default();
    assert_eq!(catalog.get(1).unwrap().quest_type(), QuestType::Main);
    assert_eq!(progression.respond_to_offer(&catalog, 1, 1), Ok(true));
    assert_eq!(progression.state(1), QuestState::Active);
    let before = progression.clone();
    assert!(progression.respond_to_offer(&catalog, 1, 0).is_err());
    assert_eq!(progression, before);
    let optional = catalog.iter().find(|quest| quest.quest_type() != QuestType::Main && quest.prerequisite_quest_id() == 0).unwrap();
    assert_eq!(progression.respond_to_offer(&catalog, optional.id(), 1), Ok(false));
    assert_eq!(progression, before);
    assert_eq!(progression.respond_to_offer(&catalog, optional.id(), 0), Ok(true));
    assert_eq!(progression.state(optional.id()), QuestState::Active);
}

#[test]
fn third_quest_requests_original_story_maps_and_arrival_cells() {
    let program = script("script/quest/003_S.zt1");
    let transitions: Vec<_> = program.instructions().iter().enumerate().filter_map(|(index, instruction)| instruction.map_transition().map(|request| (index, request))).collect();
    assert_eq!(transitions, [(347, (185, 16, 10, 0)), (466, (3, 30, 23, 0)), (612, (4, 24, 8, 0))]);
    for (_, (map, _, _, _)) in transitions {
        assert!(payload_dir().join(format!("map/{map:03}.zt1")).exists());
    }
}

#[test]
fn quest_panel_formatter_preserves_retail_colors_order_and_reward_separators() {
    use zenonia3_native_core::quests::QuestDisplayReward;
    use zenonia3_native_core::tables::{StrCODE, XlsNPC};
    let catalog = catalog();
    let code = StrCODE::parse(&read_data("StrCODE.zt1")).unwrap();
    let npcs = XlsNPC::parse(&read_data("XlsNPC.zt1")).unwrap();
    let quest = catalog.get(1).unwrap();
    assert_eq!(quest.offer_body(&code, &npcs).unwrap(), b"!cFFFF00Observe the inscriptions on the tombstone.!N!c00FF00Complete NPC:Tombstone!N!cFFFFFFFather asked about the inscriptions. Runa will also join the fight.!N!N");
    assert_eq!(quest.completion_body(&code, QuestDisplayReward { item_name: None, experience: 120, money: 120 }).unwrap(), b"!cFFFFFFWritings of Lu... !N!N!cFFFFFF[Reward]!N!c00FF00EXP:120!cFFFFFF!N!cFFD700Reward:120gold");
    let empty = quest.completion_body(&code, QuestDisplayReward { item_name: None, experience: 0, money: 0 }).unwrap();
    assert_eq!(empty, b"!cFFFFFFWritings of Lu... !N!N!cFFFFFF[Reward]!N");
    let money = quest.completion_body(&code, QuestDisplayReward { item_name: None, experience: 0, money: 321 }).unwrap();
    assert!(money.ends_with(b"[Reward]!N!cFFD700Reward:321gold"));
    let adjusted = quest.completion_body(&code, QuestDisplayReward { item_name: None, experience: 180, money: 240 }).unwrap();
    assert!(adjusted.ends_with(b"!c00FF00EXP:180!cFFFFFF!N!cFFD700Reward:240gold"));
    let no_npc = catalog.iter().find(|quest| quest.unknown().field_10 == 0).unwrap();
    let body = no_npc.offer_body(&code, &npcs).unwrap();
    assert!(!String::from_utf8_lossy(&body).contains("Complete NPC:"));
    for kind in [0, 1] {
        let fixture;
        let quest = if kind == 0 {
            catalog.iter().find(|quest| quest.reward().reward_type() == kind && (quest.reward().item_quantity() as i8) > 0).unwrap()
        } else {
            use std::io::Write;
            let raw = read_data("XlsQUEST.zt1");
            let table = XlsQUEST::parse(&raw).unwrap();
            let mut bytes = zenonia3_native_core::Zt1Table::parse(&raw).unwrap().bytes().to_vec();
            let row = 10 + table.column_count() as usize + table.record_size() as usize;
            bytes[row + table.table().column_offsets()[13]] = 1;
            bytes[row + table.table().column_offsets()[15]] = 3;
            let mut encoder = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
            encoder.write_all(&bytes).unwrap();
            let compressed = encoder.finish().unwrap();
            let mut packed = ((compressed.len() + 8) as u32).to_le_bytes().to_vec();
            packed.extend_from_slice(&(bytes.len() as u32).to_le_bytes());
            packed.extend(compressed);
            fixture = QuestCatalog::from_tables(&XlsQUEST::parse(&packed).unwrap(), &StrQuestSum::parse(&read_data("StrQuestSum.zt1")).unwrap(), &StrQuestDetail::parse(&read_data("StrQuestDetail.zt1")).unwrap(), &StrQuestComplete::parse(&read_data("StrQuestComplete.zt1")).unwrap()).unwrap();
            fixture.get(1).unwrap()
        };
        let reward = QuestDisplayReward { item_name: Some(b"Resolved %s item"), experience: 5, money: 7 };
        let body = String::from_utf8(quest.completion_body(&code, reward).unwrap()).unwrap();
        let quantity = quest.reward().item_quantity();
        let line = if kind == 0 { format!("Resolved %s item x{quantity}") } else { format!("Skill Point:{quantity}") };
        assert!(body.ends_with(&format!("!cFFFFFF{line}!cFFFFFF!N!c00FF00EXP:5!cFFFFFF!N!cFFD700Reward:7gold")));
        if kind == 0 {
            assert!(quest.completion_body(&code, QuestDisplayReward { item_name: None, ..reward }).is_none());
        }
    }
}

#[test]
fn quest_panel_c_api_validates_inputs_and_never_partially_copies() {
    use zenonia3_native_core::quests::*;
    let tables = ["XlsQUEST.zt1", "StrQuestSum.zt1", "StrQuestDetail.zt1", "StrQuestComplete.zt1"].map(read_data);
    let code = read_data("StrCODE.zt1");
    let npcs = read_data("XlsNPC.zt1");
    unsafe {
        let session = z3_native_quests_create(tables[0].as_ptr(), tables[0].len(), tables[1].as_ptr(), tables[1].len(), tables[2].as_ptr(), tables[2].len(), tables[3].as_ptr(), tables[3].len());
        assert!(!session.is_null());
        assert_eq!(z3_native_quests_type(std::ptr::null(), 1), -1);
        assert_eq!(z3_native_quests_type(session, u16::MAX), -1);
        for quest in catalog().iter() {
            assert_eq!(z3_native_quests_type(session, quest.id()), i32::from(quest.quest_type().raw()));
        }
        let length = z3_native_quests_format_body(session, 1, 0, code.as_ptr(), code.len(), npcs.as_ptr(), npcs.len(), std::ptr::null(), 0, 0, 0, std::ptr::null_mut(), 0);
        assert!(length > 0);
        let mut output = vec![0xa5; length + 1];
        assert_eq!(z3_native_quests_format_body(session, 1, 0, code.as_ptr(), code.len(), npcs.as_ptr(), npcs.len(), std::ptr::null(), 0, 0, 0, output.as_mut_ptr(), length - 1), length);
        assert!(output.iter().all(|byte| *byte == 0xa5));
        for (id, phase, code_len, npc_len) in [(u16::MAX, 0, code.len(), npcs.len()), (1, 1, code.len(), npcs.len()), (1, 0, 1, npcs.len()), (1, 0, code.len(), 1)] {
            assert_eq!(z3_native_quests_format_body(session, id, phase, code.as_ptr(), code_len, npcs.as_ptr(), npc_len, std::ptr::null(), 0, 0, 0, output.as_mut_ptr(), output.len()), 0);
            assert!(output.iter().all(|byte| *byte == 0xa5));
        }
        assert_eq!(z3_native_quests_format_body(session, 1, 0, code.as_ptr(), code.len(), npcs.as_ptr(), npcs.len(), std::ptr::null(), 0, 0, 0, output.as_mut_ptr(), length), length);
        assert_eq!(&output[..length], b"!cFFFF00Observe the inscriptions on the tombstone.!N!c00FF00Complete NPC:Tombstone!N!cFFFFFFFather asked about the inscriptions. Runa will also join the fight.!N!N");
        assert_eq!(output[length], 0xa5);
        assert!(z3_native_quests_format_body(session, 1, 2, code.as_ptr(), code.len(), std::ptr::null(), 0, std::ptr::null(), 0, 120, 120, std::ptr::null_mut(), 0) > 0);
        z3_native_quests_destroy(session);
    }
}

#[test]
fn ordinary_completion_resolves_authored_item_name_and_original_mode_scalars() {
    let catalog = catalog();
    let code = zenonia3_native_core::tables::StrCODE::parse(&read_data("StrCODE.zt1")).unwrap();
    let items = zenonia3_native_core::tables::XlsItem::parse(&read_data("XlsItem.zt1")).unwrap();
    let balance_data = zenonia3_native_core::Zt1Table::parse(&fs::read(payload_dir().join("XlsBalance.zt1")).unwrap()).unwrap();
    let balance = zenonia3_native_core::GxlTable::parse(balance_data.bytes()).unwrap();
    let first = catalog.get(1).unwrap();
    assert_eq!(first.effective_scalar_rewards(0, None), Some((120, 120)));
    assert_eq!(first.effective_scalar_rewards(1, None), None);
    assert_eq!(first.effective_scalar_rewards(1, Some(&balance)), Some((960, 360)));
    assert_eq!(first.effective_scalar_rewards(2, Some(&balance)), Some((120, 120)));
    assert!(first.ordinary_completion_body(&code, &items).unwrap().ends_with(b"!c00FF00EXP:120!cFFFFFF!N!cFFD700Reward:120gold"));
    let second = catalog.get(2).unwrap();
    assert_eq!(items.name(772), Some(b"Potion of Stamina(S)".as_slice()));
    let body = String::from_utf8(second.ordinary_completion_body(&code, &items).unwrap()).unwrap();
    assert!(body.contains("!cFFFFFFPotion of Stamina(S) x10!cFFFFFF!N!c00FF00EXP:"));
    assert!(!body.contains("%d"));
    assert!(catalog.get(9).unwrap().ordinary_completion_body(&code, &items).is_none());
    for quest in catalog.iter().filter(|quest| quest.reward().reward_type() == 0) {
        let item = zenonia3_native_core::inventory::ItemCatalog::new(&items).definition(quest.reward().item_tid() as i16);
        if item.is_some_and(|item| item.item_category() != Some(2)) {
            assert!(quest.ordinary_completion_body(&code, &items).is_none());
        }
    }
}

#[test]
fn completion_query_uses_fresh_provenance_without_combat_readiness() {
    use zenonia3_native_core::quests::*;
    use zenonia3_native_core::engine::{EngineCommand, NativeEngine, OrdinaryCombatSupport};
    let tables = ["XlsQUEST.zt1", "StrQuestSum.zt1", "StrQuestDetail.zt1", "StrQuestComplete.zt1"].map(read_data);
    let code = read_data("StrCODE.zt1");
    let items = read_data("XlsItem.zt1");
    unsafe {
        let session = z3_native_quests_create(tables[0].as_ptr(), tables[0].len(), tables[1].as_ptr(), tables[1].len(), tables[2].as_ptr(), tables[2].len(), tables[3].as_ptr(), tables[3].len());
        assert!(!session.is_null());
        let query = |engine: &NativeEngine, output: *mut u8, capacity| {
            z3_native_quests_format_ordinary_completion(session, engine, 2, code.as_ptr(), code.len(), items.as_ptr(), items.len(), output, capacity)
        };
        let mut engine = NativeEngine::new();
        let mut untouched = [0xA5; 8];
        assert_eq!(query(&engine, untouched.as_mut_ptr(), untouched.len()), 0);
        engine.apply(EngineCommand::StartNewGame);
        assert!(engine.fresh_normal_combat_eligible());
        assert_eq!(query(&engine, untouched.as_mut_ptr(), untouched.len()), 0);
        assert!(engine.load_item_table(&items));
        assert!(engine.initialize_player_inventory(&read_data("XlsDropItem.zt1"), 0));
        assert!(engine.load_player_stat_tables(&read_data("XlsPCNew.zt1"), &read_data("XlsPCStatUp.zt1")));
        assert!(engine.initialize_player_resources(0));
        assert_ne!(engine.ordinary_combat_support(), OrdinaryCombatSupport::Ready);
        let before = engine.save_bytes();
        let length = query(&engine, std::ptr::null_mut(), 0);
        assert!(length > untouched.len());
        assert_eq!(query(&engine, untouched.as_mut_ptr(), untouched.len()), length);
        assert_eq!(untouched, [0xA5; 8]);
        let mut output = vec![0; length];
        assert_eq!(query(&engine, output.as_mut_ptr(), output.len()), length);
        assert!(String::from_utf8(output).unwrap().contains("Potion of Stamina(S) x10"));
        assert_eq!(engine.save_bytes(), before);
        z3_native_quests_destroy(session);
    }
}
