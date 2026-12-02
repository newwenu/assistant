# I90 — Agent 编排节点配置：工具装配、会话绑定与工作区

| 项 | 值 |
|---|---|
| 状态 | 设计规格（已实施） |
| 日期 | 2026-11-29 |
| 类型 | 编排模板 schema 升版 + 节点级配置（协议 / 装配链路 / 前端 UI）+ 模板生命周期管理与其界面（列表容错 / 删除 / 工具栏入口 + 管理弹窗） |
| 依据 | [CODE-SPLIT-PRINCIPLE](../../principle/CODE-SPLIT-PRINCIPLE.md)（拆分判据，§15 只引用不复述）、[doc-naming-spec](../../store/doc-naming-spec.md)、[tasklist-writing-spec](../../store/tasklist-writing-spec.md)、[ARCHITECTURE](../../ARCHITECTURE.md) |
| 关联 | I69a-agent-orchestration-base-spec（已归档）、I69b-agent-orchestration-contract-spec（已归档）、I69f-agent-orchestration-tool-assembly-spec（已归档）、I38h-workspace-spec（已归档）、I70-approval-granularity-spec（已归档）、I38d-agent-frontend-modes-spec（已归档） |
| 一句话 | 把编排的 `turn` 节点从「一句话 + 模式/供应商/模型」扩成「可选地收紧工具装配、指定自己的会话、由该会话携带工作区」，模板 schema 由 1 升到 2；旧模板不迁移，但补齐列表容错、删除与一个可打开 / 可删除的模板管理界面，使拒载不等于数据锁死 |

编排的 `turn` 节点本质是一次 Agent 调用，与 chat 侧 `start_turn` 同一条执行链路；因此节点能配置的东西，也必须是会话能配置的东西。本文补两组入口：节点侧的工具装配收紧、节点会话、来源会话工作区（§4–§9）；模板侧的生命周期管理与其界面——列表按行容错、删除、编排页工具栏入口与管理弹窗（§10），后者是「拒载 v1」这一决策的兑现义务，不是附带功能。模板里已有的四个字段（`content` / `modeId` / `providerId` / `modelId`）语义不变。

编号前缀约定：`T` 术语、`J` 判定、`N` 现状取证、`P` 协议与 schema、`C` 收紧语义、`S` 装配链路、`D` 绑定与工作区、`M` 模板管理、`U` 前端交互、`F` 失败与错误、`R` 风险、`X` 不做、`A` 验收、`K` 代码结构、`O` 实施顺序。前缀互不重叠。

---

## 0 术语与命名

| 编号 | 术语 | 含义 | 禁止 |
|---|---|---|---|
| T1 | **节点工具覆盖（node tool override）** | 模板里 `turn` 节点上的一段可选配置，只描述「相对节点所在模式的配置要收紧哪些维度」 | 不叫「节点工具配置」——它不是一份独立配置，而是叠在模式配置上的一层收紧；叫「配置」会让人以为可以独立生效 |
| T2 | **有效配置（effective config）** | 节点所在模式的值 ?? 契约缺省 两层解析的结果（`effective_tool_config` 的产物）；会话持久值不参与 | 不把节点覆盖算进「有效配置」：覆盖是它的后置收紧层；也不把会话快照算进来——节点换 `modeId` 后旧快照会让「跑在哪个模式」与「用哪个工具集」分叉 |
| T3 | **收紧（tighten）** | 只能变窄的合成：层级取更窄、审批取更严、白名单取交集 | 禁止出现任何「放宽」分支：覆盖层没有 `disabledTools`、没有 `approvalRules`、没有「补一个会话没开的工具」 |
| T4 | **节点会话绑定（node conversation binding）** | run 发起时为某个 `turn` 节点指定会话，替代默认的来源会话 | 不叫「节点会话」——它绑的是既有会话行，不新建会话 |
| T5 | **来源会话（origin conversation）** | run 发起时由编排页新建、承载全部未绑定节点的那一个会话 | 沿用 I69b 语义；本文只给它加「创建时带工作区」一个能力 |
| T6 | **继承态** | 某个覆盖字段未写（键缺失或 `null`），该维度取有效配置的值 | 不用「默认值」表述——继承值是运行期才确定的，不是模板里的常量 |
| T7 | **不兼容模板行（incompatible row）** | 库内 `version` 与当前 `SCHEMA_VERSION` 不等、或原始 JSON 无法解析的模板行；只能被列出与删除，不能被打开 | 不叫「废弃模板」「损坏模板」——其中版本不等是正常的历史状态，不是故障 |

---

## 1 判定

