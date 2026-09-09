use std::fs;
use std::path::{Path, PathBuf};

use zenonia3_native_core::combat::{
    ActionClip, AnimationCursor, CharacterCombatState, ObjectCombatState, PlayerCombatState,
    CMV_CHARACTER_DEAD_BODY_OFFSET, CMV_CHARACTER_HP_OFFSET, CMV_CHARACTER_MOVING_COUNT_OFFSET,
    CMV_CHARACTER_SP_OFFSET, CMV_OBJECT_ACTION_OFFSET, CMV_OBJECT_ALIVE_OFFSET,
    CMV_OBJECT_DEAD_BODY_OFFSET, CMV_OBJECT_TYPE_OFFSET, CMV_PLAYER_COMBO_OFFSET,
};
use zenonia3_native_core::tables::XlsPCAction;
use zenonia3_native_core::PzaResource;

fn data_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../build/evidence/guest-package/Payload/zenonia3.app/data")
}

fn pc_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../build/evidence/guest-package/Payload/zenonia3.app/pc")
}

fn read_data(name: &str) -> Vec<u8> {
    let path = data_dir().join(name);
    fs::read(&path).unwrap_or_else(|error| panic!("missing {path:?}: {error}"))
}

fn read_pc(name: &str) -> Vec<u8> {
    let path = pc_dir().join(name);
    fs::read(&path).unwrap_or_else(|error| panic!("missing {path:?}: {error}"))
}

#[test]
fn object_state_matches_armv7_liveness_dead_body_and_battle_class_checks() {
    let mut object = ObjectCombatState::new(0, -2, 0);
    assert!(object.is_alive());
    assert!(object.is_dead_body());
    assert!(object.is_battle_object());

    object.set_dead_body_state(1);
    assert!(!object.is_dead_body());
    object.kill_myself();
    assert!(!object.is_alive());

    for object_type in [0, 1, 4, 5, 12] {
        assert!(ObjectCombatState::new(object_type, 1, 1).is_battle_object());
    }
    for object_type in [-1, 2, 3, 6] {
        assert!(!ObjectCombatState::new(object_type, 1, 1).is_battle_object());
    }

    assert_eq!(CMV_OBJECT_TYPE_OFFSET, 0x04);
    assert_eq!(CMV_OBJECT_ACTION_OFFSET, 0x10);
    assert_eq!(CMV_OBJECT_DEAD_BODY_OFFSET, 0x20);
    assert_eq!(CMV_OBJECT_ALIVE_OFFSET, 0x24);
}

#[test]
fn character_hp_sp_and_dead_body_state_follow_recovered_limits() {
    let mut character = CharacterCombatState::new(1, 100, 50);
    assert_eq!(character.hp(), 100);
    assert_eq!(character.set_hp(120), 100);
    assert_eq!(character.set_hp(-4), 0);
    assert!(!character.is_alive());
    character.set_hp(40);
    assert!(character.is_alive());

    assert_eq!(character.set_sp(60), 50);
    assert_eq!(character.set_sp(-1), 0);
    assert_eq!(character.add_sp(11), 11);
    assert_eq!(character.full_sp(), 50);

    character.set_dead_body_state(-1);
    assert!(!character.is_dead_body());
    character.set_dead_body_state(0);
    assert!(character.is_dead_body());
    character.set_dead_body_state(1);
    assert!(character.is_dead_body());
    character.kill_myself();
    assert_eq!(character.hp(), 0);
    assert!(!character.object_is_alive());

    assert_eq!(character.critical_add_percent(), 100);
    assert_eq!(character.weapon_default_hit_rate(), 0);
    assert_eq!(CMV_CHARACTER_HP_OFFSET, 0x4f8);
    assert_eq!(CMV_CHARACTER_SP_OFFSET, 0x500);
    assert_eq!(CMV_CHARACTER_DEAD_BODY_OFFSET, 0x688);
    assert_eq!(CMV_CHARACTER_MOVING_COUNT_OFFSET, 0x4db);
}

#[test]
fn no_attack_status_ids_match_armv7_calls() {
    let mut character = CharacterCombatState::new(1, 20, 10);
    assert!(!character.is_do_not_attack_status());
    for status_id in [3, 4, 0, 0x23, 0x20, 0x21] {
        character.set_status(status_id, true);
        assert!(character.is_do_not_attack_status());
        character.set_status(status_id, false);
    }

    let mut object_type_zero = CharacterCombatState::new(0, 20, 10);
    object_type_zero.set_status(3, true);
    assert!(!object_type_zero.is_do_not_attack_status());
}

#[test]
fn animation_cursor_wraps_and_reads_real_pza_frames() {
    let action_table = XlsPCAction::parse(&read_data("XlsPCAction.zt1")).unwrap();
    let pza = PzaResource::parse(&read_pc("000.pza")).unwrap();
    let clip = ActionClip::from_resources(&action_table, 0, &pza, 0).unwrap();
    assert_eq!(clip.action_table_row(), 0);
    assert_eq!(clip.pza_action_index(), 0);
    assert_eq!(clip.action_type(), 2);
    assert_eq!(clip.sound_id(), 2);
    assert_eq!(clip.frame_count(), 4);

    let mut cursor = AnimationCursor::new();
    assert_eq!(clip.frame_for(&cursor).unwrap().image_index(), 14);
    assert_eq!(clip.frame_for(&cursor).unwrap().dx(), 0);
    assert_eq!(clip.frame_for(&cursor).unwrap().dy(), 0);
    assert_eq!(cursor.advance(clip.frame_count()), 1);
    assert_eq!(clip.frame_for(&cursor).unwrap().image_index(), 15);
    assert_eq!(cursor.advance(clip.frame_count()), 2);
    assert_eq!(clip.frame_for(&cursor).unwrap().image_index(), 16);
    assert_eq!(cursor.advance(clip.frame_count()), 3);
    assert_eq!(clip.frame_for(&cursor).unwrap().image_index(), 17);
    assert_eq!(cursor.advance(clip.frame_count()), 0);
    assert_eq!(clip.frame_for(&cursor).unwrap().image_index(), 14);
    assert_eq!(cursor.advance(0), 0);
}

#[test]
fn action_table_row_two_and_pza_action_two_are_stable_real_data() {
    let action_table = XlsPCAction::parse(&read_data("XlsPCAction.zt1")).unwrap();
    let pza = PzaResource::parse(&read_pc("000.pza")).unwrap();
    let clip = ActionClip::from_resources(&action_table, 2, &pza, 2).unwrap();
    assert_eq!(clip.action_type(), 7);
    assert_eq!(clip.sound_id(), 3);
    assert_eq!(clip.frame_count(), 4);
    assert_eq!(clip.frame(0).unwrap().image_index(), 0);
    assert_eq!(clip.frame(1).unwrap().image_index(), 1);
    assert_eq!(clip.frame(2).unwrap().image_index(), 2);
    assert_eq!(clip.frame(3).unwrap().image_index(), 3);
}

#[test]
fn player_combo_comparisons_match_recovered_predicates() {
    let character = CharacterCombatState::new(0, 100, 30);
    let mut player = PlayerCombatState::new(character, 4);
    player.set_combo_index(3);
    assert!(!player.is_final_combo());
    player.set_combo_index(4);
    assert!(player.is_final_combo());

    player.set_combo_difference(2);
    assert!(player.is_last_basic_combo(2));
    assert!(!player.is_last_basic_combo(3));
    assert!(!player.is_final_combo_range(2));
    assert!(player.is_final_combo_range(3));
    assert!(player.is_alive());
    assert_eq!(CMV_PLAYER_COMBO_OFFSET, 0xce0);
}

#[test]
fn original_class_base_stats_and_level_rounding() {
    use zenonia3_native_core::tables::XlsPCNew;
    let table = XlsPCNew::parse(&fs::read(data_dir().join("XlsPCNew.zt1")).unwrap()).unwrap();
    let bases = [[12, 6, 10, 8], [10, 12, 6, 8], [5, 12, 6, 13], [6, 5, 10, 15]];
    let divisors = [[1, 2, 1, 2], [1, 1, 2, 2], [2, 1, 2, 1], [2, 2, 1, 1]];
    for class in 0..4 {
        assert_eq!(table.base_stats(class), Some(bases[class]));
        for attribute in 0..4 {
            assert_eq!(table.base_stat_growth(class, attribute, 1, 1), Some(0));
            assert_eq!(table.base_stat_growth(class, attribute, 1, 2), Some(1));
            let third = if divisors[class][attribute] == 1 { 1 } else { 0 };
            assert_eq!(table.base_stat_growth(class, attribute, 2, 3), Some(third));
            let incremental: u16 = (1..99).map(|level| table.base_stat_growth(class, attribute, level, level + 1).unwrap()).sum();
            assert_eq!(table.base_stat_growth(class, attribute, 1, 99), Some(incremental));
        }
    }
    assert_eq!(table.base_stats(4), None);
    assert_eq!(table.base_stat_growth(0, 4, 1, 2), None);
    assert_eq!(table.base_stat_growth(4, 0, 1, 2), None);
    assert_eq!(table.base_stat_growth(0, 0, 0, 1), None);
    assert_eq!(table.base_stat_growth(0, 0, 3, 2), None);
}

#[test]
fn original_experience_curve_and_level_cap() {
    use zenonia3_native_core::combat::player_experience_threshold;
    for (level, expected) in [(1, 200), (5, 1000), (6, 1320), (10, 2600), (30, 24000), (98, 646800)] {
        assert_eq!(player_experience_threshold(level), expected);
    }
    assert_eq!(player_experience_threshold(0), 200);
    assert_eq!(player_experience_threshold(i32::MIN), 200);
    assert_eq!(player_experience_threshold(99), 646800);
    assert_eq!(player_experience_threshold(i32::MAX), 646800);
    for level in 1..99i32 {
        let square = i64::from(level * level);
        let high = (square * -2004318071i64) >> 32;
        let quotient = (high + square) >> 4;
        let original = i64::from(level) * (200 + 20 * quotient);
        assert_eq!(i64::from(player_experience_threshold(level)), original);
    }
}

#[test]
fn experience_rollover_preserves_strict_boundary_and_remainder() {
    use zenonia3_native_core::combat::{player_experience_rollover, player_experience_threshold};
    assert_eq!(player_experience_rollover(1, 200), Some((1, 200)));
    assert_eq!(player_experience_rollover(1, 201), Some((2, 1)));
    assert_eq!(player_experience_rollover(1, 600), Some((2, 400)));
    assert_eq!(player_experience_rollover(1, 601), Some((3, 1)));
    assert_eq!(player_experience_rollover(98, 646801), Some((99, 1)));
    assert_eq!(player_experience_rollover(99, u32::MAX), Some((99, u32::MAX)));
    assert_eq!(player_experience_rollover(0, 201), None);
    assert_eq!(player_experience_rollover(100, 201), None);
    let total: u32 = (1..99).map(player_experience_threshold).sum();
    assert_eq!(player_experience_rollover(1, total + 123), Some((99, 123)));
}

