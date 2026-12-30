use std::time::{Duration, Instant};

use crate::app::Piazza;

/// Unfocused dwell before trimming non-essential UI caches in the background.
const UNFOCUSED_TRIM_DELAY: Duration = Duration::from_secs(120);
/// Minimum interval between OS working-set trims to avoid page-fault thrashing.
const WORKING_SET_COOLDOWN: Duration = Duration::from_secs(10);
/// Poll interval while finished background chats are waiting out their idle grace.
const BG_POOL_POLL_INTERVAL: Duration = Duration::from_secs(2);

#[derive(Default)]
pub(crate) struct IdleMemory {
    was_minimized: bool,
    unfocused_since: Option<Instant>,
    trimmed_for_background: bool,
    last_ws_trim: Option<Instant>,
}

/// Asks Windows to release cold/freed pages from the process working set.
/// No-op on macOS and other platforms where purgeable surfaces are OS-managed.
#[cfg(target_os = "windows")]
pub(crate) fn trim_process_working_set() {
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, SetProcessWorkingSetSize};
    // SAFETY: Passing `usize::MAX` (`(SIZE_T)-1`) for both min and max is the documented Win32
    // convention telling the memory manager to trim as many pages as possible from the current
    // process working set without altering working-set quotas.
    unsafe {
        let _ = SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX);
    }
}

#[cfg(not(target_os = "windows"))]
pub(crate) fn trim_process_working_set() {}

impl Piazza {
    /// Periodic low-frequency maintenance driven by `cpui::App::idle_tick` (runs even while
    /// minimized or occluded, with zero polling when idle).
    pub(crate) fn run_idle_tick(&mut self, minimized: bool, focused: bool) -> Option<Duration> {
        let now = Instant::now();
        let mut next: Option<Duration> = None;
        let mut schedule = |delay: Duration| {
            next = Some(next.map_or(delay, |cur| cur.min(delay)));
        };

        // Drain completed worker events while minimized so finished turns can settle and sleep.
        if minimized {
            let _ = self.chat.poll();
        }
        let _ = self.bg_chats.poll();
        self.panel.poll_all();
        if self.bg_chats.has_entries() || self.panel.has_pending_work() {
            schedule(BG_POOL_POLL_INTERVAL);
        }

        let (slept, sleep_next) = self.chat.check_idle_sleep(now, minimized, focused);
        if let Some(delay) = sleep_next {
            schedule(delay);
        }

        let entered_minimized = minimized && !self.idle_mem.was_minimized;
        self.idle_mem.was_minimized = minimized;

        let mut should_trim = slept || entered_minimized;
        if focused && !minimized {
            self.idle_mem.unfocused_since = None;
            self.idle_mem.trimmed_for_background = false;
        } else if minimized {
            self.idle_mem.trimmed_for_background = true;
        } else if !self.idle_mem.trimmed_for_background {
            let since = *self.idle_mem.unfocused_since.get_or_insert(now);
            let elapsed = now.saturating_duration_since(since);
            if elapsed >= UNFOCUSED_TRIM_DELAY {
                self.idle_mem.trimmed_for_background = true;
                should_trim = true;
            } else {
                schedule(UNFOCUSED_TRIM_DELAY - elapsed);
            }
        }

        let trim_ws = slept || entered_minimized;
        if should_trim {
            self.trim_idle_caches(minimized, trim_ws, now);
        }

        next
    }

    fn trim_idle_caches(&mut self, drop_timeline: bool, trim_ws: bool, now: Instant) {
        crate::welcome::sprites::trim_idle();
        crate::markdown_media::trim_cache();
        crate::chat_ui::trim_caches();
        self.chat.history_images.trim_idle();
        self.bg_chats.views.trim_for_idle();
        if drop_timeline {
            self.chat.timeline_content = None;
        }
        let allow_ws_trim = trim_ws
            && self
                .idle_mem
                .last_ws_trim
                .is_none_or(|last| now.saturating_duration_since(last) >= WORKING_SET_COOLDOWN);
        if allow_ws_trim {
            self.idle_mem.last_ws_trim = Some(now);
            trim_process_working_set();
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use cpui::Waker;
    use serde_json::json;

    use crate::{app::Piazza, protocol::Model, worker::Worker};

    fn test_model(id: &str) -> Model {
        serde_json::from_value(json!({"provider": "p", "id": id})).unwrap()
    }

    #[test]
    fn idle_tick_schedules_unfocused_trim_and_sleeps_idle_worker() {
        let mut app = Piazza::new();
        let (worker, _inbox) = Worker::recording();
        let model = test_model("m1");
        app.chat.worker = Some(worker);
        app.chat.connected = true;
        app.chat.waker = Some(Waker::new(|| {}));
        app.chat.cwd = ".".into();
        app.chat.model = Some(model.clone());
        app.chat.model_choice = Some(model);
        app.chat.last_activity = Some(Instant::now() - Duration::from_secs(600));

        // Minimized with idle worker past threshold: sleeps worker immediately and stops waking.
        let next = app.run_idle_tick(true, false);
        assert!(app.chat.sleeping);
        assert!(!app.chat.has_worker());
        assert_eq!(next, None);
    }

    #[test]
    fn idle_tick_schedules_unfocused_cache_trim_before_sleeping() {
        let mut app = Piazza::new();
        let next = app.run_idle_tick(false, false);
        let delay = next.expect("unfocused trim delay should be scheduled");
        assert!(delay <= Duration::from_secs(120));

        // Returning focus cancels unfocused trim timer and returns None when no worker is active.
        let focused_next = app.run_idle_tick(false, true);
        assert_eq!(focused_next, None);
    }
}
