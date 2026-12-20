use std::sync::{
    Arc, OnceLock,
    mpsc::{self, Receiver},
};

use crate::{computer_use::ComputerUse, projects::Projects, sessions, worker::Worker};
use cpui::Waker;

/// Start discovery before creating the native window. The first UI pass drains
/// anything that arrived before the real event loop was available.
pub(crate) struct Startup {
    target: Arc<OnceLock<Waker>>,
    worker: Receiver<(String, Worker)>,
}

impl Startup {
    pub(crate) fn begin(cu: &mut ComputerUse) -> Projects {
        let target = Arc::new(OnceLock::<Waker>::new());
        let relay = target.clone();
        let wake = Waker::new(move || {
            if let Some(waker) = relay.get() {
                waker.wake();
            }
        });
        // Pi reads the computer-use endpoint when its child process starts.
        cu.ensure_started(&wake);
        let (send, read) = mpsc::channel();
        let (prepared, worker) = mpsc::channel();
        let started = std::thread::Builder::new()
            .name("piazza-startup".into())
            .spawn(move || {
                let groups = sessions::scan_with_initial_project(|cwd| {
                    if let Ok(pi) = Worker::start(cwd.to_owned(), None, false, wake.clone()) {
                        if std::env::var_os("CPUI_TRACE").is_some() {
                            eprintln!("piazza: prewarm");
                        }
                        let _ = prepared.send((cwd.to_owned(), pi));
                    }
                });
                let _ = send.send(groups);
                wake.wake();
            });
        if started.is_err() {
            return Projects::default();
        }
        Projects::starting(Self { target, worker }, read)
    }

    pub(crate) fn bind(&self, waker: &Waker) {
        self.target.get_or_init(|| waker.clone());
    }

    pub(crate) fn take(self, cwd: &str) -> Option<Worker> {
        let (owner, worker) = self.worker.try_recv().ok()?;
        if crate::chat::same_path(&owner, cwd) {
            Some(worker)
        } else {
            worker.retire();
            None
        }
    }
}