#[test]
fn class_resource_bases_use_original_coefficients() {
    use zenonia3_native_core::combat::class_resource_base;
    use zenonia3_native_core::tables::{XlsPCNew, XlsPCStatUp};
    let initial = XlsPCNew::parse(&fs::read(data_dir().join("XlsPCNew.zt1")).unwrap()).unwrap();
    let growth = XlsPCStatUp::parse(&fs::read(data_dir().join("XlsPCStatUp.zt1")).unwrap()).unwrap();
    for (class, expected) in [(0, (600, 112)), (1, (336, 128)), (2, (312, 234)), (3, (480, 300))] {
        let attributes = initial.base_stats(class).unwrap().map(i32::from);
        assert_eq!(class_resource_base(class, attributes, &growth), Some(expected));
    }
    assert_eq!(class_resource_base(0, [999, 999, 11, 9], &growth), Some((660, 126)));
    assert_eq!(class_resource_base(3, [0, 0, 0, 0], &growth), Some((0, 0)));
    assert_eq!(class_resource_base(4, [1; 4], &growth), None);
}

#[test]
fn resource_modifiers_preserve_signed_rounding_and_bank_order() {
    use zenonia3_native_core::combat::{resource_stat_total, stat_percent_adjust};
    assert_eq!(stat_percent_adjust(1, 1, true), 1);
    assert_eq!(stat_percent_adjust(1, -1, true), -1);
    assert_eq!(stat_percent_adjust(1, -1, false), 0);
    assert_eq!(stat_percent_adjust(199, -1, true), -1);
    assert_eq!(stat_percent_adjust(0, 100, true), 0);
    assert_eq!(stat_percent_adjust(100, 0, true), 0);
    assert_eq!(stat_percent_adjust(65536, 65536, true), 1);
    assert_eq!(resource_stat_total(600, [10, 5, 20, -2], 3, true), 651);
    assert_eq!(resource_stat_total(600, [10, 5, 20, -2], 3, false), 643);
    assert_eq!(resource_stat_total(112, [0; 4], 0, true), 112);
}

#[test]
fn equipment_modifier_records_preserve_signed_fields_and_slot_order() {
    use zenonia3_native_core::inventory::{ItemInstance, ItemStatModifier, ITEM_RECORD_SIZE};
    let mut raw = [0u8; ITEM_RECORD_SIZE];
    raw[12..].copy_from_slice(&[20, 0, 88, 2, 21, 1, 251, 255, 36, 2, 1, 0, 255, 255, 255, 255]);
    let item = ItemInstance::from_raw(raw);
    assert_eq!(item.stat_modifiers(), [
        ItemStatModifier { stat: 20, bank: 0, value: 600 },
        ItemStatModifier { stat: 21, bank: 1, value: -5 },
        ItemStatModifier { stat: 36, bank: 2, value: 1 },
        ItemStatModifier { stat: -1, bank: -1, value: -1 },
    ]);
    assert_eq!(item.into_raw(), raw);
    assert!(ItemInstance::empty().stat_modifiers().iter().all(|modifier| modifier.stat == -1));
}

#[test]
fn equipment_primary_bonuses_precede_resource_conversion() {
    use zenonia3_native_core::combat::class_resources_with_modifiers;
    use zenonia3_native_core::inventory::ItemStatModifier;
    use zenonia3_native_core::tables::XlsPCStatUp;
    let table = XlsPCStatUp::parse(&fs::read(data_dir().join("XlsPCStatUp.zt1")).unwrap()).unwrap();
    let modifiers = [
        ItemStatModifier { stat: 36, bank: 0, value: 1 },
        ItemStatModifier { stat: 2, bank: 1, value: 10 },
        ItemStatModifier { stat: 20, bank: 0, value: 10 },
        ItemStatModifier { stat: 20, bank: 1, value: 10 },
        ItemStatModifier { stat: 21, bank: 3, value: -10 },
        ItemStatModifier { stat: -1, bank: -1, value: -1 },
    ];
    assert_eq!(class_resources_with_modifiers(0, [12, 6, 10, 8], &table, &modifiers), Some((803, 114)));
    let reversed = modifiers.into_iter().rev().collect::<Vec<_>>();
    assert_eq!(class_resources_with_modifiers(0, [12, 6, 10, 8], &table, &reversed), Some((803, 114)));
    assert_eq!(class_resources_with_modifiers(0, [12, 6, 10, 8], &table, &[]), Some((600, 112)));
    assert_eq!(class_resources_with_modifiers(0, [0; 4], &table, &[ItemStatModifier { stat: 20, bank: 4, value: 1 }]), None);
}

#[test]
fn equipment_lookup_uses_inventory_indices_and_empty_sentinels() {
    use zenonia3_native_core::inventory::{ItemInstance, ItemInventory};
    let mut inventory = ItemInventory::new();
    let mut sword = ItemInstance::empty();
    sword.set_item_id(0);
    let mut bag_item = ItemInstance::empty();
    bag_item.set_item_id(46);
    *inventory.slot_mut(7).unwrap() = sword;
    *inventory.slot_mut(8).unwrap() = bag_item;
    let mut equipment = [-1; 10];
    equipment[0] = 7;
    assert_eq!(inventory.equipped_item(&equipment, 0).unwrap().item_id(), 0);
    assert!(inventory.equipped_item(&equipment, 1).is_none());
    assert!(inventory.equipped_item(&equipment, 10).is_none());
    equipment[0] = 384;
    assert!(inventory.equipped_item(&equipment, 0).is_none());
    equipment[0] = 9;
    assert!(inventory.equipped_item(&equipment, 0).is_none());
    assert_eq!(inventory.slot(8).unwrap().item_id(), 46);
}

#[test]
fn broken_and_inactive_equipment_contributes_no_modifiers() {
    use zenonia3_native_core::inventory::{ItemCatalog, ItemInventory, ItemInstance};
    use zenonia3_native_core::tables::XlsItem;
    let table = XlsItem::parse(&fs::read(data_dir().join("XlsItem.zt1")).unwrap()).unwrap();
    let catalog = ItemCatalog::new(&table);
    assert!(catalog.definition(0).unwrap().max_durability().unwrap() > 0);
    let mut inventory = ItemInventory::new();
    let mut item = ItemInstance::empty();
    item.set_item_id(0);
    item.set_raw_byte(4, 1);
    item.set_durability(1);
    *inventory.slot_mut(7).unwrap() = item;
    let mut equipment = [-1; 10];
    equipment[0] = 7;
    assert_eq!(inventory.equipped_modifiers(&equipment, &catalog).unwrap().len(), 4);
    inventory.slot_mut(7).unwrap().set_durability(0);
    assert!(inventory.equipped_modifiers(&equipment, &catalog).unwrap().is_empty());
    inventory.slot_mut(7).unwrap().set_durability(1);
    inventory.slot_mut(7).unwrap().set_raw_byte(4, 0);
    assert!(inventory.equipped_modifiers(&equipment, &catalog).unwrap().is_empty());
    equipment[0] = 384;
    assert!(inventory.equipped_modifiers(&equipment, &catalog).is_none());
}

#[test]
fn equipped_resource_bonus_disappears_when_weapon_breaks() {
    use zenonia3_native_core::combat::class_resources_with_modifiers;
    use zenonia3_native_core::inventory::{ItemCatalog, ItemInventory, ItemInstance};
    use zenonia3_native_core::tables::{XlsItem, XlsPCStatUp};
    let items = XlsItem::parse(&fs::read(data_dir().join("XlsItem.zt1")).unwrap()).unwrap();
    let growth = XlsPCStatUp::parse(&fs::read(data_dir().join("XlsPCStatUp.zt1")).unwrap()).unwrap();
    let catalog = ItemCatalog::new(&items);
    let mut inventory = ItemInventory::new();
    let mut weapon = ItemInstance::empty();
    weapon.set_item_id(0);
    weapon.set_raw_byte(4, 1);
    weapon.set_durability(10);
    weapon.set_raw_byte(12, 2);
    weapon.set_raw_byte(13, 0);
    weapon.set_raw_byte(14, 2);
    weapon.set_raw_byte(15, 0);
    *inventory.slot_mut(7).unwrap() = weapon;
    let mut equipment = [-1; 10];
    equipment[0] = 7;
    let modifiers = inventory.equipped_modifiers(&equipment, &catalog).unwrap();
    assert_eq!(class_resources_with_modifiers(0, [12, 6, 10, 8], &growth, &modifiers), Some((720, 112)));
    inventory.slot_mut(7).unwrap().set_durability(0);
    let modifiers = inventory.equipped_modifiers(&equipment, &catalog).unwrap();
    assert_eq!(class_resources_with_modifiers(0, [12, 6, 10, 8], &growth, &modifiers), Some((600, 112)));
    inventory.slot_mut(7).unwrap().set_durability(10);
    equipment[0] = -1;
    let modifiers = inventory.equipped_modifiers(&equipment, &catalog).unwrap();
    assert_eq!(class_resources_with_modifiers(0, [12, 6, 10, 8], &growth, &modifiers), Some((600, 112)));
}

#[test]
fn retail_reward_stack_lookup_respects_quantity_capacity_and_slot_window() {
    use zenonia3_native_core::inventory::{ItemCatalog, ItemInventory, ItemInstance};
    use zenonia3_native_core::tables::XlsItem;
    let table = XlsItem::parse(&fs::read(data_dir().join("XlsItem.zt1")).unwrap()).unwrap();
    let catalog = ItemCatalog::new(&table);
    assert_eq!(catalog.definition(772).unwrap().is_stackable(), Some(true));
    let mut inventory = ItemInventory::new();
    let mut potion = ItemInstance::empty();
    potion.set_item_id(772);
    potion.set_quantity(99);
    *inventory.slot_mut(145).unwrap() = potion;
    potion.set_quantity(95);
    *inventory.slot_mut(146).unwrap() = potion;
    potion.set_quantity(0);
    *inventory.slot_mut(144).unwrap() = potion;
    assert_eq!(inventory.first_free_slot_in(144..147), Some(144));
    assert_eq!(inventory.stack_target_in(772, 144..147, &catalog), Some(146));
    assert_eq!(inventory.slot_mut(146).unwrap().add_quantity(10), 99);
    assert_eq!(inventory.stack_target_in(772, 144..147, &catalog), None);
    assert_eq!(inventory.slot_mut(146).unwrap().add_quantity(-100), 0);
    assert_eq!(inventory.first_free_slot_in(145..147), Some(146));
    assert_eq!(inventory.first_free_slot_in(384..385), None);
    assert_eq!(inventory.stack_target_in(-1, 0..384, &catalog), None);
    assert_eq!(inventory.stack_target_in(0, 0..384, &catalog), None);
    potion.set_quantity(i32::MAX);
    assert_eq!(potion.quantity(), 99);
    assert_eq!(potion.add_quantity(i32::MAX), 0);
    assert_eq!(potion.item_id(), 772);
}

