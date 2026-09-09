use crate::script::ScriptProgram;
use crate::tables::{StrQuestComplete, StrQuestDetail, StrQuestSum, XlsQUEST};
use std::fmt;
use std::collections::BTreeSet;

pub const QUEST_SLOT_COUNT: usize = 9;
pub const QUEST_SLOT_STRIDE: usize = 0x10;
pub const QUEST_SLOT_BASE_OFFSET: usize = 0x8c;

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub enum NpcQuestPhase {
    Offer,
    Reminder,
    TurnIn,
    Redirect,
}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub enum NpcQuestIndicator {
    Available,
    PendingTurnIn,
    TalkObjective,
    ReadyTurnIn,
}

impl NpcQuestIndicator {
    pub fn minimap_game_ui_image_index(self) -> usize {
        match self {
            Self::Available => 11,
            Self::PendingTurnIn => 12,
            Self::TalkObjective | Self::ReadyTurnIn => 13,
        }
    }
}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub struct NpcQuestSelection {
    pub quest_id: u16,
    pub phase: NpcQuestPhase,
}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub enum MobQuestAction {
    ReadyFeedback { quest_id: u16 },
    StartScript { script_id: u8 },
    RequestPhase3 { quest_id: u16 },
    CleanupSpecialActor,
}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub enum QuestType {
    Main,
    Side,
    Sub,
    Unknown(u8),
}

impl QuestType {
    pub fn raw(self) -> u8 {
        match self {
            Self::Main => 0,
            Self::Side => 1,
            Self::Sub => 2,
            Self::Unknown(value) => value,
        }
    }
}

impl From<u8> for QuestType {
    fn from(value: u8) -> Self {
        match value {
            0 => Self::Main,
            1 => Self::Side,
            2 => Self::Sub,
            value => Self::Unknown(value),
        }
    }
}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub enum QuestState {
    Inactive,
    Active,
    Ready,
    Completed,
    Unknown(u8),
}

impl QuestState {
    pub fn raw(self) -> u8 {
        match self {
            Self::Inactive => 255,
            Self::Active => 1,
            Self::Ready => 2,
            Self::Completed => 3,
            Self::Unknown(value) => value,
        }
    }
}

impl From<u8> for QuestState {
    fn from(value: u8) -> Self {
        match value {
            255 => Self::Inactive,
            1 => Self::Active,
            2 => Self::Ready,
            3 => Self::Completed,
            value => Self::Unknown(value),
        }
    }
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct QuestCondition {
    kind: u8,
    target_id: u16,
    required: u8,
}

impl QuestCondition {
    pub fn kind(&self) -> u8 {
        self.kind
    }

    pub fn target_id(&self) -> u16 {
        self.target_id
    }

    pub fn required(&self) -> u8 {
        self.required
    }
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct QuestReward {
    experience_base: u16,
    money_base: u32,
    reward_type: u8,
    item_tid: u16,
    item_quantity: u8,
}

impl QuestReward {
    pub fn experience_base(&self) -> u16 { self.experience_base }

    pub fn money_base(&self) -> u32 { self.money_base }

    pub fn reward_type(&self) -> u8 {
        self.reward_type
    }

    pub fn item_tid(&self) -> u16 {
        self.item_tid
    }

    pub fn item_quantity(&self) -> u8 {
        self.item_quantity
    }
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct QuestText {
    summary: Option<Vec<u8>>,
    detail: Option<Vec<u8>>,
    complete: Option<Vec<u8>>,
}

impl QuestText {
    pub fn summary(&self) -> Option<&[u8]> {
        self.summary.as_deref()
    }

    pub fn detail(&self) -> Option<&[u8]> {
        self.detail.as_deref()
    }

    pub fn complete(&self) -> Option<&[u8]> {
        self.complete.as_deref()
    }

    pub fn summary_lossy(&self) -> Option<String> {
        self.summary
            .as_deref()
            .map(|value| String::from_utf8_lossy(value).into_owned())
    }

    pub fn detail_lossy(&self) -> Option<String> {
        self.detail
            .as_deref()
            .map(|value| String::from_utf8_lossy(value).into_owned())
    }

    pub fn complete_lossy(&self) -> Option<String> {
        self.complete
            .as_deref()
            .map(|value| String::from_utf8_lossy(value).into_owned())
    }
}

#[derive(Debug, Clone, Copy)]
pub struct QuestDisplayReward<'a> {
    pub item_name: Option<&'a [u8]>,
    pub experience: i32,
    pub money: i32,
}

fn quest_format(template: &[u8], arguments: &[&[u8]]) -> Option<Vec<u8>> {
    let mut output = Vec::new();
    let mut arguments = arguments.iter();
    let mut position = 0;
    while position < template.len() {
        if template[position] != b'%' {
            output.push(template[position]);
        } else {
            position += 1;
            match *template.get(position)? {
                b'%' => output.push(b'%'),
                b's' | b'd' => output.extend_from_slice(arguments.next()?),
                _ => return None,
            }
        }
        position += 1;
    }
    arguments.next().is_none().then_some(output)
}

impl QuestDefinition {
    pub fn effective_scalar_rewards(&self, selected_save_mode: u8, balance: Option<&crate::GxlTable>) -> Option<(i32, i32)> {
        let experience = i32::from(self.reward.experience_base as i16);
        let money = self.reward.money_base as i32;
        if selected_save_mode != 1 { return Some((experience, money)); }
        let balance = balance?;
        Some((
            crate::combat::stat_percent_adjust(experience, i32::from(balance.field_i16(20, 0)?), true),
            crate::combat::stat_percent_adjust(money, i32::from(balance.field_i16(21, 0)?), true),
        ))
    }

    pub fn ordinary_completion_body(&self, code: &crate::tables::StrCODE, items: &crate::tables::XlsItem) -> Option<Vec<u8>> {
        if self.condition.kind == 4 { return None; }
        let item_name = match self.reward.reward_type {
            u8::MAX => None,
            0 => {
                let catalog = crate::inventory::ItemCatalog::new(items);
                let item = catalog.definition(i16::try_from(self.reward.item_tid).ok()?)?;
                if item.item_category()? != 2 || !item.is_stackable()? || !(1..=99).contains(&self.reward.item_quantity) {
                    return None;
                }
                Some(item.name()?)
            }
            _ => return None,
        };
        let (experience, money) = self.effective_scalar_rewards(0, None)?;
        self.completion_body(code, QuestDisplayReward { item_name, experience, money })
    }

    pub fn offer_body(&self, code: &crate::tables::StrCODE, npcs: &crate::tables::XlsNPC) -> Option<Vec<u8>> {
        let mut output = quest_format(b"!cFFFF00%s!N", &[self.text.summary()?])?;
        if self.unknown.field_10 != 0 {
            let name = npcs.name(usize::from(self.unknown.field_10))?;
            output.extend(quest_format(code.get(29)?, &[name])?);
        }
        output.extend(quest_format(b"!cFFFFFF%s!N!N", &[self.text.detail()?])?);
        Some(output)
    }

