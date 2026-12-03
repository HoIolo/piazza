use cpui::{Key, Response, Ui};

pub const KEYS: &[Key] = &[
    Key::Enter,
    Key::Backspace,
    Key::Delete,
    Key::Tab,
    Key::Escape,
    Key::Up,
    Key::Down,
    Key::Left,
    Key::Right,
    Key::Home,
    Key::End,
    Key::PageUp,
    Key::PageDown,
    Key::Copy,
    Key::SelectAll,
    Key::Cut,
    Key::F1,
    Key::F2,
    Key::F3,
    Key::F4,
    Key::F5,
    Key::F6,
    Key::F7,
    Key::F8,
    Key::F9,
    Key::F10,
    Key::F11,
    Key::F12,
];

pub fn read(ui: &Ui<'_>, response: &Response, application: bool) -> String {
    let mut input = String::new();
    for key in KEYS {
        if ui.key_pressed_on(response, *key) {
            input.push_str(sequence(*key, application, ui.input().shift));
        }
    }
    if let Some(ime) = ui.ime_on(response) {
        input.push_str(&ime.text().replace("\r\n", "\r").replace('\n', "\r"));
    }
    input
}

fn sequence(key: Key, application: bool, shift: bool) -> &'static str {
    match key {
        Key::Enter => "\r",
        Key::Backspace => "\x7f",
        Key::Delete => "\x1b[3~",
        Key::Tab if shift => "\x1b[Z",
        Key::Tab => "\t",
        Key::Escape => "\x1b",
        Key::Up if application => "\x1bOA",
        Key::Down if application => "\x1bOB",
        Key::Right if application => "\x1bOC",
        Key::Left if application => "\x1bOD",
        Key::Up => "\x1b[A",
        Key::Down => "\x1b[B",
        Key::Right => "\x1b[C",
        Key::Left => "\x1b[D",
        Key::Home => "\x1b[H",
        Key::End => "\x1b[F",
        Key::PageUp => "\x1b[5~",
        Key::PageDown => "\x1b[6~",
        Key::Copy => "\x03",
        Key::SelectAll => "\x01",
        Key::Cut => "\x18",
        Key::F1 => "\x1bOP",
        Key::F2 => "\x1bOQ",
        Key::F3 => "\x1bOR",
        Key::F4 => "\x1bOS",
        Key::F5 => "\x1b[15~",
        Key::F6 => "\x1b[17~",
        Key::F7 => "\x1b[18~",
        Key::F8 => "\x1b[19~",
        Key::F9 => "\x1b[20~",
        Key::F10 => "\x1b[21~",
        Key::F11 => "\x1b[23~",
        Key::F12 => "\x1b[24~",
        _ => "",
    }
}
