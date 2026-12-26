use cpui::{IconName, Ui};
use serde_json::{Value, json};
use url::Url;

use super::{
    primitives,
    proxy_check::{self, Route},
};
use crate::{background::Job, chat_ui::motion::ease, form_controls, skin, skin_tokens::px};

#[derive(Default)]
pub(super) struct ProxyPane {
    active: Option<String>,
    custom: bool,
    draft: String,
    route: String,
    inspection: Option<Job<Route>>,
    testing: Option<Job<Route>>,
    notice: Option<(bool, String)>,
}

fn normalize(raw: &str) -> Result<String, &'static str> {
    let raw = raw.trim();
    let invalid = "请填写有效的代理地址，例如 127.0.0.1:7890。";
    if raw.is_empty() || raw.contains(['\\', '?', '#']) || raw.contains(char::is_whitespace) {
        return Err(invalid);
    }
    let address = if raw.contains("://") {
        raw.to_owned()
    } else {
        if !raw
            .rsplit_once(':')
            .is_some_and(|(_, port)| port.parse::<u16>().is_ok_and(|p| p > 0))
        {
            return Err(invalid);
        }
        format!("http://{raw}")
    };
    let url = Url::parse(&address).map_err(|_| invalid)?;
    if !matches!(url.scheme(), "http" | "https" | "socks5") {
        return Err("支持 HTTP、HTTPS 和 SOCKS5 代理。");
    }
    if url.host_str().is_none_or(str::is_empty)
        || url.port() == Some(0)
        || (url.scheme() == "socks5" && url.port().is_none())
        || !matches!(url.path(), "" | "/")
    {
        return Err(invalid);
    }
    Ok(url.as_str().trim_end_matches('/').to_owned())
}

impl ProxyPane {
    pub(super) fn ui(&mut self, ui: &mut Ui<'_>, settings: &mut Value) -> bool {
        let saved = settings["httpProxy"]
            .as_str()
            .or_else(|| settings["proxy"].as_str())
            .unwrap_or("")
            .trim()
            .to_owned();
        if self.active.as_deref() != Some(saved.as_str()) {
            self.active = Some(saved.clone());
            self.custom = !saved.is_empty();
            if self.custom {
                self.draft.clone_from(&saved);
            }
            self.route = "正在读取代理配置…".into();
            self.inspection = Some(proxy_check::launch(ui.waker(), saved.clone(), false));
        }
        self.poll();
        let mut changed = false;
        primitives::card(ui, Some("网络代理"), |ui| {
            let mode = if self.custom { "custom" } else { "system" };
            let mut pick = None;
            primitives::row(ui, "当前模型连接", Some(&self.route), |ui| {
                pick = primitives::segmented(
                    ui,
                    &[("system", "跟随系统"), ("custom", "自定义")],
                    mode,
                );
            });
            if let Some(choice) = pick {
                self.custom = choice == "custom";
                self.clear_test();
                if !self.custom && !saved.is_empty() {
                    settings["httpProxy"] = json!("");
                    changed = true;
                }
            }
            ui.reveal_height("settings-proxy-address", self.custom, ease, |ui| {
                primitives::divider(ui);
                if let Some(value) = self.editor(ui, &saved) {
                    settings["httpProxy"] = json!(value);
                    changed = true;
                }
            });
            primitives::divider(ui);
            self.test_control(ui, &saved);
        });
        changed
    }

    fn editor(&mut self, ui: &mut Ui<'_>, saved: &str) -> Option<String> {
        let mut applied = None;
        let layout = skin::layout();
        let colors = skin::palette(ui.theme().is_dark());
        ui.column()
            .w_fill()
            .p(layout.gutter)
            .gap(layout.small)
            .disabled(!self.custom)
            .children(|ui| {
                ui.text("代理地址").text_size(px("fs-body"));
                ui.row()
                    .w_fill()
                    .gap(layout.medium)
                    .items_center()
                    .children(|ui| {
                        let mask = self.draft.contains('@');
                        let field = form_controls::text_input(ui, &mut self.draft)
                            .placeholder("http://127.0.0.1:7890");
                        let response = if mask {
                            field.password().revealable()
                        } else {
                            field
                        }
                        .show();
                        if response.changed() {
                            self.clear_test();
                        }
                        let changed = self.draft.trim() != saved && !self.draft.trim().is_empty();
                        let clicked = ui
                            .button("应用")
                            .small()
                            .outline()
                            .disabled(!changed)
                            .clicked();
                        if self.custom && changed && (clicked || response.submitted()) {
                            match normalize(&self.draft) {
                                Ok(value) => {
                                    self.draft.clone_from(&value);
                                    if value != saved {
                                        applied = Some(value);
                                    }
                                }
                                Err(error) => self.notice = Some((false, error.into())),
                            }
                        }
                    });
                let hint = if self.draft.contains('@') {
                    "包含账号的代理地址会保存在本机设置文件中。"
                } else {
                    "支持 HTTP、HTTPS 和 SOCKS5。只填主机和端口时默认使用 HTTP。"
                };
                ui.text(hint)
                    .w_fill()
                    .text_size(px("fs-desc"))
                    .text_color(colors.secondary);
            });
        applied
    }

