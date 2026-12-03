# 编排面板（Orchestrate）Specification

## 1. Goal

让主会话产出的「多任务计划」由 Piazza 自己并发执行、收敛、并回灌一份汇报，人只在计划批准与失败处理两个节点介入。

**核心指标**：一次需求涉及 ≥3 个独立子任务时，人切换窗口的次数从 N 降到 0。

## 2. 非目标（P1 明确不做）

- 触发器（文件变更 / CI / git hook 自动拉起任务）——B 阶段
- 常驻目标与定时唤醒——C 阶段
- 跨平台消息源（群聊 / 邮件 / PR 评论）
- 任务级依赖图调度：`dependsOn` 只记录不执行，P1 全部任务同时可跑
- 任务队列落盘：进程重启丢队列（子会话文件仍在，可手动打开）

## 3. 用户故事

- 作为开发者，我说「把这个模块拆成三块并行改」，想看到计划卡而不是立刻开始改代码。
- 作为开发者，我批准后希望面板告诉我 2/3 在跑，而不是让我在侧栏里点开三条会话自己看。
- 作为开发者，全部跑完后希望在主对话里读到一份汇总，而不是逐个翻子会话。
- 作为开发者，某个子任务失败时希望原地重试，不要重跑全部。

## 4. 验收标准

- [ ] 主会话调用 `submit_plan` 后，右侧面板「编排」标签自动展开并渲染计划卡；主对话不插入额外消息。
- [ ] 计划含非法字段（id 重复 / title > 40 字 / tasks 为空或 > 8）时显示具体错误、拒绝执行，主会话收到 `{ accepted: false, reason }`。
- [ ] 批准后读取类任务立即进入队列，写入类任务停在 `draft` 直到逐个或全部批准。
- [ ] 同时运行的子会话数不超过 `maxConcurrency`（默认 3，可调 1–5），队列按提交顺序出队。
- [ ] 每个子任务在面板显示：状态、标题、风险徽章、耗时、`打开会话`、`取消`、失败后`重试`。
- [ ] 全部进入终态后，主会话收到一条汇灌消息；主对话里由主 Agent 自己写总结。
- [ ] 读取类子会话的工具集被硬限制为只读（`read/grep/find/ls`），`bash/edit/write/powershell/MCP` 全部不可用。
- [ ] 子会话 pi 进程在终态后 1s 内被 `rpc_stop` 回收，不残留在 `slots` 表里。
- [ ] 关闭「编排」标签不取消正在跑的任务；面板收起后顶部 tab 保留运行中计数。
- [ ] 预置 reduced-motion 时所有过渡关闭。

## 5. 架构：三方职责（混合调度）

```
主 Agent ──submit_plan(tool)──▶ worker ──piazza_plan 帧──▶ store/orchestrate（唯一调度者）
                                                              │ 队列 / 并发 / 超时 / 重试
                                                              ▼
                                            每任务一个 slot：rpc_start → prompt → agent_settled
                                                              │
全部终态 ──follow_up/prompt──▶ 主会话（写总结）
```

- 主 Agent **只**产计划，不执行、不重试，无法绕过批准。
- store 持有唯一状态机，纯函数调度可单测，行为可预测。
- 子会话 = 普通 pi 会话（落盘），用户随时可接管。

## 6. 契约

### 6.1 自定义工具 `submit_plan`（`pi-runtime/orchestrate.mjs`）

```ts
interface PlanInput {
  goal: string                                   // 一句话目标，≤ 80 字
  tasks: Array<{
    id: string                                   // 唯一，≤ 8 个任务
    title: string                                // ≤ 40 字
    detail: string                               // 派发给子会话的完整指令，≥ 10 字
    risk: 'read' | 'write'
    dependsOn?: string[]                         // P1 仅记录
    cwd?: string                                 // 缺省沿用当前 cwd
  }>
}
```

