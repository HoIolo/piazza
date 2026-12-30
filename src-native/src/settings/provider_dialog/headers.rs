use std::collections::HashSet;

use cpui::{IconName, Ui};
use serde_json::{Map, Value, json};
use url::Url;

use crate::{
    chat_ui::motion::ease,
    form_controls,
    settings::{form_fields, list_primitives, model_controls, primitives},
    sidebar_icons::actions as icons,
    skin,
    skin_tokens::px,
};

const AFFINITY: &str = "sendSessionAffinityHeaders";
const SESSION: &str = "{{sessionId}}";

#[derive(Default)]
pub(super) struct HeaderDraft {
    expanded: bool,
    affinity: Option<bool>,
    rows: Vec<Header>,
    next_id: usize,
}

struct Header {
    id: usize,
    name: String,
    value: String,
    removing: bool,
}

impl HeaderDraft {
    pub(super) fn read(cfg: &Value) -> Self {
        let mut draft = Self {
            affinity: cfg["compat"][AFFINITY].as_bool(),
            ..Self::default()
        };
        if let Some(headers) = cfg["headers"].as_object() {
            for (name, value) in headers {
                if let Some(value) = value.as_str() {
                    draft.add(name, value);
                }
            }
        }
        draft
    }

    fn add(&mut self, name: &str, value: &str) {
        self.rows.push(Header {
            id: self.next_id,
            name: name.into(),
            value: value.into(),
            removing: false,
        });
        self.next_id += 1;
    }

    pub(super) fn ui(&mut self, ui: &mut Ui<'_>, url: &str, api: &str) {
        let l = skin::layout();
        ui.column().w_fill().gap(l.small).children(|ui| {
            model_controls::disclosure(ui, "请求头与会话", &mut self.expanded);
            ui.reveal_height("provider-headers", self.expanded, ease, |ui| {
                ui.column().w_fill().gap(l.medium).children(|ui| {
                    let supported = matches!(api, "" | "openai-completions" | "anthropic-messages");
                    ui.reveal_height("provider-affinity", supported, ease, |ui| {
                        form_fields::inline_field(ui, "Pi 会话请求头", |ui| {
                            let options = [("auto", "跟随默认"), ("on", "开启"), ("off", "关闭")];
                            let current = match self.affinity {
                                None => "auto",
                                Some(true) => "on",
                                Some(false) => "off",
                            };
                            if let Some(pick) = primitives::segmented(ui, &options, current) {
                                self.affinity = (pick != "auto").then_some(pick == "on");
                            }
                        });
                    });
                    ui.text("同一对话沿用同一个 ID。服务商指定了请求头名称时，可添加会话 ID 并修改名称。")
                        .text_size(px("fs-desc")).muted().w_fill();
                    self.fields(ui, url);
                });
            });
        });
    }

    fn fields(&mut self, ui: &mut Ui<'_>, url: &str) {
        let l = skin::layout();
        ui.column().w_fill().children(|ui| {
            let (add, session) = ui
                .row()
                .w_fill()
                .items_center()
                .gap(l.small)
                .children(|ui| {
                    ui.text("自定义请求头").text_size(px("fs-body"));
                    ui.spacer();
                    let add = ui
                        .button("添加请求头")
                        .small()
                        .outline()
                        .icon(IconName::Plus)
                        .clicked();
                    let session = ui
                        .button("添加会话 ID")
                        .small()
                        .outline()
                        .icon(IconName::Plus)
                        .clicked();
                    (add, session)
                });
            if add || session {
                // Seed the height under the same parent as the new row.
                ui.reveal_height(("header", self.next_id), false, ease, |_| {});
                if session {
                    self.add(session_header_name(url), SESSION);
                } else {
                    self.add("", "");
                }
            }
            self.rows.retain_mut(|row| {
                ui.reveal_height(("header", row.id), !row.removing, ease, |ui| {
                    ui.row()
                        .w_fill()
                        .pt(l.small)
                        .gap(l.small)
                        .items_center()
                        .children(|ui| {
                            form_controls::text_input(ui, &mut row.name)
                                .placeholder("名称")
                                .show();
                            if row.value == SESSION {
                                let colors = skin::palette(ui.theme().is_dark());
                                primitives::pill(ui, "当前会话 ID", colors.blue_link, colors.hover);
                            } else {
                                form_controls::text_input(ui, &mut row.value)
                                    .placeholder("值或 $环境变量")
                                    .password()
                                    .revealable()
                                    .show();
                            }
                            if list_primitives::icon_action(ui, icons::TRASH, "删除请求头", true)
                            {
                                row.removing = true;
                                ui.request_repaint();
                            }
                        });
                })
                .is_some()
            });
        });
        ui.text("仅在模型请求中发送。值可引用 $环境变量，输入 $! 表示字面量 !。")
            .text_size(px("fs-desc"))
            .muted()
            .w_fill();
    }

    pub(super) fn apply(&self, cfg: &mut Map<String, Value>) -> Result<(), String> {
        let existing = cfg.get("headers");
        let mut headers = Map::new();
        let mut names = HashSet::new();
        for (i, row) in self.rows.iter().filter(|h| !h.removing).enumerate() {
            let n = i + 1;
            let name = row.name.trim_matches(' ');
            if name.is_empty() && row.value.is_empty() {
                continue;
            }
            if name.is_empty()
                || !name
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"!#$%&'*+-.^_\x60|~".contains(&b))
            {
                return Err(format!("第 {n} 个请求头名称无效，请检查空格、冒号或换行。"));
            }
            if !names.insert(name.to_ascii_lowercase()) {
                return Err(format!("第 {n} 个请求头名称重复，名称不区分大小写。"));
            }
            let old = existing.and_then(|h| h[name].as_str());
            if old != Some(row.value.as_str()) {
                if row.value.trim().is_empty() || row.value.contains(char::is_control) {
                    return Err(format!("第 {n} 个请求头的值不能为空或含有换行等控制字符。"));
                }
                if row.value.starts_with('!') {
                    return Err(format!(
                        "第 {n} 个请求头不支持执行命令。请用 $! 表示开头的叹号。"
                    ));
                }
            }
            headers.insert(name.to_owned(), json!(row.value));
        }
        if let Some(value) = existing
            && !value
                .as_object()
                .is_some_and(|map| map.values().all(Value::is_string))
        {
            return Err("已有 headers 格式异常，请在 models.json 中检查。".into());
        }
        if self.affinity != cfg.get("compat").and_then(|v| v[AFFINITY].as_bool()) {
            let compat = cfg
                .entry("compat")
                .or_insert_with(|| json!({}))
                .as_object_mut()
                .ok_or("已有 compat 格式异常，请在 models.json 中检查。")?;
            if let Some(enabled) = self.affinity {
                compat.insert(AFFINITY.into(), json!(enabled));
            } else {
                compat.remove(AFFINITY);
                if compat.is_empty() {
                    cfg.remove("compat");
                }
            }
        }
        if !headers.is_empty() {
            cfg.insert("headers".into(), Value::Object(headers));
        } else if cfg
            .get("headers")
            .and_then(Value::as_object)
            .is_some_and(|h| !h.is_empty())
        {
            cfg.remove("headers");
        }
        Ok(())
    }
}

fn session_header_name(url: &str) -> &'static str {
    if Url::parse(url.trim()).is_ok_and(|u| u.host_str() == Some("api.commandcode.ai")) {
        "CommandCode-Session-Id"
    } else {
        "X-Session-Id"
    }
}

#[cfg(test)]
mod tests;
