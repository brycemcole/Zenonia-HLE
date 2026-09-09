use crate::tables::XlsItem;

pub const ITEM_RECORD_SIZE: usize = 0x1c;
pub const INVENTORY_SLOT_COUNT: usize = 384;
pub const INVENTORY_ITEM_BYTES: usize = ITEM_RECORD_SIZE * INVENTORY_SLOT_COUNT;
pub const INVENTORY_SERIALIZED_SIZE: usize = 0x2a34;
pub const ITEM_ID_INVALID: i16 = -1;
pub const ITEM_ID_EXCLUDED_FROM_EQUIPMENT: i16 = 0x363;

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub enum TitleGrantError {
    InvalidItem,
    MissingChargeTable,
    UnsupportedBag,
}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub struct TitleItemGrant {
    pub item: ItemInstance,
    pub slot: Option<usize>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ItemStatModifier {
    pub stat: i8,
    pub bank: i8,
    pub value: i16,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ItemInstance {
    raw: [u8; ITEM_RECORD_SIZE],
}

impl Default for ItemInstance {
    fn default() -> Self {
        Self::empty()
    }
}

impl ItemInstance {
    pub fn empty() -> Self {
        let mut raw = [0xff; ITEM_RECORD_SIZE];
        raw[2] = 0;
        raw[3] = 0;
        raw[4] = 0;
        raw[5] = 0xff;
        raw[6] = 0;
        raw[7] = 0;
        raw[8] = 0;
        raw[9] = 0;
        raw[10] = 0;
        raw[11] = 0;
        Self { raw }
    }

    pub fn from_definition(definition: &ItemDefinition<'_>, quantity: i32) -> Option<Self> {
        let mut item = Self::empty();
        item.set_item_id(definition.item_id());
        let durability = definition.max_durability()? as u8;
        item.set_durability(durability);
        item.set_durability_limit(durability);
        item.set_quantity(quantity);
        let stat = definition.table.unknown_13(definition.row)?;
        if stat != u8::MAX {
            item.raw[12] = stat;
            item.raw[13] = definition.table.unknown_15(definition.row)?;
            item.raw[14..16].copy_from_slice(&definition.table.unknown_14(definition.row)?.to_le_bytes());
        }
        item.raw[10..12].copy_from_slice(&u16::from(definition.table.unknown_12(definition.row)?).to_le_bytes());
        Some(item)
    }

    pub fn from_raw(raw: [u8; ITEM_RECORD_SIZE]) -> Self {
        Self { raw }
    }

    pub fn raw(&self) -> &[u8; ITEM_RECORD_SIZE] {
        &self.raw
    }

    pub fn into_raw(self) -> [u8; ITEM_RECORD_SIZE] {
        self.raw
    }

    pub fn item_id(&self) -> i16 {
        i16::from_le_bytes([self.raw[0], self.raw[1]])
    }

    pub fn set_item_id(&mut self, item_id: i16) {
        self.raw[0..2].copy_from_slice(&item_id.to_le_bytes());
    }

    pub fn is_empty(&self) -> bool {
        self.item_id() == ITEM_ID_INVALID
    }

    pub fn quantity(&self) -> u8 {
        self.raw[4]
    }

    pub fn set_quantity(&mut self, quantity: i32) {
        self.raw[4] = quantity.clamp(0, 99) as u8;
    }

    pub fn add_quantity(&mut self, amount: i32) -> u8 {
        self.set_quantity(i32::from(self.quantity()).wrapping_add(amount));
        self.quantity()
    }

    pub fn stat_modifiers(&self) -> [ItemStatModifier; 4] {
        std::array::from_fn(|index| {
            let offset = 12 + index * 4;
            ItemStatModifier {
                stat: self.raw[offset] as i8,
                bank: self.raw[offset + 1] as i8,
                value: i16::from_le_bytes([self.raw[offset + 2], self.raw[offset + 3]]),
            }
        })
    }

    pub fn durability(&self) -> u8 {
        self.raw[2]
    }

    pub fn set_durability(&mut self, durability: u8) {
        self.raw[2] = durability;
    }

    pub fn durability_limit(&self) -> u8 {
        self.raw[3]
    }

    pub fn set_durability_limit(&mut self, durability_limit: u8) {
        self.raw[3] = durability_limit;
    }

    pub fn raw_byte(&self, offset: usize) -> Option<u8> {
        self.raw.get(offset).copied()
    }

    pub fn set_raw_byte(&mut self, offset: usize, value: u8) -> bool {
        if let Some(byte) = self.raw.get_mut(offset) {
            *byte = value;
            true
        } else {
            false
        }
    }

    pub fn is_alarm_repair(&self) -> bool {
        let limit = self.durability_limit();
        limit != 0 && self.durability() <= limit / 5
    }

    pub fn is_can_mount_quick(&self, definition: &ItemDefinition<'_>) -> bool {
        matches!(
            definition.type_code(),
            Some(10 | 11 | 13 | 25 | 26 | 27 | 28)
        )
    }

    pub fn is_equip(&self, definition: &ItemDefinition<'_>) -> bool {
        matches!(definition.item_category(), Some(0 | 1 | 4))
            && definition.item_id() != ITEM_ID_EXCLUDED_FROM_EQUIPMENT
    }

    pub fn is_quest_item(&self, definition: &ItemDefinition<'_>) -> bool {
        definition.item_category() == Some(5) && matches!(definition.type_code(), Some(31 | 32))
    }

    pub fn is_broken(&self, definition: &ItemDefinition<'_>) -> bool {
        definition.max_durability().unwrap_or(0) > 0 && self.durability() == 0
    }

    pub fn can_upgrade_by_upgrade_stone(&self, definition: &ItemDefinition<'_>) -> bool {
        self.raw[4] != 0
            && definition.max_durability().unwrap_or(0) > 0
            && self.raw[6] == 0
            && definition.type_code() != Some(9)
    }

    pub fn is_limit_up_max_durability(&self, definition: &ItemDefinition<'_>) -> bool {
        let max_durability = u32::from(definition.max_durability().unwrap_or(0));
        u32::from(self.durability_limit()) >= max_durability * 2
    }
}

#[derive(Clone, Copy, Debug)]
pub struct ItemDefinition<'a> {
    table: &'a XlsItem,
    row: usize,
}

impl<'a> ItemDefinition<'a> {
    pub fn item_id(&self) -> i16 {
        self.row as i16
    }

    pub fn row(&self) -> usize {
        self.row
    }

    pub fn raw_record(&self) -> Option<&'a [u8]> {
        self.table.raw_record(self.row)
    }

    pub fn item_subtype(&self) -> Option<u8> {
        self.table.item_subtype(self.row)
    }

    pub fn name(&self) -> Option<&'a [u8]> {
        self.table.name(self.row)
    }

    pub fn item_category(&self) -> Option<u8> {
        self.table.item_category(self.row)
    }

    pub fn is_stackable(&self) -> Option<bool> {
        self.table.unknown_6(self.row).map(|value| value == 1)
    }

    pub fn type_code(&self) -> Option<u8> {
        self.table.unknown_8(self.row)
    }

    pub fn max_durability(&self) -> Option<u16> {
        self.table.max_durability(self.row)
    }
}