| 编号 | 判定 | 依据 |
|---|---|---|
| J1 | 模板 schema 版本由 `1` 升为 `2`；加载时版本不等即拒载，**不降级、不迁移**；同时由 §10 提供列表容错与删除，使拒载不等于数据锁死 | 沿用 I69a 的 D22 口径（版本不等即拒，避免同一份 JSON 在两套语义下被静默改写）；本次改动是给 `params` 加可选键，v1 模板没有该键，语义上等价，但版本号是唯一的语义定位键，不做「v1 按 v2 读」的兼容分支。D22 把「迁移或拒绝提示」的责任留给引入 v2 的波次，本次选择拒绝，因此必须兑现配套出口（J18） |
| J2 | 节点工具覆盖**只允许收紧**，字段仅三项：层级上限、审批级别、工具白名单 | I69f 已裁定「只收紧」；白名单可表达「禁用」（不勾即不在白名单），因此不需要 `disabledTools`；审批规则属用户全局策略层，节点级复制会与其唯一写入口分叉 |
| J3 | 三个字段各自独立可缺省，缺省即「继承节点所在模式的配置」；`null` 与键缺失同义 | 与既有 `modeId` / `providerId` / `modelId` 的「留空即继承」写法同构，用户只需学一套心智；区别是那三个字段继承会话当前值，工具覆盖继承模式值（T2） |
| J4 | 覆盖层只在「按会话解析」分支生效（编排节点没有前端）；`selection = Some` 的 chat 手动发送路径不传覆盖 | 手动发送的配置由前端解析后整份下发，再叠一层收紧会产生「用户看到的配置」与「实际装配」不一致 |
| J5 | `assistant-orchestrator` 仍零工具感知：`toolOverride` 在 `CompiledTurn` / `LaunchTurnSpec` 里是不透明 JSON | I69a INV2：编排 crate 不依赖任何工具 crate、不出现工具类型；收紧语义全在 `src-tauri/src/adapters/tool_assembly.rs` |
| J6 | 覆盖在**保存时**即校验，非法值走 `issues` 不写库；执行期再按同一规则解码 | 与 `validate_workspace_root` 的既有纪律一致（保存时说合法、执行时也说合法）；避免模板存进去、每次 run 都在同一节点失败 |
| J7 | 节点会话绑定复用已存在的 `WorkflowRunStartInputDto.nodeConversations`，本次只做前端暴露，不新增命令、不改协议 | 字段与 `compile_turns` 的消费逻辑已在位（N6），补 UI 即可 |
| J8 | 绑定允许重复（两个节点绑同一会话是合法的顺序执行形态）；并行撞同一会话时由既有会话互斥规则让**该节点**失败，前端只给警告、不阻断提交 | 编排层不自建 turn 队列（I69a）；提交期阻断会把「顺序共享会话」这一合法用法一并否掉 |
| J9 | 工作区**不做节点级字段**：工作区是会话的属性，节点通过绑定会话获得自己的工作区 | 工作区解析唯一入口是 `resolve_workspace`（只读会话行），再加一层节点级覆盖会产生第二个解析入口 |
| J10 | 来源会话创建命令增加可选工作区入参；传了就必须合法，不合法即 `Validation`，不传即未配置 | 与 `patch_conversation` 的 `workspace_root` 校验同一条 `validate_workspace_root`，不允许出现「创建时放过、改绑时拒绝」的双口径 |
| J11 | 工具覆盖随模板保存（模板级事实）；会话绑定与来源会话工作区只活在 run 表单状态里（run 级事实） | 绑定指向的是某一时刻存在的会话行，写进模板会让模板依赖数据库瞬时状态 |
| J12 | 不复用 `ToolConfigPanel` 组件，只复用其纯函数（`chat/core/toolConfig.ts`） | 该组件绑 `ConversationToolConfig`（含 `disabledTools` / `approvalRules`）与「写回模式默认值」「去设置编辑规则」两个不属于节点的动作；复用组件等于把节点覆盖做成第二份会话配置 |
| J13 | 前端新增的三块 UI 各成独立组件，`ParamPanel` / `RunPanel` 只做装配与回调透传 | CODE-SPLIT-PRINCIPLE §1：一个文件一个变化原因；参数面板已有四个字段的编辑职责，再塞三个带异步数据源的区块会让它同时对应「模板编辑」与「运行发起」两类变化 |
| J14 | 本次改动不改任何既有 DDL、不改台账列、不新增事件 | `workflow_templates` 与 `workflow_runs` 的 `template_version` 已在位（N11），run 台账凭版本号即可定位当时的模板语义 |
| J15 | 模板列表逐行容错：单行版本不等或原始 JSON 损坏都不得让整表失败，摘要必须携带兼容标记 | N18：`TemplateStore::list` 逐行过版本门，`collect` 遇首个 `Err` 即整条命令失败；N20：前端把列表失败当页面级错误，导致存量 v1 行一旦存在就整页打不开，连新建都进不去 |
| J16 | 新增删除命令，且为**硬删**，不做软删 / 归档标记 | 软删会留下第二类「已归档但仍打不开」的行，等于把问题换个名字留着；台账对模板是弱引用（N21），硬删不会破坏历史 run 的可读性 |
| J17 | 不提供原始导出 / 备份：不兼容行只能被列出与删除，命令面与 UI 都不提供原文导出入口 | 用户明确不提供该能力（X13）；导出需要一条绕过版本门的读取路径，会让「版本门是唯一语义定位键」不再成立（X11），且与「不兼容行不可打开」的处置口径相冲 |
| J18 | 「拒绝」必须兑现可管理出口：J1 的版本门与 §10 的列表容错、删除、管理界面**同批交付**，不得只改 `SCHEMA_VERSION` 就合入 | D22 把迁移或拒绝提示的责任留给引入 v2 的波次；只拒不给出口，存量模板会成为既不可读、也不可删的死数据（N18–N20 已证实整页不可用） |
| J19 | 模板管理界面是本规格的交付目标，不是「删除命令顺带有的 UI」：由编排页工具栏「管理」入口与独立弹窗承载（M7–M12），不新增页面 / 路由 / 侧栏面板；管理属「实体生命周期」这一变化原因，与模板语义版本解耦（M14） | J18 只承诺「有出口」，不承诺「出口可用」：N20 证实列表失败即整页错误、当前无任何管理入口，只加命令与容错仍会让存量 v1 行没有可操作的界面。X12 禁的是独立管理页与实体 CRUD 扩展，弹窗不在其列 |

---

## 2 现状基线

// 无

---

## 3 边界

### 3.1 本规格管什么

