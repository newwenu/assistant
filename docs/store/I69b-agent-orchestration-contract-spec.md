# I69b — 编排层对外契约与前端接缝（P18-R4 暴露面 / R5）

| 项 | 值 |
|---|---|
| 状态 | 定稿（可实施） |
| 日期 | 2026-11-23 |
| 阶段 | P18（编排轴 L2；见 [I38 §2](./I38-agent-roadmap.md) / §3） |
| 覆盖波次 | **P18-R4 的对外暴露面 + P18-R5 的前端接缝**（R0–R4 的语义与结构约束见 [I69a](./I69a-agent-orchestration-base-spec.md)） |
| 波次与交付顺序 | [I69](./I69-agent-orchestration-roadmap.md)（**唯一来源**：交付物、前置、退出条件、回退点；本文不排波次） |
| 上游 | [I69a](./I69a-agent-orchestration-base-spec.md)（**单向**：不变量 INV1–INV13、决议 D1–D22、模板 / 台账 / 调度语义；本文只暴露，不改其任何约束） |
| 上游承接清单 | 逐条 ID 见 [I69a §16.1](./I69a-agent-orchestration-base-spec.md)；本卷落点清单见 §6（**逐条，不用区间**），上游新增冻结项时同批次同步 |
| 事实来源 | `docs/analysis/AGENT-WORKFLOW-ORCHESTRATION-ANALYSIS.md`（2026-11-20 快照：N1–N18、G1–G11、D1–D10、O1–O16；时点记录，不随后续代码追改） |
| 术语唯一出处 | `docs/analysis/ORCHESTRATION-CONCEPT-SEMANTIC-TRANSFER.md` §2.5（用户可见词）· §2.6（开发原语）；本文只引用，不复述定义 |
| 影响范围 | 后端：`assistant-orchestrator/src/event.rs`；`assistant-protocol/src/orchestration.rs`；`src-tauri/src/cmd/orchestration/`；`src-tauri/src/adapters/orchestration.rs`。前端：`src/features/orchestration/`（只做接缝）；生成物 `src/types/protocol.contract.ts`（DTO）与 `src/types/commands.contract.ts`（命令名） |
| 契约影响 | **本卷即冻结点**：wire 在此一次性出齐（§2）；此前各波零契约 diff（INV12） |

> **本文管理**：事件与投影（§1）、wire 契约（§2）、前端接缝（§3）、验收 A25 / A27（§4）、本卷相关未决问题索引（§5）、上游承接清单（§6）。
> **本文不管理**：语义与结构（[I69a](./I69a-agent-orchestration-base-spec.md)）；波次、交付物、退出条件、回退点（[I69](./I69-agent-orchestration-roadmap.md)）；模板编辑器与运行态叠加的视觉形态（[I69c](./I69c-agent-orchestration-canvas-spec.md)）。
> **怎么读**：I69 定顺序 → I69a 定「做出来必须满足什么」→ 本文定「怎么暴露、前端怎么读」。本文是 I69a 的最后一层皮：**不新增语义，不重复约束**，遇到语义问题一律回 I69a。

> 判据编号 **A1–A32 跨两卷统一定义、不重编**：A1–A24、A26、A28–A32 在 [I69a §13](./I69a-agent-orchestration-base-spec.md)；A25 / A27 在本文 §4。本文中的「必须 / 禁止」为可验收约束。

---

## 1 事件与投影

### 1.1 `workflow-run-event`

payload 是单个 DTO `WorkflowRunEventDto`（§2.5），**两级形态共用一条事件**：节点级（`NodeStateChanged`）与 run 级（`RunStateChanged`）。run 级不能省——run 状态迁移（`pending→running`、预算闸门 `failed(timeout)` / `failed(node_limit)`、`orphaned`、无在跑节点的 `cancelled`）没有可归属节点，硬塞进节点事件会把 run 原因错记到某个节点上。

```ts
// 事件名：workflow-run-event（Rust emit → 前端 listen）；payload = WorkflowRunEventDto
{
  runId: string,
  nodeId: string | null,          // 节点级：与台账 (run_id, node_id) 同粒度；run 级：null
  kind: WorkflowNodeKindDto | null,       // 节点级：台账 kind；run 级：null
  state: WorkflowNodeRunStateDto | null,  // 节点级：节点新状态；run 级：null
  runState: WorkflowRunStateDto | null,   // run 级：run 新状态；节点级：null（run 状态只由 run 级事件承载）
  reason: string | null,          // 同域原因：节点级 = 节点 reason；run 级 = run reason
  turnId: string | null,          // 节点级 turn 节点才有值；其余一律 null
  assistantMessageId: string | null,
  note: string | null,            // 仅 hitl 等待 / 解决时有值
  at: number                      // 宿主 now_ms()：进程内单调毫秒，非 Unix 时间戳，不得用于显示墙钟时间
}
```

| 约束 | 说明 |
|---|---|
| 两级互斥（可断言） | **恰有一组非 `null`**：节点级 = `nodeId` / `kind` / `state` 非 `null` 且 `runState` 为 `null`；run 级 = `nodeId` / `kind` / `state` 为 `null` 且 `runState` 非 `null`。中间态（两组都填 / 都空）非法，R4 集成测试逐条断言（A25） |
| 键控（节点级） | 事件按 `(runId, nodeId)` 键控，多 run 并行不串台（O12 / D6） |
| 键控（run 级） | 按 `runId` 单序列；与节点序列**互不排序**（前端只更新 run 概览；同一迁移内的先后见下文「顺序稳定」） |
| 字段来源 | 全部取自**台账迁移后的行值**（不是模板、不是内存推断）：`kind` / `state` / `turnId` / `assistantMessageId` / `note` 来自 `workflow_node_runs`，`runState` / `reason`（run 级）来自 `workflow_runs`。模板在 run 期间被编辑不影响事件（§2.2） |
| `kind` 等字段的携带方式 | R4 同批把 crate 内 `RunEvent::NodeStateChanged` 补成「台账迁移后的节点行快照」：`node_id` / `kind` / `state` / `reason` / `turn_id` / `assistant_message_id` / `note`（crate 内部事件，非 wire 变更）；适配层直接映射，**不为发事件额外读一次台账**。`RunStateChanged` 已有 `state` / `reason`，run 级 payload 的其余字段（`nodeId` / `kind` / `state` / `turnId` / `assistantMessageId` / `note`）恒 `null` |
| 未知 `kind` | 台账被手改 / 旧模板留下的未知类别 → `WorkflowNodeKindDto` 的 `unknown`（[I69a §10](./I69a-agent-orchestration-base-spec.md) F10 已置 `failed(reason: unknown_kind)`）；**不得**降级为 `turn` 再发事件 |
| 无回执 | 事件是单向广播，前端不回 ack（INV3） |
| 可丢 | 事件丢失由 `reconcile` 收口（[I69a §8.7](./I69a-agent-orchestration-base-spec.md)）；**不得**据此判定 run 状态（INV8） |
| 事件名不复用 | 不得复用 `agent-node-event`（L1 观测面专用） |
| 排序 | 同一键（节点级 `(runId, nodeId)` / run 级 `runId`）的 `at` 单调不减；跨键无序（并行本就无序） |
| 状态闭集 | `state` / `runState` 与 [I69a §8.2](./I69a-agent-orchestration-base-spec.md) 的 `NodeRunState` / `RunState` 逐值一致，不增不减 |
| 不发的场景 | ① `reconcile_workflow_run` 的校正**不发**事件（调用方已拿到返回值，广播会把「校正」当成第二事实源）；② 无订阅者时广播直接丢弃（D4，前端缺席不影响 run）；③ 空模板在发起阶段即被拒（[I69a §9.7](./I69a-agent-orchestration-base-spec.md)），不存在「无节点的 run」；④ 启动期 `orphaned` 扫描（属启动校正，与 ① 同构；前端首屏全量拉取即可见）；⑤ `start_workflow_run` 的创建（出参已含 run，前端不靠事件补齐） |

