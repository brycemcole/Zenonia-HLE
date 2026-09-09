use crate::{NativeDataError, Zt1Table};
use std::collections::BTreeMap;
use std::fmt;

pub const DIALOGUE_REFERENCE_BASE: u32 = 0x1_0000;

#[derive(Debug)]
pub enum ScriptError {
    Container(NativeDataError),
    Truncated {
        format: &'static str,
        offset: usize,
    },
    Invalid {
        format: &'static str,
        reason: String,
    },
    MissingDialogue {
        raw: u32,
        pc: usize,
    },
    StepLimit {
        limit: usize,
    },
}

impl From<NativeDataError> for ScriptError {
    fn from(error: NativeDataError) -> Self {
        Self::Container(error)
    }
}

impl fmt::Display for ScriptError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Container(error) => write!(formatter, "{error}"),
            Self::Truncated { format, offset } => {
                write!(formatter, "{format} is truncated at byte {offset}")
            }
            Self::Invalid { format, reason } => write!(formatter, "{format} is invalid: {reason}"),
            Self::MissingDialogue { raw, pc } => write!(
                formatter,
                "script instruction {pc} references missing dialogue {raw:#x}"
            ),
            Self::StepLimit { limit } => {
                write!(
                    formatter,
                    "script interpreter exceeded the {limit}-step limit"
                )
            }
        }
    }
}

impl std::error::Error for ScriptError {}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub struct ScriptValue {
    kind: u32,
    raw: u32,
}

impl ScriptValue {
    pub fn kind(&self) -> u32 {
        self.kind
    }

    pub fn raw(&self) -> u32 {
        self.raw
    }

    pub fn as_i32(&self) -> i32 {
        self.raw as i32
    }

    pub fn as_u16(&self) -> u16 {
        self.raw as u16
    }

    pub fn dialogue_index(&self) -> Option<usize> {
        (self.kind == 1 && self.raw >= DIALOGUE_REFERENCE_BASE)
            .then(|| (self.raw - DIALOGUE_REFERENCE_BASE) as usize)
    }
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ScriptInstruction {
    opcode: u32,
    args: Vec<ScriptValue>,
    word_offset: usize,
}

impl ScriptInstruction {
    pub fn map_transition(&self) -> Option<(u16, u8, u8, u8)> {
        if self.opcode != 41 || self.args.len() != 4 { return None; }
        Some((self.args[0].raw() as u16, self.args[1].raw() as u8, self.args[2].raw() as u8, self.args[3].raw() as u8))
    }

    pub fn opcode(&self) -> u32 {
        self.opcode
    }

    pub fn args(&self) -> &[ScriptValue] {
        &self.args
    }

    pub fn word_offset(&self) -> usize {
        self.word_offset
    }

    pub fn operand(&self, index: usize) -> Option<ScriptValue> {
        self.args.get(index).copied()
    }
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ScriptProgram {
    declared_count: u32,
    instructions: Vec<ScriptInstruction>,
}

impl ScriptProgram {
    pub fn parse_zt1(bytes: &[u8]) -> Result<Self, ScriptError> {
        let table = Zt1Table::parse(bytes)?;
        Self::parse_expanded(table.bytes())
    }

    pub fn parse_expanded(bytes: &[u8]) -> Result<Self, ScriptError> {
        if bytes.len() < 4 || bytes.len() % 4 != 0 {
            return Err(ScriptError::Truncated {
                format: "script stream",
                offset: bytes.len(),
            });
        }

        let words = bytes
            .chunks_exact(4)
            .map(|chunk| u32::from_le_bytes(chunk.try_into().unwrap()))
            .collect::<Vec<_>>();
        let declared_count = words[0];
        let mut cursor = 1usize;
        let mut instructions = Vec::with_capacity(declared_count as usize);
        for _ in 0..declared_count {
            let word_offset = cursor;
            let opcode = *words.get(cursor).ok_or(ScriptError::Truncated {
                format: "script instruction",
                offset: cursor * 4,
            })?;
            let argument_count = *words.get(cursor + 1).ok_or(ScriptError::Truncated {
                format: "script instruction header",
                offset: (cursor + 1) * 4,
            })? as usize;
            cursor += 2;
            let word_count = argument_count
                .checked_mul(2)
                .ok_or_else(|| ScriptError::Invalid {
                    format: "script instruction",
                    reason: "operand count overflow".to_owned(),
                })?;
            let end = cursor
                .checked_add(word_count)
                .ok_or_else(|| ScriptError::Invalid {
                    format: "script instruction",
                    reason: "operand span overflow".to_owned(),
                })?;
            if end > words.len() {
                return Err(ScriptError::Truncated {
                    format: "script operands",
                    offset: cursor * 4,
                });
            }
            let mut args = Vec::with_capacity(argument_count);
            for pair in words[cursor..end].chunks_exact(2) {
                args.push(ScriptValue {
                    kind: pair[0],
                    raw: pair[1],
                });
            }
            cursor = end;
            instructions.push(ScriptInstruction {
                opcode,
                args,
                word_offset,
            });
        }
        if cursor != words.len() {
            return Err(ScriptError::Invalid {
                format: "script stream",
                reason: format!(
                    "{} trailing words after {} instructions",
                    words.len() - cursor,
                    declared_count
                ),
            });
        }
        Ok(Self {
            declared_count,
            instructions,
        })
    }

    pub fn declared_count(&self) -> u32 {
        self.declared_count
    }

    pub fn instructions(&self) -> &[ScriptInstruction] {
        &self.instructions
    }
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct DialogueTable {
    entries: Vec<Vec<u8>>,
}

impl DialogueTable {
    pub fn parse_dlg(bytes: &[u8]) -> Result<Self, ScriptError> {
        Self::parse_indexed(bytes, "DLG")
    }

    pub fn parse_zt1(bytes: &[u8]) -> Result<Self, ScriptError> {
        let table = Zt1Table::parse(bytes)?;
        Self::parse_indexed(table.bytes(), "output_dlg ZT1")
    }

    pub fn parse_any(bytes: &[u8]) -> Result<Self, ScriptError> {
        if bytes.len() >= 9
            && u32::from_le_bytes(bytes[0..4].try_into().unwrap()) as usize == bytes.len()
            && bytes[8] == 0x78
        {
            return Self::parse_zt1(bytes);
        }
        Self::parse_dlg(bytes)
    }

    fn parse_indexed(bytes: &[u8], format: &'static str) -> Result<Self, ScriptError> {
        if bytes.len() < 4 {
            return Err(ScriptError::Truncated { format, offset: 0 });
        }
        let count = u32::from_le_bytes(bytes[0..4].try_into().unwrap()) as usize;
        let table_end = 4usize
            .checked_add(count.checked_mul(4).ok_or_else(|| ScriptError::Invalid {
                format,
                reason: "offset table overflow".to_owned(),
            })?)
            .ok_or_else(|| ScriptError::Invalid {
                format,
                reason: "offset table overflow".to_owned(),
            })?;
        if table_end > bytes.len() {
            return Err(ScriptError::Truncated {
                format,
                offset: table_end,
            });
        }
        let mut offsets = Vec::with_capacity(count);
        for index in 0..count {
            let start = 4 + index * 4;
            let offset = u32::from_le_bytes(bytes[start..start + 4].try_into().unwrap()) as usize;
            if offset < table_end
                || offset > bytes.len()
                || offsets.last().is_some_and(|previous| offset < *previous)
            {
                return Err(ScriptError::Invalid {
                    format,
                    reason: "offset table ordering or bounds".to_owned(),
                });
            }
            offsets.push(offset);
        }
        if count > 0 && offsets[0] != table_end {
            return Err(ScriptError::Invalid {
                format,
                reason: "first string does not follow the offset table".to_owned(),
            });
        }
        let mut entries = Vec::with_capacity(count);
        for index in 0..count {
            let start = offsets[index];
            let end = offsets.get(index + 1).copied().unwrap_or(bytes.len());
            let value = &bytes[start..end];
            let value = value.split(|byte| *byte == 0).next().unwrap_or(value);
            entries.push(value.to_vec());
        }
        Ok(Self { entries })
    }

    pub fn count(&self) -> usize {
        self.entries.len()
    }

