use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::Deserialize;
use serde_json::json;

use super::diagnostics;
use super::domain::{Mandate, TaskProgress, TicketEvent};
use super::engine::Engine;
use super::live_reply::{ReplyStream, ReplyTarget};
use super::model::{ModelRef, TaskInput};
use super::store::{decode, decode_opt, Store};
use super::subscriptions::read_mandate_conn;
use super::{chat, notify, string_error, Host};

const POLL_INTERVAL: Duration = Duration::from_secs(15);
const STALL_SECS: u64 = 240;
const ROUTINE_CHECK_SECS: u64 = 420;
const SLOW_CHECK_COOLDOWN_SECS: u64 = 240;
const MAX_NUDGES: i64 = 2;

#[derive(Debug, Clone)]
pub(super) struct RunningTaskProbe {
    pub task_id: i64,
    pub attempt: i64,
    pub workspace: String,
    pub goal: String,
    pub title: String,
    pub instruction: String,
    pub model: ModelRef,
    pub started_at: i64,
    pub progress: Option<TaskProgress>,
    pub mandate: Option<Mandate>,
    pub watchdog_nudges: i64,
    pub recent_events: Vec<TicketEvent>,
}

#[derive(Debug, PartialEq, Eq)]
pub(super) enum FastVerdict {
    Healthy,
    NeedsSlowCheck { reason: String },
    Nudge { message: String },
    Pause { reason: String, suggestion: String },
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SlowVerdict {
    verdict: String,
    #[serde(default)]
    reason: String,
    #[serde(default)]
    suggestion: String,
}

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as i64
}

pub(super) fn evaluate_fast_path(probe: &RunningTaskProbe, now: i64) -> FastVerdict {
    let elapsed_secs = ((now - probe.started_at).max(0) / 1000) as u64;
    let max_duration = probe
        .mandate
        .as_ref()
        .map_or(900, |m| m.max_duration_secs.max(120));
    let max_steps = probe.mandate.as_ref().map_or(40, |m| m.max_steps.max(8));

    if elapsed_secs > max_duration {
        return FastVerdict::Pause {
            reason: format!("执行耗时已超过授权上限（{elapsed_secs}s / {max_duration}s）"),
            suggestion: "可审阅已有进展后点击重试，或拆分更细的子任务。".into(),
        };
    }

    if let Some(progress) = &probe.progress {
        if progress.step > max_steps {
            return FastVerdict::Pause {
                reason: format!(
                    "执行步数已超过授权上限（第 {} 步 / 上限 {} 步）",
                    progress.step, max_steps
                ),
                suggestion: "请检查任务是否存在反复探索，补充更明确的边界后恢复。".into(),
            };
        }
    }

    let recent_errors: Vec<&str> = probe
        .recent_events
        .iter()
        .rev()
        .filter(|e| e.attempt == probe.attempt && e.kind == "tool_error")
        .take(3)
        .map(|e| e.summary.as_str())
        .collect();
    if recent_errors.len() >= 3
        && recent_errors
            .iter()
            .all(|s| normalized_prefix(s) == normalized_prefix(recent_errors[0]))
    {
        if probe.watchdog_nudges < MAX_NUDGES {
            return FastVerdict::Nudge {
                message: format!(
                    "看门狗检测到你已连续 3 次遇到相同错误（{}），请换一种排查思路，若信息不足请调用 ask_human 向用户确认。",
                    recent_errors[0].chars().take(120).collect::<String>()
                ),
            };
        }
        return FastVerdict::Pause {
            reason: format!(
                "连续多次重复同一工具报错且自动纠偏无效：{}",
                recent_errors[0].chars().take(120).collect::<String>()
            ),
            suggestion: "建议补充环境/需求说明后恢复执行，或取消重拆任务。".into(),
        };
    }

    let last_activity_ms = probe
        .recent_events
        .iter()
        .filter(|e| e.attempt == probe.attempt)
        .map(|e| e.created_at)
        .max()
        .or_else(|| probe.progress.as_ref().map(|p| p.updated_at))
        .unwrap_or(probe.started_at);
    let silent_secs = ((now - last_activity_ms).max(0) / 1000) as u64;
    if silent_secs >= STALL_SECS {
        return FastVerdict::NeedsSlowCheck {
            reason: format!("已连续 {silent_secs} 秒无新的进度事件"),
        };
    }

    let current_events_count = probe
        .recent_events
        .iter()
        .filter(|e| e.attempt == probe.attempt)
        .count();
    if elapsed_secs >= ROUTINE_CHECK_SECS && current_events_count >= 8 {
        return FastVerdict::NeedsSlowCheck {
            reason: format!("工单已运行 {elapsed_secs} 秒，执行例行进展与偏离检查"),
        };
    }

    FastVerdict::Healthy
}