    pub fn completion_body(&self, code: &crate::tables::StrCODE, reward: QuestDisplayReward<'_>) -> Option<Vec<u8>> {
        let mut output = quest_format(b"!cFFFFFF%s!N!N", &[self.text.complete()?])?;
        output.extend_from_slice(b"!cFFFFFF");
        output.extend_from_slice(code.get(25)?);
        let mut previous = false;
        if self.reward.reward_type != u8::MAX && (self.reward.item_quantity as i8) > 0 {
            let quantity = (self.reward.item_quantity as i8).to_string();
            let item = match self.reward.reward_type {
                0 => quest_format(b"%s x%d", &[reward.item_name?, quantity.as_bytes()])?,
                1 => quest_format(code.get(26)?, &[quantity.as_bytes()])?,
                _ => Vec::new(),
            };
            output.extend_from_slice(b"!cFFFFFF");
            output.extend(item);
            previous = true;
        }
        for (value, template, color) in [(reward.experience, 27, b"!c00FF00"), (reward.money, 28, b"!cFFD700")] {
            if value != 0 {
                if previous { output.extend_from_slice(b"!cFFFFFF!N"); }
                output.extend_from_slice(color);
                output.extend(quest_format(code.get(template)?, &[value.to_string().as_bytes()])?);
                previous = true;
            }
        }
        Some(output)
    }
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct QuestUnknownFields {
    pub field_2: u8,
    pub field_3: u16,
    pub field_5: u8,
    pub field_9: u8,
    pub field_10: u8,
    pub field_11: u16,
    pub field_12: u32,
    pub field_16: u8,
    pub field_17: u8,
    pub field_18: u16,
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct QuestDefinition {
    id: u16,
    name: Vec<u8>,
    quest_type: QuestType,
    next_quest_id: u8,
    prerequisite_quest_id: u8,
    condition: QuestCondition,
    reward: QuestReward,
    text: QuestText,
    unknown: QuestUnknownFields,
}

impl QuestDefinition {
    pub fn id(&self) -> u16 {
        self.id
    }

    pub fn name(&self) -> &[u8] {
        &self.name
    }

    pub fn name_lossy(&self) -> String {
        String::from_utf8_lossy(&self.name).into_owned()
    }

    pub fn quest_type(&self) -> QuestType {
        self.quest_type
    }

    pub fn next_quest_id(&self) -> u8 {
        self.next_quest_id
    }

    pub fn prerequisite_quest_id(&self) -> u8 {
        self.prerequisite_quest_id
    }

    pub fn condition(&self) -> &QuestCondition {
        &self.condition
    }

    pub fn reward(&self) -> &QuestReward {
        &self.reward
    }

    pub fn text(&self) -> &QuestText {
        &self.text
    }

    pub fn unknown(&self) -> &QuestUnknownFields {
        &self.unknown
    }
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub enum QuestDataError {
    MissingField { row: usize, field: &'static str },
}

impl fmt::Display for QuestDataError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingField { row, field } => {
                write!(formatter, "quest row {row} is missing {field}")
            }
        }
    }
}

impl std::error::Error for QuestDataError {}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct QuestCatalog {
    definitions: Vec<QuestDefinition>,
}

impl QuestCatalog {
    pub fn from_tables(
        quests: &XlsQUEST,
        summaries: &StrQuestSum,
        details: &StrQuestDetail,
        completions: &StrQuestComplete,
    ) -> Result<Self, QuestDataError> {
        let mut definitions = Vec::with_capacity(quests.record_count());
        for row in 0..quests.record_count() {
            let required =
                |value: Option<u8>, field| value.ok_or(QuestDataError::MissingField { row, field });
            let required_u16 = |value: Option<u16>, field| {
                value.ok_or(QuestDataError::MissingField { row, field })
            };
            let required_u32 = |value: Option<u32>, field| {
                value.ok_or(QuestDataError::MissingField { row, field })
            };
            let name = quests
                .name(row)
                .ok_or(QuestDataError::MissingField { row, field: "name" })?
                .to_vec();
            let quest_type = required(quests.quest_type(row), "quest_type")?;
            let next_quest_id = required(quests.unknown_2(row), "next_quest_id")?;
            let prerequisite_quest_id = required(quests.unknown_4(row), "prerequisite_quest_id")?;
            let condition = QuestCondition {
                kind: required(quests.unknown_6(row), "condition.kind")?,
                target_id: required_u16(quests.unknown_7(row), "condition.target_id")?,
                required: required(quests.unknown_8(row), "condition.required")?,
            };
            let reward = QuestReward {
                experience_base: required_u16(quests.unknown_11(row), "reward.experience_base")?,
                money_base: required_u32(quests.unknown_12(row), "reward.money_base")?,
                reward_type: required(quests.reward_type(row), "reward.reward_type")?,
                item_tid: required_u16(quests.reward_item_tid(row), "reward.item_tid")?,
                item_quantity: required(quests.reward_item_quantity(row), "reward.item_quantity")?,
            };
            let unknown = QuestUnknownFields {
                field_2: required(quests.unknown_2(row), "field_2")?,
                field_3: required_u16(quests.unknown_3(row), "field_3")?,
                field_5: required(quests.unknown_5(row), "field_5")?,
                field_9: required(quests.unknown_9(row), "field_9")?,
                field_10: required(quests.unknown_10(row), "field_10")?,
                field_11: required_u16(quests.unknown_11(row), "field_11")?,
                field_12: required_u32(quests.unknown_12(row), "field_12")?,
                field_16: required(quests.unknown_16(row), "field_16")?,
                field_17: required(quests.unknown_17(row), "field_17")?,
                field_18: required_u16(quests.unknown_18(row), "field_18")?,
            };
            let text = QuestText {
                summary: row.checked_sub(1).and_then(|index| summaries.get(index)).map(ToOwned::to_owned),
                detail: row.checked_sub(1).and_then(|index| details.get(index)).map(ToOwned::to_owned),
                complete: row.checked_sub(1).and_then(|index| completions.get(index)).map(ToOwned::to_owned),
            };
            definitions.push(QuestDefinition {
                id: row as u16,
                name,
                quest_type: QuestType::from(quest_type),
                next_quest_id,
                prerequisite_quest_id,
                condition,
                reward,
                text,
                unknown,
            });
        }
        Ok(Self { definitions })
    }

    pub fn len(&self) -> usize {
        self.definitions.len()
    }

    pub fn is_empty(&self) -> bool {
        self.definitions.is_empty()
    }

    pub fn get(&self, id: u16) -> Option<&QuestDefinition> {
        self.definitions.get(id as usize)
    }

    pub fn iter(&self) -> impl Iterator<Item = &QuestDefinition> {
        self.definitions.iter()
    }
}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub struct QuestConditionEvent {
    kind: u8,
    target_id: u16,
    amount: u8,
}

impl QuestConditionEvent {
    pub fn new(kind: u8, target_id: u16) -> Self {
        Self {
            kind,
            target_id,
            amount: 1,
        }
    }

    pub fn with_amount(kind: u8, target_id: u16, amount: u8) -> Self {
        Self {
            kind,
            target_id,
            amount,
        }
    }

    pub fn kind(&self) -> u8 {
        self.kind
    }

    pub fn target_id(&self) -> u16 {
        self.target_id
    }

    pub fn amount(&self) -> u8 {
        self.amount
    }
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct QuestRuntime {
    quest_id: u16,
    state: QuestState,
    current: u8,
}

impl QuestRuntime {
    pub fn new(definition: &QuestDefinition) -> Self {
        Self {
            quest_id: definition.id,
            state: QuestState::Inactive,
            current: 0,
        }
    }

    pub fn quest_id(&self) -> u16 {
        self.quest_id
    }

    pub fn state(&self) -> QuestState {
        self.state
    }

    pub fn current(&self) -> u8 {
        self.current
    }

    pub fn start(&mut self) -> bool {
        if self.state != QuestState::Inactive {
            return false;
        }
        self.current = 0;
        self.state = QuestState::Active;
        true
    }

