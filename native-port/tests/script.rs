use std::fs;
use std::path::{Path, PathBuf};

use std::collections::{BTreeMap, BTreeSet};
use zenonia3_native_core::script::{
    timeline_from_bytes, ScriptBranchState, BranchAction, DialogueTable, NativeScriptEventInfo, RecordingHost,
    ScriptEventKind, ScriptHost, ScriptInstruction, ScriptInterpreter, ScriptPause, ScriptPlayer,
    ScriptProgram, ScriptReport, DIALOGUE_REFERENCE_BASE,
};

fn payload_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../build/evidence/guest-package/Payload/zenonia3.app")
}

fn script_dir() -> PathBuf {
    payload_dir().join("script")
}

#[test]
fn dialogue_indices_reject_literals_and_values_below_the_reference_base() {
    for (kind, raw, expected) in [
        (3, 0, None),
        (1, DIALOGUE_REFERENCE_BASE - 1, None),
        (3, DIALOGUE_REFERENCE_BASE, None),
        (1, DIALOGUE_REFERENCE_BASE, Some(0)),
        (1, DIALOGUE_REFERENCE_BASE + 42, Some(42)),
    ] {
        let words = [1, 29, 1, kind, raw];
        let bytes = words.into_iter().flat_map(u32::to_le_bytes).collect::<Vec<_>>();
        let program = ScriptProgram::parse_expanded(&bytes).unwrap();
        assert_eq!(program.instructions()[0].operand(0).unwrap().dialogue_index(), expected);
    }
}

fn script_paths() -> Vec<(String, PathBuf)> {
    ["map", "quest", "call", "com"]
        .into_iter()
        .flat_map(|category| {
            let mut paths = fs::read_dir(script_dir().join(category))
                .unwrap()
                .map(|entry| entry.unwrap().path())
                .filter(|path| path.extension().and_then(|value| value.to_str()) == Some("zt1"))
                .collect::<Vec<_>>();
            paths.sort();
            paths
                .into_iter()
                .map(move |path| (category.to_owned(), path))
        })
        .collect()
}

fn parse(path: &Path) -> ScriptProgram {
    ScriptProgram::parse_zt1(&fs::read(path).unwrap())
        .unwrap_or_else(|error| panic!("parse {}: {error}", path.display()))
}

#[test]
fn all_real_scripts_parse_and_have_no_unknown_opcodes() {
    let paths = script_paths();
    assert_eq!(
        paths
            .iter()
            .filter(|(category, _)| category == "map")
            .count(),
        63
    );
    assert_eq!(
        paths
            .iter()
            .filter(|(category, _)| category == "quest")
            .count(),
        272
    );
    assert_eq!(
        paths
            .iter()
            .filter(|(category, _)| category == "call")
            .count(),
        29
    );
    assert_eq!(
        paths
            .iter()
            .filter(|(category, _)| category == "com")
            .count(),
        13
    );
    assert_eq!(paths.len(), 377);

    let mut report = ScriptReport::default();
    for (_, path) in &paths {
        report.observe(&parse(path));
    }
    assert_eq!(report.file_count(), 377);
    assert_eq!(report.command_count(), 30_407);
    assert!(report.unknown_opcode_counts().is_empty());
    assert_eq!(report.opcode_counts().len(), 58);
}

#[test]
fn representative_map_quest_call_and_com_scripts_keep_the_command_shape() {
    let expected = [
        ("map", "010_002.zt1", 84),
        ("quest", "001_S.zt1", 179),
        ("call", "010.zt1", 245),
        ("com", "022.zt1", 16),
    ];
    for (category, name, count) in expected {
        let program = parse(&script_dir().join(category).join(name));
        assert_eq!(program.declared_count(), count, "{category}/{name}");
        assert_eq!(program.instructions().len(), count as usize);
        assert_eq!(program.instructions().last().unwrap().opcode(), 0);
    }

    let map = parse(&script_dir().join("map/010_002.zt1"));
    assert_eq!(map.instructions()[17].opcode(), 29);
    assert_eq!(
        map.instructions()[17].operand(0).unwrap().raw(),
        DIALOGUE_REFERENCE_BASE + 362
    );

    let quest = parse(&script_dir().join("quest/001_S.zt1"));
    assert_eq!(quest.instructions()[86].opcode(), 76);
    assert_eq!(
        quest.instructions()[86].operand(2).unwrap().raw(),
        DIALOGUE_REFERENCE_BASE + 91
    );
}

#[test]
fn output_dialogue_decoder_reads_raw_and_zt1_containers() {
    let raw = fs::read(script_dir().join("output_dlg.dlg")).unwrap();
    let compressed = fs::read(script_dir().join("output_dlg.zt1")).unwrap();
    let raw_table = DialogueTable::parse_dlg(&raw).unwrap();
    let compressed_table = DialogueTable::parse_zt1(&compressed).unwrap();
    assert_eq!(raw_table.count(), 3563);
    assert_eq!(compressed_table.count(), 3563);
    assert_eq!(
        raw_table.entry(84).unwrap(),
        b"Is this the place that father had mentioned?!NWhere's the tombstone?"
    );
    assert_eq!(
        compressed_table.display_text(84).unwrap(),
        "Is this the place that father had mentioned?\nWhere's the tombstone?"
    );
    assert_eq!(
        raw_table.display_text(362).unwrap(),
        "Where is the Chief?\nArgh! Why did the old man travel so far for a stroll?"
    );
}

#[test]
fn host_interpreter_emits_text_move_wait_fade_sound_and_skip_state_events() {
    let script = fs::read(script_dir().join("map/010_002.zt1")).unwrap();
    let dialogue = fs::read(script_dir().join("output_dlg.dlg")).unwrap();
    let events = timeline_from_bytes(&script, &dialogue).unwrap();
    assert!(events
        .iter()
        .any(|event| event.kind == ScriptEventKind::Text));
    assert!(events
        .iter()
        .any(|event| event.kind == ScriptEventKind::MoveActor));
    assert!(events
        .iter()
        .any(|event| event.kind == ScriptEventKind::Wait));
    assert!(events
        .iter()
        .any(|event| event.kind == ScriptEventKind::Fade));
    assert!(events
        .iter()
        .any(|event| event.kind == ScriptEventKind::PlaySound));
    assert!(events
        .iter()
        .any(|event| event.opcode == 10 && event.kind == ScriptEventKind::State));
    let text = events
        .iter()
        .find(|event| event.kind == ScriptEventKind::Text)
        .unwrap();
    assert_eq!(text.dialogue_index, Some(362));
    assert_eq!(
        text.text,
        b"Where is the Chief?!NArgh! Why did the old man travel so far for a stroll?"
    );
}

#[test]
fn synthetic_unseen_opcode_is_reported_without_breaking_the_decoder() {
    let mut bytes = Vec::new();
    bytes.extend_from_slice(&2u32.to_le_bytes());
    bytes.extend_from_slice(&99u32.to_le_bytes());
    bytes.extend_from_slice(&0u32.to_le_bytes());
    bytes.extend_from_slice(&0u32.to_le_bytes());
    bytes.extend_from_slice(&0u32.to_le_bytes());
    let program = ScriptProgram::parse_expanded(&bytes).unwrap();
    let mut report = ScriptReport::default();
    report.observe(&program);
    assert_eq!(report.unknown_opcode_counts().get(&99), Some(&1));
}

#[derive(Default)]
struct CoverageHost {
    opcodes: BTreeSet<u32>,
}

impl CoverageHost {
    fn observe(&mut self, instruction: &ScriptInstruction) {
        self.opcodes.insert(instruction.opcode());
    }
}

impl ScriptHost for CoverageHost {
    fn show_text(
        &mut self,
        instruction: &ScriptInstruction,
        _speaker: Option<u32>,
        _dialogue_index: usize,
        _text: &[u8],
    ) {
        self.observe(instruction);
    }

    fn move_actor(
        &mut self,
        instruction: &ScriptInstruction,
        _actor: Option<u32>,
        _x: i32,
        _y: i32,
        _action: Option<u32>,
    ) {
        self.observe(instruction);
    }

    fn wait(&mut self, instruction: &ScriptInstruction, _ticks: u32) {
        self.observe(instruction);
    }

    fn fade(
        &mut self,
        instruction: &ScriptInstruction,
        _red: u32,
        _green: u32,
        _blue: u32,
        _amount: u32,
    ) {
        self.observe(instruction);
    }

    fn play_sound(&mut self, instruction: &ScriptInstruction, _sound_id: u32) {
        self.observe(instruction);
    }

    fn branch(&mut self, instruction: &ScriptInstruction) -> BranchAction {
        self.observe(instruction);
        BranchAction::Continue
    }

    fn state(&mut self, instruction: &ScriptInstruction) {
        self.observe(instruction);
    }

    fn data(&mut self, instruction: &ScriptInstruction) {
        self.observe(instruction);
    }

    fn unknown(&mut self, instruction: &ScriptInstruction) {
        self.observe(instruction);
    }
}

#[test]
fn every_executed_opcode_reaches_the_host_without_silent_drops() {
    let dialogue_bytes = fs::read(script_dir().join("output_dlg.dlg")).unwrap();
    let mut covered = BTreeSet::new();
    let mut all_opcodes: BTreeMap<u32, usize> = BTreeMap::new();
    let mut after_end: BTreeMap<u32, usize> = BTreeMap::new();
    let mut completed = 0usize;
    let mut errored = 0usize;
    for (_, path) in script_paths() {
        let program = parse(&path);
        let mut executable = true;
        for instruction in program.instructions() {
            if instruction.opcode() == 0 {
                executable = false;
            }
            *all_opcodes.entry(instruction.opcode()).or_default() += 1;
            if !executable {
                *after_end.entry(instruction.opcode()).or_default() += 1;
            }
        }
        let dialogue = DialogueTable::parse_dlg(&dialogue_bytes).unwrap();
        let mut host = CoverageHost::default();
        let mut interpreter = ScriptInterpreter::new(&program, &dialogue);
        match interpreter.run(&mut host, program.instructions().len() * 4 + 8) {
            Ok(report) if report.completed => completed += 1,
            Ok(_) => {}
            Err(_) => errored += 1,
        }
        covered.extend(host.opcodes);
    }
    assert!(completed >= 300, "only {completed} scripts reached end");
    for &opcode in all_opcodes.keys() {
        if opcode == 0 || covered.contains(&opcode) {
            continue;
        }
        assert!(
            after_end.contains_key(&opcode),
            "opcode {opcode} executes on the happy path but never reaches the host"
        );
    }
    assert!(errored < 30, "{errored} scripts failed to execute");
}

