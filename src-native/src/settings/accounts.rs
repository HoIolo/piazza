use cpui::Ui;
use serde_json::Value;

use super::{
    account_flow, accounts_row::provider_row, accounts_rpc::AccountsRpc, list_primitives,
    primitives,
};
use crate::{protocol, skin, skin_tokens::px};

#[derive(Default)]
pub(super) struct Accounts {
    rpc: AccountsRpc,
    query: String,
}

impl Accounts {
    pub(super) fn ui(&mut self, ui: &mut Ui<'_>, access: &str) -> bool {
        let changed = self.rpc.poll();
        self.rpc.start_if_needed(ui.waker());
        let colors = skin::palette(ui.theme().is_dark());
        let (mut command, mut retry) = (None, false);
        ui.column().w_fill().gap(px("sp-3")).children(|ui| {
            if let Some(error) = &self.rpc.error {
                ui.text(error)
                    .text_size(px("fs-desc"))
                    .text_color(colors.diff_del)
                    .w_fill();
            }
            list_primitives::search_box(ui, &mut self.query, "搜索服务商…", None);
            let q = self.query.trim().to_lowercase();
            let mut matched: Vec<_> = self
                .rpc
                .providers
                .iter()
                .filter(|p| p.methods.iter().any(|m| m.kind == access))
                .filter(|p| {
                    q.is_empty()
                        || p.id.to_lowercase().contains(&q)
                        || p.name.to_lowercase().contains(&q)
                        || p.methods
                            .iter()
                            .any(|m| m.label.to_lowercase().contains(&q))
                })
                .collect();
            matched.sort_by(|a, b| {
                let as_ = a.stored.as_deref() == Some(access);
                let bs = b.stored.as_deref() == Some(access);
                bs.cmp(&as_).then_with(|| a.name.cmp(&b.name))
            });
            let (empty_all, has_err, busy) = (
                self.rpc.providers.is_empty(),
                self.rpc.error.is_some(),
                self.rpc.busy,
            );
            primitives::card(ui, None, |ui| {
                if empty_all {
                    if has_err {
                        ui.row().p(skin::layout().gutter).children(|ui| {
                            retry = list_primitives::pill_button(ui, None, "重试", false);
                        });
                    } else {
                        list_primitives::empty_state(ui, "正在读取 Pi SDK 服务商…");
                    }
                    return;
                }
                if matched.is_empty() {
                    list_primitives::empty_state(ui, "没有匹配的服务商");
                    return;
                }
                for (idx, provider) in matched.iter().enumerate() {
                    if idx > 0 {
                        primitives::divider(ui);
                    }
                    if let Some(cmd) = provider_row(ui, provider, access, busy) {
                        command = Some(cmd);
                    }
                }
            });
            if self.rpc.busy {
                primitives::card(ui, Some("账号授权流程"), |ui| {
                    ui.column()
                        .w_fill()
                        .p(skin::layout().gutter)
                        .gap(8.0)
                        .children(|ui| {
                            account_flow::notices(ui, &self.rpc.notice);
                            if let Some(reply) =
                                account_flow::prompt_ui(ui, &self.rpc.prompt, &mut self.rpc.answer)
                            {
                                self.rpc.send(reply);
                            }
                            if ui.button("取消授权").ghost().small().clicked() {
                                self.rpc.send(protocol::command("account_cancel"));
                            }
                        });
                });
            }
        });
        if retry {
            (self.rpc.error, self.rpc.worker) = (None, None);
            self.rpc.start_if_needed(ui.waker());
        }
        if let Some(cmd) = command {
            self.rpc.notice = Value::Null;
            self.rpc.send(cmd);
        }
        changed
    }
}