    pub fn entry(&self, index: usize) -> Option<&[u8]> {
        self.entries.get(index).map(Vec::as_slice)
    }

    pub fn display_text(&self, index: usize) -> Option<String> {
        let value = self.entry(index)?;
        let text = String::from_utf8_lossy(value)
            .replace("!N", "\n")
            .replace("!C", "");
        Some(text)
    }
}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub enum OpcodeSemantic {
    End,
    Branch,
    Dialogue,
    Move,
    Wait,
    Fade,
    Sound,
    State,
    Data,
    Unresolved,
}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub struct OpcodeSpec {
    pub opcode: u32,
    pub name: &'static str,
    pub operand_count: u8,
    pub semantic: OpcodeSemantic,
}

const OPCODE_SPECS: &[OpcodeSpec] = &[
    OpcodeSpec {
        opcode: 0,
        name: "end",
        operand_count: 0,
        semantic: OpcodeSemantic::End,
    },
    OpcodeSpec {
        opcode: 2,
        name: "branch_condition",
        operand_count: 2,
        semantic: OpcodeSemantic::Branch,
    },
    OpcodeSpec {
        opcode: 3,
        name: "branch_condition_alt",
        operand_count: 2,
        semantic: OpcodeSemantic::Branch,
    },
    OpcodeSpec {
        opcode: 6,
        name: "resume",
        operand_count: 0,
        semantic: OpcodeSemantic::State,
    },
    OpcodeSpec {
        opcode: 9,
        name: "set_sequence",
        operand_count: 1,
        semantic: OpcodeSemantic::State,
    },
    OpcodeSpec {
        opcode: 10,
        name: "set_skip_allowed",
        operand_count: 1,
        semantic: OpcodeSemantic::State,
    },
    OpcodeSpec {
        opcode: 11,
        name: "set_sequence_mode",
        operand_count: 1,
        semantic: OpcodeSemantic::Branch,
    },
    OpcodeSpec {
        opcode: 12,
        name: "call_script",
        operand_count: 1,
        semantic: OpcodeSemantic::Branch,
    },
    OpcodeSpec {
        opcode: 18,
        name: "quest_command",
        operand_count: 11,
        semantic: OpcodeSemantic::Data,
    },
    OpcodeSpec {
        opcode: 20,
        name: "clear_scene",
        operand_count: 3,
        semantic: OpcodeSemantic::State,
    },
    OpcodeSpec {
        opcode: 21,
        name: "set_scene",
        operand_count: 3,
        semantic: OpcodeSemantic::State,
    },
    OpcodeSpec {
        opcode: 22,
        name: "fade",
        operand_count: 4,
        semantic: OpcodeSemantic::Fade,
    },
    OpcodeSpec {
        opcode: 23,
        name: "play_sound",
        operand_count: 1,
        semantic: OpcodeSemantic::Sound,
    },
    OpcodeSpec {
        opcode: 24,
        name: "play_music",
        operand_count: 1,
        semantic: OpcodeSemantic::Sound,
    },
    OpcodeSpec {
        opcode: 25,
        name: "set_camera_mode",
        operand_count: 1,
        semantic: OpcodeSemantic::State,
    },
    OpcodeSpec {
        opcode: 26,
        name: "platform_command",
        operand_count: 1,
        semantic: OpcodeSemantic::State,
    },
    OpcodeSpec {
        opcode: 27,
        name: "select_actor",
        operand_count: 1,
        semantic: OpcodeSemantic::State,
    },
    OpcodeSpec {
        opcode: 28,
        name: "set_actor_action",
        operand_count: 1,
        semantic: OpcodeSemantic::State,
    },
    OpcodeSpec {
        opcode: 29,
        name: "show_dialogue",
        operand_count: 1,
        semantic: OpcodeSemantic::Dialogue,
    },
    OpcodeSpec {
        opcode: 30,
        name: "set_actor_state",
        operand_count: 2,
        semantic: OpcodeSemantic::State,
    },
    OpcodeSpec {
        opcode: 31,
        name: "move_actor",
        operand_count: 3,
        semantic: OpcodeSemantic::Move,
    },
    OpcodeSpec {
        opcode: 32,
        name: "move_actor_target",
        operand_count: 2,
        semantic: OpcodeSemantic::Move,
    },
    OpcodeSpec {
        opcode: 33,
        name: "set_world_state",
        operand_count: 1,
        semantic: OpcodeSemantic::State,
    },
    OpcodeSpec {
        opcode: 34,
        name: "set_actor_effect",
        operand_count: 1,
        semantic: OpcodeSemantic::State,
    },
    OpcodeSpec {
        opcode: 36,
        name: "set_actor_visible",
        operand_count: 1,
        semantic: OpcodeSemantic::State,
    },
    OpcodeSpec {
        opcode: 37,
        name: "advance_actor_group",
        operand_count: 0,
        semantic: OpcodeSemantic::State,
    },
    OpcodeSpec {
        opcode: 38,
        name: "set_actor_route",
        operand_count: 2,
        semantic: OpcodeSemantic::Move,
    },
    OpcodeSpec {
        opcode: 39,
        name: "set_actor_route_point",
        operand_count: 3,
        semantic: OpcodeSemantic::Move,
    },
    OpcodeSpec {
        opcode: 40,
        name: "spawn_actor",
        operand_count: 4,
        semantic: OpcodeSemantic::State,
    },
    OpcodeSpec {
        opcode: 41,
        name: "change_map",
        operand_count: 4,
        semantic: OpcodeSemantic::State,
    },
    OpcodeSpec {
        opcode: 42,
        name: "select_camera_actor",
        operand_count: 0,
        semantic: OpcodeSemantic::State,
    },
    OpcodeSpec {
        opcode: 43,
        name: "set_camera_cell",
        operand_count: 2,
        semantic: OpcodeSemantic::State,
    },
    OpcodeSpec {
        opcode: 44,
        name: "set_actor_flag",
        operand_count: 2,
        semantic: OpcodeSemantic::State,
    },
    OpcodeSpec {
        opcode: 45,
        name: "set_world_field_128",
        operand_count: 1,
        semantic: OpcodeSemantic::State,
    },
    OpcodeSpec {
        opcode: 46,
        name: "set_world_time",
        operand_count: 1,
        semantic: OpcodeSemantic::State,
    },
    OpcodeSpec {
        opcode: 48,
        name: "set_world_effect_flags",
        operand_count: 1,
        semantic: OpcodeSemantic::State,
    },
    OpcodeSpec {
        opcode: 50,
        name: "wait_updates",
        operand_count: 1,
        semantic: OpcodeSemantic::Wait,
    },
    OpcodeSpec {
        opcode: 51,
        name: "named_dialogue",
        operand_count: 2,
        semantic: OpcodeSemantic::Dialogue,
    },
    OpcodeSpec {
        opcode: 54,
        name: "quest_event",
        operand_count: 7,
        semantic: OpcodeSemantic::Data,
    },
    OpcodeSpec {
        opcode: 55,
        name: "quest_event_variant",
        operand_count: 4,
        semantic: OpcodeSemantic::Data,
    },
    OpcodeSpec {
        opcode: 56,
        name: "mixed_state",
        operand_count: 2,
        semantic: OpcodeSemantic::Data,
    },
    OpcodeSpec {
        opcode: 58,
        name: "branch_quest",
        operand_count: 1,
        semantic: OpcodeSemantic::Branch,
    },
    OpcodeSpec {
        opcode: 59,
        name: "set_quest_state",
        operand_count: 2,
        semantic: OpcodeSemantic::Data,
    },
    OpcodeSpec {
        opcode: 64,
        name: "set_quest_value",
        operand_count: 2,
        semantic: OpcodeSemantic::Branch,
    },
    OpcodeSpec {
        opcode: 65,
        name: "set_actor_state_short",
        operand_count: 3,
        semantic: OpcodeSemantic::State,
    },
    OpcodeSpec {
        opcode: 68,
        name: "queue_actor_group_move",
        operand_count: 3,
        semantic: OpcodeSemantic::Move,
    },
    OpcodeSpec {
        opcode: 69,
        name: "clear_actor_group",
        operand_count: 0,
        semantic: OpcodeSemantic::State,
    },
    OpcodeSpec {
        opcode: 70,
        name: "set_quest_timer",
        operand_count: 2,
        semantic: OpcodeSemantic::Branch,
    },
    OpcodeSpec {
        opcode: 71,
        name: "set_special_actor_mode",
        operand_count: 1,
        semantic: OpcodeSemantic::State,
    },
    OpcodeSpec {
        opcode: 72,
        name: "designate_special_actor",
        operand_count: 1,
        semantic: OpcodeSemantic::State,
    },
    OpcodeSpec {
        opcode: 73,
        name: "set_world_fields_40_42",
        operand_count: 1,
        semantic: OpcodeSemantic::State,
    },
    OpcodeSpec {
        opcode: 74,
        name: "call_scene",
        operand_count: 1,
        semantic: OpcodeSemantic::Branch,
    },
    OpcodeSpec {
        opcode: 75,
        name: "branch_scene",
        operand_count: 3,
        semantic: OpcodeSemantic::Branch,
    },
    OpcodeSpec {
        opcode: 76,
        name: "world_text",
        operand_count: 5,
        semantic: OpcodeSemantic::Data,
    },
    OpcodeSpec {
        opcode: 78,
        name: "branch_condition_group",
        operand_count: 4,
        semantic: OpcodeSemantic::Branch,
    },
    OpcodeSpec {
        opcode: 79,
        name: "branch_condition_pair",
        operand_count: 4,
        semantic: OpcodeSemantic::Branch,
    },
    OpcodeSpec {
        opcode: 80,
        name: "set_effect_mode",
        operand_count: 1,
        semantic: OpcodeSemantic::State,
    },
    OpcodeSpec {
        opcode: 81,
        name: "branch_result_alt",
        operand_count: 1,
        semantic: OpcodeSemantic::Branch,
    },
];

pub fn opcode_specs() -> &'static [OpcodeSpec] {
    OPCODE_SPECS
}

pub fn opcode_spec(opcode: u32) -> Option<OpcodeSpec> {
    OPCODE_SPECS
        .iter()
        .copied()
        .find(|spec| spec.opcode == opcode)
}

pub const OPCODE_SELECT_ACTOR: u32 = 27;
pub const OPCODE_MOVE_ACTOR: u32 = 31;
pub const PLAYER_ACTOR_ID: u32 = 0;

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub struct ScriptedActorPlacement {
    pub actor: u32,
    pub cell_x: u32,
    pub cell_y: u32,
    pub facing: u32,
    pub word_offset: usize,
}

impl ScriptProgram {
    pub fn label_successor(&self, label: u32) -> Option<usize> {
        self.instructions
            .iter()
            .position(|instruction| {
                instruction.opcode() == 9
                    && instruction.operand(0).is_some_and(|value| value.raw() == label)
            })
            .map(|index| index + 1)
    }

