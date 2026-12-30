use cpui::{IconName, Ui};

use super::{file_pane::Files, review_pane::Review, side_chat::SideChat, terminal_pane::Terminal};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Files,
    Review,
    SideChat,
    Browser,
    Terminal,
    Swarm,
}

impl Kind {
    pub const MENU: [Self; 4] = [Self::Files, Self::SideChat, Self::Browser, Self::Terminal];
    pub fn meta(self) -> (&'static str, IconName) {
        match self {
            Self::Files => ("文件", IconName::FileText),
            Self::Review => ("审阅", IconName::GitBranch),
            Self::SideChat => ("侧边聊天", IconName::MessageCircle),
            Self::Browser => ("浏览器", IconName::Globe),
            Self::Terminal => ("终端", IconName::Terminal),
            Self::Swarm => ("蜂巢", IconName::Diagram),
        }
    }
}

enum Content {
    Files(Files),
    Review(Review),
    Side(Box<SideChat>),
    #[cfg(any(windows, target_os = "macos"))]
    Browser(Box<super::browser::Browser>),
    #[cfg(not(any(windows, target_os = "macos")))]
    Browser,
    Terminal(Terminal),
    Swarm,
}

pub fn next_index(tabs: &[Tab], kind: Kind) -> usize {
    tabs.iter()
        .filter(|tab| tab.kind == kind)
        .map(|tab| tab.index)
        .max()
        .unwrap_or(0)
        + 1
}

pub fn hide_all(tabs: &mut [Tab]) {
    for tab in tabs {
        tab.hide();
    }
}

pub fn stop_all_media(tabs: &mut [Tab]) {
    for tab in tabs {
        tab.stop_media();
    }
}

pub struct Tab {
    pub id: u64,
    pub index: usize,
    pub kind: Kind,
    content: Content,
}

impl Tab {
    pub fn new(id: u64, index: usize, kind: Kind) -> Self {
        let content = match kind {
            Kind::Files => Content::Files(Files::default()),
            Kind::Review => Content::Review(Review::default()),
            Kind::SideChat => Content::Side(Box::default()),
            #[cfg(any(windows, target_os = "macos"))]
            Kind::Browser => Content::Browser(Box::default()),
            #[cfg(not(any(windows, target_os = "macos")))]
            Kind::Browser => Content::Browser,
            Kind::Terminal => Content::Terminal(Terminal::default()),
            Kind::Swarm => Content::Swarm,
        };
        Self {
            id,
            index,
            kind,
            content,
        }
    }

    pub fn poll(&mut self) {
        if let Content::Side(chat) = &mut self.content {
            chat.poll();
        }
    }

    pub fn is_busy(&self) -> bool {
        matches!(&self.content, Content::Side(chat) if chat.is_busy())
    }

    pub fn is_waiting_input(&self) -> bool {
        matches!(&self.content, Content::Side(chat) if chat.is_waiting_input())
    }

    pub fn has_pending_work(&self) -> bool {
        matches!(&self.content, Content::Side(chat) if chat.has_pending_work())
    }

    pub fn cancel_busy(&mut self) {
        if let Content::Side(chat) = &mut self.content {
            chat.cancel();
        }
    }

    #[cfg(test)]
    pub(super) fn set_busy_for_test(&mut self, busy: bool) {
        if let Content::Side(chat) = &mut self.content {
            chat.set_busy_for_test(busy);
        }
    }

    pub fn has_content(&self) -> bool {
        matches!(&self.content, Content::Side(chat) if chat.has_content())
    }

    pub fn hide(&mut self) {
        match &mut self.content {
            Content::Files(files) => files.hide(),
            #[cfg(any(windows, target_os = "macos"))]
            Content::Browser(browser) => browser.hide(),
            _ => {}
        }
    }

    pub fn stop_media(&mut self) {
        if let Content::Files(files) = &mut self.content {
            files.stop_media();
        }
    }

    pub fn is_video_preview(&self) -> bool {
        matches!(&self.content, Content::Files(files) if files.is_video_preview())
    }

    #[cfg(test)]
    pub fn media_bounds(&self) -> Option<cpui::Rect> {
        match &self.content {
            Content::Files(files) => files.media_bounds(),
            _ => None,
        }
    }

    pub fn navigate(&mut self, _path: String) {
        #[cfg(any(windows, target_os = "macos"))]
        if let Content::Browser(browser) = &mut self.content {
            browser.navigate(_path);
        }
    }

    pub fn open_review(&mut self, path: Option<String>) {
        if let Content::Review(review) = &mut self.content {
            review.open(path);
        }
    }

    pub fn open_file(&mut self, path: String) {
        if let Content::Files(files) = &mut self.content {
            files.open_file(path);
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn ui(
        &mut self,
        ui: &mut Ui<'_>,
        cwd: &str,
        session: Option<&str>,
        trust: &str,
        projects: &[crate::sessions::ProjectGroup],
        width: f32,
        covered: bool,
        swarm: &mut crate::swarm::SwarmState,
    ) -> (Option<String>, Option<crate::swarm::SwarmUiAction>) {
        match &mut self.content {
            Content::Files(files) => return (files.view(ui, cwd, covered), None),
            Content::Review(review) => review.view(ui, cwd),
            Content::Side(chat) => chat.ui(ui, cwd, session, width, trust, projects, self.id),
            #[cfg(any(windows, target_os = "macos"))]
            Content::Browser(browser) => return (browser.view(ui, cwd, covered), None),
            #[cfg(not(any(windows, target_os = "macos")))]
            Content::Browser => {
                ui.text("当前平台不支持嵌入浏览器。");
            }
            Content::Terminal(terminal) => terminal.workspace_view(ui, cwd),
            Content::Swarm => {
                let inner_w = (width - crate::skin::layout().small * 2.0).max(240.0);
                return (None, crate::swarm::panel::render(ui, swarm, inner_w));
            }
        }
        (None, None)
    }
}