#[test]
fn real_map_script_pauses_at_dialogue_and_wait_commands() {
    let script = fs::read(script_dir().join("map/010_002.zt1")).unwrap();
    let dialogue = fs::read(script_dir().join("output_dlg.dlg")).unwrap();
    let mut player = ScriptPlayer::from_bytes(&script, &dialogue).unwrap();
    let mut texts = Vec::new();
    let mut waits = Vec::new();
    loop {
        match player
            .next_pause(&mut RecordingHost::default(), 10_000)
            .unwrap()
        {
            ScriptPause::Text(event) => texts.push(event.dialogue_index.unwrap() as u32),
            ScriptPause::Wait(event) => waits.push(event.values[0]),
            ScriptPause::Movement(event) => assert_eq!(event.opcode, 32),
            ScriptPause::GroupMovement(event) => assert_eq!(event.opcode, 37),
            ScriptPause::MapTransition(event) => assert_eq!(event.opcode, 41),
            ScriptPause::End => break,
            ScriptPause::BranchStop => panic!("recording host never stops"),
            ScriptPause::TransitionWait(_) => panic!("recording host never waits for transitions"),
        }
    }
    let program = ScriptProgram::parse_zt1(&script).unwrap();
    let mut expected_texts = Vec::new();
    let mut expected_waits = Vec::new();
    for instruction in program.instructions() {
        match instruction.opcode() {
            0 => break,
            29 => {
                expected_texts.push(instruction.operand(0).unwrap().raw() - DIALOGUE_REFERENCE_BASE)
            }
            76 => {
                expected_texts.push(instruction.operand(2).unwrap().raw() - DIALOGUE_REFERENCE_BASE)
            }
            50 => {
                expected_waits.push(instruction.operand(0).unwrap().raw());
            }
            _ => {}
        }
    }
    assert!(!texts.is_empty());
    assert!(!waits.is_empty());
    assert_eq!(texts, expected_texts);
    assert_eq!(waits, expected_waits);
}

#[test]
fn unsupported_state_data_and_unknown_commands_are_preserved_explicitly() {
    let mut words: Vec<u32> = vec![6];
    fn push(words: &mut Vec<u32>, opcode: u32, raws: &[u32]) {
        words.push(opcode);
        words.push(raws.len() as u32);
        for raw in raws {
            words.push(1);
            words.push(*raw);
        }
    }
    push(&mut words, 27, &[3]);
    push(&mut words, 18, &[1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11]);
    push(&mut words, 38, &[7, 9]);
    push(&mut words, 54, &[1, 2, 3, 4, 5, 6, 7]);
    push(&mut words, 99, &[]);
    words.push(0);
    words.push(0);
    let bytes: Vec<u8> = words.iter().flat_map(|word| word.to_le_bytes()).collect();
    let program = ScriptProgram::parse_expanded(&bytes).unwrap();
    let dialogue = DialogueTable::parse_dlg(&[0, 0, 0, 0]).unwrap();
    let mut player = ScriptPlayer::new(program, dialogue);
    let mut host = RecordingHost::default();
    player.run(&mut host, 64).unwrap();
    let events = host.events().to_vec();
    assert_eq!(events.len(), 5);
    assert_eq!(events[0].kind, ScriptEventKind::State);
    assert_eq!(events[0].opcode, 27);
    assert_eq!(events[1].kind, ScriptEventKind::Data);
    assert_eq!(events[1].opcode, 18);
    assert_eq!(events[1].operands, vec![1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11]);
    assert_eq!(events[2].kind, ScriptEventKind::State);
    assert_eq!(events[2].opcode, 38);
    assert_eq!(events[2].operands, vec![7, 9]);
    assert_eq!(events[3].kind, ScriptEventKind::Data);
    assert_eq!(events[3].opcode, 54);
    assert_eq!(events[3].operands.len(), 7);
    assert_eq!(events[4].kind, ScriptEventKind::Unknown);
    assert_eq!(events[4].opcode, 99);
    assert!(events
        .windows(2)
        .all(|pair| pair[0].word_offset < pair[1].word_offset));
    assert!(events
        .iter()
        .all(|event| event.kind != ScriptEventKind::MoveActor));
}

#[test]
fn c_player_api_streams_real_script_pauses_until_end() {
    let script = fs::read(script_dir().join("map/010_002.zt1")).unwrap();
    let dialogue = fs::read(script_dir().join("output_dlg.dlg")).unwrap();
    unsafe {
        let player = zenonia3_native_core::script::z3_native_script_player_create(
            script.as_ptr(),
            script.len(),
            dialogue.as_ptr(),
            dialogue.len(),
        );
        assert!(!player.is_null());
        let mut texts = 0usize;
        let mut waits = 0usize;
        loop {
            let mut info = NativeScriptEventInfo::default();
            match zenonia3_native_core::script::z3_native_script_player_advance(player, &mut info) {
                1 => {
                    texts += 1;
                    assert!(info.text_length > 0);
                    if texts == 1 {
                        assert_eq!(info.dialogue_index, 362);
                        let mut buffer = vec![0u8; info.text_length as usize];
                        let copied =
                            zenonia3_native_core::script::z3_native_script_player_text_copy(
                                player,
                                buffer.as_mut_ptr(),
                                buffer.len(),
                            );
                        assert_eq!(copied, buffer.len());
                        assert_eq!(
                            buffer,
                            b"Where is the Chief?!NArgh! Why did the old man travel so far for a stroll?"
                        );
                    }
                }
                2 => waits += 1,
                5 => assert_eq!(info.kind, 2),
                6 => assert_eq!(info.kind, 7),
                3 => break,
                other => panic!("unexpected pause kind {other}"),
            }
        }
        assert!(texts > 0);
        assert!(waits > 0);
        assert!(zenonia3_native_core::script::z3_native_script_player_program_counter(player) > 0);
        zenonia3_native_core::script::z3_native_script_player_destroy(player);
    }
}

#[test]
fn c_player_preserves_host_commands_between_pauses() {
    use zenonia3_native_core::script::*;
    let script = fs::read(script_dir().join("map/001_001.zt1")).unwrap();
    let dialogue = fs::read(script_dir().join("output_dlg.dlg")).unwrap();
    let expected = timeline_from_bytes(&script, &dialogue).unwrap();
    unsafe {
        let player = z3_native_script_player_create(
            script.as_ptr(),
            script.len(),
            dialogue.as_ptr(),
            dialogue.len(),
        );
        assert!(!player.is_null());
        let mut index = 0;
        loop {
            let mut pause = NativeScriptEventInfo::default();
            let kind = z3_native_script_player_advance(player, &mut pause);
            assert_ne!(kind, 0);
            for local in 0..z3_native_script_player_event_count(player) {
                let mut event = NativeScriptEventInfo::default();
                let mut opcode = 0;
                assert!(z3_native_script_player_event(
                    player,
                    local,
                    &mut event,
                    &mut opcode
                ));
                let wanted = &expected[index];
                assert_eq!(opcode, wanted.opcode);
                assert_eq!(event.kind, wanted.kind as u32);
                let count =
                    z3_native_script_player_event_operands(player, local, std::ptr::null_mut(), 0);
                let mut operands = vec![0; count];
                assert_eq!(
                    z3_native_script_player_event_operands(
                        player,
                        local,
                        operands.as_mut_ptr(),
                        count
                    ),
                    count
                );
                assert_eq!(operands, wanted.operands);
                index += 1;
            }
            if kind == 3 {
                break;
            }
        }
        assert_eq!(index, 8);
        assert!(!z3_native_script_player_event(
            player,
            usize::MAX,
            &mut NativeScriptEventInfo::default(),
            &mut 0
        ));
        z3_native_script_player_destroy(player);
    }
}

#[test]
fn original_label_lookup_uses_first_matching_marker_successor() {
    let words: [u32; 19] = [6, 9, 1, 3, 7, 6, 0, 9, 1, 3, 7, 0, 0, 9, 1, 3, 8, 0, 0];
    let bytes = words.into_iter().flat_map(u32::to_le_bytes).collect::<Vec<_>>();
    let program = ScriptProgram::parse_expanded(&bytes).unwrap();
    assert_eq!(program.label_successor(7), Some(1));
    assert_eq!(program.label_successor(8), Some(5));
    assert_eq!(program.label_successor(99), None);
}

#[test]
fn first_map_label_one_enters_actor_setup_after_early_end() {
    let program = parse(&script_dir().join("map/001_001.zt1"));
    let target = program.label_successor(1).unwrap();
    assert_eq!(target, 10);
    assert_eq!(program.instructions()[target].opcode(), 27);
    assert!(program.instructions()[..target].iter().any(|instruction| instruction.opcode() == 0));
}