工具返回 `{ accepted: true, taskCount }` 或 `{ accepted: false, reason }`；**不阻塞**等待结果。
worker 用 `writeRawStdout` 发帧：`{ type: 'piazza_plan', plan }`。

### 6.2 主线程校验（纯函数，`validatePlan.ts`）

前端收到帧后：来源 slotId ≠ `default` → 丢弃并 `console.warn`（子会话可能误用该工具）；结构校验失败 → 计划卡显示错误态。

### 6.3 新增 RPC：无

派发用 `rpc_start` + `prompt`，聚合用 `follow_up`/`prompt` —— 不新增任何 RPC 命令。

### 6.4 只读隔离（`StartOptions.readOnly`）

贯通三处，缺一处即静默降级为全权限：

| 位置 | 改动 |
| --- | --- |
| `src/rpc/types/commands.ts` | `StartOptions` 加 `readOnly?: boolean` |
| `src-tauri/src/rpc.rs` | struct 加字段，`readOnly` → `--role readonly` |
| `pi-runtime/worker.mjs` | `parseArgs` 加 `role`；`toolPolicy(values.role)` 返回 `{ tools, excludeTools }` |

```js
// role === 'readonly'
{ tools: ['read', 'grep', 'find', 'ls'],
  excludeTools: ['bash', 'edit', 'write', 'powershell', 'mcp__*'] }
```

`excludeTools` 不可省：`tools` 只是 allowlist，扩展与 MCP 工具默认仍启用（见 pi `settings.md`）。

## 7. 状态机

```
draft ──approve──▶ queued ──dequeue──▶ running ──agent_settled──▶ done
  │                  ▲                    │
  └──discard──▶ ✕    └──────retry─────────┼──▶ failed ──retry──▶ queued
                                          └──▶ cancelled
```

- `failed` 判定：进程退出码 ≠ 0 / 启动超时 20s / 运行超时 15min（可调）/ `agent_settled` 但无 assistant 消息。
- `cancelled`：用户取消或关闭项目。
- 终态后 orchestrator 主动 `rpcClient.stop(slotId)`（pi settled 后不会自己退出）。

## 8. 聚合汇报

全部终态、且本次运行至少一个 `done` 时，拼一条消息（不花 token）：

```
编排完成：{goal}
{n} 个任务，{ok} 成功，{fail} 失败（{dur}）
✅ {title}（{dur}）— {首行汇报，截断 200 字}
❌ {title} — {失败原因}  · 会话 {sessionPath}
```

主会话 `isStreaming` → `follow_up`，否则 `prompt`。

## 9. 组件树

```
RightPanel
└── orchestrate tab
    └── OrchestrateView            store: plan, tasks, running
        ├── OrchestrateHeader      进度条 + 并发 {running}/{max} + 全部批准 + 暂停
        ├── PlanCard               标题/目标/校验错误/批准·放弃
        ├── TaskList
        │   └── TaskRow × n        状态点/风险徽章/耗时/三个按钮
        └── OrchestrateEmpty       无计划时的引导
```

## 10. UI 状态表

| 状态 | 展示 |
| --- | --- |
| empty | 「还没有计划。让主会话拆解多任务时，会在这里出现计划卡。」 |
| invalid | 红色错误块 + 逐条违规原因，`批准` 禁用 |
| draft | 计划卡 + 每任务 `risk` 徽章，读任务已入队，写任务待批 |
| running | 顶部进度条 + 计数；行内耗时每 1s 刷新 |
| partial | 失败行红点 + `重试`；顶部「重试全部失败」 |
| done | 全部绿点 + 「已汇总到主会话」 |
| error | 启动失败（无模型 / 目录不可写）整块错误 + 重试 |

## 11. 文件结构（含行数预算，`max-lines: 150`）

