use std::path::{Path, PathBuf};
use zenonia3_native_core::ptc::{PtcError, PtcFile, PtcVariant, PTC_EXTENDED_LEN, PTC_SHORT_LEN};

fn payload_dir() -> PathBuf {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    manifest
        .join("../build/evidence/guest-package/Payload/zenonia3.app")
        .canonicalize()
        .unwrap()
}

fn ptc_paths() -> Vec<PathBuf> {
    let mut paths: Vec<PathBuf> = std::fs::read_dir(payload_dir().join("ptc"))
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().and_then(|value| value.to_str()) == Some("ptc"))
        .collect();
    paths.sort();
    paths
}

#[test]
fn all_real_ptc_files_parse_losslessly() {
    let paths = ptc_paths();
    assert_eq!(paths.len(), 56);
    let mut short = 0usize;
    let mut extended = 0usize;
    for path in paths {
        let bytes = std::fs::read(&path).unwrap();
        let parsed =
            PtcFile::parse(&bytes).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
        assert_eq!(parsed.raw_bytes(), &bytes[..], "{}", path.display());
        match bytes.len() {
            PTC_SHORT_LEN => {
                short += 1;
                assert_eq!(parsed.variant(), PtcVariant::Short);
            }
            PTC_EXTENDED_LEN => {
                extended += 1;
                assert_eq!(parsed.variant(), PtcVariant::Extended);
            }
            other => panic!("{}: unexpected length {other}", path.display()),
        }
    }
    assert_eq!(short, 44);
    assert_eq!(extended, 12);
}

#[test]
fn ptc_ids_cover_the_path_format_range() {
    for path in ptc_paths() {
        let stem = path.file_stem().unwrap().to_str().unwrap();
        let id: usize = stem.parse().unwrap();
        assert!(
            id <= 55,
            "{} exceeds the ptc/%03d.ptc id range",
            path.display()
        );
    }
}

#[test]
fn representative_q16_slots_match_fixed_point_patterns() {
    let bytes = std::fs::read(payload_dir().join("ptc").join("000.ptc")).unwrap();
    let parsed = PtcFile::parse(&bytes).unwrap();
    let epsilon = 0.0001;
    let at_0_2 = parsed.q16(28).unwrap();
    assert!((at_0_2 - 0.2).abs() < epsilon, "q16(28) = {at_0_2}");
    let at_0_1 = parsed.q16(24).unwrap();
    assert!((at_0_1 - 0.1).abs() < epsilon, "q16(24) = {at_0_1}");
    let at_0_95 = parsed.q16(20).unwrap();
    assert!((at_0_95 - 0.95).abs() < epsilon, "q16(20) = {at_0_95}");
}

#[test]
fn field_list_is_sorted_and_covers_every_word() {
    let short =
        PtcFile::parse(&std::fs::read(payload_dir().join("ptc").join("000.ptc")).unwrap()).unwrap();
    let extended =
        PtcFile::parse(&std::fs::read(payload_dir().join("ptc").join("052.ptc")).unwrap()).unwrap();
    for (parsed, expected) in [(&short, 16), (&extended, 17)] {
        let fields = parsed.fields();
        let offsets: Vec<usize> = fields.iter().map(|field| field.offset).collect();
        let mut sorted = offsets.clone();
        sorted.sort_unstable();
        assert_eq!(offsets, sorted);
        assert_eq!(fields.len(), expected);
    }
}

#[test]
fn malformed_lengths_are_rejected() {
    for length in [0usize, 1, 50, 53, 102] {
        let bytes = vec![0u8; length];
        let error = PtcFile::parse(&bytes).unwrap_err();
        assert!(matches!(error, PtcError::InvalidLength { .. }));
    }
}

use zenonia3_native_core::combat::CombatRng;
use zenonia3_native_core::ptc::{Ptc001Draw, Ptc001Emitter, Ptc001Particle, Ptc001StepStatus};

fn ice_config() -> PtcFile {
    PtcFile::parse(&std::fs::read(payload_dir().join("ptc/001.ptc")).unwrap()).unwrap()
}