#[test]
fn retail_item_initialization_preserves_potion_effect_and_weapon_base_modifier() {
    use zenonia3_native_core::inventory::{ItemCatalog, ItemInstance, ItemStatModifier};
    use zenonia3_native_core::tables::XlsItem;
    let table = XlsItem::parse(&fs::read(data_dir().join("XlsItem.zt1")).unwrap()).unwrap();
    let catalog = ItemCatalog::new(&table);
    let potion = ItemInstance::from_definition(&catalog.definition(772).unwrap(), 10).unwrap();
    assert_eq!(potion.raw(), &[4, 3, 0, 0, 10, 255, 0, 0, 0, 0, 0, 0, 22, 0, 200, 0, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255]);
    let sword = ItemInstance::from_definition(&catalog.definition(0).unwrap(), 1).unwrap();
    assert_eq!(sword.durability(), 12);
    assert_eq!(sword.durability_limit(), 12);
    assert_eq!(&sword.raw()[10..12], &[1, 0]);
    assert_eq!(sword.stat_modifiers()[0], ItemStatModifier { stat: 4, bank: 0, value: 9 });
    for row in 0..catalog.record_count() {
        let definition = catalog.definition(row as i16).unwrap();
        let item = ItemInstance::from_definition(&definition, 150).unwrap();
        assert_eq!(item.quantity(), 99);
        assert_eq!(item.item_id(), row as i16);
        if table.unknown_13(row) == Some(255) {
            assert_eq!(&item.raw()[12..], &[255; 16]);
        }
    }
}

#[test]
fn retail_bag_insertion_splits_stacks_and_preserves_inventory_when_full() {
    use zenonia3_native_core::inventory::{ItemCatalog, ItemInstance, ItemInventory};
    use zenonia3_native_core::tables::XlsItem;
    let table = XlsItem::parse(&fs::read(data_dir().join("XlsItem.zt1")).unwrap()).unwrap();
    let catalog = ItemCatalog::new(&table);
    let mut inventory = ItemInventory::new();
    assert_eq!(inventory.bag_slots(2), Some(96..114));
    assert_eq!(inventory.bag_slots(6), None);
    let make = |id, count| ItemInstance::from_definition(&catalog.definition(id).unwrap(), count).unwrap();
    assert_eq!(inventory.insert_in_bag(make(772, 95), &catalog), Some(96));
    assert_eq!(inventory.insert_in_bag(make(772, 10), &catalog), Some(97));
    assert_eq!(inventory.slot(96).unwrap().quantity(), 99);
    assert_eq!(inventory.slot(97).unwrap().quantity(), 6);
    assert_eq!(inventory.slot(97).unwrap().stat_modifiers()[0].value, 200);
    assert_eq!(inventory.insert_in_bag(make(792, 2), &catalog), None);
    assert_eq!(inventory.insert_in_bag(make(792, 1), &catalog), Some(144));
    assert_eq!(inventory.insert_in_bag(make(792, 1), &catalog), Some(145));
    assert_eq!(inventory.slot(144).unwrap().quantity(), 1);
    assert_eq!(inventory.slot(145).unwrap().quantity(), 1);
    for slot in 98..114 { *inventory.slot_mut(slot).unwrap() = make(788, 99); }
    inventory.slot_mut(97).unwrap().set_quantity(98);
    let before = inventory.clone();
    assert_eq!(inventory.insert_in_bag(make(772, 10), &catalog), None);
    assert_eq!(inventory, before);
    assert_eq!(inventory.slot(114).unwrap().quantity(), 0);
}

#[test]
fn original_new_game_loadouts_bind_class_weapon_and_starting_potions() {
    use zenonia3_native_core::inventory::{ItemCatalog, PlayerInventory};
    use zenonia3_native_core::tables::{XlsItem, XlsDropItem};
    let table = XlsItem::parse(&fs::read(data_dir().join("XlsItem.zt1")).unwrap()).unwrap();
    let drops = XlsDropItem::parse(&fs::read(data_dir().join("XlsDropItem.zt1")).unwrap()).unwrap();
    let catalog = ItemCatalog::new(&table);
    for (class, weapon) in [(0, 0), (1, 46), (2, 92), (3, 138)] {
        let state = PlayerInventory::new_game(&catalog, &drops, class).unwrap();
        assert_eq!(state.equipment, [0, -1, -1, -1, -1, -1, -1, -1, -1, -1]);
        assert_eq!(state.items.slot(0).unwrap().item_id(), weapon);
        assert_eq!(state.items.occupied_count(), 9);
        for (slot, id, count) in [(96, 788, 2), (97, 772, 5), (98, 868, 1), (99, 931, 2), (144, 792, 1), (145, 793, 1), (146, 794, 1), (147, 795, 1)] {
            let item = state.items.slot(slot).unwrap();
            assert_eq!((item.item_id(), item.quantity()), (id, count));
        }
        assert_eq!(state.items.slot(99).unwrap().raw_byte(5), Some(0));
        assert_eq!(state.potion_quick_slot, 97);
    }
    assert!(PlayerInventory::new_game(&catalog, &drops, 4).is_none());
}

#[test]
fn player_inventory_save_preserves_records_and_rejects_corrupt_references() {
    use zenonia3_native_core::inventory::{ItemCatalog, PlayerInventory, INVENTORY_ITEM_BYTES};
    use zenonia3_native_core::tables::{XlsItem, XlsDropItem};
    let table = XlsItem::parse(&fs::read(data_dir().join("XlsItem.zt1")).unwrap()).unwrap();
    let drops = XlsDropItem::parse(&fs::read(data_dir().join("XlsDropItem.zt1")).unwrap()).unwrap();
    let catalog = ItemCatalog::new(&table);
    let state = PlayerInventory::new_game(&catalog, &drops, 0).unwrap();
    let saved = state.save_bytes();
    assert_eq!(PlayerInventory::from_save(&saved, &catalog), Some(state.clone()));
    for length in 0..saved.len() { assert!(PlayerInventory::from_save(&saved[..length], &catalog).is_none()); }
    let mut extended = saved.clone();
    extended.push(0);
    assert!(PlayerInventory::from_save(&extended, &catalog).is_none());
    for (offset, value) in [(6, 49), (12 + 4, 100), (12 + INVENTORY_ITEM_BYTES, 96), (12 + INVENTORY_ITEM_BYTES + 41, 255)] {
        let mut bad = saved.clone();
        bad[offset] = value;
        assert!(PlayerInventory::from_save(&bad, &catalog).is_none());
        let end = bad.len() - 4;
        let checksum = bad[..end].iter().fold(2166136261u32, |hash, byte| (hash ^ u32::from(*byte)).wrapping_mul(16777619));
        bad[end..].copy_from_slice(&checksum.to_le_bytes());
        assert!(PlayerInventory::from_save(&bad, &catalog).is_none());
    }
}


#[test]
fn resource_cap_updates_clamp_without_resetting_combat_or_refilling() {
    use zenonia3_native_core::combat::CharacterCombatState;
    let mut state = CharacterCombatState::new(0, 600, 112);
    state.set_hp(500);
    state.set_sp(70);
    state.set_action_id(9);
    state.set_status(4, true);
    state.set_dead_body_state(2);
    state.advance_moving_count(5);
    assert!(state.update_resource_caps(660, 126));
    assert_eq!((state.hp(), state.sp()), (500, 70));
    assert_eq!(state.action_id(), 9);
    assert!(state.status_active(4));
    assert_eq!(state.dead_body_state(), 2);
    assert_eq!(state.moving_cursor().frame(), 1);
    assert!(state.update_resource_caps(400, 50));
    assert_eq!((state.hp(), state.sp()), (400, 50));
    let before = state.clone();
    assert!(!state.update_resource_caps(-1, 50));
    assert!(!state.update_resource_caps(400, -1));
    assert!(!state.damage(-1));
    assert!(!state.spend_sp(-1));
    assert!(!state.spend_sp(51));
    assert_eq!(state, before);
    assert!(state.damage(i32::MAX));
    assert!(state.spend_sp(50));
    assert_eq!((state.hp(), state.sp()), (0, 0));
}

fn combat_balance() -> zenonia3_native_core::GxlTable {
    let bytes = fs::read(data_dir().parent().unwrap().join("XlsBalance.zt1")).unwrap();
    let expanded = zenonia3_native_core::Zt1Table::parse(&bytes).unwrap();
    zenonia3_native_core::GxlTable::parse(expanded.bytes()).unwrap()
}

#[test]
fn original_rng_vectors_bounds_and_modulo_bias() {
    use zenonia3_native_core::combat::CombatRng;
    let mut rng = CombatRng::new(1);
    for n in [0, -1, i32::MIN] { assert_eq!(rng.roll(n), 0); assert_eq!(rng.seed(), 1); }
    for (n, expected, seed) in [(10000, 41, 2745024), (9, 8, 3357800067), (100, 34, 415139642), (10000, 6500, 3884216597), (10, 9, 3403800452)] {
        assert_eq!(rng.roll(n), expected);
        assert_eq!(rng.seed(), seed);
    }
    for seed in [0u32, 1, 123456, u32::MAX] {
        for bound in [1, 2, 10, 100, 10000, 32768, i32::MAX] {
            let mut rng = CombatRng::new(seed);
            let next = ((u64::from(seed) * 214013 + 2531011) % (1u64 << 32)) as u32;
            let expected = ((next / 65536) % 32768) % bound as u32;
            assert_eq!(rng.roll(bound), expected as i32);
            assert_eq!(rng.seed(), next);
        }
    }
}

#[test]
fn aggregate_hit_exception_and_original_attack_endpoints() {
    use zenonia3_native_core::combat::*;
    let stat = CombatStat { base: 100, banks: [20, 10, 30, 10] };
    assert_eq!(stat.with_extra(0), 180);
    assert_eq!(stat.hit_rate(100), 160);
    assert_eq!(stat.hit_rate(200), 150);
    assert_eq!(stat_percent_adjust(65536, 65536, true), 1);
    assert_eq!(stat_percent_adjust(-1, 1, true), -1);
    assert_eq!(basic_hit_threshold(100, 9000, 1, 99), 1500);
    assert_eq!(basic_hit_threshold(10000, 0, 99, 1), 9500);
    assert_eq!(basic_hit_threshold(4000, 1000, 10, 8), 3200);
    let balance = combat_balance();
    let player = BasicAttackRoll::player(100, 100, &balance).unwrap();
    let mob = BasicAttackRoll::mob(100, &balance).unwrap();
    assert_eq!(player.endpoints(), (96, 106));
    assert_eq!(mob.endpoints(), (90, 110));
    for attack in [-1, 0] {
        let mut rng = CombatRng::new(1);
        assert_eq!(BasicAttackRoll::mob(attack, &balance).unwrap().sample(&mut rng), 0);
        assert_eq!(rng.seed(), 1);
        assert_eq!(BasicAttackRoll::player(attack, 100, &balance).unwrap().sample(&mut rng), 0);
        assert_eq!(rng.seed(), 2745024);
    }
    assert_eq!(BasicAttackRoll::player(1, 0, &balance).unwrap().endpoints(), (0, 2));
    assert_eq!(BasicAttackRoll::mob(1, &balance).unwrap().endpoints(), (0, 2));
    let rows = [[75, 85, 90, 50, 120], [60, 70, 70, 120, 60], [80, 80, 90, 150, 200], [80, 80, 80, 80, 65]];
    for class in 0..4u8 {
        for combo in 1..=5u8 { assert_eq!(player_basic_attack_scale(&balance, class, combo), Some(rows[class as usize][combo as usize - 1])); }
        assert_eq!(player_critical_parameters(&balance, class), Some(([70, 100, 90, 80][class as usize], 60 + i32::from(class))));
    }
    assert_eq!(player_basic_attack_scale(&balance, 0, 0), Some(8000));
    assert_eq!(player_basic_attack_scale(&balance, 4, 1), None);
    assert_eq!(player_critical_parameters(&balance, 4), None);
    assert_eq!(mob_critical_add_percent(&balance), Some(85));
    assert_eq!(player_receive_percent(&balance), Some(80));
}

