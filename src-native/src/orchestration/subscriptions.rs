use rusqlite::{params, Connection, OptionalExtension, Transaction};

use super::domain::{
    AttentionItem, AttentionKind, AutonomyLevel, Mandate, MandateAccess, MandateDraft,
    SourceKind, TaskProgress, TicketEvent, WorkspacePolicy,
};
use super::model::{CheckStatus, Outcome, RunSnapshot, TaskAccess, TaskStatus, PROJECT_TEST};
use super::origin::Origin;
use super::queue::QUEUE_ORDER;
use super::store::{decode, decode_opt, encode, Store};
use super::string_error;

impl Store {
    pub(super) fn policy(&self, workspace: &str) -> rusqlite::Result<WorkspacePolicy> {
        let row: Option<(String, bool)> = self
            .db
            .query_row(
                "SELECT autonomy, allow_shell_checks FROM workspace_policies WHERE workspace = ?1",
                [workspace],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()?;
        Ok(match row {
            Some((autonomy, allow_shell_checks)) => WorkspacePolicy {
                workspace: workspace.to_owned(),
                autonomy: AutonomyLevel::parse(&autonomy),
                allow_shell_checks,
            },
            None => WorkspacePolicy::default_for(workspace.to_owned()),
        })
    }

    pub(super) fn set_policy(&self, policy: &WorkspacePolicy) -> rusqlite::Result<WorkspacePolicy> {
        self.db.execute(
            "INSERT INTO workspace_policies (workspace, autonomy, allow_shell_checks, updated_at)
             VALUES (?1, ?2, ?3, CAST(unixepoch('subsec') * 1000 AS INTEGER))
             ON CONFLICT(workspace) DO UPDATE SET
               autonomy = excluded.autonomy,
               allow_shell_checks = excluded.allow_shell_checks,
               updated_at = excluded.updated_at",
            params![
                policy.workspace,
                policy.autonomy.as_str(),
                policy.allow_shell_checks
            ],
        )?;
        self.policy(&policy.workspace)
    }

    pub(super) fn insert_mandate(
        tx: &Transaction<'_>,
        draft: &MandateDraft,
    ) -> rusqlite::Result<i64> {
        tx.execute(
            "INSERT INTO mandates (
                granted_by, reason, access_mode, allowed_paths,
                allow_shell, max_steps, max_duration_secs, max_revisions, can_publish
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![
                draft.granted_by,
                draft.reason,
                draft.access_mode.as_str(),
                encode(&draft.allowed_paths)?,
                draft.allow_shell,
                draft.max_steps,
                draft.max_duration_secs as i64,
                draft.max_revisions,
                draft.can_publish,
            ],
        )?;
        Ok(tx.last_insert_rowid())
    }

    pub(super) fn read_mandate(&self, id: i64) -> rusqlite::Result<Option<Mandate>> {
        read_mandate_conn(&self.db, id)
    }

    pub(super) fn ensure_thread(
        tx: &Transaction<'_>,
        thread_id: &str,
        source_kind: SourceKind,
        workspace: &str,
        title: &str,
    ) -> rusqlite::Result<()> {
        tx.execute(
            "INSERT OR IGNORE INTO threads (id, source_kind, workspace, title)
             VALUES (?1, ?2, ?3, ?4)",
            params![thread_id, source_kind.as_str(), workspace, title],
        )?;
        Ok(())
    }

    pub(super) fn subscribe_thread(
        tx: &Transaction<'_>,
        thread_id: &str,
        task_id: i64,
    ) -> rusqlite::Result<()> {
        tx.execute(
            "INSERT OR IGNORE INTO subscriptions (thread_id, task_id, active) VALUES (?1, ?2, 1)",
            params![thread_id, task_id],
        )?;
        Ok(())
    }

    pub(super) fn resolve_subscription(&self, thread_id: &str) -> rusqlite::Result<Option<i64>> {
        self.db
            .query_row(
                "SELECT s.task_id
                 FROM subscriptions s
                 JOIN tasks t ON t.id = s.task_id
                 WHERE s.thread_id = ?1 AND s.active = 1
                   AND t.status IN ('queued', 'running', 'awaitingAnswer', 'watchdogPaused', 'verifying', 'awaitingReview', 'failed', 'interrupted')
                 ORDER BY s.id DESC LIMIT 1",
                [thread_id],
                |row| row.get(0),
            )
            .optional()
    }

    pub(super) fn record_event(
        &self,
        task_id: i64,
        attempt: i64,
        kind: &str,
        summary: &str,
        detail: Option<&str>,
    ) -> rusqlite::Result<i64> {
        record_event_conn(&self.db, task_id, attempt, kind, summary, detail)
    }

    pub(super) fn task_events(&self, task_id: i64, limit: usize) -> rusqlite::Result<Vec<TicketEvent>> {
        let mut query = self.db.prepare(
            "SELECT id, task_id, attempt, kind, summary, detail, created_at
             FROM ticket_events WHERE task_id = ?1 ORDER BY id DESC LIMIT ?2",
        )?;
        let mut items = query
            .query_map(params![task_id, limit as i64], |row| {
                Ok(TicketEvent {
                    id: row.get(0)?,
                    task_id: row.get(1)?,
                    attempt: row.get(2)?,
                    kind: row.get(3)?,
                    summary: row.get(4)?,
                    detail: row.get(5)?,
                    created_at: row.get(6)?,
                })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        items.reverse();
        Ok(items)
    }

    pub(super) fn approve_task(&mut self, run_id: i64, task_id: i64) -> Result<RunSnapshot, String> {
        let tx = self.db.transaction().map_err(string_error)?;
        let updated = tx
            .execute(
                &format!(
                    "UPDATE tasks SET status = 'queued', queued_at = {QUEUE_ORDER}
                     WHERE run_id = ?1 AND id = ?2 AND status IN ('draft', 'awaitingApproval')"
                ),
                params![run_id, task_id],
            )
            .map_err(string_error)?;
        if updated > 0 {
            record_event_conn(&tx, task_id, 0, "mandate", "人工已批准授权，工单入队执行", None)
                .map_err(string_error)?;
        }
        tx.commit().map_err(string_error)?;
        self.read(run_id).map_err(string_error)
    }

    pub(super) fn answer_task(
        &mut self,
        run_id: i64,
        task_id: i64,
        answer: &str,
    ) -> Result<RunSnapshot, String> {
        let trimmed = answer.trim();
        if trimmed.is_empty() {
            return Err("请输入回复内容".into());
        }
        let tx = self.db.transaction().map_err(string_error)?;
        let row: Option<(String, String, i64)> = tx
            .query_row(
                "SELECT t.status, r.origin, t.attempt FROM tasks t JOIN runs r ON r.id = t.run_id
                 WHERE t.id = ?1 AND t.run_id = ?2",
                params![task_id, run_id],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .optional()
            .map_err(string_error)?;
        let (status, origin_json, attempt) = row.ok_or("找不到该工单")?;
        if !matches!(
            status.as_str(),
            "awaitingAnswer" | "watchdogPaused" | "awaitingReview" | "failed" | "interrupted"
        ) {
            return Err("当前工单状态无法直接回复唤醒".into());
        }
        let origin: Origin = serde_json::from_str(&origin_json).map_err(|e| e.to_string())?;
        let chat_id = origin
            .chat_id()
            .map(ToOwned::to_owned)
            .unwrap_or_else(|| format!("ticket-{task_id}"));
        let workspace: String = tx
            .query_row("SELECT workspace FROM runs WHERE id = ?1", [run_id], |r| {
                r.get(0)
            })
            .map_err(string_error)?;
        tx.execute(
            "INSERT OR IGNORE INTO agent_chats (id, workspace, title) VALUES (?1, ?2, ?3)",
            params![chat_id, workspace, format!("工单 #{task_id}")],
        )
        .map_err(string_error)?;
        let req_id = format!(
            "answer-{task_id}-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        );
        tx.execute(
            "INSERT INTO agent_turns (chat_id, request_id, message, state, reply, target_task_id)
             VALUES (?1, ?2, ?3, 'ready', ?4, ?5)",
            params![
                chat_id,
                req_id,
                trimmed,
                format!("已将你的回复交给工单 #{task_id} 并恢复执行。"),
                task_id
            ],
        )
        .map_err(string_error)?;
        let turn_id = tx.last_insert_rowid();
        tx.execute(
            "INSERT INTO task_inputs (task_id, turn_id) VALUES (?1, ?2)",
            params![task_id, turn_id],
        )
        .map_err(string_error)?;
        // Refresh Mandate shell allowance if workspace policy permits shell and prior Mandate lacked it.
        let policy_shell: bool = tx
            .query_row(
                "SELECT allow_shell_checks FROM workspace_policies WHERE workspace = ?1",
                [&workspace],
                |r| r.get(0),
            )
            .optional()
            .map_err(string_error)?
            .unwrap_or(true);
        if policy_shell {
            let current_mandate: Option<(Option<i64>, super::model::TaskInput)> = tx
                .query_row(
                    "SELECT mandate_id, input FROM tasks WHERE id = ?1",
                    [task_id],
                    |r| Ok((r.get(0)?, decode(r, 1)?)),
                )
                .optional()
                .map_err(string_error)?;
            if let Some((mid, task_input)) = current_mandate {
                let needs_shell = mid
                    .and_then(|id| read_mandate_conn(&tx, id).ok().flatten())
                    .is_some_and(|m| !m.allow_shell);
                if needs_shell {
                    let wp = WorkspacePolicy {
                        workspace: workspace.clone(),
                        autonomy: AutonomyLevel::Balanced,
                        allow_shell_checks: true,
                    };
                    let upgraded = MandateDraft::for_task(
                        &wp,
                        &task_input.access,
                        "user_answer_upgrade",
                        "人工回复恢复工单并按当前工作区策略启用受控命令执行",
                    );
                    let new_mid = Self::insert_mandate(&tx, &upgraded).map_err(string_error)?;
                    tx.execute(
                        "UPDATE tasks SET mandate_id = ?2 WHERE id = ?1",
                        params![task_id, new_mid],
                    )
                    .map_err(string_error)?;
                    let _ = record_event_conn(
                        &tx,
                        task_id,
                        attempt,
                        "mandate",
                        "已按当前策略签发新授权契约（允许受控 Shell 查询）",
                        None,
                    );
                }
            }
        }
        tx.execute(
            &format!(
                "UPDATE tasks SET status = 'queued', queued_at = {QUEUE_ORDER}, progress = NULL, watchdog_nudges = 0
                 WHERE id = ?1"
            ),
            [task_id],
        )
        .map_err(string_error)?;
        record_event_conn(
            &tx,
            task_id,
            attempt,
            "answer",
            &format!("人工回复：{}", trimmed.chars().take(120).collect::<String>()),
            None,
        )
        .map_err(string_error)?;
        tx.commit().map_err(string_error)?;
        self.read(run_id).map_err(string_error)
    }

    pub(super) fn accept_review_task(
        &mut self,
        run_id: i64,
        task_id: i64,
        applied_ref: Option<&str>,
    ) -> Result<RunSnapshot, String> {
        let tx = self.db.transaction().map_err(string_error)?;
        let attempt: i64 = tx
            .query_row(
                "SELECT attempt FROM tasks WHERE id = ?1 AND run_id = ?2",
                params![task_id, run_id],
                |row| row.get(0),
            )
            .map_err(string_error)?;
        tx.execute(
            "UPDATE tasks SET status = 'succeeded', applied_ref = COALESCE(?2, applied_ref), queued_at = NULL
             WHERE id = ?1 AND run_id = ?3 AND status IN ('awaitingReview', 'succeeded', 'failed')",
            params![task_id, applied_ref, run_id],
        )
        .map_err(string_error)?;
        let summary = match applied_ref {
            Some(target) => format!("补丁已落地：{target}"),
            None => "人工已确认验收并归档".into(),
        };
        record_event_conn(&tx, task_id, attempt, "applied", &summary, applied_ref)
            .map_err(string_error)?;
        tx.execute(
            "UPDATE runs SET revision = revision + 1 WHERE id = ?1",
            [run_id],
        )
        .map_err(string_error)?;
        tx.commit().map_err(string_error)?;
        self.read(run_id).map_err(string_error)
    }

    pub(super) fn attention_items(&self) -> rusqlite::Result<Vec<AttentionItem>> {
        let mut query = self.db.prepare(
            "SELECT r.id, t.id, t.attempt, r.workspace, r.origin, r.goal,
                    t.input, json_quote(t.status), a.outcome, t.mandate_id, t.applied_ref
             FROM tasks t
             JOIN runs r ON r.id = t.run_id
             LEFT JOIN attempts a ON a.task_id = t.id AND a.number = t.attempt
             WHERE t.status IN ('draft', 'awaitingApproval', 'awaitingAnswer', 'watchdogPaused', 'awaitingReview', 'failed', 'interrupted')
             ORDER BY
               CASE t.status
                 WHEN 'awaitingAnswer' THEN 1
                 WHEN 'watchdogPaused' THEN 2
                 WHEN 'awaitingApproval' THEN 3
                 WHEN 'draft' THEN 4
                 WHEN 'awaitingReview' THEN 5
                 WHEN 'failed' THEN 6
                 ELSE 7
               END,
               t.id DESC
             LIMIT 64",
        )?;
        let rows = query.query_map([], |row| {
            let run_id: i64 = row.get(0)?;
            let task_id: i64 = row.get(1)?;
            let attempt: i64 = row.get(2)?;
            let workspace: String = row.get(3)?;
            let origin: Origin = decode(row, 4)?;
            let goal: String = row.get(5)?;
            let input: super::model::TaskInput = decode(row, 6)?;
            let status: TaskStatus = decode(row, 7)?;
            let outcome: Option<Outcome> = decode_opt(row, 8)?;
            let mandate_id: Option<i64> = row.get(9)?;
            let applied_ref: Option<String> = row.get(10)?;
            Ok((
                run_id,
                task_id,
                attempt,
                workspace,
                origin,
                goal,
                input,
                status,
                outcome,
                mandate_id,
                applied_ref,
            ))
        })?;
        let mut items = Vec::new();
        for entry in rows {
            let (
                run_id,
                task_id,
                attempt,
                workspace,
                origin,
                goal,
                input,
                status,
                outcome,
                mandate_id,
                applied_ref,
            ) = entry?;
            let mandate = mandate_id
                .and_then(|id| self.read_mandate(id).ok().flatten());
            let (kind, summary, question, suggestion) = match (&status, &outcome) {
                (TaskStatus::AwaitingAnswer, Some(Outcome::AwaitingAnswer { question, .. })) => (
                    AttentionKind::AwaitingAnswer,
                    question.question.clone(),
                    Some(question.clone()),
                    None,
                ),
                (TaskStatus::AwaitingAnswer, _) => (
                    AttentionKind::AwaitingAnswer,
                    "Worker 等待你的回复以继续执行".into(),
                    None,
                    None,
                ),
                (
                    TaskStatus::WatchdogPaused,
                    Some(Outcome::WatchdogPaused {
                        reason, suggestion, ..
                    }),
                ) => (
                    AttentionKind::WatchdogAlert,
                    reason.clone(),
                    None,
                    (!suggestion.trim().is_empty()).then(|| suggestion.clone()),
                ),
                (TaskStatus::WatchdogPaused, _) => (
                    AttentionKind::WatchdogAlert,
                    "看门狗检测到异常或停滞，已暂停等待确认".into(),
                    None,
                    None,
                ),
                (TaskStatus::Draft | TaskStatus::AwaitingApproval, _) => (
                    AttentionKind::AwaitingApproval,
                    input.instruction.chars().take(180).collect(),
                    None,
                    None,
                ),
                (TaskStatus::AwaitingReview, Some(Outcome::AwaitingReview { report })) => (
                    AttentionKind::AwaitingReview,
                    report.text.lines().next().unwrap_or("补丁已就绪，请审阅").chars().take(180).collect(),
                    None,
                    None,
                ),
                (_, Some(Outcome::NeedsReview { report })) => (
                    AttentionKind::AwaitingReview,
                    report.text.lines().next().unwrap_or("校验未完成，需人工审阅").chars().take(180).collect(),
                    None,
                    None,
                ),
                (_, Some(Outcome::Failed { error })) => (
                    AttentionKind::Blocked,
                    error.chars().take(200).collect(),
                    None,
                    None,
                ),
                (TaskStatus::Interrupted, _) => (
                    AttentionKind::Blocked,
                    "应用重启导致任务中断，可一键重试恢复".into(),
                    None,
                    None,
                ),
                _ => (
                    AttentionKind::Blocked,
                    "工单需要人工介入处理".into(),
                    None,
                    None,
                ),
            };
            let changes = outcome
                .as_ref()
                .and_then(Outcome::report)
                .and_then(|report| report.changes.as_ref());
            let changed_files = changes.map(|c| c.files.clone()).unwrap_or_default();
            let checks = changes.map(|c| c.checks.clone()).unwrap_or_default();
            let can_apply_patch =
                !changed_files.is_empty() && matches!(input.access, TaskAccess::WorkspaceCopy);
            let needs_local_test = checks
                .iter()
                .any(|c| c.status == CheckStatus::Unavailable && c.label == PROJECT_TEST);
            items.push(AttentionItem {
                kind,
                run_id,
                task_id,
                attempt,
                workspace,
                chat_id: origin.chat_id().map(ToOwned::to_owned),
                title: input.title,
                goal,
                summary,
                status,
                access: input.access,
                question,
                suggestion,
                mandate,
                changed_files,
                checks,
                can_apply_patch,
                needs_local_test,
                applied_ref,
            });
        }
        Ok(items)
    }

    pub(super) fn set_progress(
        &self,
        task_id: i64,
        attempt: i64,
        progress: &TaskProgress,
    ) -> rusqlite::Result<Option<i64>> {
        let encoded = encode(progress)?;
        let run_id: Option<i64> = self
            .db
            .query_row(
                "UPDATE tasks SET progress = ?3 WHERE id = ?1 AND attempt = ?2 AND status = 'running'
                 RETURNING run_id",
                params![task_id, attempt, encoded],
                |row| row.get(0),
            )
            .optional()?;
        if run_id.is_some() {
            let kind = if progress.phase == "tool_error" {
                "tool_error"
            } else {
                "progress"
            };
            let _ = record_event_conn(
                &self.db,
                task_id,
                attempt,
                kind,
                &progress.summary,
                progress.tool.as_deref(),
            );
        }
        Ok(run_id)
    }
}

pub(super) fn read_mandate_conn(conn: &Connection, id: i64) -> rusqlite::Result<Option<Mandate>> {
    conn.query_row(
        "SELECT id, granted_by, reason, access_mode, allowed_paths, allow_shell,
                max_steps, max_duration_secs, max_revisions, can_publish, created_at
         FROM mandates WHERE id = ?1",
        [id],
        |row| {
            let mode: String = row.get(3)?;
            Ok(Mandate {
                id: row.get(0)?,
                granted_by: row.get(1)?,
                reason: row.get(2)?,
                access_mode: if mode == "isolatedEdit" {
                    MandateAccess::IsolatedEdit
                } else {
                    MandateAccess::ReadOnly
                },
                allowed_paths: decode(row, 4)?,
                allow_shell: row.get(5)?,
                max_steps: row.get(6)?,
                max_duration_secs: row.get::<_, i64>(7)?.max(60) as u64,
                max_revisions: row.get(8)?,
                can_publish: row.get(9)?,
                created_at: row.get(10)?,
            })
        },
    )
    .optional()
}

pub(super) fn record_event_conn(
    conn: &Connection,
    task_id: i64,
    attempt: i64,
    kind: &str,
    summary: &str,
    detail: Option<&str>,
) -> rusqlite::Result<i64> {
    conn.execute(
        "INSERT INTO ticket_events (task_id, attempt, kind, summary, detail)
         VALUES (?1, ?2, ?3, ?4, ?5)",
        params![task_id, attempt, kind, summary, detail],
    )?;
    Ok(conn.last_insert_rowid())
}
