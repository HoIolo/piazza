use cpui::{Color, CursorIcon, Font, FontWeight, Ui};

use crate::{
    chat_ui::motion::ease,
    markdown_fade::FadeWindow,
    markdown_link_menu::{self, InlineAction},
    skin,
    skin_tokens::motion_factor,
};

pub const MD_LINE_HEIGHT: f32 = if cfg!(windows) { 1.65 } else { 1.68 };

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub struct InlineStyle {
    pub strong: bool,
    pub italic: bool,
    pub strike: bool,
}

#[derive(Clone)]
pub enum InlineSpan {
    Text {
        text: String,
        style: InlineStyle,
    },
    Code(String),
    Link {
        label: String,
        url: String,
        style: InlineStyle,
    },
}

impl InlineSpan {
    pub fn plain(&self) -> &str {
        match self {
            Self::Text { text, .. } => text,
            Self::Code(code) => code,
            Self::Link { label, .. } => label,
        }
    }

    pub fn is_plain_text(&self) -> bool {
        matches!(
            self,
            Self::Text {
                style: InlineStyle {
                    strong: false,
                    italic: false,
                    strike: false,
                },
                ..
            }
        )
    }
}

pub fn spans_char_len(spans: &[InlineSpan]) -> usize {
    if spans.iter().all(InlineSpan::is_plain_text) {
        return join_plain(spans)
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .map(|l| l.chars().count())
            .sum();
    }
    spans.iter().map(|s| s.plain().chars().count()).sum()
}