#[test]
fn label_branch_reaches_first_map_actor_setup() {
    struct LabelHost {
        selected: Vec<u32>,
        flag: u32,
        recording: RecordingHost,
    }
    impl ScriptHost for LabelHost {
        fn show_text(&mut self, _: &ScriptInstruction, _: Option<u32>, _: usize, _: &[u8]) {}
        fn move_actor(&mut self, instruction: &ScriptInstruction, actor: Option<u32>, x: i32, y: i32, direction: Option<u32>) {
            self.recording.move_actor(instruction, actor, x, y, direction);
        }
        fn actor_state(&mut self, instruction: &ScriptInstruction, actor: Option<u32>) {
            self.state(instruction);
            self.recording.actor_state(instruction, actor);
        }
        fn wait(&mut self, _: &ScriptInstruction, _: u32) {}
        fn fade(&mut self, _: &ScriptInstruction, _: u32, _: u32, _: u32, _: u32) {}
        fn play_sound(&mut self, _: &ScriptInstruction, _: u32) {}

        fn branch(&mut self, instruction: &ScriptInstruction) -> BranchAction {
            if instruction.opcode() == 11 {
                BranchAction::JumpLabel(instruction.operand(0).unwrap().raw())
            } else if instruction.opcode() == 2 {
                BranchAction::Condition(self.flag == instruction.operand(1).unwrap().raw())
            } else {
                BranchAction::Continue
            }
        }
        fn state(&mut self, instruction: &ScriptInstruction) {
            if instruction.opcode() == 27 {
                self.selected.push(instruction.operand(0).unwrap().raw());
            }
        }
    }
    let words = [7u32, 2, 2, 3, 2, 3, 1, 50, 1, 3, 5, 27, 1, 3, 1, 5, 0, 27, 1, 3, 2, 6, 0, 0, 0];
    let bytes = words.into_iter().flat_map(u32::to_le_bytes).collect::<Vec<_>>();
    let program = ScriptProgram::parse_expanded(&bytes).unwrap();
    let dialogue = DialogueTable::parse_any(&fs::read(script_dir().join("output_dlg.dlg")).unwrap()).unwrap();
    let mut player = ScriptPlayer::new(program, dialogue);
    let mut host = LabelHost { selected: Vec::new(), flag: 1, recording: RecordingHost::default() };
    assert!(matches!(player.next_pause(&mut host, 100).unwrap(), ScriptPause::Wait(_)));
    host.flag = 0;
    assert!(matches!(player.next_pause(&mut host, 100).unwrap(), ScriptPause::End));
    assert_eq!(host.selected, vec![1]);
    let program = ScriptProgram::parse_expanded(&bytes).unwrap();
    let dialogue = DialogueTable::parse_any(&fs::read(script_dir().join("output_dlg.dlg")).unwrap()).unwrap();
    let mut player = ScriptPlayer::new(program, dialogue);
    let mut host = LabelHost { selected: Vec::new(), flag: 0, recording: RecordingHost::default() };
    assert!(matches!(player.next_pause(&mut host, 100).unwrap(), ScriptPause::End));
    assert_eq!(host.selected, vec![2]);
    assert!(matches!(player.next_pause(&mut host, 100).unwrap(), ScriptPause::End));
    assert_eq!(host.selected, vec![2]);
    let words = [7u32, 2, 2, 3, 2, 3, 1, 50, 1, 3, 5, 27, 1, 3, 1, 50, 1, 3, 7, 27, 1, 3, 2, 6, 0, 0, 0];
    let bytes = words.into_iter().flat_map(u32::to_le_bytes).collect::<Vec<_>>();
    let program = ScriptProgram::parse_expanded(&bytes).unwrap();
    let dialogue = DialogueTable::parse_any(&fs::read(script_dir().join("output_dlg.dlg")).unwrap()).unwrap();
    let mut player = ScriptPlayer::new(program, dialogue);
    let mut host = LabelHost { selected: Vec::new(), flag: 1, recording: RecordingHost::default() };
    assert!(matches!(player.next_pause(&mut host, 100).unwrap(), ScriptPause::Wait(_)));
    assert!(host.selected.is_empty());
    host.flag = 0;
    assert!(matches!(player.next_pause(&mut host, 100).unwrap(), ScriptPause::Wait(_)));
    assert_eq!(host.selected, vec![1]);
    assert!(matches!(player.next_pause(&mut host, 100).unwrap(), ScriptPause::End));
    assert_eq!(host.selected, vec![1, 2]);
    for flag in [0, 1, 2, 3] {
        let program = parse(&script_dir().join("map/001_001.zt1"));
        let dialogue = DialogueTable::parse_any(&fs::read(script_dir().join("output_dlg.dlg")).unwrap()).unwrap();
        let mut player = ScriptPlayer::new(program, dialogue);
        let mut host = LabelHost { selected: Vec::new(), flag, recording: RecordingHost::default() };
        assert!(player.run(&mut host, 1000).unwrap().completed);
        assert_eq!(host.selected, if flag == 1 || flag == 2 { vec![1] } else { vec![] });
    }
    let program = parse(&script_dir().join("map/001_001.zt1"));
    let dialogue = DialogueTable::parse_any(&fs::read(script_dir().join("output_dlg.dlg")).unwrap()).unwrap();
    let mut player = ScriptPlayer::new(program, dialogue);
    let mut host = LabelHost { selected: Vec::new(), flag: 1, recording: RecordingHost::default() };
    assert!(player.run(&mut host, 1000).unwrap().completed);
    assert_eq!(host.selected, vec![1]);
    let mut engine = zenonia3_native_core::engine::NativeEngine::new();
    engine.load_map(&fs::read(payload_dir().join("map/001.zt1")).unwrap(), 1).unwrap();
    let count = host.recording.events().iter().filter(|event| engine.apply_npc_script_event(event)).count();
    assert_eq!(count, 2);
    let mut snapshot = zenonia3_native_core::NativeNpcSnapshot::default();
    assert!(unsafe { zenonia3_native_core::z3_native_engine_npc_snapshot(&engine, 1, &mut snapshot) });
    assert_eq!((snapshot.sprite_id, snapshot.visible, snapshot.x, snapshot.y), (101, 1, 552.0, 280.0));
    assert!(!engine.npc(2).unwrap().visible);
    for words in [vec![1u32, 11, 1, 3, 99], vec![2, 11, 1, 3, 7, 9, 1, 3, 7]] {
        let bytes = words.into_iter().flat_map(u32::to_le_bytes).collect::<Vec<_>>();
        let program = ScriptProgram::parse_expanded(&bytes).unwrap();
        let dialogue = DialogueTable::parse_any(&fs::read(script_dir().join("output_dlg.dlg")).unwrap()).unwrap();
        let mut player = ScriptPlayer::new(program, dialogue);
        assert!(player.run(&mut host, 10).unwrap().completed);
        assert!(matches!(player.next_pause(&mut host, 10).unwrap(), ScriptPause::End));
    }
}

#[test]
fn c_player_end_clears_previous_dialogue_metadata() {
    use zenonia3_native_core::script::*;
    let script = fs::read(script_dir().join("map/001_001.zt1")).unwrap();
    let dialogue = fs::read(script_dir().join("output_dlg.dlg")).unwrap();
    unsafe {
        let player = z3_native_script_player_create(script.as_ptr(), script.len(), dialogue.as_ptr(), dialogue.len());
        assert!(!player.is_null());
        let mut info = NativeScriptEventInfo { kind: 1, text_length: 99, dialogue_index: 362, ..Default::default() };
        assert_eq!(z3_native_script_player_advance(player, &mut info), 3);
        assert_eq!((info.kind, info.text_length, info.dialogue_index), (0, 0, 0));
        info.text_length = 99;
        assert_eq!(z3_native_script_player_advance(std::ptr::null_mut(), &mut info), 0);
        assert_eq!(info.text_length, 0);
        z3_native_script_player_destroy(player);
    }
}

#[test]
fn visibility_events_keep_selected_actor_across_pauses() {
    let words: [u32; 21] = [5, 27, 1, 3, 2, 50, 1, 3, 1, 36, 1, 2, 1, 27, 1, 3, 0, 36, 1, 2, 0];
    let bytes = words.into_iter().flat_map(u32::to_le_bytes).collect::<Vec<_>>();
    let program = ScriptProgram::parse_expanded(&bytes).unwrap();
    let dialogue = DialogueTable::parse_any(&fs::read(script_dir().join("output_dlg.dlg")).unwrap()).unwrap();
    let mut player = ScriptPlayer::new(program, dialogue);
    assert!(matches!(player.next_pause(&mut RecordingHost::default(), 100).unwrap(), ScriptPause::Wait(_)));
    let mut host = RecordingHost::default();
    assert!(matches!(player.next_pause(&mut host, 100).unwrap(), ScriptPause::End));
    let actors: Vec<_> = host.events().iter().filter(|event| event.opcode == 36).map(|event| (event.actor, event.operands.clone())).collect();
    assert_eq!(actors, vec![(Some(2), vec![1]), (Some(0), vec![0])]);
}

#[test]
fn npc_bridge_consumes_applied_commands_once_and_retains_other_events() {
    use std::io::Write;
    use zenonia3_native_core::*;
    let words = [4u32, 27, 1, 3, 1, 36, 1, 2, 1, 50, 1, 3, 5, 0, 0];
    let expanded = words.into_iter().flat_map(u32::to_le_bytes).collect::<Vec<_>>();
    let mut encoder = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
    encoder.write_all(&expanded).unwrap();
    let compressed = encoder.finish().unwrap();
    let mut script = ((compressed.len() + 8) as u32).to_le_bytes().to_vec();
    script.extend_from_slice(&(expanded.len() as u32).to_le_bytes());
    script.extend(compressed);
    let dialogue = fs::read(script_dir().join("output_dlg.dlg")).unwrap();
    let mut engine = engine::NativeEngine::new();
    engine.load_map(&fs::read(payload_dir().join("map/001.zt1")).unwrap(), 1).unwrap();
    unsafe {
        let player = script::z3_native_script_player_create(script.as_ptr(), script.len(), dialogue.as_ptr(), dialogue.len());
        assert!(!player.is_null());
        let mut pause = NativeScriptEventInfo::default();
        assert_eq!(script::z3_native_script_player_advance(player, &mut pause), 2);
        assert_eq!(script::z3_native_script_player_event_count(player), 3);
        assert_eq!(z3_native_engine_apply_npc_script_events(std::ptr::null_mut(), player), 0);
        assert_eq!(script::z3_native_script_player_event_count(player), 3);
        assert_eq!(z3_native_engine_apply_npc_script_events(&mut engine, player), 1);
        assert!(engine.npc(1).unwrap().visible);
        assert_eq!(z3_native_engine_apply_npc_script_events(&mut engine, player), 0);
        assert_eq!(script::z3_native_script_player_event_count(player), 2);
        let mut info = NativeScriptEventInfo::default();
        let mut opcode = 0;
        assert!(script::z3_native_script_player_event(player, 1, &mut info, &mut opcode));
        assert_eq!((opcode, info.value0), (50, 5));
        script::z3_native_script_player_destroy(player);
    }
}

#[test]
fn quest_branch_adapter_preserves_unknown_flags_and_signed_operands() {
    use zenonia3_native_core::script::ScriptBranchState;
    let mut state = ScriptBranchState::default();
    state.update_quests(&zenonia3_native_core::quests::QuestProgression::default());
    for (opcode, index, expected, outcome) in [
        (2, 2, u32::MAX, BranchAction::Condition(true)),
        (2, 2, 1, BranchAction::Condition(false)),
        (2, 147, u32::MAX, BranchAction::Condition(true)),
        (2, 0, 0, BranchAction::Stop),
        (2, 140, 0, BranchAction::Stop),
        (2, u32::MAX, 0, BranchAction::Stop),
        (3, 2, u32::MAX, BranchAction::Condition(false)),
        (4, 2, 1, BranchAction::Condition(true)),
        (4, 2, 0, BranchAction::Condition(true)),
        (4, 2, u32::MAX, BranchAction::Condition(false)),
        (3, 2, 0, BranchAction::Condition(false)),
    ] {
        let words = [1, opcode, 2, 3, index, 3, expected];
        let bytes = words.into_iter().flat_map(u32::to_le_bytes).collect::<Vec<_>>();
        let program = ScriptProgram::parse_expanded(&bytes).unwrap();
        assert_eq!(state.evaluate(&program.instructions()[0]), outcome);
    }
}

#[test]
fn quest_aware_recording_host_keeps_inactive_first_map_actor_hidden() {
    use zenonia3_native_core::script::ScriptBranchState;
    let program = parse(&script_dir().join("map/001_001.zt1"));
    let dialogue = DialogueTable::parse_any(&fs::read(script_dir().join("output_dlg.dlg")).unwrap()).unwrap();
    let mut state = ScriptBranchState::default();
    state.update_quests(&zenonia3_native_core::quests::QuestProgression::default());
    let mut host = RecordingHost::with_branch_state(state);
    let mut player = ScriptPlayer::new(program, dialogue);
    assert!(player.run(&mut host, 100).unwrap().completed);
    assert!(!host.events().iter().any(|event| matches!(event.opcode, 27 | 31 | 36)));
}

