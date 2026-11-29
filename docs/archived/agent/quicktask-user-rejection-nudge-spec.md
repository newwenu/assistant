# 用户拒绝工具审批后不再直接停轮

> 性质：轻量任务（quicktask）。单议题：用户拒绝的失败分类与提示注入；不动构建链、不放宽门禁；内联清单 13 项。
> 状态：已完成（2026-11-29）。

## 0 依据与现状事实

### 0.1 拒绝理由已经能到模型眼前

| 环节 | 位置 | 事实 |
|---|---|---|
| 前端提交 | `src/chat/tool/ApprovalCard.tsx` | 「拒绝」可带可选理由提交，理由默认不展开（审批卡片交互规范见 I72，已归档） |
| 网关决策 | `assistant-tools/src/runtime/gateway/decision.rs` L9-27 | `GatewayDecision::{Allowed, AllowedAfterApproval, Denied{action,resource}, RejectedByUser{reason}, ApprovalTimedOut{timeout}}`：用户拒绝与策略拒绝**已经是两个变体** |
| 工具结果 | `assistant-tools/src/runtime/pipeline.rs` L447-459 | `RejectedByUser` 产出 `content = "rejected by user: {reason}"`，`error_kind = Denied` |
| 回填模型 | `assistant-agent/src/agent/loop_executor/persist.rs` L320-331 | 结果行同时写 DB 与 `request.chat_messages`，模型下一次请求读得到这段文本 |

所以「理由模型看不到」不成立；断点在「模型看到后还能不能行动」。

### 0.2 停轮来自 D25 的 Permission 预算 0，与审批卡片改版无关

- D25 失败分类预算在 P4 定稿（2026-11-05 回写，见 I38b 实施指南（已归档）§C.2）：`Validation` 1 / `Permission` 0 / `Transient` 2 / `UncertainSideEffect` 1，**只看 `(stage, error_kind)`，不扫错误文本**。
- `assistant-agent/src/agent/middleware.rs` L135-148 把 `(Gateway, Denied)` 映射为 `Permission`；L122-131 给 `Permission` 预算 `0`。
- `RepeatedFailureMiddleware::after_tool`（L378 起）在 `attempts > retry_budget` 时写 `halt`，`after_iteration` 返回 `StopTurn`；`loop_executor/mod.rs` L575-577 转 `halted_with_summary` → `TurnStatus::Failed` + `TurnError::NoProgress`，并把 halt 文案作为 assistant 正文落库（`terminal.rs` L51-58）。
- 预算 0 意味着 `attempts = 1 > 0` 立即成立，nudge 分支（`attempts == 1`）永远走不到：理由只落成**遗言**，不成**指令**。

语义差异是根因：`Permission` 原本覆盖「策略拒绝 / 审批超时」这类确定性失败（再试只会得到同样结果）；用户拒绝接入同一个 `Denied` 标签后直接继承了该规则，但用户拒绝的含义是「别这么干」，天然期望模型换个做法继续。

### 0.3 两个归档文档的表述反而因此成立

- I72（已归档）§8.4 / §8.5 声称「模型会收到拒绝结果并可能改用其它方式」，当前实现与之不符；本任务让该表述成立。
- I38b（已归档）验收 A5「`Denied` 不重试」过宽，应只约束策略拒绝。
- 两份归档文档冻结不改，本文件即新的活跃事实源。

## 1 决策

| # | 决策 | 理由 |
|---|---|---|
| Q1 | 在端口结果上加 `rejected_by_user: bool`，**不新增** `ToolErrorKind` / `ToolErrorClass` 变体 | wire 仍是 `denied`，DTO / `contract:gen` / 前端零改动；两个枚举由 contract 测试锁定一一对应（I38b §4.2），加变体只会连带契约变更，收益为零 |
| Q2 | 新增 `FailureClass::UserRejected`，`retry_budget = 1` | 1 次 = 「允许换个做法再试一次」；同目标第 2 次拒绝即 halt，避免用户连点拒绝还被继续追问 |
| Q3 | 分类输入扩为 `(stage, error_kind, rejected_by_user)`，仍不扫错误文本 | 保留 D25 的结构化分类原则；新增的是端口已给出的**布尔事实**，不是文本推断 |
| Q4 | 用户拒绝的 nudge 明确「不要重试同一目标」 | 与 `scope` 计数口径一致：换目标（`path` / `url`）不计入同一桶，属允许的「换个做法」 |
| Q5 | 用户拒绝的 halt 文案独立，不复述工具结果里的理由 | 理由已在 tool 行；halt 文案会作为 assistant 正文落库，重复两遍很难看 |
| Q6 | 策略拒绝、审批超时行为不变 | 本任务只区分**用户**拒绝；超时已走 `Timeout` → 通用阶梯，维持现状 |

