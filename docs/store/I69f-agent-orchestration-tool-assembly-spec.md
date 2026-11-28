# I69f — 编排节点工具装配规格

| 项 | 值 |
|---|---|
| 状态 | 定稿（可实施） |
| 日期 | 2026-11-28 |
| 阶段 | P18（编排轴 L2；见 [I38 §2](./I38-agent-roadmap.md) / §3） |
| 覆盖波次 | **P18-R0 收尾补项**（缺口 G12；见 [I69 §3.1](./I69-agent-orchestration-roadmap.md)） |
| 波次与交付顺序 | [I69](./I69-agent-orchestration-roadmap.md)（**唯一来源**：交付物、前置、退出条件、回退点；本规格不排波次） |
| 事实来源 | 本规格的依据是代码现状（2026-11-28）：`src-tauri/src/cmd/agent/mod.rs` 的 `send_agent_message`、`src-tauri/src/adapters/{tool_resolver,permission_policy}.rs`、`src-tauri/src/adapters/orchestration.rs` 的 `launch_turn` |
| 术语唯一出处 | `docs/analysis/ORCHESTRATION-CONCEPT-SEMANTIC-TRANSFER.md` §2.5（用户可见词）· §2.6（开发原语）；本文只引用，不复述定义 |
| 关联 | [I69a](./I69a-agent-orchestration-base-spec.md)（INV1 / INV2 / §7.4 禁止事项）· [I69b](./I69b-agent-orchestration-contract-spec.md)（wire 零变更）· I38d 工具配置口径（已归档）· I38e MCP 禁用层（已归档）· I38h 工作区解析（已归档）· I70 审批规则（已归档） |
| 影响范围 | `src-tauri/src/adapters/tool_assembly.rs`（新增，唯一装配入口）· `src-tauri/src/adapters/mod.rs`（导出）· `src-tauri/src/cmd/agent/mod.rs`（`send_agent_message` 改走入口、`agent_turn_spec` → `agent_turn_spec_with_tools`）· `src-tauri/src/adapters/orchestration.rs`（`launch_turn` 按会话装配） |
| 契约影响 | **零**：不新增 / 不修改 DTO、命令、事件；`SendChatMessageArgsDto.tool_config` 字段与语义保持不变 |
| 下游承接清单 | 无（本卷是叶子规格，不被其它卷引用；承接上游见 §10） |

> **本文管理**：装配语义（§6）、不变量（§3）、决议（§4）、结构与落点（§5）、验收 AT1–AT12（§7）、拒绝方案（§8）、未决问题（§9）、上游承接清单（§10）。
> **本文不管理**：波次、交付物、退出条件（[I69](./I69-agent-orchestration-roadmap.md)）；编排层语义与调度（[I69a](./I69a-agent-orchestration-base-spec.md)）；wire 契约（[I69b](./I69b-agent-orchestration-contract-spec.md)）；工具可用性过滤与审批策略的内部规则（`tool_resolver` / `permission_policy` 既有实现，本卷只规定「谁调用、按什么配置调用」）。

---

## 0 定位：装配在工具侧，编排只透传会话归属

一句话：**编排节点没有自己的工具配置；节点用「所属会话的有效工具配置」，装配入口唯一、位于工具侧，编排层只传 `conversation_id`。**

| 事实 | 本规格的处置 |
|---|---|
| 手动发送（`send_agent_message`）在命令层内联装配工具集与权限策略 | 提取为工具侧唯一入口，命令层改为调用入口 |
| 编排节点（`launch_turn`）把 `tool_config` 固定为 `None`、`tool_exec` 传 `None`，节点恒无工具 | 按节点所属会话解析有效配置，装配后注入 `TurnSpec` 与执行器 |
| 编排层不持有工具注册表、不做可用性判断（I69a INV2 / §7.4 #3） | 编排层只给会话归属（`conversation_id` 与节点既有 `mode_id`）；可用集与策略仍在宿主工具侧计算 |
| 前端已有「会话 ?? 模式 ?? 缺省」解析（`resolveEffectiveToolConfig`） | 后端补同一口径的实现，供无前端的编排节点使用；两侧不得漂移 |

