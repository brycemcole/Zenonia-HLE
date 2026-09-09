use std::{fs, io::Write, path::Path};
use zenonia3_native_core::{tables::XlsTitle, titles::*, Zt1Table};

fn bytes() -> Vec<u8> {
    fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("../build/evidence/guest-package/Payload/zenonia3.app/data/XlsTitle.zt1")).unwrap()
}

fn fixture(rows: &[(u8, i32, i32, i16, i16, i8)]) -> XlsTitle {
    let raw = bytes();
    let table = XlsTitle::parse(&raw).unwrap();
    let mut data = Zt1Table::parse(&raw).unwrap().bytes().to_vec();
    for row in 0..TITLE_COUNT {
        let base = 10 + table.column_count() as usize + row * table.record_size() as usize;
        let (kind, first, last, threshold, item, quality) = rows.get(row).copied().unwrap_or((255, -1, -1, 1, -1, 0));
        data[base] = kind;
        data[base+1..base+5].copy_from_slice(&first.to_le_bytes());
        data[base+5..base+9].copy_from_slice(&last.to_le_bytes());
        data[base+9..base+11].copy_from_slice(&threshold.to_le_bytes());
        data[base+11..base+13].copy_from_slice(&item.to_le_bytes());
        data[base+13] = quality as u8;
    }
    let mut encoder = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
    encoder.write_all(&data).unwrap();
    let compressed = encoder.finish().unwrap();
    let mut packed = ((compressed.len()+8) as u32).to_le_bytes().to_vec();
    packed.extend_from_slice(&(data.len() as u32).to_le_bytes());
    packed.extend(compressed);
    XlsTitle::parse(&packed).unwrap()
}

#[test]
fn raw_kill_scans_all_rows_in_order_and_never_normalizes_target() {
    let table = fixture(&[(3,43,-1,2,900,7),(3,43,-1,1,901,-1),(3,41,-1,1,902,2)]);
    let mut state = TitleProgression::from_table(&table, [TitleRecord::default(); TITLE_COUNT]).unwrap();
    let mut rewards = Vec::new();
    assert_eq!(state.dispatch(3,43,false, |_| panic!(), |r| rewards.push(r)), Some(1));
    assert_eq!(state.records()[0].count,1);
    assert_eq!(state.records()[2].count,0);
    assert_eq!(rewards, [TitleReward { row:1,item_tid:901,quality:0 }]);
    assert_eq!(state.dispatch(3,43,false, |_| panic!(), |r| rewards.push(r)), Some(0));
    assert_eq!(rewards[1],TitleReward { row:0,item_tid:900,quality:4 });
    assert_eq!(state.dispatch(3,43,false, |_| panic!(), |_| panic!()), None);
    assert_eq!(state.records()[0].count,2);
    let mut state = TitleProgression::from_table(&table, [TitleRecord {state:0,count:1}; TITLE_COUNT]).unwrap();
    rewards.clear();
    assert_eq!(state.dispatch(3,43,false, |_| panic!(), |r| rewards.push(r)),Some(1));
    assert_eq!(rewards.iter().map(|r|r.row).collect::<Vec<_>>(),[0,1]);
}

#[test]
fn script_skip_and_signed_wrapping_counter_match_original() {
    let table = fixture(&[(3,43,-1,1,900,0)]);
    let mut records = [TitleRecord::default(); TITLE_COUNT];
    records[0].count = 32767;
    let mut state = TitleProgression::from_table(&table, records).unwrap();
    assert_eq!(state.dispatch(3,43,true, |_| panic!(), |_| panic!()),None);
    assert_eq!(state.records(),&records);
    assert_eq!(state.dispatch(3,43,false, |_| panic!(), |_| panic!()),None);
    assert_eq!(state.records()[0].count,32768);
    records[0].count = 65535;
    let table = fixture(&[(3,43,-1,0,900,0)]);
    let mut state = TitleProgression::from_table(&table, records).unwrap();
    assert_eq!(state.dispatch(3,43,false, |_| panic!(), |_| {}),Some(0));
    assert_eq!(state.records()[0].count,0);
}