改后分类表：

| 失败类 | 触发 | 预算 |
|---|---|---|
| Validation | Find/Internal、Validate/Business、Execute/Business | 1 |
| Permission | Gateway/Denied 且**非**用户拒绝 | 0 |
| UserRejected（新） | Gateway/Denied 且 `rejected_by_user = true` | 1 |
| Transient | Gateway/Internal、Execute/Internal | 2 |
| UncertainSideEffect | Execute/Timeout | 1 |

已知取舍：计数键仍为 `(分类, 工具, scope)`。用户连续拒绝同一工具的不同目标时，每个目标各得一次 nudge 而非直接 halt；这是 D25 既有 `scope` 口径的延续，总量仍受 `max_tool_calls` 与迭代上限约束，不在本任务放宽。

## 2 影响面

| 层 | 文件 | 改动 |
|---|---|---|
| 工具内核 | `assistant-tools/src/runtime/pipeline.rs` | `ToolOutcome` 加字段；`RejectedByUser` 分支置位 |
| 端口类型 | `assistant-agent/src/agent/round_executor.rs` | `ToolExecResult` 加字段 |
| 装配适配 | `src-tauri/src/adapters/tool_exec.rs` | `exec_result` 搬运字段 |
| 中间件 | `assistant-agent/src/agent/middleware.rs` | 新分类 + 预算 + 分类入参 + nudge/halt 文案 |
| 构造点 | `loop_executor/{budget,terminal}.rs`、`kernel/ports/test_doubles.rs` | 补 `false` |
| 测试 | `assistant-tools/tests/pipeline.rs`、`assistant-agent/tests/{middleware,loop_executor,node_events}.rs` | 补断言与新增用例 |
| DTO / 前端 / 构建链 | 无 | wire 形状不变 |

## 3 不做项

- 不给策略拒绝、审批超时加预算（保持 D25 原值）。
- 不新增 wire 枚举值，不跑 `npm run contract:gen`，不改 `src/chat/tool/*` 与 `protocol.contract.ts`。
- 不改归档文档（I72 / I38b / I38b 实施指南）。
- 不改审批卡片交互与理由长度上限。
- 不改 `EXEMPT_TOOLS`、通用 2/3 阶梯、`scope` 与 `argument_fingerprint` 口径。
- 不新增失败分类的第 6 类（用户拒绝只占一类，其余保持 4 类不变）。

## 4 清单