**发射点（穷举，唯一来源）**：`reason` 的取值见 [I69a §8.2](./I69a-agent-orchestration-base-spec.md) 与 §2.3；节点级事件先发、run 级事件后发（run 状态由节点迁移后重算）。

| # | 触发 | 节点级事件 | run 级事件 |
|---|---|---|---|
| 1 | 节点激活（`turn` / `hitl`） | `pending → running` / `pending → waiting` | 若 run 状态变化则发（`pending → running`） |
| 2 | turn 终态（tap） | `running → finished` / `failed` / `cancelled` | 若变化则发（`running → waiting` / `finished` / `failed`） |
| 3 | 发起被拒（busy / 参数不合法） | `pending → failed` | 若变化则发 |
| 4 | 条件边不成立 | `pending → skipped` | 若变化则发 |
| 5 | gate 解决（proceed / reject） | `waiting → finished` / `failed`（带 `note`） | 若变化则发（`waiting → running` / `finished` / `failed`） |
| 6 | 用户取消 | 各非终态节点 `→ cancelled`（每节点一条） | `cancelled`（**无在跑节点时也必须发**，否则前端无从得知） |
| 7 | 墙钟超限 | 在跑节点 `→ cancelled` | `failed(timeout)` |
| 8 | 节点数超限 | 已激活未发起节点 `→ failed(node_limit)` | `failed(node_limit)` |
| 9 | 启动 `orphaned` 扫描 | **不发**（见上表 ④） | **不发**（见上表 ④） |

| 约束 | 说明 |
|---|---|
| run 级去重 | 同一迁移内 run 状态未变则**不发** run 级事件（例如 4 个节点并行完成、run 仍 `running`） |
| 逐节点一条 | 取消 / 超限造成的多节点迁移，每节点各发一条节点级事件，不合并成一条 |
| 顺序稳定 | 同一 tick 内多节点迁移按 `nodeId` 升序发；run 级事件恒在其触发节点事件之后 |

### 1.2 投影

| 投影对象 | 来源 | 刷新时机 |
|---|---|---|
| run 概览（状态 / 预算） | 台账（`workflow_runs`）；状态取 run 级事件或 `get_workflow_run` | 事件到达 + 打开面板时全量 |
| 节点计数 | **主来源 = `WorkflowRunDto.nodeCounts`**（宿主按 `workflow_node_runs.state` 聚合，INV8）；面板内节点级事件到达时，前端就地改该行并**本地重算**（面板已持有全量节点行，重算与宿主聚合等价）；run 列表项不订阅节点事件，只用 `nodeCounts` | 打开面板 / 切换 run 时全量；面板内事件到达时本地重算；两者不一致时以重拉台账为准（§3.3） |
| 节点明细 | 台账单行（`WorkflowNodeRunDto`） | 事件到达（按 `(runId, nodeId)` 覆盖该行） |
| 结果跳转 | `WorkflowNodeRunDto.assistantMessageId` → 会话消息行 | 点击时按需 |
| 预算剩余 | `budgets.wallClockMs - WorkflowRunDto.elapsedMs`（`elapsedMs` 由宿主读时算好；任一为 `null` → 「未配置」，不显示剩余） | 面板打开 / run 概览重拉时算一次，**不做秒级 tick**（INV13）；事件到达不重算（事件不带 `elapsedMs`） |
| token 归因 | `WorkflowNodeRunDto.tokens`（宿主读时按 `assistantMessageId` join `token_usage_records` 求和）；无记录 / `hitl` → `null`（**不得填 0**） | 随节点行一次读回（面板打开 / 全量拉取）；节点级事件不带 `tokens`，事件到达后**不**补算（需要最新归因时重拉节点行） |

**事件不落库**（D5）。投影只读台账；前端缓存不得作为 run 状态的第二真相（INV8）。

---

## 2 wire 契约

### 2.1 DTO 与命令清单

**DTO（`assistant-protocol/src/orchestration.rs` → `npm run contract:gen` → `src/types/protocol.contract.ts`）**

| DTO | 用途 |
|---|---|
| `WorkflowTemplateDto` | 模板全量（含 `spec` 与 `layout` 分列） |
| `WorkflowNodeDto` / `TurnNodeParamsDto` | 节点与 turn 参数 |
| `WorkflowEdgeDto` / `WorkflowGroupDto` / `WorkflowLayoutDto` | 边 / 分组 / 坐标 |
| `WorkflowTemplateSaveInputDto` | 保存模板（整模板替换） |
| `WorkflowTemplateSaveResultDto` | 保存结果：`template` + `issues`；`issues` 为空即成功（§2.4） |
| `WorkflowValidationIssueDto` / `WorkflowValidationIssueKindDto` | 单条校验失败：闭集类别 + 定位字段（§2.4） |
| `WorkflowTemplateSummaryDto` | 列表项 |
| `WorkflowRunDto` | run 概览（`list_workflow_runs` 复用同一结构，不另立摘要 DTO） |
| `WorkflowNodeRunDto` | 节点明细 |
| `WorkflowSpecDto` / `WorkflowNodeCountsDto` / `WorkflowRunBudgetsInputDto` | 模板语义面（`nodes` / `edges` / `groups`，与 `layout` 分列） / run 节点计数（台账聚合） / 预算入参（省略即「未配置」） |
| `WorkflowRunStartInputDto` | 发起 run（见 §2.2） |
| `WorkflowGateInputDto` | gate 决策（`{ runId, nodeId, proceed, note? }`） |
| `WorkflowRunEventDto` | `workflow-run-event` 的唯一 wire 形态（节点级 / run 级共用，见 §1.1） |
| `WorkflowRunBudgetsDto` / `WorkflowTokenUsageDto` / `WorkflowPositionDto` | 值对象：预算 / token 归因 / 坐标（只作为上述 DTO 的字段类型出现，不单独作命令出入参） |