#[test]
fn quest_aware_player_preserves_pause_events_for_engine_consumption() {
    let words = [5u32, 2, 2, 3, 2, 3, u32::MAX, 27, 1, 3, 1, 36, 1, 2, 1, 6, 0, 0, 0];
    let bytes = words.into_iter().flat_map(u32::to_le_bytes).collect::<Vec<_>>();
    let program = ScriptProgram::parse_expanded(&bytes).unwrap();
    let dialogue = DialogueTable::parse_any(&fs::read(script_dir().join("output_dlg.dlg")).unwrap()).unwrap();
    let mut player = ScriptPlayer::new(program, dialogue);
    let quests = zenonia3_native_core::quests::QuestProgression::default();
    assert!(matches!(player.advance_with_quests(&quests, 100).unwrap(), ScriptPause::End));
    let mut engine = zenonia3_native_core::engine::NativeEngine::new();
    engine.load_map(&fs::read(payload_dir().join("map/001.zt1")).unwrap(), 1).unwrap();
    assert!(!engine.npc(1).unwrap().visible);
    assert_eq!(player.consume_host_events(|event| engine.apply_npc_script_event(event)), 1);
    assert!(engine.npc(1).unwrap().visible);
    assert_eq!(player.consume_host_events(|event| engine.apply_npc_script_event(event)), 0);
}

#[test]
fn script_context_flags_preserve_signed_values_and_survive_quest_refresh() {
    use zenonia3_native_core::script::ScriptBranchState;
    let mut state = ScriptBranchState::from_flags([0; 145]);
    assert!(state.set_flag(0, -1));
    assert!(state.set_flag(142, 2));
    assert!(state.set_flag(143, 3));
    assert!(state.set_flag(144, 4));
    assert!(!state.set_flag(145, 1));
    assert!(!state.set_flag(usize::MAX, 1));
    state.update_quests(&zenonia3_native_core::quests::QuestProgression::default());
    for (index, expected) in [(0, u32::MAX), (140, 0), (141, 0), (142, 2), (143, 3), (144, 4)] {
        let words = [1, 2, 2, 3, index, 3, expected];
        let bytes = words.into_iter().flat_map(u32::to_le_bytes).collect::<Vec<_>>();
        let program = ScriptProgram::parse_expanded(&bytes).unwrap();
        assert_eq!(state.evaluate(&program.instructions()[0]), BranchAction::Condition(true));
    }
}

#[test]
fn unknown_context_branch_can_resume_when_its_flag_becomes_available() {
    use zenonia3_native_core::script::ScriptBranchState;
    let words = [4u32, 2, 2, 3, 142, 3, 2, 27, 1, 3, 1, 6, 0, 0, 0];
    let bytes = words.into_iter().flat_map(u32::to_le_bytes).collect::<Vec<_>>();
    let program = ScriptProgram::parse_expanded(&bytes).unwrap();
    let dialogue = DialogueTable::parse_any(&fs::read(script_dir().join("output_dlg.dlg")).unwrap()).unwrap();
    let mut player = ScriptPlayer::new(program, dialogue);
    assert!(matches!(player.advance_with_state(ScriptBranchState::default(), 100).unwrap(), ScriptPause::BranchStop));
    assert_eq!(player.program_counter(), 0);
    let mut state = ScriptBranchState::default();
    assert!(state.set_flag(142, 2));
    assert!(matches!(player.advance_with_state(state, 100).unwrap(), ScriptPause::End));
    let mut actors = Vec::new();
    player.consume_host_events(|event| {
        if event.opcode == 27 { actors.push(event.actor); }
        true
    });
    assert_eq!(actors, vec![Some(1)]);
}

#[test]
fn c_player_uses_supplied_flags_for_first_map_gate() {
    use zenonia3_native_core::script::*;
    let script = fs::read(script_dir().join("map/001_001.zt1")).unwrap();
    let dialogue = fs::read(script_dir().join("output_dlg.dlg")).unwrap();
    for flag in [0, 1, 2, 3] {
        let mut flags = [0i8; 145];
        flags[2] = flag;
        unsafe {
            let player = z3_native_script_player_create(script.as_ptr(), script.len(), dialogue.as_ptr(), dialogue.len());
            assert!(!player.is_null());
            let mut info = NativeScriptEventInfo::default();
            assert_eq!(z3_native_script_player_advance_with_flags(player, flags.as_ptr(), 144, &mut info), 0);
            assert_eq!(z3_native_script_player_program_counter(player), 0);
            assert_eq!(z3_native_script_player_advance_with_flags(player, std::ptr::null(), 0, &mut info), 4);
            let stopped = z3_native_script_player_program_counter(player);
            let program = ScriptProgram::parse_zt1(&script).unwrap();
            assert!((2..=4).contains(&program.instructions()[stopped as usize].opcode()));
            assert_eq!(z3_native_script_player_advance_with_flags(player, std::ptr::null(), 0, &mut info), 4);
            assert_eq!(z3_native_script_player_program_counter(player), stopped);
            assert_eq!(z3_native_script_player_advance_with_flags(player, flags.as_ptr(), flags.len(), &mut info), 3);
            let mut selected = false;
            for index in 0..z3_native_script_player_event_count(player) {
                let mut opcode = 0;
                assert!(z3_native_script_player_event(player, index, &mut info, &mut opcode));
                selected |= opcode == 27;
            }
            assert_eq!(selected, flag == 1 || flag == 2);
            z3_native_script_player_destroy(player);
        }
    }
}

#[test]
fn quest_player_retains_unconsumed_commands_across_advances() {
    use zenonia3_native_core::script::ScriptBranchState;
    let words = [6u32, 27, 1, 3, 1, 36, 1, 2, 1, 50, 1, 3, 1, 27, 1, 3, 2, 36, 1, 2, 1, 0, 0];
    let bytes = words.into_iter().flat_map(u32::to_le_bytes).collect::<Vec<_>>();
    let program = ScriptProgram::parse_expanded(&bytes).unwrap();
    let dialogue = DialogueTable::parse_any(&fs::read(script_dir().join("output_dlg.dlg")).unwrap()).unwrap();
    let mut player = ScriptPlayer::new(program, dialogue);
    assert!(matches!(player.advance_with_state(ScriptBranchState::default(), 100).unwrap(), ScriptPause::Wait(_)));
    assert!(matches!(player.advance_with_state(ScriptBranchState::default(), 100).unwrap(), ScriptPause::End));
    let mut actors = Vec::new();
    assert_eq!(player.consume_host_events(|event| {
        if event.opcode == 36 { actors.push(event.actor); true } else { false }
    }), 2);
    assert_eq!(actors, vec![Some(1), Some(2)]);
    assert_eq!(player.consume_host_events(|event| event.opcode == 36), 0);
    assert_eq!(player.consume_host_events(|_| true), 3);
}

#[test]
fn c_event_acknowledgement_removes_only_handled_prefix() {
    use zenonia3_native_core::script::*;
    let script = fs::read(script_dir().join("map/001_001.zt1")).unwrap();
    let dialogue = fs::read(script_dir().join("output_dlg.dlg")).unwrap();
    unsafe {
        assert_eq!(z3_native_script_player_consume_events(std::ptr::null_mut(), 1), 0);
        let player = z3_native_script_player_create(script.as_ptr(), script.len(), dialogue.as_ptr(), dialogue.len());
        let mut flags = [0i8; 145];
        flags[2] = 1;
        assert_eq!(z3_native_script_player_advance_with_flags(player, flags.as_ptr(), flags.len(), std::ptr::null_mut()), 3);
        let count = z3_native_script_player_event_count(player);
        assert!(count > 2);
        let mut expected = NativeScriptEventInfo::default();
        let mut expected_opcode = 0;
        assert!(z3_native_script_player_event(player, 2, &mut expected, &mut expected_opcode));
        assert_eq!(z3_native_script_player_consume_events(player, 0), 0);
        assert_eq!(z3_native_script_player_consume_events(player, 2), 2);
        assert_eq!(z3_native_script_player_event_count(player), count - 2);
        let mut actual = NativeScriptEventInfo::default();
        let mut opcode = 0;
        assert!(z3_native_script_player_event(player, 0, &mut actual, &mut opcode));
        assert_eq!((opcode, actual.actor), (expected_opcode, expected.actor));
        assert_eq!(z3_native_script_player_consume_events(player, usize::MAX), count - 2);
        assert_eq!(z3_native_script_player_event_count(player), 0);
        z3_native_script_player_destroy(player);
    }
}

#[test]
fn named_dialogue_preserves_retail_name_body_and_continues() {
    let dialogue = DialogueTable::parse_any(&fs::read(script_dir().join("output_dlg.dlg")).unwrap()).unwrap();
    let name = DIALOGUE_REFERENCE_BASE + 1;
    let body = DIALOGUE_REFERENCE_BASE + 2446;
    let expected_name = dialogue.entry((name - DIALOGUE_REFERENCE_BASE) as usize).unwrap().to_vec();
    let expected_body = dialogue.entry((body - DIALOGUE_REFERENCE_BASE) as usize).unwrap().to_vec();
    assert!(!expected_name.is_empty());
    let words = [4u32, 27, 1, 3, 123, 51, 2, 1, name, 1, body, 29, 1, 1, DIALOGUE_REFERENCE_BASE + 362, 0, 0];
    let bytes = words.into_iter().flat_map(u32::to_le_bytes).collect::<Vec<_>>();
    let mut player = ScriptPlayer::new(ScriptProgram::parse_expanded(&bytes).unwrap(), dialogue.clone());
    let mut host = RecordingHost::default();
    let ScriptPause::Text(event) = player.next_pause(&mut host, 100).unwrap() else { panic!("named text must pause") };
    assert_eq!(event.actor, None);
    assert_eq!(event.text, expected_body);
    assert_eq!(event.speaker_name(&dialogue), Some(expected_name.as_slice()));
    assert_eq!(player.speaker_name(), Some(expected_name.as_slice()));
    let name_length = unsafe {
        zenonia3_native_core::script::z3_native_script_player_name_copy(&player, std::ptr::null_mut(), 0)
    };
    assert_eq!(name_length, expected_name.len());
    let mut truncated = [0xa5; 3];
    assert_eq!(unsafe {
        zenonia3_native_core::script::z3_native_script_player_name_copy(&player, truncated.as_mut_ptr(), 1)
    }, name_length);
    assert_eq!(truncated, [expected_name[0], 0xa5, 0xa5]);
    assert_eq!(host.events().last(), Some(&event));
    let ScriptPause::Text(next) = player.next_pause(&mut host, 100).unwrap() else { panic!("actor text must follow") };
    assert_eq!(next.actor, Some(123));
    assert_eq!(next.dialogue_index, Some(362));
    assert_eq!(player.speaker_name(), None);
    assert_eq!(unsafe {
        zenonia3_native_core::script::z3_native_script_player_name_copy(&player, truncated.as_mut_ptr(), truncated.len())
    }, 0);
    assert_eq!(truncated, [expected_name[0], 0xa5, 0xa5]);
    assert_eq!(player.next_pause(&mut host, 100).unwrap(), ScriptPause::End);
}

