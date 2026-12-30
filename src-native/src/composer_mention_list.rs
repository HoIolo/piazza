use cpui::{Color, Ui};

use crate::{
    chat::{Chat, same_path},
    composer_menu::{self, MenuIcon},
    composer_session_refs::SessionRef,
    sessions::ProjectGroup,
    skin,
    swarm::{
        model::{MemberStatus, SwarmPhase},
        pixel_bee,
    },
};

pub struct MentionWorker {
    pub name: String,
    pub subtitle: String,
    pub status: &'static str,
    pub color: Option<Color>,
}

pub struct MentionCommand {
    pub name: String,
    pub description: String,
    pub source: String,
}

pub struct MentionSession {
    pub reference: SessionRef,
    pub same_project: bool,
    pub already_attached: bool,
    pub modified_ms: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MentionSelection {
    Text(String),
    Session(SessionRef),
}

pub struct MentionItems {
    pub workers: Vec<MentionWorker>,
    pub skills: Vec<MentionCommand>,
    pub hits: Vec<(String, String, String)>,
    pub sessions: Vec<MentionSession>,
}

impl MentionItems {
    pub fn collect(
        chat: &Chat,
        projects: &[ProjectGroup],
        query: &str,
        busy: bool,
        inline: bool,
    ) -> Self {
        let q_owned = query.trim().to_lowercase();
        let q = q_owned.as_str();
        let mut workers = Vec::new();
        if let Some(view) = &chat.swarm.view
            && view.phase != SwarmPhase::Ended
        {
            let active_members: Vec<_> = view
                .members
                .iter()
                .filter(|m| m.status != MemberStatus::Retired)
                .collect();
            for m in &active_members {
                if q.is_empty()
                    || m.name.to_lowercase().contains(&q)
                    || m.title.to_lowercase().contains(&q)
                    || m.kind.label().contains(&q)
                {
                    let subtitle = if !m.title.trim().is_empty() {
                        m.title.clone()
                    } else if !m.current_action.trim().is_empty() {
                        m.current_action.clone()
                    } else {
                        m.kind.label().to_owned()
                    };
                    let color = Color::hex(pixel_bee::PALETTE[m.color_index % pixel_bee::PALETTE.len()]);
                    workers.push(MentionWorker {
                        name: m.name.clone(),
                        subtitle,
                        status: m.status.label(),
                        color: Some(color),
                    });
                }
            }
            if active_members.len() >= 2
                && (q.is_empty() || "all".contains(&q) || "全体".contains(&q))
            {
                workers.push(MentionWorker {
                    name: "all".into(),
                    subtitle: "广播给全部活跃工蜂".into(),
                    status: "全体",
                    color: None,
                });
            }
        }

        let mut skills: Vec<MentionCommand> = if busy && inline {
            Vec::new()
        } else {
            chat.commands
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
                .collect()
        };
        // Surface skills & prompt templates ahead of extension commands inside the context menu.
        skills.sort_by_key(|c| match c.source.as_str() {
            "skill" => 0u8,
            "prompt" => 1,
            _ => 2,
        });
        skills.truncate(8);

        let current_session = chat.session_path();
        let mut sessions: Vec<MentionSession> = projects
            .iter()
            .flat_map(|p| {
                let same_project = !chat.cwd.is_empty() && same_path(&p.cwd, &chat.cwd);
                p.sessions.iter().filter_map(move |s| {
                    if current_session.is_some_and(|cur| same_path(cur, &s.path)) {
                        return None;
                    }
                    let title_hit = q.is_empty() || s.title.to_lowercase().contains(&q);
                    let proj_hit = !q.is_empty() && p.name.to_lowercase().contains(&q);
                    if !title_hit && !proj_hit {
                        return None;
                    }
                    let already_attached = chat
                        .session_refs
                        .iter()
                        .any(|r| same_path(&r.path, &s.path));
                    Some(MentionSession {
                        reference: SessionRef {
                            title: s.title.clone(),
                            project: p.name.clone(),
                            path: s.path.clone(),
                        },
                        same_project,
                        already_attached,
                        modified_ms: s.modified_ms.max(s.created_ms),
                    })
                })
            })
            .collect();
        sessions.sort_by(|a, b| {
            let a_title = q.is_empty() || a.reference.title.to_lowercase().contains(&q);
            let b_title = q.is_empty() || b.reference.title.to_lowercase().contains(&q);
            b_title
                .cmp(&a_title)
                .then_with(|| b.same_project.cmp(&a.same_project))
                .then_with(|| b.modified_ms.cmp(&a.modified_ms))
        });
        sessions.truncate(if q.is_empty() { 5 } else { 6 });

        let hits = chat
            .mention_search
            .hits()
            .iter()
            .map(|h| (h.path.replace('\\', "/"), h.name.clone(), h.dir.clone()))
            .collect();
        Self {
            workers,
            skills,
            hits,
            sessions,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.workers.is_empty()
            && self.skills.is_empty()
            && self.hits.is_empty()
            && self.sessions.is_empty()
    }

    pub fn selectable_items(&self) -> Vec<MentionSelection> {
        let mut out = Vec::with_capacity(
            self.workers.len() + self.skills.len() + self.hits.len() + self.sessions.len(),
        );
        for w in &self.workers {
            out.push(MentionSelection::Text(format!("@{}", w.name)));
        }
        for cmd in &self.skills {
            out.push(MentionSelection::Text(format!("/{}", cmd.name)));
        }
        for (path, _, _) in &self.hits {
            out.push(MentionSelection::Text(format!("@{path}")));
        }
        for s in &self.sessions {
            out.push(MentionSelection::Session(s.reference.clone()));
        }
        out
    }
}

#[allow(clippy::too_many_arguments)]
pub fn render_list(
    ui: &mut Ui<'_>,
    items: &MentionItems,
    show_disk: bool,
    loading: bool,
    open: bool,
    active: Option<usize>,
    pick_disk: &mut bool,
    chosen: &mut Option<MentionSelection>,
) {
    let dark = ui.theme().is_dark();
    let colors = skin::palette(dark);
    let mut has_section = false;
    let mut row_idx = 0usize;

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
    if !items.workers.is_empty() {
        composer_menu::section_header(ui, "蜂巢工蜂", has_section);
        for w in &items.workers {
            let label = format!("@{}", w.name);
            let sub = (!w.subtitle.is_empty()).then_some(w.subtitle.as_str());
            let selected = active == Some(row_idx);
            let resp = match w.color {
                Some(dot) => composer_menu::dot_row(ui, dot, &label, sub, Some(w.status), selected),
                None => composer_menu::row(
                    ui,
                    MenuIcon::Hive,
                    &label,
                    sub,
                    Some(w.status),
                    selected,
                ),
            };
            if resp.clicked() && open {
                *chosen = Some(MentionSelection::Text(label));
            }
            row_idx += 1;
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
            let selected = active == Some(row_idx);
            if composer_menu::row(ui, icon, &label, desc, tag, selected).clicked() && open {
                *chosen = Some(MentionSelection::Text(label));
            }
            row_idx += 1;
        }
        has_section = true;
    }
    if !items.hits.is_empty() {
        composer_menu::section_header(ui, "工作区文件", has_section);
        for (path, name, dir) in &items.hits {
            let icon = composer_menu::file_icon(name);
            let h = (!dir.is_empty()).then_some(dir.as_str());
            let selected = active == Some(row_idx);
            if composer_menu::row(ui, icon, name, h, None, selected).clicked() && open {
                *chosen = Some(MentionSelection::Text(format!("@{path}")));
            }
            row_idx += 1;
        }
        has_section = true;
    }
    if !items.sessions.is_empty() {
        composer_menu::section_header(ui, "会话记录", has_section);
        for item in &items.sessions {
            let icon = composer_menu::session_icon();
            let selected = active == Some(row_idx);
            let meta = if item.already_attached {
                "已引用"
            } else {
                item.reference.project.as_str()
            };
            if composer_menu::row(
                ui,
                icon,
                &item.reference.title,
                None,
                Some(meta),
                selected,
            )
            .clicked()
                && open
            {
                *chosen = Some(MentionSelection::Session(item.reference.clone()));
            }
            row_idx += 1;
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
