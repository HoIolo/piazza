# Super Agent 编排架构规范（对齐 DeepSeek Harness 论文）

本规范描述 Piazza 当前落地在 `src-tauri/src/orchestration/`、`pi-runtime/orchestration-*.mjs` 与 `src-native/src/workbench/` 的 Super Agent 编排系统（已取代早期前端内存状态机草稿）。

## 1. 核心目标（`000-Philosophy`）

以最小化人类注意力消耗为核心指标：
- 用户在统一总控对话自然提需求或由后台事件源触发工单；
- 轻量 Router 负责分流与跨工单协调，永不亲自执行重工具；
- 多个隔离 Worker 并发推进读/写任务，由外部 Watchdog 看护进展；
- 界面通过 **Attention Inbox（待我处理）** 只把真正需要人工拍板的 4 类事项推到前台，支持一键完成闭环。

## 2. 领域模型（SQLite v6 · `super-agent.sql`）

| 原语 | 表 / 模块 | 关键约束 |
| --- | --- | --- |
| `Source` / `Trigger` | `sources` / `triggers`（`sources.rs`） | `DesktopChat` / `LocalGit` / `GithubPoll`；按 `(source_id, external_id)` 幂等；GitHub 源强制校验非空白名单 `allowed_authors`（`002-Authorization`）。 |
| `Thread` / `Subscription` | `threads` / `subscriptions`（`subscriptions.rs`） | 同线程后续触发命中活跃订阅时绕过全局 Router 直达工单邮箱。 |
| `Mandate` / `WorkspacePolicy` | `mandates` / `workspace_policies` | 不可变授权契约（`readOnly` / `isolatedEdit`、`allowed_paths`、`allow_shell`、`max_steps`、`max_duration_secs`、`max_revisions`、`can_publish = false`）；支持 `manual` / `balanced` / `trustedLocal` 三档工作区策略。 |
| `Ticket` / `Attempt` / `TicketEvent` | `tasks` / `attempts` / `ticket_events` | 完整状态机：`draft` / `awaitingApproval` / `queued` / `running` / `verifying` / `awaitingAnswer` / `watchdogPaused` / `awaitingReview` / `succeeded` / `failed` / `cancelled` / `interrupted`。 |
| `Outbox` | `outbox_effects`（`outbox.rs`） | 事务内落盘 `memoryDistill` / `sourceReply` / `notification`，独立派发器指数退避重试、崩溃恢复。 |

## 3. 执行、监督与验收

1. **Router（`orchestration-router.mjs` + `chat.rs`）**：注入近期 12 轮对话 + 全局活跃工单摘要 + `~/.piazza/agent/memory` 长期记忆 + 当前工作区策略；支持同批拆出 1–6 个并发读/写工单。
2. **Worker（`orchestration-worker.mjs` + `orchestration-tools.mjs` + `orchestration-workspace.mjs`）**：
   - 干净 Git 仓库优先使用 `git worktree add --detach`，脏工作区回退基线快照副本；
   - 受 Mandate 约束的工具集：`read`/`grep`/`find`/`ls` +（编辑时）`write`/`edit` + 白名单无 Shell 注入 `run_check` + `ask_human`（提问即退出释放并发槽位）；
   - 实时发射 `{ progress }` 帧记录到 `ticket_events`。
3. **Watchdog（`watchdog.rs`）**：独立每 15s 巡检活跃工单；快路径检测超步数/超时长、连续 3 次同类工具报错与长时静默；慢路径调用轻量模型返回 `healthy` / `nudge`（最多自动纠偏 2 次并实时 `steer`）/ `pause`（终止进程并推入待我处理）。
4. **通用验证与补丁落地（`orchestration-verify.mjs` + `artifact.rs`）**：
   - 自动识别并校验 JS/JSON、Rust `cargo check`、TypeScript `tsc --noEmit`、Python `py_compile`、Go `go vet` 与 Docker 无网 `npm test`；
   - `awaitingReview` 支持一键 `orchestration_apply_patch`（先 `git apply --check --3way` 预检防破坏）或 `orchestration_create_branch`（在独立分支 `piazza/ticket-<id>-a<attempt>` 提交，不污染当前工作区）。

## 4. 校验命令

```sh
cargo test --manifest-path src-tauri/Cargo.toml -- orchestration
cargo test --manifest-path src-native/Cargo.toml
node --test pi-runtime/orchestration-*.test.mjs
npm run typecheck && npm run lint
```
