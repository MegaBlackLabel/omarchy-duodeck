// SPDX-License-Identifier: GPL-3.0-or-later

//! SIGUSR1 / SIGUSR2 show-hide, the same convention as wvkbd.
//!
//! Primary path: the signals are blocked and read from a signalfd on a
//! dedicated thread, which forwards them over a channel — zero idle CPU.
//! If signalfd is unavailable, a plain handler records the signal number
//! and the app polls it (see `take_pending`).

use std::sync::atomic::{AtomicI32, Ordering};
use std::sync::OnceLock;

use duodeck_core::visibility::{signal_visibility, VisibilitySignal, SIGUSR1, SIGUSR2};

static PENDING: AtomicI32 = AtomicI32::new(0);
static SIGNAL_RX: OnceLock<async_channel::Receiver<VisibilitySignal>> = OnceLock::new();

extern "C" fn on_usr1(_: i32) {
    PENDING.store(SIGUSR1, Ordering::Relaxed);
}

extern "C" fn on_usr2(_: i32) {
    PENDING.store(SIGUSR2, Ordering::Relaxed);
}

extern "C" {
    fn signal(signum: i32, handler: extern "C" fn(i32)) -> usize;
}

fn install_handlers() {
    unsafe {
        signal(SIGUSR1, on_usr1);
        signal(SIGUSR2, on_usr2);
    }
}

/// Sets up SIGUSR1/SIGUSR2 delivery. Must run on the main thread before
/// other threads spawn, so the signal mask inherited by later threads
/// already blocks both signals for the signalfd reader.
pub fn install() {
    unsafe {
        let mut set: libc::sigset_t = std::mem::zeroed();
        libc::sigemptyset(&mut set);
        libc::sigaddset(&mut set, SIGUSR1);
        libc::sigaddset(&mut set, SIGUSR2);
        if libc::pthread_sigmask(libc::SIG_BLOCK, &set, std::ptr::null_mut()) != 0 {
            log::warn!("duodeck: pthread_sigmask failed; polling signals instead");
            install_handlers();
            return;
        }
        let fd = libc::signalfd(-1, &set, libc::SFD_CLOEXEC);
        if fd < 0 {
            log::warn!("duodeck: signalfd failed; polling signals instead");
            libc::pthread_sigmask(libc::SIG_UNBLOCK, &set, std::ptr::null_mut());
            install_handlers();
            return;
        }
        let (tx, rx) = async_channel::unbounded::<VisibilitySignal>();
        let _ = SIGNAL_RX.set(rx);
        let _ = std::thread::Builder::new()
            .name("duodeck-signals".into())
            .spawn(move || {
                let mut info: libc::signalfd_siginfo = std::mem::zeroed();
                loop {
                    let n = libc::read(
                        fd,
                        &mut info as *mut _ as *mut libc::c_void,
                        std::mem::size_of::<libc::signalfd_siginfo>(),
                    );
                    if n < 0 {
                        if std::io::Error::last_os_error().raw_os_error()
                            == Some(libc::EINTR)
                        {
                            continue;
                        }
                        break;
                    }
                    if n == 0 {
                        break;
                    }
                    if let Some(sig) = signal_visibility(info.ssi_signo as i32) {
                        let _ = tx.try_send(sig);
                    }
                }
            });
    }
}

/// The signalfd channel, when the primary path is active. Cloned receivers
/// compete for messages, so call this once from the app task.
pub fn receiver() -> Option<async_channel::Receiver<VisibilitySignal>> {
    SIGNAL_RX.get().cloned()
}

/// Fallback path only: drain the handler-recorded signal, if any.
pub fn take_pending() -> Option<VisibilitySignal> {
    let signal = PENDING.swap(0, Ordering::Relaxed);
    if signal == 0 {
        None
    } else {
        signal_visibility(signal)
    }
}
