use std::num::NonZeroU16;

use cpui::{Color, Font, Painter, Rect};

use crate::skin;

#[derive(Default)]
pub struct Queries(pub Vec<String>);

impl vt100::Callbacks for Queries {
    fn unhandled_csi(
        &mut self,
        screen: &mut vt100::Screen,
        i1: Option<u8>,
        _: Option<u8>,
        params: &[&[u16]],
        command: char,
    ) {
        match (i1, params.first().and_then(|value| value.first()), command) {
            (None, Some(6), 'n') => {
                let (row, col) = screen.cursor_position();
                self.0.push(format!("\x1b[{};{}R", row + 1, col + 1));
            }
            (None, Some(5), 'n') => self.0.push("\x1b[0n".into()),
            (None, _, 'c') => self.0.push("\x1b[?1;2c".into()),
            _ => {}
        }
    }
}

pub fn nz(value: u16) -> NonZeroU16 {
    NonZeroU16::new(value).unwrap_or(NonZeroU16::MIN)
}

pub fn paint(
    p: &mut Painter<'_>,
    screen: &vt100::Screen,
    size: f32,
    row_h: f32,
    col_w: f32,
    focused: bool,
    blink_on: bool,
) {
    let dark = p.theme().is_dark();
    let palette = skin::palette(dark);
    let (default_fg, default_bg) = (palette.primary, palette.canvas);
    let font = Font::mono(size);
    let (rows, cols) = screen.size();
    for row in 0..rows.get() {
        for col in 0..cols.get() {
            let Some(cell) = screen.cell(row, col) else {
                continue;
            };
            if cell.is_wide_continuation() {
                continue;
            }
            let (mut fg, mut bg) = (
                color(cell.fgcolor(), default_fg, dark),
                color(cell.bgcolor(), default_bg, dark),
            );
            if cell.inverse() {
                std::mem::swap(&mut fg, &mut bg);
            }
            let x = col as f32 * col_w;
            let y = row as f32 * row_h;
            let w = if cell.is_wide() { col_w * 2.0 } else { col_w };
            if bg != default_bg {
                p.rect(Rect::new(x, y, w, row_h), bg);
            }
            if !cell.contents().is_empty() {
                p.text(font, (x, y + 1.0), cell.contents(), fg);
            }
        }
    }
    if !screen.hide_cursor() && screen.scrollback() == 0 {
        let (row, col) = screen.cursor_position();
        let (x, y) = (col as f32 * col_w, row as f32 * row_h);
        if focused && blink_on {
            p.rect(Rect::new(x, y + 1.0, 2.0, row_h - 2.0), default_fg);
        } else if !focused {
            p.rect(
                Rect::new(x, y + 1.0, 1.5, row_h - 2.0),
                default_fg.alpha(0.35),
            );
        }
        p.ime_caret(Rect::new(x, y, col_w, row_h));
        if let Some(preedit) = p.ime().map(|ime| ime.preedit().to_owned())
            && !preedit.is_empty()
        {
            p.text(font, (x, y + 1.0), preedit, default_fg);
        }
    }
}

fn color(value: vt100::Color, default: Color, dark: bool) -> Color {
    const DARK_ANSI: [u32; 16] = [
        0x1d1d1d, 0xcd3131, 0x0dbc79, 0xe5e510, 0x3b8eea, 0xbc3fbc, 0x11a8cd, 0xe5e5e5, 0x666666,
        0xf14c4c, 0x23d18b, 0xf5f543, 0x5aa7ff, 0xd670d6, 0x29b8db, 0xffffff,
    ];
    const LIGHT_ANSI: [u32; 16] = [
        0x1d1d1d, 0xc42b1c, 0x0f7b0f, 0x9d5d00, 0x005fb8, 0x881798, 0x00788c, 0x5c5c5c, 0x767676,
        0xd13438, 0x10893e, 0xb86e00, 0x0078d4, 0xb4009e, 0x0099bc, 0x2b2b2b,
    ];
    match value {
        vt100::Color::Default => default,
        vt100::Color::Rgb(r, g, b) => rgb(r, g, b),
        vt100::Color::Idx(index @ 0..=15) => {
            Color::hex(if dark { DARK_ANSI } else { LIGHT_ANSI }[index as usize])
        }
        vt100::Color::Idx(index @ 16..=231) => {
            let n = index - 16;
            let level = |c| if c == 0 { 0 } else { 55 + c * 40 };
            rgb(level(n / 36), level(n / 6 % 6), level(n % 6))
        }
        vt100::Color::Idx(index) => {
            let v = 8 + (index - 232) * 10;
            rgb(v, v, v)
        }
    }
}

fn rgb(r: u8, g: u8, b: u8) -> Color {
    Color::hex((u32::from(r) << 16) | (u32::from(g) << 8) | u32::from(b))
}
