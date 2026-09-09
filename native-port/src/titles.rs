use crate::tables::XlsTitle;

pub const TITLE_COUNT: usize = 48;

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub enum TitlePresentationAction {
    SaveController,
    ConstructPopup,
    ClearPopupTimer,
    SetPause(bool),
    ClearAllPopups,
    RestoreController,
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct TitlePresentationCallback {
    pub accepted: bool,
    pub return_value: i32,
    pub actions: Vec<TitlePresentationAction>,
}

#[derive(Debug, Clone, Copy, Default, Eq, PartialEq)]
pub struct TitlePresentation {
    lockout_updates: u8,
}

impl TitlePresentation {
    pub fn present(&mut self) -> [TitlePresentationAction; 4] {
        self.lockout_updates = 15;
        [TitlePresentationAction::SaveController, TitlePresentationAction::ConstructPopup,
            TitlePresentationAction::ClearPopupTimer, TitlePresentationAction::SetPause(true)]
    }

    pub fn lockout_updates(&self) -> u8 { self.lockout_updates }

    pub fn manager_update_before_pause(&mut self) {
        self.lockout_updates = self.lockout_updates.saturating_sub(1);
    }

    pub fn callback(&self, event: u32, script_state: i32) -> TitlePresentationCallback {
        let mut actions = Vec::new();
        if self.lockout_updates != 0 {
            return TitlePresentationCallback { accepted: false, return_value: -1, actions };
        }
        actions.push(TitlePresentationAction::ClearAllPopups);
        if event as u16 == 0 && script_state <= 0 {
            actions.push(TitlePresentationAction::SetPause(false));
        }
        actions.push(TitlePresentationAction::RestoreController);
        TitlePresentationCallback { accepted: true, return_value: -1, actions }
    }
}

#[derive(Debug, Clone, Copy, Default, Eq, PartialEq)]
pub struct TitleRecord {
    pub state: i32,
    pub count: u16,
}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub struct TitleReward {
    pub row: u8,
    pub item_tid: i16,
    pub quality: u8,
}

#[derive(Debug, Clone, Copy)]
struct TitleDefinition {
    kind: i32,
    first: i32,
    last: i32,
    threshold: i32,
    item_tid: i16,
    quality: u8,
}

pub struct TitleProgression {
    definitions: [TitleDefinition; TITLE_COUNT],
    records: [TitleRecord; TITLE_COUNT],
}

impl TitleProgression {
    pub fn new(table: &XlsTitle) -> Option<Self> {
        Self::from_table(table, [TitleRecord::default(); TITLE_COUNT])
    }

    pub fn from_table(table: &XlsTitle, records: [TitleRecord; TITLE_COUNT]) -> Option<Self> {
        if table.record_count() != TITLE_COUNT { return None; }
        let mut definitions = Vec::with_capacity(TITLE_COUNT);
        for row in 0..TITLE_COUNT {
            definitions.push(TitleDefinition {
                kind: i32::from(table.condition_type(row)? as i8),
                first: table.sub_type_0(row)? as i32,
                last: table.sub_type_1(row)? as i32,
                threshold: i32::from(table.complete_value(row)? as i16),
                item_tid: table.reward_item_tid(row)? as i16,
                quality: (table.item_quality(row)? as i8).clamp(0, 4) as u8,
            });
        }
        Some(Self { definitions: definitions.try_into().ok()?, records })
    }

    pub fn records(&self) -> &[TitleRecord; TITLE_COUNT] { &self.records }

    pub fn dispatch(
        &mut self,
        kind: i32,
        target: i32,
        script_top_present: bool,
        mut map_complete: impl FnMut(i32) -> bool,
        mut reward: impl FnMut(TitleReward),
    ) -> Option<u8> {
        if script_top_present { return None; }
        let mut last_completed = None;
        for row in 0..TITLE_COUNT {
            let Some(item) = self.advance_row(row, kind, target, &mut map_complete) else { continue; };
            reward(item);
            last_completed = Some(row as u8);
        }
        last_completed
    }
    fn advance_row(&mut self, row: usize, kind: i32, target: i32, mut map_complete: impl FnMut(i32) -> bool) -> Option<TitleReward> {
        let definition = self.definitions[row];
        let record = &mut self.records[row];
        if record.state == 1 || definition.kind != kind { return None; }
        let single = definition.first != -1 && definition.last == -1;
        let empty = definition.first == -1 && definition.last == -1;
        let increment = if kind == 1 {
            single && definition.first == target
        } else {
            (empty && matches!(kind, 11 | 12)) || (single && definition.first == target)
        };
        let satisfied = if increment {
            record.count = record.count.wrapping_add(1);
            i32::from(record.count as i16) >= definition.threshold
        } else if kind == 1 {
            false
        } else if empty {
            target >= definition.threshold
        } else if single {
            false
        } else if kind == 9 {
            definition.first <= target && target <= definition.last
        } else if kind == 5 {
            (definition.first..=definition.last).all(&mut map_complete)
        } else {
            false
        };
        if !satisfied { return None; }
        record.state = 1;
        Some(TitleReward { row: row as u8, item_tid: definition.item_tid, quality: definition.quality })
    }

}

#[no_mangle]
pub unsafe extern "C" fn z3_native_titles_create(
    table: *const u8, length: usize, states: *const i32, counts: *const u16, count: usize,
) -> *mut TitleProgression {
    if table.is_null() || states.is_null() || counts.is_null() || count != TITLE_COUNT { return std::ptr::null_mut(); }
    let Ok(table) = XlsTitle::parse(unsafe { std::slice::from_raw_parts(table, length) }) else { return std::ptr::null_mut(); };
    let records = std::array::from_fn(|row| TitleRecord { state: unsafe { *states.add(row) }, count: unsafe { *counts.add(row) } });
    TitleProgression::from_table(&table, records).map_or(std::ptr::null_mut(), |session| Box::into_raw(Box::new(session)))
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_titles_destroy(session: *mut TitleProgression) {
    if !session.is_null() { drop(unsafe { Box::from_raw(session) }); }
}

#[no_mangle]
// Reward callbacks may dispatch nested title events but must not destroy the session. Map callbacks must not reenter it.
pub unsafe extern "C" fn z3_native_titles_dispatch(
    session: *mut TitleProgression, kind: i32, target: i32, script_top_present: bool,
    map_complete: Option<unsafe extern "C" fn(*mut std::ffi::c_void, i32) -> bool>,
    reward: Option<unsafe extern "C" fn(*mut std::ffi::c_void, u8, i16, u8)>,
    user: *mut std::ffi::c_void, last_completed: *mut i32,
) -> bool {
    if last_completed.is_null() { return false; }
    if session.is_null() { return false; }
    if !script_top_present {
        if reward.is_none() { return false; }
        if kind == 5 && map_complete.is_none() { return false; }
    }
    let mut last = -1;
    if !script_top_present {
        for row in 0..TITLE_COUNT {
            let item = unsafe { &mut *session }.advance_row(row, kind, target,
                |map| unsafe { map_complete.unwrap()(user, map) });
            if let Some(item) = item {
                unsafe { reward.unwrap()(user, item.row, item.item_tid, item.quality); }
                last = i32::from(item.row);
            }
        }
    }
    unsafe { *last_completed = last; }
    true
}

#[no_mangle]
pub unsafe extern "C" fn z3_native_titles_records(
    session: *const TitleProgression, states: *mut i32, counts: *mut u16, count: usize,
) -> bool {
    let Some(session) = (unsafe { session.as_ref() }) else { return false; };
    if states.is_null() || counts.is_null() || count != TITLE_COUNT { return false; }
    for (row, record) in session.records.iter().enumerate() {
        unsafe { *states.add(row) = record.state; *counts.add(row) = record.count; }
    }
    true
}