pub fn render_inline(
    ui: &mut Ui<'_>,
    spans: &[InlineSpan],
    size: f32,
    base_color: Color,
    max_w: f32,
    fade: Option<FadeWindow>,
    cwd: &str,
) -> Option<InlineAction> {
    render_inline_styled(
        ui,
        spans,
        size,
        base_color,
        FontWeight::NORMAL,
        max_w,
        fade,
        cwd,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn render_inline_styled(
    ui: &mut Ui<'_>,
    spans: &[InlineSpan],
    size: f32,
    base_color: Color,
    base_weight: FontWeight,
    max_w: f32,
    fade: Option<FadeWindow>,
    cwd: &str,
) -> Option<InlineAction> {
    if spans.is_empty() {
        return None;
    }
    if spans.iter().all(InlineSpan::is_plain_text) {
        let joined = join_plain(spans);
        let mut offset = 0usize;
        for line in joined.lines().map(str::trim).filter(|l| !l.is_empty()) {
            let len = line.chars().count();
            let el = ui
                .text(line)
                .text_size(size)
                .line_height(MD_LINE_HEIGHT)
                .text_color(base_color)
                .w_fill()
                .selectable();
            let el = apply_weight(el, base_weight);
            if let Some(tf) = fade.and_then(|f| f.slice(offset, len)) {
                el.text_fade(tf);
            }
            offset += len;
        }
        return None;
    }

    let max_w = (max_w - 2.0).max(60.0);
    let lines = layout_lines(ui, spans, size, base_weight, max_w);
    let dark = ui.theme().is_dark();
    let colors = skin::palette(dark);
    let strong_color = if dark {
        colors.primary.mix(Color::hex(0xffffff), 0.45)
    } else {
        colors.primary.mix(Color::hex(0x11151d), 0.36)
    };
    let code_bg = if dark {
        Color::hex(0xffffff).alpha(0.075)
    } else {
        Color::hex(0xf2f4f8)
    };
    let code_border = if dark {
        Color::hex(0xffffff).alpha(0.10)
    } else {
        Color::hex(0x0f172a).alpha(0.08)
    };
    let code_fg = if dark {
        Color::hex(0xe4e9f2)
    } else {
        Color::hex(0x2f3744)
    };
    let link_hover_color = if dark {
        colors.blue_link.mix(Color::hex(0xffffff), 0.22)
    } else {
        colors.blue_link.mix(Color::hex(0x003d7a), 0.22)
    };
    let path_hover_bg = if dark {
        colors.blue_link.alpha(0.16)
    } else {
        colors.blue_link.alpha(0.09)
    };
    let path_hover_border = if dark {
        colors.blue_link.alpha(0.38)
    } else {
        colors.blue_link.alpha(0.28)
    };
    let line_h = (size * MD_LINE_HEIGHT).round();
    let mono = Font::mono((size - 1.5).max(11.5));
    let last_idx = lines.len().saturating_sub(1);
    let prev_hovered_link: Option<usize> = ui.local("md-link-grp-hov", || None);
    let mut next_hovered_link: Option<usize> = None;

    let mut action = None;
    ui.column().w_fill().min_w(0.0).gap(0.0).children(|ui| {
        for (li, line) in lines.iter().enumerate() {
            let row = ui.row().w_fill().gap(0.0).items_baseline();
            let row = if li < last_idx { row.min_h(line_h) } else { row };
            row.children(|ui| {
                    for (ri, run) in line.iter().enumerate() {
                        match run {
                            LineRun::Text {
                                text,
                                style,
                                url,
                                link_id,
                                offset,
                                len,
                            } => {
                                let weight = effective_weight(base_weight, style.strong);
                                let strong = style.strong || base_weight.0 >= FontWeight::MEDIUM.0;
                                let group_hover = link_id.map_or(0.0, |lid| {
                                    ui.animate_curve(
                                        ("md-link-grp", lid),
                                        f32::from(prev_hovered_link == Some(lid)),
                                        motion_factor("dur-fast"),
                                        ease,
                                    )
                                });
                                let color = if url.is_some() {
                                    colors.blue_link.mix(link_hover_color, group_hover)
                                } else if style.strike {
                                    colors.tertiary
                                } else if style.strong {
                                    strong_color
                                } else if strong {
                                    base_color
                                } else if style.italic {
                                    base_color.mix(colors.secondary, 0.18)
                                } else {
                                    base_color
                                };
                                let mut el = apply_weight(
                                    ui.text(text)
                                        .text_size(size)
                                        .text_color(color)
                                        .no_shrink()
                                        .selectable(),
                                    weight,
                                );
                                if style.italic {
                                    el = el.italic();
                                }
                                if style.strike {
                                    el = el.strikethrough();
                                }
                                if let Some(dest) = url {
                                    el = el
                                        .underline_alpha(group_hover)
                                        .hover_underline()
                                        .hover_color(link_hover_color)
                                        .hover_cursor(CursorIcon::Pointer);
                                    let resp = match fade.and_then(|f| f.slice(*offset, *len)) {
                                        Some(tf) => el.text_fade(tf).response(),
                                        None => el.response(),
                                    };
                                    if resp.hovered() {
                                        next_hovered_link = *link_id;
                                    }
                                    if let Some(menu_act) =
                                        markdown_link_menu::link_context_menu(ui, &resp, dest, cwd)
                                    {
                                        action = Some(menu_act);
                                    }
                                    if resp.clicked() && !ui.has_text_selection() {
                                        action = Some(InlineAction::OpenLink(dest.clone()));
                                    }
                                } else if let Some(tf) = fade.and_then(|f| f.slice(*offset, *len)) {
                                    el.text_fade(tf);
                                }
                            }
                            LineRun::Code { code, offset, len } => {
                                let pad_l = need_left_pad(line, ri);
                                let pad_r = need_right_pad(line, ri);
                                let pill_a = fade.map_or(1.0, |f| {
                                    f.element_opacity(*offset as f32 + *len as f32 * 0.5)
                                });
                                let tf = fade.and_then(|f| f.slice(*offset, *len));
                                let is_local_path = ui.local_mut(
                                    ("md-code-local", *offset),
                                    || (String::new(), String::new(), false),
                                    |cached| {
                                        if cached.0 != cwd || cached.1 != *code {
                                            cached.0.clear();
                                            cached.0.push_str(cwd);
                                            cached.1.clear();
                                            cached.1.push_str(code);
                                            cached.2 =
                                                markdown_link_menu::is_existing_local_code(code, cwd);
                                        }
                                        cached.2
                                    },
                                );
                                let too_wide = ui.text_width(mono, code) + 14.0 + pad_l + pad_r > max_w;
                                let outer = ui.row().pl(pad_l).pr(pad_r).items_baseline();
                                let outer = if too_wide { outer.max_w(max_w) } else { outer };
                                outer.children(|ui| {
                                    let pill = ui
                                        .row()
                                        .px(5.5)
                                        .py(0.5)
                                        .rounded(5.5)
                                        .border(1, code_border.alpha(code_border.a * pill_a))
                                        .bg(code_bg.alpha(code_bg.a * pill_a))
                                        .when(is_local_path, |c| {
                                            c.hover(|s| {
                                                s.bg(path_hover_bg)
                                                    .border(1, path_hover_border)
                                            })
                                        });
                                    let inner_max = (max_w - pad_l - pad_r - 13.0).max(28.0);
                                    let pill = if too_wide {
                                        pill.max_w((max_w - pad_l - pad_r).max(40.0))
                                    } else {
                                        pill
                                    };
                                    let (text_resp, pill_resp) =
                                        pill.children_with_response(|ui| {
                                            let el = ui
                                                .text(code)
                                                .mono()
                                                .text_size((size - 1.5).max(11.5))
                                                .text_color(code_fg)
                                                .selectable()
                                                .when(is_local_path, |t| {
                                                    t.hover_underline()
                                                        .hover_color(colors.blue_link)
                                                        .hover_cursor(CursorIcon::Pointer)
                                                });
                                            let el = if too_wide {
                                                el.w(inner_max)
                                            } else {
                                                el.no_shrink()
                                            };
                                            match tf {
                                                Some(tf) => el.text_fade(tf).response(),
                                                None => el.response(),
                                            }
                                        });
                                    if is_local_path && (pill_resp.hovered() || text_resp.hovered())
                                    {
                                        ui.set_cursor(CursorIcon::Pointer);
                                    }
                                    if pill_resp.secondary_clicked() && !text_resp.secondary_clicked()
                                    {
                                        ui.open_context_menu(&text_resp);
                                    }
                                    if let Some(menu_act) = markdown_link_menu::code_context_menu(
                                        ui,
                                        &text_resp,
                                        code,
                                        cwd,
                                    ) {
                                        action = Some(menu_act);
                                    }
                                    if is_local_path
                                        && (text_resp.clicked() || pill_resp.clicked())
                                        && !ui.has_text_selection()
                                    {
                                        action =
                                            Some(InlineAction::OpenLink(code.trim().to_owned()));
                                    }
                                });
                            }
                        }
                    }
                });
        }
    });
    if next_hovered_link != prev_hovered_link {
        ui.local_mut("md-link-grp-hov", || None, |h| *h = next_hovered_link);
        ui.request_repaint();
    }
    action
}

enum LineRun {
    Text {
        text: String,
        style: InlineStyle,
        url: Option<String>,
        link_id: Option<usize>,
        offset: usize,
        len: usize,
    },
    Code {
        code: String,
        offset: usize,
        len: usize,
    },
}

fn effective_weight(base: FontWeight, strong: bool) -> FontWeight {
    if strong {
        FontWeight::SEMIBOLD
    } else {
        base
    }
}

fn apply_weight<'a, 'b>(
    el: cpui::Element<'a, 'b, cpui::Text>,
    weight: FontWeight,
) -> cpui::Element<'a, 'b, cpui::Text> {
    if weight.0 >= FontWeight::SEMIBOLD.0 {
        el.font_semibold()
    } else if weight.0 >= FontWeight::MEDIUM.0 {
        el.font_medium()
    } else {
        el
    }
}

fn font_for(size: f32, style: InlineStyle, base_weight: FontWeight) -> Font {
    let weight = effective_weight(base_weight, style.strong);
    let mut f = Font::ui(size);
    if weight.0 != FontWeight::NORMAL.0 {
        f = f.weight(weight);
    }
    if style.italic {
        f = f.italic();
    }
    f
}

fn layout_lines(
    ui: &Ui<'_>,
    spans: &[InlineSpan],
    size: f32,
    base_weight: FontWeight,
    max_w: f32,
) -> Vec<Vec<LineRun>> {
    let mut lines: Vec<Vec<LineRun>> = vec![Vec::new()];
    let mut used = 0.0f32;
    let mut char_offset = 0usize;
    let mono = Font::mono((size - 1.5).max(11.5));

    for (span_idx, span) in spans.iter().enumerate() {
        match span {
            InlineSpan::Code(code) => {
                let len = code.chars().count();
                let w = ui.text_width(mono, code) + 14.0 + 6.0;
                if used > 0.0 && used + w > max_w {
                    lines.push(Vec::new());
                    used = 0.0;
                }
                lines.last_mut().unwrap().push(LineRun::Code {
                    code: code.clone(),
                    offset: char_offset,
                    len,
                });
                used += w;
                char_offset += len;
            }
            InlineSpan::Text { text, style } => {
                pack_text(
                    ui,
                    text,
                    *style,
                    None,
                    None,
                    font_for(size, *style, base_weight),
                    max_w,
                    &mut lines,
                    &mut used,
                    &mut char_offset,
                );
            }
            InlineSpan::Link { label, url, style } => {
                pack_text(
                    ui,
                    label,
                    *style,
                    Some(url.as_str()),
                    Some(span_idx),
                    font_for(size, *style, base_weight),
                    max_w,
                    &mut lines,
                    &mut used,
                    &mut char_offset,
                );
            }
        }
    }
    for line in &mut lines {
        trim_line_end(line);
    }
    lines.retain(|l| !l.is_empty());
    lines
}

#[allow(clippy::too_many_arguments)]
fn pack_text(
    ui: &Ui<'_>,
    text: &str,
    style: InlineStyle,
    url: Option<&str>,
    link_id: Option<usize>,
    font: Font,
    max_w: f32,
    lines: &mut Vec<Vec<LineRun>>,
    used: &mut f32,
    char_offset: &mut usize,
) {
    let mut units = split_inline_units(text).into_iter().peekable();
    while let Some(unit) = units.next() {
        if unit == "\n" {
            *char_offset += 1;
            if !lines.last().unwrap().is_empty() {
                lines.push(Vec::new());
                *used = 0.0;
            }
            continue;
        }
        let unit_chars = unit.chars().count();
        if *used == 0.0 && unit.chars().all(|c| c == ' ') {
            *char_offset += unit_chars;
            continue;
        }
        let visible = unit.trim_end_matches(' ');
        let vis_w = ui.text_width(font, visible);
        let full_w = ui.text_width(font, unit);
        if *used > 0.0 && *used + vis_w > max_w {
            lines.push(Vec::new());
            *used = 0.0;
            if visible.is_empty() {
                *char_offset += unit_chars;
                continue;
            }
        }
        if *used == 0.0 && vis_w > max_w && unit_chars > 1 {
            let mut sub_off = *char_offset;
            for ch in unit.chars() {
                let mut buf = [0u8; 4];
                let s = ch.encode_utf8(&mut buf);
                let cw = ui.text_width(font, s);
                if *used > 0.0 && *used + cw > max_w {
                    lines.push(Vec::new());
                    *used = 0.0;
                }
                push_run(lines.last_mut().unwrap(), s, style, url, link_id, sub_off, 1);
                *used += cw;
                sub_off += 1;
            }
            *char_offset = sub_off;
            continue;
        }
        push_run(
            lines.last_mut().unwrap(),
            unit,
            style,
            url,
            link_id,
            *char_offset,
            unit_chars,
        );
        *used += full_w;
        *char_offset += unit_chars;
    }
}

fn push_run(
    line: &mut Vec<LineRun>,
    piece: &str,
    style: InlineStyle,
    url: Option<&str>,
    link_id: Option<usize>,
    offset: usize,
    len: usize,
) {
    if let Some(LineRun::Text {
        text,
        style: prev_style,
        url: prev_url,
        link_id: prev_lid,
        offset: prev_off,
        len: prev_len,
    }) = line.last_mut()
        && *prev_style == style
        && prev_url.as_deref() == url
        && *prev_lid == link_id
        && *prev_off + *prev_len == offset
    {
        text.push_str(piece);
        *prev_len += len;
        return;
    }
    line.push(LineRun::Text {
        text: piece.to_owned(),
        style,
        url: url.map(str::to_owned),
        link_id,
        offset,
        len,
    });
}

fn trim_line_end(line: &mut Vec<LineRun>) {
    while let Some(LineRun::Text { text, len, .. }) = line.last_mut() {
        let trimmed = text.trim_end_matches(' ');
        if trimmed.len() == text.len() {
            break;
        }
        let dropped = text[trimmed.len()..].chars().count();
        text.truncate(trimmed.len());
        *len = len.saturating_sub(dropped);
        if text.is_empty() {
            line.pop();
        } else {
            break;
        }
    }
}

fn need_left_pad(line: &[LineRun], idx: usize) -> f32 {
    if idx == 0 {
        return 0.0;
    }
    match &line[idx - 1] {
        LineRun::Code { .. } => 4.0,
        LineRun::Text { text, .. } => {
            let last = text.chars().next_back();
            if last.is_none_or(|c| c == ' ' || is_open_punct(c)) {
                0.0
            } else {
                3.0
            }
        }
    }
}

fn need_right_pad(line: &[LineRun], idx: usize) -> f32 {
    let Some(next) = line.get(idx + 1) else {
        return 0.0;
    };
    match next {
        LineRun::Code { .. } => 0.0,
        LineRun::Text { text, .. } => {
            let first = text.chars().next();
            if first.is_none_or(|c| c == ' ' || is_close_punct(c)) {
                0.0
            } else {
                3.0
            }
        }
    }
}

fn split_inline_units(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut iter = text.char_indices().peekable();
    while let Some((start, ch)) = iter.next() {
        if ch == '\n' {
            out.push(&text[start..start + 1]);
            continue;
        }
        let mut end = start + ch.len_utf8();
        if is_open_punct(ch) {
            if let Some(&(ns, nc)) = iter.peek()
                && nc != '\n'
            {
                end = ns + nc.len_utf8();
                iter.next();
                if is_latin_word(nc) {
                    while let Some(&(ws, wc)) = iter.peek() {
                        if !is_latin_word(wc) {
                            break;
                        }
                        end = ws + wc.len_utf8();
                        iter.next();
                    }
                }
            }
        } else if ch == ' ' {
            while let Some(&(ns, nc)) = iter.peek() {
                if nc != ' ' {
                    break;
                }
                end = ns + 1;
                iter.next();
            }
            out.push(&text[start..end]);
            continue;
        } else if is_latin_word(ch) {
            while let Some(&(ns, nc)) = iter.peek() {
                if !is_latin_word(nc) {
                    break;
                }
                end = ns + nc.len_utf8();
                iter.next();
            }
        }
        while let Some(&(ns, nc)) = iter.peek() {
            if is_close_punct(nc) || nc == ' ' {
                end = ns + nc.len_utf8();
                iter.next();
                if nc == ' ' {
                    break;
                }
            } else {
                break;
            }
        }
        out.push(&text[start..end]);
    }
    out
}

fn is_latin_word(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '\'' | '/' | '.')
}

fn is_open_punct(c: char) -> bool {
    matches!(c, '(' | '[' | '{' | '（' | '【' | '《' | '「' | '『' | '“' | '‘')
}

fn is_close_punct(c: char) -> bool {
    matches!(
        c,
        ',' | '.' | ';' | ':' | '!' | '?' | ')' | ']' | '}' | '，' | '。' | '、' | '；' | '：'
            | '！' | '？' | '）' | '】' | '》' | '」' | '』' | '”' | '’' | '…' | '—'
    )
}

fn join_plain(spans: &[InlineSpan]) -> String {
    spans.iter().map(InlineSpan::plain).collect()
}
