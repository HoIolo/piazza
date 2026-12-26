use cpui::Ui;

use super::{
    accounts_rpc::{CatalogModel, Provider},
    list_primitives, primitives, provider_header,
};
use crate::{chat_ui::motion::ease, sidebar_icons::actions as icons, skin, skin_tokens::px};

pub(super) enum AccountAction {
    Login {
        id: String,
        name: String,
        kind: String,
    },
    Logout {
        id: String,
        name: String,
    },
}

impl CatalogModel {
    fn matches(&self, q: &str) -> bool {
        self.id.to_lowercase().contains(q) || self.name.to_lowercase().contains(q)
    }
}

impl Provider {
    fn description(&self, q: &str) -> String {
        if self.catalog.is_empty() {
            return self
                .methods
                .first()
                .map(|m| m.label.clone())
                .unwrap_or_default();
        }
        let all = self.name_matches(q);
        let mut examples = Vec::new();
        let mut count = 0;
        for m in self.catalog.iter().filter(|m| all || m.matches(q)) {
            count += 1;
            let name = if all && !m.name.is_empty() {
                &m.name
            } else {
                &m.id
            };
            if examples.len() < 2 && !examples.contains(&name.as_str()) {
                examples.push(name.as_str());
            }
            if all && examples.len() == 2 {
                count = self.catalog.len();
                break;
            }
        }
        format!("{count} 个模型  ·  {}", examples.join("、"))
    }

    pub fn saved(&self) -> bool {
        self.configured || self.stored.is_some()
    }

    /// A custom endpoint also appears in the SDK account list. Only keep a separate
    /// account entry when it offers additional models or its own authorization flow.
    pub fn show_account(
        &self,
        providers: Option<&serde_json::Map<String, serde_json::Value>>,
    ) -> bool {
        let Some(cfg) = providers.and_then(|map| map.get(&self.id)) else {
            return true;
        };
        if self.stored.is_some() || self.supports("oauth") {
            return true;
        }
        let models = cfg["models"]
            .as_array()
            .map(Vec::as_slice)
            .unwrap_or_default();
        self.catalog
            .iter()
            .any(|m| !models.iter().any(|v| v["id"] == m.id))
    }

    pub fn supports(&self, filter: &str) -> bool {
        filter.is_empty() || self.methods.iter().any(|m| m.kind == filter)
    }

    fn name_matches(&self, q: &str) -> bool {
        q.is_empty()
            || self.id.to_lowercase().contains(q)
            || self.name.to_lowercase().contains(q)
            || self
                .methods
                .iter()
                .any(|m| m.label.to_lowercase().contains(q))
    }

    pub fn matches(&self, q: &str) -> bool {
        self.name_matches(q) || self.catalog.iter().any(|m| m.matches(q))
    }
}

pub(super) fn provider_row(
    ui: &mut Ui<'_>,
    p: &Provider,
    q: &str,
    busy: bool,
) -> Option<AccountAction> {
    ui.key(("account", &p.id), |ui| {
        // CPUI local state is scoped to the current parent. Keep both reads and
        // writes here, outside the nested header and its action buttons.
        let mut open = ui.local("catalog", || false);
        let can_open = !p.catalog.is_empty();
        let label = format!("查看 {} 模型", p.name);
        let (clicked, action) = provider_header::header(
            ui,
            &label,
            can_open.then_some(open),
            |ui| summary(ui, p, q, open),
            |ui| account_actions(ui, p, busy),
        );
        if clicked {
            open = !open;
            ui.local_mut("catalog", || false, |stored| *stored = open);
        }
        ui.reveal_height("catalog-list", can_open && open, ease, |ui| {
            catalog(ui, p, q);
        });
        action
    })
}

fn summary(ui: &mut Ui<'_>, p: &Provider, q: &str, open: bool) {
    let (colors, layout) = (skin::palette(ui.theme().is_dark()), skin::layout());
    let can_open = !p.catalog.is_empty();
    super::brand_icons::tile(ui, &p.id, &p.name, open);
    ui.column().fill().gap(layout.tiny).children(|ui| {
        ui.row()
            .w_fill()
            .gap(layout.small)
            .items_center()
            .children(|ui| {
                ui.text(&p.name)
                    .font_medium()
                    .text_size(px("fs-body"))
                    .truncate();
                if let Some(kind) = p.stored.as_deref() {
                    list_primitives::connected_badge(
                        ui,
                        if kind == "oauth" {
                            "账号已连接"
                        } else {
                            "密钥已保存"
                        },
                    );
                } else if p.configured {
                    list_primitives::connected_badge(ui, "已配置凭据");
                }
                if can_open {
                    provider_header::chevron(ui, open);
                }
            });
        ui.text(p.description(q))
            .w_fill()
            .truncate()
            .text_size(px("fs-desc"))
            .text_color(colors.secondary);
    });
}

fn account_actions(ui: &mut Ui<'_>, p: &Provider, busy: bool) -> Option<AccountAction> {
    let mut action = None;
    for method in &p.methods {
        let stored = p.stored.as_deref() == Some(&method.kind);
        let (icon, label) = match (method.kind.as_str(), stored) {
            ("oauth", false) => (icons::USER, "账号登录"),
            ("oauth", true) => (icons::USER, "重新登录"),
            ("api_key", false) => (icons::KEY, "API Key"),
            ("api_key", true) => (icons::KEY, "更换密钥"),
            _ => continue,
        };
        if list_primitives::pill_button(ui, Some(icon), label, busy) {
            action = Some(AccountAction::Login {
                id: p.id.clone(),
                name: p.name.clone(),
                kind: method.kind.clone(),
            });
        }
    }
    if p.stored.is_some() && ui.button("移除").small().ghost().disabled(busy).clicked() {
        action = Some(AccountAction::Logout {
            id: p.id.clone(),
            name: p.name.clone(),
        });
    }
    action
}

fn catalog(ui: &mut Ui<'_>, p: &Provider, q: &str) {
    let (colors, layout) = (skin::palette(ui.theme().is_dark()), skin::layout());
    let all = p.name_matches(q);
    primitives::divider(ui);
    ui.scroll()
        .w_fill()
        .max_h(px("settings-catalog-h"))
        .bg(colors.sidebar)
        .px(layout.gutter)
        .py(layout.small)
        .children(|ui| {
            for model in p.catalog.iter().filter(|m| all || m.matches(q)) {
                ui.row()
                    .w_fill()
                    .py(layout.tiny)
                    .gap(layout.medium)
                    .items_center()
                    .children(|ui| {
                        ui.row().w(layout.nav_indent).center().children(|ui| {
                            super::brand_icons::model(ui, &p.id, &model.id, &model.name);
                        });
                        if !model.name.is_empty() && model.name != model.id {
                            ui.text(&model.name)
                                .text_size(px("fs-desc"))
                                .w_fill()
                                .truncate();
                        }
                        ui.text(&model.id)
                            .mono()
                            .text_size(px("fs-code"))
                            .text_color(colors.secondary)
                            .selectable()
                            .truncate();
                    });
            }
        });
}