fn basic_input() -> zenonia3_native_core::combat::BasicDamageInput {
    use zenonia3_native_core::combat::*;
    BasicDamageInput {
        root_attacker_hit: 9500, root_attacker_level: 10, target_evasion: 0, target_level: 10,
        attack_roll: BasicAttackRoll::player(100, 100, &combat_balance()).unwrap(), scale_percent: 75,
        target_defense: 20, attacker_byte_17b_is_zero: true,
        status11: Some(StatusMagnitude::Percent(10)), current_sp: 20, max_sp: 100,
        status19: Some(StatusMagnitude::Percent(10)),
    }
}

#[test]
fn outgoing_and_incoming_numeric_stages_keep_rng_and_rounding_order() {
    use zenonia3_native_core::combat::*;
    let mut rng = CombatRng::new(1);
    let base = basic_damage(basic_input(), &mut rng);
    assert_eq!(base, BasicDamageResult { hit: true, sample: Some(105), damage: 123, sp_delta: -10 });
    assert_eq!(rng.seed(), 3357800067);
    let element = element_damage(base.damage, Some(ElementDamageInput { attacker_element_value: 40, target_element_resistance: 10, resolved_probability: 100 }), &mut rng);
    assert_eq!(element, ElementDamageResult { damage: 130, triggered: true });
    assert_eq!(rng.seed(), 415139642);
    let (critical, flag) = critical_damage(element.damage, CriticalDamageInput {
        forced: true, attacker_critical: 0, target_critical_resistance: 10000,
        final_combo: false, final_combo_floor: 60, add_percent: 70,
        stat18: CombatStat { base: 3, banks: [1, 10, 0, 0] },
    }, &mut rng);
    assert_eq!((critical, flag), (247, true));
    assert_eq!(rng.seed(), 3884216597);
    let outgoing = final_outgoing_damage(critical, CombatStat { base: 2, banks: [0, 10, 0, 0] });
    assert_eq!(outgoing, 273);
    let nominal = player_received_damage(outgoing, PlayerReceiveGate { invulnerable: false, globally_blocked: false, action: 0, attacker_present: true, attacker_present_percent: 80 }).unwrap();
    assert_eq!(nominal, 218);
    let mut target = CharacterCombatState::new(0, 600, 112);
    let applied = apply_received_damage(&mut target, nominal, false, false, &mut rng);
    assert_eq!(applied, DamageApplication { nominal_damage: 218, applied_damage: 218, hp_after: 382, became_dead: false });
    assert_eq!(rng.seed(), 3884216597);
}

#[test]
fn misses_zero_damage_and_forced_critical_preserve_branch_draws() {
    use zenonia3_native_core::combat::*;
    let mut rng = CombatRng::new(123456);
    let missed = basic_damage(basic_input(), &mut rng);
    assert_eq!(missed, BasicDamageResult { hit: false, sample: None, damage: 0, sp_delta: 0 });
    assert_eq!(rng.seed(), 653916163);
    let before = rng;
    assert_eq!(element_damage(0, None, &mut rng).damage, 0);
    assert_eq!(rng, before);
    let element = element_damage(0, Some(ElementDamageInput { attacker_element_value: 0, target_element_resistance: 100, resolved_probability: 100 }), &mut rng);
    assert_eq!(element, ElementDamageResult { damage: 0, triggered: true });
    assert_ne!(rng, before);
    let crit = CriticalDamageInput { forced: true, attacker_critical: 0, target_critical_resistance: 0, final_combo: false, final_combo_floor: 60, add_percent: 100, stat18: CombatStat { base: 0, banks: [0; 4] } };
    let before = rng;
    assert_eq!(critical_damage(0, crit, &mut rng), (0, false));
    assert_eq!(rng, before);
    let mut rng = CombatRng::new(1);
    assert_eq!(critical_damage(10, CriticalDamageInput { forced: false, final_combo: true, ..crit }, &mut rng), (20, true));
    let mut rng = CombatRng::new(1);
    assert_eq!(critical_damage(10, CriticalDamageInput { forced: false, final_combo: true, final_combo_floor: 41, ..crit }, &mut rng), (10, false));
    let mut input = basic_input();
    input.target_defense = 1000;
    input.status11 = None;
    input.status19 = None;
    assert_eq!(basic_damage(input, &mut CombatRng::new(1)).damage, 1);
    input.status19 = Some(StatusMagnitude::Flat(1));
    assert_eq!(basic_damage(input, &mut CombatRng::new(1)).damage, 0);
    input = basic_input();
    input.current_sp = 9;
    let result = basic_damage(input, &mut CombatRng::new(1));
    assert_eq!((result.damage, result.sp_delta), (53, 0));
    input.current_sp = 20;
    input.attacker_byte_17b_is_zero = false;
    assert_eq!(basic_damage(input, &mut CombatRng::new(1)), result);
}

#[test]
fn receive_gates_and_small_damage_reroll_are_distinct_from_nominal() {
    use zenonia3_native_core::combat::*;
    let gate = PlayerReceiveGate { invulnerable: false, globally_blocked: false, action: 0, attacker_present: true, attacker_present_percent: 80 };
    for blocked in [PlayerReceiveGate { invulnerable: true, ..gate }, PlayerReceiveGate { globally_blocked: true, ..gate }, PlayerReceiveGate { action: 3, ..gate }, PlayerReceiveGate { action: 4, ..gate }] {
        assert_eq!(player_received_damage(100, blocked), None);
    }
    assert_eq!(player_received_damage(0, gate), None);
    assert_eq!(player_received_damage(11, gate), Some(8));
    assert_eq!(player_received_damage(11, PlayerReceiveGate { attacker_present: false, ..gate }), Some(11));
    for (nominal, expected, draws) in [(-1, 0, false), (0, 0, false), (1, 2, true), (10, 2, true), (11, 11, false)] {
        let mut target = CharacterCombatState::new(1, 20, 0);
        let mut rng = CombatRng::new(1);
        let result = apply_received_damage(&mut target, nominal, false, false, &mut rng);
        assert_eq!((result.nominal_damage, result.applied_damage, result.hp_after), (nominal, expected, 20 - expected));
        assert_eq!(rng.seed(), if draws { 2745024 } else { 1 });
    }
    for (status, suppress) in [(true, false), (false, true)] {
        let mut target = CharacterCombatState::new(1, 20, 0);
        let mut rng = CombatRng::new(1);
        assert_eq!(apply_received_damage(&mut target, 10, status, suppress, &mut rng).applied_damage, 0);
        assert_eq!(target.hp(), 20);
        assert_eq!(rng.seed(), 1);
    }
    let mut target = CharacterCombatState::new(1, 10, 0);
    assert!(apply_received_damage(&mut target, 11, false, false, &mut CombatRng::new(1)).became_dead);
    assert!(!apply_received_damage(&mut target, 11, false, false, &mut CombatRng::new(1)).became_dead);
}

fn kill_input() -> zenonia3_native_core::combat::MobKillExperienceInput {
    zenonia3_native_core::combat::MobKillExperienceInput { effective_mob_level: 10, mob_runtime_level: 10, player_runtime_level: 10, selected_record_byte68: 0, object_type: 1, resolved_variant: 0 }
}

#[test]
fn mob_kill_experience_delta_bands_modes_types_and_pending_rounding() {
    use zenonia3_native_core::combat::*;
    let balance = combat_balance();
    let percentages = [50, 50, 60, 60, 70, 70, 80, 80, 90, 90, 100, 100, 100, 110, 110, 120, 120, 130, 130, 140, 140, 150, 150];
    for (index, delta) in (-11..=11).enumerate() {
        let input = MobKillExperienceInput { mob_runtime_level: (20 + delta) as u8, player_runtime_level: 20, ..kill_input() };
        assert_eq!(mob_level_experience_percent(input.mob_runtime_level, input.player_runtime_level), percentages[index]);
        assert_eq!(mob_kill_experience(input, &balance), Some((138 * percentages[index] / 100) as u32));
    }
    assert_eq!(mob_kill_experience(kill_input(), &balance), Some(138));
    assert_eq!(pending_kill_experience(138, 0, &balance), Some(124));
    let first = MobKillExperienceInput { effective_mob_level: 1, mob_runtime_level: 1, player_runtime_level: 1, ..kill_input() };
    assert_eq!(mob_kill_experience(first, &balance), Some(16));
    assert_eq!(pending_kill_experience(16, 0, &balance), Some(14));
    assert_eq!(pending_kill_experience(32, 0, &balance), Some(28));
    assert_eq!(pending_kill_experience(3, 0, &balance), Some(2));
    assert_eq!(pending_kill_experience(6, 0, &balance), Some(5));
    for (mode, expected) in [(0, 414), (1, 351), (2, 309), (255, 309)] {
        assert_eq!(mob_kill_experience(MobKillExperienceInput { selected_record_byte68: mode, object_type: 5, resolved_variant: 4, ..kill_input() }, &balance), Some(expected));
        assert_eq!(mob_kill_experience(MobKillExperienceInput { selected_record_byte68: mode, object_type: 1, resolved_variant: 4, ..kill_input() }, &balance), Some(expected));
    }
    assert_eq!(pending_kill_experience(138, 50, &balance), Some(193));
    assert_eq!(pending_kill_experience(0, 50, &balance), Some(0));
    let equal = consume_pending_kill_experience(1, 186, 16, 0, &balance).unwrap();
    assert_eq!((equal.applied_experience, equal.level, equal.remaining_experience), (14, 1, 200));
    let greater = consume_pending_kill_experience(1, 187, 16, 0, &balance).unwrap();
    assert_eq!((greater.level, greater.remaining_experience), (2, 1));
    let capped = consume_pending_kill_experience(99, 123, 138, 0, &balance).unwrap();
    assert_eq!((capped.applied_experience, capped.level, capped.remaining_experience), (0, 99, 123));
    assert_eq!(player_experience_rollover(99, 123 + 138), Some((99, 261)));
    assert!(consume_pending_kill_experience(0, 0, 1, 0, &balance).is_none());
}