#[test]
fn other_source_encodings_use_value_range_and_map_predicates() {
    let table = fixture(&[(3,-1,-1,5,900,0),(11,-1,-1,2,901,0),(9,2,4,99,902,0),(5,0,2,99,903,0),(1,-1,-1,0,904,0)]);
    let mut state = TitleProgression::from_table(&table, [TitleRecord::default(); TITLE_COUNT]).unwrap();
    assert_eq!(state.dispatch(3,5,false, |_| panic!(), |_| {}),Some(0));
    assert_eq!(state.records()[0].count,0);
    assert_eq!(state.dispatch(11,100,false, |_| panic!(), |_| panic!()),None);
    assert_eq!(state.dispatch(11,-100,false, |_| panic!(), |_| {}),Some(1));
    assert_eq!(state.dispatch(9,4,false, |_| panic!(), |_| {}),Some(2));
    let mut maps = Vec::new();
    assert_eq!(state.dispatch(5,0,false, |m| {maps.push(m);m!=1}, |_| panic!()),None);
    assert_eq!(maps,[0,1]);
    assert_eq!(state.dispatch(5,0,false, |_| true, |_| {}),Some(3));
    assert_eq!(state.dispatch(1,0,false, |_| panic!(), |_| panic!()),None);
}

#[test]
fn retail_title_table_and_c_validation_preserve_explicit_state() {
    let raw = bytes();
    let table = XlsTitle::parse(&raw).unwrap();
    assert_eq!(table.record_count(),TITLE_COUNT);
    let states = [0i32;TITLE_COUNT];
    let counts = [0u16;TITLE_COUNT];
    unsafe {
        assert!(z3_native_titles_create(raw.as_ptr(),raw.len(),states.as_ptr(),counts.as_ptr(),47).is_null());
        let session = z3_native_titles_create(raw.as_ptr(),raw.len(),states.as_ptr(),counts.as_ptr(),TITLE_COUNT);
        assert!(!session.is_null());
        let mut last = 99;
        assert!(!z3_native_titles_dispatch(session,3,43,false,None,None,std::ptr::null_mut(),&mut last));
        assert_eq!(last,99);
        assert!(z3_native_titles_dispatch(session,3,43,true,None,None,std::ptr::null_mut(),&mut last));
        assert_eq!(last,-1);
        let mut out_states = [-1;TITLE_COUNT];
        let mut out_counts = [1;TITLE_COUNT];
        assert!(z3_native_titles_records(session,out_states.as_mut_ptr(),out_counts.as_mut_ptr(),TITLE_COUNT));
        assert_eq!(out_states,states);
        assert_eq!(out_counts,counts);
        z3_native_titles_destroy(session);
    }
}

#[test]
fn reward_callback_nested_title_dispatch_completes_before_outer_next_row() {
    struct Context { session: *mut TitleProgression, order: Vec<u8> }
    unsafe extern "C" fn reward(user: *mut std::ffi::c_void, row: u8, item: i16, _: u8) {
        let context = user.cast::<Context>();
        unsafe { (*context).order.push(row); }
        if row == 0 {
            let mut nested_last = -1;
            assert!(unsafe { z3_native_titles_dispatch((*context).session,1,i32::from(item),false,None,Some(reward),user,&mut nested_last) });
            assert_eq!(nested_last,1);
        }
    }
    let table = fixture(&[(3,43,-1,1,900,0),(1,900,-1,1,901,0),(3,43,-1,1,902,0)]);
    let session = Box::into_raw(Box::new(TitleProgression::new(&table).unwrap()));
    let mut context = Context { session, order: Vec::new() };
    let mut last = -1;
    unsafe {
        assert_eq!((*session).records(), &[TitleRecord::default(); TITLE_COUNT]);
        assert!(z3_native_titles_dispatch(session,3,43,false,None,Some(reward),(&mut context as *mut Context).cast(),&mut last));
        assert_eq!(context.order,[0,1,2]);
        assert_eq!(last,2);
        assert_eq!((*session).records()[1],TitleRecord { state:1,count:1 });
        z3_native_titles_destroy(session);
    }
}