**为什么不是「给编排层一个工具 host」**：工具注册表、白名单过滤、审批策略、MCP 禁用层与工作区解析都在宿主侧，编排 crate 一旦持有这些，就物理上成为第二条执行路径（I69a §7.4 #2 / #3、D17；§14 RD9 同源结论）。编排层需要的能力只有「这次 turn 属于哪个会话、用哪个模式」，其余一律由宿主补齐。

---

## 1 范围与边界

### 1.1 本文的职责

本文只定义「一次 turn 的工具集与权限策略按什么配置、经哪个入口装配、失败如何降级」，以及可验收判据（AT1–AT12）。

### 1.2 不做的语义

| # | 不交付 | 原因 |
|---|---|---|
| 1 | 模板节点的工具配置字段（`enabledTools` / `maxToolTier` 等） | 模板 schema v1 不为工具相关字段预留（[I69 §1.3](./I69-agent-orchestration-roadmap.md) 末行：工具调用节点与运行时注入节点一律不进任何波次，schema 不为这些预留字段）；节点级覆盖需收紧规则与版本升级，见 §9 OQ1 |
| 2 | 编排层持有 `ToolRegistry` / 自建 `ToolPipeline` / 自行判断工具可用性 | I69a INV2、§7.4 #2 / #3 |
| 3 | 第二个装配点（例如在 `start_turn` 内再解析一次 `tool_config`） | §3 TA1；两处解析必然漂移 |
| 4 | 给 chat 链路挂工具 | §3 TA4；chat 链路既有行为是零工具 |
| 5 | 节点级审批提权（模板携带 `approvalRules` 放宽审批） | 与 I69a D7「保持调用级审批」冲突；即使未来做节点级选择，也只能收紧 |
| 6 | 装配结果缓存 | §3 TA8；配置可随时改，缓存会让「改配置下一轮生效」失效 |

### 1.3 与既有约束的关系

| 约束 | 本规格的落实 |
|---|---|
| I69a INV1（唯一发射者） | 装配只产出 `TurnSpec` 的工具字段与执行器，`start_turn` 仍是唯一发射点 |
| I69a INV2（唯一工具路径） | 装配入口在 `src-tauri/src/adapters/`，`assistant-orchestrator` crate 不出现任何工具类型 |
| I69a §7.4 #3（编排层不读工具清单） | `LaunchTurnSpec` 不新增字段；节点只带 `conversation_id` |
| I69b 零 wire | 不新增 DTO / 命令 / 事件；`tool_config` 仍是「前端已解析的有效配置」 |

---

## 2 术语

| 词 | 含义 | 唯一出处 |
|---|---|---|
| **有效工具配置** | 一次 turn 实际生效的 `ConversationToolConfigDto` | §6.1；前端同名函数 `resolveEffectiveToolConfig` |
| **装配** | 由有效配置派生「工具集 `Vec<ToolSpec>`」与「权限策略执行器」 | §6.2 / §6.3 |
| **装配入口** | 唯一完成装配的函数 `assemble_turn_tools` | §5 |
| **调用方** | 发起 turn 的三条路径：`send_chat_message` / `send_agent_message` / 编排 `launch_turn` | §6.4 |

---

## 3 不变量

