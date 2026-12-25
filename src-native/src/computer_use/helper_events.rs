use std::sync::atomic::Ordering;

use base64::Engine;
use serde_json::{Value, json};
use tokio::time::{Duration, sleep};

use super::{
    model::{ControlledWindow, CuUpdate, clear_synthetic_windows, now_ms, remove_window},
    service::ServiceCtx,
};

const IDLE_CLEAR: Duration = Duration::from_secs(60);

pub async fn clear_all(ctx: &ServiceCtx) {
    let mut data = ctx.data.lock().await;
    data.windows.clear();
    data.app_to_window.clear();
    data.last_stream_frame_ms.clear();
    ctx.emit_state(&data);
    drop(data);
    ctx.send_helper(json!({ "cmd": "clear" })).await;
}

pub async fn on_turn_end(ctx: &ServiceCtx) {
    {
        let mut data = ctx.data.lock().await;
        if data.windows.is_empty() {
            return;
        }
        for w in data.windows.values_mut() {
            w.active = false;
        }
        ctx.emit_state(&data);
    }
    ctx.send_helper(json!({ "cmd": "set_active", "active": false }))
        .await;
    let epoch = ctx.idle_gen.fetch_add(1, Ordering::SeqCst) + 1;
    let idle = ctx.clone();
    tokio::spawn(async move {
        sleep(IDLE_CLEAR).await;
        if idle.idle_gen.load(Ordering::SeqCst) != epoch
            || idle.data.lock().await.windows.values().any(|w| w.active)
        {
            return;
        }
        clear_all(&idle).await;
    });
}

pub async fn handle_helper(ctx: &ServiceCtx, msg: Value) {
    let kind = msg.get("type").and_then(Value::as_str).unwrap_or("");
    let Some(wid) = msg
        .get("windowId")
        .and_then(Value::as_u64)
        .map(|v| v as u32)
    else {
        return;
    };
    match kind {
        "window_info" => on_window_info(ctx, wid, &msg).await,
        "frame" => {
            if let Some(raw) = msg
                .get("data")
                .or_else(|| msg.get("jpeg"))
                .and_then(Value::as_str)
                && let Ok(bytes) = base64::engine::general_purpose::STANDARD.decode(raw)
            {
                let mut data = ctx.data.lock().await;
                data.last_stream_frame_ms.insert(wid, now_ms());
                if let Some(w) = data.windows.get_mut(&wid) {
                    w.stream_error = None;
                }
                drop(data);
                (ctx.publish)(CuUpdate::Frame {
                    window_id: wid,
                    bytes,
                });
            }
        }
        "stream_error" => {
            let err = msg
                .get("error")
                .and_then(Value::as_str)
                .unwrap_or("无法捕获窗口画面");
            let mut data = ctx.data.lock().await;
            if let Some(w) = data.windows.get_mut(&wid) {
                w.stream_error = Some(err.to_owned());
                ctx.emit_state(&data);
            }
        }
        "badge_stop" => {
            let mut data = ctx.data.lock().await;
            remove_window(&mut data, wid);
            ctx.emit_state(&data);
            (ctx.publish)(CuUpdate::StopRequested);
        }
        "window_closed" => {
            let mut data = ctx.data.lock().await;
            if remove_window(&mut data, wid) {
                ctx.emit_state(&data);
            }
        }
        _ => {}
    }
}

async fn on_window_info(ctx: &ServiceCtx, wid: u32, msg: &Value) {
    let req = msg
        .get("requestedApp")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim();
    let app = msg
        .get("appName")
        .and_then(Value::as_str)
        .unwrap_or("App")
        .to_owned();
    let title = msg
        .get("title")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_owned();
    if let Some(icon) = msg.get("appIcon").and_then(Value::as_str)
        && let Ok(png) = base64::engine::general_purpose::STANDARD.decode(icon)
    {
        (ctx.publish)(CuUpdate::Icon {
            window_id: wid,
            png,
        });
    }
    let mut data = ctx.data.lock().await;
    let carried = clear_synthetic_windows(&mut data, wid, &[req, app.as_str()]);
    let entry = data.windows.entry(wid).or_insert_with(|| ControlledWindow {
        window_id: wid,
        app_name: app.clone(),
        title: title.clone(),
        active: carried.as_ref().is_none_or(|c| c.active),
        last_action: carried
            .as_ref()
            .map_or_else(|| "已连接窗口".into(), |c| c.last_action.clone()),
        updated_at: carried.as_ref().map_or_else(now_ms, |c| c.updated_at),
        stream_error: None,
    });
    entry.app_name = app;
    if !title.is_empty() {
        entry.title = title;
    }
    entry.stream_error = None;
    ctx.emit_state(&data);
}
