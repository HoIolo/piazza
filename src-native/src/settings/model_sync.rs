use std::time::{Duration, Instant};

use cpui::{IconName, Ui};
use serde::Deserialize;
use serde_json::{Value, json};

use super::accounts_rpc::{AccountsRpc, Provider};
use crate::{skin, skin_tokens::px};

#[derive(Default)]
pub(super) struct CatalogSync {
    pub loading: bool,
    pub chat_refresh: bool,
    status: Status,
    error: bool,
    next_check: Option<Instant>,
}

#[derive(Default, Deserialize)]
struct Status {
    bundled: String,
    updated: String,
    failed: usize,
    offline: bool,
    #[serde(default)]
    refreshed: bool,
    #[serde(default, rename = "nextCheck")]
    next_ms: u64,
}

#[derive(Deserialize)]
struct Update {
    status: Status,
    providers: Vec<Provider>,
}

impl AccountsRpc {
    pub(super) fn check_catalog_if_due(&mut self) {
        if !self.busy
            && !self.refreshing
            && self.sync.next_check.is_some_and(|at| Instant::now() >= at)
        {
            self.request_catalog(false);
        }
    }

    pub(super) fn request_catalog(&mut self, force: bool) {
        if self.sync.loading || self.worker.is_none() {
            return;
        }
        self.sync.loading = true;
        self.sync.next_check = None;
        self.sync.error = false;
        self.send(json!({"type":"refresh_catalog", "force":force}));
    }

    pub(super) fn receive_catalog(&mut self, result: Result<Value, String>) {
        self.sync.loading = false;
        let Some(update) = result
            .ok()
            .and_then(|v| serde_json::from_value::<Update>(v).ok())
        else {
            self.sync.error = true;
            self.sync.next_check = Some(Instant::now() + Duration::from_secs(5 * 60));
            return;
        };
        // Catalog requests can finish while a login or a local edit is active.
        // Never use a directory response to restore stale credentials or prompts.
        for incoming in update.providers {
            if let Some(p) = self.providers.iter_mut().find(|p| p.id == incoming.id)
                && p.catalog != incoming.catalog
            {
                p.catalog = incoming.catalog;
                self.sync.chat_refresh = true;
            }
        }
        self.sync.chat_refresh |= update.status.refreshed;
        self.sync.next_check = (!update.status.offline && update.status.next_ms > 0).then(|| {
            Instant::now() + Duration::from_millis(update.status.next_ms.clamp(1_000, 86_400_000))
        });
        self.sync.status = update.status;
        self.sync.error = false;
    }

    pub(super) fn catalog_header(&mut self, ui: &mut Ui<'_>) {
        let (colors, layout) = (skin::palette(ui.theme().is_dark()), skin::layout());
        let sync = &self.sync;
        let status = &sync.status;
        let failed = sync.error || status.failed != 0;
        let stamp = if status.updated.is_empty() && status.bundled.is_empty() {
            "内置模型目录".to_owned()
        } else if status.updated.is_empty() {
            format!("内置目录 {}", status.bundled)
        } else {
            format!("上次更新 {}", status.updated)
        };
        let label = if !self.loaded {
            "内置模型目录".to_owned()
        } else if sync.loading {
            "正在检查更新…".to_owned()
        } else if sync.error || (failed && status.updated.is_empty()) {
            "同步失败，沿用本地目录".to_owned()
        } else if failed {
            format!("{} 家未更新 · {}", status.failed, status.updated)
        } else if status.offline {
            format!("离线 · {stamp}")
        } else {
            stamp
        };
        let disabled =
            !self.loaded || self.worker.is_none() || self.busy || self.refreshing || sync.loading;
        let mut clicked = false;
        ui.row().gap(layout.medium).items_center().children(|ui| {
            let opacity = ui.animate_from(("catalog-status", &label), 0.0, 1.0, 1.0);
            ui.row()
                .gap(layout.tiny)
                .opacity(opacity)
                .items_center()
                .children(|ui| {
                    if sync.loading {
                        ui.spinner().size(px("fs-desc"));
                    }
                    ui.text(label.as_str()).text_size(px("fs-desc")).text_color(
                        if failed && !sync.loading {
                            colors.orange_access
                        } else {
                            colors.secondary
                        },
                    );
                });
            clicked = ui
                .button("刷新模型")
                .icon(IconName::Refresh)
                .small()
                .outline()
                .disabled(disabled)
                .clicked();
        });
        if clicked {
            self.request_catalog(true);
        }
    }
}