#[test]
fn named_dialogue_negative_operands_are_empty_and_legacy_hosts_still_receive_text() {
    let dialogue = DialogueTable::parse_any(&fs::read(script_dir().join("output_dlg.dlg")).unwrap()).unwrap();
    for (name, body) in [(u32::MAX, DIALOGUE_REFERENCE_BASE + 2446), (DIALOGUE_REFERENCE_BASE + 5, 0x80000000), (0xfffffffe, u32::MAX)] {
        let words = [2u32, 51, 2, 1, name, 1, body, 0, 0];
        let bytes = words.into_iter().flat_map(u32::to_le_bytes).collect::<Vec<_>>();
        let program = ScriptProgram::parse_expanded(&bytes).unwrap();
        let mut player = ScriptPlayer::new(program.clone(), dialogue.clone());
        let mut host = RecordingHost::default();
        let ScriptPause::Text(event) = player.next_pause(&mut host, 100).unwrap() else { panic!("fallback text must pause") };
        let expected_name = if (name as i32) < 0 { &[][..] } else { dialogue.entry((name - DIALOGUE_REFERENCE_BASE) as usize).unwrap() };
        assert_eq!(event.speaker_name(&dialogue), Some(expected_name));
        assert_eq!(player.speaker_name(), Some(expected_name));
        assert_eq!(event.actor, None);
        if (body as i32) < 0 {
            assert_eq!(event.dialogue_index, None);
            assert!(event.text.is_empty());
        } else {
            assert_eq!(event.dialogue_index, Some(2446));
            assert_eq!(event.text, dialogue.entry(2446).unwrap());
        }
        assert_eq!(host.events(), &[event]);
        assert_eq!(player.next_pause(&mut host, 100).unwrap(), ScriptPause::End);
        assert_eq!(player.speaker_name(), None);
        let mut legacy = CoverageHost::default();
        let mut legacy_player = ScriptPlayer::new(program, dialogue.clone());
        assert!(matches!(legacy_player.next_pause(&mut legacy, 100).unwrap(), ScriptPause::Text(_)));
        assert!(legacy.opcodes.contains(&51));
    }
    assert_eq!(std::mem::size_of::<NativeScriptEventInfo>(), 32);
    assert_eq!(std::mem::align_of::<NativeScriptEventInfo>(), 4);
}

#[test]
fn conditional_named_dialogue_yields_then_resumes_without_repeating() {
    use zenonia3_native_core::script::ScriptBranchState;
    let words = [5u32, 2, 2, 3, 2, 3, 1, 51, 2, 1, u32::MAX, 1, DIALOGUE_REFERENCE_BASE + 2446, 50, 1, 3, 7, 6, 0, 0, 0];
    let bytes = words.into_iter().flat_map(u32::to_le_bytes).collect::<Vec<_>>();
    let dialogue = DialogueTable::parse_any(&fs::read(script_dir().join("output_dlg.dlg")).unwrap()).unwrap();
    for active in [false, true] {
        let state = || {
            let mut state = ScriptBranchState::default();
            state.set_flag(2, if active { 1 } else { 0 });
            state
        };
        let mut player = ScriptPlayer::new(ScriptProgram::parse_expanded(&bytes).unwrap(), dialogue.clone());
        if active {
            assert!(matches!(player.advance_with_state(state(), 100).unwrap(), ScriptPause::Text(_)));
            assert!(matches!(player.advance_with_state(state(), 100).unwrap(), ScriptPause::Wait(_)));
        }
        assert_eq!(player.advance_with_state(state(), 100).unwrap(), ScriptPause::End);
        let mut named_count = 0;
        player.consume_host_events(|event| {
            if event.opcode == 51 {
                named_count += 1;
                assert_eq!(event.kind, ScriptEventKind::Text);
                assert_eq!(event.speaker_name(&dialogue), Some(&[][..]));
            }
            true
        });
        assert_eq!(named_count, usize::from(active));
    }
}

#[test]
fn world_text_retains_retail_operands_without_blocking_or_selecting_an_actor() {
    use zenonia3_native_core::script::ScriptBranchState;
    let dialogue = DialogueTable::parse_any(&fs::read(script_dir().join("output_dlg.dlg")).unwrap()).unwrap();
    let retail = ScriptProgram::parse_zt1(&fs::read(script_dir().join("call/011.zt1")).unwrap()).unwrap();
    let instruction = retail.instructions().iter().find(|instruction| instruction.opcode() == 76).unwrap();
    let operands = (0..5).map(|index| instruction.operand(index).unwrap().raw()).collect::<Vec<_>>();
    assert_eq!(operands, [44, 11, DIALOGUE_REFERENCE_BASE + 34, 30, 1]);
    let words = [6u32, 27, 1, 3, 123, 2, 2, 3, 2, 3, 1,
        76, 5, 3, operands[0], 3, operands[1], 1, operands[2], 3, operands[3], 3, operands[4],
        6, 0, 29, 1, 1, DIALOGUE_REFERENCE_BASE + 362, 0, 0];
    let bytes = words.into_iter().flat_map(u32::to_le_bytes).collect::<Vec<_>>();
    for active in [false, true] {
        let state = || {
            let mut state = ScriptBranchState::default();
            state.set_flag(2, i8::from(active));
            state
        };
        let mut player = ScriptPlayer::new(ScriptProgram::parse_expanded(&bytes).unwrap(), dialogue.clone());
        let ScriptPause::Text(pause) = player.advance_with_state(state(), 100).unwrap() else { panic!("must reach subsequent dialogue") };
        assert_eq!(pause.opcode, 29);
        assert_eq!(pause.actor, Some(123));
        assert_eq!(pause.dialogue_index, Some(362));
        assert_eq!(player.advance_with_state(state(), 100).unwrap(), ScriptPause::End);
        let mut world_count = 0;
        player.consume_host_events(|event| {
            if event.opcode == 76 {
                world_count += 1;
                assert_eq!(event.kind, ScriptEventKind::Data);
                assert_eq!(event.actor, None);
                assert_eq!(event.values, [44, 11, 30, 1]);
                assert_eq!(event.operands, operands);
                assert_eq!(event.dialogue_index, Some(34));
                assert_eq!(event.text, dialogue.entry(34).unwrap());
                assert_eq!(event.speaker_name(&dialogue), None);
            }
            true
        });
        assert_eq!(world_count, usize::from(active));
    }
}

#[test]
fn world_text_c_event_preserves_values_and_does_not_pause() {
    use std::io::Write;
    use zenonia3_native_core::script::*;
    let words = [2u32, 76, 5, 3, (-2i32) as u32, 3, 11, 1, DIALOGUE_REFERENCE_BASE + 34, 3, 30, 3, 1, 0, 0];
    let expanded = words.into_iter().flat_map(u32::to_le_bytes).collect::<Vec<_>>();
    let mut encoder = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
    encoder.write_all(&expanded).unwrap();
    let compressed = encoder.finish().unwrap();
    let mut script = ((compressed.len() + 8) as u32).to_le_bytes().to_vec();
    script.extend_from_slice(&(expanded.len() as u32).to_le_bytes());
    script.extend(compressed);
    let dialogue = fs::read(script_dir().join("output_dlg.dlg")).unwrap();
    unsafe {
        let player = z3_native_script_player_create(script.as_ptr(), script.len(), dialogue.as_ptr(), dialogue.len());
        assert!(!player.is_null());
        let mut pause = NativeScriptEventInfo::default();
        assert_eq!(z3_native_script_player_advance(player, &mut pause), 3);
        assert_eq!(z3_native_script_player_event_count(player), 1);
        let mut event = NativeScriptEventInfo::default();
        let mut opcode = 0;
        assert!(z3_native_script_player_event(player, 0, &mut event, &mut opcode));
        assert_eq!((opcode, event.kind, event.actor), (76, 8, u32::MAX));
        assert_eq!([event.value0, event.value1, event.value2, event.value3], [(-2i32) as u32, 11, 30, 1]);
        assert_eq!(event.dialogue_index, 34);
        assert!(event.text_length > 0);
        let expected = DialogueTable::parse_any(&dialogue).unwrap().entry(34).unwrap().to_vec();
        assert_eq!(z3_native_script_player_event_text_copy(player, 0, std::ptr::null_mut(), 0), expected.len());
        let mut text = vec![0xa5; expected.len() + 1];
        assert_eq!(z3_native_script_player_event_text_copy(player, 0, text.as_mut_ptr(), expected.len()), expected.len());
        assert_eq!(&text[..expected.len()], expected.as_slice());
        assert_eq!(text[expected.len()], 0xa5);
        assert_eq!(z3_native_script_player_consume_events(player, 1), 1);
        assert_eq!(z3_native_script_player_event_text_copy(player, 0, text.as_mut_ptr(), text.len()), 0);
        assert_eq!(&text[..expected.len()], expected.as_slice());
        z3_native_script_player_destroy(player);
    }
}

#[test]
fn original_immediate_handlers_do_not_create_waits() {
    let words = [8u32, 10, 1, 3, 1, 26, 1, 3, 100, 42, 0, 45, 1, 3, 7,
        46, 1, 3, 1440, 73, 1, 3, 20, 50, 1, 3, 5, 0, 0];
    let bytes = words.into_iter().flat_map(u32::to_le_bytes).collect::<Vec<_>>();
    let dialogue = DialogueTable::parse_any(&fs::read(script_dir().join("output_dlg.dlg")).unwrap()).unwrap();
    let mut player = ScriptPlayer::new(ScriptProgram::parse_expanded(&bytes).unwrap(), dialogue);
    let mut host = RecordingHost::default();
    let ScriptPause::Wait(event) = player.next_pause(&mut host, 100).unwrap() else { panic!("opcode 50 must wait") };
    assert_eq!((event.opcode, event.values[0]), (50, 5));
    assert_eq!(host.events().iter().map(|event| event.opcode).collect::<Vec<_>>(), [10, 26, 42, 45, 46, 73, 50]);
    assert!(host.events()[..6].iter().all(|event| event.kind == ScriptEventKind::State));
    assert_eq!(player.next_pause(&mut host, 100).unwrap(), ScriptPause::End);
}

