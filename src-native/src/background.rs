use std::sync::mpsc::{self, Receiver, TryRecvError};

use cpui::Waker;

pub struct Job<T>(Receiver<Result<T, String>>);

impl<T: Send + 'static> Job<T> {
    pub fn run(waker: Waker, work: impl FnOnce() -> Result<T, String> + Send + 'static) -> Self {
        let (send, receive) = mpsc::channel();
        std::thread::spawn(move || {
            let _ = send.send(work());
            waker.wake();
        });
        Self(receive)
    }

    pub fn poll(&self) -> Option<Result<T, String>> {
        match self.0.try_recv() {
            Ok(result) => Some(result),
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => Some(Err("后台操作已退出".into())),
        }
    }
}