#[test]
fn c_record_roundtrip_preserves_all_states_and_counter_bits() {
    let raw = bytes();
    let mut states = [0i32; TITLE_COUNT];
    let mut counts = [0u16; TITLE_COUNT];
    states[..5].copy_from_slice(&[0,1,-1,i32::MIN,i32::MAX]);
    counts[..5].copy_from_slice(&[13,42,32767,32768,65535]);
    unsafe {
        let first = z3_native_titles_create(raw.as_ptr(),raw.len(),states.as_ptr(),counts.as_ptr(),TITLE_COUNT);
        assert!(!first.is_null());
        let mut out_states = [0x12345678;TITLE_COUNT];
        let mut out_counts = [0xA5A5;TITLE_COUNT];
        for invalid_count in [0,47,49,usize::MAX] {
            assert!(!z3_native_titles_records(first,out_states.as_mut_ptr(),out_counts.as_mut_ptr(),invalid_count));
            assert_eq!(out_states,[0x12345678;TITLE_COUNT]);
            assert_eq!(out_counts,[0xA5A5;TITLE_COUNT]);
            assert!(z3_native_titles_create(raw.as_ptr(),raw.len(),states.as_ptr(),counts.as_ptr(),invalid_count).is_null());
        }
        assert!(z3_native_titles_records(first,out_states.as_mut_ptr(),out_counts.as_mut_ptr(),TITLE_COUNT));
        assert_eq!(out_states,states);
        assert_eq!(out_counts,counts);
        let restored = z3_native_titles_create(raw.as_ptr(),raw.len(),out_states.as_ptr(),out_counts.as_ptr(),TITLE_COUNT);
        assert!(!restored.is_null());
        out_states.fill(0);
        out_counts.fill(0);
        assert!(z3_native_titles_records(restored,out_states.as_mut_ptr(),out_counts.as_mut_ptr(),TITLE_COUNT));
        assert_eq!(out_states,states);
        assert_eq!(out_counts,counts);
        z3_native_titles_destroy(first);
        z3_native_titles_destroy(restored);
    }
}

#[test]
fn presentation_locks_fifteen_manager_updates_and_never_auto_dismisses() {
    use TitlePresentationAction::*;
    let mut presentation = TitlePresentation::default();
    assert_eq!(presentation.lockout_updates(),0);
    assert_eq!(presentation.present(),[SaveController,ConstructPopup,ClearPopupTimer,SetPause(true)]);
    for remaining in (1..=15).rev() {
        assert_eq!(presentation.lockout_updates(),remaining);
        let rejected = presentation.callback(0x30000,0);
        assert!(!rejected.accepted);
        assert_eq!(rejected.return_value,-1);
        assert!(rejected.actions.is_empty());
        presentation.manager_update_before_pause();
    }
    for _ in 0..100 { presentation.manager_update_before_pause(); }
    assert_eq!(presentation.lockout_updates(),0);
    let dismissed = presentation.callback(0x30000,0);
    assert!(dismissed.accepted);
    assert_eq!(dismissed.return_value,-1);
    assert_eq!(dismissed.actions,[ClearAllPopups,SetPause(false),RestoreController]);
}

#[test]
fn presentation_dismissal_uses_low_event_halfword_and_signed_script_state() {
    use TitlePresentationAction::*;
    let presentation = TitlePresentation::default();
    for event in [0,0x30000,0xffff0000,1,0x30001,u32::MAX] {
        for script_state in [i32::MIN,-1,0,1,i32::MAX] {
            let result = presentation.callback(event,script_state);
            assert!(result.accepted);
            assert_eq!(result.return_value,-1);
            let mut expected = vec![ClearAllPopups];
            if event as u16 == 0 && script_state <= 0 { expected.push(SetPause(false)); }
            expected.push(RestoreController);
            assert_eq!(result.actions,expected);
        }
    }
}

#[test]
fn another_title_presentation_restarts_shared_lockout() {
    let mut presentation = TitlePresentation::default();
    presentation.present();
    for _ in 0..14 { presentation.manager_update_before_pause(); }
    assert_eq!(presentation.lockout_updates(),1);
    presentation.present();
    assert_eq!(presentation.lockout_updates(),15);
    assert!(!presentation.callback(0,0).accepted);
}
