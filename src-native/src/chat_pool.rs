use std::time::{Duration, Instant};

use cpui::Waker;

use crate::{
    chat::{Chat, same_path},
    projects::Projects,
};

const IDLE_GRACE: Duration = Duration::from_secs(4);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BgStatus {
    pub running: bool,
    pub waiting_input: bool,
}

struct BgEntry {
    chat: Chat,
    idle_since: Option<Instant>,
}

#[derive(Default)]
pub struct BackgroundPool {
    entries: Vec<BgEntry>,
    pub(crate) views: crate::session_views::RecentViews,
}

impl BackgroundPool {
    pub fn push(&mut self, chat: Chat) {
        if let Some(path) = chat
            .session_file
            .as_deref()
            .or(chat.session.as_deref())
            .map(str::to_owned)
        {
            self.entries
                .retain(|e| !matches_session_path(&e.chat, &path));
        }
        let idle_since = (!chat.has_pending_work()).then(Instant::now);
        self.entries.push(BgEntry { chat, idle_since });
    }

    pub fn take_matching(&mut self, cwd: &str, session: Option<&str>) -> Option<Chat> {
        let path = session?;
        let idx = self
            .entries
            .iter()
            .position(|e| same_path(&e.chat.cwd, cwd) && matches_session_path(&e.chat, path))?;
        Some(self.entries.remove(idx).chat)
    }

    pub fn project_running(&self, active: &Chat, cwd: &str) -> bool {
        std::iter::once(active)
            .chain(self.entries.iter().map(|entry| &entry.chat))
            .any(|chat| (chat.busy() || chat.ui.compacting) && same_path(&chat.cwd, cwd))
    }

    pub fn status_for(&self, cwd: &str, path: &str) -> BgStatus {
        for entry in &self.entries {
            if same_path(&entry.chat.cwd, cwd) && matches_session_path(&entry.chat, path) {
                return BgStatus {
                    running: entry.chat.busy() || entry.chat.ui.compacting,
                    waiting_input: !entry.chat.requests.is_empty(),
                };
            }
        }
        BgStatus::default()
    }

    pub fn poll(&mut self) -> bool {
        let mut refresh = false;
        let now = Instant::now();
        let mut keep = Vec::with_capacity(self.entries.len());
        for mut entry in self.entries.drain(..) {
            if entry.chat.poll() {
                refresh = true;
            }
            if entry.chat.has_pending_work() {
                entry.idle_since = None;
                keep.push(entry);
                continue;
            }
            let since = *entry.idle_since.get_or_insert(now);
            if !entry.chat.has_worker()
                || (!entry.chat.loading_history && now.duration_since(since) >= IDLE_GRACE)
            {
                refresh |= entry.chat.session_persisted;
                self.views.save(&mut entry.chat);
                entry.chat.retire_worker();
                continue;
            }
            keep.push(entry);
        }
        self.entries = keep;
        refresh
    }

    pub fn ensure_sessions_visible(&self, projects: &mut Projects, waker: &Waker) {
        for entry in &self.entries {
            projects.ensure_session_visible(
                entry.chat.session_file.as_deref(),
                entry.chat.session_persisted,
                waker,
            );
        }
    }

    pub fn cancel_all_busy(&mut self) {
        for entry in &mut self.entries {
            if entry.chat.busy() {
                entry.chat.cancel();
            }
        }
    }

    pub fn stop_matching(&mut self, path: &str) {
        self.views.forget(path);
        self.entries
            .retain(|e| !matches_session_path(&e.chat, path));
    }

    pub fn rename_matching(&mut self, path: &str, name: &str) -> bool {
        if let Some(entry) = self
            .entries
            .iter_mut()
            .find(|e| matches_session_path(&e.chat, path))
            && entry.chat.connected
            && entry.chat.send_command(serde_json::json!({
                "type": "set_session_name",
                "id": "rename",
                "name": name,
            }))
        {
            entry.chat.session_name = Some(name.to_owned());
            return true;
        }
        false
    }

    pub fn has_entries(&self) -> bool {
        !self.entries.is_empty()
    }

    #[cfg(test)]
    pub fn len(&self) -> usize {
        self.entries.len()
    }
}

