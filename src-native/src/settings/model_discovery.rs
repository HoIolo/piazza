use std::collections::{BTreeSet, HashSet};

use cpui::{CursorIcon, IconName, Ui};
use serde_json::{Value, json};

use super::{accounts_rpc::AccountsRpc, list_primitives, model_order};
use crate::{chat_ui::motion, skin, skin_tokens::px};

const SEARCH_THRESHOLD: usize = 6;

#[derive(Default)]
pub(super) struct Discovery {
    serial: u64,
    pending: Option<String>,
    error: Option<String>,
    models: Vec<Value>,
    query: String,
    selected: BTreeSet<String>,
}

pub(super) fn supported(api: &str) -> bool {
    matches!(api, "openai-completions" | "openai-responses")
}

impl AccountsRpc {
    pub(super) fn cancel_discovery(&mut self) {
        if let Some(id) = self.discovery.pending.take() {
            self.send(json!({"type":"cancel_discovery","id":id}));
        }
    }

    pub(super) fn clear_discovery(&mut self) {
        self.cancel_discovery();
        self.discovery = Discovery {
            serial: self.discovery.serial,
            ..Default::default()
        };
    }

    pub(super) fn discover(&mut self, api: &str, address: &str, key: &str) {
        if !supported(api) || address.trim().is_empty() {
            return;
        }
        self.cancel_discovery();
        if self.worker.is_none() {
            self.discovery.disconnected();
            return;
        }
        self.discovery.serial += 1;
        let id = format!("model-discovery-{}", self.discovery.serial);
        self.discovery.pending = Some(id.clone());
        self.discovery.error = None;
        self.send(json!({
            "type":"discover_models", "id":id, "api":api,
            "baseUrl":address.trim(), "apiKey":key.trim(),
        }));
    }
}

impl Discovery {
    pub(super) fn disconnected(&mut self) {
        self.pending = None;
        self.error = Some("服务商进程不可用，仍可手动填写模型 ID。".into());
    }

    pub(super) fn receive(&mut self, id: Option<&str>, result: Result<Value, String>) {
        if self.pending.is_none() || self.pending.as_deref() != id {
            return;
        }
        self.pending = None;
        let data = match result {
            Ok(Value::Array(models)) => models,
            Ok(_) => {
                self.error = Some("未收到有效的模型列表。".into());
                return;
            }
            Err(e) => {
                self.error = Some(e);
                return;
            }
        };
        let mut found = HashSet::new();
        let mut models = data
            .into_iter()
            .filter(|m| {
                m["id"]
                    .as_str()
                    .is_some_and(|id| !id.is_empty() && found.insert(id.to_owned()))
            })
            .collect::<Vec<_>>();
        models.sort_by_cached_key(|m| model_order::rank(m["id"].as_str().unwrap()));
        self.selected.retain(|id| found.contains(id));
        if models.len() <= SEARCH_THRESHOLD {
            self.query.clear();
        }
        self.models = models;
        self.error = self
            .models
            .is_empty()
            .then(|| "接口没有返回模型，请手动填写模型 ID。".into());
    }

    pub(super) fn count(&self) -> usize {
        self.selected.len()
    }

    pub(super) fn append(&self, doc: &mut Value, provider: &str) -> Result<(), String> {
        if self.selected.is_empty() {
            return Ok(());
        }
        let models = doc["providers"][provider]
            .as_object_mut()
            .ok_or("服务商不存在")?
            .entry("models")
            .or_insert_with(|| json!([]))
            .as_array_mut()
            .ok_or("模型列表格式错误")?;
        let mut known = models
            .iter()
            .filter_map(|m| m["id"].as_str().map(str::to_owned))
            .collect::<HashSet<_>>();
        for model in &self.models {
            let id = model["id"].as_str().ok_or("缺少模型 ID")?;
            if self.selected.contains(id) && known.insert(id.to_owned()) {
                // Preserve user parameters, including those of a manually added
                // model with the same ID. Never import transport or auth fields.
                let mut clean = json!({"id":id});
                for key in [
                    "name",
                    "contextWindow",
                    "maxTokens",
                    "input",
                    "reasoning",
                    "thinkingLevelMap",
                ] {
                    if let Some(value) = model.get(key) {
                        clean[key] = value.clone();
                    }
                }
                models.push(clean);
            }
        }
        Ok(())
    }