- 模板 schema 由 1 升 2 的版本口径，与 v1 模板的加载行为（J1）。
- `TurnNodeParamsDto` 新增 `toolOverride` 的结构、值域与序列化属性（§4）。
- 覆盖层的收紧算法（层级取窄、审批取严、白名单取交集）与直通条件（§5）。
- 装配入口的第五个参数、解码点与失败映射（§6）。
- run 表单的节点会话绑定与来源会话工作区（§7）。
- 三块新 UI 的归属、props 边界、继承态写法与 i18n（§8）。
- 保存期校验的落点与错误形状（§9 / §11）。
- 模板生命周期管理及其界面：列表按行容错、删除、编排页工具栏「管理」入口、管理弹窗与首屏三态（§10 M1–M14，J15–J19）。
- 代码结构：本波新增代码的落点与「先抽后加」纪律（§15，K1–K8）。

### 3.2 本规格不管什么

- 变量池、上游节点输出引用、工具调用节点（X1）。
- 节点级 `disabledTools`、`approvalRules`（X2）。
- 节点级工作区字段（X3）。
- v1 模板迁移或降级读取（X4）、不兼容行只读查看（X11）、原始导出 / 备份（X13）。
- 模板重命名 / 复制 / 导入 / 批量清理 / 模板库管理页（X12）。
- 会话自动创建与工作区簿登记（X6）。
- 编排层自建 turn 队列（X7）。
- 运行期把覆盖写回会话 / 模式配置（X8）。

### 3.3 与既有文档的关系

| 文档 | 关系 |
|---|---|
| I69a-agent-orchestration-base-spec（已归档） | 其 D22 版本口径沿用，并在本波兑现「迁移或拒绝提示」留下的后续责任（§10 / J18）；其 INV2「编排层零工具感知」由 §6 继续保证 |
| I69b-agent-orchestration-contract-spec（已归档） | `nodeConversations` 字段的语义、来源会话的创建与命名不变；本文只加一个可选入参 |
| I69f-agent-orchestration-tool-assembly-spec（已归档） | 其 OQ1「节点级工具选择只允许收紧、`maxTier` 取 min、`enabled` 取交集、不带 `approvalRules`」在本规格升 v2 时正式裁定（§5）；其「装配入口唯一」结论不变 |
| I38h-workspace-spec（已归档） | 工作区解析唯一入口与「脏值按未配置处理」的语义不变；本文只让来源会话在创建时就带绑定 |
| I70-approval-granularity-spec（已归档） | 审批四档的单调性被 §5 引用；节点级只取更严档，不新增档位 |
| I38d-agent-frontend-modes-spec（已归档） | `ToolConfigPanel` 的字段语义被复用为「收紧维度的来源」；其组件形态不复用（J12） |

---

## 4 协议与 schema

| 编号 | 约定 |
|---|---|
| P1 | `SCHEMA_VERSION` 改为 `2`；保存时写入 `spec.version = 2`；加载时 `version != 2` 一律 `LoadError::VersionMismatch` |
| P2 | 新增 `TurnNodeToolOverrideDto`，落 `assistant-protocol/src/orchestration.rs`：三字段 `maxToolTier: Option<ToolTierDto>`、`approvalLevel: Option<ApprovalLevelDto>`、`enabledTools: Option<Vec<String>>` |
| P3 | `TurnNodeToolOverrideDto` 是**输入 DTO**：`#[serde(rename_all = "camelCase", deny_unknown_fields)]`，三个 `Option` 均标 `#[ts(optional = nullable)]`；不写 `skip_serializing_if`（输出键恒在、值 `null`） |
| P4 | `TurnNodeParamsDto` 增 `tool_override: Option<TurnNodeToolOverrideDto>`，**不标** `#[ts(optional = nullable)]`：它与同结构另外四个字段一致，前端声明为必填可空（继承态写 `null`）；其余四字段不动 |
| P5 | 模板 JSON 形态：`nodes[].params.toolOverride`；值为 `null` 即继承；键缺失同样按继承处理（读取侧统一归 `None`，兼容手写模板） |
| P6 | 值域：`enabledTools` 每项去空白后非空、长度 ≤ 128、整表 ≤ 64 项、不得重复；越界即保存期 `issues`（§9） |
| P7 | `CompiledTurn` 增 `tool_override: Option<serde_json::Value>`（不透明转发），并**去掉 `Eq`** derive（`Value` 只实现 `PartialEq`）；`LaunchTurnSpec` 同步增同名字段 |
| P8 | `create_workflow_origin_conversation` 增可选入参 `workspace_root: Option<String>`（前端传 `workspaceRoot`）；不新增命令 |
| P9 | 未知键由 `deny_unknown_fields` 在命令反序列化阶段拒绝；本文不引入任何「宽松忽略未知键」的分支 |
| P10 | DTO 变更后必须 `npm run contract:gen`；禁止手改 `src/types/protocol.contract.ts` |
| P11 | `WorkflowTemplateSummaryDto` 增 `compatible: bool` 与 `incompatible_reason: Option<WorkflowTemplateIncompatibilityDto>`（输出 DTO，键恒在、值 `null`，不加 `skip_serializing_if`）；`node_count` / `edge_count` 改为 `Option<i64>`，语义见 M3 |
| P12 | 新增输出枚举 `WorkflowTemplateIncompatibilityDto`（`versionMismatch` / `malformed`）：输出 DTO，`rename_all = "camelCase"`，不设 `deny_unknown_fields` |

---

## 5 收紧语义

覆盖层对有效配置（T2）的合成规则，唯一实现落 `src-tauri/src/adapters/tool_assembly.rs` 的新函数 `tighten_tool_config`。