    pub fn apply_event(
        &mut self,
        definition: &QuestDefinition,
        event: QuestConditionEvent,
    ) -> bool {
        if self.state != QuestState::Active
            || event.kind != definition.condition.kind
            || event.target_id != definition.condition.target_id
        {
            return false;
        }
        self.current = self
            .current
            .saturating_add(event.amount)
            .min(definition.condition.required);
        if self.current >= definition.condition.required {
            self.state = QuestState::Ready;
        }
        true
    }

    pub fn force_ready(&mut self, definition: &QuestDefinition) -> bool {
        if self.state != QuestState::Active {
            return false;
        }
        self.current = definition.condition.required;
        self.state = QuestState::Ready;
        true
    }

    pub fn claim(&mut self) -> Option<QuestState> {
        if self.state != QuestState::Ready {
            return None;
        }
        self.state = QuestState::Completed;
        Some(self.state)
    }
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct QuestSlot {
    quest_id: u16,
    state: QuestState,
    current: u8,
}

impl QuestSlot {
    pub fn quest_id(&self) -> u16 {
        self.quest_id
    }

    pub fn state(&self) -> QuestState {
        self.state
    }

    pub fn current(&self) -> u8 {
        self.current
    }
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub enum QuestProgressionError {
    UnknownQuest(u16),
    AlreadyTracked(u16),
    PrerequisiteIncomplete { quest_id: u16, prerequisite_id: u16 },
    NoFreeSlot,
    InvalidSave,
    NotTracked(u16),
    InvalidTransition { quest_id: u16, state: QuestState },
}

impl fmt::Display for QuestProgressionError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownQuest(id) => write!(formatter, "unknown quest {id}"),
            Self::AlreadyTracked(id) => write!(formatter, "quest {id} is already tracked"),
            Self::PrerequisiteIncomplete {
                quest_id,
                prerequisite_id,
            } => write!(
                formatter,
                "quest {quest_id} requires completed quest {prerequisite_id}"
            ),
            Self::InvalidSave => write!(formatter, "invalid native quest save"),
            Self::NoFreeSlot => write!(formatter, "quest save slots are full"),
            Self::NotTracked(id) => write!(formatter, "quest {id} is not tracked"),
            Self::InvalidTransition { quest_id, state } => {
                write!(
                    formatter,
                    "quest {quest_id} cannot transition from {state:?}"
                )
            }
        }
    }
}

impl std::error::Error for QuestProgressionError {}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct QuestProgression {
    completed: BTreeSet<u16>,
    slots: [Option<QuestSlot>; QUEST_SLOT_COUNT],
}

impl Default for QuestProgression {
    fn default() -> Self {
        Self {
            completed: BTreeSet::new(),
            slots: std::array::from_fn(|_| None),
        }
    }
}

impl QuestProgression {
    pub fn save_bytes(&self) -> Vec<u8> {
        let mut bytes = b"Z3QP\x01\0\0\0".to_vec();
        bytes.extend_from_slice(&(self.completed.len() as u32).to_le_bytes());
        for slot in &self.slots {
            if let Some(slot) = slot {
                bytes.extend_from_slice(&slot.quest_id.to_le_bytes());
                bytes.extend_from_slice(&[slot.state.raw(), slot.current]);
            } else {
                bytes.extend_from_slice(&[255, 255, 0, 0]);
            }
        }
        for id in &self.completed {
            bytes.extend_from_slice(&id.to_le_bytes());
        }
        bytes
    }

    pub fn restore_bytes(&mut self, catalog: &QuestCatalog, bytes: &[u8]) -> Result<(), QuestProgressionError> {
        let invalid = QuestProgressionError::InvalidSave;
        let base = 12 + QUEST_SLOT_COUNT * 4;
        if bytes.len() < base || &bytes[..8] != b"Z3QP\x01\0\0\0" {
            return Err(invalid);
        }
        let count = u32::from_le_bytes(bytes[8..12].try_into().unwrap()) as usize;
        if count > catalog.len() || bytes.len() != base + count * 2 {
            return Err(invalid);
        }
        let mut restored = Self::default();
        let mut seen = BTreeSet::new();
        for (slot, record) in restored.slots.iter_mut().zip(bytes[12..base].chunks_exact(4)) {
            if record == [255, 255, 0, 0] {
                continue;
            }
            let id = u16::from_le_bytes(record[..2].try_into().unwrap());
            let definition = catalog.get(id).ok_or(QuestProgressionError::InvalidSave)?;
            let state = QuestState::from(record[2]);
            if !seen.insert(id) || !matches!(state, QuestState::Active | QuestState::Ready)
                || record[3] > definition.condition.required
                || (state == QuestState::Ready && record[3] != definition.condition.required)
            {
                return Err(invalid);
            }
            *slot = Some(QuestSlot { quest_id: id, state, current: record[3] });
        }
        for record in bytes[base..].chunks_exact(2) {
            let id = u16::from_le_bytes(record.try_into().unwrap());
            if catalog.get(id).is_none() || !seen.insert(id) {
                return Err(invalid);
            }
            restored.completed.insert(id);
        }
        *self = restored;
        Ok(())
    }

    pub fn map_start_quest(
        &self,
        catalog: &QuestCatalog,
        game_data: &crate::tables::XlsGameData,
        map_id: u8,
    ) -> Option<u16> {
        for row in [18, 20] {
            if game_data.unknown_0(row)? != u16::from(map_id) {
                continue;
            }
            let quest_id = game_data.unknown_0(row + 1)?;
            let definition = catalog.get(quest_id)?;
            let prerequisite = u16::from(definition.prerequisite_quest_id());
            if self.state(quest_id) == QuestState::Inactive
                && (prerequisite == 0 || self.state(prerequisite) == QuestState::Completed)
            {
                return Some(quest_id);
            }
        }
        None
    }

    pub fn slots(&self) -> &[Option<QuestSlot>; QUEST_SLOT_COUNT] {
        &self.slots
    }

    pub fn destination_quest_gate(&self, catalog: &QuestCatalog, maps: &crate::tables::XlsMap, map_id: u16) -> Option<bool> {
        let quest_id = maps.unknown_12(map_id as usize)?;
        if quest_id == 0 { return Some(false); }
        catalog.get(quest_id)?;
        match self.state(quest_id) {
            QuestState::Inactive => Some(true),
            QuestState::Active | QuestState::Ready | QuestState::Completed => Some(false),
            QuestState::Unknown(_) => None,
        }
    }

    pub fn npc_quest_indicator(&self, catalog: &QuestCatalog, npcs: &crate::tables::XlsNPC, npc_id: u16, game_mode: u32) -> Option<NpcQuestIndicator> {
        if game_mode <= 1 || npc_id as usize >= npcs.record_count() { return None; }
        for slot in self.slots.iter().flatten() {
            let definition = catalog.get(slot.quest_id)?;
            let target = u16::from(definition.unknown.field_10);
            let ready = definition.condition.kind == u8::MAX
                || (slot.current as i8) >= (definition.condition.required as i8);
            if ready {
                if target == npc_id { return Some(NpcQuestIndicator::ReadyTurnIn); }
                continue;
            }
            if definition.condition.kind == 5 && definition.condition.target_id == npc_id {
                return Some(NpcQuestIndicator::TalkObjective);
            }
            if target == npc_id { return Some(NpcQuestIndicator::PendingTurnIn); }
        }
        for index in 0..6 {
            let id = npcs.quest_id(npc_id as usize, index)?;
            if id == 0 || self.state(id) != QuestState::Inactive { continue; }
            let Some(definition) = catalog.get(id) else { continue; };
            let prerequisite = u16::from(definition.prerequisite_quest_id);
            if prerequisite == 0 || self.state(prerequisite) == QuestState::Completed {
                return Some(NpcQuestIndicator::Available);
            }
        }
        None
    }

