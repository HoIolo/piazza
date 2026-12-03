use std::{
    sync::{
        Arc, OnceLock,
        atomic::{AtomicU64, Ordering},
        mpsc as std_mpsc,
    },
    thread::{self, JoinHandle},
};

use cpui::Waker;
use serde_json::{Value, json};
use tokio::{
    io::{AsyncBufReadExt, BufReader},
    net::{TcpListener, TcpStream},
    sync::{Mutex, mpsc},
};

use super::{
    helper::HelperBridge,
    helper_events::handle_helper,
    model::{CuCmd, CuData, CuUpdate, generate_token, remove_window, sorted_windows},
    telemetry::handle_telemetry,
};

static ENDPOINT: OnceLock<(u16, String)> = OnceLock::new();

pub fn endpoint() -> Option<&'static (u16, String)> {
    ENDPOINT.get()
}

pub fn spawn(
    waker: Waker,
) -> (
    mpsc::UnboundedSender<CuCmd>,
    std_mpsc::Receiver<CuUpdate>,
    Option<JoinHandle<()>>,
) {
    let (cmd_tx, cmd_rx) = mpsc::unbounded_channel();
    let (upd_tx, upd_rx) = std_mpsc::channel();
    let (ready_tx, ready_rx) = std_mpsc::sync_channel::<Option<(u16, String)>>(1);
    let handle = thread::Builder::new()
        .name("piazza-ocu-telemetry".into())
        .spawn(move || run_thread(ready_tx, cmd_rx, upd_tx, waker))
        .ok();
    if let Ok(Some(ep)) = ready_rx.recv() {
        let _ = ENDPOINT.set(ep);
    }
    (cmd_tx, upd_rx, handle)
}

fn run_thread(
    ready: std_mpsc::SyncSender<Option<(u16, String)>>,
    cmds: mpsc::UnboundedReceiver<CuCmd>,
    updates: std_mpsc::Sender<CuUpdate>,
    waker: Waker,
) {
    let Ok(rt) = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    else {
        let _ = ready.send(None);
        return;
    };
    rt.block_on(async move {
        let Ok(listener) = TcpListener::bind("127.0.0.1:0").await else {
            let _ = ready.send(None);
            return;
        };
        let port = listener.local_addr().map_or(0, |a| a.port());
        let token = generate_token();
        let _ = ready.send((port > 0).then(|| (port, token.clone())));
        if port > 0 {
            run(listener, token, cmds, move |upd| {
                if updates.send(upd).is_ok() {
                    waker.wake();
                }
            })
            .await;
        }
    });
}

#[derive(Clone)]
pub struct ServiceCtx {
    pub token: String,
    pub data: Arc<Mutex<CuData>>,
    pub helper: Arc<Mutex<HelperBridge>>,
    pub helper_tx: mpsc::UnboundedSender<Value>,
    pub idle_gen: Arc<AtomicU64>,
    pub publish: Arc<dyn Fn(CuUpdate) + Send + Sync>,
}

impl ServiceCtx {
    pub fn emit_state(&self, data: &CuData) {
        (self.publish)(CuUpdate::Windows(sorted_windows(data)));
    }

    pub async fn send_helper(&self, cmd: Value) {
        self.helper.lock().await.send(cmd, &self.helper_tx).await;
    }
}

async fn run(
    listener: TcpListener,
    token: String,
    mut cmds: mpsc::UnboundedReceiver<CuCmd>,
    publish: impl Fn(CuUpdate) + Send + Sync + 'static,
) {
    let (helper_tx, mut helper_rx) = mpsc::unbounded_channel();
    let ctx = ServiceCtx {
        token,
        data: Arc::new(Mutex::new(CuData::default())),
        helper: Arc::new(Mutex::new(HelperBridge::default())),
        helper_tx,
        idle_gen: Arc::new(AtomicU64::new(0)),
        publish: Arc::new(publish),
    };
    let hctx = ctx.clone();
    tokio::spawn(async move {
        while let Some(msg) = helper_rx.recv().await {
            handle_helper(&hctx, msg).await;
        }
    });
    loop {
        tokio::select! {
            accepted = listener.accept() => if let Ok((stream, _)) = accepted {
                tokio::spawn(handle_conn(stream, ctx.clone()));
            },
            cmd = cmds.recv() => match cmd {
                Some(CuCmd::Focus(wid)) => ctx.send_helper(json!({ "cmd": "focus", "windowId": wid })).await,
                Some(CuCmd::Unwatch(wid)) => {
                    let mut data = ctx.data.lock().await;
                    remove_window(&mut data, wid);
                    ctx.emit_state(&data);
                    drop(data);
                    ctx.send_helper(json!({ "cmd": "unwatch", "windowId": wid })).await;
                }
                Some(CuCmd::Shutdown) | None => {
                    ctx.idle_gen.fetch_add(1, Ordering::SeqCst);
                    ctx.helper.lock().await.shutdown().await;
                    break;
                }
            }
        }
    }
}

async fn handle_conn(stream: TcpStream, ctx: ServiceCtx) {
    let mut lines = BufReader::new(stream).lines();
    while let Ok(Some(line)) = lines.next_line().await {
        if let Ok(msg) = serde_json::from_str::<Value>(&line)
            && msg.get("token").and_then(Value::as_str) == Some(ctx.token.as_str())
        {
            handle_telemetry(&ctx, msg).await;
        }
    }
}
