use cpui::Ui;

use crate::{files, form_controls, skin};

pub const DIALOG_KEY: &str = "file-pane-modal";

pub enum FileModal {
    Create {
        parent: String,
        directory: bool,
        draft: String,
        error: Option<String>,
    },
    Rename {
        path: String,
        directory: bool,
        draft: String,
        error: Option<String>,
    },
    Delete {
        path: String,
        name: String,
        directory: bool,
        error: Option<String>,
    },
}

pub enum Mutation {
    Created { parent: String },
    Changed { path: String, parent: String },
}

fn parent_dir(path: &str) -> String {
    let normalized = path.replace('\\', "/");
    normalized
        .rsplit_once('/')
        .map(|(p, _)| p.to_owned())
        .unwrap_or_default()
}

/// Renders the active create / rename / delete modal. Returns the workspace mutation if applied.
pub fn render(ui: &mut Ui<'_>, cwd: &str, modal: &mut Option<FileModal>) -> Option<Mutation> {
    let active = modal.as_mut()?;
    let title = match active {
        FileModal::Create { directory: true, .. } => "新建文件夹",
        FileModal::Create {
            directory: false, ..
        } => "新建文件",
        FileModal::Rename { directory: true, .. } => "重命名文件夹",
        FileModal::Rename {
            directory: false, ..
        } => "重命名文件",
        FileModal::Delete { directory: true, .. } => "删除文件夹？",
        FileModal::Delete {
            directory: false, ..
        } => "删除文件？",
    };
    let mut mutation = None;
    let mut close = false;
    ui.dialog(DIALOG_KEY).title(title).children(|ui| match active {
        FileModal::Create {
            parent,
            directory,
            draft,
            error,
        } => {
            let hint = if parent.is_empty() {
                "创建在项目根目录".to_owned()
            } else {
                format!("创建在 {}", parent.replace('\\', "/"))
            };
            let placeholder = if *directory {
                "输入文件夹名称"
            } else {
                "输入文件名，例如 notes.md"
            };
            let mut submit = false;
            form_controls::field(ui, "名称", Some(&hint), |ui| {
                submit = form_controls::text_input(ui, draft)
                    .placeholder(placeholder)
                    .autofocus()
                    .show()
                    .submitted();
            });
            match form_controls::footer(ui, error.as_deref(), "创建") {
                Some(false) => close = true,
                Some(true) => submit = true,
                None => {}
            }
            if submit {
                match files::create_workspace_entry(cwd, parent, draft, *directory) {
                    Ok(_) => {
                        mutation = Some(Mutation::Created {
                            parent: parent.clone(),
                        });
                        close = true;
                    }
                    Err(err) => *error = Some(err),
                }
            }
        }
        FileModal::Rename {
            path,
            draft,
            error,
            ..
        } => {
            let mut submit = false;
            form_controls::field(ui, "新名称", Some(&path.replace('\\', "/")), |ui| {
                submit = form_controls::text_input(ui, draft)
                    .placeholder("输入新名称")
                    .autofocus()
                    .show()
                    .submitted();
            });
            match form_controls::footer(ui, error.as_deref(), "重命名") {
                Some(false) => close = true,
                Some(true) => submit = true,
                None => {}
            }
            if submit {
                match files::rename_workspace_entry(cwd, path, draft) {
                    Ok(_) => {
                        mutation = Some(Mutation::Changed {
                            path: path.clone(),
                            parent: parent_dir(path),
                        });
                        close = true;
                    }
                    Err(err) => *error = Some(err),
                }
            }
        }
        FileModal::Delete {
            path,
            name,
            directory,
            error,
        } => {
            let colors = skin::palette(ui.theme().is_dark());
            let body = if *directory {
                format!("确定永久删除文件夹「{name}」及其中的全部内容？此操作不可撤销。")
            } else {
                format!("确定永久删除文件「{name}」？此操作不可撤销。")
            };
            ui.text(body).text_size(13.5).text_color(colors.primary).w_fill();
            ui.text(path.replace('\\', "/"))
                .text_size(12.0)
                .text_color(colors.tertiary)
                .truncate()
                .w_fill();
            match form_controls::footer(ui, error.as_deref(), "删除") {
                Some(false) => close = true,
                Some(true) => match files::delete_workspace_entry(cwd, path) {
                    Ok(()) => {
                        mutation = Some(Mutation::Changed {
                            path: path.clone(),
                            parent: parent_dir(path),
                        });
                        close = true;
                    }
                    Err(err) => *error = Some(err),
                },
                None => {}
            }
        }
    });
    if close {
        ui.close_dialog(DIALOG_KEY);
    }
    if !ui.is_dialog_open(DIALOG_KEY) {
        *modal = None;
    }
    mutation
}