    pub fn npc_dialogue_selection(&self, catalog: &QuestCatalog, npcs: &crate::tables::XlsNPC, npc_id: u16, newly_ready: Option<u16>, game_mode: u32) -> Option<NpcQuestSelection> {
        if npc_id as usize >= npcs.record_count() { return None; }
        if let Some(quest_id) = newly_ready.filter(|id| *id != 0) {
            if matches!(self.npc_quest_indicator(catalog, npcs, npc_id, game_mode), Some(NpcQuestIndicator::PendingTurnIn | NpcQuestIndicator::TalkObjective)) {
                if let Some(definition) = catalog.get(quest_id) {
                    let target = u16::from(definition.unknown.field_10);
                    if target != 0 && target != npc_id {
                        return Some(NpcQuestSelection { quest_id, phase: NpcQuestPhase::Redirect });
                    }
                }
            }
        }
        self.npc_quest(catalog, npcs, npc_id)
    }

    pub fn npc_quest(
        &self,
        catalog: &QuestCatalog,
        npcs: &crate::tables::XlsNPC,
        npc_id: u16,
    ) -> Option<NpcQuestSelection> {
        let mut offered = [0u16; 6];
        for (index, id) in offered.iter_mut().enumerate() {
            *id = npcs.quest_id(npc_id as usize, index)?;
        }
        for slot in self.slots.iter().flatten() {
            let definition = catalog.get(slot.quest_id)?;
            let ready = definition.condition.kind == u8::MAX
                || (slot.current as i8) >= (definition.condition.required as i8);
            let phase = if ready {
                if u16::from(definition.unknown.field_10) != npc_id { continue; }
                NpcQuestPhase::TurnIn
            } else {
                if !offered.contains(&slot.quest_id) { continue; }
                NpcQuestPhase::Reminder
            };
            return Some(NpcQuestSelection { quest_id: slot.quest_id, phase });
        }
        let quest_id = offered.into_iter().find(|id| *id != 0 && self.state(*id) == QuestState::Inactive)?;
        let definition = catalog.get(quest_id)?;
        if definition.prerequisite_quest_id != 0
            && self.state(u16::from(definition.prerequisite_quest_id)) != QuestState::Completed {
            return None;
        }
        Some(NpcQuestSelection { quest_id, phase: NpcQuestPhase::Offer })
    }

    pub fn state(&self, quest_id: u16) -> QuestState {
        if self.completed.contains(&quest_id) {
            return QuestState::Completed;
        }
        self.slots
            .iter()
            .flatten()
            .find(|slot| slot.quest_id == quest_id)
            .map_or(QuestState::Inactive, |slot| slot.state)
    }

    pub fn script_state_bytes(&self) -> [u8; 140] {
        std::array::from_fn(|index| self.state(index as u16).raw())
    }

    pub fn respond_to_offer(&mut self, catalog: &QuestCatalog, quest_id: u16, choice: u16) -> Result<bool, QuestProgressionError> {
        let definition = catalog.get(quest_id).ok_or(QuestProgressionError::UnknownQuest(quest_id))?;
        if definition.quest_type() != QuestType::Main && choice != 0 {
            return Ok(false);
        }
        self.start(catalog, quest_id)?;
        Ok(true)
    }

    pub fn start(
        &mut self,
        catalog: &QuestCatalog,
        quest_id: u16,
    ) -> Result<(), QuestProgressionError> {
        let definition = catalog
            .get(quest_id)
            .ok_or(QuestProgressionError::UnknownQuest(quest_id))?;
        if self.state(quest_id) != QuestState::Inactive {
            return Err(QuestProgressionError::AlreadyTracked(quest_id));
        }
        let prerequisite_id = u16::from(definition.prerequisite_quest_id());
        if prerequisite_id != 0 && self.state(prerequisite_id) != QuestState::Completed {
            return Err(QuestProgressionError::PrerequisiteIncomplete {
                quest_id,
                prerequisite_id,
            });
        }
        let slot = self
            .slots
            .iter_mut()
            .find(|slot| slot.is_none())
            .ok_or(QuestProgressionError::NoFreeSlot)?;
        *slot = Some(QuestSlot {
            quest_id,
            state: QuestState::Active,
            current: 0,
        });
        Ok(())
    }

    pub fn apply_event(
        &mut self,
        catalog: &QuestCatalog,
        quest_id: u16,
        event: QuestConditionEvent,
    ) -> Result<bool, QuestProgressionError> {
        let definition = catalog
            .get(quest_id)
            .ok_or(QuestProgressionError::UnknownQuest(quest_id))?;
        let slot = self
            .slots
            .iter_mut()
            .flatten()
            .find(|slot| slot.quest_id == quest_id)
            .ok_or(QuestProgressionError::NotTracked(quest_id))?;
        if slot.state != QuestState::Active {
            return Err(QuestProgressionError::InvalidTransition {
                quest_id,
                state: slot.state,
            });
        }
        if event.kind() != definition.condition.kind
            || event.target_id() != definition.condition.target_id
        {
            return Ok(false);
        }
        slot.current = slot
            .current
            .saturating_add(event.amount())
            .min(definition.condition.required);
        if slot.current >= definition.condition.required {
            slot.state = QuestState::Ready;
        }
        Ok(true)
    }

    pub fn dispatch_condition_event(
        &mut self,
        catalog: &QuestCatalog,
        event: QuestConditionEvent,
    ) -> Result<Option<u16>, QuestProgressionError> {
        for index in 0..QUEST_SLOT_COUNT {
            let Some(slot) = self.slots[index].as_ref() else { continue; };
            let id = slot.quest_id;
            let definition = catalog.get(id).ok_or(QuestProgressionError::UnknownQuest(id))?;
            if slot.state != QuestState::Active || definition.condition.kind == u8::MAX
                || (slot.current as i8) >= (definition.condition.required as i8) {
                continue;
            }
            if self.apply_event(catalog, id, event)? && self.state(id) == QuestState::Ready {
                return Ok(Some(id));
            }
        }
        Ok(None)
    }

    pub fn dispatch_mob_quest_event(
        &mut self,
        catalog: &QuestCatalog,
        target: i16,
    ) -> Result<Vec<MobQuestAction>, QuestProgressionError> {
        let mut actions = Vec::new();
        let mut ready = self.dispatch_condition_event(catalog, QuestConditionEvent::new(3, target as u16))?;
        if ready.is_none() {
            ready = self.dispatch_condition_event(catalog, QuestConditionEvent::new(8, target as u16))?;
        }
        if let Some(quest_id) = ready {
            actions.push(MobQuestAction::ReadyFeedback { quest_id });
            let definition = catalog.get(quest_id).ok_or(QuestProgressionError::UnknownQuest(quest_id))?;
            if (definition.unknown.field_9 as i8) >= 0 {
                actions.push(MobQuestAction::StartScript { script_id: definition.unknown.field_9 });
                return Ok(actions);
            }
            if definition.unknown.field_10 == 0 {
                actions.push(MobQuestAction::RequestPhase3 { quest_id });
                return Ok(actions);
            }
        }
        if let Some(quest_id) = self.dispatch_condition_event(catalog, QuestConditionEvent::new(7, target as u16))? {
            actions.push(MobQuestAction::RequestPhase3 { quest_id });
            actions.push(MobQuestAction::CleanupSpecialActor);
        }
        Ok(actions)
    }

