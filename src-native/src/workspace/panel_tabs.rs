use cpui::{IconName, Ui};

use super::{file_pane::Files, review_pane::Review, side_chat::SideChat, terminal_pane::Terminal};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Files,
    Review,
    SideChat,
    Browser,
    Terminal,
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

    pub fn has_content(&self) -> bool {
        matches!(&self.content, Content::Side(chat) if chat.has_content())
    }

    pub fn hide(&mut self) {
        #[cfg(any(windows, target_os = "macos"))]
        if let Content::Browser(browser) = &mut self.content {
            browser.hide();
        }
    }

    pub fn navigate(&mut self, _path: String) {
        #[cfg(any(windows, target_os = "macos"))]
        if let Content::Browser(browser) = &mut self.content {
            browser.navigate(_path);
        }
    }

    pub fn ui(
        &mut self,
        ui: &mut Ui<'_>,
        cwd: &str,
        session: Option<&str>,
        trust: &str,
        width: f32,
        covered: bool,
    ) -> Option<String> {
        match &mut self.content {
            Content::Files(files) => return files.view(ui, cwd),
            Content::Review(review) => review.view(ui, cwd),
            Content::Side(chat) => chat.ui(ui, cwd, session, width, trust, self.id),
            #[cfg(any(windows, target_os = "macos"))]
            Content::Browser(browser) => browser.view(ui, cwd, covered),
            #[cfg(not(any(windows, target_os = "macos")))]
            Content::Browser => {
                ui.text("当前平台不支持嵌入浏览器。");
            }
            Content::Terminal(terminal) => terminal.workspace_view(ui, cwd),
        }
        None
    }
}
