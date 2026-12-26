use cpui::Ui;

use crate::{chat::Chat, composer_menu, sessions::ProjectGroup, skin};

pub struct MentionCommand {
    pub name: String,
    pub description: String,
    pub source: String,
}

pub struct MentionItems {
    pub skills: Vec<MentionCommand>,
    pub hits: Vec<(String, String, String)>,
    pub sessions: Vec<(String, String)>,
}

impl MentionItems {
    pub fn collect(chat: &Chat, projects: &[ProjectGroup], query: &str) -> Self {
        let q = query.trim().to_lowercase();
        let mut skills: Vec<MentionCommand> = chat
            .commands
            .iter()
            .filter(|c| !c.name.ends_with("-rpc") && !c.name.ends_with("_rpc"))
            .filter(|c| {
                q.is_empty()
                    || c.name.to_lowercase().contains(&q)
                    || c.description.to_lowercase().contains(&q)
            })
            .map(|c| MentionCommand {
                name: c.name.clone(),
                description: c.description.clone(),
                source: if !c.source.is_empty() {
                    c.source.clone()
                } else if c.name.starts_with("skill:") {
                    "skill".into()
                } else {
                    "extension".into()
                },
            })
            .collect();
        // Surface skills & prompt templates ahead of extension commands inside the context menu.
        skills.sort_by_key(|c| match c.source.as_str() {
            "skill" => 0u8,
            "prompt" => 1,
            _ => 2,
        });
        skills.truncate(8);

        let sessions = if q.is_empty() {
            Vec::new()
        } else {
            projects
                .iter()
                .flat_map(|p| {
                    p.sessions
                        .iter()
                        .map(move |s| (s.title.clone(), p.name.clone()))
                })
                .filter(|(title, _)| title.to_lowercase().contains(&q))
                .take(5)
                .collect()
        };
        let hits = chat
            .mention_search
            .hits()
            .iter()
            .map(|h| (h.path.replace('\\', "/"), h.name.clone(), h.dir.clone()))
            .collect();
        Self {
            skills,
            hits,
            sessions,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.skills.is_empty() && self.hits.is_empty() && self.sessions.is_empty()
    }
}

#[allow(clippy::too_many_arguments)]
pub fn render_list(
    ui: &mut Ui<'_>,
    items: &MentionItems,
    show_disk: bool,
    loading: bool,
    open: bool,
    pick_disk: &mut bool,
    chosen: &mut Option<String>,
) {
    let dark = ui.theme().is_dark();
    let colors = skin::palette(dark);
    let mut has_section = false;

    if show_disk {
        composer_menu::section_header(ui, "添加上下文", false);
        let icon = composer_menu::attach_icon();
        if composer_menu::row(
            ui,
            icon,
            "文件和文件夹",
            Some("上传本地文件或图片"),
            None,
            false,
        )
        .clicked()
            && open
        {
            *pick_disk = true;
        }
        has_section = true;
    }
    if !items.skills.is_empty() {
        composer_menu::section_header(ui, "技能与命令", has_section);
        for cmd in &items.skills {
            let icon = composer_menu::command_icon(&cmd.name, &cmd.source);
            let label = format!("/{}", cmd.name);
            let desc = (!cmd.description.is_empty()).then_some(cmd.description.as_str());
            let tag = composer_menu::source_tag(&cmd.source);
            if composer_menu::row(ui, icon, &label, desc, tag, false).clicked() && open {
                *chosen = Some(label);
            }
        }
        has_section = true;
    }
    if !items.hits.is_empty() {
        composer_menu::section_header(ui, "工作区文件", has_section);
        for (path, name, dir) in &items.hits {
            let icon = composer_menu::file_icon(name);
            let h = (!dir.is_empty()).then_some(dir.as_str());
            if composer_menu::row(ui, icon, name, h, None, false).clicked() && open {
                *chosen = Some(format!("@{path}"));
            }
        }
        has_section = true;
    }
    if !items.sessions.is_empty() {
        composer_menu::section_header(ui, "会话记录", has_section);
        for (title, proj) in &items.sessions {
            let icon = composer_menu::session_icon();
            if composer_menu::row(ui, icon, title, None, Some(proj), false).clicked() && open {
                *chosen = Some(title.clone());
            }
        }
    }
    if !show_disk && items.is_empty() && !loading {
        ui.row().w_fill().py(14.0).center().children(|ui| {
            ui.text("没有匹配项")
                .text_size(13.0)
                .text_color(colors.tertiary);
        });
    }
}