| # | 不变量 | 落点 | 检查方式 |
|---|---|---|---|
| **TA1** | **唯一装配入口**：工具集与策略执行器只能由 `assemble_turn_tools` 产出；命令层与编排宿主都调它 | §5、§6.4 | grep：`resolve_available_tools` 与 `policy_for_tool_config` 的调用点只在装配模块（AT12） |
| **TA2** | **配置来源唯一**：有效配置 = 会话持久值 ?? 模式初始值 ?? 契约缺省；且只有 `agent` 链路下发配置，`chat` 链路恒为缺省 | §6.1 | 单测：优先级、链路判定、缺省兜底（AT7 / AT9） |
| **TA3** | **编排零工具感知**：编排 crate 不出现工具配置、工具名、注册表或执行器类型；节点只带 `conversation_id` | §5 | `cargo tree -p assistant-orchestrator` 无 `assistant-tools`（AT4） |
| **TA4** | **chat 零回归**：`send_chat_message` 不装配、不挂工具，`TurnSpec::chat()` 的 `tools` 保持未设 | §6.4 | 既有 chat 测试全绿 + 断言（AT3） |
| **TA5** | **失败只收紧**：任何解析或读取失败都落到「更严」的档位（缺省 / 空工具集 / 发起失败），不得落到「更宽」 | §6.5 | 单测：脏 JSON、DB 读失败 → 缺省（AT8） |
| **TA6** | **工具集与策略同源**：`specs` 与 `exec` 必须由同一份有效配置派生，禁止一处用会话配置、另一处用模式配置 | §6.2 / §6.3 | 代码审查 + 单测（AT10） |
| **TA7** | **零 wire**：不新增 / 不修改 DTO、命令、事件；`tool_config` 字段保留且语义不变 | §1.3 | `npm run contract:check` 零 diff（AT6） |
| **TA8** | **逐轮现算**：装配不缓存；同一会话改配置后下一轮立即生效 | §6.1 | 单测：两次装配取到不同配置 |

---

## 4 决议

| # | 取舍 | 决议 | 理由（不做会怎样） | 不可逆程度 |
|---|---|---|---|---|
| **TT1** | 装配入口的位置 | 放宿主工具侧 `src-tauri/src/adapters/tool_assembly.rs`，不进 `assistant-orchestrator` | 放进编排 crate 就等于把注册表、审批与工作区解析带进去（I69a INV2），且 crate 依赖图门禁失效 | 低：入口可整体迁移 |
| **TT2** | 编排节点怎么拿到配置 | `selection = None`，按 `conversation_id` 解析；前端手动发送传 `Some(已解析配置)` | 编排节点没有前端，只能由后端解析；若要求前端下发，则「无前端 run 仍完整推进」（I69a A 类判据）不成立 | 低：入参形态可扩展 |
| **TT3** | `start_turn` 是否消费 `tool_config` | **不消费**（解构为 `tool_config: _`）；装配在入口完成 | 在 `start_turn` 内再解析会形成第二个装配点（TA1），且 chat 路径会意外获得工具 | 低：字段仍在 wire 上 |
| **TT4** | 节点级工具覆盖 | **不做**；模板 v1 无字段 | 节点级覆盖要定义收紧规则（层级取 min、名单交集 / 并集）并改 schema 版本；现在做等于为零个模板维护规则（§9 OQ1） | 中：未来做要升 schema 版本 |
| **TT5** | 装配失败的分类 | 不新增 `LaunchError` 变体；能力槽缺失映射为 `invalid_input` 并记日志 | 新增变体会改编排 crate 公共 API 与失败矩阵；补项阶段以最小面为准 | 低：可后加 |
| **TT6** | 会话链路判定 | 模式 `kind != "agent"`（含模式行缺失）时按缺省装配（空工具集），不借用模式工具配置 | 与前端 `resolveConversationRoute`「chat 恒为 null」同口径；否则同一会话的手动发送与编排节点行为不一致 | 低 |
| **TT7** | 是否引入工具 host | **否** | 工具 host 是工具侧职责；编排层持有即第二执行路径（I69a RD9 / D17） | 高：一旦引入难撤销 |
| **TT8** | 过滤与策略实现 | 复用既有 `resolve_available_tools` / `policy_for_tool_config` / `mcp_disabled_layer`，不复制 | 复制会造出第二套白名单与审批口径，与 I38d / I38e 的单一实现冲突 | 低 |

---

## 5 结构与落点