#[test]
fn kill_queue_gates_and_fairy_are_explicit_and_independent() {
    use zenonia3_native_core::combat::*;
    let gates = MobKillGates { death_body_state_zero: true, slave: false, virtual178_is_six: false, player_alive: true, attributed_to_player: true, mode_helper_is_five: false, training_map: false, player_progression_blocked: false, fairy_present: true };
    assert_eq!(queue_mob_kill_experience(7, 138, gates), MobKillQueueResult { player_pending: 145, fairy_input: Some(69) });
    assert_eq!(queue_mob_kill_experience(7, 138, MobKillGates { player_progression_blocked: true, ..gates }), MobKillQueueResult { player_pending: 7, fairy_input: Some(69) });
    for blocked in [
        MobKillGates { death_body_state_zero: false, ..gates }, MobKillGates { slave: true, ..gates },
        MobKillGates { virtual178_is_six: true, ..gates }, MobKillGates { player_alive: false, ..gates },
        MobKillGates { attributed_to_player: false, ..gates }, MobKillGates { mode_helper_is_five: true, ..gates },
        MobKillGates { training_map: true, ..gates },
    ] { assert_eq!(queue_mob_kill_experience(7, 138, blocked), MobKillQueueResult { player_pending: 7, fairy_input: None }); }
    assert_eq!(queue_mob_kill_experience(u32::MAX, 2, gates).player_pending, 1);
    assert_eq!(queue_mob_kill_experience(0, 1, gates).fairy_input, Some(1));
    assert_eq!(queue_mob_kill_experience(0, 138, MobKillGates { fairy_present: false, ..gates }).fairy_input, None);
    assert_eq!(fairy_bonus_experience(69), 23);
}

#[test]
fn hit_and_element_rolls_use_inclusive_one_based_thresholds() {
    use zenonia3_native_core::combat::*;
    let mut input = basic_input();
    input.root_attacker_hit = 2695;
    assert!(basic_damage(input, &mut CombatRng::new(10000)).hit);
    input.root_attacker_hit = 2694;
    let mut rng = CombatRng::new(10000);
    assert!(!basic_damage(input, &mut rng).hit);
    assert_eq!(rng.seed(), 2142661011);
    for (probability, triggered) in [(41, false), (42, true), (0, false), (100, true)] {
        let mut rng = CombatRng::new(1);
        let result = element_damage(100, Some(ElementDamageInput {
            attacker_element_value: 25, target_element_resistance: 0, resolved_probability: probability,
        }), &mut rng);
        assert_eq!(result.triggered, triggered);
        assert_eq!(result.damage, if triggered { 105 } else { 100 });
        assert_eq!(rng.seed(), 2745024);
    }
}

fn ordinary_player_stat_context() -> zenonia3_native_core::combat::PlayerStatContext {
    zenonia3_native_core::combat::PlayerStatContext {
        skills_active: false, title_modifiers_active: false, equipment_set_active: false,
        special_hp_mode: false, hp_override: 0,
    }
}

fn ordinary_mob_stat_context() -> zenonia3_native_core::combat::MobStatContext {
    zenonia3_native_core::combat::MobStatContext {
        selected_record_byte68: 0, training_map: false, object_type: 4, slave: false,
        special_object: false, ai_type: 0, special_hp_mode: false, hp_override: 0,
    }
}

#[test]
fn player_stat_provider_matches_four_starter_classes_and_equipment_eligibility() {
    use zenonia3_native_core::combat::player_combat_stats;
    use zenonia3_native_core::inventory::{ItemCatalog, ItemInventory, ItemInstance};
    use zenonia3_native_core::tables::{XlsItem, XlsPCNew, XlsPCStatUp};
    let items = XlsItem::parse(&read_data("XlsItem.zt1")).unwrap();
    let new = XlsPCNew::parse(&read_data("XlsPCNew.zt1")).unwrap();
    let up = XlsPCStatUp::parse(&read_data("XlsPCStatUp.zt1")).unwrap();
    let balance = combat_balance();
    let catalog = ItemCatalog::new(&items);
    let golden = [
        [105,16,7852,164,204,112,600,112],
        [82,8,8960,264,336,264,336,128],
        [91,8,8996,252,394,320,312,234],
        [102,9,8336,140,306,190,480,300],
    ];
    for class in 0..4 {
        let mut inventory = ItemInventory::new();
        let mut weapon = ItemInstance::from_definition(&catalog.definition((class * 46) as i16).unwrap(), 1).unwrap();
        weapon.set_raw_byte(4, 1);
        *inventory.slot_mut(7).unwrap() = weapon;
        let mut equipment = [-1; 10];
        equipment[0] = 7;
        let attributes = new.base_stats(class).unwrap().map(i32::from);
        let derive = |inventory: &ItemInventory| player_combat_stats(class, attributes, &up, &balance, inventory, &equipment, &catalog, ordinary_player_stat_context()).unwrap();
        let stats = derive(&inventory);
        assert_eq!([4,5,6,7,8,24,20,21].map(|id| stats.total(id).unwrap()), golden[class]);
        assert_eq!(stats.weapon_default_hit_rate, [7500,8500,8500,8000][class]);
        for id in 0..38 {
            assert_eq!(stats.stats[id].banks, if id == 4 { [[9,0,0,0],[8,0,0,0],[7,0,0,0],[10,0,0,0]][class] } else { [0;4] });
        }
        assert_eq!(stats.stats[17].base, 0);
        assert_eq!(stats.stats[18].base, 0);
        assert_eq!(stats.total(38), None);
        inventory.slot_mut(7).unwrap().set_durability(0);
        assert_eq!(derive(&inventory).total(4), Some(stats.stats[4].base));
        inventory.slot_mut(7).unwrap().set_durability(1);
        inventory.slot_mut(7).unwrap().set_raw_byte(4, 0);
        assert_eq!(derive(&inventory).total(4), Some(stats.stats[4].base));
    }
}

#[test]
fn player_provider_rounds_each_defense_attribute_and_excludes_hit_baseline_from_percent() {
    use zenonia3_native_core::combat::{player_combat_stats, StatProviderError};
    use zenonia3_native_core::inventory::{ItemCatalog, ItemInventory, ItemInstance};
    use zenonia3_native_core::tables::{XlsItem, XlsPCStatUp};
    let items = XlsItem::parse(&read_data("XlsItem.zt1")).unwrap();
    let up = XlsPCStatUp::parse(&read_data("XlsPCStatUp.zt1")).unwrap();
    let balance = combat_balance();
    let catalog = ItemCatalog::new(&items);
    let mut inventory = ItemInventory::new();
    let mut equipment = [-1;10];
    let derive = |inventory: &ItemInventory, equipment: &[i32;10], attributes, context| player_combat_stats(0, attributes, &up, &balance, inventory, equipment, &catalog, context);
    assert_eq!(derive(&inventory, &equipment, [2,0,1,0], ordinary_player_stat_context()).unwrap().total(5), Some(3));
    assert_eq!(derive(&inventory, &equipment, [-1,0,0,0], ordinary_player_stat_context()).unwrap().total(5), Some(-6));
    let mut item = ItemInstance::from_definition(&catalog.definition(0).unwrap(), 1).unwrap();
    item.set_raw_byte(4, 1);
    for (offset, bytes) in [(12, [36,0,1,0]), (16, [6,1,100,0]), (20, [4,2,7,0]), (24, [4,3,100,0])] {
        for (i, byte) in bytes.into_iter().enumerate() { item.set_raw_byte(offset + i, byte); }
    }
    *inventory.slot_mut(0).unwrap() = item;
    equipment[0] = 0;
    let stats = derive(&inventory, &equipment, [12,6,10,8], ordinary_player_stat_context()).unwrap();
    assert_eq!(stats.total(0), Some(13));
    assert_eq!(stats.total(6), Some(7500 + 2 * (13*10 + 7*20 + 9*14)));
    assert_eq!(stats.stats[4].banks, [0,0,7,100]);
    assert_eq!(stats.total(4), Some(2 * (13*5 + 7 + 11*3 + 7)));
    for context in [
        zenonia3_native_core::combat::PlayerStatContext { skills_active: true, ..ordinary_player_stat_context() },
        zenonia3_native_core::combat::PlayerStatContext { equipment_set_active: true, ..ordinary_player_stat_context() },
        zenonia3_native_core::combat::PlayerStatContext { title_modifiers_active: true, ..ordinary_player_stat_context() },
        zenonia3_native_core::combat::PlayerStatContext { special_hp_mode: true, ..ordinary_player_stat_context() },
        zenonia3_native_core::combat::PlayerStatContext { hp_override: 1, ..ordinary_player_stat_context() },
    ] { assert_eq!(derive(&inventory, &equipment, [1;4], context), Err(StatProviderError::UnsupportedContext)); }
    inventory.slot_mut(0).unwrap().set_raw_byte(12, 37);
    assert_eq!(derive(&inventory, &equipment, [1;4], ordinary_player_stat_context()).unwrap().stats[37].banks, [1,0,0,0]);
    inventory.slot_mut(0).unwrap().set_raw_byte(12, 38);
    assert_eq!(derive(&inventory, &equipment, [1;4], ordinary_player_stat_context()), Err(StatProviderError::InvalidModifier));
    inventory.slot_mut(0).unwrap().set_raw_byte(12, 36);
    inventory.slot_mut(0).unwrap().set_raw_byte(13, 4);
    assert_eq!(derive(&inventory, &equipment, [1;4], ordinary_player_stat_context()), Err(StatProviderError::InvalidModifier));
    equipment[0] = 384;
    assert_eq!(derive(&inventory, &equipment, [1;4], ordinary_player_stat_context()), Err(StatProviderError::InvalidEquipment));
}

#[test]
fn ordinary_mob_provider_matches_rows_scaling_elements_and_resolved_level() {
    use zenonia3_native_core::combat::{ordinary_mob_combat_stats, mob_effective_level};
    use zenonia3_native_core::tables::XlsChar;
    let chars = XlsChar::parse(&read_data("XlsChar.zt1")).unwrap();
    let balance = combat_balance();
    for row in [1,5] {
        let stats = ordinary_mob_combat_stats(&chars, &balance, row, 1, 1, ordinary_mob_stat_context()).unwrap();
        assert_eq!((stats.runtime_level, stats.effective_level, stats.resolved_row), (1,1,row));
        assert_eq!([4,5,20,21,6,7,8,24].map(|id| stats.combat.total(id).unwrap()), [36,6,210,30,8100,100,1050,1050]);
        assert!(stats.combat.stats.iter().all(|s| s.banks == [0;4]));
        assert_eq!([9,10,11,12].map(|id| stats.combat.total(id).unwrap()), [0;4]);
        assert_eq!([13,14,15,16].map(|id| stats.combat.total(id).unwrap()), [2;4]);
    }
    for (player, attack, hp) in [(1,36,210),(5,36,210),(6,36,210),(10,36,210),(11,38,210),(15,38,210),(16,40,210),(20,40,210),(21,42,210),(25,42,210),(26,44,210),(30,44,210),(31,46,210),(35,46,210),(36,49,210),(40,49,210),(41,52,224),(45,52,224),(46,54,238),(50,54,238),(51,72,280)] {
        let stats = ordinary_mob_combat_stats(&chars, &balance, 1, 1, player, ordinary_mob_stat_context()).unwrap();
        assert_eq!((stats.combat.total(4), stats.combat.total(20)), (Some(attack),Some(hp)), "player {player}");
    }
    let resolved = ordinary_mob_combat_stats(&chars, &balance, 1, 60, 51, ordinary_mob_stat_context()).unwrap();
    assert_eq!((resolved.runtime_level,resolved.effective_level), (60,60));
    assert_eq!(resolved.combat.total(5), Some(425));
    assert_eq!(resolved.combat.total(20), Some(16800));
    assert_eq!(mob_effective_level(60,1,1,false), Ok(87));
    assert_eq!(mob_effective_level(60,87,1,false), Ok(87));
    assert_eq!(mob_effective_level(60,1,2,false), Ok(92));
    assert_eq!(mob_effective_level(60,92,2,false), Ok(92));
    assert_eq!(mob_effective_level(60,1,1,true), Ok(60));
    let row = (0..chars.record_count()).find(|&r| chars.unknown_9(r).is_some_and(|e| e < 4) && chars.unknown_1(r) != Some(4)).unwrap();
    let stats = ordinary_mob_combat_stats(&chars, &balance, row, 10, 51, ordinary_mob_stat_context()).unwrap();
    let element = usize::from(chars.unknown_9(row).unwrap());
    for i in 0..4 {
        assert_eq!(stats.combat.total(9+i), Some(if i==element {40} else {0}));
        assert_eq!(stats.combat.total(13+i), Some(if i==element {40} else {20}));
    }
}