> 上表只给清单与用途；**字段级形态**（字段名 / 可空 / 默认值 / 值对象）见 §2.5，共 **26 个类型**：5 个闭集枚举（`WorkflowNodeKindDto` / `WorkflowEdgeConditionDto` / `WorkflowRunStateDto` / `WorkflowNodeRunStateDto` / `WorkflowValidationIssueKindDto`）+ 3 个值对象（`WorkflowPositionDto` / `WorkflowRunBudgetsDto` / `WorkflowTokenUsageDto`）+ 14 个输出 DTO + 4 个输入 DTO（`WorkflowTemplateSaveInputDto` / `WorkflowRunStartInputDto` / `WorkflowRunBudgetsInputDto` / `WorkflowGateInputDto`）。R4 出齐时按 §2.5.3 清点表逐项勾选，不以「生成了就算齐」判定。

> **事件 payload 也在 DTO 清单内**：`WorkflowRunEventDto`（§2.5）是 `workflow-run-event` 的唯一 wire 形态，同样进 `protocol_bindings.rs` 绑定登记；它不是「附带产物」，漏登记即事件类型不受生成物校验。

**命令名（`src-tauri/src/ipc.rs` 的 `generate_handler!` → `npm run contract:gen` → `src/types/commands.contract.ts`）**

10 条命令名随 R4 一次性进生成物，前端经 `tauriInvoke` 调用时命令名写错即 `tsc` 报错（与 I83 P1b 的单源派生同构：`command_contract.rs` 生成，`rustCommands.ts` 已删除）。

**命令**

| 命令 | 入参 | 出参 |
|---|---|---|
| `list_workflow_templates` | — | `WorkflowTemplateSummaryDto[]` |
| `get_workflow_template` | `id` | `WorkflowTemplateDto` |
| `save_workflow_template` | `WorkflowTemplateSaveInputDto` | `WorkflowTemplateSaveResultDto`（校验失败在 `issues` 内返回，不走 `CommandError`；见 §2.4） |
| `start_workflow_run` | `WorkflowRunStartInputDto` | `WorkflowRunDto` |
| `cancel_workflow_run` | `runId` | `()` |
| `get_workflow_run` | `runId` | `WorkflowRunDto` |
| `list_workflow_runs` | `templateId?` / `originConversationId?` / `limit?`（缺省 20，上限 100） | `WorkflowRunDto[]`（按 `started_at` 倒序） |
| `list_workflow_node_runs` | `runId` | `WorkflowNodeRunDto[]` |
| `reconcile_workflow_run` | `runId` | `WorkflowRunDto` |
| `resolve_workflow_gate` | `WorkflowGateInputDto` | `WorkflowNodeRunDto` |

### 2.2 `WorkflowRunStartInputDto`

```ts
{
  templateId: string,
  originConversationId: string,          // UI 定位锚点，必填
  nodeConversations?: Record<string, string> | null,  // nodeId → conversationId；缺省 = origin
  clientRunKey?: string | null,          // 幂等键
  budgets?: WorkflowRunBudgetsInputDto | null   // 形态见 §2.5，不在此重复定义
}
```

| 字段 | 规则 |
|---|---|
| `originConversationId` | 必填；用于 UI 定位与缺省会话（D12） |
| `nodeConversations` | 只允许引用已存在会话；未知 `nodeId` 键 / 未知 `conversationId` → 拒（crate 侧 `InvalidInput` → wire `Validation`，文案键 `workflow.node_conversations_invalid`，§2.3）；解析结果写台账快照（[I69a §8.1](./I69a-agent-orchestration-base-spec.md)） |
| `clientRunKey` | 命中唯一约束 → 返回既有 run（[I69a §8.3](./I69a-agent-orchestration-base-spec.md)） |
| `budgets` | `null` 或字段为 `null` → 「未配置」（INV11）；`maxParallel` 缺省 4；四者口径独立（[I69a §9.6](./I69a-agent-orchestration-base-spec.md)） |
| `budgets` 的落点 | **不落库**（[I69a §8.1](./I69a-agent-orchestration-base-spec.md)「预算不落库」）：只在编排层进程内控制块有效；`WorkflowRunDto.budgets` 对「非本进程 / 已终态 run」回 `null`（= 未配置）。前端只在非终态 run 上展示预算剩余（K4） |

### 2.3 契约纪律

| # | 纪律 | 依据 |
|---|---|---|
| 1 | wire 在 R4 一次性冻结；此前各波零 diff | INV12 |
| 2 | 改 DTO 后必须 `npm run contract:gen`，禁止手改 | 项目规则 |
| 3 | 事件与台账同粒度键控 | O12 |
| 4 | 命令层只做参数映射与错误转换，业务逻辑全在 crate | [I69a §5.4](./I69a-agent-orchestration-base-spec.md) |
| 5 | DTO 与 crate 内模型分离：crate 不依赖 `assistant-protocol`；映射在 `src-tauri/src/adapters/orchestration.rs` | [I69a §7.1](./I69a-agent-orchestration-base-spec.md) |
| 6 | 输出 DTO 的 `Option` 不加 `skip_serializing_if`（键恒在、值 `null`，前端声明 `T \| null`）；输入 DTO 的 `Option` 加 `#[ts(optional = nullable)]` 并加 `deny_unknown_fields` | 项目规则 |
| 7 | 禁止下划线开头的 wire 字段；封闭集合用 Rust `enum` + `serde(rename_all = "camelCase")`，前端不窄化 | 项目规则 |
| 8 | 错误码复用 `CommandErrorCodeDto`（`Validation` / `ConversationNotFound` / `SessionBusy` / `NoPendingInteraction` / `StorageFailure`），不新增码；模板校验失败走 §2.4，不占错误码；**逐场景映射见下** | — |
| 9 | 不新增「图级授权」类命令 | D7 |
| 10 | 前端读取纪律见 §3.2 | — |

