use cpui::Ui;
use serde_json::{Value, json};

use super::{
    account_flow::{self, LOGIN, LOGOUT},
    accounts_row::{AccountAction, provider_row},
    accounts_rpc::{AccountsRpc, Provider},
    list_primitives, primitives,
};
use crate::{chat_ui::motion, skin, skin_tokens::px};

const FEATURED: [&str; 6] = [
    "openai-codex",
    "openai",
    "anthropic",
    "google",
    "deepseek",
    "github-copilot",
];

#[derive(Default)]
pub(super) struct Accounts {
    pub rpc: AccountsRpc,
    filter: &'static str,
    show_all: bool,
    login_title: String,
    logout: Option<(String, String)>,
}

impl Accounts {
    pub fn poll(&mut self, ui: &mut Ui<'_>) -> bool {
        let changed = self.rpc.poll();
        if std::mem::take(&mut self.rpc.sync.chat_refresh) {
            ui.trigger(super::Navigation::RefreshCatalog);
        }
        self.rpc.start_if_needed(ui.waker());
        if changed {
            ui.close_dialog(LOGIN);
        }
        changed
    }

    pub fn refresh(&mut self) {
        if self.rpc.worker.is_some() && !self.rpc.busy {
            self.rpc.refreshing = true;
            self.rpc
                .send(json!({"type":"list_accounts","refresh":true}));
        }
    }

    pub fn has_stored(&self, q: &str, providers: Option<&serde_json::Map<String, Value>>) -> bool {
        self.rpc
            .providers
            .iter()
            .any(|p| p.saved() && p.show_account(providers) && p.matches(q))
    }

    pub fn stored(
        &mut self,
        ui: &mut Ui<'_>,
        q: &str,
        providers: Option<&serde_json::Map<String, Value>>,
    ) {
        let list = self
            .rpc
            .providers
            .iter()
            .filter(|p| p.saved() && p.show_account(providers) && p.matches(q))
            .collect::<Vec<_>>();
        if let Some(action) = rows(ui, &list, q, self.disabled()) {
            self.handle(ui, action);
        }
    }

    fn disabled(&self) -> bool {
        self.rpc.busy || self.rpc.refreshing || self.rpc.worker.is_none()
    }

    pub fn directory(
        &mut self,
        ui: &mut Ui<'_>,
        q: &str,
        providers: Option<&serde_json::Map<String, Value>>,
    ) {
        let layout = skin::layout();
        let colors = skin::palette(ui.theme().is_dark());
        ui.row().w_fill().items_center().children(|ui| {
            ui.text("接入服务商")
                .text_size(px("fs-settings-section"))
                .font_medium();
            ui.spacer();
            let options = [("", "全部"), ("oauth", "账号登录"), ("api_key", "API Key")];
            if let Some(filter) = primitives::segmented(ui, &options, self.filter) {
                self.filter = filter;
                self.show_all = false;
            }
        });
        if let Some(error) = self.rpc.error.clone() {
            if !ui.is_dialog_open(LOGIN) {
                ui.row()
                    .w_fill()
                    .items_center()
                    .gap(layout.small)
                    .children(|ui| {
                        ui.text(error)
                            .text_size(px("fs-desc"))
                            .text_color(colors.error)
                            .w_fill();
                        if list_primitives::pill_button(ui, None, "重试", false) {
                            self.rpc = AccountsRpc::default();
                            self.rpc.start_if_needed(ui.waker());
                        }
                    });
            }
        } else if !self.rpc.loaded {
            ui.row().gap(layout.small).items_center().children(|ui| {
                ui.spinner().size(layout.gutter);
                ui.text("正在加载服务商…").muted();
            });
        }
        if !self.rpc.loaded {
            return;
        }

        let mut list = self
            .rpc
            .providers
            .iter()
            .filter(|p| {
                !p.saved() && p.show_account(providers) && p.supports(self.filter) && p.matches(q)
            })
            .collect::<Vec<_>>();
        list.sort_by_key(|p| {
            (
                FEATURED
                    .iter()
                    .position(|id| *id == p.id)
                    .unwrap_or(usize::MAX),
                &p.name,
            )
        });
        if list.is_empty() {
            list_primitives::empty_state(
                ui,
                if q.is_empty() {
                    "没有其他符合条件的服务商"
                } else {
                    "没有匹配的内置服务商，可添加自定义服务商"
                },
            );
            return;
        }
        let limit = if q.is_empty() {
            FEATURED.len()
        } else {
            list.len()
        };
        let disabled = self.disabled();
        let action = motion::rise_in(ui, ("catalog", self.filter), |ui| {
            ui.column()
                .w_fill()
                .rounded(layout.card)
                .border(1, colors.border)
                .bg(colors.surface)
                .children(|ui| {
                    let mut action = rows_body(ui, list.iter().copied().take(limit), q, disabled);
                    if list.len() > limit {
                        ui.reveal_height("all-providers", self.show_all, motion::ease, |ui| {
                            primitives::divider(ui);
                            let extra =
                                rows_body(ui, list.iter().copied().skip(limit), q, disabled);
                            if extra.is_some() {
                                action = extra;
                            }
                        });
                        primitives::divider(ui);
                        ui.row()
                            .w_fill()
                            .py(layout.tiny)
                            .justify_center()
                            .children(|ui| {
                                let label = if self.show_all {
                                    "收起列表".to_owned()
                                } else {
                                    format!("查看全部 {} 家服务商", list.len())
                                };
                                if ui.button(label).ghost().small().clicked() {
                                    self.show_all = !self.show_all;
                                }
                            });
                    }
                    action
                })
        });
        if let Some(a) = action {
            self.handle(ui, a);
        }
    }

    fn handle(&mut self, ui: &mut Ui<'_>, action: AccountAction) {
        match action {
            AccountAction::Login { id, name, kind } => {
                let method = if kind == "oauth" {
                    "账号登录"
                } else {
                    "配置 API Key"
                };
                self.login_title = format!("{name} · {method}");
                self.rpc.notice = Value::Null;
                self.rpc.prompt = Value::Null;
                self.rpc.answer.clear();
                self.rpc
                    .send(json!({"type":"account_login","provider":id,"method":kind}));
                ui.open_dialog(LOGIN);
            }
            AccountAction::Logout { id, name } => {
                self.logout = Some((id, name));
                ui.open_dialog(LOGOUT);
            }
        }
    }

    pub fn dialogs(&mut self, ui: &mut Ui<'_>) {
        account_flow::dialogs(ui, &mut self.rpc, &self.login_title, self.logout.as_ref());
    }
}

fn rows(ui: &mut Ui<'_>, list: &[&Provider], q: &str, disabled: bool) -> Option<AccountAction> {
    let colors = skin::palette(ui.theme().is_dark());
    ui.column()
        .w_fill()
        .rounded(skin::layout().card)
        .border(1, colors.border)
        .bg(colors.surface)
        .children(|ui| rows_body(ui, list.iter().copied(), q, disabled))
}

fn rows_body<'a>(
    ui: &mut Ui<'_>,
    list: impl Iterator<Item = &'a Provider>,
    q: &str,
    disabled: bool,
) -> Option<AccountAction> {
    let mut action = None;
    for (idx, p) in list.enumerate() {
        if idx > 0 {
            primitives::divider(ui);
        }
        if let Some(a) = provider_row(ui, p, q, disabled) {
            action = Some(a);
        }
    }
    action
}
