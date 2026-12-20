//! Wake the Windows event loop at composition boundaries without blocking input.
#![allow(unsafe_code)]
use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver},
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};
use winit::window::Window;

#[link(name = "dwmapi")]
unsafe extern "system" {
    fn DwmFlush() -> i32;
}

pub(super) struct Clock {
    running: bool,
    commands: mpsc::Sender<bool>,
    worker: JoinHandle<()>,
    failed: Arc<AtomicBool>,
}

impl Clock {
    pub(super) fn new(window: &Arc<Window>) -> Option<Self> {
        let weak = Arc::downgrade(window);
        let failed = Arc::new(AtomicBool::new(false));
        let fallback = failed.clone();
        let (commands, receiver) = mpsc::channel();
        let worker = thread::Builder::new()
            .name("cpui-display".into())
            .spawn(move || {
                run(receiver, &fallback, || {
                    if let Some(window) = weak.upgrade() {
                        window.request_redraw();
                    }
                })
            })
            .ok()?;
        Some(Self {
            running: false,
            commands,
            worker,
            failed,
        })
    }

    pub(super) fn available(&self) -> bool {
        !self.failed.load(Ordering::Acquire) && !self.worker.is_finished()
    }

    pub(super) fn set_running(&mut self, running: bool) {
        if running != self.running {
            self.running = running;
            let _ = self.commands.send(running);
        }
    }
}

fn run(receiver: Receiver<bool>, fallback: &AtomicBool, tick: impl Fn()) {
    let mut early = 0;
    while let Ok(start) = receiver.recv() {
        if !start {
            continue;
        }
        loop {
            let before = Instant::now();
            // SAFETY: DwmFlush takes no arguments and has no thread affinity.
            let failed = unsafe { DwmFlush() } < 0;
            if before.elapsed() < Duration::from_millis(1) {
                early += 1;
            } else {
                early = 0;
            }
            // Disabled composition or a non-blocking remote driver: return to the
            // timer path. Wake once more so the UI notices the clock is gone.
            if failed || early >= 4 {
                fallback.store(true, Ordering::Release);
                tick();
                return;
            }
            match receiver.try_recv() {
                Ok(false) => break,
                Err(mpsc::TryRecvError::Disconnected) => return,
                _ => tick(),
            }
        }
    }
}