#[test]
fn mob_provider_rejects_unsupported_context_and_missing_inputs() {
    use zenonia3_native_core::combat::{ordinary_mob_combat_stats, MobStatContext, StatProviderError};
    use zenonia3_native_core::tables::XlsChar;
    let chars = XlsChar::parse(&read_data("XlsChar.zt1")).unwrap();
    let balance = combat_balance();
    for context in [
        MobStatContext { selected_record_byte68: 1, ..ordinary_mob_stat_context() },
        MobStatContext { training_map: true, ..ordinary_mob_stat_context() },
        MobStatContext { object_type: 5, ..ordinary_mob_stat_context() },
        MobStatContext { slave: true, ..ordinary_mob_stat_context() },
        MobStatContext { special_object: true, ..ordinary_mob_stat_context() },
        MobStatContext { ai_type: 6, ..ordinary_mob_stat_context() },
        MobStatContext { ai_type: 12, ..ordinary_mob_stat_context() },
        MobStatContext { special_hp_mode: true, ..ordinary_mob_stat_context() },
        MobStatContext { hp_override: 1, ..ordinary_mob_stat_context() },
    ] { assert_eq!(ordinary_mob_combat_stats(&chars,&balance,1,1,1,context), Err(StatProviderError::UnsupportedContext)); }
    assert_eq!(ordinary_mob_combat_stats(&chars,&balance,usize::MAX,1,1,ordinary_mob_stat_context()), Err(StatProviderError::MissingTableField));
    assert_eq!(ordinary_mob_combat_stats(&chars,&balance,1,1,0,ordinary_mob_stat_context()), Err(StatProviderError::InvalidLevel));
}

#[test]
fn primary_attribute_banks_two_and_three_enter_conversion_before_derived_modifiers() {
    use zenonia3_native_core::combat::player_combat_stats;
    use zenonia3_native_core::inventory::{ItemCatalog, ItemInventory, ItemInstance};
    use zenonia3_native_core::tables::{XlsItem, XlsPCStatUp};
    let items = XlsItem::parse(&read_data("XlsItem.zt1")).unwrap();
    let up = XlsPCStatUp::parse(&read_data("XlsPCStatUp.zt1")).unwrap();
    let balance = combat_balance();
    let catalog = ItemCatalog::new(&items);
    let mut inventory = ItemInventory::new();
    let mut item = ItemInstance::from_definition(&catalog.definition(0).unwrap(), 1).unwrap();
    item.set_raw_byte(4, 1);
    for (offset, bytes) in [(12, [2,2,2,0]), (16, [2,3,50,0]), (20, [20,2,10,0]), (24, [20,3,10,0])] {
        for (i, byte) in bytes.into_iter().enumerate() { item.set_raw_byte(offset + i, byte); }
    }
    *inventory.slot_mut(0).unwrap() = item;
    let mut equipment = [-1;10];
    equipment[0] = 0;
    let stats = player_combat_stats(0, [12,6,10,8], &up, &balance, &inventory, &equipment, &catalog, ordinary_player_stat_context()).unwrap();
    assert_eq!(stats.stats[2].base, 10);
    assert_eq!(stats.stats[2].banks, [0,0,2,50]);
    assert_eq!(stats.total(2), Some(18));
    assert_eq!(stats.stats[20].base, 1080);
    assert_eq!(stats.stats[20].banks, [0,0,10,10]);
    assert_eq!(stats.total(20), Some(1199));
    assert_eq!(stats.stats[4].base, 120);
    assert_eq!(stats.stats[5].base, 23);
}

fn ordinary_target_context() -> zenonia3_native_core::combat::OrdinaryTargetContext {
    use zenonia3_native_core::combat::*;
    OrdinaryTargetContext {
        attacker_alive: true, attacker_group: 0, target_mode: 0, game_ui_mode_1130: 0,
        target: Some(OrdinaryTarget { alive: true, object_type: 4, group: 1, flags_1c0: 0,
            row: 1, byte56: 0, status1b: false, status1c: false, safe_zone: false, is_attacker: false }),
    }
}

fn outgoing_input() -> zenonia3_native_core::combat::OutgoingDamageInput {
    use zenonia3_native_core::combat::*;
    OutgoingDamageInput {
        eligibility: ordinary_target_context(), basic: basic_input(),
        element: OutgoingElementContext::NumericOnly(ElementDamageInput {
            attacker_element_value: 40, target_element_resistance: 10, resolved_probability: 100 }),
        critical: CriticalDamageInput { forced: true, attacker_critical: 0, target_critical_resistance: 10000,
            final_combo: false, final_combo_floor: 60, add_percent: 70,
            stat18: CombatStat { base: 3, banks: [1, 10, 0, 0] } },
        stat17: CombatStat { base: 2, banks: [0, 10, 0, 0] },
    }
}

#[test]
fn ordinary_target_predicate_respects_types_flags_statuses_and_groups() {
    use zenonia3_native_core::combat::*;
    let context = ordinary_target_context();
    let target = context.target.unwrap();
    for object_type in i8::MIN..=i8::MAX {
        assert_eq!(ordinary_target_eligible(OrdinaryTargetContext {
            target: Some(OrdinaryTarget { object_type, ..target }), ..context }),
            Ok(matches!(object_type, 0 | 1 | 4 | 5)));
    }
    for blocked in [
        OrdinaryTargetContext { attacker_alive: false, ..context },
        OrdinaryTargetContext { attacker_group: 3, ..context },
        OrdinaryTargetContext { target: None, ..context },
    ] { assert_eq!(ordinary_target_eligible(blocked), Ok(false)); }
    for blocked in [
        OrdinaryTarget { alive: false, ..target },
        OrdinaryTarget { group: 3, ..target },
        OrdinaryTarget { group: 0, ..target },
        OrdinaryTarget { flags_1c0: 1, row: 194, ..target },
        OrdinaryTarget { flags_1c0: 128, ..target },
        OrdinaryTarget { byte56: 1, ..target },
        OrdinaryTarget { status1b: true, ..target },
        OrdinaryTarget { status1c: true, ..target },
        OrdinaryTarget { safe_zone: true, ..target },
    ] {
        assert_eq!(ordinary_target_eligible(OrdinaryTargetContext { target: Some(blocked), ..context }), Ok(false));
    }
    for allowed in [OrdinaryTarget { flags_1c0: 2, row: 194, ..target },
        OrdinaryTarget { flags_1c0: 1, row: 193, ..target }, OrdinaryTarget { row: 194, ..target }] {
        assert_eq!(ordinary_target_eligible(OrdinaryTargetContext { target: Some(allowed), ..context }), Ok(true));
    }
    for target_mode in [0, 1, 2, 3, 4, 5, u32::MAX] {
        for same_group in [false, true] {
            for is_attacker in [false, true] {
                let target = OrdinaryTarget { group: if same_group { 0 } else { 1 }, is_attacker, ..target };
                let expected = if target_mode <= 1 { !same_group } else { same_group && !(target_mode == 4 && is_attacker) };
                assert_eq!(ordinary_target_eligible(OrdinaryTargetContext { target_mode, target: Some(target), ..context }), Ok(expected));
            }
        }
    }
    assert_eq!(ordinary_target_eligible(OrdinaryTargetContext { target_mode: 2,
        target: Some(OrdinaryTarget { group: 0, flags_1c0: 128, byte56: 1, ..target }), ..context }), Ok(true));
}

#[test]
fn outgoing_transaction_golden_preserves_all_rounding_stages() {
    use zenonia3_native_core::combat::*;
    let mut rng = CombatRng::new(1);
    assert_eq!(ordinary_outgoing_damage(outgoing_input(), &mut rng), Ok(Some(OutgoingDamageResult {
        basic: BasicDamageResult { hit: true, sample: Some(105), damage: 123, sp_delta: -10 },
        element: ElementDamageResult { damage: 130, triggered: true },
        critical: true, damage_before_stat17: 247, damage: 273,
    })));
    assert_eq!(rng.seed(), 3884216597);
}

#[test]
fn outgoing_transaction_miss_still_rolls_present_element_but_not_critical() {
    use zenonia3_native_core::combat::*;
    for (element, seed, triggered) in [
        (OutgoingElementContext::None, 653916163, false),
        (outgoing_input().element, 3642917562, true),
    ] {
        let mut rng = CombatRng::new(123456);
        assert_eq!(ordinary_outgoing_damage(OutgoingDamageInput { element, ..outgoing_input() }, &mut rng),
            Ok(Some(OutgoingDamageResult {
                basic: BasicDamageResult { hit: false, sample: None, damage: 0, sp_delta: 0 },
                element: ElementDamageResult { damage: 0, triggered },
                critical: false, damage_before_stat17: 0, damage: 0,
            })));
        assert_eq!(rng.seed(), seed);
    }
}

#[test]
fn outgoing_transaction_absent_element_and_failed_element_have_distinct_critical_draws() {
    use zenonia3_native_core::combat::*;
    let input = outgoing_input();
    let critical = CriticalDamageInput { forced: false, attacker_critical: 6335,
        target_critical_resistance: 0, ..input.critical };
    let mut rng = CombatRng::new(1);
    let result = ordinary_outgoing_damage(OutgoingDamageInput {
        element: OutgoingElementContext::None, critical, ..input }, &mut rng).unwrap().unwrap();
    assert_eq!((result.element, result.critical, result.damage_before_stat17, result.damage),
        (ElementDamageResult { damage: 123, triggered: false }, true, 234, 259));
    assert_eq!(rng.seed(), 415139642);
    let mut rng = CombatRng::new(1);
    let result = ordinary_outgoing_damage(OutgoingDamageInput {
        element: OutgoingElementContext::NumericOnly(ElementDamageInput {
            attacker_element_value: 40, target_element_resistance: 10, resolved_probability: 0 }),
        critical, ..input }, &mut rng).unwrap().unwrap();
    assert_eq!((result.critical, result.damage_before_stat17, result.damage), (false, 123, 137));
    assert_eq!(rng.seed(), 3884216597);
    let mut rng = CombatRng::new(1);
    let result = ordinary_outgoing_damage(OutgoingDamageInput {
        basic: BasicDamageInput { status19: Some(StatusMagnitude::Percent(100)), ..input.basic },
        ..input }, &mut rng).unwrap().unwrap();
    assert_eq!((result.basic.hit, result.basic.sp_delta, result.element.triggered, result.critical, result.damage),
        (true, -10, true, false, 0));
    assert_eq!(rng.seed(), 415139642);
}