#[derive(Debug)]
pub struct ItemCatalog<'a> {
    table: &'a XlsItem,
}

impl<'a> ItemCatalog<'a> {
    pub fn new(table: &'a XlsItem) -> Self {
        Self { table }
    }

    pub fn table(&self) -> &'a XlsItem {
        self.table
    }

    pub fn record_count(&self) -> usize {
        self.table.record_count()
    }

    pub fn definition(&self, item_id: i16) -> Option<ItemDefinition<'a>> {
        let row = usize::try_from(item_id).ok()?;
        (row < self.table.record_count()).then_some(ItemDefinition {
            table: self.table,
            row,
        })
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ItemInventory {
    slots: [ItemInstance; INVENTORY_SLOT_COUNT],
    bag_capacities: [u8; 6],
}

impl Default for ItemInventory {
    fn default() -> Self {
        Self::new()
    }
}

impl ItemInventory {
    pub fn new() -> Self {
        Self {
            slots: [ItemInstance::empty(); INVENTORY_SLOT_COUNT],
            bag_capacities: [18; 6],
        }
    }

    pub const fn slot_count() -> usize {
        INVENTORY_SLOT_COUNT
    }

    pub const fn serialized_item_bytes() -> usize {
        INVENTORY_ITEM_BYTES
    }