```
src-tauri/src/
  adapters/
    tool_assembly.rs      // 新增：assemble_turn_tools / effective_tool_config / merge_effective_tool_config
    tool_resolver.rs      // 既有：resolve_available_tools（不改）
    permission_policy.rs  // 既有：policy_for_tool_config / mcp_disabled_layer（不改）
  cmd/agent/mod.rs        // send_agent_message 改走装配入口；agent_turn_spec_with_tools 负责写 spec.tools
  adapters/orchestration.rs // launch_turn 调装配入口（selection = None），注入 spec 与 exec
```

**依赖方向**：

```
cmd/agent ───────────────┐
                         ├──→ adapters/tool_assembly ──→ tool_resolver / permission_policy / boot（tools、tool_exec）
adapters/orchestration ──┘

assistant-orchestrator ──→ （不依赖上述任何一项）
```

**公开签名**：

```rust
pub struct AssembledTurnTools {
    pub config: ConversationToolConfigDto,
    pub specs: Vec<assistant_providers::types::ToolSpec>,
    pub exec: std::sync::Arc<dyn assistant_agent::agent::round_executor::ToolExecutionPort>,
}

pub async fn assemble_turn_tools(
    app: &tauri::AppHandle,
    conversation_id: &str,
    selection: Option<&ConversationToolConfigDto>,
    mode_id: Option<&str>,
) -> Result<AssembledTurnTools, crate::protocol::CommandErrorDto>;

pub fn effective_tool_config(
    app: &tauri::AppHandle,
    conversation_id: &str,
    mode_id: Option<&str>,
) -> ConversationToolConfigDto;

pub fn resolve_effective_tool_config(
    mode_kind: Option<&str>,
    conversation_json: Option<&str>,
    mode_json: Option<&str>,
) -> ConversationToolConfigDto;
pub fn merge_effective_tool_config(
    conversation_json: Option<&str>,
    mode_json: Option<&str>,
) -> ConversationToolConfigDto;
```

**纪律**：`resolve_effective_tool_config` 是「链路判定 + 优先级」的唯一实现；`merge_effective_tool_config` 只做优先级（便于单测）；`effective_tool_config` 只做取数，不做判断。

---

## 6 装配语义

### 6.1 有效配置解析

**模式来源**：`modeId` 由「编排节点给出的覆盖值 ?? 会话行 `mode_id`」确定，与 `start_turn` 执行期取同一模式；否则工具口径与实际会话漂移。

| 步 | 条件 | 结果 |
|---|---|---|
| 1 | 会话不存在 / 无可用 `mode_id`（会话行与节点覆盖都没有） | 契约缺省（`maxToolTier = sandbox`、`approvalLevel = none`、名单为空） |
| 2 | 模式行缺失 | 契约缺省 |
| 3 | 模式 `kind != "agent"` | 契约缺省（chat 链路不下发配置） |
| 4 | 会话 `tool_config_json` 可解析 | 整体采用会话配置（不做字段级合并） |
| 5 | 会话 `tool_config_json` 为 `NULL` 或解析失败 | 整体采用模式 `tool_config_json`（可解析时） |
| 6 | 会话与模式都不可用 | 契约缺省 |

**「整体采用、不做字段级合并」的理由**：与前端 `resolveEffectiveToolConfig` 逐字段一致；字段级合并会让「会话只改层级」意外继承模式的名单，产生两侧都算不出的一致口径。

**逐轮现算**：每次装配都重新读库，不缓存（TA8）。

### 6.2 工具集解析

| 项 | 规则 |
|---|---|
| 输入 | `config.enabled_tools` / `config.disabled_tools` / `config.max_tool_tier` |
| 实现 | `resolve_available_tools(registry, enabled, disabled, max_tier)`（既有实现，不改） |
| 缺省 | 空白名单 = 空工具集（deny-by-default）；不自动全量注入 |
| 与 `list_available_tools` 的区别 | 面板接口不过滤层级上限（要显示「已选但超限」），装配必须过滤；两者口径不同，不得合并 |

### 6.3 策略派生