#[test]
fn outgoing_transaction_rejection_and_unsupported_contexts_do_not_consume_rng() {
    use zenonia3_native_core::combat::*;
    let input = outgoing_input();
    for game_ui_mode_1130 in [1, 255] {
        let mut rng = CombatRng::new(1);
        assert_eq!(ordinary_outgoing_damage(OutgoingDamageInput {
            eligibility: OrdinaryTargetContext { game_ui_mode_1130, ..input.eligibility }, ..input }, &mut rng),
            Err(OutgoingDamageError::UnsupportedGlobalMode));
        assert_eq!(rng.seed(), 1);
    }
    let mut rng = CombatRng::new(1);
    assert_eq!(ordinary_outgoing_damage(OutgoingDamageInput {
        element: OutgoingElementContext::UnsupportedStatusEffects, ..input }, &mut rng),
        Err(OutgoingDamageError::UnsupportedElementStatusEffects));
    assert_eq!(rng.seed(), 1);
    assert_eq!(ordinary_outgoing_damage(OutgoingDamageInput {
        eligibility: OrdinaryTargetContext { target: None, game_ui_mode_1130: 1, ..input.eligibility },
        ..input }, &mut rng), Ok(None));
    assert_eq!(rng.seed(), 1);
}

fn death_update() -> zenonia3_native_core::combat::MobDeathUpdate {
    zenonia3_native_core::combat::MobDeathUpdate {
        eligible_update: true, enabled: true, ordinary_path_supported: true,
        reaction_counter: 0, animation_complete: true, corpse_duration: 17, corpse_elapsed: 17,
    }
}

fn death_gates() -> zenonia3_native_core::combat::MobKillGates {
    zenonia3_native_core::combat::MobKillGates {
        death_body_state_zero: false, slave: false, virtual178_is_six: false,
        player_alive: true, attributed_to_player: true, mode_helper_is_five: false,
        training_map: false, player_progression_blocked: false, fairy_present: true,
    }
}

fn lethal_mob(generation: u64) -> zenonia3_native_core::combat::MobDeathLifecycle {
    use zenonia3_native_core::combat::*;
    let mut death = MobDeathLifecycle::new(MobSpawnIdentity { slot: 7, generation }, 12);
    let mut character = CharacterCombatState::new(4, 20, 0);
    assert!(death.receive(&mut character, 20, false, false, &mut CombatRng::new(1)).unwrap().became_dead);
    assert_eq!(character.dead_body_state(), 0);
    let mut rng = CombatRng::new(7);
    assert!(death.receive(&mut character, 1, false, false, &mut rng).is_none());
    assert_eq!(rng.seed(), 7);
    death
}

#[test]
fn mob_death_steps_wait_for_source_state_and_finalize_before_reentry() {
    use zenonia3_native_core::combat::*;
    let mut death = lethal_mob(1);
    for input in [MobDeathUpdate { eligible_update: false, ..death_update() },
        MobDeathUpdate { enabled: false, ..death_update() }] {
        assert!(matches!(death.advance(input), MobDeathStep::None));
        assert_eq!(death.phase(), MobDeathPhase::QueueRewards);
    }
    assert!(matches!(death.advance(MobDeathUpdate { ordinary_path_supported: false, ..death_update() }), MobDeathStep::Unsupported));
    let MobDeathStep::QueueRewards(token) = death.advance(death_update()) else { panic!() };
    assert_eq!(death.phase(), MobDeathPhase::WaitAnimation);
    assert!(matches!(death.advance(MobDeathUpdate { animation_complete: false, ..death_update() }), MobDeathStep::None));
    assert!(matches!(death.advance(MobDeathUpdate { reaction_counter: 1, ..death_update() }), MobDeathStep::None));
    let mut pending = PlayerKillPending::default();
    assert_eq!(token.queue(&mut pending, 5, 16, death_gates()).fairy_input, Some(8));
    assert!(matches!(death.advance(death_update()), MobDeathStep::DisableAndDrop));
    assert_eq!(death.phase(), MobDeathPhase::InstallCorpseTimer);
    assert!(matches!(death.advance(death_update()), MobDeathStep::InstallCorpseTimer));
    for input in [MobDeathUpdate { corpse_duration: 0, ..death_update() },
        MobDeathUpdate { corpse_elapsed: 16, ..death_update() }] {
        assert!(matches!(death.advance(input), MobDeathStep::None));
    }
    let MobDeathStep::Finalize(token) = death.advance(death_update()) else { panic!() };
    assert_eq!(death.phase(), MobDeathPhase::Finalized);
    for _ in 0..3 { assert!(matches!(death.advance(death_update()), MobDeathStep::None)); }
    let result = token.finish(MobKillNotificationContext { training_map: false, slave: false,
        attributed_to_player: true, selected_record_byte68: 1, row_variant_predicate: true,
        object_type: 4, resolved_variant: 4 });
    assert_eq!(result.notifications, vec![MobKillNotification::RawConditionEvent { kind: 3, target: 12 },
        MobKillNotification::QuestDispatch { target: 11 }]);
    assert_eq!(pending.experience(), 16);
}

#[test]
fn mob_death_queue_gates_and_spawn_generations_are_independent() {
    use zenonia3_native_core::combat::*;
    let cases = [
        (death_gates(), 5, 16, Some(8), true),
        (MobKillGates { slave: true, ..death_gates() }, 0, 0, None, false),
        (MobKillGates { virtual178_is_six: true, ..death_gates() }, 0, 0, None, false),
        (MobKillGates { player_alive: false, ..death_gates() }, 5, 0, None, true),
        (MobKillGates { attributed_to_player: false, ..death_gates() }, 0, 0, None, true),
        (MobKillGates { training_map: true, ..death_gates() }, 0, 0, None, true),
        (MobKillGates { mode_helper_is_five: true, ..death_gates() }, 0, 0, None, true),
        (MobKillGates { player_progression_blocked: true, ..death_gates() }, 5, 0, Some(8), true),
    ];
    for (gates, gold, exp, fairy, feedback) in cases {
        let mut pending = PlayerKillPending::default();
        for generation in 1..=2 {
            let mut death = lethal_mob(generation);
            let MobDeathStep::QueueRewards(token) = death.advance(death_update()) else { panic!() };
            let result = token.queue(&mut pending, 5, 16, gates);
            assert_eq!(result.spawn.generation, generation);
            assert_eq!(result.fairy_input, fairy);
            assert_eq!(pending.gold(), gold * generation as u32);
            assert_eq!(pending.experience(), exp * generation as u32);
            assert_eq!(pending.feedback(), feedback);
            assert!(!matches!(death.advance(death_update()), MobDeathStep::QueueRewards(_)));
        }
    }
}

#[test]
fn mob_finalization_eligibility_is_not_exp_eligibility() {
    use zenonia3_native_core::combat::*;
    assert!(mob_kill_attributed(1, 2, None));
    assert!(!mob_kill_attributed(1, 1, None));
    assert!(mob_kill_attributed(1, 1, Some(1)));
    assert!(!mob_kill_attributed(1, 2, Some(2)));
    let base = MobKillNotificationContext { training_map: false, slave: false, attributed_to_player: true,
        selected_record_byte68: 0, row_variant_predicate: true, object_type: 4, resolved_variant: 4 };
    for context in [base, MobKillNotificationContext { training_map: true, ..base },
        MobKillNotificationContext { slave: true, ..base }, MobKillNotificationContext { attributed_to_player: false, ..base }] {
        let mut death = lethal_mob(1);
        let MobDeathStep::QueueRewards(queue) = death.advance(death_update()) else { panic!() };
        let mut pending = PlayerKillPending::default();
        queue.queue(&mut pending, 0, 16, MobKillGates { player_progression_blocked: true, ..death_gates() });
        assert_eq!(pending.experience(), 0);
        death.advance(death_update());
        death.advance(death_update());
        let MobDeathStep::Finalize(token) = death.advance(death_update()) else { panic!() };
        let events = token.finish(context).notifications;
        if context == base {
            assert_eq!(events, vec![MobKillNotification::RawConditionEvent { kind: 3, target: 12 },
                MobKillNotification::QuestDispatch { target: 12 }]);
        } else { assert!(events.is_empty()); }
    }
}

#[test]
fn player_pending_flush_is_separate_gated_and_cleared_before_consumers() {
    use zenonia3_native_core::combat::*;
    let gate = PlayerKillFlushGate { ordinary_type_zero: true, action: 0, animation_complete: true, alive: true };
    for alive in [true, false] {
        let mut pending = PlayerKillPending::default();
        let mut death = lethal_mob(1);
        let MobDeathStep::QueueRewards(token) = death.advance(death_update()) else { panic!() };
        token.queue(&mut pending, 5, 16, death_gates());
        for blocked in [PlayerKillFlushGate { ordinary_type_zero: false, ..gate },
            PlayerKillFlushGate { action: 5, ..gate }, PlayerKillFlushGate { animation_complete: false, ..gate }] {
            assert!(pending.flush(blocked).is_none());
            assert_eq!(pending.experience(), 16);
        }
        let flushed = pending.flush(PlayerKillFlushGate { alive, ..gate }).unwrap();
        assert_eq!(pending, PlayerKillPending::default());
        assert_eq!(flushed.pending_experience, if alive { 16 } else { 0 });
        assert_eq!(flushed.gold, if alive { 5 } else { 0 });
        assert_eq!(pending.flush(gate).unwrap().pending_experience, 0);
        assert_eq!(death.phase(), MobDeathPhase::WaitAnimation);
    }
}

#[test]
fn mob_receive_only_lethal_accepted_application_initializes_death() {
    use zenonia3_native_core::combat::*;
    let mut death = MobDeathLifecycle::new(MobSpawnIdentity { slot: 1, generation: 1 }, 12);
    let mut character = CharacterCombatState::new(4, 30, 0);
    let mut rng = CombatRng::new(19);
    for (damage, status, suppressed) in [(40, true, false), (40, false, true), (0, false, false)] {
        assert!(!death.receive(&mut character, damage, status, suppressed, &mut rng).unwrap().became_dead);
        assert_eq!(character.hp(), 30);
        assert_eq!(death.phase(), MobDeathPhase::Living);
        assert_eq!(rng.seed(), 19);
    }
    assert_eq!(death.receive(&mut character, 11, false, false, &mut rng).unwrap().hp_after, 19);
    assert_eq!(death.phase(), MobDeathPhase::Living);
    assert!(death.receive(&mut character, 19, false, false, &mut rng).unwrap().became_dead);
    let MobDeathStep::QueueRewards(token) = death.advance(death_update()) else { panic!() };
    let queued = token.queue(&mut PlayerKillPending::default(), 0, 0, death_gates());
    assert_eq!(queued.after_queue, [MobDeathCommand::CleanupReceiveState, MobDeathCommand::StartOrdinaryDeathReaction]);
    death.advance(death_update());
    death.advance(death_update());
    let MobDeathStep::Finalize(token) = death.advance(death_update()) else { panic!() };
    let finalization = token.finish(MobKillNotificationContext { training_map: false, slave: false,
        attributed_to_player: true, selected_record_byte68: 0, row_variant_predicate: false,
        object_type: 4, resolved_variant: 0 });
    assert_eq!(finalization.before_notifications, [MobDeathCommand::CleanupCorpse, MobDeathCommand::PrepareRespawn,
        MobDeathCommand::ResetDeathState, MobDeathCommand::ManagerCleanup]);
}

