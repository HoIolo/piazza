use cpui::Ui;

use super::primitives;
use crate::{data_dir, external, skin};

pub(super) fn shortcuts(ui: &mut Ui<'_>) {
    let m = if cfg!(target_os = "macos") {
        "⌘"
    } else {
        "Ctrl"
    };
    shortcut_card(
        ui,
        "通用与导航",
        &[
            ("新建对话", &[m, "N"]),
            ("打开项目目录", &[m, "O"]),
            ("命令面板 / 搜索会话", &[m, "K"]),
            ("展开 / 收起侧栏", &[m, "B"]),
            ("打开设置", &[m, ","]),
        ],
    );
    shortcut_card(
        ui,
        "聊天与输入",
        &[
            ("发送消息", &["Enter"]),
            ("换行", &["Shift", "Enter"]),
            ("强制发送", &[m, "Enter"]),
            ("停止当前生成", &["Esc", "Esc"]),
            ("引用工作区文件", &["@"]),
            ("斜杠命令", &["/"]),
        ],
    );
    shortcut_card(
        ui,
        "工作区面板",
        &[("切换底部终端", &[m, "T"]), ("切换右侧工作区", &[m, "\\"])],
    );
}

fn shortcut_card(ui: &mut Ui<'_>, title: &str, items: &[(&str, &[&str])]) {
    primitives::card(ui, Some(title), |ui| {
        for (idx, (label, keys)) in items.iter().enumerate() {
            if idx > 0 {
                primitives::divider(ui);
            }
            primitives::row(ui, label, None, |ui| primitives::kbd(ui, keys));
        }
    });
}

pub(super) fn about(ui: &mut Ui<'_>, updater: &mut crate::updater::Updater) {
    let colors = skin::palette(ui.theme().is_dark());
    let status = updater.about_status_text();
    let checking = matches!(updater.phase, crate::updater::UpdatePhase::Checking { .. });
    let has_modal_state = matches!(
        updater.phase,
        crate::updater::UpdatePhase::Available(_)
            | crate::updater::UpdatePhase::Downloading { .. }
            | crate::updater::UpdatePhase::Extracting { .. }
            | crate::updater::UpdatePhase::ReadyToInstall { .. }
    );
    let action_label = match &updater.phase {
        crate::updater::UpdatePhase::Checking { .. } => "检查中…",
        crate::updater::UpdatePhase::Available(_) => "查看新版本",
        crate::updater::UpdatePhase::Downloading { .. }
        | crate::updater::UpdatePhase::Extracting { .. } => "查看进度",
        crate::updater::UpdatePhase::ReadyToInstall { .. } => "重启更新",
        _ => "检查更新",
    };

    primitives::card(ui, Some("Piazza"), |ui| {
        primitives::row(ui, "当前版本", Some(&status), |ui| {
            ui.row().gap(8.0).items_center().children(|ui| {
                primitives::pill(
                    ui,
                    concat!("v", env!("CARGO_PKG_VERSION")),
                    colors.primary,
                    colors.hover,
                );
                let clicked = ui
                    .button(action_label)
                    .outline()
                    .small()
                    .disabled(checking)
                    .clicked();
                if clicked {
                    if has_modal_state {
                        updater.open_modal();
                    } else {
                        updater.check_manual(&ui.waker(), false);
                    }
                }
            });
        });
        primitives::divider(ui);
        let mut auto_check = updater.auto_check();
        if primitives::toggle_row(
            ui,
            "启动时自动检查更新",
            "每 12 小时静默检查一次 GitHub 新版本，发现更新时弹窗提醒",
            &mut auto_check,
        ) {
            updater.set_auto_check(auto_check);
        }
        primitives::divider(ui);
        primitives::row(
            ui,
            "发行说明与源码",
            Some("访问 GitHub Releases 查看更新记录"),
            |ui| {
                if ui.button("查看发行版本").outline().small().clicked() {
                    let _ = open::that_detached("https://github.com/HoIolo/piazza/releases");
                }
            },
        );
        if let Ok(dir) = data_dir::agent_dir() {
            primitives::divider(ui);
            let path = dir.to_string_lossy().into_owned();
            primitives::row(ui, "配置数据目录", Some(&path), |ui| {
                if ui.button("打开目录").outline().small().clicked() {
                    let _ = external::open_with("", &path);
                }
            });
        }
    });
}