    /// Returns true only for an explicit refresh. Network results never submit the sheet.
    pub(super) fn panel(&mut self, ui: &mut Ui<'_>, configured: &Value, enabled: bool) -> bool {
        let (colors, l) = (skin::palette(ui.theme().is_dark()), skin::layout());
        let loading = self.pending.is_some();
        let header = if loading {
            "正在拉取模型…".to_owned()
        } else if self.models.is_empty() {
            "从接口选择模型".to_owned()
        } else {
            format!("{} 个模型 · 已选 {}", self.models.len(), self.count())
        };
        let mut fetch = false;
        ui.column().w_fill().gap(l.small).children(|ui| {
            ui.row()
                .w_fill()
                .items_center()
                .gap(l.small)
                .children(|ui| {
                    if loading {
                        ui.spinner().size(px("fs-desc"));
                    }
                    ui.text(header)
                        .font_medium()
                        .text_size(px("fs-body"))
                        .w_fill()
                        .truncate();
                    fetch = ui
                        .button("拉取模型")
                        .icon(IconName::Refresh)
                        .small()
                        .outline()
                        .disabled(!enabled || loading)
                        .clicked();
                });
            ui.reveal_height(
                "discovery-error",
                self.error.is_some(),
                motion::ease,
                |ui| {
                    if let Some(error) = &self.error {
                        ui.text(error)
                            .text_color(colors.orange_access)
                            .text_size(px("fs-desc"))
                            .w_fill();
                    }
                },
            );
            ui.reveal_height(
                "discovery-results",
                !self.models.is_empty(),
                motion::ease,
                |ui| {
                    self.options(ui, configured);
                },
            );
        });
        fetch
    }

    fn options(&mut self, ui: &mut Ui<'_>, cfg: &Value) {
        let (colors, l) = (skin::palette(ui.theme().is_dark()), skin::layout());
        let saved: HashSet<&str> = cfg["models"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|v| v["id"].as_str())
            .collect();
        ui.column().w_fill().gap(l.tiny).children(|ui| {
            let (rows, clear, toggle) =
                ui.row()
                    .w_fill()
                    .items_center()
                    .gap(l.small)
                    .children(|ui| {
                        if self.models.len() > SEARCH_THRESHOLD {
                            list_primitives::search_box(
                                ui,
                                &mut self.query,
                                "搜索模型名称或 ID",
                                None,
                            );
                        } else {
                            ui.text("勾选后保存，已添加的模型会保留。")
                                .w_fill()
                                .truncate()
                                .text_size(px("fs-desc"))
                                .text_color(colors.secondary);
                        }
                        let q = self.query.trim().to_lowercase();
                        let rows = self
                            .models
                            .iter()
                            .filter_map(|m| {
                                let id = m["id"].as_str()?;
                                let name = m["name"].as_str().unwrap_or("");
                                (q.is_empty()
                                    || id.to_lowercase().contains(&q)
                                    || name.to_lowercase().contains(&q))
                                .then_some((id, saved.contains(id)))
                            })
                            .collect::<Vec<_>>();
                        let any = rows.iter().any(|(_, added)| !added);
                        let clear = any
                            && rows
                                .iter()
                                .all(|(id, added)| *added || self.selected.contains(*id));
                        let label = if clear {
                            "取消全选"
                        } else if q.is_empty() {
                            "全选"
                        } else {
                            "全选结果"
                        };
                        let toggle = ui.button(label).small().ghost().disabled(!any).clicked();
                        (rows, clear, toggle)
                    });
            if rows.is_empty() {
                ui.text("没有匹配的模型").muted().text_size(px("fs-desc"));
                return;
            }
            if toggle {
                for &(id, added) in &rows {
                    if added {
                        continue;
                    }
                    if clear {
                        self.selected.remove(id);
                    } else {
                        self.selected.insert(id.into());
                    }
                }
            }
            let h = l.nav_row;
            ui.key(("model-options", &self.query), |ui| {
                ui.list(rows.len())
                    .row_height(h)
                    .h((rows.len() as f32 * h).min(px("settings-catalog-h")))
                    .bordered()
                    .rounded_md()
                    .show(|ui, idx| {
                        let (id, added) = rows[idx];
                        let was_checked = added || self.selected.contains(id);
                        let mut checked = was_checked;
                        let (_, row) = ui
                            .row()
                            .w_fill()
                            .h(h)
                            .items_center()
                            .px(l.small)
                            .gap(l.small)
                            .when(!added, |r| r.hover(|s| s.bg(colors.hover)))
                            .children_with_response(|ui| {
                                ui.checkbox(&mut checked, id).disabled(added);
                                if added {
                                    ui.spacer();
                                    ui.text("已添加")
                                        .no_shrink()
                                        .muted()
                                        .text_size(px("fs-code"));
                                }
                            });
                        if !added && row.hovered() {
                            ui.set_cursor(CursorIcon::Pointer);
                        }
                        if !added && row.clicked() && checked == was_checked {
                            checked = !checked;
                        }
                        if !added && checked != was_checked {
                            if checked {
                                self.selected.insert(id.into());
                            } else {
                                self.selected.remove(id);
                            }
                        }
                    });
            });
        });
    }
}