    pub fn actor_placements(&self) -> Vec<ScriptedActorPlacement> {
        let mut placements = Vec::new();
        let mut selected: Option<u32> = None;
        for instruction in &self.instructions {
            match instruction.opcode() {
                OPCODE_SELECT_ACTOR => {
                    selected = instruction.operand(0).map(|value| value.raw());
                }
                OPCODE_MOVE_ACTOR => {
                    let (Some(actor), Some(x), Some(y), Some(facing)) = (
                        selected,
                        instruction.operand(0),
                        instruction.operand(1),
                        instruction.operand(2),
                    ) else {
                        continue;
                    };
                    placements.push(ScriptedActorPlacement {
                        actor,
                        cell_x: x.raw(),
                        cell_y: y.raw(),
                        facing: facing.raw(),
                        word_offset: instruction.word_offset(),
                    });
                }
                _ => {}
            }
        }
        placements
    }

    pub fn player_spawn(&self) -> Option<ScriptedActorPlacement> {
        self.actor_placements()
            .into_iter()
            .find(|placement| placement.actor == PLAYER_ACTOR_ID)
    }
}

#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct ScriptReport {
    file_count: usize,
    command_count: usize,
    opcode_counts: BTreeMap<u32, usize>,
    unknown_opcode_counts: BTreeMap<u32, usize>,
}

impl ScriptReport {
    pub fn observe(&mut self, program: &ScriptProgram) {
        self.file_count += 1;
        self.command_count += program.instructions.len();
        for instruction in &program.instructions {
            *self.opcode_counts.entry(instruction.opcode).or_default() += 1;
            if opcode_spec(instruction.opcode).is_none() {
                *self
                    .unknown_opcode_counts
                    .entry(instruction.opcode)
                    .or_default() += 1;
            }
        }
    }

    pub fn file_count(&self) -> usize {
        self.file_count
    }

    pub fn command_count(&self) -> usize {
        self.command_count
    }

    pub fn opcode_counts(&self) -> &BTreeMap<u32, usize> {
        &self.opcode_counts
    }

    pub fn unknown_opcode_counts(&self) -> &BTreeMap<u32, usize> {
        &self.unknown_opcode_counts
    }
}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub enum BranchAction {
    Continue,
    Condition(bool),
    Jump(usize),
    JumpLabel(u32),
    Stop,
}

#[derive(Debug)]
pub struct ScriptBranchState {
    flags: [Option<i8>; 145],
}

impl Default for ScriptBranchState {
    fn default() -> Self {
        Self { flags: [None; 145] }
    }
}

impl ScriptBranchState {
    pub fn from_flags(flags: [i8; 145]) -> Self {
        Self { flags: flags.map(Some) }
    }

    pub fn set_flag(&mut self, index: usize, value: i8) -> bool {
        let Some(flag) = self.flags.get_mut(index) else {
            return false;
        };
        *flag = Some(value);
        true
    }

    pub fn update_quests(&mut self, quests: &crate::quests::QuestProgression) {
        let states = quests.script_state_bytes();
        for (index, state) in states.iter().enumerate().skip(1) {
            self.flags[index] = Some(*state as i8);
        }
    }

    pub fn evaluate(&self, instruction: &ScriptInstruction) -> BranchAction {
        match instruction.opcode() {
            2..=4 => {
                let (Some(index), Some(expected)) = (instruction.operand(0), instruction.operand(1)) else {
                    return BranchAction::Stop;
                };
                let index = index.as_i32() % 145;
                let Some(actual) = usize::try_from(index).ok()
                    .and_then(|index| self.flags.get(index)).copied().flatten() else {
                    return BranchAction::Stop;
                };
                let actual = i32::from(actual);
                let expected = expected.as_i32();
                BranchAction::Condition(match instruction.opcode() {
                    2 => actual == expected,
                    3 => actual > expected,
                    _ => actual < expected,
                })
            }
            11 => instruction.operand(0).map_or(BranchAction::Stop, |label| BranchAction::JumpLabel(label.raw())),
            5 | 6 | 9 => BranchAction::Continue,
            _ => BranchAction::Stop,
        }
    }
}

pub trait ScriptHost {
    fn try_start_transition(&mut self, instruction: &ScriptInstruction, actor: Option<u32>) -> crate::engine::TransitionStartStatus {
        self.actor_state(instruction, actor);
        crate::engine::TransitionStartStatus::Started
    }