    pub const fn serialized_size() -> usize {
        INVENTORY_SERIALIZED_SIZE
    }

    pub fn bag_slots(&self, bag: usize) -> Option<std::ops::Range<usize>> {
        let capacity = usize::from(*self.bag_capacities.get(bag)?);
        Some(bag * 48..bag * 48 + capacity)
    }

    pub fn insert_in_bag(&mut self, item: ItemInstance, catalog: &ItemCatalog<'_>) -> Option<usize> {
        let definition = catalog.definition(item.item_id())?;
        let bag = usize::from(definition.item_category()?);
        let slots = self.bag_slots(bag)?;
        let stackable = definition.is_stackable()?;
        if item.quantity() == 0 || item.quantity() > 99 || (!stackable && item.quantity() != 1) { return None; }
        let mut updated = self.clone();
        let mut remaining = item.quantity();
        let mut last = None;
        while remaining > 0 {
            let index = if stackable {
                updated.stack_target_in(item.item_id(), slots.clone(), catalog)
                    .or_else(|| updated.first_free_slot_in(slots.clone()))?
            } else {
                updated.first_free_slot_in(slots.clone())?
            };
            let target = &mut updated.slots[index];
            if target.quantity() == 0 {
                *target = item;
                target.set_quantity(0);
            }
            let count = if stackable { remaining.min(99 - target.quantity()) } else { 1 };
            target.add_quantity(i32::from(count));
            remaining -= count;
            last = Some(index);
        }
        *self = updated;
        last
    }

    pub fn grant_title_item(
        &mut self,
        catalog: &ItemCatalog<'_>,
        item_tid: i16,
        quality: i32,
        charge: Option<&crate::tables::XlsChargeItem>,
    ) -> Result<TitleItemGrant, TitleGrantError> {
        let definition = catalog.definition(item_tid).ok_or(TitleGrantError::InvalidItem)?;
        let mut item = ItemInstance::from_definition(&definition, 1).ok_or(TitleGrantError::InvalidItem)?;
        item.raw[8..10].copy_from_slice(&(quality.clamp(0, 4) as u16).to_le_bytes());
        if ((0x388..=0x38a).contains(&item_tid) || (0x3a3..=0x3ba).contains(&item_tid)) && (item.raw[5] as i8) < 0 {
            let charge = charge.ok_or(TitleGrantError::MissingChargeTable)?;
            for row in 0..charge.record_count() {
                if charge.unknown_0(row).ok_or(TitleGrantError::InvalidItem)? as i16 == item_tid {
                    item.raw[5] = row as u8;
                    break;
                }
            }
        }
        let bag = usize::from(definition.item_category().ok_or(TitleGrantError::InvalidItem)?);
        let limit = match bag { 0..=3 => 48, 4 => 48, 5 => 12, _ => return Err(TitleGrantError::UnsupportedBag) };
        let capacity = usize::from(self.bag_capacities[bag]);
        if capacity > 48 { return Err(TitleGrantError::UnsupportedBag); }
        let slots = self.bag_slots(bag).ok_or(TitleGrantError::UnsupportedBag)?;
        let stackable = definition.is_stackable().ok_or(TitleGrantError::InvalidItem)?;
        let target = if stackable {
            self.stack_target_in(item_tid, slots.clone(), catalog).or_else(|| self.first_free_slot_in(slots))
        } else {
            self.first_free_slot_in(slots)
        };
        let target = target.or_else(|| {
            if bag >= 4 && capacity < limit {
                self.bag_capacities[bag] = (self.bag_capacities[bag].wrapping_add(1).min(limit as u8)).max(18);
                self.first_free_slot_in(self.bag_slots(bag)?)
            } else { None }
        });
        if let Some(index) = target {
            if self.slots[index].quantity() == 0 { self.slots[index] = item; }
            else { self.slots[index].add_quantity(1); }
        }
        Ok(TitleItemGrant { item, slot: target })
    }