#[test]
fn particle_bridge_uses_shared_engine_rng_and_preserves_draw_capacity() {
    use zenonia3_native_core::*;
    let bytes = std::fs::read(payload_dir().join("ptc/001.ptc")).unwrap();
    let mut engine = engine::NativeEngine::new();
    unsafe {
        assert!(z3_native_engine_seed_gameplay_rng(&mut engine, 1));
        let emitter = z3_native_particle_create(bytes.as_ptr(), bytes.len());
        assert!(!emitter.is_null());
        let mut pool = 400;
        assert!(z3_native_particle_step(emitter, &mut engine, 0, 0, &mut pool));
        assert_eq!(pool, 399);
        assert_eq!(engine.gameplay_rng_mut().seed(), 0x69521988);
        assert_eq!(z3_native_particle_draws(emitter, 0, 0, std::ptr::null_mut(), 0), 1);
        let mut draw = NativeParticleDraw::default();
        assert_eq!(z3_native_particle_draws(emitter, 0, 0, &mut draw, 0), 0);
        assert_eq!(z3_native_particle_draws(emitter, 0, 0, &mut draw, 1), 1);
        assert_eq!((draw.x, draw.y, draw.bitmap, draw.mode, draw.strength), (116, -52, 42, 2, 112));
        assert_eq!(z3_native_particle_draws(emitter, 13, -7, &mut draw, 1), 1);
        assert_eq!((draw.x, draw.y, draw.bitmap, draw.strength), (103, -45, 42, 112));
        assert_eq!(engine.gameplay_rng_mut().seed(), 0x69521988);
        z3_native_particle_destroy(emitter);
    }
}

#[test]
fn decoded_001_spawn_and_update_match_recovered_fixture() {
    let mut emitter = Ptc001Emitter::new(&ice_config(), [160, 120]).unwrap();
    let mut rng = CombatRng::new(1);
    let mut free = 400;
    assert!(emitter.draw_records().is_empty());
    let step = emitter.eligible_step([0, 0], &mut rng, &mut free).unwrap();
    assert_eq!(step.status, Ptc001StepStatus::Complete);
    assert_eq!(
        (step.requested, step.spawned, step.removed),
        (Some(1), 1, 0)
    );
    assert_eq!(free, 399);
    assert_eq!(rng.seed(), 0x69521988);
    assert_eq!(
        emitter.particles(),
        &[Ptc001Particle {
            spawn_base: [160, 120],
            position: [-63360, -107136],
            velocity: [302, 8675],
            intensity: 28831,
            intensity_step: -2578,
            remaining_lifetime: 8,
        }]
    );
    assert_eq!(
        emitter.draw_records(),
        vec![Ptc001Draw {
            resource: 8,
            piece: 2,
            bitmap: 42,
            position: [36, -92],
            mode: 2,
            strength: 112,
        }]
    );
    free = 0;
    let step = emitter.eligible_step([0, 0], &mut rng, &mut free).unwrap();
    assert_eq!(step.status, Ptc001StepStatus::PoolUnavailable);
    assert_eq!(rng.seed(), 0x69521988);
    assert_eq!(
        emitter.particles()[0],
        Ptc001Particle {
            spawn_base: [160, 120],
            position: [-63058, -98461],
            velocity: [564, 8806],
            intensity: 26253,
            intensity_step: -2578,
            remaining_lifetime: 7,
        }
    );
    assert_eq!(emitter.draw_records()[0].bitmap, 41);
    assert_eq!(emitter.draw_records()[0].strength, 102);
}

#[test]
fn zero_lifetime_still_draws_then_releases_shared_node_next_step() {
    let mut emitter = Ptc001Emitter::new(&ice_config(), [0, 0]).unwrap();
    let mut rng = CombatRng::new(1);
    let mut free = 400;
    emitter.eligible_step([0, 0], &mut rng, &mut free).unwrap();
    free = 0;
    for _ in 0..8 {
        emitter.eligible_step([0, 0], &mut rng, &mut free).unwrap();
    }
    assert_eq!(emitter.particles()[0].remaining_lifetime, 0);
    let snapshot = emitter.clone();
    let draws = emitter.draw_records();
    assert_eq!(draws[0].bitmap, 40);
    assert_eq!(draws[0].strength, 32);
    assert_eq!(emitter.draw_records(), draws);
    assert_eq!(emitter, snapshot);
    assert_eq!(rng.seed(), 0x69521988);
    assert_eq!(free, 0);
    rng = CombatRng::new(2);
    let mut expected = rng;
    assert_eq!(expected.roll(5), 0);
    let step = emitter.eligible_step([0, 0], &mut rng, &mut free).unwrap();
    assert_eq!(
        (step.removed, step.requested, step.spawned),
        (1, Some(0), 0)
    );
    assert_eq!(step.status, Ptc001StepStatus::Complete);
    assert_eq!(rng, expected);
    assert_eq!(free, 1);
    assert!(emitter.draw_records().is_empty());
}