    fn show_text(
        &mut self,
        instruction: &ScriptInstruction,
        speaker: Option<u32>,
        dialogue_index: usize,
        text: &[u8],
    );
    fn show_named_text(
        &mut self,
        instruction: &ScriptInstruction,
        _speaker_name: &[u8],
        dialogue_index: Option<usize>,
        text: &[u8],
    ) {
        self.show_text(instruction, None, dialogue_index.unwrap_or(u32::MAX as usize), text);
    }
    fn world_text(&mut self, instruction: &ScriptInstruction, _event: &ScriptEvent) {
        self.data(instruction);
    }
    fn move_actor(
        &mut self,
        instruction: &ScriptInstruction,
        actor: Option<u32>,
        x: i32,
        y: i32,
        action: Option<u32>,
    );
    fn wait(&mut self, instruction: &ScriptInstruction, ticks: u32);
    fn fade(
        &mut self,
        instruction: &ScriptInstruction,
        red: u32,
        green: u32,
        blue: u32,
        amount: u32,
    );
    fn play_sound(&mut self, instruction: &ScriptInstruction, sound_id: u32);
    fn branch(&mut self, _instruction: &ScriptInstruction) -> BranchAction {
        BranchAction::Continue
    }
    fn state(&mut self, _instruction: &ScriptInstruction) {}
    fn actor_state(&mut self, instruction: &ScriptInstruction, _actor: Option<u32>) {
        self.state(instruction);
    }
    fn data(&mut self, _instruction: &ScriptInstruction) {}
    fn unknown(&mut self, _instruction: &ScriptInstruction) {}
}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
#[repr(u32)]
pub enum ScriptPauseKind {
    Text = 1,
    Wait = 2,
    End = 3,
    BranchStop = 4,
    Movement = 5,
    GroupMovement = 6,
    MapTransition = 7,
    TransitionWait = 8,
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub enum ScriptPause {
    Text(ScriptEvent),
    Wait(ScriptEvent),
    End,
    BranchStop,
    Movement(ScriptEvent),
    GroupMovement(ScriptEvent),
    MapTransition(ScriptEvent),
    TransitionWait(ScriptEvent),
}

impl ScriptPause {
    pub fn kind(&self) -> ScriptPauseKind {
        match self {
            Self::Text(_) => ScriptPauseKind::Text,
            Self::Wait(_) => ScriptPauseKind::Wait,
            Self::End => ScriptPauseKind::End,
            Self::BranchStop => ScriptPauseKind::BranchStop,
            Self::Movement(_) => ScriptPauseKind::Movement,
            Self::GroupMovement(_) => ScriptPauseKind::GroupMovement,
            Self::MapTransition(_) => ScriptPauseKind::MapTransition,
            Self::TransitionWait(_) => ScriptPauseKind::TransitionWait,
        }
    }

    pub fn event(&self) -> Option<&ScriptEvent> {
        match self {
            Self::Text(event) | Self::Wait(event) | Self::Movement(event) | Self::GroupMovement(event) | Self::MapTransition(event) | Self::TransitionWait(event) => Some(event),
            Self::End | Self::BranchStop => None,
        }
    }
}

#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct ScriptCursor {
    pc: usize,
    current_actor: Option<u32>,
    special_actor_designation: Option<u32>,
    expression: i32,
    steps: usize,
    condition_scan: Option<(usize, bool)>,
    continuation: Option<usize>,
    condition_resume: Option<usize>,
    group_move_count: usize,
    skip_target: Option<u32>,
}

enum Exec {
    Advanced,
    Exhausted,
    Pause(ScriptPause),
}

impl ScriptCursor {
    fn event_for(
        instruction: &ScriptInstruction,
        kind: ScriptEventKind,
        actor: Option<u32>,
        values: [u32; 4],
        dialogue_index: Option<usize>,
        text: &[u8],
    ) -> ScriptEvent {
        ScriptEvent {
            kind,
            opcode: instruction.opcode,
            actor,
            values,
            operands: instruction.args.iter().map(|value| value.raw()).collect(),
            word_offset: instruction.word_offset,
            dialogue_index,
            text: text.to_vec(),
        }
    }

    fn emit_dialogue(
        &self,
        instruction: &ScriptInstruction,
        dialogue: &DialogueTable,
        argument: usize,
        speaker: Option<u32>,
    ) -> Result<ScriptEvent, ScriptError> {
        let value = instruction
            .operand(argument)
            .ok_or_else(|| ScriptError::Invalid {
                format: "script dialogue",
                reason: format!(
                    "missing operand {argument} at instruction {}",
                    instruction.word_offset()
                ),
            })?;
        let Some(index) = value.dialogue_index() else {
            return Err(ScriptError::MissingDialogue {
                raw: value.raw(),
                pc: instruction.word_offset(),
            });
        };
        let text = dialogue.entry(index).ok_or(ScriptError::MissingDialogue {
            raw: value.raw(),
            pc: instruction.word_offset(),
        })?;
        Ok(Self::event_for(
            instruction,
            ScriptEventKind::Text,
            speaker,
            [0; 4],
            Some(index),
            text,
        ))
    }