    pub fn slots(&self) -> &[ItemInstance; INVENTORY_SLOT_COUNT] {
        &self.slots
    }

    pub fn slot(&self, index: usize) -> Option<&ItemInstance> {
        self.slots.get(index)
    }

    pub fn slot_mut(&mut self, index: usize) -> Option<&mut ItemInstance> {
        self.slots.get_mut(index)
    }

    pub fn equipped_item(&self, equipment: &[i32; 10], position: usize) -> Option<&ItemInstance> {
        let index = usize::try_from(*equipment.get(position)?).ok()?;
        self.slot(index).filter(|item| !item.is_empty())
    }

    pub fn equipped_modifiers(&self, equipment: &[i32; 10], catalog: &ItemCatalog<'_>) -> Option<Vec<ItemStatModifier>> {
        let mut modifiers = Vec::new();
        for index in equipment {
            if *index == -1 {
                continue;
            }
            let item = self.slot(usize::try_from(*index).ok()?)?;
            if item.is_empty() || item.raw[4] == 0 {
                continue;
            }
            let definition = catalog.definition(item.item_id())?;
            definition.max_durability()?;
            if !item.is_broken(&definition) {
                modifiers.extend(item.stat_modifiers());
            }
        }
        Some(modifiers)
    }

    pub fn occupied_count(&self) -> usize {
        self.slots.iter().filter(|item| !item.is_empty()).count()
    }

    pub fn first_empty_slot(&self) -> Option<usize> {
        self.slots.iter().position(ItemInstance::is_empty)
    }

    pub fn first_free_slot_in(&self, slots: std::ops::Range<usize>) -> Option<usize> {
        let start = slots.start;
        self.slots.get(slots)?.iter().position(|item| item.quantity() == 0).map(|index| start + index)
    }

    pub fn stack_target_in(&self, item_id: i16, slots: std::ops::Range<usize>, catalog: &ItemCatalog<'_>) -> Option<usize> {
        if !catalog.definition(item_id)?.is_stackable()? { return None; }
        let start = slots.start;
        self.slots.get(slots)?.iter().position(|item| item.item_id() == item_id && (1..99).contains(&item.quantity())).map(|index| start + index)
    }

    pub fn find_item(&self, item_id: i16) -> Option<usize> {
        self.slots
            .iter()
            .position(|item| !item.is_empty() && item.item_id() == item_id)
    }

    pub fn insert(&mut self, item: ItemInstance) -> Option<usize> {
        if item.is_empty() {
            return None;
        }
        let slot = self.first_empty_slot()?;
        self.slots[slot] = item;
        Some(slot)
    }

    pub fn remove(&mut self, index: usize) -> Option<ItemInstance> {
        let item = *self.slots.get(index)?;
        if item.is_empty() {
            return None;
        }
        self.slots[index] = ItemInstance::empty();
        Some(item)
    }

    pub fn clear(&mut self) {
        self.slots.fill(ItemInstance::empty());
    }
}

pub type Inventory = ItemInventory;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PlayerInventory {
    pub items: ItemInventory,
    pub equipment: [i32; 10],
    pub potion_quick_slot: usize,
}