**错误码与文案键映射**（`CommandErrorCodeDto` 是闭集，不新增码；「不存在 / 版本不等」归入 `Validation`，靠 `assistant_i18n::t(<key>)` 产出的文案区分，先例 `chat.conversation_full`）。文案键在 `assistant-i18n/locales/zh-CN.json` / `en-US.json` 同批新增 `workflow` 组，**两语言同批、不得只加一侧**。

| 场景 | 码 | 文案键 |
|---|---|---|
| `get_workflow_template` 的目标模板不存在（保存路径不存在即创建，故仅读路径命中） | `Validation` | `workflow.template_not_found` |
| `get_workflow_run` / `cancel_workflow_run` / `list_workflow_node_runs` / `reconcile_workflow_run` 的 run 不存在 | `Validation` | `workflow.run_not_found` |
| `resolve_workflow_gate` 的 `nodeId` 不在该 run 的台账 | `Validation` | `workflow.node_not_found` |
| `resolve_workflow_gate` 的节点存在但从未进入 `waiting`（`pending` / `running` / `skipped`） | `NoPendingInteraction`（语义即「没有待决策的交互」，与交互应答同码） | `workflow.gate_not_pending` |
| 模板 `version` 与当前 schema 不等（读取 / 发起两处，[I69a D22](./I69a-agent-orchestration-base-spec.md)） | `Validation` | `workflow.schema_version_mismatch` |
| `nodeConversations` 的键不是模板内 `nodeId`（键写错，与会话无关） | `Validation` | `workflow.node_conversations_invalid` |
| `nodeConversations` 引用的会话不存在（含 `originConversationId`） | `ConversationNotFound` | `error.conversation_not_found`（既有键，不另立） |
| 会话忙（`TurnTasks` 拒绝发起） | `SessionBusy` | `chat.session_busy`（既有键，不另立） |
| 台账读写失败（三表任一） | `StorageFailure` | `workflow.storage_failure`（`error` 组无既有对应键，随 `workflow` 组同批新增） |
| `start_workflow_run` 遇模板不合法（十类校验任一命中） | `Validation` | `workflow.template_invalid`（与 §2.4 编辑反馈区分：那是命令被拒，不是 `issues`） |
| `start_workflow_run` 遇空模板（`nodes` 为空） | `Validation` | `workflow.template_empty`（不产生 run、不发事件，I69a §9.7） |
| `save_workflow_template` 的 `id` trim 后为空 | `Validation` | `workflow.template_id_required` |
| `save_workflow_template` 的 `name` trim 后为空 | `Validation` | `workflow.template_name_required` |
| `resolve_workflow_gate` 重复解决已终态节点 | **不报错** | — （返回既有节点行，§9.5 幂等；`NoPendingInteraction` 只用于「节点从未进入 `waiting`」） |
| `list_workflow_runs` 的过滤条件指向不存在的模板 / 会话 | **不报错** | — （过滤是检索条件不是断言，返回空数组） |
| `start_workflow_run` 时目标会话已有在跑节点 | **不报错** | — （属调度：排队或节点 `failed(busy)`，命令本身成功，§9.2 / F1） |

「模板 / run 不存在」只能落在 `Validation`（闭集里没有通用 `NotFound` 码；`ConversationNotFound` 只用于会话，`NoPendingInteraction` 只用于「没有待决策交互」）。若将来前端需要按码区分「已删除」与「参数非法」，另立规格新增码，不在本卷重开。全部文案键同批进 `zh-CN` / `en-US`。

### 2.4 模板校验失败的 wire 形态

```ts
// save_workflow_template 出参
{
  template: WorkflowTemplateDto | null,   // 通过时非 null
  issues: WorkflowValidationIssueDto[]    // 空数组 = 通过
}

// 单条
{
  kind: "duplicateId" | "danglingEdge" | "cycle" | "missingRequiredParams" | "unknownNodeKind"
      | "conditionKindMismatch" | "groupReferencesUnknownNode" | "emptyGroup"
      | "duplicateGroup" | "nodeInMultipleGroups",
  nodeId: string | null,
  edgeId: string | null,
  groupId: string | null,
  message: string
}
```

| 约束 | 说明 |
|---|---|
| 不走 `CommandErrorDto` | 该结构有意不承载 `details`（`assistant-protocol/src/error.rs`）；校验失败需逐条定位，塞进 `message` 会让编辑器无法高亮 |
| 全量返回 | 一次返回全部命中项，不首错即停（[I69a §6.3](./I69a-agent-orchestration-base-spec.md)） |
| 定位三选一 | `nodeId` / `edgeId` / `groupId` 至少一个非 `null` |
| `kind` 的拼写来源 | **wire 串 = crate 侧 `ValidateErrorKind` 的 `serde(rename_all = "camelCase")` 输出**，不手写映射表（`missingRequiredParams` 不是 `missingParam`，`unknownNodeKind` 不是 `unknownKind`）；逐项对照见 [I69a §6.3](./I69a-agent-orchestration-base-spec.md) |
| 类别闭集 | `kind` 用 Rust `enum`，前端不窄化、不做兜底分支 |
| 语义归属 | 判据全在 [I69a §6.3](./I69a-agent-orchestration-base-spec.md)，本文只承载形态 |
| 运行期不复用 | `start_workflow_run` 遇模板不合法（含版本不等，D22）仍走 `CommandError`（`Validation`）：那是命令被拒，不是编辑反馈 |

### 2.5 DTO 字段级形态（R4 冻结）

通用约定：输出 DTO 的 `Option` **不加** `skip_serializing_if`（键恒在、值 `null`，前端声明 `T | null`）；输入 DTO 的 `Option` 加 `#[ts(optional = nullable)]` 且 `deny_unknown_fields`；封闭集合一律 Rust `enum` + `serde(rename_all = "camelCase")`；时间字段是宿主 `now_ms()` 的**单调毫秒**（非 Unix 时间戳，不得用于显示墙钟）。