#[test]
fn pool_failure_consumes_only_successful_spawn_rng() {
    for available in [0, 1, 4] {
        let mut emitter = Ptc001Emitter::new(&ice_config(), [0, 0]).unwrap();
        let mut rng = CombatRng::new(5);
        let mut expected = rng;
        let mut free = available;
        if available > 0 {
            assert_eq!(expected.roll(5), 4);
            for _ in 0..available {
                for bound in [1025, 2049, 5, 4195, 13108, 6555, 5, 5] {
                    expected.roll(bound);
                }
            }
        }
        let step = emitter.eligible_step([0, 0], &mut rng, &mut free).unwrap();
        assert_eq!(rng, expected);
        assert_eq!(step.spawned, available);
        assert_eq!(free, 0);
        assert_eq!(step.requested, if available == 0 { None } else { Some(4) });
        assert_eq!(
            step.status,
            match available {
                0 => Ptc001StepStatus::PoolUnavailable,
                1 => Ptc001StepStatus::SpawnFailed,
                _ => Ptc001StepStatus::Complete,
            }
        );
    }
}

#[test]
fn spawns_are_drawn_in_reverse_generation_order() {
    let mut emitter = Ptc001Emitter::new(&ice_config(), [0, 0]).unwrap();
    let mut rng = CombatRng::new(5);
    let mut expected = rng;
    assert_eq!(expected.roll(5), 4);
    let mut positions = Vec::new();
    let mut lives = Vec::new();
    for _ in 0..4 {
        positions.push([
            (expected.roll(1025) - 512) * 128,
            (expected.roll(2049) - 1024) * 128,
        ]);
        for bound in [5, 4195, 13108, 6555, 5] {
            expected.roll(bound);
        }
        lives.push((6 + expected.roll(5)) as u16);
    }
    emitter.eligible_step([0, 0], &mut rng, &mut 400).unwrap();
    for (i, particle) in emitter.particles().iter().enumerate() {
        assert_eq!(particle.position, positions[3 - i]);
        assert_eq!(particle.remaining_lifetime, lives[3 - i]);
        assert_eq!(emitter.draw_records()[i].piece, lives[3 - i] % 3);
    }
}

#[test]
fn camera_follow_wraps_signed_halfwords_without_dragging_existing_bases() {
    let mut emitter = Ptc001Emitter::new(&ice_config(), [32760, -32760]).unwrap();
    let mut rng = CombatRng::new(1);
    emitter
        .eligible_step([10, -10], &mut rng, &mut 400)
        .unwrap();
    assert_eq!(emitter.center(), [-32766, 32766]);
    assert_eq!(emitter.particles()[0].spawn_base, [-32766, 32766]);
    emitter.eligible_step([-20, 20], &mut rng, &mut 0).unwrap();
    assert_eq!(emitter.center(), [32740, -32740]);
    assert_eq!(emitter.particles()[0].spawn_base, [-32766, 32766]);
    assert_eq!(emitter.draw_records()[0].position, [-32870, 32547]);
}

#[test]
fn unsupported_configurations_and_invalid_pool_are_explicit() {
    let config = ice_config();
    for offset in 0..51 {
        let mut bytes = config.raw_bytes().to_vec();
        bytes[offset] ^= 1;
        assert_eq!(
            Ptc001Emitter::new(&PtcFile::parse(&bytes).unwrap(), [0, 0]),
            Err(PtcError::UnsupportedEmitterConfiguration)
        );
    }
    let mut bytes = config.raw_bytes().to_vec();
    bytes.push(0);
    assert!(Ptc001Emitter::new(&PtcFile::parse(&bytes).unwrap(), [0, 0]).is_ok());
    bytes[51] = 1;
    assert_eq!(
        Ptc001Emitter::new(&PtcFile::parse(&bytes).unwrap(), [0, 0]),
        Err(PtcError::UnsupportedEmitterConfiguration)
    );
    let mut emitter = Ptc001Emitter::new(&config, [0, 0]).unwrap();
    let snapshot = emitter.clone();
    let mut rng = CombatRng::new(1);
    let mut free = usize::MAX;
    assert!(matches!(
        emitter.eligible_step([1, 2], &mut rng, &mut free),
        Err(PtcError::InvalidSharedPoolAvailability { .. })
    ));
    assert_eq!(emitter, snapshot);
    assert_eq!(rng.seed(), 1);
    assert_eq!(free, usize::MAX);
}