    fn exec_one<H: ScriptHost>(
        &mut self,
        program: &ScriptProgram,
        dialogue: &DialogueTable,
        host: &mut H,
    ) -> Result<Exec, ScriptError> {
        let Some(instruction) = program.instructions.get(self.pc) else {
            self.expression = 0;
            return Ok(Exec::Exhausted);
        };
        self.steps += 1;
        if let Some((origin, mut failed)) = self.condition_scan {
            if instruction.opcode == 5 {
                failed = !failed;
                self.condition_scan = Some((origin, failed));
            }
            if instruction.opcode == 6 {
                self.condition_scan = None;
            } else if failed {
                self.pc = self.continuation.unwrap_or(self.pc + 1);
                return Ok(Exec::Advanced);
            } else if !matches!(instruction.opcode,
                7 | 8 | 23 | 24 | 25 | 27 | 31 | 35 | 36 | 39 | 40 | 42 | 46 | 47 |
                56 | 57 | 59 | 62 | 64 | 65 | 67 | 68 | 69 | 71 | 72 | 73 | 75 |
                76 | 77 | 78 | 79 | 80)
            {
                self.condition_resume = Some(self.continuation.unwrap_or(self.pc + 1));
                self.continuation = Some(origin);
                self.condition_scan = None;
            }
        }
        if instruction.opcode == 0 {
            self.expression = 0;
            self.continuation = None;
            self.condition_resume = None;
            return Ok(Exec::Pause(ScriptPause::End));
        }
        if matches!(instruction.opcode, 5 | 6) {
            self.continuation = None;
            self.condition_resume = None;
        }
        if instruction.opcode == 27 {
            self.current_actor = instruction.operand(0).map(|value| value.raw());
            self.expression = 0;
        }
        if instruction.opcode == 10 {
            self.skip_target = instruction
                .operand(0)
                .map(|value| value.raw())
                .filter(|label| *label != 0);
        }
        if instruction.opcode == 28 {
            if let Some(value) = instruction.operand(0) {
                self.expression = value.as_i32();
            }
        }
        let mut pause = None;
        let mut hold_pc = false;
        match instruction.opcode {
            20 | 21 => {
                match host.try_start_transition(instruction, self.current_actor) {
                    crate::engine::TransitionStartStatus::Started => {}
                    crate::engine::TransitionStartStatus::Busy => {
                        hold_pc = true;
                        let mut values = [0; 4];
                        for (output, arg) in values.iter_mut().zip(&instruction.args) { *output = arg.raw(); }
                        pause = Some(ScriptPause::TransitionWait(Self::event_for(
                            instruction, ScriptEventKind::State, None, values, None, &[],
                        )));
                    }
                    crate::engine::TransitionStartStatus::Invalid => {
                        return Err(ScriptError::Invalid {
                            format: "script transition",
                            reason: "expected opcode20/21 and three RGB operands".to_string(),
                        });
                    }
                }
            }
            48 | 80 => host.actor_state(instruction, None),
            41 => {
                if let Some((map, x, y, facing)) = instruction.map_transition() {
                    host.actor_state(instruction, None);
                    pause = Some(ScriptPause::MapTransition(Self::event_for(
                        instruction, ScriptEventKind::State, None,
                        [u32::from(map), u32::from(x), u32::from(y), u32::from(facing)], None, &[],
                    )));
                }
            }
            22 => {
                if instruction.args.len() == 4 {
                    host.fade(
                        instruction,
                        instruction.args[0].raw(),
                        instruction.args[1].raw(),
                        instruction.args[2].raw(),
                        instruction.args[3].raw(),
                    );
                }
            }
            23 | 24 => {
                if let Some(value) = instruction.operand(0) {
                    host.play_sound(instruction, value.raw());
                }
            }
            50 => {
                let ticks = instruction.operand(0).map(|value| value.raw()).unwrap_or(0);
                host.wait(instruction, ticks);
                pause = Some(ScriptPause::Wait(Self::event_for(
                    instruction,
                    ScriptEventKind::Wait,
                    None,
                    [ticks, 0, 0, 0],
                    None,
                    &[],
                )));
            }

            29 => {
                let event = self.emit_dialogue(instruction, dialogue, 0, self.current_actor)?;
                host.show_text(
                    instruction,
                    event.actor,
                    event.dialogue_index.unwrap(),
                    &event.text,
                );
                pause = Some(ScriptPause::Text(event));
            }
            51 => {
                let mut resolved = [(None, &[][..]); 2];
                for (argument, result) in resolved.iter_mut().enumerate() {
                    let value = instruction.operand(argument).ok_or_else(|| ScriptError::Invalid {
                        format: "named dialogue",
                        reason: format!("missing operand {argument} at instruction {}", instruction.word_offset()),
                    })?;
                    if value.as_i32() >= 0 {
                        let index = value.dialogue_index().ok_or(ScriptError::MissingDialogue {
                            raw: value.raw(), pc: instruction.word_offset(),
                        })?;
                        let text = dialogue.entry(index).ok_or(ScriptError::MissingDialogue {
                            raw: value.raw(), pc: instruction.word_offset(),
                        })?;
                        *result = (Some(index), text);
                    }
                }
                let event = Self::event_for(
                    instruction, ScriptEventKind::Text, None, [0; 4], resolved[1].0, resolved[1].1,
                );
                host.show_named_text(instruction, resolved[0].1, event.dialogue_index, &event.text);
                pause = Some(ScriptPause::Text(event));
            }
            31 => {
                if instruction.args.len() == 3 {
                    host.move_actor(
                        instruction,
                        self.current_actor,
                        instruction.args[0].as_i32(),
                        instruction.args[1].as_i32(),
                        Some(instruction.args[2].raw()),
                    );
                }
            }
            32 => {
                if instruction.args.len() == 2 {
                    host.move_actor(
                        instruction,
                        self.current_actor,
                        instruction.args[0].as_i32(),
                        instruction.args[1].as_i32(),
                        None,
                    );
                    pause = Some(ScriptPause::Movement(Self::event_for(
                        instruction, ScriptEventKind::MoveActor, self.current_actor,
                        [instruction.args[0].raw(), instruction.args[1].raw(), u32::MAX, 0], None, &[],
                    )));
                }
            }
            37 => {
                host.actor_state(instruction, None);
                if self.group_move_count > 0 {
                    pause = Some(ScriptPause::GroupMovement(Self::event_for(
                        instruction, ScriptEventKind::State, None, [0; 4], None, &[],
                    )));
                }
            }
            72 => {
                if let Some(actor) = instruction.operand(0).map(|value| value.raw()) {
                    self.special_actor_designation = Some(actor);
                    host.actor_state(instruction, Some(actor));
                }
            }
            69 => {
                self.group_move_count = 0;
                host.actor_state(instruction, None);
            }
            68 => {
                if instruction.args.len() == 3 {
                    self.group_move_count += 1;
                    host.move_actor(
                        instruction,
                        Some(instruction.args[2].raw()),
                        instruction.args[0].as_i32(),
                        instruction.args[1].as_i32(),
                        None,
                    );
                }
            }
            76 => {
                if instruction.args.len() == 5 {
                    let mut event = self.emit_dialogue(instruction, dialogue, 2, None)?;
                    event.kind = ScriptEventKind::Data;
                    event.values = [instruction.args[0].raw(), instruction.args[1].raw(),
                        instruction.args[3].raw(), instruction.args[4].raw()];
                    host.world_text(instruction, &event);
                }
            }
            _ if opcode_spec(instruction.opcode)
                .is_some_and(|spec| spec.semantic == OpcodeSemantic::Branch) =>
            {
                match host.branch(instruction) {
                    BranchAction::Continue => {}
                    BranchAction::Condition(matches) => {
                        let resume = self.condition_resume.take();
                        self.condition_scan = Some((self.pc, resume.is_none() && !matches));
                        self.continuation = None;
                        self.pc = resume.unwrap_or(self.pc + 1);
                        hold_pc = true;
                    }
                    BranchAction::Stop => {
                        pause = Some(ScriptPause::BranchStop);
                        hold_pc = true;
                    }
                    BranchAction::JumpLabel(label) => {
                        self.condition_scan = None;
                        self.continuation = None;
                        self.condition_resume = None;
                        self.pc = program.label_successor(label).unwrap_or(program.instructions.len());
                        if self.pc == program.instructions.len() {
                            pause = Some(ScriptPause::End);
                        }
                        hold_pc = true;
                    }
                    BranchAction::Jump(target) => {
                        if target >= program.instructions.len() {
                            return Err(ScriptError::Invalid {
                                format: "script branch",
                                reason: format!("target {target} is outside the program"),
                            });
                        }
                        self.pc = target;
                        hold_pc = true;
                    }
                }
            }
            _ if opcode_spec(instruction.opcode).is_none() => host.unknown(instruction),
            _ if opcode_spec(instruction.opcode)
                .is_some_and(|spec| spec.semantic == OpcodeSemantic::Data) =>
            {
                host.data(instruction);
            }
            _ => host.actor_state(instruction, self.current_actor),
        }
        if !hold_pc {
            self.pc = self.continuation.unwrap_or(self.pc + 1);
        }
        Ok(match pause {
            Some(pause) => Exec::Pause(pause),
            None => Exec::Advanced,
        })
    }

    pub fn next_pause<H: ScriptHost>(
        &mut self,
        program: &ScriptProgram,
        dialogue: &DialogueTable,
        host: &mut H,
        max_steps: usize,
    ) -> Result<ScriptPause, ScriptError> {
        self.steps = 0;
        loop {
            if self.steps >= max_steps {
                return Err(ScriptError::StepLimit { limit: max_steps });
            }
            match self.exec_one(program, dialogue, host)? {
                Exec::Advanced => {}
                Exec::Exhausted => return Ok(ScriptPause::End),
                Exec::Pause(pause) => return Ok(pause),
            }
        }
    }

    pub fn run<H: ScriptHost>(
        &mut self,
        program: &ScriptProgram,
        dialogue: &DialogueTable,
        host: &mut H,
        max_steps: usize,
    ) -> Result<ScriptRunReport, ScriptError> {
        self.steps = 0;
        loop {
            if self.steps >= max_steps {
                return Err(ScriptError::StepLimit { limit: max_steps });
            }
            match self.exec_one(program, dialogue, host)? {
                Exec::Advanced => {}
                Exec::Exhausted => break,
                Exec::Pause(ScriptPause::Text(_)) | Exec::Pause(ScriptPause::Wait(_)) | Exec::Pause(ScriptPause::Movement(_)) | Exec::Pause(ScriptPause::GroupMovement(_)) | Exec::Pause(ScriptPause::MapTransition(_)) => {}
                Exec::Pause(ScriptPause::End) => {
                    return Ok(ScriptRunReport {
                        steps: self.steps,
                        completed: true,
                    });
                }
                Exec::Pause(ScriptPause::BranchStop) | Exec::Pause(ScriptPause::TransitionWait(_)) => break,
            }
        }
        Ok(ScriptRunReport {
            steps: self.steps,
            completed: false,
        })
    }

    pub fn program_counter(&self) -> usize {
        self.pc
    }

    pub fn current_actor(&self) -> Option<u32> {
        self.current_actor
    }

    pub fn skip_target(&self) -> Option<u32> {
        self.skip_target
    }

    pub fn skip(&mut self, program: &ScriptProgram) -> bool {
        let Some(label) = self.skip_target else {
            return false;
        };
        let Some(target) = program.label_successor(label) else {
            return false;
        };
        self.condition_scan = None;
        self.continuation = None;
        self.condition_resume = None;
        self.pc = target;
        true
    }
}

pub struct ScriptInterpreter<'a> {
    program: &'a ScriptProgram,
    dialogue: &'a DialogueTable,
    cursor: ScriptCursor,
}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub struct ScriptRunReport {
    pub steps: usize,
    pub completed: bool,
}

impl<'a> ScriptInterpreter<'a> {
    pub fn new(program: &'a ScriptProgram, dialogue: &'a DialogueTable) -> Self {
        Self {
            program,
            dialogue,
            cursor: ScriptCursor::default(),
        }
    }

    pub fn run<H: ScriptHost>(
        &mut self,
        host: &mut H,
        max_steps: usize,
    ) -> Result<ScriptRunReport, ScriptError> {
        self.cursor
            .run(self.program, self.dialogue, host, max_steps)
    }