```ts
// —— 模板（读）
WorkflowTemplateDto {
  id: string,
  name: string,
  version: number,                     // schema 版本；宿主写 SCHEMA_VERSION，入参不带
  spec: WorkflowSpecDto,
  layout: WorkflowLayoutDto
}

WorkflowNodeDto {
  id: string,
  kind: WorkflowNodeKindDto,           // 入参侧只允许 "turn" | "hitl"（"unknown" 见 §2.5.1）
  title: string,                       // 允许空串；空标题由前端按类别默认名渲染，不回写
  params: TurnNodeParamsDto | null,    // kind = "hitl" 时恒 null
  groupId: string | null
}

TurnNodeParamsDto { content: string, modeId: string | null, providerId: string | null, modelId: string | null }

WorkflowEdgeDto { id: string, from: string, to: string, condition: WorkflowEdgeConditionDto }
// WorkflowEdgeConditionDto = "always" | "onSuccess" | "onFailure"

WorkflowGroupDto { id: string, title: string, nodeIds: string[] }

WorkflowSpecDto { nodes: WorkflowNodeDto[], edges: WorkflowEdgeDto[], groups: WorkflowGroupDto[] }   // 语义面；与 layout 分列（INV13）

WorkflowLayoutDto { positions: { [nodeId: string]: WorkflowPositionDto } }
WorkflowPositionDto { x: number, y: number }

// —— 模板（写）整模板替换；version / 时间列不在入参
WorkflowTemplateSaveInputDto {
  id: string,                          // 前端生成、非空、全库唯一；已存在即替换
  name: string,                        // trim 后非空，否则 CommandError(Validation)（§2.3）
  spec: WorkflowSpecDto,
  layout: WorkflowLayoutDto
}
WorkflowTemplateSaveResultDto { template: WorkflowTemplateDto | null, issues: WorkflowValidationIssueDto[] }

WorkflowTemplateSummaryDto { id: string, name: string, version: number, nodeCount: number, edgeCount: number }   // 与 §3.1 列表列一一对应；不带时间列（见 §2.5.2 时间纪律）

// —— run（读）
WorkflowRunDto {
  id: string, templateId: string, templateVersion: number,
  templateName: string | null,         // 读时 join workflow_templates.name；模板已删 → null
  originConversationId: string, clientRunKey: string | null,
  state: WorkflowRunStateDto,          // 7 值，I69a §8.2
  reason: string | null,
  startedAt: number, updatedAt: number, finishedAt: number | null,
  elapsedMs: number | null,            // 宿主读时算好：非终态 = now_ms - startedAt；终态 = finishedAt - startedAt；startedAt 缺失 → null
  budgets: WorkflowRunBudgetsDto | null,   // null = 未配置 或 非本进程 run（§2.2 / I69a §8.1）
  nodeCounts: WorkflowNodeCountsDto
}

WorkflowRunBudgetsDto { wallClockMs: number | null, maxNodes: number | null, maxParallel: number | null }
WorkflowRunBudgetsInputDto { wallClockMs?: number | null, maxNodes?: number | null, maxParallel?: number | null }   // 入参侧：可省略，省略 = 未配置

WorkflowNodeCountsDto { total: number, pending: number, running: number, waiting: number,
                        finished: number, failed: number, skipped: number, cancelled: number }   // 台账聚合；恒满足 total = 七项之和

WorkflowNodeRunDto {
  runId: string, nodeId: string, kind: WorkflowNodeKindDto,
  conversationId: string | null,       // hitl 恒 null
  turnId: string | null,               // 进程内标识，不作审计
  assistantMessageId: string | null,
  state: WorkflowNodeRunStateDto,      // 7 值，I69a §8.2
  attempt: number,                     // v1 恒 1
  note: string | null, reason: string | null,
  startedAt: number | null, finishedAt: number | null,
  tokens: WorkflowTokenUsageDto | null  // 读侧归因；无用量记录 / hitl → null
}

WorkflowTokenUsageDto { promptTokens: number, completionTokens: number, totalTokens: number }

// —— 事件 payload（唯一 wire 形态，见 §1.1；节点级与 run 级共用）
WorkflowRunEventDto {
  runId: string,
  nodeId: string | null,               // 节点级非 null；run 级 null
  kind: WorkflowNodeKindDto | null,    // 节点级非 null；run 级 null
  state: WorkflowNodeRunStateDto | null,   // 节点级非 null；run 级 null
  runState: WorkflowRunStateDto | null,    // run 级非 null；节点级 null
  reason: string | null,               // 节点级 = 节点 reason；run 级 = run reason
  turnId: string | null,
  assistantMessageId: string | null,
  note: string | null,
  at: number                           // now_ms 单调毫秒
}

// —— 输入（另两处已定义，不重复）：
//   WorkflowRunStartInputDto 见 §2.2；WorkflowValidationIssueDto / KindDto 见 §2.4
WorkflowGateInputDto { runId: string, nodeId: string, proceed: boolean, note?: string | null }

// —— 闭集枚举（Rust enum + serde camelCase，前端不窄化、不兜底）
WorkflowNodeKindDto        = "turn" | "hitl" | "unknown"   // "unknown" 只出现在输出侧（§2.5.1）
WorkflowEdgeConditionDto   = "always" | "onSuccess" | "onFailure"
WorkflowRunStateDto        = "pending" | "running" | "waiting" | "finished"
                           | "failed" | "cancelled" | "orphaned"       // 7 值，I69a §8.2
WorkflowNodeRunStateDto    = "pending" | "running" | "waiting" | "finished"
                           | "failed" | "skipped" | "cancelled"        // 7 值，I69a §8.2
```

> 值域以 I69a §8.2 为唯一来源；本表只是 wire 拼写。run 与节点**都有 `waiting`**（前者表示「无节点可推进且存在 `hitl` 等待」，后者表示该 `hitl` 节点等人），同名不同义，靠所属 DTO 区分，不另起名。

### 2.5.1 `WorkflowNodeKindDto` 的第三值 `unknown`

| 项 | 规则 |
|---|---|
| 模板语义仍是 2 值 | 模板与保存期校验只认 `turn` / `hitl`（`CONST-NODE-KIND-2`，I69a §6.1 / §6.3 第 5 类）；`unknown` **不属模板语义** |
| `unknown` 的唯一用途 | 台账读（`WorkflowNodeRunDto.kind` / 事件 `kind`）：`workflow_node_runs.kind` 被手改或旧模板留下未知值 → `unknown`（I69a F10：节点已置 `failed(reason: unknown_kind)`，台账保留原值） |
| 入参出现即拒 | `save_workflow_template` 入参含 `kind: "unknown"` → 按 §6.3 第 5 类「未知类别」拒（`issues` 一条 `kind: "unknownNodeKind"` + `nodeId`，wire 串以 §2.4 为准），**不得**落库 |
| 不得降级 | 读到未知 `kind` 不得映射成 `turn` / `hitl` 再渲染（否则 `params` 会被当成可执行参数）；前端对 `unknown` 只显示「未知节点类别」，不提供运行入口 |
| 类型单值域 | 仍是**一个** Rust `enum`（3 变体），不另立第二个枚举：拆成两个会让「同一台账值在两个类型间搬运」成为可能，正好违反「不互借」纪律 |