| 编号 | 维度 | 规则 |
|---|---|---|
| C1 | 生效前提 | 先按节点所在模式解析出有效配置（节点 `modeId` 优先，否则取会话行自身的模式；会话持久值不参与，T2）；覆盖层在其后应用，永远不能成为「第一份配置」 |
| C2 | 层级上限 | 覆盖有值 → 取 `min(有效值, 覆盖值)`（序 `sandbox < os < external`）；无值 → 有效值原样。界面不写该维度（U2 由白名单自动推理），字段保留给手写模板与后续需求 |
| C3 | 审批级别 | 覆盖有值 → 取 `max(有效值, 覆盖值)`（序 `none < workspace_write < dangerous_only < all_os_tools`，值越大越严）；无值 → 有效值原样 |
| C4 | 工具白名单 | 覆盖有值 → 取「有效名单 ∩ 覆盖名单」，保持有效名单的顺序；结果为空即「本节点无工具」；无值 → 有效名单原样 |
| C5 | 不参与合成的字段 | `disabledTools` 与 `approvalRules` 原样取自有效配置，覆盖层不承载、不修改 |
| C6 | 单调性 | 合成结果在任何维度都不比有效配置更宽；同一覆盖重复应用结果不变（幂等） |
| C7 | 覆盖名单的越界项 | 覆盖名单里有效配置未启用的工具会被交集直接丢弃，不报错；这是「只能收紧」的正常表现，由 UI 提示承担（R2） |
| C8 | 非 agent 模式 | 有效配置为契约缺省（空名单）时，覆盖仍按 C1–C4 应用，结果仍是空工具集；覆盖不会让 chat 链路获得工具 |

---

## 6 装配链路

| 编号 | 约定 |
|---|---|
| S1 | `assemble_turn_tools` 增第五参数 `overlay: Option<&TurnNodeToolOverrideDto>`；仅在 `selection = None` 分支参与合成（J4） |
| S2 | `specs` 与策略执行器仍由**同一份最终配置**派生（合成后的配置），不得一处用有效配置、一处用合成配置 |
| S3 | 策略执行器的 `conversation_id` 与工作区解析不变：工作区仍由会话行给出（J9） |
| S4 | `host.rs` 从 `spec.tool_override` 解码为 `TurnNodeToolOverrideDto`；解码失败即 `LaunchError::InvalidInput`，不静默丢弃覆盖 |
| S5 | 节点模式（`spec.mode_id` 优先，否则会话行的 `mode_id`）既是有效配置的唯一来源，也是 `start_turn` 使用的模式——两者必须同源，否则「跑在哪个模式」与「用哪个工具集」会分叉 |
| S6 | `start_turn` 的调用形态不变（`tool_config: None` + 装配给出的 `specs` + 装配给出的执行器） |
| S7 | 覆盖不写回任何持久层：不更新会话 `tool_config_json`，不更新模式 `tool_config_json`（J11 / X8） |

---

## 7 节点会话绑定与工作区

