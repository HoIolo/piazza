use std::sync::Arc;

use serde::Serialize;
use serde_json::Value;
use tokio::sync::OnceCell;

use super::{engine::Engine, live_reply::LiveReplies};
use crate::pi_runtime_command::Runtime;

type Sink = dyn Fn(&'static str, Value) + Send + Sync;

#[derive(Clone)]
pub(crate) struct Host(Arc<State>);

struct State {
    engine: OnceCell<Arc<Engine>>,
    runtime: Runtime,
    replies: LiveReplies,
    send: Arc<Sink>,
}

impl Host {
    pub(crate) fn new(
        runtime: Runtime,
        send: impl Fn(&'static str, Value) + Send + Sync + 'static,
    ) -> Self {
        Self(Arc::new(State {
            engine: OnceCell::new(),
            runtime,
            replies: LiveReplies::default(),
            send: Arc::new(send),
        }))
    }

    pub(super) fn state(&self) -> &OnceCell<Arc<Engine>> {
        &self.0.engine
    }

    pub(super) fn runtime(&self) -> &Runtime {
        &self.0.runtime
    }

    pub(super) fn replies(&self) -> &LiveReplies {
        &self.0.replies
    }

    pub(super) fn emit(&self, event: &'static str, value: impl Serialize) -> serde_json::Result<()> {
        (self.0.send)(event, serde_json::to_value(value)?);
        Ok(())
    }
}