```
src/store/orchestrate/
  types.ts            40   Task/Plan/Status 与转移表
  validatePlan.ts     45   纯函数，返回 violations[]
  prompt.ts           35   子任务 prompt 模板（含只读变体）
  schedule.ts         50   pickRunnable（纯函数）+ maxConcurrency
  spawn.ts            70   rpc_start → get_state → prompt
  settle.ts           80   事件收敛、失败判定、进程回收
  aggregate.ts        55   汇报拼装 + 回灌
  store.ts            90   zustand 切片：plan/tasks/actions
  controller.ts       60   批准/取消/重试/出队，对外唯一入口
  index.ts            20   导出 + 主会话事件订阅

src/features/orchestrate/
  index.tsx           60   OrchestrateView
  OrchestrateHeader.tsx 55
  PlanCard.tsx        80
  TaskList.tsx        40
  TaskRow.tsx         90
  OrchestrateEmpty.tsx 25
  Orchestrate.module.css 130

pi-runtime/orchestrate.mjs  90   submit_plan 工具定义与帧输出
```

接线改动（现有文件）：
`src/rpc/types/commands.ts`、`src-tauri/src/rpc.rs`、`pi-runtime/worker.mjs`（`--role` + `customTools` 注入）、
`src/store/panel.slice.ts`（`RightPanelView` 加 `'orchestrate'`）、`src/features/rightpanel/entries.ts`、
`src/features/rightpanel/index.tsx`、`src/app/App.tsx`（注入 `OrchestrateView`，与 `sideChat`/`terminal` 同法）。

`features/*` 不互相 import：UI 在 `features/orchestrate`，引擎在 `store/orchestrate`，仅在 `app/` 组装。

## 12. 动效与样式

- 时长/缓动一律 `--dur-fast/base/slow` + `--ease-out`，禁止硬编码（AGENTS.md §1.2）。
- 计划卡出现：`opacity` + `translateY(4px)` 过渡；`prefers-reduced-motion` 全关。
- 进度条用 `transform: scaleX()`，只在 `running` 状态变化时过渡。
- 关闭面板保留挂载，靠 `data-open` 驱动（沿用 `App.module.css` 的 `.settingsLayer` 模式），保证关/开有动画且不丢计时状态。
- 任务行 `flex-shrink: 0`、容器透明底、`--shadow-surface` 轻边界；超出面板高度内部滚动。

## 13. 分阶段

| 阶段 | 内容 | 交付判定 |
| --- | --- | --- |
| **P1** | 计划卡 + 读取类自动并发 + 写入类逐条批准 + 聚合回灌 | 验收标准 1–7、9–10 全绿 |
| P2 | 失败重试队列、并发调参 UI、`dependsOn` 真实排序 | 依赖图跑通两阶段任务 |
| P3 | 触发器层（文件/git/CI 事件） | 新 spec |

## 14. 风险与限制

1. **`--role` 三处贯通漏一处 = 只读隔离静默失效**。Rust 侧补 argv 生成单测。
2. **worker 自定义帧不走 stdin 白名单**。本方案用 tool + stdout 帧，不碰 `installCustomCommands`；若后续新增 RPC 命令，`findCustomHandler` 与子串白名单**必须同时改**，否则命令静默落到 pi 得到 unknown。
3. **`tools` allowlist 不关扩展/MCP**：必须同时给 `excludeTools`。
4. **写入类任务并发写同一仓库会互相打架**：P1 限制同一 `cwd` 下同时只跑 1 个写任务，其余排队。
5. 计划质量取决于模型：坏计划（任务粒度太细/太粗）靠 `validatePlan` 兜住结构，不兜语义。
6. 队列不落盘：重启后计划卡消失，子会话文件仍可在侧栏找到。

## 15. 校验

```
npm run typecheck && npm run lint
cargo test --manifest-path src-tauri/Cargo.toml
```

行为验证沿 `e2e/` 现有 `*-probe.js` 形态新增 `orchestrate-probe.js`：注入假计划 → 断言并发上限、状态流转、汇报文本。
