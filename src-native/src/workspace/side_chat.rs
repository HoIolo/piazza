use cpui::{Align, CursorIcon, IconName, Ui};
use serde_json::json;

use crate::{chat::Chat, chat_ui::dialog_card, composer, skin, skin_tokens::px, timeline};

pub struct SideChat {
    chat: Chat,
    cwd: String,
    seeded_from: Option<String>,
}

impl Default for SideChat {
    fn default() -> Self {
        Self {
            chat: Chat::side(),
            cwd: String::new(),
            seeded_from: None,
        }
    }
}

impl SideChat {
    pub fn has_content(&self) -> bool {
        !self.chat.messages.is_empty() || !self.chat.draft.is_empty() || self.chat.busy()
    }

    pub fn is_busy(&self) -> bool {
        self.chat.busy() || self.chat.ui.compacting
    }

    pub fn is_waiting_input(&self) -> bool {
        !self.chat.requests.is_empty()
    }

    pub fn has_pending_work(&self) -> bool {
        self.chat.has_pending_work()
    }

    pub fn cancel(&mut self) {
        if self.chat.busy() {
            self.chat.cancel();
        }
    }

    #[cfg(test)]
    pub(super) fn set_busy_for_test(&mut self, busy: bool) {
        self.chat.generating = busy;
    }

    pub fn poll(&mut self) {
        self.chat.poll();
    }

    #[allow(clippy::too_many_arguments)]
    pub fn ui(
        &mut self,
        ui: &mut Ui<'_>,
        cwd: &str,
        session: Option<&str>,
        surface_w: f32,
        trust: &str,
        projects: &[crate::sessions::ProjectGroup],
        slot: u64,
    ) {
        let colors = skin::palette(ui.theme().is_dark());
        if cwd.is_empty() {
            ui.row().w_fill().p(px("sp-3")).children(|ui| {
                ui.text("请选择项目后开始侧边聊天。")
                    .text_size(px("fs-desc"))
                    .text_color(colors.secondary);
            });
            return;
        }
        if !crate::chat::same_path(&self.cwd, cwd) {
            *self = Self::default();
            self.cwd = cwd.into();
            self.chat.connect(self.cwd.clone(), None, ui.waker());
        }
        if self.chat.connected
            && self.seeded_from.is_none()
            && self.chat.messages.is_empty()
            && !self.chat.busy()
            && let Some(path) = session
        {
            self.seeded_from = Some(path.to_owned());
            self.chat.send_command(json!({
                "type": "seed_from_session",
                "id": "seed_from_session",
                "sessionPath": path,
            }));
        }
        let empty = self.chat.messages.is_empty()
            && !self.chat.busy()
            && self.chat.stream.is_empty()
            && self.chat.thinking_stream.is_empty();
        ui.column().fill().gap(0.0).children(|ui| {
            if empty {
                welcome(ui, session.is_some());
            } else {
                timeline::ui_in_stage(&mut self.chat, ui, surface_w, surface_w);
            }
            let cw = (surface_w - px("sp-3") * 2.0).max(180.0);
            ui.column()
                .w_fill()
                .px(px("sp-3"))
                .pb(px("sp-3"))
                .gap(px("sp-2"))
                .children(|ui| {
                    if let Some(error) = &self.chat.error {
                        ui.text(error)
                            .text_size(px("fs-desc"))
                            .text_color(colors.error)
                            .w_fill();
                    }
                    if !self.chat.connected && !self.chat.connecting() {
                        let (_, retry) = ui.row().children_with_response(|ui| {
                            ui.text("重新连接")
                                .text_size(px("fs-desc"))
                                .text_color(colors.blue_link);
                        });
                        if retry.hovered() {
                            ui.set_cursor(CursorIcon::Pointer);
                        }
                        if retry.clicked() {
                            self.seeded_from = None;
                            self.chat.connect(self.cwd.clone(), None, ui.waker());
                        }
                    }
                    dialog_card::render_inline(&mut self.chat, ui, cw);
                    let _ = composer::ui(&mut self.chat, ui, cw, trust, projects, slot, false);
                });
        });
    }
}

fn welcome(ui: &mut Ui<'_>, has_main_context: bool) {
    let colors = skin::palette(ui.theme().is_dark());
    let desc = if has_main_context {
        "已继承当前主会话上下文，可在这里独立追问或切换模型。"
    } else {
        "可以在这里追问，消息会保留在这个标签里。"
    };
    ui.column()
        .fill()
        .px(px("sp-4"))
        .py(px("sp-3"))
        .center()
        .children(|ui| {
            ui.column()
                .max_w(260.0)
                .gap(px("sp-2"))
                .items_center()
                .children(|ui| {
                    ui.icon(IconName::MessageCircle)
                        .size(24)
                        .text_color(colors.tertiary)
                        .passive();
                    ui.text("侧边聊天")
                        .text_size(px("fs-section"))
                        .font_semibold()
                        .text_color(colors.primary);
                    ui.text(desc)
                        .text_size(px("fs-desc"))
                        .text_color(colors.secondary)
                        .text_align(Align::Center)
                        .w_fill();
                });
        });
}