fn normalized_prefix(raw: &str) -> String {
    raw.trim()
        .chars()
        .take(48)
        .collect::<String>()
        .to_lowercase()
}

impl Store {
    pub(super) fn running_tasks_for_watchdog(&self) -> rusqlite::Result<Vec<RunningTaskProbe>> {
        let mut query = self.db.prepare(
            "SELECT t.id, t.attempt, r.workspace, r.goal, t.input, r.model,
                    COALESCE(a.started_at, CAST(unixepoch('subsec') * 1000 AS INTEGER)),
                    t.progress, t.mandate_id, t.watchdog_nudges
             FROM tasks t
             JOIN runs r ON r.id = t.run_id
             LEFT JOIN attempts a ON a.task_id = t.id AND a.number = t.attempt
             WHERE t.status = 'running' AND t.local_test = 0",
        )?;
        let rows = query
            .query_map([], |row| {
                let input: TaskInput = decode(row, 4)?;
                Ok((
                    row.get::<_, i64>(0)?,
                    row.get::<_, i64>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                    input.title,
                    input.instruction,
                    decode::<ModelRef>(row, 5)?,
                    row.get::<_, i64>(6)?,
                    decode_opt::<TaskProgress>(row, 7)?,
                    row.get::<_, Option<i64>>(8)?,
                    row.get::<_, i64>(9)?,
                ))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        let mut probes = Vec::with_capacity(rows.len());
        for (
            task_id,
            attempt,
            workspace,
            goal,
            title,
            instruction,
            model,
            started_at,
            progress,
            mandate_id,
            watchdog_nudges,
        ) in rows
        {
            let mandate = mandate_id
                .map(|mid| read_mandate_conn(&self.db, mid))
                .transpose()?
                .flatten();
            let recent_events: Vec<TicketEvent> = self
                .task_events(task_id, 16)?
                .into_iter()
                .filter(|e| e.attempt == attempt)
                .collect();
            probes.push(RunningTaskProbe {
                task_id,
                attempt,
                workspace,
                goal,
                title,
                instruction,
                model,
                started_at,
                progress,
                mandate,
                watchdog_nudges,
                recent_events,
            });
        }
        Ok(probes)
    }
}

pub(super) async fn serve(app: Host, engine: Arc<Engine>) {
    let mut last_slow_check: HashMap<(i64, i64), i64> = HashMap::new();
    loop {
        tokio::time::sleep(POLL_INTERVAL).await;
        let probes = match engine
            .access(|store| store.running_tasks_for_watchdog().map_err(string_error))
            .await
        {
            Ok(probes) => probes,
            Err(error) => {
                eprintln!("Piazza watchdog scan: {error}");
                continue;
            }
        };
        let now = now_ms();
        last_slow_check.retain(|&(tid, att), _| {
            probes
                .iter()
                .any(|p| p.task_id == tid && p.attempt == att)
        });

        for probe in probes {
            match evaluate_fast_path(&probe, now) {
                FastVerdict::Healthy => {}
                FastVerdict::Nudge { message } => {
                    apply_nudge(&app, &engine, &probe, &message).await;
                }
                FastVerdict::Pause { reason, suggestion } => {
                    apply_pause(&app, &engine, &probe, &reason, &suggestion).await;
                }
                FastVerdict::NeedsSlowCheck { reason } => {
                    let key = (probe.task_id, probe.attempt);
                    let recently_checked = last_slow_check
                        .get(&key)
                        .is_some_and(|&ts| (now - ts) < (SLOW_CHECK_COOLDOWN_SECS as i64 * 1000));
                    if recently_checked {
                        continue;
                    }
                    last_slow_check.insert(key, now);
                    run_slow_check(&app, &engine, &probe, &reason).await;
                }
            }
        }
    }
}

async fn apply_nudge(app: &Host, engine: &Arc<Engine>, probe: &RunningTaskProbe, message: &str) {
    let task_id = probe.task_id;
    let attempt = probe.attempt;
    let text = message.to_owned();
    if let Ok(Some(run_id)) = engine
        .access(move |store| {
            store
                .inject_watchdog_nudge(task_id, attempt, &text)
                .map_err(string_error)
        })
        .await
    {
        engine.cancel_changed();
        notify(app, run_id);
    }
}

async fn apply_pause(
    app: &Host,
    engine: &Arc<Engine>,
    probe: &RunningTaskProbe,
    reason: &str,
    suggestion: &str,
) {
    let task_id = probe.task_id;
    let attempt = probe.attempt;
    let reason = reason.to_owned();
    let suggestion = suggestion.to_owned();
    if let Ok(Some(run_id)) = engine
        .access(move |store| {
            store
                .pause_by_watchdog(task_id, attempt, &reason, &suggestion)
                .map_err(string_error)
        })
        .await
    {
        engine.cancel_changed();
        notify(app, run_id);
    }
}

async fn run_slow_check(
    app: &Host,
    engine: &Arc<Engine>,
    probe: &RunningTaskProbe,
    trigger_reason: &str,
) {
    let runtime = app.runtime().clone();
    let mut stream = ReplyStream::new(
        app,
        &format!("watchdog-{}", probe.task_id),
        ReplyTarget::Reply {
            turn_id: -probe.task_id,
        },
    );
    let payload = json!({
        "kind": "watchdog",
        "model": probe.model,
        "thinkingLevel": probe.model.thinking_level,
        "goal": probe.goal,
        "title": probe.title,
        "instruction": probe.instruction,
        "triggerReason": trigger_reason,
        "nudges": probe.watchdog_nudges,
        "progress": probe.progress,
        "events": probe.recent_events,
    });
    let verdict: Result<SlowVerdict, String> =
        chat::request(&runtime, &probe.workspace, payload, &mut stream).await;
    if let Err(ref error) = verdict {
        diagnostics::record(
            "watchdog",
            &format!("task={} attempt={}", probe.task_id, probe.attempt),
            error,
        );
    }
    match verdict {
        Ok(verdict) => match verdict.verdict.as_str() {
            "nudge" if probe.watchdog_nudges < MAX_NUDGES && !verdict.suggestion.trim().is_empty() => {
                apply_nudge(app, engine, probe, &verdict.suggestion).await;
            }
            "pause" | "nudge" => {
                let reason = if verdict.reason.trim().is_empty() {
                    trigger_reason.to_owned()
                } else {
                    verdict.reason
                };
                apply_pause(app, engine, probe, &reason, &verdict.suggestion).await;
            }
            _ => {
                let task_id = probe.task_id;
                let attempt = probe.attempt;
                let note = if verdict.reason.trim().is_empty() {
                    "Watchdog 巡检通过：进展正常".into()
                } else {
                    format!("Watchdog 巡检通过：{}", verdict.reason)
                };
                let _ = engine
                    .access(move |store| {
                        store
                            .record_event(task_id, attempt, "watchdog_ok", &note, None)
                            .map_err(string_error)
                    })
                    .await;
            }
        },
        Err(_) if probe.watchdog_nudges < MAX_NUDGES => {
            apply_nudge(
                app,
                engine,
                probe,
                "已较长时间未回报进度，请汇报当前进展；如遇阻塞请直接调用 ask_human 向用户求助。",
            )
            .await;
        }
        Err(_) => {
            apply_pause(
                app,
                engine,
                probe,
                trigger_reason,
                "工单长时间无响应，建议检查日志后重试。",
            )
            .await;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::orchestration::domain::{MandateAccess, TicketEvent};

    fn sample_probe(started_at: i64) -> RunningTaskProbe {
        RunningTaskProbe {
            task_id: 7,
            attempt: 1,
            workspace: "/tmp/demo".into(),
            goal: "Fix bug".into(),
            title: "Fix crash".into(),
            instruction: "Investigate and patch".into(),
            model: ModelRef {
                provider: "demo".into(),
                id: "model".into(),
                thinking_level: None,
            },
            started_at,
            progress: None,
            mandate: Some(Mandate {
                id: 1,
                granted_by: "user_direct".into(),
                reason: "test".into(),
                access_mode: MandateAccess::IsolatedEdit,
                allowed_paths: vec![],
                allow_shell: true,
                max_steps: 10,
                max_duration_secs: 600,
                max_revisions: 2,
                can_publish: false,
                created_at: started_at,
            }),
            watchdog_nudges: 0,
            recent_events: vec![],
        }
    }

    #[test]
    fn fast_path_detects_step_budget_overflow() {
        let mut probe = sample_probe(1_000);
        probe.progress = Some(TaskProgress {
            phase: "tool".into(),
            tool: Some("read".into()),
            target: None,
            summary: "reading".into(),
            step: 11,
            updated_at: 20_000,
        });
        assert!(matches!(
            evaluate_fast_path(&probe, 25_000),
            FastVerdict::Pause { .. }
        ));
    }

    #[test]
    fn fast_path_nudges_on_repeated_tool_errors_then_pauses() {
        let mut probe = sample_probe(1_000);
        for i in 0..3 {
            probe.recent_events.push(TicketEvent {
                id: i + 1,
                task_id: 7,
                attempt: 1,
                kind: "tool_error".into(),
                summary: "ENOENT: missing src/foo.rs".into(),
                detail: None,
                created_at: 10_000 + i * 2_000,
            });
        }
        assert!(matches!(
            evaluate_fast_path(&probe, 20_000),
            FastVerdict::Nudge { .. }
        ));
        probe.watchdog_nudges = MAX_NUDGES;
        assert!(matches!(
            evaluate_fast_path(&probe, 20_000),
            FastVerdict::Pause { .. }
        ));
    }

    #[test]
    fn fast_path_triggers_slow_check_on_stall_after_shell_timeout_window() {
        let probe = sample_probe(1_000);
        // A 180s shell command must not trigger stall before returning to the worker.
        assert_eq!(evaluate_fast_path(&probe, 185_000), FastVerdict::Healthy);
        assert!(matches!(
            evaluate_fast_path(&probe, 250_000),
            FastVerdict::NeedsSlowCheck { .. }
        ));
    }

    #[test]
    fn fast_path_ignores_previous_attempt_events_after_resume() {
        let mut probe = sample_probe(100_000);
        probe.attempt = 2;
        for i in 0..8 {
            probe.recent_events.push(TicketEvent {
                id: i + 1,
                task_id: 7,
                attempt: 1,
                kind: "tool_error".into(),
                summary: "old attempt failure".into(),
                detail: None,
                created_at: 10_000 + i * 1_000,
            });
        }
        assert_eq!(evaluate_fast_path(&probe, 120_000), FastVerdict::Healthy);
    }
}
