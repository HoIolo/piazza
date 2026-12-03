use cpui::{CursorIcon, IconName, Ui};

use crate::{
    skin,
    skin_tokens::px,
    workspace::{Terminal, basename_or},
};

struct Tab {
    id: u64,
    cwd: String,
    term: Terminal,
}

#[derive(Default)]
pub struct BottomTerminal {
    tabs: Vec<Tab>,
    active: usize,
    next_id: u64,
}

impl BottomTerminal {
    pub fn ensure_tab(&mut self, cwd: &str) {
        if self.tabs.is_empty() {
            self.add_tab(cwd);
        }
    }

    pub fn add_tab(&mut self, cwd: &str) {
        self.next_id += 1;
        self.tabs.push(Tab {
            id: self.next_id,
            cwd: cwd.to_owned(),
            term: Terminal::default(),
        });
        self.active = self.tabs.len() - 1;
    }

    pub fn close_tab(&mut self, index: usize) -> bool {
        if index < self.tabs.len() {
            self.tabs.remove(index);
            if self.active >= self.tabs.len() {
                self.active = self.tabs.len().saturating_sub(1);
            }
        }
        self.tabs.is_empty()
    }

    pub fn body(&mut self, ui: &mut Ui<'_>) {
        if let Some(tab) = self.tabs.get_mut(self.active) {
            ui.key(tab.id, |ui| tab.term.view(ui, &tab.cwd));
        }
    }

    /// Renders React's `.tabBar`: active/hover pills + `+` new tab + right `×` close panel.
    /// Returns `true` when the panel itself should close.
    pub fn tab_bar(&mut self, ui: &mut Ui<'_>, cwd: &str) -> bool {
        let colors = skin::palette(ui.theme().is_dark());
        let (mut select, mut close_idx, mut add, mut close_panel) = (None, None, false, false);
        ui.row()
            .w_fill()
            .px(px("sp-3"))
            .py(px("sp-2"))
            .gap(px("sp-1"))
            .items_center()
            .children(|ui| {
                for (i, tab) in self.tabs.iter().enumerate() {
                    let active = i == self.active;
                    let label = basename_or(&tab.cwd, "shell");
                    ui.row()
                        .h(28.0)
                        .pl(px("sp-2"))
                        .pr(2.0)
                        .gap(px("sp-1"))
                        .items_center()
                        .rounded(px("r-item"))
                        .when(active, |r| r.bg(colors.hover))
                        .hover(|s| s.bg(colors.hover))
                        .children(|ui| {
                            let (_, pick) = ui
                                .row()
                                .h_fill()
                                .max_w(184.0)
                                .gap(px("sp-2"))
                                .items_center()
                                .children_with_response(|ui| {
                                    ui.icon(IconName::Terminal)
                                        .size(14)
                                        .text_color(colors.secondary)
                                        .passive();
                                    ui.text(label)
                                        .text_size(px("fs-desc"))
                                        .text_color(colors.primary)
                                        .truncate();
                                });
                            if pick.hovered() {
                                ui.set_cursor(CursorIcon::Pointer);
                            }
                            if pick.clicked() {
                                select = Some(i);
                            }
                            if icon_btn(ui, IconName::Close, 13) {
                                close_idx = Some(i);
                            }
                        });
                }
                add = icon_btn(ui, IconName::Plus, 15);
                ui.spacer();
                close_panel = icon_btn(ui, IconName::Close, 15);
            });
        if let Some(i) = select {
            self.active = i;
        }
        if let Some(i) = close_idx
            && self.close_tab(i)
        {
            close_panel = true;
        }
        if add {
            self.add_tab(cwd);
        }
        close_panel
    }
}

fn icon_btn(ui: &mut Ui<'_>, icon: IconName, size: u32) -> bool {
    let colors = skin::palette(ui.theme().is_dark());
    let (_, resp) = ui
        .row()
        .size(24.0, 24.0)
        .center()
        .rounded(6.0)
        .hover(|s| s.bg(colors.selected))
        .children_with_response(|ui| {
            ui.icon(icon)
                .size(size)
                .text_color(colors.tertiary)
                .passive();
        });
    if resp.hovered() {
        ui.set_cursor(CursorIcon::Pointer);
    }
    resp.clicked()
}
