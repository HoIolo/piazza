use std::{
    sync::mpsc::{self, Receiver},
    time::Duration,
};

use cpui::Waker;

use crate::{
    chat::same_path,
    sessions::{self, ProjectGroup},
};

const SYNC_RETRY_LIMIT: u8 = 3;
const SYNC_RETRY_DELAY: Duration = Duration::from_millis(120);

#[derive(Default)]
pub struct Projects {
    pub(crate) startup: Option<crate::startup::Startup>,
    pub groups: Vec<ProjectGroup>,
    pub error: Option<String>,
    read: Option<Receiver<Result<Vec<ProjectGroup>, String>>>,
    initialized: bool,
    refresh_pending: Option<Waker>,
    sync_retries: u8,
}

impl Projects {
    pub(crate) fn starting(
        startup: crate::startup::Startup,
        read: Receiver<Result<Vec<ProjectGroup>, String>>,
    ) -> Self {
        Self {
            startup: Some(startup),
            read: Some(read),
            initialized: true,
            ..Self::default()
        }
    }

    pub fn loading(&self) -> bool {
        self.read.is_some()
    }

    pub fn settled_empty(&self) -> bool {
        self.initialized && self.read.is_none() && self.groups.is_empty()
    }

    pub fn start_if_needed(&mut self, waker: &Waker) {
        if let Some(startup) = &self.startup {
            startup.bind(waker);
        }
        if !self.initialized {
            self.initialized = true;
            self.refresh(waker);
        }
    }

    pub fn has_session(&self, path: &str) -> bool {
        self.groups
            .iter()
            .any(|g| g.sessions.iter().any(|s| same_path(&s.path, path)))
    }

    pub fn session_title(&self, path: Option<&str>) -> Option<&str> {
        let path = path?;
        self.groups
            .iter()
            .flat_map(|g| g.sessions.iter())
            .find(|s| same_path(&s.path, path))
            .map(|s| s.title.as_str())
            .filter(|t| !t.is_empty())
    }

    pub fn update_session_title(&mut self, path: &str, title: &str) {
        for group in &mut self.groups {
            for session in &mut group.sessions {
                if same_path(&session.path, path) {
                    session.title = title.to_owned();
                }
            }
        }
    }

    pub fn ensure_session_visible(
        &mut self,
        session_file: Option<&str>,
        persisted: bool,
        waker: &Waker,
    ) {
        if !persisted {
            self.sync_retries = 0;
            return;
        }
        let Some(path) = session_file else {
            return;
        };
        if self.has_session(path) {
            self.sync_retries = 0;
            return;
        }
        if self.sync_retries < SYNC_RETRY_LIMIT {
            self.sync_retries += 1;
            self.refresh_with_delay(waker, SYNC_RETRY_DELAY);
        }
    }

    pub fn refresh(&mut self, waker: &Waker) {
        self.sync_retries = 0;
        self.refresh_with_delay(waker, Duration::ZERO);
    }

    fn refresh_with_delay(&mut self, waker: &Waker, delay: Duration) {
        if self.read.is_some() {
            self.refresh_pending = Some(waker.clone());
            return;
        }

        let (send, receive) = mpsc::channel();
        let wake = waker.clone();
        match std::thread::Builder::new()
            .name("piazza-projects".into())
            .spawn(move || {
                if !delay.is_zero() {
                    std::thread::sleep(delay);
                }
                let _ = send.send(sessions::scan());
                wake.wake();
            }) {
            Ok(_) => self.read = Some(receive),
            Err(error) => self.error = Some(format!("无法读取项目：{error}")),
        }
    }

    pub fn poll(&mut self) -> bool {
        let Some(result) = self.read.as_ref().and_then(|read| read.try_recv().ok()) else {
            return false;
        };
        self.read = None;
        if let Some(waker) = self.refresh_pending.take() {
            self.refresh(&waker);
        }
        match result {
            Ok(groups) => {
                self.groups = groups;
                self.error = None;
                true
            }
            Err(error) => {
                self.startup = None;
                self.error = Some(error);
                false
            }
        }
    }
}