fn matches_session_path(chat: &Chat, path: &str) -> bool {
    chat.session_path().is_some_and(|p| same_path(p, path))
}

#[cfg(test)]
mod tests {
    use cpui::Waker;

    use super::*;
    use crate::{app::Piazza, protocol::Request};

    fn busy_session(cwd: &str, file: &str, prompt: &str) -> Chat {
        let mut chat = Chat::default();
        chat.connected = true;
        chat.cwd = cwd.into();
        chat.session_file = Some(file.into());
        chat.prompt = Some(prompt.into());
        chat.generating = true;
        chat.ui.start_turn();
        chat
    }

    #[test]
    fn switching_while_busy_detaches_to_background_and_reattaches_live() {
        let mut app = Piazza::new();
        let cwd = r"C:\Users\admin\Desktop".to_owned();
        let s1 = r"C:\Users\admin\.pi\agent\sessions\s1.jsonl".to_owned();
        let s2 = r"C:\Users\admin\.pi\agent\sessions\s2.jsonl".to_owned();
        app.cwd = cwd.clone();
        app.selected = Some(s1.clone());
        app.chat = busy_session(&cwd, &s1, "正在安装游戏");
        app.chat.stream = "已开始下载…".into();

        // 点击同一条正在运行的会话保持原地不动，不会重复入后台池
        let waker = Waker::new(|| {});
        app.switch_to(cwd.clone(), Some(s1.clone()), "会话1".into(), &waker);
        assert_eq!(app.bg_chats.len(), 0);
        assert!(app.bg_chats.project_running(&app.chat, &cwd));
        assert!(!app.bg_chats.project_running(&app.chat, "other"));
        assert_eq!(app.chat.stream, "已开始下载…");

        // 切到另一条会话：s1 进入后台池继续运行，侧栏仍显示运行态
        app.switch_to(cwd.clone(), Some(s2.clone()), "会话2".into(), &waker);
        assert_eq!(app.bg_chats.len(), 1);
        assert_eq!(app.selected.as_deref(), Some(s2.as_str()));
        assert!(app.bg_chats.status_for(&cwd, &s1).running);
        assert!(app.bg_chats.project_running(&Chat::default(), &cwd));
        assert!(!app.bg_chats.status_for(&cwd, &s2).running);

        // 在 s2 也在跑时再切回 s1：s2 进后台，s1 带着实时流无缝回到前台
        app.chat.session_file = Some(s2.clone());
        app.chat.generating = true;
        app.chat.prompt = Some("第二个任务".into());
        app.switch_to(cwd.clone(), Some(s1.clone()), "会话1".into(), &waker);
        assert_eq!(app.bg_chats.len(), 1);
        assert_eq!(app.chat.session_file.as_deref(), Some(s1.as_str()));
        assert_eq!(app.chat.stream, "已开始下载…");
        assert!(app.bg_chats.status_for(&cwd, &s2).running);

        // 新开对话不会误接回后台会话，而是把当前运行中会话也转入后台
        app.switch_to(cwd.clone(), None, String::new(), &waker);
        assert_eq!(app.bg_chats.len(), 2);
        assert_eq!(app.selected, None);
        assert!(app.bg_chats.status_for(&cwd, &s1).running);
        assert!(app.bg_chats.status_for(&cwd, &s2).running);
    }

    #[test]
    fn background_pool_reports_waiting_input_and_stops_on_delete() {
        let mut pool = BackgroundPool::default();
        let cwd = r"C:\Users\admin\Desktop";
        let s1 = r"C:\Users\admin\.pi\agent\sessions\s1.jsonl";
        let mut chat = busy_session(cwd, s1, "需要确认");
        chat.requests.push_back(Request {
            id: "r1".into(),
            method: "confirm".into(),
            title: "确认执行".into(),
            ..Request::default()
        });
        pool.push(chat);

        let st = pool.status_for(cwd, s1);
        assert!(st.running);
        assert!(st.waiting_input);

        pool.stop_matching(s1);
        assert_eq!(pool.len(), 0);
        assert_eq!(pool.status_for(cwd, s1), BgStatus::default());
    }
}