#[test]
fn c_player_resumes_first_map_from_quest_states() {
    use zenonia3_native_core::script::*;
    let script = fs::read(script_dir().join("map/001_001.zt1")).unwrap();
    let dialogue = fs::read(script_dir().join("output_dlg.dlg")).unwrap();
    for state in [255, 1, 2, 3] {
        let mut states = [255u8; 140];
        states[2] = state;
        unsafe {
            let player = z3_native_script_player_create(script.as_ptr(), script.len(), dialogue.as_ptr(), dialogue.len());
            assert!(!player.is_null());
            assert_eq!(z3_native_script_player_advance_with_quests(player, states.as_ptr(), 139, std::ptr::null_mut()), 0);
            assert_eq!(z3_native_script_player_program_counter(player), 0);
            assert_eq!(z3_native_script_player_advance_with_flags(player, std::ptr::null(), 0, std::ptr::null_mut()), 4);
            assert_eq!(z3_native_script_player_advance_with_quests(player, states.as_ptr(), states.len(), std::ptr::null_mut()), 3);
            let mut engine = zenonia3_native_core::engine::NativeEngine::new();
            engine.load_map(&fs::read(script_dir().parent().unwrap().join("map/001.zt1")).unwrap(), 1).unwrap();
            zenonia3_native_core::z3_native_engine_apply_npc_script_events(&mut engine, player);
            assert_eq!(engine.npc(1).unwrap().visible, state == 1 || state == 2);
            z3_native_script_player_destroy(player);
        }
    }
}

#[test]
fn c_quest_bridge_keeps_nonquest_flags_unknown() {
    use zenonia3_native_core::script::*;
    for index in [0u32, 140, 141, 142, 143, 144] {
        let words = [1, 2, 2, 3, index, 3, u32::MAX];
        let bytes = words.into_iter().flat_map(u32::to_le_bytes).collect::<Vec<_>>();
        let program = ScriptProgram::parse_expanded(&bytes).unwrap();
        let dialogue = DialogueTable::parse_any(&fs::read(script_dir().join("output_dlg.dlg")).unwrap()).unwrap();
        let player = Box::into_raw(Box::new(ScriptPlayer::new(program, dialogue)));
        let states = [255u8; 140];
        unsafe {
            assert_eq!(z3_native_script_player_advance_with_quests(player, states.as_ptr(), states.len(), std::ptr::null_mut()), 4);
            assert_eq!(z3_native_script_player_program_counter(player), 0);
            z3_native_script_player_destroy(player);
        }
    }
}

#[test]
fn first_quest_yields_each_player_walk_before_dialogue() {
    let script = fs::read(script_dir().join("quest/001_S.zt1")).unwrap();
    let dialogue = fs::read(script_dir().join("output_dlg.dlg")).unwrap();
    let mut player = ScriptPlayer::from_bytes(&script, &dialogue).unwrap();
    for target in [(17, 29), (17, 24), (25, 24)] {
        let ScriptPause::Movement(event) = player.next_pause(&mut RecordingHost::default(), 1000).unwrap() else {
            panic!("expected sequential movement pause");
        };
        assert_eq!(event.actor, Some(0));
        assert_eq!((event.values[0], event.values[1]), target);
        assert_eq!(event.opcode, 32);
    }
    assert!(matches!(player.next_pause(&mut RecordingHost::default(), 1000).unwrap(), ScriptPause::Wait(_)));
}

#[test]
fn first_quest_group_moves_keep_each_explicit_actor_selector() {
    let mut player = ScriptPlayer::from_bytes(
        &fs::read(script_dir().join("quest/001_S.zt1")).unwrap(),
        &fs::read(script_dir().join("output_dlg.dlg")).unwrap(),
    ).unwrap();
    let mut host = RecordingHost::default();
    assert!(player.run(&mut host, 10000).unwrap().completed);
    let moves = host.events().iter().filter(|event| event.opcode == 68)
        .map(|event| (event.actor, event.values, event.operands.clone())).collect::<Vec<_>>();
    assert_eq!(moves, vec![
        (Some(2), [22, 21, u32::MAX, 0], vec![22, 21, 2]),
        (Some(3), [28, 22, u32::MAX, 0], vec![28, 22, 3]),
        (Some(4), [26, 27, u32::MAX, 0], vec![26, 27, 4]),
        (Some(5), [19, 26, u32::MAX, 0], vec![19, 26, 5]),
    ]);
}

#[test]
fn group_barrier_yields_before_clear_and_empty_group_continues() {
    let words = [6u32, 37, 0, 68, 3, 3, 22, 3, 21, 3, 2, 37, 0, 69, 0, 37, 0, 0, 0];
    let bytes = words.into_iter().flat_map(u32::to_le_bytes).collect::<Vec<_>>();
    let dialogue = DialogueTable::parse_any(&fs::read(script_dir().join("output_dlg.dlg")).unwrap()).unwrap();
    let mut player = ScriptPlayer::new(ScriptProgram::parse_expanded(&bytes).unwrap(), dialogue);
    let mut host = RecordingHost::default();
    let ScriptPause::GroupMovement(event) = player.next_pause(&mut host, 100).unwrap() else { panic!("group must yield") };
    assert_eq!(event.opcode, 37);
    assert_eq!(event.actor, None);
    assert_eq!(host.events().iter().map(|event| event.opcode).collect::<Vec<_>>(), [37, 68, 37]);
    assert_eq!(player.next_pause(&mut host, 100).unwrap(), ScriptPause::End);
    assert_eq!(host.events().iter().map(|event| event.opcode).collect::<Vec<_>>(), [37, 68, 37, 69, 37]);
}

#[test]
fn map_transition_pauses_before_destination_actor_commands() {
    let words: Vec<u32> = vec![3, 41, 4, 3, 4, 3, 24, 3, 8, 3, 0, 31, 3, 3, 25, 3, 10, 3, 2, 0, 0];
    let bytes = words.into_iter().flat_map(u32::to_le_bytes).collect::<Vec<_>>();
    let program = ScriptProgram::parse_expanded(&bytes).unwrap();
    let dialogue = DialogueTable::parse_any(&fs::read(script_dir().join("output_dlg.dlg")).unwrap()).unwrap();
    let mut player = ScriptPlayer::new(program, dialogue);
    let pause = player.advance_with_quests(&zenonia3_native_core::quests::QuestProgression::default(), 100).unwrap();
    let ScriptPause::MapTransition(event) = pause else { panic!("map transition must pause"); };
    assert_eq!(event.values, [4, 24, 8, 0]);
    assert_eq!(event.actor, None);
    let mut commands = Vec::new();
    player.consume_host_events(|event| { commands.push(event.opcode); true });
    assert_eq!(commands, [41]);
    assert!(matches!(player.advance_with_quests(&zenonia3_native_core::quests::QuestProgression::default(), 100).unwrap(), ScriptPause::End));
    player.consume_host_events(|event| { commands.push(event.opcode); true });
    assert_eq!(commands, [41, 31]);
}

#[test]
fn retail_story_reaches_secret_room_transition_with_quest_conditions() {
    let mut player = ScriptPlayer::from_bytes(
        &fs::read(script_dir().join("quest/003_S.zt1")).unwrap(),
        &fs::read(script_dir().join("output_dlg.dlg")).unwrap(),
    ).unwrap();
    let quests = zenonia3_native_core::quests::QuestProgression::default();
    for _ in 0..400 {
        match player.advance_with_quests(&quests, 1000).unwrap() {
            ScriptPause::MapTransition(event) => {
                assert_eq!(event.values, [185, 16, 10, 0]);
                assert_eq!(player.program_counter(), 348);
                return;
            }
            ScriptPause::Text(_) | ScriptPause::Wait(_) | ScriptPause::Movement(_) | ScriptPause::GroupMovement(_) => {}
            pause => panic!("unexpected {pause:?} at {}", player.program_counter()),
        }
    }
    panic!("story never reached Secret Room");
}

#[test]
fn retail_third_quest_completes_all_three_story_map_requests() {
    let mut player = ScriptPlayer::from_bytes(
        &fs::read(script_dir().join("quest/003_S.zt1")).unwrap(),
        &fs::read(script_dir().join("output_dlg.dlg")).unwrap(),
    ).unwrap();
    let quests = zenonia3_native_core::quests::QuestProgression::default();
    let mut destinations = Vec::new();
    for _ in 0..800 {
        match player.advance_with_quests(&quests, 1000).unwrap() {
            ScriptPause::MapTransition(event) => destinations.push(event.values),
            ScriptPause::Text(_) | ScriptPause::Wait(_) | ScriptPause::Movement(_) | ScriptPause::GroupMovement(_) => {}
            ScriptPause::End => {
                assert_eq!(destinations, [[185, 16, 10, 0], [3, 30, 23, 0], [4, 24, 8, 0]]);
                let mut effects = Vec::new();
                player.consume_host_events(|event| {
                    if event.opcode == 48 { effects.push((event.actor, event.operands.clone())); }
                    true
                });
                assert_eq!(effects, [(None, vec![0])]);
                return;
            }
            pause => panic!("unexpected {pause:?} at {}", player.program_counter()),
        }
    }
    panic!("third quest did not finish");
}

fn transition_test_player(commands: &[(u32, &[u32])]) -> ScriptPlayer {
    let mut words = vec![commands.len() as u32];
    for (opcode, operands) in commands {
        words.extend([*opcode, operands.len() as u32]);
        for operand in *operands { words.extend([3, *operand]); }
    }
    let bytes = words.into_iter().flat_map(u32::to_le_bytes).collect::<Vec<_>>();
    let program = ScriptProgram::parse_expanded(&bytes).unwrap();
    let dialogue = DialogueTable::parse_any(&fs::read(script_dir().join("output_dlg.dlg")).unwrap()).unwrap();
    ScriptPlayer::new(program, dialogue)
}

#[test]
fn engine_transitions_hold_only_the_busy_command_and_flush_actor_events_in_order() {
    use zenonia3_native_core::engine::{EngineCommand, NativeEngine};
    use zenonia3_native_core::script::ScriptBranchState;
    let mut engine = NativeEngine::new();
    engine.apply(EngineCommand::StartNewGame);
    let mut player = transition_test_player(&[
        (27, &[0]), (36, &[0]), (22, &[255, 0, 0, 6]), (20, &[0, 0, 0]),
        (36, &[1]), (22, &[0, 255, 0, 7]), (21, &[255, 0, 0]), (36, &[0]), (0, &[]),
    ]);
    for _ in 0..3 {
        let pause = player.advance_with_engine_state(&mut engine, ScriptBranchState::default(), 100).unwrap();
        assert!(matches!(pause, ScriptPause::TransitionWait(_)));
        assert_eq!(pause.kind() as u32, 8);
        assert_eq!(pause.event().unwrap().opcode, 21);
        assert_eq!(pause.event().unwrap().operands, [255, 0, 0]);
        assert_eq!(player.program_counter(), 6);
        assert_eq!(engine.transition_snapshot(), Some((2, 0, 0, true)));
        assert!(engine.player_visible());
        assert_eq!(engine.screen_blend(), (0x07e0, 7));
        let mut transitions = 0;
        player.consume_host_events(|event| { transitions += usize::from(matches!(event.opcode, 20 | 21 | 22 | 36)); false });
        assert_eq!(transitions, 0);
    }
    for _ in 0..8 { engine.transition_rendered(); }
    assert_eq!(player.advance_with_engine_state(&mut engine, ScriptBranchState::default(), 100).unwrap(), ScriptPause::End);
    assert_eq!(engine.transition_snapshot(), Some((1, 0xf800, 15, true)));
    assert!(!engine.player_visible());
    assert_eq!(engine.screen_blend(), (0x07e0, 7));
    for _ in 0..8 { engine.transition_rendered(); }
    assert_eq!(engine.transition_snapshot(), Some((1, 0xf800, 0, false)));
}