- [x] **A1 `ToolOutcome` 携带用户拒绝事实**：`assistant-tools/src/runtime/pipeline.rs` 的 `ToolOutcome`（L55-68）加 `pub rejected_by_user: bool`；`ToolOutcome::new`（L539-556）默认 `false`；`GatewayDecision::RejectedByUser` 分支（L447-459）构造后置 `true`；`Denied` / `ApprovalTimedOut` 分支保持 `false`。验收：`cargo test -p assistant-tools` 通过，且该字段在 `Denied` / `ApprovalTimedOut` 路径恒为 `false`。
- [x] **A2 工具侧测试锁定三种网关终态**：`assistant-tools/tests/pipeline.rs` 在 `rejected_by_user_is_tagged_denied`（L452）加 `assert!(outcomes[0].rejected_by_user)`，在 `deny_all` 用例（L382）与 `approval_timeout_is_tagged_timeout_not_denied`（L398）各加 `assert!(!outcomes[0].rejected_by_user)`。验收：三处断言通过，wire 侧 `error_kind` 仍为 `Some(ToolErrorKind::Denied)` 不变。
- [x] **A3 `ToolExecResult` 携带同一事实**：`assistant-agent/src/agent/round_executor.rs` 的 `ToolExecResult`（L205-213）加 `pub rejected_by_user: bool`。验收：编译通过。
- [x] **A4 适配层搬运字段**：`src-tauri/src/adapters/tool_exec.rs` 的 `exec_result`（L264-274）按 §4.5 字段表逐项搬运的约定加 `rejected_by_user: outcome.rejected_by_user`。验收：适配层测试与 `assembly_contract` 通过。
- [x] **A5 补齐全部构造点**：`loop_executor/budget.rs` L68、`loop_executor/terminal.rs` L27、`kernel/ports/test_doubles.rs` L366 / L376 各补 `rejected_by_user: false`（跳过预算与取消路径都不是用户拒绝）。验收：`cargo check -p assistant-agent --features test-doubles` 通过。
- [x] **A6 新增失败分类与预算**：`middleware.rs` 的 `FailureClass`（L113-120）加 `UserRejected`，`retry_budget`（L122-131）给 `1`。验收：`retry_budgets_match_d25_table` 增加 `UserRejected.retry_budget() == 1` 断言并通过。
- [x] **A7 分类入参扩维**：`middleware.rs` 的 `classify_failure`（L135-148）改为 `(stage, kind, rejected_by_user: bool)`；`(Gateway, Denied, true)` → `UserRejected`，`(Gateway, Denied, false)` → `Permission`，其余组合结果不变。验收：`failure_classification_matches_d25_table` 增补两条断言并通过。
- [x] **A8 nudge 文案**：`nudge_text`（L151-167）加 `(FailureClass::UserRejected, _)` 分支，文案为「用户拒绝了工具 {tool} 的调用，理由见上一条工具结果。不要重试同一目标；请换一种做法继续，或直接说明无法继续并询问用户。」。验收：首次用户拒绝后 `take_pending_nudges()` 恰含该文案。
- [x] **A9 halt 文案按分类分叉**：`halt_summary`（L169-177）改为接收 `Option<FailureClass>`；用户拒绝用「你已拒绝工具 {tool} 的调用 {n} 次，本轮到此结束。」，不复述工具结果理由；通用阶梯与其余分类维持原文案。验收：二次拒绝的 `StopTurn.reason` 等于上述句式且不含 `rejected by user`。
- [x] **A10 中间件传入事实**：`RepeatedFailureMiddleware::after_tool`（L417 附近 `classify_failure(...)`）传 `result.rejected_by_user`；通用阶梯分支的 `halt_summary` 调用传 `None`。验收：编译通过，且取消结果 / 豁免工具仍提前返回。
- [x] **A11 中间件行为用例**：`assistant-agent/tests/middleware.rs` 的 `result` 辅助函数（L28-45）加 `rejected_by_user` 入参并默认 `false`；`permission_denial_halts_on_first_failure`（L278）保持「策略拒绝首次即 halt」；新增「用户拒绝首次 → nudge 且 `after_iteration` 为 `Continue`」「用户拒绝同目标第 2 次 → `StopTurn` 且 reason 为用户拒绝句式」。验收：三个用例全绿。
- [x] **A12 轮级集成用例**：`assistant-agent/tests/loop_executor.rs` 用 `ScriptedToolExec` 脚本化「Gateway/Denied + `rejected_by_user = true`」后接一次成功结果，断言本轮继续、`model_calls` 增加且终态非 `Failed`；再脚本化同目标两次拒绝，断言终态 `Failed` + `TurnError::NoProgress` 且落库正文为用户拒绝句式。验收：两个用例全绿。
- [x] **A13 门禁与收尾**：在 `src-tauri` 目录执行 `cargo fmt --check`、`cargo clippy --all-targets`、`cargo test -p assistant-tools -p assistant-agent`、`cargo test --test assembly_contract`；根目录执行 `npm run check`。验收：全绿；本文件状态改为「已完成」，并在 §0.3 保留对 I72 / I38b 的替代说明（归档文档不动）。

## 5 验收口径

| 场景 | 期望 |
|---|---|
| 用户拒绝 `write`（带理由）1 次 | 本轮不停；tool 行含理由；下一次模型请求额外收到 nudge，要求换做法或询问用户 |
| 用户拒绝同一工具同一目标 2 次 | 本轮 `Failed`，assistant 正文为「你已拒绝工具 … 的调用 2 次，本轮到此结束。」 |
| 策略拒绝（`denied` 且非用户拒绝）1 次 | 与现状一致：首次即 `Failed`（`Permission` 预算仍为 0） |
| 审批超时 | 与现状一致：`Timeout` 进通用阶梯，文案仍是「无人应答」，不得伪装成用户拒绝 |
| wire / DTO | `errorKind` 仍为 `denied`，`protocol.contract.ts` 无 diff |
| 用户拒绝后改用其他工具 / 其他目标成功 | 该工具该目标的分类计数清零，本轮继续正常推进 |