use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, Ordering},
};

use cpui::{Font, Sizing, Ui};

use super::{
    terminal_keys,
    terminal_screen::{Queries, nz, paint},
};
use crate::{
    skin,
    skin_tokens::px,
    terminal::{TerminalEvent, TerminalState},
};

const ID: &str = "workspace";
const FONT: f32 = 12.0;
const ROW: f32 = 17.0;

#[derive(Default)]
pub struct Terminal {
    state: Arc<TerminalState>,
    parser: Option<Arc<Mutex<vt100::Parser<Queries>>>>,
    exited: Arc<AtomicBool>,
    size: (u16, u16),
    error: Option<String>,
}

impl Terminal {
    pub(super) fn is_exited(&self) -> bool {
        self.exited.load(Ordering::Relaxed) || self.error.is_some()
    }

    pub(super) fn restart(&mut self, ui: &Ui<'_>, cwd: &str) {
        self.close();
        self.open(ui, cwd);
    }

    pub fn view(&mut self, ui: &mut Ui<'_>, cwd: &str) {
        if cwd.is_empty() {
            ui.text("先打开项目目录。").muted();
            return;
        }
        if self.parser.is_none() && self.error.is_none() {
            self.open(ui, cwd);
        }
        if let Some(error) = &self.error {
            let err_color = skin::palette(ui.theme().is_dark()).error;
            ui.text(error)
                .text_size(px("fs-desc"))
                .text_color(err_color)
                .w_fill();
        }
        let Some(parser) = self.parser.clone() else {
            return;
        };
        let col_w = ui.text_width(Font::mono(FONT), "M").max(7.0);
        let screen = parser
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .screen()
            .clone();
        let app_cursor = screen.application_cursor();
        let blink_on = ((ui.elapsed().as_millis() / 550) % 2) == 0;
        let response = ui
            .canvas(Sizing::FILL, Sizing::FILL)
            .ime()
            .keys(terminal_keys::KEYS)
            .aria_label("终端")
            .paint(move |p| {
                let focused = p.response().focused();
                paint(p, &screen, FONT, ROW, col_w, focused, blink_on);
            });
        self.resize(response.rect(), col_w);
        if response.hovered() && ui.input().scroll != 0.0 {
            let mut parser = parser.lock().unwrap_or_else(|error| error.into_inner());
            let offset = parser.screen().scrollback();
            let delta = (ui.input().scroll / ROW).round() as isize;
            parser
                .screen_mut()
                .set_scrollback(offset.saturating_add_signed(-delta));
        }
        if response.focused() {
            let input = terminal_keys::read(ui, &response, app_cursor);
            if !input.is_empty() {
                let _ = self.state.write(ID, &input);
            }
        }
    }

    fn open(&mut self, ui: &Ui<'_>, cwd: &str) {
        let (rows, cols) = (24, 80);
        let parser = Arc::new(Mutex::new(vt100::Parser::new_with_callbacks(
            nz(rows),
            nz(cols),
            5_000,
            Queries::default(),
        )));
        let (output, exited) = (parser.clone(), self.exited.clone());
        let (state, waker) = (Arc::downgrade(&self.state), ui.waker());
        let result = self
            .state
            .open(ID.into(), Some(cwd.into()), cols, rows, move |event| {
                match event {
                    TerminalEvent::Output(bytes) => {
                        let mut output = output.lock().unwrap_or_else(|e| e.into_inner());
                        output.process(bytes);
                        let answers = std::mem::take(&mut output.callbacks_mut().0);
                        drop(output);
                        if let Some(state) = state.upgrade() {
                            for answer in answers {
                                let _ = state.write(ID, &answer);
                            }
                        }
                    }
                    TerminalEvent::Exit => exited.store(true, Ordering::Relaxed),
                }
                waker.wake();
                true
            });
        match result {
            Ok(()) => (self.parser, self.size) = (Some(parser), (rows, cols)),
            Err(error) => self.error = Some(error),
        }
    }

    fn resize(&mut self, bounds: cpui::Rect, col_w: f32) {
        if bounds.w < col_w || bounds.h < ROW {
            return;
        }
        let rows = (bounds.h / ROW).floor().clamp(2.0, 240.0) as u16;
        let cols = (bounds.w / col_w).floor().clamp(10.0, 300.0) as u16;
        if self.size == (rows, cols) || self.state.resize(ID, cols, rows).is_err() {
            return;
        }
        self.size = (rows, cols);
        if let Some(parser) = &self.parser {
            parser
                .lock()
                .unwrap_or_else(|error| error.into_inner())
                .set_size(nz(rows), nz(cols));
        }
    }

    pub fn close(&mut self) {
        self.state.close(ID);
        self.state = Arc::default();
        self.parser = None;
        self.exited = Arc::new(AtomicBool::new(false));
        self.error = None;
    }
}

impl Drop for Terminal {
    fn drop(&mut self) {
        self.close();
    }
}