    pub fn next_pause<H: ScriptHost>(
        &mut self,
        host: &mut H,
        max_steps: usize,
    ) -> Result<ScriptPause, ScriptError> {
        self.cursor
            .next_pause(self.program, self.dialogue, host, max_steps)
    }

    pub fn skip(&mut self) -> bool {
        self.cursor.skip(self.program)
    }

    pub fn skip_target(&self) -> Option<u32> {
        self.cursor.skip_target()
    }

    pub fn program_counter(&self) -> usize {
        self.cursor.program_counter()
    }

    pub fn current_actor(&self) -> Option<u32> {
        self.cursor.current_actor()
    }
}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
#[repr(u32)]
pub enum ScriptEventKind {
    End = 0,
    Text = 1,
    MoveActor = 2,
    Wait = 3,
    Fade = 4,
    PlaySound = 5,
    Branch = 6,
    State = 7,
    Data = 8,
    Unknown = 9,
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ScriptEvent {
    pub kind: ScriptEventKind,
    pub opcode: u32,
    pub actor: Option<u32>,
    pub values: [u32; 4],
    pub operands: Vec<u32>,
    pub word_offset: usize,
    pub dialogue_index: Option<usize>,
    pub text: Vec<u8>,
}

impl ScriptEvent {
    pub fn speaker_name<'a>(&self, dialogue: &'a DialogueTable) -> Option<&'a [u8]> {
        if self.kind != ScriptEventKind::Text || self.opcode != 51 {
            return None;
        }
        let raw = *self.operands.first()?;
        if (raw as i32) < 0 {
            return Some(&[]);
        }
        dialogue.entry(raw.checked_sub(DIALOGUE_REFERENCE_BASE)? as usize)
    }
}

#[derive(Debug, Default)]
pub struct RecordingHost {
    events: Vec<ScriptEvent>,
    branch_state: Option<ScriptBranchState>,
}

impl RecordingHost {
    pub fn with_branch_state(branch_state: ScriptBranchState) -> Self {
        Self { events: Vec::new(), branch_state: Some(branch_state) }
    }

    pub fn events(&self) -> &[ScriptEvent] {
        &self.events
    }

    fn push(
        &mut self,
        kind: ScriptEventKind,
        instruction: &ScriptInstruction,
        actor: Option<u32>,
        values: [u32; 4],
        dialogue_index: Option<usize>,
        text: &[u8],
    ) {
        self.events.push(ScriptEvent {
            kind,
            opcode: instruction.opcode,
            actor,
            values,
            operands: instruction.args.iter().map(|value| value.raw()).collect(),
            word_offset: instruction.word_offset,
            dialogue_index,
            text: text.to_vec(),
        });
    }
}

impl ScriptHost for RecordingHost {
    fn show_text(
        &mut self,
        instruction: &ScriptInstruction,
        speaker: Option<u32>,
        dialogue_index: usize,
        text: &[u8],
    ) {
        self.push(
            ScriptEventKind::Text,
            instruction,
            speaker,
            [0; 4],
            Some(dialogue_index),
            text,
        );
    }

    fn show_named_text(
        &mut self,
        instruction: &ScriptInstruction,
        _speaker_name: &[u8],
        dialogue_index: Option<usize>,
        text: &[u8],
    ) {
        self.push(ScriptEventKind::Text, instruction, None, [0; 4], dialogue_index, text);
    }

    fn world_text(&mut self, _instruction: &ScriptInstruction, event: &ScriptEvent) {
        self.events.push(event.clone());
    }

    fn move_actor(
        &mut self,
        instruction: &ScriptInstruction,
        actor: Option<u32>,
        x: i32,
        y: i32,
        action: Option<u32>,
    ) {
        self.push(
            ScriptEventKind::MoveActor,
            instruction,
            actor,
            [x as u32, y as u32, action.unwrap_or(u32::MAX), 0],
            None,
            &[],
        );
    }

    fn wait(&mut self, instruction: &ScriptInstruction, ticks: u32) {
        self.push(
            ScriptEventKind::Wait,
            instruction,
            None,
            [ticks, 0, 0, 0],
            None,
            &[],
        );
    }

    fn fade(
        &mut self,
        instruction: &ScriptInstruction,
        red: u32,
        green: u32,
        blue: u32,
        amount: u32,
    ) {
        self.push(
            ScriptEventKind::Fade,
            instruction,
            None,
            [red, green, blue, amount],
            None,
            &[],
        );
    }

    fn play_sound(&mut self, instruction: &ScriptInstruction, sound_id: u32) {
        self.push(
            ScriptEventKind::PlaySound,
            instruction,
            None,
            [sound_id, 0, 0, 0],
            None,
            &[],
        );
    }

    fn branch(&mut self, instruction: &ScriptInstruction) -> BranchAction {
        self.push(
            ScriptEventKind::Branch,
            instruction,
            None,
            [instruction.opcode, 0, 0, 0],
            None,
            &[],
        );
        self.branch_state.as_ref().map_or(BranchAction::Continue, |state| state.evaluate(instruction))
    }

    fn state(&mut self, instruction: &ScriptInstruction) {
        self.push(ScriptEventKind::State, instruction, None, [0; 4], None, &[]);
    }

    fn actor_state(&mut self, instruction: &ScriptInstruction, actor: Option<u32>) {
        self.push(ScriptEventKind::State, instruction, actor, [0; 4], None, &[]);
    }

    fn data(&mut self, instruction: &ScriptInstruction) {
        self.push(ScriptEventKind::Data, instruction, None, [0; 4], None, &[]);
    }

    fn unknown(&mut self, instruction: &ScriptInstruction) {
        self.push(
            ScriptEventKind::Unknown,
            instruction,
            None,
            [0; 4],
            None,
            &[],
        );
    }
}

pub fn timeline_from_bytes(
    script_bytes: &[u8],
    dialogue_bytes: &[u8],
) -> Result<Vec<ScriptEvent>, ScriptError> {
    let program = ScriptProgram::parse_zt1(script_bytes)?;
    let dialogue = DialogueTable::parse_any(dialogue_bytes)?;
    let mut host = RecordingHost::default();
    let mut interpreter = ScriptInterpreter::new(&program, &dialogue);
    interpreter.run(
        &mut host,
        program.instructions.len().saturating_mul(4).max(1),
    )?;
    Ok(host.events)
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct NativeScriptEventInfo {
    pub kind: u32,
    pub actor: u32,
    pub value0: u32,
    pub value1: u32,
    pub value2: u32,
    pub value3: u32,
    pub dialogue_index: u32,
    pub text_length: u32,
}

fn event_info(event: &ScriptEvent) -> NativeScriptEventInfo {
    let values = event.values;
    NativeScriptEventInfo {
        kind: event.kind as u32,
        actor: event.actor.unwrap_or(u32::MAX),
        value0: values[0],
        value1: values[1],
        value2: values[2],
        value3: values[3],
        dialogue_index: event
            .dialogue_index
            .unwrap_or(u32::MAX as usize)
            .min(u32::MAX as usize) as u32,
        text_length: event.text.len().min(u32::MAX as usize) as u32,
    }
}

struct EngineScriptHost<'a> {
    recording: RecordingHost,
    engine: &'a mut crate::engine::NativeEngine,
    unhandled: Vec<ScriptEvent>,
}

impl EngineScriptHost<'_> {
    fn flush(&mut self) {
        for event in self.recording.events.drain(..) {
            if !self.engine.apply_actor_script_event(&event) {
                self.unhandled.push(event);
            }
        }
    }
}