| 步 | 规则 |
|---|---|
| 1 | 取宿主基底执行器（`boot::tool_exec`），缺失即失败（§6.5） |
| 2 | `policy_for_tool_config(config, workspace_root(conversation_id))`；工作区与执行期同源（`tool_setup::resolve_workspace`） |
| 3 | 叠加 MCP 禁用层：`mcp_disabled_layer(disabled_servers)`，已禁用 server 的迟到调用按 `Deny` 兜底 |
| 4 | `base.with_policy(policy)` 得到本轮执行器；不写回全局单例，改配置下一轮生效 |

**同源纪律**：`specs` 与 `exec` 必须来自同一 `config`（TA6）；装配入口内一次解析、两处派生。

### 6.4 调用方三态

| 调用方 | 是否装配 | `selection` | `spec.tools` | 执行器入参 | 配置来源 |
|---|---|---|---|---|---|
| `send_chat_message` | 否 | — | 未设（`TurnSpec::chat()`） | `None` | 不涉及（chat 恒无工具） |
| `send_agent_message` | 是 | `Some(前端已解析配置)`；`args.tool_config` 为 `None` 时用契约缺省 | `Some(specs)` | `Some(exec)` | 前端 `resolveEffectiveToolConfig` |
| 编排 `launch_turn` | 是 | `None` | `Some(specs)`（可能为空） | `Some(exec)` | 后端按 §6.1 解析（模式取「节点 `mode_id` ?? 会话行」） |

**三态的理由**：前端手动发送已经解析过配置（含「会话 ?? 模式」），后端再解析一次会多一次读库与一次口径；编排节点没有前端，只能后端解析。两种来源共用同一个入口，保证派生逻辑只有一份。

### 6.5 失败与降级

| 情形 | 处置 | 是否阻断 turn |
|---|---|---|
| DB 锁失败 / 会话读失败 / 模式读失败 | 记 `warn`，按契约缺省（空工具集） | 否 |
| 配置 JSON 非法 | 记 `warn`，按未配置继续向下兜底，最终落缺省 | 否 |
| 会话或模式不存在 | 契约缺省 | 否（适配层已在更早处拒绝会话不存在） |
| 工具注册表槽未就绪 | 返回 `CommandErrorDto::InternalError`，编排侧映射为 `invalid_input` 并记日志 | 是（节点 `failed`，run 不挂死） |
| 基底执行器槽未就绪 | 同上 | 是 |

**为什么不「静默降级为无工具」**：执行器缺失时若仍发起 turn，模型可能调用工具而执行路径为空，产生「看起来能跑、实际不执行」的假成功。失败更诚实（TA5）。

---

## 7 验收（AT1–AT12）

| # | 判据 | 检查方式 |
|---|---|---|
| **AT1** | 会话有效配置的 `enabledTools` 非空时，编排节点发起的 turn 带非空 `spec.tools` | 宿主集成测试（真 DB + 假 host） |
| **AT2** | 同一会话的 `send_agent_message` 与编排 `launch_turn` 得到同一 `specs` 集合与同一策略口径 | 单测：同配置两次装配结果相等 |
| **AT3** | `send_chat_message` 的 `TurnSpec` 仍不设 `tools`、执行器仍为 `None`；既有 chat 测试全绿 | 既有测试 + 断言 |
| **AT4** | `cargo tree -p assistant-orchestrator` 不含 `assistant-tools` / `assistant-agent` / `tauri` | 命令 |
| **AT5** | 无 run 时既有 chat / agent 单轮链路行为不变（I69 DoD6） | 全量后端测试 |
| **AT6** | 零契约 diff：生成物内容未变且均已入 git 索引 | `npm run contract:check` |
| **AT7** | 有效配置优先级：会话覆盖模式、会话为 `NULL` 时取模式、两者皆无取缺省 | 单测（§6.1） |
| **AT8** | 会话 JSON 非法时落到模式或缺省，且装配不失败、不放宽（名单不为空） | 单测（§6.5 / TA5） |
| **AT9** | `chat` 类模式的会话被编排节点使用时按缺省装配（空工具集），不借用模式工具配置 | 单测（§6.1 步 3 / TT6） |
| **AT10** | 改 `maxToolTier` 后，工具集与策略的层级上限同轮生效（同源、不缓存） | 单测（TA6 / TA8） |
| **AT11** | 工具注册表槽未就绪时发起失败、节点 `failed`、run 不挂死 | 单测（§6.5 / TT5） |
| **AT12** | 全仓 `resolve_available_tools` 与 `policy_for_tool_config` 的调用点只在装配模块 | grep + 代码审查（TA1） |