#[test]
fn player_exp_flush_validates_before_clear_and_uses_existing_growth_pipeline() {
    use zenonia3_native_core::combat::*;
    let mut pending = PlayerKillPending::default();
    let mut death = lethal_mob(1);
    let MobDeathStep::QueueRewards(token) = death.advance(death_update()) else { panic!() };
    token.queue(&mut pending, 5, 16, death_gates());
    let gate = PlayerKillFlushGate { ordinary_type_zero: true, action: 0, animation_complete: true, alive: true };
    let balance = combat_balance();
    assert!(pending.flush_with_experience(gate, 0, 187, 0, &balance).is_none());
    assert_eq!((pending.experience(), pending.gold(), pending.feedback()), (16, 5, true));
    let applied = pending.flush_with_experience(gate, 1, 187, 0, &balance).unwrap();
    let growth = applied.experience.unwrap();
    assert_eq!((growth.applied_experience, growth.level, growth.remaining_experience), (14, 2, 1));
    assert_eq!(applied.gold, 5);
    assert_eq!(pending, PlayerKillPending::default());
    assert!(pending.flush_with_experience(gate, 2, 1, 0, &balance).unwrap().experience.is_none());
}

#[test]
fn hit_line_lookup_preserves_original_quantization_and_quadrants() {
    use zenonia3_native_core::combat::hit_line_sin100;
    for (angle, expected) in [(0, 0), (1, 2), (30, 50), (45, 71), (61, 87),
        (85, 100), (90, 100), (135, 71), (180, 0), (225, -71), (270, -100),
        (315, -71), (360, 0), (-45, -71), (-450, -100), (721, 2)] {
        assert_eq!(hit_line_sin100(angle), expected, "angle {angle}");
    }
}

#[test]
fn hit_line_decrements_before_extension_and_keeps_origin_fixed() {
    use zenonia3_native_core::combat::{HitLineDraw, HitLineState};
    let mut line = HitLineState::from_hit([100, 200], 21, 0, 2, 50, 12, 1).unwrap();
    assert_eq!(line.origin(), [103, 190]);
    assert_eq!(line.initial_life(), 4);
    assert_eq!(line.draw_endpoints([0, 0], 0), vec![HitLineDraw {
        start: [103, 190], end: [112, 190], argb: 0x00ff_ffff,
    }]);
    for (remaining, extent, alpha) in [(3, 24, 203), (2, 36, 151), (1, 48, 99), (0, 48, 99)] {
        assert!(line.eligible_step());
        assert_eq!((line.remaining(), line.extent(), line.alpha()), (remaining, extent, alpha));
        assert_eq!(line.origin(), [103, 190]);
    }
    assert!(!line.alive());
    assert!(line.draw_endpoints([0, 0], 0).is_empty());
    assert!(!line.eligible_step());
}

#[test]
fn hit_line_signed_axis_comparison_and_even_thickness_are_exact() {
    use zenonia3_native_core::combat::HitLineState;
    let line = HitLineState::new([100, 200], 180, 50, 12, 2).unwrap();
    let draws = line.draw_endpoints([0, 0], 0);
    assert_eq!(draws.len(), 3);
    assert_eq!(draws.iter().map(|d| d.start).collect::<Vec<_>>(), vec![[99, 200], [100, 200], [101, 200]]);
    assert_eq!(draws[0].end, [89, 200]);
    let diagonal = HitLineState::new([100, 200], 225, 50, 12, 2).unwrap();
    let draws = diagonal.draw_endpoints([0, 0], 0);
    assert_eq!(draws[0].start, [100, 199]);
    assert_eq!(draws[0].end, [93, 192]);
}

#[test]
fn hit_line_pause_and_camera_redraw_do_not_advance_state() {
    use zenonia3_native_core::combat::HitLineState;
    let mut line = HitLineState::from_hit([100, 200], 21, 315, 2, 50, 12, 1).unwrap();
    assert_eq!(line.origin(), [102, 187]);
    let before = line;
    assert!(!line.step_if_unpaused(1, 0));
    assert!(!line.step_if_unpaused(255, -1));
    let draws = line.draw_endpoints([13, -7], 3);
    assert_eq!(draws[0].start, [89, 191]);
    assert_eq!(draws[0].end, [95, 184]);
    assert_eq!(line.draw_endpoints([13, -7], 3), draws);
    assert_eq!(line, before);
    assert!(line.step_if_unpaused(1, 1));
    assert_eq!(line.remaining(), 3);
    assert!(line.step_if_unpaused(0, -1));
    assert_eq!(line.remaining(), 2);
}

#[test]
fn hit_line_signed_storage_wraps_and_invalid_configuration_rejects() {
    use zenonia3_native_core::combat::HitLineState;
    let mut line = HitLineState::new([32767, -32768], 0, 65520, 32760, 0).unwrap();
    assert!(line.eligible_step());
    assert_eq!(line.extent(), -16);
    let draw = line.draw_endpoints([-1, 1], -1)[0];
    assert_eq!(draw.start, [-32768, -32768]);
    assert_eq!(draw.end, [-32781, -32768]);
    let line = HitLineState::from_hit([32767, 0], -3, 0, 2, 0, 12, 1).unwrap();
    assert_eq!(line.origin(), [-32766, 2]);
    assert_eq!(line.initial_life(), 1);
    let mut line = line;
    assert!(line.eligible_step());
    assert!(!line.alive());
    assert_eq!((line.extent(), line.alpha()), (12, 0));
    assert!(HitLineState::new([0, 0], 0, 10, 0, 1).is_none());
    assert!(HitLineState::new([0, 0], 0, 10, -1, 1).is_none());
    assert!(HitLineState::new([0, 0], 0, 10, 1, -1).is_none());
    assert!(HitLineState::new([0, 0], 0, 32768, 1, 1).is_none());
    assert!(HitLineState::from_hit([0, 0], 0, 0, 32, 50, 12, 1).is_none());
}

#[test]
fn mob_knock_selection_uses_armed_latch_critical_and_resistance_free_roll() {
    use zenonia3_native_core::combat::{mob_knock_when_attack, CombatRng, MobKnockSelection};
    let mut rng = CombatRng::new(1);
    assert_eq!(mob_knock_when_attack(false, true, false, 0, &mut rng),
        MobKnockSelection { reaction: 0, roll_consumed: false });
    let mut rng = CombatRng::new(1);
    assert_eq!(mob_knock_when_attack(true, true, true, 0, &mut rng).reaction, 2);
    assert_eq!(rng.seed(), CombatRng::new(1).seed());
    assert_eq!(mob_knock_when_attack(true, true, false, 6, &mut rng).reaction, 3);
    assert_eq!(rng.seed(), CombatRng::new(1).seed());
    assert_eq!(mob_knock_when_attack(true, true, false, 0, &mut rng).reaction, 3);
    assert_eq!(rng.seed(), CombatRng::new(1).seed());
    let roll = CombatRng::new(1).roll(100) + 1;
    let mut rng = CombatRng::new(1);
    let selection = mob_knock_when_attack(true, false, false, 0, &mut rng);
    assert!(selection.roll_consumed);
    assert_eq!(selection.reaction, if roll <= 50 { 1 } else { 2 });
    assert_ne!(rng.seed(), CombatRng::new(1).seed());
}

#[test]
fn player_reaction_admission_drops_small_recoils_and_keeps_knockdown() {
    use zenonia3_native_core::combat::player_reaction_admitted;
    assert_eq!(player_reaction_admitted(1), None);
    assert_eq!(player_reaction_admitted(2), None);
    assert_eq!(player_reaction_admitted(3), Some(3));
    assert_eq!(player_reaction_admitted(4), Some(4));
    assert_eq!(player_reaction_admitted(0), None);
}

#[test]
fn player_receive_chain_scales_draws_and_applies_in_original_order() {
    use zenonia3_native_core::combat::{receive_attack_on_player, CharacterCombatState, CombatRng, PlayerReceiveGate};
    let gate = PlayerReceiveGate { invulnerable: false, globally_blocked: false, action: 0,
        attacker_present: true, attacker_present_percent: 80 };
    let mut character = CharacterCombatState::new(0, 600, 112);
    let mut rng = CombatRng::new(9);
    assert!(receive_attack_on_player(&mut character, 0, gate, false, 0, 0, 30, 20, &mut rng).is_none());
    assert_eq!(rng.seed(), CombatRng::new(9).seed());
    for blocked in [
        PlayerReceiveGate { invulnerable: true, ..gate },
        PlayerReceiveGate { globally_blocked: true, ..gate },
        PlayerReceiveGate { action: 3, ..gate },
        PlayerReceiveGate { action: 4, ..gate },
    ] {
        let mut rng = CombatRng::new(9);
        assert!(receive_attack_on_player(&mut character, 50, blocked, false, 0, 0, 30, 20, &mut rng).is_none());
        assert_eq!(rng.seed(), CombatRng::new(9).seed());
    }
    let mut rng = CombatRng::new(9);
    let rolled = {
        let mut probe = rng;
        let first = probe.roll(100) + 1;
        let second = probe.roll(100) + 1;
        (first, second)
    };
    let result = receive_attack_on_player(&mut character, 20, gate, false, 0, 0, 30, 20, &mut rng).unwrap();
    assert_eq!(result.scaled_damage, 16);
    assert!(result.accepted);
    assert!(!result.reflect_chance_triggered && !result.leech_heal_triggered);
    assert_eq!(result.application.applied_damage, 16);
    assert_eq!(result.application.hp_after, 584);
    let (first, second) = rolled;
    let _ = (first, second);
    let mut character = CharacterCombatState::new(0, 600, 112);
    let mut rng = CombatRng::new(9);
    let result = receive_attack_on_player(&mut character, 20, gate, true, 0, 0, 30, 20, &mut rng).unwrap();
    assert!(!result.accepted);
    assert_eq!(result.application.applied_damage, 0);
    assert_eq!(character.hp(), 600);
    let mut character = CharacterCombatState::new(0, 12, 112);
    let mut rng = CombatRng::new(9);
    let result = receive_attack_on_player(&mut character, 20, gate, false, 0, 0, 30, 20, &mut rng).unwrap();
    assert!(result.application.became_dead);
    assert_eq!(character.hp(), 0);
    assert_eq!(character.dead_body_state(), -1);
}