impl PlayerInventory {
    pub fn save_bytes(&self) -> Vec<u8> {
        let mut bytes = Vec::with_capacity(10812);
        bytes.extend_from_slice(b"Z3PI");
        bytes.extend_from_slice(&1u16.to_le_bytes());
        bytes.extend_from_slice(&self.items.bag_capacities);
        for item in self.items.slots() { bytes.extend_from_slice(item.raw()); }
        for index in self.equipment { bytes.extend_from_slice(&index.to_le_bytes()); }
        bytes.extend_from_slice(&(self.potion_quick_slot as u32).to_le_bytes());
        let checksum = bytes.iter().fold(2166136261u32, |hash, byte| (hash ^ u32::from(*byte)).wrapping_mul(16777619));
        bytes.extend_from_slice(&checksum.to_le_bytes());
        bytes
    }

    pub fn from_save(bytes: &[u8], catalog: &ItemCatalog<'_>) -> Option<Self> {
        let checksum_offset = 12 + INVENTORY_ITEM_BYTES + 44;
        if bytes.len() != checksum_offset + 4 || &bytes[..6] != b"Z3PI\x01\x00" { return None; }
        let checksum = bytes[..checksum_offset].iter().fold(2166136261u32, |hash, byte| (hash ^ u32::from(*byte)).wrapping_mul(16777619));
        if u32::from_le_bytes(bytes[checksum_offset..].try_into().ok()?) != checksum { return None; }
        let mut items = ItemInventory::new();
        items.bag_capacities.copy_from_slice(&bytes[6..12]);
        if items.bag_capacities.iter().any(|capacity| *capacity > 48) { return None; }
        for (index, raw) in bytes[12..12 + INVENTORY_ITEM_BYTES].chunks_exact(ITEM_RECORD_SIZE).enumerate() {
            let item = ItemInstance::from_raw(raw.try_into().ok()?);
            if item.quantity() > 99 { return None; }
            if item.quantity() != 0 { catalog.definition(item.item_id())?; }
            items.slots[index] = item;
        }
        let mut equipment = [-1; 10];
        for (position, raw) in bytes[12 + INVENTORY_ITEM_BYTES..checksum_offset - 4].chunks_exact(4).enumerate() {
            let index = i32::from_le_bytes(raw.try_into().ok()?);
            if index != -1 {
                let item = items.slot(usize::try_from(index).ok()?)?;
                if item.quantity() == 0 { return None; }
                let definition = catalog.definition(item.item_id())?;
                if !item.is_equip(&definition) || definition.type_code()? as usize != position { return None; }
            }
            equipment[position] = index;
        }
        let potion_quick_slot = u32::from_le_bytes(bytes[checksum_offset - 4..checksum_offset].try_into().ok()?) as usize;
        if potion_quick_slot >= INVENTORY_SLOT_COUNT { return None; }
        Some(Self { items, equipment, potion_quick_slot })
    }

    pub fn new_game(catalog: &ItemCatalog<'_>, drop_table: &crate::tables::XlsDropItem, player_class: u8) -> Option<Self> {
        if player_class > 3 { return None; }
        let stride = i16::from(drop_table.table().field_u8(0, 0)? as i8);
        let weapon_id = i16::from(player_class).checked_mul(stride)?;
        let mut items = ItemInventory::new();
        let weapon = ItemInstance::from_definition(&catalog.definition(weapon_id)?, 1)?;
        let weapon_slot = items.insert_in_bag(weapon, catalog)?;
        let mut equipment = [-1; 10];
        equipment[0] = weapon_slot as i32;
        for id in 792..796 {
            items.insert_in_bag(ItemInstance::from_definition(&catalog.definition(id)?, 1)?, catalog)?;
        }
        items.insert_in_bag(ItemInstance::from_definition(&catalog.definition(788)?, 2)?, catalog)?;
        let potion_quick_slot = items.insert_in_bag(ItemInstance::from_definition(&catalog.definition(772)?, 5)?, catalog)?;
        items.insert_in_bag(ItemInstance::from_definition(&catalog.definition(868)?, 1)?, catalog)?;
        let mut origin = ItemInstance::from_definition(&catalog.definition(931)?, 2)?;
        origin.raw[5] = 0;
        items.insert_in_bag(origin, catalog)?;
        Some(Self { items, equipment, potion_quick_slot })
    }
}