| 编号 | 约定 |
|---|---|
| D1 | 绑定是 run 级事实：只存在表单状态，随 `WorkflowRunStartInputDto.nodeConversations` 下发；不写进模板（J11） |
| D2 | 未绑定的 `turn` 节点回落到来源会话；绑定值必须是既有会话 id，未知节点 id 由既有 `UnknownNodeBinding` 拒绝（N3） |
| D3 | 无绑定时 `nodeConversations` 下发 `null`（不是空对象），避免「空映射」与「未配置」两种形状并存 |
| D4 | 前端只列出既有会话（`chatService.listConversations()`），不提供「新建会话并绑定」入口；会话在建表单之后被删除时，该节点按既有启动失败路径失败（F5） |
| D5 | 同一会话被 ≥ 2 个节点绑定时，表单显示警告但允许提交（J8）；并行撞车由会话互斥让该节点失败（F6） |
| D6 | 来源会话工作区是可选值：`null` / 空串即未配置，命令按「不传」处理；有值时必须通过 `validate_workspace_root`（J10） |
| D7 | 工作区落库值取 `canonicalize` 原样（含 Windows `\\?\` 前缀），展示侧剥离前缀的既有规则不变 |
| D8 | 选择目录只调 `workspaceService.chooseDir()`，不自动 `register`（X6）；登记与否由工作区簿自己的入口决定 |

---

## 8 前端交互

| 编号 | 约定 |
|---|---|
| U1 | 模板侧：`ParamPanel` 在 `turn` 节点下增加「工具装配」区，内容由新组件 `NodeToolOverrideSection.tsx` 渲染；`ParamPanel` 只透传 `toolOptions` 与 `onParams` |
| U2 | 该区三个维度都不设「先开开关」的前置步骤：层级上限只读展示（由所选工具的最高层级自动推理，不写入模板）；审批级别下拉默认填充最宽档 `none`，选到默认档即回到继承；工具白名单列表默认不勾选，勾选即把本节点限制为所选工具，全部不勾选即「本节点无工具」（写空名单，不跟随模式），回到继承只能走「改为跟随模式」这一显式动作；继承态另给「不使用任何工具」一键入口，避免必须「先勾再取消」才能表达空名单 |
| U3 | 继承态写 `null` 而非镜像值（T6）：单维度继承 → 该维度键为 `null`；三段全继承 → `toolOverride` 为 `null`。审批默认档与继承在合成上等价（C3 取更严、`none` 不改有效值），因此填充的默认值不改变任何节点的运行行为。白名单的空名单与继承**不等价**（C4 空交集 → 无工具），因此两种状态必须分开表达：空名单写 `[]`，继承写 `null`，互不折叠 |
| U4 | 白名单候选集来自 `useToolCatalog`，按 `chat/core/toolConfig.ts` 的 `groupToolsByTier` 分组渲染，勾选列表常驻（无前置开关）；面板常驻一行「只会在节点所在模式的配置上收紧」的说明与一行「勾选即限制、全部不勾选即没有工具」的说明（C7 / R2）；空名单时层级行以警示色显示「无工具」（C4 空交集） |
| U5 | `setParams` 增 `toolOverride` 合并：`undefined` 保持原值、`null` 写回继承态、对象则整体替换；其余四字段合并规则不变（N14） |
| U6 | 运行侧：`RunPanel` 在发起表单增加「节点会话」区，新组件 `NodeSessionBindingSection.tsx`；节点清单由页面以「turn 节点 id + 标题」注入，面板不读草稿 |
| U7 | 运行侧：来源会话工作区由新组件 `RunWorkspacePicker.tsx` 渲染；目录选择通过页面注入的 `onPickWorkspace` 回调完成，面板不直接调服务（与 `RunPanel` 现有「命令只经页面」的纪律一致） |
| U8 | `RunFormState` 增 `nodeConversations` 与 `originWorkspaceRoot` 两个字段；`startInputOf` 把前者按 D3 合成下发值，后者不进 `RunStartDraft`，由页面传给来源会话创建命令 |
| U9 | 页面 `startRun` 把 `originWorkspaceRoot` 传给 `createOriginConversation`；服务函数签名同步增第五个可选参数 |
| U10 | i18n 键落 `orch` 命名空间，`zh-CN` 与 `en-US` 同步补齐；不新增命名空间 |
| U11 | 三块新组件的样式落 `orchestration.module.css`，不新增 CSS 文件；禁止硬编码颜色（既有边界测试口径，N17） |

---

## 9 保存期校验

| 编号 | 约定 |
|---|---|
| V1 | 覆盖结构校验落 `src-tauri/src/adapters/orchestration/template.rs`，与 `from_save_input` 同一出口，失败以 `issues` 回传（N12） |
| V2 | 校验项：白名单值域（P6）；`enabledTools` 为 `Some` 且为空数组时合法（表示本节点无工具），不视为非法 |
| V3 | 校验不检查「工具是否存在」：工具目录是运行期事实，模板不依赖它 |
| V4 | 校验失败不写库；`save_workflow_template` 的返回形状与既有 issues 路径一致 |

---

## 10 模板生命周期管理与其界面

「拒载 v1」不是一句口号，它有一个必须兑现的后果清单（J18）：存量模板既然不能打开，就必须能被列出与删除。缺任一项，版本门一落地就是整页不可用（N18–N20）。删除是唯一的终态处置，本文不提供导出 / 备份（J17）。管理界面是本规格的交付目标而非附带产物（J19）：入口不另开页面，落在编排页工具栏的「模板」下拉旁（M7），弹窗只做「打开 / 删除」两件事。

| 编号 | 约定 |
|---|---|
| M1 | 列表容错落 `TemplateStore`：新增**不校验**的行读取入口（直接复用 `store::list_templates` 的原始行，N18），逐行判定兼容性；任何单行失败都不得中断整表（J15） |
| M2 | 兼容判定为三值闭集，落协议枚举 `WorkflowTemplateIncompatibilityDto`：`versionMismatch`（版本不等）/ `malformed`（原始 JSON 不可解析）；兼容行的该字段为 `null` |
| M3 | `WorkflowTemplateSummaryDto` 增 `compatible: bool` 与 `incompatibleReason: WorkflowTemplateIncompatibilityDto \| null`；`nodeCount` / `edgeCount` 改为 `i64 \| null`——不兼容行的计数按原始 JSON 尽力解析（只数 `nodes` / `edges` 数组长度，不看版本），解析失败即 `null`，不得用 `0` 冒充 |
| M4 | 删除命令 `delete_workflow_template`：入参 `id`，返回 `()`；目标不存在即 `workflow.template_not_found`（与读路径同键，不新增错误码） |
| M5 | 删除为硬删（J16）：只 `DELETE FROM workflow_templates WHERE id = ?1`，不级联 `workflow_runs` / `workflow_node_runs`；历史 run 仍可读，`templateName` 回 `null`（N21） |
| M6 | 删除命令落 `src-tauri/src/cmd/orchestration/template.rs` 并注册到 `ipc.rs`；服务对象加 `deleteTemplate` 一个方法；不新增命名空间。**不提供任何导出 / 备份命令**（J17） |
| M7 | 管理入口在**编排页工具栏**：紧跟「模板」下拉之后加一个「管理」按钮（`size="small"`），点击打开模板管理弹窗。不新增页面、不新增路由、不放进右侧 `side` 面板（该面板已属 `RunPanel` / `ParamPanel` 职责）——管理是「模板实体生命周期」的变化原因，弹窗独立承载、页面只持有开关状态。工具栏是单行不换行（N22），窄窗口下按钮只保留图标 + `Tooltip`，不把工具栏挤成第二行 |
| M8 | 模板下拉**只列 `compatible` 行**；不兼容行不出现在下拉里，只出现在管理弹窗中。「管理」按钮在不兼容行存在时显示数量角标，保证旧模板不会因为不在下拉里而「看不见」。下拉是「打开」入口，让不可打开的行可被选中只会制造一条必然失败的路径（F2 在 UI 侧因此无触发点） |
| M9 | 弹窗组件 `TemplateManagerModal.tsx`（新建），全 props 进出：`open` / `templates` / `currentId` / `onClose` / `onOpen(id)` / `onDelete(id)`；不读 store、不直接调服务（与 `ParamPanel` 同一纪律，N14）。页面持有列表数据与命令派发，删除后由页面重跑 `listTemplates()` |
| M10 | 弹窗内容为表格，列 = 名称 / 版本 / 节点数 / 边数 / 兼容状态 / 操作。不兼容行：状态列显示 `versionMismatch` 或 `malformed` 文案，操作列只有「删除」；兼容行：操作列有「打开」与「删除」，「打开」等价于工具栏下拉选中（复用既有 `switchTemplate`）。计数为 `null` 时显示占位符，不显示 `0`（M3）。不兼容行的唯一操作是删除，与 J17「不提供只读查看」一致 |
| M11 | 删除交互：`Modal.confirm` 二次确认，文案含模板名、「不可恢复」与「不提供备份」三条信息（R7）；确认后调 `deleteTemplate`，成功后从列表移除并关闭确认框；若删的是 `currentId`，草稿回到首屏选择态；失败按 F8 提示、不关闭弹窗。删除是终态处置，确认信息必须让用户知道没有留档出口 |
| M12 | 首屏态：优先打开第一张 `compatible` 模板；库内只有不兼容行时进入「无可打开模板」态，给出「新建」与「管理」两个入口（不再有错误态）；库内无任何模板时沿用既有「无模板」态（N20）。版本门失败不应升级为页面级错误，管理入口保证全不兼容时仍有处置路径 |
| M13 | i18n 键落 `orch` 命名空间（含工具栏按钮、弹窗列头、两种不兼容文案、删除确认三条信息），`zh-CN` / `en-US` 同步补齐；不新增命名空间（与 U10 同口径） |
| M14 | 管理能力不改模板语义：列表容错与删除都不写任何模板行，也不触碰 `SCHEMA_VERSION`（版本门只由 P1 定义）；管理是实体生命周期操作，与模板语义版本解耦 |

---

## 11 失败与错误

| 编号 | 场景 | 表现 |
|---|---|---|
| F1 | 保存：覆盖值越界 | `issues` 回传，模板不落库 |
| F2 | 加载：`version != 2`（含既有 v1 模板） | `workflow.schema_version_mismatch`（`Validation`），画布不加载。UI 不提供打开不兼容行的入口（M8 / M10），故该错误在 UI 侧只由外部写入或手写模板触发 |
| F3 | 发起：绑定指向未知节点 | 既有 `UnknownNodeBinding` → 命令 `Validation` 错误 |
| F4 | 发起：来源会话工作区非法 | `error.workspace_invalid`（`Validation`），不建会话 |
| F5 | 运行：绑定会话已被删除 | 该节点启动失败（既有 `LaunchError` 路径），run 状态按既有失败矩阵推进 |
| F6 | 运行：同会话并行 | 后发起者收 `SessionBusy` → 该节点失败；不自建队列（X7） |
| F7 | 运行：`toolOverride` 解码失败（存量脏数据） | `LaunchError::InvalidInput`，节点失败；不静默丢弃覆盖 |
| F8 | 删除：目标模板不存在 | `workflow.template_not_found`（`Validation`），不新增错误码 |
| F9 | 列表：单行原始 JSON 不可解析 | 该行标 `malformed`、计数为 `null`；不报错、不中断整表（J15） |

---

## 12 风险

| 编号 | 风险 | 处置 |
|---|---|---|
| R1 | v1 模板升级后不可加载，画布不可视；对应台账 run 行仍在 | 按 J1 / X4 接受；不可加载不等于不可处理：§10 的列表容错让它可见、删除让它可清（J18）。若后续要保住存量并继续编辑，只能另立「显式升级入口」议题，不在本文扩范围 |
| R2 | 用户勾了有效配置未启用的工具，交集后静默失效 | U4 常驻说明；白名单为空时显式警示「本节点将无工具」 |
| R3 | 重复绑定在并行下才失败，用户可能以为绑定无效 | U6 在重复绑定出现时给警告（D5），失败仍由 F6 承担 |
| R4 | 工作区被删除或不可读 | 创建期由 `validate_workspace_root` 拒绝；运行期按既有「脏值即无工作区」语义继续（N10 的 `None` 分支） |
| R5 | `CompiledTurn` 去掉 `Eq` 影响既有比较测试 | 改用 `PartialEq` 断言；不得为保留 `Eq` 把覆盖存成 JSON 文本（会让解码点前移到错误位置） |
| R6 | `ParamPanel` 因新增区块变胖 | U1 的拆分：面板只装配，区块自带 props；不把工具目录与会话列表塞进面板 |
| R7 | 删除模板不可恢复，且不提供备份出口（J17），误删即永久丢失 | M11 的二次确认必须含模板名与「不可恢复 / 不提供备份」；不做回收站（X14）。删除前若需留档，只能由用户在仍可读的环境自行处理，不在本产品能力内 |

---

## 13 不做

| 编号 | 不做 | 理由 |
|---|---|---|
| X1 | 变量池、上游节点输出引用、工具调用节点 | 本议题只补「节点能配置什么」，参数传递是另一类语义，混做会让 schema 一次承担两种变更 |
| X2 | 节点级 `disabledTools`、`approvalRules` | 白名单已能表达禁用；规则层有唯一写入口（chat 侧设置），节点级复制会与其分叉 |
| X3 | 节点级工作区字段 | 工作区解析必须唯一入口（J9），节点级字段会造出第二入口 |
| X4 | v1 模板迁移 / 降级读取 / 静默补默认覆盖 | 与 D22 版本口径冲突；静默迁移会让「模板语义」在两处实现 |
| X5 | 模板级默认工具覆盖 | 节点继承所在模式即已覆盖该诉求；模板默认会让「模板」与「模式」都成为配置源 |
| X6 | 会话自动创建、目录自动登记 | 选择目录是取值动作，不是登记动作；隐式登记会让工作区簿出现用户未确认的行 |
| X7 | 编排层自建 turn 队列 | 会话互斥由 agent 运行时既有规则承担 |
| X8 | 覆盖写回会话 / 模式配置 | 覆盖是单次装配的收紧层，不是配置写入口 |
| X9 | 节点会话绑定持久化进模板 | 绑定指向瞬时数据库状态（J11 / D1） |
| X10 | 审批规则编辑入口 | 沿用 chat 侧设置（X2） |
| X11 | 不兼容模板行的「只读查看」 | 免版本门的第二套读取路径会让版本门不再是唯一语义定位键 |
| X12 | 模板重命名 / 复制 / 导入 / 批量清理 / 模板库管理页 | 变化原因是实体 CRUD 与文件交换，与节点配置语义无关；混入会让「版本不变性」与「实体生命周期」互相牵连，另立规格。其中「模板库管理页」指**独立页面**，本规格的工具栏入口与管理弹窗（J19 / M7）不在其列 |
| X13 | 原始导出 / 备份（含导出为文件下载、复制原始 JSON 到剪贴板） | 用户明确不提供；导出需要绕过版本门的读取路径（与 X11 同因），且会让「不兼容行只能删除」这一终态处置出现第二条分支 |
| X14 | 删除回收站 / 软删 | 会留下第二类「已归档但仍打不开」的行（J16） |
| X15 | 本波不做 `OrchestrationPage` 全量拆分 | run 台账、run 控制、画布拖放、dock 布局、节点参数、issues 定位、视图投影七块保持现状（K2）；一次重排会让功能改动与搬移混在一起，违反原则 §7 |
| X16 | 本波不做目录分组重排（不新建 `draft/` / `run/` / `panel/` 等子目录、不引入 barrel 重导出、不用 `components/` / `hooks/` / `utils/` 类型目录） | 分组本身是正确的（K7 已判定编排域过度扁平、方案见 K9），但分组是纯搬移重排，与功能改动混做违反原则 §7，且会让本波全部导入路径重写；按原则 §4.1 的纪律拆成独立波次执行，不并入本波 |

---

## 14 验收

| 编号 | 判据 |
|---|---|
| A1 | `npm run contract:gen` 后 `src/types/protocol.contract.ts` 出现 `TurnNodeToolOverrideDto` 与 `TurnNodeParamsDto.toolOverride`；`npm run contract:check` 零 diff |
| A2 | 版本：v1 模板（`version = 1`）加载返回 `workflow.schema_version_mismatch`；v2 正常加载 |
| A3 | 收紧：单测覆盖 C2（取窄）/ C3（取严）/ C4（交集与空交集）/ C6（幂等）/ C8（非 agent 模式仍为空） |
| A4 | 直通：无 `toolOverride` 的节点，装配结果与改动前逐字段相同（回归单测） |
| A5 | 解码：`toolOverride` 为非法 JSON 时 `LaunchError::InvalidInput`（单测） |
| A6 | 绑定：`nodeConversations` 非空时对应节点用自己的会话、未绑定节点用来源会话（orchestrator 既有用例保持通过 + 前端 `startInputOf` 映射单测） |
| A7 | 工作区：来源会话创建带合法路径时落库为 canonical 值；非法路径返回 `error.workspace_invalid` 且不建会话 |
| A8 | UI：新建节点默认不勾选任何工具，`toolOverride` 为 `null`（只改审批默认档、只看层级展示同样为 `null`）；勾选后该键为非空对象且只含被勾项；勾满全部候选仍为显式名单；把已勾项全部取消后该键为非空对象且 `enabledTools` 为空数组（不回落 `null`）；「改为跟随模式」只清白名单维度；节点会话与工作区改动只影响表单状态 |
| A9 | 门禁：`npm run typecheck` / `npm run lint` / `npm run test` / `npm run rust:gate` / `npm run i18n:index:check` 全通过 |
| A10 | 列表容错：库内同时存在 v1 与 v2 模板时，`list_workflow_templates` 成功返回；v1 行 `compatible = false` 且 `incompatibleReason = "versionMismatch"`，v2 行 `compatible = true`；原始 JSON 损坏的行标 `"malformed"` 且计数为 `null` |
| A11 | 删除：删除后该行不再出现在列表；关联 run 仍能列出且 `templateName` 为 `null`；重复删除返回 `workflow.template_not_found` |
| A12 | 无导出：命令面与 `orchestrationService` 都不存在导出 / 备份方法（J17 / X13） |
| A13 | 首屏：库内只有不兼容模板时，页面进入「无可打开模板」态而非错误态，「新建」与「管理」两个入口可用；下拉中不出现不兼容行，「管理」按钮显示不兼容数量角标 |
| A14 | 代码结构：`useTemplateSession.ts` / `OrchestrationToolbar.tsx` / `TemplateManagerModal.tsx` / `template_compat.rs` 各自只对应一个变化原因（§15 K4–K6）；`OrchestrationPage.tsx` 本波不新增第三类职责，新增代码只落在抽出的接线处（K5） |
| A15 | 提交：纯搬移提交与功能提交分开，搬移提交不改变任何行为与 props 语义（§15 K3 / K8） |
| A16 | 管理弹窗：不兼容行操作列只有「删除」、兼容行有「打开」与「删除」；计数为 `null` 的行显示占位符而非 `0`；删除 `currentId` 后草稿回到首屏选择态；删除失败给出 F8 提示且弹窗不关闭（§10 M10–M11、J19） |
| A17 | 目录形态：本波结束后 `src/features/orchestration/` 无新增子目录、无 `index.ts` barrel（域根平铺）；`K9` 分组方案的每个拟建子目录 ≥3 文件、按职责命名，且判定结论与原则 §4.1 的触发条件一致（登记可执行，非口号） |

---

## 15 代码结构（扁平度与文件长度）

本波要在 `OrchestrationPage.tsx`（约 1100 行、八类变化原因，N23）与 `TemplateStore` 上落功能，两者都处在「职责数先于行数」的审查档上。本节不新立拆分判据，只把 [CODE-SPLIT-PRINCIPLE](../../principle/CODE-SPLIT-PRINCIPLE.md) 的判据落到本波的具体落点：哪些先抽、抽成什么、哪些不许动、提交怎么分。

| 编号 | 约定 |
|---|---|
| K1 | 拆分判据唯一来源是 CODE-SPLIT-PRINCIPLE（§1 一个文件一个变化原因、§2 行数只作初筛、§4.1 前端目录分组、§7 禁止事项）；本节不设行数目标，行数也不进入验收 |
| K2 | `OrchestrationPage.tsx` 属「≥900 优先审查」档（原则 §2），但本波只拆**本波必然要改的两块**：模板会话与工具栏渲染。run 台账、run 控制、画布拖放、dock 布局、节点参数、issues 定位、视图投影七块原样保留，避免一次重排 |
| K3 | 先抽后加：O0 的第一个提交是**纯搬移**，把模板会话与工具栏渲染从页面抽出为 `useTemplateSession.ts` 与 `OrchestrationToolbar.tsx`；第二个提交才加管理按钮、下拉过滤、弹窗接线。纯搬移不改任何行为、不改 props 语义、不改导出路径 |
| K4 | `useTemplateSession.ts` 只承载模板列表 / 加载 / 切换 / 新建与草稿状态，不碰 run、不碰画布、不碰 dock；`OrchestrationToolbar.tsx` 只渲染工具栏、全 props 进出、不读 store（与 `ParamPanel` 同一纪律，N14） |
| K5 | 新增的模板管理不再向页面追加第三类职责：`TemplateManagerModal.tsx` 承载表格与删除确认（M9–M11），页面只持有 `managerOpen` 开关与 `onDelete` / `onOpen` 派发 |
| K6 | 后端：`TemplateStore` 增列表容错与删除后，兼容判定抽为叶子模块 `template_compat.rs`（纯函数：版本比对 + 原始 JSON 计数，不依赖 `store` / `validate`，属原则 §5「共享叶子下沉」）；`template_store.rs` 保留读写编排，新增方法不改变其职责 |
| K7 | 目录分组判定：`src/features/orchestration/` 现为域根平铺（约 20 个源文件，可划出草稿派生 / 运行态 / 编辑面板三组互不依赖职责，每组 ≥3 文件），已达原则 §4.1 的**过度扁平**触发条件，按职责收进子目录是正确处置。但分组是纯搬移重排，与本波功能混做违反原则 §7，故**本波不重排**：新增文件仍落域根，与既有平铺同列；分组另立独立波次（只改导入路径、无 barrel、域入口 `module.ts` 与 `orchestration.module.css` 留域根），方案见 K9 |
| K8 | 提交纪律：纯搬移与语义改写分两次提交（原则 §7）；不借本波做全量重排、不改公开 props 语义、不为行数拆分 |
| K9 | 分组方案（后续波次执行，本波只登记不实施）：`draft/` = `draft.ts` / `draftOps.ts` / `templateView.ts` / `cardKinds.ts` / `objects.ts` / `issues.ts` / `types.ts`；`run/` = `runForm.ts` / `RunPanel.tsx` / `overlay.ts` / `projection.ts` / `reconnect.ts` / `events.ts` / `orchestration.service.ts`；`panel/` = `ParamPanel.tsx` / `IssueList.tsx` / `NodeToolOverrideSection.tsx` / `NodeSessionBindingSection.tsx` / `RunWorkspacePicker.tsx`；域根保留 `OrchestrationPage.tsx` / `OrchestrationToolbar.tsx` / `TemplateManagerModal.tsx` / `useTemplateSession.ts` / `module.ts` / `orchestration.module.css`。每个子目录 ≥3 文件、按职责命名（不用 `components/` / `hooks/` / `utils/` 类型目录） |

---

## 16 实施顺序

五批，前后依赖单向；每批可独立验证。

| 批次 | 范围 | 收口判据 |
|---|---|---|
| O0 模板管理出口与界面 | M1–M14、§4 P11–P12、§14 A10 / A11 / A12 / A13 / A14 / A15 / A16 / A17、§15 K1–K9、J19 | 纯搬移提交无行为差异；混合版本库下列表成功、删除可用、无导出入口；工具栏「管理」入口与弹窗可用且交互符合 M10–M11；首屏不再整页报错；新文件各担单一职责；目录仍为域根平铺且分组方案已登记（K9） |
| O1 契约与内核 | P1–P7、V1–V4、前端 `params` 字面量补 `null`（`draftOps.ts` 与编排用例夹具）、§14 A1 / A2 | 版本门单测通过，`contract:check` 零 diff，`typecheck` 通过 |
| O2 装配收紧 | C1–C8、S1–S7、§14 A3 / A4 / A5 | `tighten_tool_config` 单测全绿，无覆盖路径回归不变 |
| O3 模板侧 UI | U1–U5、U10–U11、§14 A8（模板半边） | 参数面板可编辑覆盖，模板 JSON 形状符合 P5 |
| O4 运行侧 | D1–D8、P8、U6–U9、§14 A6 / A7 / A8（运行半边） | 表单可绑定会话与工作区，来源会话落库带工作区 |

O0 必须先于 O1：O1 一改 `SCHEMA_VERSION`，存量 v1 行立刻变成不可加载，若列表容错尚未在位就是整页不可用（J18 / N18–N20）。O0 内部再分两步：先提交纯搬移（K3 / A15），再提交功能（K5 / A14）。O1 必须先于 O2（合成函数依赖 DTO）；O3 依赖 O1；O4 依赖 O1 与 O3 的模板形状（绑定区要读 turn 节点清单，不依赖覆盖字段，可与 O3 并行评审、串行合入）。