#[test]
fn recording_host_still_emits_both_transitions_without_runtime_waiting() {
    let mut player = transition_test_player(&[(27, &[4]), (20, &[1, 2, 3]), (21, &[4, 5, 6]), (0, &[])]);
    let mut host = RecordingHost::default();
    assert_eq!(player.next_pause(&mut host, 100).unwrap(), ScriptPause::End);
    let events = host.events().iter().filter(|event| matches!(event.opcode, 20 | 21)).collect::<Vec<_>>();
    assert_eq!(events.len(), 2);
    assert_eq!(events[0].operands, [1, 2, 3]);
    assert_eq!(events[1].operands, [4, 5, 6]);
    assert!(events.iter().all(|event| event.kind == ScriptEventKind::State && event.actor == Some(4)));
}

#[test]
fn engine_transition_c_advance_validates_inputs_and_returns_pause_eight() {
    use zenonia3_native_core::engine::NativeEngine;
    use zenonia3_native_core::script::z3_native_script_player_advance_with_engine_quests;
    let mut player = transition_test_player(&[(20, &[0, 0, 0]), (21, &[0, 0, 0]), (0, &[])]);
    let mut engine = NativeEngine::new();
    let states = [0u8; 140];
    let mut info = NativeScriptEventInfo::default();
    unsafe {
        assert_eq!(z3_native_script_player_advance_with_engine_quests(&mut player, &mut engine, states.as_ptr(), 139, &mut info), 0);
        assert_eq!(z3_native_script_player_advance_with_engine_quests(&mut player, std::ptr::null_mut(), states.as_ptr(), 140, &mut info), 0);
        assert_eq!(z3_native_script_player_advance_with_engine_quests(&mut player, &mut engine, std::ptr::null(), 140, &mut info), 0);
        assert_eq!(player.program_counter(), 0);
        assert_eq!(engine.transition_snapshot(), None);
        assert_eq!(z3_native_script_player_advance_with_engine_quests(&mut player, &mut engine, states.as_ptr(), 140, &mut info), 8);
        assert_eq!(player.program_counter(), 1);
        assert_eq!(info.kind, ScriptEventKind::State as u32);
        assert_eq!(engine.transition_snapshot(), Some((2, 0, 0, true)));
        for _ in 0..8 { engine.transition_rendered(); }
        assert_eq!(z3_native_script_player_advance_with_engine_quests(&mut player, &mut engine, states.as_ptr(), 140, &mut info), 3);
        assert_eq!(engine.transition_snapshot(), Some((1, 0, 15, true)));
    }
}

fn expression_test_player(commands: &[(u32, &[u32])]) -> ScriptPlayer {
    let mut words = vec![commands.len() as u32];
    for (opcode, operands) in commands {
        words.extend([*opcode, operands.len() as u32]);
        for operand in *operands {
            words.extend([if matches!(*opcode, 29 | 51) { 1 } else { 3 }, *operand]);
        }
    }
    let bytes = words.into_iter().flat_map(u32::to_le_bytes).collect::<Vec<_>>();
    let program = ScriptProgram::parse_expanded(&bytes).unwrap();
    let dialogue = DialogueTable::parse_any(&fs::read(script_dir().join("output_dlg.dlg")).unwrap()).unwrap();
    ScriptPlayer::new(program, dialogue)
}

#[test]
fn dialogue_expression_is_signed_snapshotted_and_reset_by_repeated_actor_selection() {
    let text = DIALOGUE_REFERENCE_BASE + 34;
    let mut player = expression_test_player(&[
        (27, &[4]), (28, &[(-7i32) as u32]), (29, &[text]), (29, &[text]),
        (27, &[4]), (29, &[text]), (28, &[9]), (27, &[2]), (29, &[text]), (0, &[]),
    ]);
    let mut host = RecordingHost::default();
    assert_eq!(player.dialogue_context(), None);
    for expected in [(Some(4), -7, false), (Some(4), -7, false), (Some(4), 0, false), (Some(2), 0, false)] {
        assert!(matches!(player.next_pause(&mut host, 100).unwrap(), ScriptPause::Text(_)));
        assert_eq!(player.dialogue_context(), Some(expected));
        assert_eq!(player.dialogue_context(), Some(expected));
    }
    assert_eq!(player.next_pause(&mut host, 100).unwrap(), ScriptPause::End);
    assert_eq!(player.dialogue_context(), None);
    assert!(host.events().iter().any(|event| event.opcode == 28 && event.operands == vec![(-7i32) as u32]));
}

#[test]
fn named_dialogue_is_actorless_and_does_not_reset_script_expression() {
    let text = DIALOGUE_REFERENCE_BASE + 34;
    let name = DIALOGUE_REFERENCE_BASE + 362;
    let mut player = expression_test_player(&[
        (27, &[4]), (28, &[5]), (51, &[name, text]), (29, &[text]), (0, &[]),
    ]);
    let mut host = RecordingHost::default();
    player.next_pause(&mut host, 100).unwrap();
    assert_eq!(player.dialogue_context(), Some((None, 5, true)));
    let dialogue = DialogueTable::parse_any(&fs::read(script_dir().join("output_dlg.dlg")).unwrap()).unwrap();
    assert_eq!(player.speaker_name(), dialogue.entry(362));
    player.next_pause(&mut host, 100).unwrap();
    assert_eq!(player.dialogue_context(), Some((Some(4), 5, false)));
    assert_eq!(player.speaker_name(), None);
    player.next_pause(&mut host, 100).unwrap();
    assert_eq!(player.dialogue_context(), None);
}

#[test]
fn dialogue_expression_instances_are_independent_and_offline_run_clears_active_page() {
    let text = DIALOGUE_REFERENCE_BASE + 34;
    let mut first = expression_test_player(&[(27, &[4]), (28, &[12]), (29, &[text]), (0, &[])]);
    let mut second = expression_test_player(&[(27, &[4]), (29, &[text]), (0, &[])]);
    let mut host = RecordingHost::default();
    first.next_pause(&mut host, 100).unwrap();
    second.next_pause(&mut host, 100).unwrap();
    assert_eq!(first.dialogue_context(), Some((Some(4), 12, false)));
    assert_eq!(second.dialogue_context(), Some((Some(4), 0, false)));
    second.next_pause(&mut host, 100).unwrap();
    assert_eq!(first.dialogue_context(), Some((Some(4), 12, false)));
    first.run(&mut host, 100).unwrap();
    assert_eq!(first.dialogue_context(), None);
    assert_eq!(first.pause(), None);
}

#[test]
fn dialogue_speaker_bridge_resolves_runa_instead_of_the_preceding_tombstone() {
    use zenonia3_native_core::{z3_native_dialogue_speaker, NativeDialogueSpeaker};
    let app = script_dir().parent().unwrap().to_path_buf();
    let mut engine = zenonia3_native_core::engine::NativeEngine::new();
    engine.load_map(&fs::read(app.join("map/002.zt1")).unwrap(), 2).unwrap();
    let text = DIALOGUE_REFERENCE_BASE + 34;
    let mut player = expression_test_player(&[(27, &[1]), (28, &[1]), (29, &[text]), (27, &[0]), (29, &[text]), (0, &[])]);
    let mut output = NativeDialogueSpeaker::default();
    player.next_pause(&mut RecordingHost::default(), 20).unwrap();
    assert!(unsafe { z3_native_dialogue_speaker(&player, &engine, &mut output) });
    assert_eq!((output.kind, output.table_id, output.expression), (2, 2, 1));
    let table = zenonia3_native_core::tables::XlsNPC::parse(&fs::read(app.join("data/XlsNPC.zt1")).unwrap()).unwrap();
    assert_eq!(table.name(output.table_id as usize), Some(&b"Runa"[..]));
    assert_eq!(table.npc_type(output.table_id as usize), Some(4));
    player.next_pause(&mut RecordingHost::default(), 20).unwrap();
    assert!(unsafe { z3_native_dialogue_speaker(&player, &engine, &mut output) });
    assert_eq!((output.kind, output.expression), (1, 0));
    player.next_pause(&mut RecordingHost::default(), 20).unwrap();
    assert!(!unsafe { z3_native_dialogue_speaker(&player, &engine, &mut output) });
    assert_eq!(output.kind, 0);
}

#[test]
fn world_effect_flag_bridge_consumes_only_its_events_in_order() {
    use zenonia3_native_core::z3_native_script_player_take_world_effect_flags;
    let mut player = expression_test_player(&[(48, &[11]), (80, &[2]), (48, &[256]), (0, &[])]);
    player.advance_with_state(zenonia3_native_core::script::ScriptBranchState::default(), 20).unwrap();
    let before = unsafe { zenonia3_native_core::script::z3_native_script_player_event_count(&player) };
    assert!(!unsafe { z3_native_script_player_take_world_effect_flags(&mut player, std::ptr::null_mut()) });
    assert_eq!(unsafe { zenonia3_native_core::script::z3_native_script_player_event_count(&player) }, before);
    let mut flags = 255;
    assert!(unsafe { z3_native_script_player_take_world_effect_flags(&mut player, &mut flags) });
    assert_eq!(flags, 0);
    assert_eq!(unsafe { zenonia3_native_core::script::z3_native_script_player_event_count(&player) }, before - 2);
    flags = 7;
    assert!(!unsafe { z3_native_script_player_take_world_effect_flags(&mut player, &mut flags) });
    assert_eq!(flags, 7);
}

#[test]
fn special_actor_designation_uses_its_operand_without_changing_dialogue_actor() {
    let text = DIALOGUE_REFERENCE_BASE + 34;
    let mut player = expression_test_player(&[
        (27, &[4]), (72, &[2]), (29, &[text]), (72, &[0]), (29, &[text]), (0, &[]),
    ]);
    let mut host = RecordingHost::default();
    assert_eq!(player.special_actor_designation(), None);
    player.next_pause(&mut host, 100).unwrap();
    assert_eq!(player.special_actor_designation(), Some(2));
    assert_eq!(player.dialogue_context(), Some((Some(4), 0, false)));
    player.next_pause(&mut host, 100).unwrap();
    assert_eq!(player.special_actor_designation(), Some(0));
    assert_eq!(player.dialogue_context(), Some((Some(4), 0, false)));
    let events: Vec<_> = host.events().iter().filter(|event| event.opcode == 72).collect();
    assert_eq!(events.len(), 2);
    for (event, actor) in events.iter().zip([2, 0]) {
        assert_eq!(event.kind, ScriptEventKind::State);
        assert_eq!(event.actor, Some(actor));
        assert_eq!(event.operands, vec![actor]);
    }
    assert_eq!(player.next_pause(&mut host, 100).unwrap(), ScriptPause::End);
    assert_eq!(player.special_actor_designation(), Some(0));
}