    fn test_control(&mut self, ui: &mut Ui<'_>, saved: &str) {
        let pending = self.testing.is_some();
        let draft = self.custom && (saved.is_empty() || self.draft.trim() != saved);
        let desc = if draft {
            "可先测试新地址，点击「应用」后生效。"
        } else {
            "仅检查网络连通性，不发送 API Key 或对话内容。"
        };
        primitives::row(ui, "OpenAI 连接测试", Some(desc), |ui| {
            let disabled = pending || (self.custom && self.draft.trim().is_empty());
            if ui
                .button(if pending {
                    "检测中…"
                } else {
                    "测试连接"
                })
                .small()
                .outline()
                .disabled(disabled)
                .clicked()
            {
                let address = if self.custom {
                    normalize(&self.draft)
                } else {
                    Ok(String::new())
                };
                match address {
                    Ok(value) => {
                        self.notice = None;
                        self.testing = Some(proxy_check::launch(ui.waker(), value, true));
                    }
                    Err(error) => self.notice = Some((false, error.into())),
                }
            }
        });
        let layout = skin::layout();
        let colors = skin::palette(ui.theme().is_dark());
        let visible = self.notice.is_some();
        let (ok, message) = ui.local_mut(
            "proxy-last-message",
            || (false, String::new()),
            |last| {
                if let Some(notice) = &self.notice {
                    last.clone_from(notice);
                }
                last.clone()
            },
        );
        ui.reveal_height("proxy-message", visible, ease, |ui| {
            ui.row()
                .w_fill()
                .px(layout.gutter)
                .pb(layout.gutter)
                .gap(layout.small)
                .items_center()
                .children(|ui| {
                    ui.icon(if ok { IconName::Check } else { IconName::Alert })
                        .size(px("fs-body"))
                        .text_color(if ok { colors.diff_add } else { colors.error });
                    ui.text(message.as_str())
                        .w_fill()
                        .text_size(px("fs-desc"))
                        .text_color(colors.primary);
                });
        });
    }

    fn clear_test(&mut self) {
        // Dropping the receiver prevents a late result for an old draft from
        // being displayed next to a new address.
        self.testing = None;
        self.notice = None;
    }

    fn poll(&mut self) {
        if let Some(result) = self.inspection.as_ref().and_then(Job::poll) {
            self.inspection = None;
            self.route = result
                .map(|route| route.label())
                .unwrap_or_else(|error| error);
        }
        if let Some(result) = self.testing.as_ref().and_then(Job::poll) {
            self.testing = None;
            self.notice = Some(match result {
                Ok(route) => {
                    if !self.custom || self.active.as_deref() == Some(self.draft.trim()) {
                        self.inspection = None;
                        self.route = route.label();
                    }
                    route.outcome()
                }
                Err(error) => (false, error),
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn accepts_local_endpoints_and_rejects_invalid_schemes_ports_and_paths() {
        for (input, expected) in [
            (" 127.0.0.1:7890 ", "http://127.0.0.1:7890"),
            ("[::1]:7890", "http://[::1]:7890"),
            ("https://proxy.local:8081/", "https://proxy.local:8081"),
            ("socks5://127.0.0.1:1080", "socks5://127.0.0.1:1080"),
        ] {
            assert_eq!(normalize(input).unwrap(), expected);
        }
        for bad in [
            "",
            "unknown",
            "http://",
            "bad port:90",
            "127.0.0.1:0",
            "127.0.0.1:65536",
            "socks5://proxy",
            "ftp://test:8080",
            "http://host/path",
            "https://host/?secret=value",
        ] {
            assert!(normalize(bad).is_err(), "{bad}");
        }
    }
}