    pub fn force_ready(
        &mut self,
        catalog: &QuestCatalog,
        quest_id: u16,
    ) -> Result<(), QuestProgressionError> {
        let definition = catalog
            .get(quest_id)
            .ok_or(QuestProgressionError::UnknownQuest(quest_id))?;
        let slot = self
            .slots
            .iter_mut()
            .flatten()
            .find(|slot| slot.quest_id == quest_id)
            .ok_or(QuestProgressionError::NotTracked(quest_id))?;
        if slot.state != QuestState::Active {
            return Err(QuestProgressionError::InvalidTransition {
                quest_id,
                state: slot.state,
            });
        }
        slot.current = definition.condition.required;
        slot.state = QuestState::Ready;
        Ok(())
    }

    pub fn claim(
        &mut self,
        catalog: &QuestCatalog,
        quest_id: u16,
    ) -> Result<QuestReward, QuestProgressionError> {
        let definition = catalog
            .get(quest_id)
            .ok_or(QuestProgressionError::UnknownQuest(quest_id))?;
        let slot = self
            .slots
            .iter_mut()
            .find(|slot| slot.as_ref().is_some_and(|slot| slot.quest_id == quest_id))
            .ok_or(QuestProgressionError::NotTracked(quest_id))?;
        let state = slot.as_ref().unwrap().state;
        if state != QuestState::Ready {
            return Err(QuestProgressionError::InvalidTransition {
                quest_id,
                state,
            });
        }
        *slot = None;
        self.completed.insert(quest_id);
        Ok(definition.reward.clone())
    }
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct QuestStateWrite {
    quest_id: u32,
    state: QuestState,
    raw_state: u32,
    instruction_index: usize,
}

impl QuestStateWrite {
    pub fn quest_id(&self) -> u32 {
        self.quest_id
    }

    pub fn state(&self) -> QuestState {
        self.state
    }

    pub fn raw_state(&self) -> u32 {
        self.raw_state
    }

    pub fn instruction_index(&self) -> usize {
        self.instruction_index
    }
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct QuestScriptEvidence {
    quest_id: u16,
    start_commands: u32,
    end_commands: u32,
    start_state_writes: Vec<QuestStateWrite>,
    end_state_writes: Vec<QuestStateWrite>,
}

impl QuestScriptEvidence {
    pub fn from_programs(quest_id: u16, start: &ScriptProgram, end: &ScriptProgram) -> Self {
        Self {
            quest_id,
            start_commands: start.declared_count(),
            end_commands: end.declared_count(),
            start_state_writes: collect_state_writes(start),
            end_state_writes: collect_state_writes(end),
        }
    }

    pub fn quest_id(&self) -> u16 {
        self.quest_id
    }

    pub fn start_commands(&self) -> u32 {
        self.start_commands
    }

    pub fn end_commands(&self) -> u32 {
        self.end_commands
    }

    pub fn start_state_writes(&self) -> &[QuestStateWrite] {
        &self.start_state_writes
    }