> AT3 / AT5 / AT6 同时是 I69 R0 既有退出条件的重跑项（[I69 §4.1](./I69-agent-orchestration-roadmap.md)），不新增判据。

---

## 8 已拒绝方案

| # | 方案 | 拒绝理由 |
|---|---|---|
| RT1 | 给编排层一个工具 host（注册表 + 执行器） | 编排层持有即第二执行路径（I69a INV2 / §7.4 #2 #3 / D17；§14 RD9 同源结论）；工具 host 属工具侧职责 |
| RT2 | 编排层自建 `ToolPipeline` | 同上；且审批、MCP 禁用、工作区解析都会分叉 |
| RT3 | 模板节点带工具配置字段 | 模板 v1 不预留（[I69 §1.3](./I69-agent-orchestration-roadmap.md) 末行）；节点级覆盖需要收紧规则与版本升级（OQ1） |
| RT4 | 在 `start_turn` 内再解析 `tool_config` | 第二个装配点，必然与入口漂移（TA1 / TT3） |
| RT5 | 编排节点沿用「chat 命令 + 无工具」 | 节点恒无工具，与同会话手动发送不一致（G12 本体） |
| RT6 | 装配结果按会话缓存 | 改配置不能下一轮生效（TA8）；缓存失效点难以收口 |
| RT7 | 装配失败静默降级为无工具 | 假成功：模型可能调用工具而执行路径为空（§6.5 / TA5） |

---

## 9 未决问题

| # | 问题 | 当前处置 | 何时裁定 |
|---|---|---|---|
| OQ1 | 节点级工具选择（模板携带 `enabledTools` 子集） | 不支持；模板 v1 无字段。若未来引入，只允许收紧：`maxTier` 取 min、`enabled` 取交集、`disabled` 取并集，且模板不得携带 `approvalRules` | 模板 schema 升 v2 时（与 [I69a](./I69a-agent-orchestration-base-spec.md) OQ / D22 同批裁定） |
| OQ2 | 装配失败的细分类（如 `tool_unavailable`） | 沿用既有 `LaunchError` 三类，能力槽缺失映射 `invalid_input` | 需要按失败原因分开展示时（R4 契约波次之外） |
| OQ3 | 编排节点使用非 `agent` 模式会话时的语义 | 按缺省装配（空工具集），与前端 chat 链路同口径 | 编辑器允许节点指定模式时（W3） |

---

## 10 上游承接清单（附录）

| 承接来源 | 必须承接的 ID | 本文落点 |
|---|---|---|
| [I69a](./I69a-agent-orchestration-base-spec.md) | `INV1` / `INV2` / §7.4 #2 / #3 | §0、§3 TA3、§5 依赖方向、§8 RT1 / RT2 |
| [I69a](./I69a-agent-orchestration-base-spec.md) | `D7`（审批保持调用级）/ `D17`（工具调用不成节点） | §1.2 #5、§8 RT1、§9 OQ1 |
| [I69b](./I69b-agent-orchestration-contract-spec.md) | wire 零变更 | §1.3、§3 TA7、AT6 |
| [I69](./I69-agent-orchestration-roadmap.md) | R0 收尾补项（G12）、DoD6 零回归 | §3 TA4、§7 AT3 / AT5 |

> 本卷不被其它规格引用；上游新增或修改冻结项时，同批次更新本表与正文对应落点。