impl ScriptHost for EngineScriptHost<'_> {
    fn try_start_transition(&mut self, instruction: &ScriptInstruction, _actor: Option<u32>) -> crate::engine::TransitionStartStatus {
        self.flush();
        let [red, green, blue] = instruction.args.as_slice() else {
            return crate::engine::TransitionStartStatus::Invalid;
        };
        self.engine.try_start_transition(instruction.opcode, [red.raw(), green.raw(), blue.raw()])
    }

    fn show_text(&mut self, instruction: &ScriptInstruction, speaker: Option<u32>, dialogue_index: usize, text: &[u8]) {
        self.recording.show_text(instruction, speaker, dialogue_index, text);
    }

    fn show_named_text(&mut self, instruction: &ScriptInstruction, speaker_name: &[u8], dialogue_index: Option<usize>, text: &[u8]) {
        self.recording.show_named_text(instruction, speaker_name, dialogue_index, text);
    }

    fn world_text(&mut self, instruction: &ScriptInstruction, event: &ScriptEvent) {
        self.recording.world_text(instruction, event);
    }

    fn move_actor(&mut self, instruction: &ScriptInstruction, actor: Option<u32>, x: i32, y: i32, action: Option<u32>) {
        self.recording.move_actor(instruction, actor, x, y, action);
    }

    fn wait(&mut self, instruction: &ScriptInstruction, ticks: u32) {
        self.recording.wait(instruction, ticks);
    }

    fn fade(&mut self, instruction: &ScriptInstruction, red: u32, green: u32, blue: u32, amount: u32) {
        self.recording.fade(instruction, red, green, blue, amount);
    }

    fn play_sound(&mut self, instruction: &ScriptInstruction, sound_id: u32) {
        self.recording.play_sound(instruction, sound_id);
    }

    fn branch(&mut self, instruction: &ScriptInstruction) -> BranchAction {
        self.recording.branch(instruction)
    }

    fn actor_state(&mut self, instruction: &ScriptInstruction, actor: Option<u32>) {
        self.recording.actor_state(instruction, actor);
        if matches!(instruction.opcode, 71 | 72) { self.flush(); }
    }

    fn data(&mut self, instruction: &ScriptInstruction) { self.recording.data(instruction); }
    fn unknown(&mut self, instruction: &ScriptInstruction) { self.recording.unknown(instruction); }
}

pub struct ScriptPlayer {
    program: ScriptProgram,
    dialogue: DialogueTable,
    cursor: ScriptCursor,
    pause: Option<ScriptPause>,
    dialogue_context: Option<(Option<u32>, i32, bool)>,
    host_events: Vec<ScriptEvent>,
}

impl ScriptPlayer {
    pub fn advance_with_engine_state(
        &mut self,
        engine: &mut crate::engine::NativeEngine,
        state: ScriptBranchState,
        max_steps: usize,
    ) -> Result<ScriptPause, ScriptError> {
        let mut recording = RecordingHost::with_branch_state(state);
        recording.events = std::mem::take(&mut self.host_events);
        let mut host = EngineScriptHost { recording, engine, unhandled: Vec::new() };
        host.flush();
        let result = self.next_pause(&mut host, max_steps);
        host.flush();
        self.host_events = host.unhandled;
        result
    }

    pub fn advance_with_quests(
        &mut self,
        quests: &crate::quests::QuestProgression,
        max_steps: usize,
    ) -> Result<ScriptPause, ScriptError> {
        let mut state = ScriptBranchState::default();
        state.update_quests(quests);
        self.advance_with_state(state, max_steps)
    }

    pub fn advance_with_state(
        &mut self,
        state: ScriptBranchState,
        max_steps: usize,
    ) -> Result<ScriptPause, ScriptError> {
        let mut host = RecordingHost::with_branch_state(state);
        let result = self.next_pause(&mut host, max_steps);
        self.host_events.extend(host.events);
        result
    }

    pub fn consume_host_events(&mut self, mut consume: impl FnMut(&ScriptEvent) -> bool) -> usize {
        let before = self.host_events.len();
        self.host_events.retain(|event| !consume(event));
        before - self.host_events.len()
    }

    pub fn new(program: ScriptProgram, dialogue: DialogueTable) -> Self {
        Self {
            program,
            dialogue,
            cursor: ScriptCursor::default(),
            pause: None,
            dialogue_context: None,
            host_events: Vec::new(),
        }
    }

    pub fn from_bytes(script_bytes: &[u8], dialogue_bytes: &[u8]) -> Result<Self, ScriptError> {
        Ok(Self::new(
            ScriptProgram::parse_zt1(script_bytes)?,
            DialogueTable::parse_any(dialogue_bytes)?,
        ))
    }

    pub fn next_pause<H: ScriptHost>(
        &mut self,
        host: &mut H,
        max_steps: usize,
    ) -> Result<ScriptPause, ScriptError> {
        self.dialogue_context = None;
        let pause = self
            .cursor
            .next_pause(&self.program, &self.dialogue, host, max_steps)?;
        if let ScriptPause::Text(event) = &pause {
            self.dialogue_context = Some((event.actor, self.cursor.expression, event.opcode == 51));
        }
        self.pause = Some(pause.clone());
        Ok(pause)
    }

    pub fn run<H: ScriptHost>(
        &mut self,
        host: &mut H,
        max_steps: usize,
    ) -> Result<ScriptRunReport, ScriptError> {
        self.dialogue_context = None;
        self.pause = None;
        self.cursor
            .run(&self.program, &self.dialogue, host, max_steps)
    }

    pub fn special_actor_designation(&self) -> Option<u32> {
        self.cursor.special_actor_designation
    }

    pub fn skip_allowed(&self) -> bool {
        self.cursor.skip_target().is_some()
    }

    pub fn skip_target(&self) -> Option<u32> {
        self.cursor.skip_target()
    }

    pub fn skip(&mut self) -> bool {
        if !self.cursor.skip(&self.program) {
            return false;
        }
        self.dialogue_context = None;
        self.pause = None;
        self.host_events.clear();
        true
    }

    pub fn clear_special_actor_designation(&mut self) -> Option<u32> {
        self.cursor.special_actor_designation.take()
    }

    pub fn dialogue_context(&self) -> Option<(Option<u32>, i32, bool)> {
        self.dialogue_context
    }

    pub fn speaker_name(&self) -> Option<&[u8]> {
        self.pause.as_ref()?.event()?.speaker_name(&self.dialogue)
    }

    pub fn pause(&self) -> Option<&ScriptPause> {
        self.pause.as_ref()
    }

    pub fn program_counter(&self) -> usize {
        self.cursor.program_counter()
    }

    pub fn word_offset(&self) -> Option<usize> {
        self.pause
            .as_ref()
            .and_then(ScriptPause::event)
            .map(|event| event.word_offset)
    }
}

