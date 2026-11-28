//! `NSLog()`, `NSLogv()`

use super::ns_string;
use crate::abi::{DotDotDot, VaList};
use crate::cpu::Cpu;
use crate::dyld::{export_c_func, FunctionExports};
use crate::libc::stdio::printf::printf_inner;
use crate::objc::id;
use crate::Environment;
use std::sync::atomic::{AtomicUsize, Ordering};

fn NSLog(
    env: &mut Environment,
    format: id, // NSString
    args: DotDotDot,
) {
    NSLogv(env, format, args.start());
}

fn NSLogv(
    env: &mut Environment,
    format: id, // NSString
    arg: VaList,
) {
    // TODO: avoid copy
    let format_string = ns_string::to_rust_string(env, format);

    log_dbg!("NSLog({:?} ({:?}), ...)", format, format_string);

    let res = printf_inner::<true, _>(
        env,
        |_, idx| {
            if idx as usize == format_string.len() {
                b'\0'
            } else {
                format_string.as_bytes()[idx as usize]
            }
        },
        arg,
    );
    if res.starts_with(b"NOT_REACHED") {
        static NOT_REACHED_LOGS: AtomicUsize = AtomicUsize::new(0);
        let count = NOT_REACHED_LOGS.fetch_add(1, Ordering::Relaxed);
        if count < 12 {
            echo!(
                "Z3PC NSLog NOT_REACHED pc={:#x} lr={:#x}",
                env.cpu.regs()[Cpu::PC],
                env.cpu.regs()[Cpu::LR],
            );
        }
        // Zenonia emits this thousands of times per session and each
        // synchronous log write stalls the guest thread.
        if count >= 12 {
            if (count + 1) % 1024 == 0 {
                echo!("NSLog: suppressed {} repeated NOT_REACHED messages", count + 1);
            }
            return;
        }
    }
    // TODO: Should we include a timestamp, like the real NSLog?
    echo!(
        "{}[{}] {}",
        env.bundle.executable_path().file_name().unwrap(),
        env.current_thread,
        String::from_utf8_lossy(&res)
    );
}

pub const FUNCTIONS: FunctionExports = &[export_c_func!(NSLog(_, _)), export_c_func!(NSLogv(_, _))];