### 2.5.2 时间字段纪律

| 项 | 规则 |
|---|---|
| 基准 | DTO 里所有 `*At` 与 `elapsedMs` 都是宿主 `now_ms()` 的**单调毫秒**（I69a §7.1 时钟实现约束），**不是 Unix 时间戳**；进程重启后基准重置，跨重启不可比 |
| 不得渲染为时间 | 前端**不得**把 `startedAt` / `updatedAt` / `finishedAt` 格式化为日期时间，也不得与 `Date.now()` 相减 |
| 唯一可用派生量 | 预算剩余只用 `budgets.wallClockMs - elapsedMs`（宿主读时算好，前端不做 tick、不调 `now_ms`，I69a INV13 / K4）；`elapsedMs` 为 `null` 或 `budgets` 为 `null` → 显示「未配置」 |
| 模板不带时间列 | `workflow_templates.created_at` / `updated_at` 照 §8.1 写入单调毫秒，但**不进 wire**：跨重启不可排序、不可展示，暴露即误用；模板列表按 `name` 升序（稳定且跨重启一致） |
| 排序口径 | run 列表按 `started_at` 倒序（同一进程内可比）；跨重启的旧行只在同一次启动的库内有序，不得与「最新」语义混用 |

| 约束 | 说明 |
|---|---|
| 状态枚举不互借 | `WorkflowRunStateDto` 与 `WorkflowNodeRunStateDto` 各自独立（值域相同不代表可互换：run 的 `waiting` 是「整体等人」，节点的 `waiting` 是「该节点等人」）；`WorkflowNodeRunStateDto` 与内核侧 `NodeState`（L1）也**不互借、不互转**（K5） |
| `params` 与类别联动 | `kind = "hitl"` 时 `params` 落库恒为 `null`；若入参带了非 `null` 的 `params`，**适配层归一化为 `null`**（`hitl` 不消费 turn 参数），**不新增第 11 类校验**（§6.3 十类闭集不变） |
| `tokens` 的来源 | `adapters` 层按 `assistantMessageId` 调 `assistant-storage::token_usage` 的按 message 读接口 join（I69a §9.6）；编排 crate 不感知用量 |
| 入参不带派生量 | `SaveInput` 不带 `version` / 时间列 / `nodeCount`；`WorkflowRunStartInputDto` 不带 `runId`（宿主生成） |
| 出参的派生量由宿主算 | `elapsedMs`（宿主读时算）、`nodeCounts`（台账聚合）、`nodeCount` / `edgeCount`（模板 `spec` 计数）、`tokens`（join 用量表）、`templateName`（join 模板表）——前端**不得**自行派生或改算（§2.5.2 / §1.2） |
| 计数与台账同源 | `nodeCounts` 由台账聚合（`workflow_node_runs` 按 `state` 计数），不由事件序列累加（INV8） |
| `layout` 不参与校验 | `positions` 只影响渲染，缺项按默认网格由前端补位，不回写（I69a INV13） |

### 2.5.3 类型清点表（R4 冻结判据）

R4 出齐时按下表逐项核对：**26 项全在**才算 wire 契约冻结；缺一项即「未冻结」，不得进入实现。勾选记录在 I69 任务台账，本节只作清单来源。

| # | 类型 | 类别 | 定义处 | 是否进 `protocol_bindings.rs` |
|---|---|---|---|---|
| 1 | `WorkflowNodeKindDto` | 枚举 | §2.5 末 | 是（作为字段类型随宿主 DTO 绑定） |
| 2 | `WorkflowEdgeConditionDto` | 枚举 | §2.5 末 | 同上 |
| 3 | `WorkflowRunStateDto` | 枚举 | §2.5 末 | 同上 |
| 4 | `WorkflowNodeRunStateDto` | 枚举 | §2.5 末 | 同上 |
| 5 | `WorkflowValidationIssueKindDto` | 枚举 | §2.4 | 同上 |
| 6 | `WorkflowPositionDto` | 值对象 | §2.5 | 同上 |
| 7 | `WorkflowRunBudgetsDto` | 值对象 | §2.5 | 同上 |
| 8 | `WorkflowTokenUsageDto` | 值对象 | §2.5 | 同上 |
| 9 | `WorkflowSpecDto` | 输出 | §2.5 | 同上 |
| 10 | `WorkflowNodeDto` | 输出 | §2.5 | 同上 |
| 11 | `TurnNodeParamsDto` | 输出 | §2.5 | 同上 |
| 12 | `WorkflowEdgeDto` | 输出 | §2.5 | 同上 |
| 13 | `WorkflowGroupDto` | 输出 | §2.5 | 同上 |
| 14 | `WorkflowLayoutDto` | 输出 | §2.5 | 同上 |
| 15 | `WorkflowTemplateDto` | 输出 | §2.5 | 同上 |
| 16 | `WorkflowTemplateSaveResultDto` | 输出 | §2.5 | 同上 |
| 17 | `WorkflowTemplateSummaryDto` | 输出 | §2.5 | 同上 |
| 18 | `WorkflowRunDto` | 输出 | §2.5 | 同上 |
| 19 | `WorkflowNodeCountsDto` | 输出 | §2.5 | 同上 |
| 20 | `WorkflowNodeRunDto` | 输出 | §2.5 | 同上 |
| 21 | `WorkflowValidationIssueDto` | 输出 | §2.4 | 同上 |
| 22 | `WorkflowRunEventDto` | 输出（事件） | §2.5 | **是**（事件 payload 单独登记，漏登记即漏校验） |
| 23 | `WorkflowTemplateSaveInputDto` | 输入 | §2.5 | 是（`deny_unknown_fields` + `optional = nullable`） |
| 24 | `WorkflowRunStartInputDto` | 输入 | §2.2 | 同上 |
| 25 | `WorkflowRunBudgetsInputDto` | 输入 | §2.5 | 同上 |
| 26 | `WorkflowGateInputDto` | 输入 | §2.5 | 同上 |

> 输入与输出**不共用类型**（`SaveInput` / `SaveResult`、`RunBudgetsInput` / `RunBudgets` 均分列）：入参允许多字段缺省、出参键恒在，合并成一个类型会让「必填」与「可省」在同一处冲突。

### 2.6 落点文件与拆分（契约侧）

拆分判据见 [CODE-SPLIT-PRINCIPLE](../principle/CODE-SPLIT-PRINCIPLE.md)，落点总表与硬约束见 [I69a §5.5](./I69a-agent-orchestration-base-spec.md)。本节只列**契约四件套各自落在哪个文件**，以及「一个文件塞完 26 个 DTO + 10 条命令 + 全部映射」这一反例为什么不成立：