fn ffi_timeline(
    script_data: *const u8,
    script_len: usize,
    dialogue_data: *const u8,
    dialogue_len: usize,
) -> Option<Vec<ScriptEvent>> {
    if script_data.is_null() || dialogue_data.is_null() {
        return None;
    }
    let script = unsafe { std::slice::from_raw_parts(script_data, script_len) };
    let dialogue = unsafe { std::slice::from_raw_parts(dialogue_data, dialogue_len) };
    timeline_from_bytes(script, dialogue).ok()
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_script_event_count(
    script_data: *const u8,
    script_len: usize,
    dialogue_data: *const u8,
    dialogue_len: usize,
) -> u32 {
    ffi_timeline(script_data, script_len, dialogue_data, dialogue_len)
        .map(|events| events.len().min(u32::MAX as usize) as u32)
        .unwrap_or(0)
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_script_event_info(
    script_data: *const u8,
    script_len: usize,
    dialogue_data: *const u8,
    dialogue_len: usize,
    event_index: u32,
    info: *mut NativeScriptEventInfo,
) -> bool {
    let Some(info) = (unsafe { info.as_mut() }) else {
        return false;
    };
    let Some(events) = ffi_timeline(script_data, script_len, dialogue_data, dialogue_len) else {
        return false;
    };
    let Some(event) = events.get(event_index as usize) else {
        return false;
    };
    *info = event_info(event);
    true
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_script_event_text_copy(
    script_data: *const u8,
    script_len: usize,
    dialogue_data: *const u8,
    dialogue_len: usize,
    event_index: u32,
    output: *mut u8,
    output_len: usize,
) -> usize {
    let Some(events) = ffi_timeline(script_data, script_len, dialogue_data, dialogue_len) else {
        return 0;
    };
    let Some(event) = events.get(event_index as usize) else {
        return 0;
    };
    let copy_len = event.text.len().min(output_len);
    if copy_len > 0 && !output.is_null() {
        unsafe { std::ptr::copy_nonoverlapping(event.text.as_ptr(), output, copy_len) };
    }
    event.text.len()
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_script_player_create(
    script_data: *const u8,
    script_len: usize,
    dialogue_data: *const u8,
    dialogue_len: usize,
) -> *mut ScriptPlayer {
    if script_data.is_null() || dialogue_data.is_null() {
        return std::ptr::null_mut();
    }
    let script = unsafe { std::slice::from_raw_parts(script_data, script_len) };
    let dialogue = unsafe { std::slice::from_raw_parts(dialogue_data, dialogue_len) };
    match ScriptPlayer::from_bytes(script, dialogue) {
        Ok(player) => Box::into_raw(Box::new(player)),
        Err(_) => std::ptr::null_mut(),
    }
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_script_player_destroy(player: *mut ScriptPlayer) {
    if !player.is_null() {
        drop(unsafe { Box::from_raw(player) });
    }
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_script_player_advance(
    player: *mut ScriptPlayer,
    info: *mut NativeScriptEventInfo,
) -> u32 {
    if let Some(info) = unsafe { info.as_mut() } {
        *info = NativeScriptEventInfo::default();
    }
    let Some(player) = (unsafe { player.as_mut() }) else {
        return 0;
    };
    let max_steps = player
        .program
        .instructions()
        .len()
        .saturating_mul(4)
        .saturating_add(8);
    let mut host = RecordingHost::default();
    let result = player.next_pause(&mut host, max_steps);
    player.host_events = host.events;
    let Ok(pause) = result else {
        return 0;
    };
    let kind = pause.kind() as u32;
    if let (Some(event), Some(info)) = (pause.event(), unsafe { info.as_mut() }) {
        *info = event_info(event);
    }
    kind
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_script_player_advance_with_flags(
    player: *mut ScriptPlayer,
    flags: *const i8,
    flags_len: usize,
    info: *mut NativeScriptEventInfo,
) -> u32 {
    if let Some(info) = unsafe { info.as_mut() } {
        *info = NativeScriptEventInfo::default();
    }
    if !(flags.is_null() && flags_len == 0) && (flags.is_null() || flags_len != 145) {
        return 0;
    }
    let Some(player) = (unsafe { player.as_mut() }) else {
        return 0;
    };
    let state = if flags.is_null() {
        ScriptBranchState::default()
    } else {
        let flags: [i8; 145] = unsafe { std::slice::from_raw_parts(flags, flags_len) }.try_into().unwrap();
        ScriptBranchState::from_flags(flags)
    };
    let max_steps = player.program.instructions().len().saturating_mul(4).saturating_add(8);
    let Ok(pause) = player.advance_with_state(state, max_steps) else {
        return 0;
    };
    if let (Some(event), Some(info)) = (pause.event(), unsafe { info.as_mut() }) {
        *info = event_info(event);
    }
    pause.kind() as u32
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_script_player_advance_with_quests(
    player: *mut ScriptPlayer,
    states: *const u8,
    states_len: usize,
    info: *mut NativeScriptEventInfo,
) -> u32 {
    if let Some(info) = unsafe { info.as_mut() } {
        *info = NativeScriptEventInfo::default();
    }
    if states.is_null() || states_len != 140 {
        return 0;
    }
    let Some(player) = (unsafe { player.as_mut() }) else {
        return 0;
    };
    let states = unsafe { std::slice::from_raw_parts(states, states_len) };
    let mut branch_state = ScriptBranchState::default();
    for (index, state) in states.iter().enumerate().skip(1) {
        branch_state.set_flag(index, *state as i8);
    }
    let max_steps = player.program.instructions().len().saturating_mul(4).saturating_add(8);
    let Ok(pause) = player.advance_with_state(branch_state, max_steps) else {
        return 0;
    };
    if let (Some(event), Some(info)) = (pause.event(), unsafe { info.as_mut() }) {
        *info = event_info(event);
    }
    pause.kind() as u32
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_script_player_advance_with_engine_quests(
    player: *mut ScriptPlayer,
    engine: *mut crate::engine::NativeEngine,
    states: *const u8,
    states_len: usize,
    info: *mut NativeScriptEventInfo,
) -> u32 {
    if let Some(info) = unsafe { info.as_mut() } { *info = NativeScriptEventInfo::default(); }
    if states.is_null() || states_len != 140 { return 0; }
    let (Some(player), Some(engine)) = (unsafe { player.as_mut() }, unsafe { engine.as_mut() }) else { return 0; };
    let states = unsafe { std::slice::from_raw_parts(states, states_len) };
    let mut state = ScriptBranchState::default();
    for (index, value) in states.iter().enumerate().skip(1) { state.set_flag(index, *value as i8); }
    let max_steps = player.program.instructions().len().saturating_mul(4).saturating_add(8);
    let Ok(pause) = player.advance_with_engine_state(engine, state, max_steps) else { return 0; };
    if let (Some(event), Some(info)) = (pause.event(), unsafe { info.as_mut() }) { *info = event_info(event); }
    pause.kind() as u32
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_script_player_text_length(player: *mut ScriptPlayer) -> usize {
    unsafe { player.as_ref() }
        .and_then(ScriptPlayer::pause)
        .and_then(ScriptPause::event)
        .map_or(0, |event| event.text.len())
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_script_player_text_copy(
    player: *mut ScriptPlayer,
    output: *mut u8,
    output_len: usize,
) -> usize {
    let Some(event) = unsafe { player.as_ref() }
        .and_then(ScriptPlayer::pause)
        .and_then(ScriptPause::event)
    else {
        return 0;
    };
    let copy_len = event.text.len().min(output_len);
    if copy_len > 0 && !output.is_null() {
        unsafe { std::ptr::copy_nonoverlapping(event.text.as_ptr(), output, copy_len) };
    }
    event.text.len()
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_script_player_name_copy(
    player: *const ScriptPlayer,
    output: *mut u8,
    output_len: usize,
) -> usize {
    let Some(name) = unsafe { player.as_ref() }.and_then(ScriptPlayer::speaker_name) else {
        return 0;
    };
    let copy_len = name.len().min(output_len);
    if copy_len > 0 && !output.is_null() {
        unsafe { std::ptr::copy_nonoverlapping(name.as_ptr(), output, copy_len) };
    }
    name.len()
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_script_player_program_counter(player: *mut ScriptPlayer) -> u32 {
    unsafe { player.as_ref() }.map_or(0, |player| {
        player.program_counter().min(u32::MAX as usize) as u32
    })
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_script_player_event_count(player: *const ScriptPlayer) -> usize {
    unsafe { player.as_ref() }.map_or(0, |player| player.host_events.len())
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_script_player_consume_events(player: *mut ScriptPlayer, count: usize) -> usize {
    let Some(player) = (unsafe { player.as_mut() }) else {
        return 0;
    };
    let count = count.min(player.host_events.len());
    player.host_events.drain(..count);
    count
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_script_player_event(
    player: *const ScriptPlayer,
    index: usize,
    info: *mut NativeScriptEventInfo,
    opcode: *mut u32,
) -> bool {
    if info.is_null() || opcode.is_null() {
        return false;
    }
    let Some(event) = (unsafe { player.as_ref() }).and_then(|player| player.host_events.get(index))
    else {
        return false;
    };
    unsafe {
        *info = event_info(event);
        *opcode = event.opcode;
    }
    true
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_script_player_event_text_copy(
    player: *const ScriptPlayer,
    index: usize,
    output: *mut u8,
    capacity: usize,
) -> usize {
    let Some(event) = (unsafe { player.as_ref() }).and_then(|player| player.host_events.get(index))
    else {
        return 0;
    };
    let copy_len = event.text.len().min(capacity);
    if copy_len > 0 && !output.is_null() {
        unsafe { std::ptr::copy_nonoverlapping(event.text.as_ptr(), output, copy_len) };
    }
    event.text.len()
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_script_player_event_operands(
    player: *const ScriptPlayer,
    index: usize,
    output: *mut u32,
    capacity: usize,
) -> usize {
    let Some(event) = (unsafe { player.as_ref() }).and_then(|player| player.host_events.get(index))
    else {
        return 0;
    };
    if !output.is_null() && capacity >= event.operands.len() {
        unsafe {
            std::ptr::copy_nonoverlapping(event.operands.as_ptr(), output, event.operands.len());
        }
    }
    event.operands.len()
}