    pub fn end_state_writes(&self) -> &[QuestStateWrite] {
        &self.end_state_writes
    }
}

fn collect_state_writes(program: &ScriptProgram) -> Vec<QuestStateWrite> {
    program
        .instructions()
        .iter()
        .enumerate()
        .filter_map(|(instruction_index, instruction)| {
            (instruction.opcode() == 59 && instruction.args().len() == 2).then(|| {
                let quest_id = instruction.operand(0).unwrap().raw();
                let raw_state = instruction.operand(1).unwrap().raw();
                QuestStateWrite {
                    quest_id,
                    state: u8::try_from(raw_state)
                        .map_or(QuestState::Unknown(u8::MAX), QuestState::from),
                    raw_state,
                    instruction_index,
                }
            })
        })
        .collect()
}

pub struct NativeQuestSession {
    catalog: QuestCatalog,
    progression: QuestProgression,
    mob_actions: std::collections::VecDeque<MobQuestAction>,
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_quests_create(
    quests: *const u8, quests_len: usize,
    summaries: *const u8, summaries_len: usize,
    details: *const u8, details_len: usize,
    completions: *const u8, completions_len: usize,
) -> *mut NativeQuestSession {
    if quests.is_null() || summaries.is_null() || details.is_null() || completions.is_null() {
        return std::ptr::null_mut();
    }
    let (Ok(quests), Ok(summaries), Ok(details), Ok(completions)) = (
        XlsQUEST::parse(unsafe { std::slice::from_raw_parts(quests, quests_len) }),
        StrQuestSum::parse(unsafe { std::slice::from_raw_parts(summaries, summaries_len) }),
        StrQuestDetail::parse(unsafe { std::slice::from_raw_parts(details, details_len) }),
        StrQuestComplete::parse(unsafe { std::slice::from_raw_parts(completions, completions_len) }),
    ) else { return std::ptr::null_mut(); };
    let Ok(catalog) = QuestCatalog::from_tables(&quests, &summaries, &details, &completions) else {
        return std::ptr::null_mut();
    };
    Box::into_raw(Box::new(NativeQuestSession { catalog, progression: QuestProgression::default(), mob_actions: std::collections::VecDeque::new() }))
}

#[no_mangle]
// The callback must keep both handles alive, never consume the same event recursively, and commit no raw effects when returning false.
pub unsafe extern "C" fn z3_native_quests_consume_combat_event(
    session: *mut NativeQuestSession,
    event: *mut crate::NativeCombatEvent,
    raw_callback: Option<unsafe extern "C" fn(*mut std::ffi::c_void, u8, i16) -> bool>,
    user: *mut std::ffi::c_void,
    ready_out: *mut u16,
) -> u32 {
    use crate::combat::MobKillNotification;
    if ready_out.is_null() { return 0; }
    unsafe { *ready_out = 0; }
    {
        let Some(session) = (unsafe { session.as_ref() }) else { return 0; };
        let Some(event) = (unsafe { event.as_ref() }) else { return 0; };
        let Some(crate::engine::EngineCombatEvent::DeathFinalized(finalized)) = event.event.as_ref() else { return 2; };
        let Some(pending) = finalized.notifications.get(event.notification_cursor..) else { return 0; };
        let mut progression = session.progression.clone();
        for notification in pending {
            match *notification {
                MobKillNotification::RawConditionEvent { .. } => {
                    if raw_callback.is_none() { return 0; }
                }
                MobKillNotification::QuestDispatch { target } => {
                    if progression.dispatch_mob_quest_event(&session.catalog, target).is_err() { return 0; }
                }
            }
        }
    }
    loop {
        let notification = {
            let event = unsafe { &*event };
            let Some(crate::engine::EngineCombatEvent::DeathFinalized(finalized)) = event.event.as_ref() else { return 2; };
            finalized.notifications.get(event.notification_cursor).map(|notification| match *notification {
                MobKillNotification::RawConditionEvent { kind, target } => (Some(kind), target),
                MobKillNotification::QuestDispatch { target } => (None, target),
            })
        };
        let Some((kind, target)) = notification else { break; };
        if let Some(kind) = kind {
            if !unsafe { raw_callback.unwrap()(user, kind, target) } { return 3; }
        } else {
            let session = unsafe { &mut *session };
            let mut progression = session.progression.clone();
            let Ok(actions) = progression.dispatch_mob_quest_event(&session.catalog, target) else { return 0; };
            session.progression = progression;
            for action in actions {
                if let MobQuestAction::ReadyFeedback { quest_id } | MobQuestAction::RequestPhase3 { quest_id } = action {
                    if unsafe { *ready_out } == 0 { unsafe { *ready_out = quest_id; } }
                }
                session.mob_actions.push_back(action);
            }
        }
        unsafe { (*event).notification_cursor += 1; }
    }
    unsafe { (*event).event.take(); }
    1
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_quests_peek_mob_action(session: *const NativeQuestSession, value: *mut u16) -> u32 {
    if value.is_null() { return 0; }
    unsafe { *value = 0; }
    let Some(session) = (unsafe { session.as_ref() }) else { return 0; };
    let Some(action) = session.mob_actions.front() else { return 0; };
    let (kind, result) = match *action {
        MobQuestAction::ReadyFeedback { quest_id } => (1, quest_id),
        MobQuestAction::StartScript { script_id } => (2, u16::from(script_id)),
        MobQuestAction::RequestPhase3 { quest_id } => (3, quest_id),
        MobQuestAction::CleanupSpecialActor => (4, 0),
    };
    unsafe { *value = result; }
    kind
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_quests_pop_mob_action(session: *mut NativeQuestSession, value: *mut u16) -> u32 {
    if value.is_null() { return 0; }
    let Some(session) = (unsafe { session.as_mut() }) else { return 0; };
    let Some(action) = session.mob_actions.pop_front() else { return 0; };
    let (kind, result) = match action {
        MobQuestAction::ReadyFeedback { quest_id } => (1, quest_id),
        MobQuestAction::StartScript { script_id } => (2, u16::from(script_id)),
        MobQuestAction::RequestPhase3 { quest_id } => (3, quest_id),
        MobQuestAction::CleanupSpecialActor => (4, 0),
    };
    unsafe { *value = result; }
    kind
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_quests_destroy(session: *mut NativeQuestSession) {
    if !session.is_null() {
        drop(unsafe { Box::from_raw(session) });
    }
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_quests_save(session: *const NativeQuestSession, output: *mut u8, capacity: usize) -> usize {
    let Some(session) = (unsafe { session.as_ref() }) else { return 0; };
    let bytes = session.progression.save_bytes();
    if !output.is_null() && capacity >= bytes.len() {
        unsafe { std::ptr::copy_nonoverlapping(bytes.as_ptr(), output, bytes.len()); }
    }
    bytes.len()
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_quests_load(session: *mut NativeQuestSession, bytes: *const u8, length: usize) -> bool {
    let Some(session) = (unsafe { session.as_mut() }) else { return false; };
    if bytes.is_null() { return false; }
    session.progression.restore_bytes(&session.catalog, unsafe { std::slice::from_raw_parts(bytes, length) }).is_ok()
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_quests_states(session: *const NativeQuestSession, output: *mut u8, capacity: usize) -> bool {
    let Some(session) = (unsafe { session.as_ref() }) else { return false; };
    if output.is_null() || capacity < 140 { return false; }
    let states = session.progression.script_state_bytes();
    unsafe { std::ptr::copy_nonoverlapping(states.as_ptr(), output, states.len()); }
    true
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_quests_type(session: *const NativeQuestSession, quest_id: u16) -> i32 {
    let Some(session) = (unsafe { session.as_ref() }) else { return -1; };
    session.catalog.get(quest_id).map_or(-1, |quest| i32::from(quest.quest_type().raw()))
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_quests_text(session: *const NativeQuestSession, quest_id: u16, field: u32, output: *mut u8, capacity: usize) -> usize {
    let Some(session) = (unsafe { session.as_ref() }) else { return 0; };
    let Some(quest) = session.catalog.get(quest_id) else { return 0; };
    let bytes = match field {
        0 => quest.name(),
        1 => quest.text().summary().unwrap_or_default(),
        2 => quest.text().detail().unwrap_or_default(),
        3 => quest.text().complete().unwrap_or_default(),
        _ => return 0,
    };
    if !output.is_null() && capacity >= bytes.len() {
        unsafe { std::ptr::copy_nonoverlapping(bytes.as_ptr(), output, bytes.len()); }
    }
    bytes.len()
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_quests_format_body(
    session: *const NativeQuestSession, quest_id: u16, phase: u8,
    code: *const u8, code_len: usize, npcs: *const u8, npcs_len: usize,
    item_name: *const u8, item_name_len: usize, experience: i32, money: i32,
    output: *mut u8, capacity: usize,
) -> usize {
    let Some(session) = (unsafe { session.as_ref() }) else { return 0; };
    let Some(quest) = session.catalog.get(quest_id) else { return 0; };
    if code.is_null() { return 0; }
    let Ok(code) = crate::tables::StrCODE::parse(unsafe { std::slice::from_raw_parts(code, code_len) }) else { return 0; };
    let bytes = match phase {
        0 => {
            if npcs.is_null() { return 0; }
            let Ok(npcs) = crate::tables::XlsNPC::parse(unsafe { std::slice::from_raw_parts(npcs, npcs_len) }) else { return 0; };
            quest.offer_body(&code, &npcs)
        }
        2 => {
            if item_name.is_null() && item_name_len != 0 { return 0; }
            let item_name = (!item_name.is_null()).then(|| unsafe { std::slice::from_raw_parts(item_name, item_name_len) });
            quest.completion_body(&code, QuestDisplayReward { item_name, experience, money })
        }
        _ => None,
    };
    let Some(bytes) = bytes else { return 0; };
    if !output.is_null() && capacity >= bytes.len() {
        unsafe { std::ptr::copy_nonoverlapping(bytes.as_ptr(), output, bytes.len()); }
    }
    bytes.len()
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_quests_format_ordinary_completion(
    session: *const NativeQuestSession, engine: *const crate::engine::NativeEngine, quest_id: u16,
    code: *const u8, code_len: usize, items: *const u8, items_len: usize,
    output: *mut u8, capacity: usize,
) -> usize {
    let Some(session) = (unsafe { session.as_ref() }) else { return 0; };
    let Some(engine) = (unsafe { engine.as_ref() }) else { return 0; };
    if !engine.fresh_normal_combat_eligible() || engine.resources().is_none() {
        return 0;
    }
    let Some(quest) = session.catalog.get(quest_id) else { return 0; };
    if code.is_null() || items.is_null() { return 0; }
    let (Ok(code), Ok(items)) = (
        crate::tables::StrCODE::parse(unsafe { std::slice::from_raw_parts(code, code_len) }),
        crate::tables::XlsItem::parse(unsafe { std::slice::from_raw_parts(items, items_len) }),
    ) else { return 0; };
    let Some(bytes) = quest.ordinary_completion_body(&code, &items) else { return 0; };
    if !output.is_null() && capacity >= bytes.len() {
        unsafe { std::ptr::copy_nonoverlapping(bytes.as_ptr(), output, bytes.len()); }
    }
    bytes.len()
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_quests_map_start(session: *const NativeQuestSession, game_data: *const u8, length: usize, map_id: u16) -> u16 {
    let Some(session) = (unsafe { session.as_ref() }) else { return 0; };
    if game_data.is_null() || map_id == 0 || map_id > u8::MAX as u16 { return 0; }
    let Ok(table) = crate::tables::XlsGameData::parse(unsafe { std::slice::from_raw_parts(game_data, length) }) else { return 0; };
    session.progression.map_start_quest(&session.catalog, &table, map_id as u8).unwrap_or(0)
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_quests_respond_to_offer(session: *mut NativeQuestSession, quest_id: u16, choice: u16) -> u32 {
    let Some(session) = (unsafe { session.as_mut() }) else { return 0; };
    match session.progression.respond_to_offer(&session.catalog, quest_id, choice) {
        Ok(true) => 1,
        Ok(false) => 2,
        Err(_) => 0,
    }
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_quests_actor_minimap_image(session: *const NativeQuestSession, engine: *const crate::engine::NativeEngine, selector: u32, npc_data: *const u8, length: usize, game_mode: u32) -> i32 {
    let Some(engine) = (unsafe { engine.as_ref() }) else { return -1; };
    let Some(npc) = engine.npc(selector) else { return -1; };
    if !npc.visible || !(1..=2).contains(&npc.runtime_layer) { return -1; }
    unsafe { z3_native_quests_minimap_image(session, npc_data, length, npc.table_id, game_mode) }
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_quests_minimap_image(session: *const NativeQuestSession, npc_data: *const u8, length: usize, npc_id: u16, game_mode: u32) -> i32 {
    let Some(session) = (unsafe { session.as_ref() }) else { return -1; };
    if npc_data.is_null() { return -1; }
    let Ok(npcs) = crate::tables::XlsNPC::parse(unsafe { std::slice::from_raw_parts(npc_data, length) }) else { return -1; };
    session.progression.npc_quest_indicator(&session.catalog, &npcs, npc_id, game_mode)
        .map_or(-1, |indicator| indicator.minimap_game_ui_image_index() as i32)
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_quests_condition_event(session: *mut NativeQuestSession, kind: u8, target_id: u16, ready_quest_id: *mut u16) -> bool {
    if ready_quest_id.is_null() { return false; }
    unsafe { *ready_quest_id = 0; }
    let Some(session) = (unsafe { session.as_mut() }) else { return false; };
    match session.progression.dispatch_condition_event(&session.catalog, QuestConditionEvent::new(kind, target_id)) {
        Ok(ready) => {
            unsafe { *ready_quest_id = ready.unwrap_or(0); }
            true
        }
        Err(_) => false,
    }
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_quests_map_gate(session: *const NativeQuestSession, map_data: *const u8, length: usize, map_id: u16) -> i32 {
    if map_data.is_null() { return -1; }
    let Ok(maps) = crate::tables::XlsMap::parse(unsafe { std::slice::from_raw_parts(map_data, length) }) else { return -1; };
    if maps.unknown_12(map_id as usize) == Some(0) { return 0; }
    let Some(session) = (unsafe { session.as_ref() }) else { return -1; };
    session.progression.destination_quest_gate(&session.catalog, &maps, map_id).map_or(-1, i32::from)
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_quests_claim_scalar(session: *mut NativeQuestSession, engine: *mut crate::engine::NativeEngine, quest_id: u16, next_quest_id: *mut u16) -> bool {
    let Some(next) = (unsafe { next_quest_id.as_mut() }) else { return false; };
    *next = 0;
    let (Some(session), Some(engine)) = (unsafe { session.as_mut() }, unsafe { engine.as_mut() }) else { return false; };
    let Some(definition) = session.catalog.get(quest_id) else { return false; };
    if definition.reward.reward_type != u8::MAX || definition.condition.kind == 4 { return false; }
    let mut progression = session.progression.clone();
    let Ok(reward) = progression.claim(&session.catalog, quest_id) else { return false; };
    if !engine.add_scalar_rewards(u32::from(reward.experience_base), reward.money_base) { return false; }
    *next = u16::from(definition.next_quest_id);
    session.progression = progression;
    true
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_quests_claim_reward(session: *mut NativeQuestSession, engine: *mut crate::engine::NativeEngine, quest_id: u16, next_quest_id: *mut u16) -> bool {
    let Some(next) = (unsafe { next_quest_id.as_mut() }) else { return false; };
    *next = 0;
    let (Some(session), Some(engine)) = (unsafe { session.as_mut() }, unsafe { engine.as_mut() }) else { return false; };
    let Some(definition) = session.catalog.get(quest_id) else { return false; };
    if definition.condition.kind == 4 { return false; }
    let mut progression = session.progression.clone();
    let Ok(reward) = progression.claim(&session.catalog, quest_id) else { return false; };
    let delivered = match reward.reward_type {
        u8::MAX => engine.add_scalar_rewards(u32::from(reward.experience_base), reward.money_base),
        0 => engine.add_consumable_quest_reward(reward.item_tid, reward.item_quantity, u32::from(reward.experience_base), reward.money_base),
        _ => false,
    };
    if !delivered { return false; }
    *next = u16::from(definition.next_quest_id);
    session.progression = progression;
    true
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_quests_talk(session: *mut NativeQuestSession, npc_data: *const u8, length: usize, npc_id: u16, game_mode: u32, quest_id: *mut u16) -> i32 {
    if quest_id.is_null() { return -1; }
    unsafe { *quest_id = 0; }
    let Some(session) = (unsafe { session.as_mut() }) else { return -1; };
    if npc_data.is_null() { return -1; }
    let Ok(npcs) = crate::tables::XlsNPC::parse(unsafe { std::slice::from_raw_parts(npc_data, length) }) else { return -1; };
    if npc_id as usize >= npcs.record_count() { return -1; }
    let mut progression = session.progression.clone();
    let Ok(ready) = progression.dispatch_condition_event(&session.catalog, QuestConditionEvent::new(5, npc_id)) else { return -1; };
    let selection = progression.npc_dialogue_selection(&session.catalog, &npcs, npc_id, ready, game_mode);
    session.progression = progression;
    let Some(selection) = selection else { return 0; };
    unsafe { *quest_id = selection.quest_id; }
    match selection.phase {
        NpcQuestPhase::Offer => 1,
        NpcQuestPhase::Reminder => 2,
        NpcQuestPhase::TurnIn => 3,
        NpcQuestPhase::Redirect => 4,
    }
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_quests_npc_selection(session: *const NativeQuestSession, npc_data: *const u8, length: usize, npc_id: u16, quest_id: *mut u16) -> u32 {
    if quest_id.is_null() { return 0; }
    unsafe { *quest_id = 0; }
    let Some(session) = (unsafe { session.as_ref() }) else { return 0; };
    if npc_data.is_null() { return 0; }
    let Ok(npcs) = crate::tables::XlsNPC::parse(unsafe { std::slice::from_raw_parts(npc_data, length) }) else { return 0; };
    let Some(selection) = session.progression.npc_quest(&session.catalog, &npcs, npc_id) else { return 0; };
    unsafe { *quest_id = selection.quest_id; }
    match selection.phase {
        NpcQuestPhase::Offer => 1,
        NpcQuestPhase::Reminder => 2,
        NpcQuestPhase::TurnIn => 3,
        NpcQuestPhase::Redirect => 4,
    }
}

#[cfg(test)]
mod mob_notification_tests {
    use super::*;
    use crate::combat::{MobDeathCommand, MobDeathFinalized, MobKillNotification, MobSpawnIdentity};
    use crate::engine::EngineCombatEvent;

    #[test]
    fn mob_actions_remain_queued_until_host_commits() {
        let mut session = session(&[]);
        session.mob_actions.extend([
            MobQuestAction::StartScript { script_id: 12 },
            MobQuestAction::RequestPhase3 { quest_id: 4 },
            MobQuestAction::CleanupSpecialActor,
        ]);
        unsafe {
            let mut value = 999;
            assert_eq!(z3_native_quests_peek_mob_action(&session, std::ptr::null_mut()), 0);
            for _ in 0..3 {
                assert_eq!(z3_native_quests_peek_mob_action(&session, &mut value), 2);
                assert_eq!(value, 12);
                assert_eq!(session.mob_actions.len(), 3);
            }
            assert_eq!(z3_native_quests_pop_mob_action(&mut session, &mut value), 2);
            assert_eq!(value, 12);
            assert_eq!(z3_native_quests_peek_mob_action(&session, &mut value), 3);
            assert_eq!(value, 4);
            assert_eq!(z3_native_quests_pop_mob_action(&mut session, &mut value), 3);
            assert_eq!(z3_native_quests_peek_mob_action(&session, &mut value), 4);
            assert_eq!(value, 0);
            assert_eq!(z3_native_quests_pop_mob_action(&mut session, &mut value), 4);
            value = 999;
            assert_eq!(z3_native_quests_peek_mob_action(&session, &mut value), 0);
            assert_eq!(value, 0);
        }
    }

    fn session(kinds: &[u8]) -> NativeQuestSession {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../build/evidence/guest-package/Payload/zenonia3.app/data");
        let read = |name| std::fs::read(root.join(name)).unwrap();
        let mut catalog = QuestCatalog::from_tables(
            &XlsQUEST::parse(&read("XlsQUEST.zt1")).unwrap(),
            &StrQuestSum::parse(&read("StrQuestSum.zt1")).unwrap(),
            &StrQuestDetail::parse(&read("StrQuestDetail.zt1")).unwrap(),
            &StrQuestComplete::parse(&read("StrQuestComplete.zt1")).unwrap(),
        ).unwrap();
        let mut progression = QuestProgression::default();
        for (index, kind) in kinds.iter().enumerate() {
            let definition = &mut catalog.definitions[index + 1];
            definition.prerequisite_quest_id = 0;
            definition.condition = QuestCondition { kind: *kind, target_id: 41, required: 1 };
            definition.unknown.field_9 = 255;
            definition.unknown.field_10 = 1;
            progression.start(&catalog, (index + 1) as u16).unwrap();
        }
        NativeQuestSession { catalog, progression, mob_actions: Default::default() }
    }

    fn event(notifications: Vec<MobKillNotification>) -> crate::NativeCombatEvent {
        crate::NativeCombatEvent { notification_cursor: 0, event: Some(EngineCombatEvent::DeathFinalized(MobDeathFinalized {
            before_notifications: [MobDeathCommand::CleanupCorpse, MobDeathCommand::PrepareRespawn, MobDeathCommand::ResetDeathState, MobDeathCommand::ManagerCleanup],
            spawn: MobSpawnIdentity { slot: 1, generation: 1 }, notifications,
        })) }
    }

    unsafe extern "C" fn raw(user: *mut std::ffi::c_void, kind: u8, target: i16) -> bool {
        let state = unsafe { &mut *user.cast::<(Vec<(u8, i16)>, bool)>() };
        state.0.push((kind, target));
        target != 99 || state.1
    }

    #[test]
    fn raw_retry_preserves_cursor_and_normalized_quest_target() {
        let mut session = session(&[3]);
        let mut event = event(vec![
            MobKillNotification::RawConditionEvent { kind: 3, target: 43 },
            MobKillNotification::RawConditionEvent { kind: 3, target: 99 },
            MobKillNotification::QuestDispatch { target: 41 },
        ]);
        let mut state = (Vec::<(u8, i16)>::new(), false);
        let mut ready = 0;
        unsafe {
            assert_eq!(z3_native_quests_consume_combat_event(&mut session, &mut event, Some(raw), (&mut state as *mut (Vec<(u8, i16)>, bool)).cast(), &mut ready), 3);
            assert_eq!(event.notification_cursor, 1);
            assert_eq!(session.progression.state(1), QuestState::Active);
            state.1 = true;
            assert_eq!(z3_native_quests_consume_combat_event(&mut session, &mut event, Some(raw), (&mut state as *mut (Vec<(u8, i16)>, bool)).cast(), &mut ready), 1);
            assert_eq!(ready, 1);
            assert_eq!(state.0, [(3, 43), (3, 99), (3, 99)]);
            assert_eq!(z3_native_quests_consume_combat_event(&mut session, &mut event, Some(raw), (&mut state as *mut (Vec<(u8, i16)>, bool)).cast(), &mut ready), 2);
        }
        assert!(event.event.is_none());
        assert_eq!(session.progression.state(1), QuestState::Ready);
    }

    #[test]
    fn invalid_preflight_and_wrong_kind_leave_event_and_raw_untouched() {
        let mut session = session(&[3]);
        session.catalog.definitions.clear();
        let mut event = event(vec![MobKillNotification::RawConditionEvent { kind: 3, target: 43 }, MobKillNotification::QuestDispatch { target: 41 }]);
        let mut state = (Vec::<(u8, i16)>::new(), true);
        let mut ready = 0;
        unsafe {
            assert_eq!(z3_native_quests_consume_combat_event(&mut session, &mut event, Some(raw), (&mut state as *mut (Vec<(u8, i16)>, bool)).cast(), &mut ready), 0);
            assert!(state.0.is_empty());
            assert_eq!(event.notification_cursor, 0);
            assert!(event.event.is_some());
            event.event = Some(EngineCombatEvent::ContactResult { contact: 1, mode: 0 });
            assert_eq!(z3_native_quests_consume_combat_event(&mut session, &mut event, Some(raw), (&mut state as *mut (Vec<(u8, i16)>, bool)).cast(), &mut ready), 2);
            assert!(matches!(event.event, Some(EngineCombatEvent::ContactResult { .. })));
        }
    }

    #[test]
    fn raw_callback_quest_updates_survive_and_precede_dispatch() {
        unsafe extern "C" fn update(user: *mut std::ffi::c_void, _: u8, _: i16) -> bool {
            let mut ready = 0;
            unsafe { z3_native_quests_condition_event(user.cast(), 3, 41, &mut ready) }
        }
        let mut session = session(&[3]);
        session.catalog.definitions[1].condition.required = 2;
        let mut event = event(vec![MobKillNotification::RawConditionEvent { kind: 3, target: 43 }, MobKillNotification::QuestDispatch { target: 41 }]);
        let session_ptr = &mut session as *mut NativeQuestSession;
        let mut ready = 0;
        unsafe {
            assert_eq!(z3_native_quests_consume_combat_event(session_ptr, &mut event, Some(update), session_ptr.cast(), &mut ready), 1);
        }
        assert_eq!(ready, 1);
        assert_eq!(session.progression.state(1), QuestState::Ready);
    }

    #[test]
    fn first_ready_stops_later_slots_and_kind8_but_kind7_obeys_routes() {
        for route in [0, 1, 2] {
            let mut session = session(&[3, 3, 8, 7]);
            if route == 0 { session.catalog.definitions[1].unknown.field_9 = 12; }
            if route == 1 { session.catalog.definitions[1].unknown.field_10 = 0; }
            let actions = session.progression.dispatch_mob_quest_event(&session.catalog, 41).unwrap();
            assert_eq!(session.progression.state(1), QuestState::Ready);
            assert_eq!(session.progression.state(2), QuestState::Active);
            assert_eq!(session.progression.state(3), QuestState::Active);
            assert_eq!(session.progression.state(4), if route == 2 { QuestState::Ready } else { QuestState::Active });
            let expected = match route {
                0 => vec![MobQuestAction::ReadyFeedback { quest_id: 1 }, MobQuestAction::StartScript { script_id: 12 }],
                1 => vec![MobQuestAction::ReadyFeedback { quest_id: 1 }, MobQuestAction::RequestPhase3 { quest_id: 1 }],
                _ => vec![MobQuestAction::ReadyFeedback { quest_id: 1 }, MobQuestAction::RequestPhase3 { quest_id: 4 }, MobQuestAction::CleanupSpecialActor],
            };
            assert_eq!(actions, expected);
        }
        let mut session = session(&[3, 8, 7]);
        session.catalog.definitions[1].condition.required = 2;
        session.catalog.definitions[2].unknown.field_10 = 0;
        let actions = session.progression.dispatch_mob_quest_event(&session.catalog, 41).unwrap();
        assert_eq!(session.progression.state(1), QuestState::Active);
        assert_eq!(session.progression.state(2), QuestState::Ready);
        assert_eq!(session.progression.state(3), QuestState::Active);
        assert_eq!(actions, [MobQuestAction::ReadyFeedback { quest_id: 2 }, MobQuestAction::RequestPhase3 { quest_id: 2 }]);
    }
}