#[test]
fn special_actor_designation_requires_explicit_cleanup_and_starts_empty() {
    let mut first = transition_test_player(&[(72, &[1001]), (0, &[])]);
    let mut second = transition_test_player(&[(0, &[])]);
    let mut host = RecordingHost::default();
    first.run(&mut host, 100).unwrap();
    assert_eq!(first.special_actor_designation(), Some(1001));
    second.run(&mut host, 100).unwrap();
    assert_eq!(second.special_actor_designation(), None);
    assert_eq!(first.next_pause(&mut host, 100).unwrap(), ScriptPause::End);
    assert_eq!(first.special_actor_designation(), Some(1001));
    assert_eq!(first.clear_special_actor_designation(), Some(1001));
    assert_eq!(first.special_actor_designation(), None);
    assert_eq!(first.clear_special_actor_designation(), None);
    let spec = zenonia3_native_core::script::opcode_spec(72).unwrap();
    assert_eq!(spec.name, "designate_special_actor");
    assert_eq!(spec.semantic, zenonia3_native_core::script::OpcodeSemantic::State);
}

#[test]
fn special_actor_engine_host_survives_player_replacement_and_retains_unsupported_cleanup() {
    use zenonia3_native_core::engine::{EngineCommand, NativeEngine};
    use zenonia3_native_core::script::{ScriptBranchState, OpcodeSemantic, opcode_spec};
    let mut engine = NativeEngine::new();
    engine.apply(EngineCommand::StartNewGame);
    engine.load_map(&fs::read(payload_dir().join("map/002.zt1")).unwrap(), 2).unwrap();
    let mut first = transition_test_player(&[(27, &[4]), (72, &[1]), (0, &[])]);
    first.advance_with_engine_state(&mut engine, ScriptBranchState::default(), 100).unwrap();
    let identity = engine.special_actor_designation().unwrap();
    assert_eq!(identity.record(), 2);
    assert_eq!(first.special_actor_designation(), Some(1));
    let mut replacement = transition_test_player(&[(71, &[u32::MAX]), (0, &[])]);
    replacement.advance_with_engine_state(&mut engine, ScriptBranchState::default(), 100).unwrap();
    assert_eq!(engine.special_actor_designation(), Some(identity));
    assert_eq!(replacement.special_actor_designation(), None);
    assert_eq!(replacement.consume_host_events(|event| event.opcode == 71
        && event.kind == ScriptEventKind::State && event.operands == vec![u32::MAX]), 1);
    assert_eq!(opcode_spec(71).unwrap().name, "set_special_actor_mode");
    assert_eq!(opcode_spec(71).unwrap().semantic, OpcodeSemantic::State);
}

#[test]
fn first_map_entry_script_never_opts_into_skip_and_label_one_is_gameplay_ready() {
    let program = parse(&script_dir().join("map/001_001.zt1"));
    assert!(!program.instructions().iter().any(|instruction| instruction.opcode() == 10));
    let target = program.label_successor(1).unwrap();
    let tail = &program.instructions()[target..];
    let opcodes: Vec<u32> = tail.iter().map(|instruction| instruction.opcode()).collect();
    assert_eq!(opcodes, [27, 31, 36, 0]);
    assert_eq!(tail[0].operand(0).unwrap().raw(), 1);
    assert_eq!(
        tail[1].args().iter().map(|value| value.raw()).collect::<Vec<_>>(),
        vec![34, 17, 2]
    );
    assert_eq!(tail[2].operand(0).unwrap().raw(), 1);
    let dialogue = DialogueTable::parse_any(&fs::read(script_dir().join("output_dlg.dlg")).unwrap()).unwrap();
    let mut player = ScriptPlayer::new(program, dialogue);
    assert!(!player.skip_allowed());
    assert_eq!(player.skip_target(), None);
    assert!(!player.skip());
    assert!(player.run(&mut RecordingHost::default(), 1000).unwrap().completed);
}

#[test]
fn skip_opt_in_jumps_the_town_cutscene_to_its_gameplay_ready_label() {
    let script = fs::read(script_dir().join("map/010_002.zt1")).unwrap();
    let dialogue = fs::read(script_dir().join("output_dlg.dlg")).unwrap();
    let program = ScriptProgram::parse_zt1(&script).unwrap();
    let opt_in = program
        .instructions()
        .iter()
        .position(|instruction| instruction.opcode() == 10)
        .unwrap();
    assert_eq!(program.instructions()[opt_in].operand(0).unwrap().raw(), 1);
    let target = program.label_successor(1).unwrap();
    let tail = &program.instructions()[target..];
    let opcodes: Vec<u32> = tail.iter().map(|instruction| instruction.opcode()).collect();
    assert_eq!(opcodes, [25, 21, 22, 27, 31, 27, 36, 20, 22, 0]);
    assert_eq!(
        tail[4].args().iter().map(|value| value.raw()).collect::<Vec<_>>(),
        vec![18, 54, 0]
    );

    let mut player = ScriptPlayer::from_bytes(&script, &dialogue).unwrap();
    assert!(!player.skip_allowed());
    assert!(matches!(
        player.advance_with_state(ScriptBranchState::default(), 10_000).unwrap(),
        ScriptPause::Wait(_)
    ));
    assert!(player.skip_allowed());
    assert_eq!(player.skip_target(), Some(1));
    assert!(matches!(
        player.advance_with_state(ScriptBranchState::default(), 10_000).unwrap(),
        ScriptPause::Text(_)
    ));
    assert!(player.dialogue_context().is_some());
    assert!(player.consume_host_events(|_| true) > 0);

    assert!(player.skip());
    assert_eq!(player.program_counter(), target);
    assert_eq!(player.dialogue_context(), None);
    assert_eq!(player.pause(), None);
    assert_eq!(player.consume_host_events(|_| true), 0);

    let mut tail_events = Vec::new();
    loop {
        let pause = player.advance_with_state(ScriptBranchState::default(), 10_000).unwrap();
        player.consume_host_events(|event| {
            tail_events.push((event.kind, event.opcode));
            true
        });
        if pause == ScriptPause::End {
            break;
        }
        assert!(matches!(pause, ScriptPause::TransitionWait(_)));
    }
    assert!(!tail_events.iter().any(|(_, opcode)| *opcode == 29));
    assert!(tail_events.contains(&(ScriptEventKind::State, 25)));
    assert!(tail_events.contains(&(ScriptEventKind::State, 21)));
    assert!(tail_events.iter().any(|(_, opcode)| *opcode == 31));
}

#[test]
fn skip_clears_pending_branch_state_so_execution_does_not_loop_back() {
    use zenonia3_native_core::script::ScriptBranchState;
    let words = [
        7u32,
        10, 1, 3, 1,
        2, 2, 3, 2, 3, 1,
        50, 1, 3, 7,
        9, 1, 3, 1,
        29, 1, 1, DIALOGUE_REFERENCE_BASE + 362,
        6, 0,
        0, 0,
    ];
    let bytes = words.into_iter().flat_map(u32::to_le_bytes).collect::<Vec<_>>();
    let dialogue = DialogueTable::parse_any(&fs::read(script_dir().join("output_dlg.dlg")).unwrap()).unwrap();
    let mut player = ScriptPlayer::new(ScriptProgram::parse_expanded(&bytes).unwrap(), dialogue);
    let mut host = RecordingHost::default();
    let state = || {
        let mut state = ScriptBranchState::default();
        state.set_flag(2, 1);
        state
    };
    let ScriptPause::Wait(_) = player.advance_with_state(state(), 100).unwrap() else {
        panic!("wait must pause mid branch scan");
    };
    assert_eq!(player.program_counter(), 3);
    assert!(player.skip_allowed());
    assert!(player.skip());
    assert_eq!(player.program_counter(), 4);
    assert_eq!(player.consume_host_events(|_| true), 0);
    let ScriptPause::Text(event) = player.advance_with_state(state(), 100).unwrap() else {
        panic!("label section must reach its dialogue");
    };
    assert_eq!(event.dialogue_index, Some(362));
    assert_eq!(player.advance_with_state(state(), 100).unwrap(), ScriptPause::End);
    let mut opcodes = Vec::new();
    player.consume_host_events(|event| {
        opcodes.push(event.opcode);
        true
    });
    assert_eq!(opcodes, vec![29, 6]);
}

#[test]
fn c_script_vm_skip_mirrors_label_jump_and_skip_ability_gate() {
    use zenonia3_native_core::{
        z3_native_script_vm_create, z3_native_script_vm_destroy, z3_native_script_vm_skip,
        z3_native_script_vm_skip_able, z3_native_script_vm_step,
    };
    let intro = fs::read(script_dir().join("map/001_001.zt1")).unwrap();
    let town = fs::read(script_dir().join("map/010_002.zt1")).unwrap();
    unsafe {
        let vm = z3_native_script_vm_create(intro.as_ptr(), intro.len());
        assert!(!vm.is_null());
        assert!(!z3_native_script_vm_skip_able(vm));
        assert!(!z3_native_script_vm_skip(vm, 0));
        assert!(!z3_native_script_vm_skip(std::ptr::null_mut(), 1));
        let mut pc = 0;
        assert!(z3_native_script_vm_skip(vm, 1));
        z3_native_script_vm_step(vm, 0.0, &mut pc);
        assert_eq!(pc, 44);
        while !z3_native_script_vm_step(vm, 0.08, &mut pc) {}
        assert_eq!(pc, 62);
        assert!(!z3_native_script_vm_skip_able(vm));
        z3_native_script_vm_destroy(vm);

        let vm = z3_native_script_vm_create(town.as_ptr(), town.len());
        assert!(!vm.is_null());
        assert!(!z3_native_script_vm_skip_able(vm));
        assert!(!z3_native_script_vm_skip(vm, 0));
        let mut pc = 0;
        while !z3_native_script_vm_skip_able(vm) {
            assert!(!z3_native_script_vm_step(vm, 0.08, &mut pc));
        }
        assert_eq!(pc, 74);
        assert!(z3_native_script_vm_skip(vm, 0));
        z3_native_script_vm_step(vm, 0.0, &mut pc);
        assert_eq!(pc, 340);
        assert!(z3_native_script_vm_skip(vm, 99));
        z3_native_script_vm_step(vm, 0.0, &mut pc);
        assert_eq!(pc, 340);
        assert!(!z3_native_script_vm_skip(vm, 1234));
        z3_native_script_vm_destroy(vm);
    }
}
