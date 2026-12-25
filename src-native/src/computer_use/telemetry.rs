use std::sync::atomic::Ordering;

use base64::Engine;
use serde_json::{Value, json};

use super::{
    helper_events::{clear_all, on_turn_end},
    model::{
        ControlledWindow, CuUpdate, SYNTHETIC_ID_BASE, clear_synthetic_windows, now_ms,
        synthetic_window_id,
    },
    service::ServiceCtx,
};

const STREAM_GAP_MS: u64 = 2000;

pub async fn handle_telemetry(ctx: &ServiceCtx, msg: Value) {
    match msg.get("event").and_then(Value::as_str).unwrap_or("") {
        "action_start" => on_action_start(ctx, msg).await,
        "action_end" => on_action_end(ctx, msg).await,
        "turn_end" => on_turn_end(ctx).await,
        "reset" | "mcp_exit" => {
            ctx.idle_gen.fetch_add(1, Ordering::SeqCst);
            clear_all(ctx).await;
        }
        _ => {}
    }
}

async fn on_action_start(ctx: &ServiceCtx, msg: Value) {
    ctx.idle_gen.fetch_add(1, Ordering::SeqCst);
    let Some(app) = msg
        .get("appName")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
    else {
        return;
    };
    let req_wid = msg
        .get("windowId")
        .and_then(Value::as_u64)
        .map(|v| v as u32);
    let label = msg
        .get("label")
        .and_then(Value::as_str)
        .unwrap_or("正在操作")
        .to_owned();
    let watch_wid = {
        let mut data = ctx.data.lock().await;
        let wid = match req_wid {
            Some(id) if id > 0 => {
                clear_synthetic_windows(&mut data, id, &[app]);
                id
            }
            _ => *data
                .app_to_window
                .entry(app.to_lowercase())
                .or_insert_with(|| synthetic_window_id(app)),
        };
        let entry = data.windows.entry(wid).or_insert_with(|| ControlledWindow {
            window_id: wid,
            app_name: app.to_owned(),
            title: String::new(),
            active: true,
            last_action: label.clone(),
            updated_at: now_ms(),
            stream_error: None,
        });
        (entry.active, entry.last_action, entry.updated_at) = (true, label.clone(), now_ms());
        ctx.emit_state(&data);
        (wid < SYNTHETIC_ID_BASE).then_some(wid)
    };
    let cursor = crate::config::host_visual_cursor(&msg);
    let coords = msg.get("coords").cloned().unwrap_or(Value::Null);
    let global_control = msg
        .get("globalControl")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    ctx.send_helper(json!({
        "cmd": "watch",
        "appName": app,
        "windowId": watch_wid,
        "label": label,
        "active": true,
        "visualCursor": cursor,
        "coords": coords,
        "globalControl": global_control,
    }))
    .await;
}

async fn on_action_end(ctx: &ServiceCtx, msg: Value) {
    let app = msg
        .get("appName")
        .and_then(Value::as_str)
        .map(str::trim)
        .unwrap_or("");
    let req_wid = msg
        .get("windowId")
        .and_then(Value::as_u64)
        .map(|v| v as u32);
    let label = msg
        .get("label")
        .and_then(Value::as_str)
        .unwrap_or("操作完成")
        .to_owned();
    let (fallback_wid, need_watch) = {
        let mut data = ctx.data.lock().await;
        let (wid, watch) = if let Some(id) = req_wid.filter(|&id| id > 0) {
            let carried = clear_synthetic_windows(&mut data, id, &[app]);
            let missing = !data.windows.contains_key(&id);
            if let Some(c) = carried {
                data.windows
                    .entry(id)
                    .or_insert(ControlledWindow { window_id: id, ..c });
            }
            (Some(id), missing)
        } else {
            (data.app_to_window.get(&app.to_lowercase()).copied(), false)
        };
        if let Some(id) = wid {
            if let Some(w) = data.windows.get_mut(&id) {
                (w.last_action, w.updated_at) = (label.clone(), now_ms());
            }
            ctx.emit_state(&data);
        }
        (wid, watch)
    };
    let point = msg.get("resolvedCoords").filter(|p| p.is_object());
    if (need_watch || point.is_some()) && let Some(wid) = fallback_wid {
        let cursor = crate::config::host_visual_cursor(&msg);
        ctx.send_helper(json!({
            "cmd": "watch", "appName": app, "windowId": wid,
            "label": label, "active": true, "visualCursor": cursor,
            "coords": point, "globalControl": msg.get("globalControl"),
        }))
        .await;
    }
    if let (Some(wid), Some(shot)) = (fallback_wid, msg.get("screenshot"))
        && let Some(raw) = shot
            .get("data")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
    {
        let recent = ctx
            .data
            .lock()
            .await
            .last_stream_frame_ms
            .get(&wid)
            .is_some_and(|&t| now_ms().saturating_sub(t) <= STREAM_GAP_MS);
        if !recent && let Ok(bytes) = base64::engine::general_purpose::STANDARD.decode(raw) {
            (ctx.publish)(CuUpdate::Frame {
                window_id: wid,
                bytes,
            });
        }
    }
}
