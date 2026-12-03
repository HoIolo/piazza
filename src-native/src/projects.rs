use std::sync::mpsc::{self, Receiver};

use cpui::Waker;

use crate::sessions::{self, ProjectGroup};

#[derive(Default)]
pub struct Projects {
    pub groups: Vec<ProjectGroup>,
    pub error: Option<String>,
    read: Option<Receiver<Result<Vec<ProjectGroup>, String>>>,
    initialized: bool,
    refresh_pending: Option<Waker>,
}

impl Projects {
    pub fn loading(&self) -> bool {
        self.read.is_some()
    }

    pub fn start_if_needed(&mut self, waker: &Waker) {
        if !self.initialized {
            self.initialized = true;
            self.refresh(waker);
        }
    }

    pub fn refresh(&mut self, waker: &Waker) {
        if self.read.is_some() {
            self.refresh_pending = Some(waker.clone());
            return;
        }

        let (send, receive) = mpsc::channel();
        let wake = waker.clone();
        match std::thread::Builder::new()
            .name("piazza-projects".into())
            .spawn(move || {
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
                self.error = Some(error);
                false
            }
        }
    }
}
