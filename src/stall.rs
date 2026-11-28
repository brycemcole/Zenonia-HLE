//! Test-only frame stall profiler, enabled with `TOUCHHLE_STALL_PROFILE`.
//! Attributes the wall time of each slow guest frame to guest CPU execution
//! (per guest thread), portable-interpreter translation, host functions and
//! host methods (exclusive time), and host sleeps.

use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

pub fn enabled() -> bool {
    static ENABLED: OnceLock<bool> = OnceLock::new();
    *ENABLED.get_or_init(|| std::env::var_os("TOUCHHLE_STALL_PROFILE").is_some())
}

fn threshold() -> Duration {
    static MS: OnceLock<u64> = OnceLock::new();
    Duration::from_millis(*MS.get_or_init(|| {
        std::env::var("TOUCHHLE_STALL_PROFILE")
            .ok()
            .and_then(|v| v.parse().ok())
            .filter(|&ms| ms > 0)
            .unwrap_or(100)
    }))
}

#[derive(Default)]
struct State {
    frame_start: Option<Instant>,
    guest: HashMap<usize, Duration>,
    sleep: Duration,
    host: HashMap<String, (Duration, u64)>,
    stack: Vec<(Instant, Duration)>,
    frames: u64,
    window_start: Option<Instant>,
    window_frames: u64,
    window_guest: HashMap<usize, Duration>,
    window_host: HashMap<String, (Duration, u64)>,
    window_sleep: Duration,
    window_translate: (u64, u64),
}

thread_local! {
    static STATE: RefCell<State> = RefCell::new(State::default());
}

pub fn add_guest(thread: usize, elapsed: Duration) {
    STATE.with_borrow_mut(|s| *s.guest.entry(thread).or_default() += elapsed);
}

pub fn add_sleep(elapsed: Duration) {
    STATE.with_borrow_mut(|s| s.sleep += elapsed);
}

pub fn host_enter() {
    STATE.with_borrow_mut(|s| s.stack.push((Instant::now(), Duration::ZERO)));
}

/// Host calls can re-enter the guest, and guest time is measured separately,
/// so a host call's own time excludes nested guest and host time.
pub fn host_exit(name: &str, nested_guest: Duration) {
    STATE.with_borrow_mut(|s| {
        let Some((start, child)) = s.stack.pop() else {
            return;
        };
        let total = start.elapsed();
        let own = total.saturating_sub(child).saturating_sub(nested_guest);
        if let Some(parent) = s.stack.last_mut() {
            parent.1 += total.saturating_sub(nested_guest);
        }
        let entry = s.host.entry(name.to_string()).or_default();
        entry.0 += own;
        entry.1 += 1;
    });
}

pub fn guest_total() -> Duration {
    STATE.with_borrow(|s| s.guest.values().sum())
}

fn translate_stats() -> (u64, u64) {
    let (mut blocks, mut ns) = (0, 0);
    unsafe { touchHLE_dynarmic_wrapper::touchHLE_portable_take_translate_stats(&mut blocks, &mut ns) };
    (blocks, ns)
}

pub fn frame_presented() {
    let now = Instant::now();
    let (blocks, translate_ns) = translate_stats();
    STATE.with_borrow_mut(|s| {
        s.frames += 1;
        if let Some(start) = s.frame_start {
            let wall = now - start;
            if wall >= threshold() {
                let ms = |d: Duration| d.as_secs_f64() * 1000.0;
                let mut guest: Vec<_> = s.guest.iter().collect();
                guest.sort_by_key(|(_, d)| std::cmp::Reverse(**d));
                let guest: Vec<String> = guest
                    .iter()
                    .map(|(t, d)| format!("t{}={:.0}", t, ms(**d)))
                    .collect();
                let mut host: Vec<_> = s.host.iter().collect();
                host.sort_by_key(|(_, (d, _))| std::cmp::Reverse(*d));
                let host_total: Duration = s.host.values().map(|(d, _)| *d).sum();
                let top: Vec<String> = host
                    .iter()
                    .take(8)
                    .map(|(n, (d, c))| format!("{}={:.1}ms/{}", n, ms(*d), c))
                    .collect();
                echo!(
                    "STALL t={:.0} frame={} wall={:.0}ms guest[{}] translate={:.1}ms/{} host={:.0}ms sleep={:.0}ms top: {}",
                    now_ms(),
                    s.frames,
                    ms(wall),
                    guest.join(" "),
                    translate_ns as f64 / 1e6,
                    blocks,
                    ms(host_total),
                    ms(s.sleep),
                    top.join(", ")
                );
            }
        }
        s.window_frames += 1;
        s.window_translate.0 += blocks;
        s.window_translate.1 += translate_ns;
        s.window_sleep += s.sleep;
        let guest = std::mem::take(&mut s.guest);
        for (t, d) in guest {
            *s.window_guest.entry(t).or_default() += d;
        }
        let host = std::mem::take(&mut s.host);
        for (n, (d, c)) in host {
            let e = s.window_host.entry(n).or_default();
            e.0 += d;
            e.1 += c;
        }
        let window_start = *s.window_start.get_or_insert(now);
        if now - window_start >= Duration::from_secs(1) {
            let ms = |d: Duration| d.as_secs_f64() * 1000.0;
            let mut guest: Vec<_> = s.window_guest.iter().map(|(t, d)| (*t, *d)).collect();
            guest.sort_by_key(|(_, d)| std::cmp::Reverse(*d));
            let guest: Vec<String> = guest.iter().map(|(t, d)| format!("t{}={:.0}", t, ms(*d))).collect();
            let mut host: Vec<_> = s.window_host.iter().collect();
            host.sort_by_key(|(_, (d, _))| std::cmp::Reverse(*d));
            let host_total: Duration = s.window_host.values().map(|(d, _)| *d).sum();
            let top: Vec<String> = host
                .iter()
                .take(15)
                .map(|(n, (d, c))| format!("{}={:.0}ms/{}", n, ms(*d), c))
                .collect();
            echo!(
                "SEC wall={:.0}ms frames={} guest[{}] translate={:.0}ms/{} host={:.0}ms sleep={:.0}ms top: {}",
                ms(now - window_start),
                s.window_frames,
                guest.join(" "),
                s.window_translate.1 as f64 / 1e6,
                s.window_translate.0,
                ms(host_total),
                ms(s.window_sleep),
                top.join(", ")
            );
            s.window_start = Some(now);
            s.window_frames = 0;
            s.window_guest.clear();
            s.window_host.clear();
            s.window_sleep = Duration::ZERO;
            s.window_translate = (0, 0);
        }
        s.frame_start = Some(now);
        s.guest.clear();
        s.host.clear();
        s.sleep = Duration::ZERO;
    });
}

pub fn now_ms() -> f64 {
    static START: OnceLock<Instant> = OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_secs_f64() * 1000.0
}
