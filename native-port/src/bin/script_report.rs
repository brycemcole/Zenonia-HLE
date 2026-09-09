use std::env;
use std::fs;
use std::path::{Path, PathBuf};

use zenonia3_native_core::script::{opcode_spec, DialogueTable, ScriptProgram, ScriptReport};

fn script_dir() -> PathBuf {
    env::args().nth(1).map(PathBuf::from).unwrap_or_else(|| {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../build/evidence/guest-package/Payload/zenonia3.app/script")
    })
}

fn main() {
    let root = script_dir();
    let mut report = ScriptReport::default();
    let mut files = 0usize;
    for category in ["map", "quest", "call", "com"] {
        let mut paths = fs::read_dir(root.join(category))
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .filter(|path| path.extension().and_then(|value| value.to_str()) == Some("zt1"))
            .collect::<Vec<_>>();
        paths.sort();
        for path in paths {
            let program = ScriptProgram::parse_zt1(&fs::read(&path).unwrap())
                .unwrap_or_else(|error| panic!("parse {}: {error}", path.display()));
            report.observe(&program);
            files += 1;
        }
    }
    let raw_dialogue = fs::read(root.join("output_dlg.dlg")).unwrap();
    let zt1_dialogue = fs::read(root.join("output_dlg.zt1")).unwrap();
    let raw_count = DialogueTable::parse_dlg(&raw_dialogue).unwrap().count();
    let zt1_count = DialogueTable::parse_zt1(&zt1_dialogue).unwrap().count();

    println!("# Zenonia 3 script opcode report");
    println!();
    println!("- command scripts: {files}");
    println!("- command count: {}", report.command_count());
    println!("- dialogue containers: 2");
    println!("- dialogue entries: raw DLG {raw_count}, expanded ZT1 {zt1_count}");
    println!(
        "- unknown opcode count: {}",
        report.unknown_opcode_counts().values().sum::<usize>()
    );
    println!();
    println!("| Opcode | Name | Semantic | Operands | Frequency |");
    println!("| ---: | --- | --- | ---: | ---: |");
    for spec in zenonia3_native_core::script::opcode_specs() {
        let frequency = report
            .opcode_counts()
            .get(&spec.opcode)
            .copied()
            .unwrap_or(0);
        println!(
            "| {} | {} | {:?} | {} | {} |",
            spec.opcode, spec.name, spec.semantic, spec.operand_count, frequency
        );
    }
    if report.unknown_opcode_counts().is_empty() {
        println!();
        println!("No unknown opcodes were observed in the 377 command scripts.");
    } else {
        println!();
        println!("| Unknown opcode | Frequency | Name lookup |");
        println!("| ---: | ---: | --- |");
        for (opcode, count) in report.unknown_opcode_counts() {
            println!(
                "| {} | {} | {} |",
                opcode,
                count,
                opcode_spec(*opcode).map_or("unknown", |spec| spec.name)
            );
        }
    }
}