| 交付物 | 落点 | 文件划分 | 拒绝的单文件形态 |
|---|---|---|---|
| 26 个 DTO | `assistant-protocol/src/orchestration.rs` | 单文件（单一变化原因：契约变更），`lib.rs` 只加 `pub mod orchestration;` 与 `pub use` | 不把 DTO 散落到 `commands.rs` / `events.rs`（那会让契约变更分裂成多处） |
| 10 条命令 | `src-tauri/src/cmd/orchestration/` | `mod.rs`（注册）+ `template.rs` + `run.rs` + `node.rs` + `reconcile.rs` | **不写单文件 `cmd/orchestration.rs`**：命令体 + 参数校验 + 错误码映射会同时承载三类变化原因 |
| DTO ↔ 领域映射 | `src-tauri/src/adapters/orchestration/` | `mod.rs`（`pub use`）+ `template.rs` + `run.rs` + `node.rs` + `input.rs` + `event.rs` | **不写单文件 `adapters/orchestration.rs`**：映射与派生量是两个变化原因，且 26 个 DTO 的双向映射必然破 900 行 |
| 事件 payload 广播 | `src-tauri/src/adapters/orchestration/event.rs` + 宿主注册处 | 映射与注册分离：映射在 `event.rs`，`workflow-run-event` 的 emit 名与 payload 类型在注册处单点声明 | 不在 `cmd/` 里直接 `emit`：命令层只做参数校验 + 调领域 + 返回 |

**判据落地**：

| # | 规则 |
|---|---|
| 1 | `assistant-protocol/src/lib.rs` 的新增面**只有一行** `pub mod orchestration;`（外加必要的 `pub use`）；不得把 DTO 定义写进 `lib.rs` |
| 2 | `adapters/orchestration/` 与 `cmd/orchestration/` 在 R4 **首次落地即为目录**，不先写单文件再拆（避免"搬移 + 改写"混合提交，原则 §7） |
| 3 | 派生量（`elapsedMs` / `nodeCounts` / `templateName`）只在 `adapters/orchestration/run.rs` 计算，命令层与 crate 内均不重复实现（单一事实源） |
| 4 | token 归因的 join 只在 `adapters/orchestration/node.rs`，不在 `cmd/` 也不在 crate 内（crate 只持有 `assistant_message_id`，I69a §9.6） |
| 5 | 错误码映射（§2.3）落 `cmd/orchestration/` 各文件内，**不集中成一个 `errors.rs`**：错误码与命令一一对应，集中后会变成"每次加命令都要改同一文件"的伪单一职责 |

---

## 3 前端接缝

### 3.1 允许出现的界面

| 界面 | 内容 | 数据来源 |
|---|---|---|
| 模板列表 | 名称 / schema 版本 / 节点数 / 边数（**不含时间**，见 §2.5.2） | `list_workflow_templates` |
| 模板详情（只读） | 节点与边的结构化列表（非画布） | `get_workflow_template` |
| run 详情 | run 状态 / 节点状态 / 预算 / 结果跳转 | `get_workflow_run` + `list_workflow_node_runs` |
| run 列表 | 选叠加对象（模板 / 来源会话过滤） | `list_workflow_runs` |
| 运行入口 | 选模板 + 选会话 + 发起 | `start_workflow_run`；**表单形态以 [I69c §4.5](./I69c-agent-orchestration-canvas-spec.md) 为准**，本文只定数据来源与字段规则 |
| gate 操作 | proceed / reject + 备注 | `resolve_workflow_gate` |

> **现状（2026-11-29 R5 交付后）**：`src/features/orchestration/` 已存在并注册为独立页面（路由 `/agent-orchestration`，侧栏键 `common.navigation.agent_orchestration`）。R5 已按 A27 把原画布占位**下线**，页面收敛为入口 + 空态；接缝四件套落地为 `orchestration.service.ts`（10 条命令唯一入口，全部经 `tauriInvoke`）、`events.ts`（全仓唯一 `workflow-run-event` 订阅入口）、`projection.ts`（`runId → nodeId` 两级键控投影纯函数）、`reconnect.ts`（全量读 → 事件增量 → 一致性核对 → 用户显式 `reconcile_workflow_run`）。卡片投影 `ORCH_CARD_KINDS` + `orchCardOf` / `orchPaletteItemsOf` 保持不动，供 W3 / W4 复用。编排已从观测页移除，观测页回到「只读观测」职责。

**不出现**：画布编辑器、节点拖拽、连线绘制、自动布局（属 W3 / W4，见 [I69c](./I69c-agent-orchestration-canvas-spec.md)）。画布侧既有设施（W1 / W2，I66 / I68 已归档，代码在 `src/features/canvas/`）本阶段不扩展、不接后端；R5 交付的接缝不复用其编辑行为。

### 3.2 读取纪律（K1–K12）

| # | 纪律 | 依据 |
|---|---|---|
| **K1** | 只经 §2.1 命令与 `workflow-run-event` 读写；不直连数据库、不读 Rust 内部状态 | INV8 |
| **K2** | run / 节点状态只来自台账命令结果与事件；**不得**从本地缓存、时间戳、消息列表反推 | INV8 |
| **K3** | 前端**不产生** `workflow-run-event`；事件只由宿主发出 | INV3 |
| **K4** | 预算未配置渲染为「未配置」，**不得**渲染 `0`，也不得以 `0` 表示无限 | INV11 |
| **K5** | `NodeRunState`（L2，7 值）与 `NodeState`（L1，7 值）**各自独立类型**，不互借、不互相转换 | [I69a §1.3](./I69a-agent-orchestration-base-spec.md) |
| **K6** | `skipped` 在编排语境必须带「调度阻断」限定语；不得与观测面的「报告未执行」混用 | [I69a §2.2](./I69a-agent-orchestration-base-spec.md) |
| **K7** | 前端**不做**就绪集合计算、并行判定、冲突域判定——这些只在 `schedule.rs` | [I69a §9.1](./I69a-agent-orchestration-base-spec.md) |
| **K8** | 前端只允许两类 run 级控制：`resolve_workflow_gate` 与**用户显式发起**的 `cancel_workflow_run`；不自动 resolve、不代填 `note`、不自动取消、不自动 `reconcile` | [I69a §9.5](./I69a-agent-orchestration-base-spec.md)；形态见 [I69c §4.6](./I69c-agent-orchestration-canvas-spec.md) |
| **K9** | 运行入口只有一个：`start_workflow_run`；不得在前端拼装 turn 请求或调用会话发送命令来「模拟」节点 | INV1 |
| **K10** | 不实现节点结果缓存、不做「已完成节点跳过重跑」 | D3 / D15 |
| **K11** | 模板编辑器与运行态叠加的形态不在本波；本波只交付只读详情与 run 面板 | §3.1 |
| **K12** | 前端卸载 / 刷新 / 断连**不影响** run：run 在宿主推进，前端重连后经命令拉全量 | D4 |

