use cpui::Ui;
use serde_json::{Value, json};

use super::{primitives, system_exec::ensure_obj};
use crate::form_controls;

pub(super) fn computer_use(ui: &mut Ui<'_>, settings: &mut Value) -> bool {
    let mut enabled = settings["computerUse"]["enabled"].as_bool().unwrap_or(true);
    let mut cursor = settings["computerUse"]["visualCursor"]
        .as_bool()
        .unwrap_or(true);
    let mut changed = false;
    primitives::card(ui, Some("内置桌面控制（Open Computer Use）"), |ui| {
        if primitives::toggle_row(
            ui,
            "启用内置桌面控制",
            "开箱内置 MCP 工具集，可在后台操作桌面应用并在右上角显示实时预览",
            &mut enabled,
        ) {
            ensure_obj(settings, "computerUse")["enabled"] = json!(enabled);
            changed = true;
        }
        primitives::divider(ui);
        primitives::row(
            ui,
            "显示虚拟鼠标光标",
            Some("执行点击、输入与拖拽时在目标应用上展示轻量软件光标"),
            |ui| {
                if ui.switch(&mut cursor, "").disabled(!enabled).changed() {
                    ensure_obj(settings, "computerUse")["visualCursor"] = json!(cursor);
                    changed = true;
                }
            },
        );
    });
    changed
}

pub(super) fn shell(
    ui: &mut Ui<'_>,
    shells: &[crate::shells::ShellOption],
    settings: &mut Value,
) -> bool {
    let saved = settings["shellPath"].as_str().unwrap_or("").to_owned();
    let matched = shells
        .iter()
        .find(|item| item.path.eq_ignore_ascii_case(&saved));
    let mut options: Vec<_> = shells
        .iter()
        .map(|shell| (shell.path.as_str(), shell.label.as_str()))
        .collect();
    if !saved.is_empty() && matched.is_none() {
        options.push((&saved, "自定义路径"));
    }
    let mut selected = if saved.is_empty() {
        options.first().map_or("", |option| option.0)
    } else {
        &saved
    };
    let note = matched.map_or("未设置，Pi 会自己探测", |shell| {
        shell.note.as_str()
    });
    let mut next = None;
    primitives::card(ui, Some("终端 Shell"), |ui| {
        primitives::row(ui, "执行命令用的 Shell", Some(note), |ui| {
            if options.is_empty() {
                ui.text("未探测到可用 Shell").muted();
            } else if form_controls::select(ui, &mut selected, &options)
                .compact()
                .show()
            {
                next = Some(selected.to_owned());
            }
        });
        if matches!(matched, Some(shell) if shell.kind == "git-bash")
            && shells.iter().any(|item| item.kind == "wsl")
        {
            primitives::divider(ui);
            primitives::row(
                ui,
                "为什么推荐 Git Bash",
                Some(
                    "WSL 访问 C:、D: 盘要跨虚拟机，同一个目录的搜索、git 操作都会慢十几倍；项目本身在 WSL 文件系统里时才值得换过去。",
                ),
                |_| {},
            );
        }
    });
    if let Some(next) = next {
        settings["shellPath"] = json!(next);
        return true;
    }
    false
}
