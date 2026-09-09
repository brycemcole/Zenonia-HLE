use std::{fs, path::Path};
use zenonia3_native_core::{inventory::*, tables::{XlsItem, XlsTitle}};

fn read(name: &str) -> Vec<u8> {
    fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("../build/evidence/guest-package/Payload/zenonia3.app/data").join(name)).unwrap()
}

#[test]
fn every_authored_title_grant_copies_quality_and_one_unit_without_reroll() {
    let items = XlsItem::parse(&read("XlsItem.zt1")).unwrap();
    let titles = XlsTitle::parse(&read("XlsTitle.zt1")).unwrap();
    let catalog = ItemCatalog::new(&items);
    for row in 0..titles.record_count() {
        let id = titles.reward_item_tid(row).unwrap() as i16;
        let quality = titles.item_quality(row).unwrap() as i8 as i32;
        let mut inventory = ItemInventory::new();
        let grant = inventory.grant_title_item(&catalog,id,quality,None).unwrap();
        let mut expected = ItemInstance::from_definition(&catalog.definition(id).unwrap(),1).unwrap().into_raw();
        expected[8..10].copy_from_slice(&(quality.clamp(0,4) as u16).to_le_bytes());
        assert_eq!(grant.item.raw(), &expected);
        assert_eq!(inventory.slot(grant.slot.unwrap()).unwrap().raw(), &expected);
    }
}

#[test]
fn title_bag_expands_to_source_cap_then_fails_without_eviction() {
    let items = XlsItem::parse(&read("XlsItem.zt1")).unwrap();
    let catalog = ItemCatalog::new(&items);
    assert_eq!(catalog.definition(724).unwrap().item_category(),Some(4));
    let mut inventory = ItemInventory::new();
    for index in 0..48 {
        let grant = inventory.grant_title_item(&catalog,724,3,None).unwrap();
        assert_eq!(grant.slot,Some(192+index));
    }
    let before = inventory.clone();
    let failed = inventory.grant_title_item(&catalog,725,2,None).unwrap();
    assert_eq!(failed.slot,None);
    assert_eq!(failed.item.raw_byte(8),Some(2));
    assert_eq!(inventory,before);
    assert_eq!(inventory.grant_title_item(&catalog,-1,0,None),Err(TitleGrantError::InvalidItem));
    assert_eq!(inventory,before);
}

#[test]
fn ordinary_full_bag_does_not_expand_and_stack_keeps_existing_record() {
    let items = XlsItem::parse(&read("XlsItem.zt1")).unwrap();
    let catalog = ItemCatalog::new(&items);
    let mut inventory = ItemInventory::new();
    let first = inventory.grant_title_item(&catalog,772,2,None).unwrap().slot.unwrap();
    let mut expected = *inventory.slot(first).unwrap();
    expected.set_quantity(2);
    assert_eq!(inventory.grant_title_item(&catalog,772,4,None).unwrap().slot,Some(first));
    assert_eq!(*inventory.slot(first).unwrap(),expected);
    for index in inventory.bag_slots(2).unwrap() {
        *inventory.slot_mut(index).unwrap() = ItemInstance::from_definition(&catalog.definition(772).unwrap(),99).unwrap();
    }
    let before = inventory.clone();
    assert_eq!(inventory.grant_title_item(&catalog,772,1,None).unwrap().slot,None);
    assert_eq!(inventory,before);
}
