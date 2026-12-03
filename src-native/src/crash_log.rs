use std::{
    backtrace::Backtrace,
    fs::OpenOptions,
    io::Write,
    panic::{self, PanicHookInfo},
    path::PathBuf,
    time::{SystemTime, UNIX_EPOCH},
};

pub fn install() {
    let previous = panic::take_hook();
    panic::set_hook(Box::new(move |info| {
        record_panic(info);
        previous(info);
    }));
}

pub fn record_error(message: &str) {
    let ts = unix_secs();
    let entry = format!("[{ts}] launch error: {message}\n");
    append(&entry);
}

fn record_panic(info: &PanicHookInfo<'_>) {
    let ts = unix_secs();
    let payload = info
        .payload()
        .downcast_ref::<&str>()
        .copied()
        .or_else(|| info.payload().downcast_ref::<String>().map(String::as_str))
        .unwrap_or("non-string panic payload");
    let loc = info.location().map_or_else(
        || "unknown".into(),
        |l| format!("{}:{}:{}", l.file(), l.line(), l.column()),
    );
    let bt = Backtrace::force_capture();
    let entry = format!("[{ts}] PANIC at {loc}: {payload}\n{bt}\n");
    append(&entry);
}

fn unix_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

fn log_path() -> Option<PathBuf> {
    crate::data_dir::data_root()
        .ok()
        .map(|root| root.join("native-crash.log"))
}

fn append(entry: &str) {
    let Some(path) = log_path() else {
        return;
    };
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(path) {
        let _ = file.write_all(entry.as_bytes());
    }
}

#[cfg(test)]
mod tests {
    use cpui::{App, Context, Offscreen, Theme, Ui};

    struct DraftApp {
        draft: String,
    }

    impl App for DraftApp {
        fn ui(&mut self, ui: &mut Ui<'_>) {
            ui.column().w(320.0).p(8.0).children(|ui| {
                ui.textarea(&mut self.draft).multiline(4).w_fill();
            });
        }
    }

    #[test]
    fn ime_preedit_after_trailing_space_in_multiline_textarea_does_not_panic() {
        let mut app = DraftApp {
            draft: "hello ".into(),
        };
        let mut ctx = Context::new(Theme::dark());
        let mut target = Offscreen::new(400.0, 200.0, 1.0).unwrap();
        ctx.frame(&mut target, &mut app);
        ctx.input.pointer = Some((100.0, 24.0));
        (ctx.input.pressed, ctx.input.down) = (true, true);
        ctx.frame(&mut target, &mut app);
        (ctx.input.pressed, ctx.input.down, ctx.input.released) = (false, false, true);
        ctx.frame(&mut target, &mut app);
        ctx.input.released = false;
        // Caret is now at byte 6 (after trailing space), while wrapped line ends at byte 5.
        ctx.input.text.push_str("  ");
        ctx.frame(&mut target, &mut app);
        ctx.input.preedit = "nihao".into();
        ctx.input.preedit_cursor = Some((0, 5));
        ctx.frame(&mut target, &mut app);
    }
}
