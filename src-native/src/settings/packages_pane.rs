use cpui::{IconName, Ui};
use serde_json::{Value, json};

use super::{general::set_setting, primitives};
use crate::{agent_resources, form_controls, skin};

#[derive(Default)]
pub(super) struct PackagesPane {
    packages: Option<Vec<String>>,
    new_pkg: String,
    extensions: Option<Vec<agent_resources::ExtensionEntry>>,
    status: Option<String>,
}

impl PackagesPane {
    pub(super) fn ui(&mut self, ui: &mut Ui<'_>) -> bool {
        let exts = self
            .extensions
            .get_or_insert_with(|| agent_resources::list_local_extensions().unwrap_or_default());
        primitives::card(ui, Some("本地扩展目录"), |ui| {
            if exts.is_empty() {
                primitives::row(
                    ui,
                    "暂无本地扩展",
                    Some("可将扩展放入 agent/extensions 目录"),
                    |_| {},
                );
            } else {
                for (idx, entry) in exts.iter().enumerate() {
                    if idx > 0 {
                        primitives::divider(ui);
                    }
                    primitives::row(ui, &entry.name, Some(&entry.path), |_| {});
                }
            }
        });
        if self.packages.is_none() {
            let list = super::general::read_settings()
                .get("packages")
                .and_then(Value::as_array)
                .map(|arr| {
                    arr.iter()
                        .filter_map(|v| {
                            v.as_str().map(str::to_owned).or_else(|| {
                                v.get("source").and_then(Value::as_str).map(str::to_owned)
                            })
                        })
                        .collect()
                })
                .unwrap_or_default();
            self.packages = Some(list);
        }
        let (mut remove_idx, mut add_now) = (None, false);
        primitives::card(ui, Some("已安装的扩展包"), |ui| {
            let list = self.packages.as_ref().unwrap();
            if list.is_empty() {
                primitives::row(
                    ui,
                    "暂无扩展包",
                    Some("支持 npm 包名、Git 地址或本地路径"),
                    |_| {},
                );
            } else {
                for (idx, pkg) in list.iter().enumerate() {
                    if idx > 0 {
                        primitives::divider(ui);
                    }
                    primitives::row(ui, pkg, None, |ui| {
                        if ui
                            .button("移除")
                            .icon(IconName::Trash)
                            .icon_only()
                            .small()
                            .ghost()
                            .clicked()
                        {
                            remove_idx = Some(idx);
                        }
                    });
                }
            }
            primitives::divider(ui);
            ui.row()
                .w_fill()
                .px(skin::layout().gutter)
                .py(skin::layout().small)
                .gap(skin::layout().small)
                .items_center()
                .children(|ui| {
                    let entered = form_controls::text_input(ui, &mut self.new_pkg)
                        .placeholder("输入扩展包名或路径（如 @org/pi-ext）")
                        .compact()
                        .show()
                        .submitted();
                    let clicked = ui
                        .button("添加")
                        .primary()
                        .small()
                        .disabled(self.new_pkg.trim().is_empty())
                        .clicked();
                    if !self.new_pkg.trim().is_empty() && (entered || clicked) {
                        add_now = true;
                    }
                });
        });
        let mut changed = false;
        if let Some(idx) = remove_idx {
            self.packages.as_mut().unwrap().remove(idx);
            changed = self.save_packages();
        } else if add_now {
            let spec = self.new_pkg.trim().to_owned();
            self.packages.as_mut().unwrap().push(spec);
            self.new_pkg.clear();
            changed = self.save_packages();
        }
        if let Some(status) = &self.status {
            ui.text(status).text_sm().muted().w_fill();
        }
        changed
    }

    fn save_packages(&mut self) -> bool {
        let list = self.packages.clone().unwrap_or_default();
        match set_setting("packages", json!(list)) {
            Ok(()) => {
                self.status = Some("已更新扩展包列表".into());
                true
            }
            Err(e) => {
                self.status = Some(e);
                false
            }
        }
    }
}