### 3.3 事件消费

| 项 | 规则 |
|---|---|
| 订阅 | `listen("workflow-run-event")`，按 `(runId, nodeId)` 归并到本地视图 |
| 非当前 run | 视图只维护**当前选中 `runId`** 的节点状态；其它 run 的事件只更新 run 列表项（若有），不建第二份节点视图。切换 run 时按 §3.3「重连」同一路径整表重拉，丢弃上一 run 的节点增量 |
| 落库 | 事件不写任何前端持久化（localStorage / IndexedDB） |
| 一致性 | 收到事件后只更新对应节点与 run 概览；**不**用事件序列重建 run 状态 |
| 重连 | 重连或页面恢复 → 调 `get_workflow_run` + `list_workflow_node_runs` 拉全量，丢弃本地增量 |
| 缺事件 | 视图与台账不一致时以台账为准；可提示调 `reconcile_workflow_run`，但**不得**前端自行修补状态。提示与入口的呈现归 [I69c §4.6](./I69c-agent-orchestration-canvas-spec.md)，且只由用户显式触发（K8） |

---

## 4 验收（A25、A27）

| # | 判据 | 检查方式 |
|---|---|---|
| **A25** | 两个 run 并行时事件不串台（按 `(runId, nodeId)` 键控） | 集成测试（O12） |
| **A27** | **仅约束 R5 交付时的目录形态**：`src/features/orchestration/` 出现且只出现：模板列表 / 模板详情（只读）/ run 列表 / run 详情 / 运行入口；K1–K12 逐条可核。**豁免**：R5 之前的独立编排页（`OrchestrationPage.tsx`，路由 `/agent-orchestration`）当前为画布占位——纯前端构造器数据（`ORCH_CARD_KINDS` + `orchCardOf`）、不接后端命令、不持久化，不计入；R5 落地时该占位须下线或收敛为上述五项之一。**不约束 W3 / W4**：模板编辑器与运行态叠加在同一 feature 内落地时，其形态与判据由 [I69c §6](./I69c-agent-orchestration-canvas-spec.md) 的 UI1–UI15 接管，本条不再作为审查依据 | 目录审查 + 单测（K1–K12） |

> 其余判据 A1–A24、A26、A28–A32 在 [I69a §13](./I69a-agent-orchestration-base-spec.md)。

---

## 5 本卷相关未决问题

全表见 [I69a §15](./I69a-agent-orchestration-base-spec.md)；与本卷直接相关的三条：

| # | 问题 | 当前处置 |
|---|---|---|
| OQ6 | HITL 是否支持「多选项 + 表单」 | v1 只有 `proceed` + `note`；gate 输入 DTO 不为此预留字段 |
| OQ7 | run 预算的 token 实时闸门 | 只归因不闸门；`budgets` 不设 token 字段 |
| OQ8 | 模板版本与用户可见版本号的关系 | `version` 只表示 schema 版本；DTO 不引入用户版本号 |

> OQ9 已定案（D22）：`version` 与当前 schema 不等时，`get_workflow_template` 与 `start_workflow_run` 均返回 `CommandError`（`Validation`），不降级、不迁移。
>
> **关闭权**：OQ 只由 [I69a §15](./I69a-agent-orchestration-base-spec.md) 关闭。本卷只承接裁定输入（OQ6 的多选项形态、OQ8 的历史版本）；触发裁定时回提 I69a，由 I69a 同批次更新全表，本卷无权自行关闭或另立编号。

---

## 6 上游承接清单（附录）

> 与 [I69a §16.1](./I69a-agent-orchestration-base-spec.md) 一一对应：本表是本卷对上游冻结项的**落点清单**。上游新增冻结项时，本表与 [I69a §16.1](./I69a-agent-orchestration-base-spec.md) 同批次更新；缺任一落点即视为上游成果丢失，本卷不得标记为可实施。

| 承接 ID | 内容（不复述，回上游） | 本卷落点 |
|---|---|---|
| `INV1` | 唯一发射者 | K9（§3.2） |
| `INV3` | 观测只读 | §1.1 事件单向、§2.3 |
| `INV4` | 失败不回灌 | K12 |
| `INV5` | 执行节点集合受 O3 约束 | §2.2 节点类别闭集 |
| `INV6` | 双模板分离 | §2 DTO 不引用 turn 模板类型 |
| `INV7` | 静态图 | §2.4 校验错误闭集 |
| `INV8` | 台账唯一 | K1 / K2 |
| `INV9` | 取消树幂等 | `cancel_workflow_run`（§2.1） |
| `INV10` | 会话互斥不被绕过 | `nodeConversations` 解析（§2.2） |
| `INV11` | 预算未配置 ≠ 0 | `budgets`（§2.2）/ K4 |
| `INV12` | wire 最后冻结 | §2 头部与 §2.3 |
| `INV13` | 坐标不进语义 | `WorkflowTemplateDto` 的 `spec` / `layout` 分列 |
| `D5` | 不落原始事件 | §1.1 事件是广播、无回执 |
| `D6` | 并发键 `(run_id, node_id)` | §1.1 事件键 |
| `D8` | 预算分层 | §2.2 `budgets` 无 token 字段 |
| `D9` | HITL 回答只进台账 | §2.1 `resolve_workflow_gate` |
| `D12` | run 与会话归属 | §2.2 `originConversationId` / `nodeConversations` |
| `D13` | 坐标与语义分列 | §2 `WorkflowTemplateDto` |
| `D14` | 冲突域 | 前端不做判定（K7） |
| `D18` | `group` 不是节点类别 | §2.2 节点类别闭集 |
| `D22` | 版本不等即拒 | §2.4 / §5 |
| `CONST-NODE-KIND-2` · `CONST-EDGE-COND-3` · `CONST-INVALID-GRAPH-10` · `CONST-RUN-STATE-7` · `CONST-NODERUN-STATE-7` · `CONST-CMD-10` · `CONST-EVENT-1` · `CONST-BUDGET-4` · `CONST-K-12` | 常量值见 [I69a §16.2](./I69a-agent-orchestration-base-spec.md) | §2 wire 与 §2.4 |