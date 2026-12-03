use cpui::{IconName, Ui};

use crate::{
    chat::Chat,
    sessions::ProjectGroup,
    sidebar_menu_ui::{group_label, menu_item, menu_sep},
    skin,
};

pub struct MentionItems {
    pub skills: Vec<(String, String)>,
    pub hits: Vec<(String, String, String)>,
    pub sessions: Vec<(String, String)>,
}

impl MentionItems {
    pub fn collect(chat: &Chat, projects: &[ProjectGroup], query: &str) -> Self {
        let q = query.trim().to_lowercase();
        let skills = chat
            .commands
            .iter()
            .filter(|c| {
                q.is_empty()
                    || c.name.to_lowercase().contains(&q)
                    || c.description.to_lowercase().contains(&q)
            })
            .take(8)
            .map(|c| (format!("/{}", c.name), c.description.clone()))
            .collect();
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
    let colors = skin::palette(ui.theme().is_dark());
    if show_disk {
        group_label(ui, "添加");
        if menu_item(ui, IconName::Paperclip, "文件和文件夹", None, false).clicked() && open {
            *pick_disk = true;
        }
        menu_sep(ui);
    }
    if !items.skills.is_empty() {
        group_label(ui, "技能与提示词");
        for (label, hint) in &items.skills {
            let h = (!hint.is_empty()).then_some(hint.as_str());
            if menu_item(ui, IconName::Sparkle, label, h, false).clicked() && open {
                *chosen = Some(label.clone());
            }
        }
    }
    if !items.hits.is_empty() {
        group_label(ui, "文件");
        for (path, name, dir) in &items.hits {
            let h = (!dir.is_empty()).then_some(dir.as_str());
            if menu_item(ui, IconName::FileCode, name, h, false).clicked() && open {
                *chosen = Some(format!("@{path}"));
            }
        }
    }
    if !items.sessions.is_empty() {
        group_label(ui, "会话记录");
        for (title, proj) in &items.sessions {
            if menu_item(ui, IconName::MessageSquare, title, Some(proj), false).clicked() && open {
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
