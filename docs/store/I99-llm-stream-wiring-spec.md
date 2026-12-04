# I99 — LLM 流事件接线规格

| 项 | 内容 |
|---|---|
| 状态 | 待实施 |
| 日期 | 2026-12-04 |
| 类型 | 能力规格（核心流类型切换与接线） |
| 关联 | 上游形状与闸门权威：I98-protocol-zone-split-spec；清单分工：`docs/store/tasklist-writing-spec.md`；命名：`docs/store/doc-naming-spec.md`；现状：`docs/ARCHITECTURE.md` §3 |
| 影响范围 | `assistant-providers`（端口类型、四个适配器、下行桥接）、`assistant-agent`（折叠层、工具累积、内核事件）、`src-tauri/src`（`adapters/event_sink.rs`、`cmd/compaction.rs`）、`assistant-storage`（`content_codec.rs`） |
| 一句话 | 把 `core::llm` 从「已备好但无人调用的形状」变成「唯一在用的流与消息真相源」：provider 出口改为 `StreamEvent`，agent 折叠层与适配层随之改写，线上契约与前端保持零变化。 |

> 自包含：本文档单独交给实施者即可完成开发与验收。类型定义、闸门判据、存量豁免一律只引用 I98 的编号，不复述其条款。
> 边界：**不改 wire DTO 字段、不改前端、不改 provider 的 HTTP / SSE 解析、不改重试与超时策略**（见 §1.2）。

---

## 0 判定

| # | 判定 | 结论 | 理由 |
|---|---|---|---|
| D1 | 启动依据 | 以 I98 §7.4 的 C1 / C2 / C3 为启动门；本次复核结论是 **C3 成立**，C1 结构性存在但未复现，C2 未出现 | 复核数据见 §2.2。C3 一旦成立即允许启动，不需要等待线上 bug；把「等出 bug」当作唯一入口会让已知的形状缺陷一直留着 |
| D2 | 切换粒度 | 端口类型**一次性**切换，不分批 | `ChatStream` 的 `Item` 一改，`agent` 的 `consume` 立刻编译失败。拆成两批必然留一个编译不通过的中间态，违反「每批独立可回退」 |
| D3 | 线上契约 | `core::llm` 类型**不进入** wire；`ChatDeltaPayloadDto` 字段一个不动 | I98 Z7 禁止 `core::llm` 序列化；wire 是前端契约，改它会把本议题变成前端联调。投影由适配层承担，契约产物零 diff 因此仍可验收 |
| D4 | 工具调用不上行 | 投影只承载正文 / 推理 / 结束原因 / 用量 / 重试 / 错误，不承载工具片段 | 现状即如此：`ChatDeltaPayloadDto` 本就没有工具字段，工具片段走 `AgentToolCall` 事件。切换不得顺手扩张线上载荷 |
| D5 | 折叠层归属 | `StreamAccumulator` 留在 `assistant-agent` | I98 O4 的判据是「折叠逻辑是否需要访问 provider 方言事实」。实测成立：`is_output_limit_reached` 需要识别四家 `finish_reason` 原生拼写，重试语义也只在内核侧存在 |
| D6 | 内核事件的 `Serialize` | `TurnEvent` 去掉 `Serialize`，轨迹比对改由测试侧的投影函数生成 | 该 derive 只服务 `kernel_emit` 的逐字节轨迹（源码注释已声明不承载 wire）。保留它就得给 `StreamEvent` 加 serde，与 D3 冲突 |
| D7 | `signature` 归属 | 下沉到 `ReasoningPart`；`Message.signature` 保留为消息级兜底，出站时部件级优先 | I98 O3 的待决项。签名在流上天然跟着推理部件走，消息级字段在「一条消息多个推理部件」时无法表达 |
| D8 | 顺序真相源 | 交错顺序由 `PartStart` / `PartEnd` 与 `index` 承载；工具累积按 `index` 分组 | 这是切换的主要收益（I98 N3-3）。若切换后仍靠「字段是否为空」推断部件边界，等于白切 |
| D9 | 切换范围分层 | 流出口（B1）、请求侧（B2）、磁盘侧（B3）分三批，各自独立可回退 | 三者风险不同：B1 改运行时热路径，B2 改出站投影，B3 改落盘编解码。合批会让回退粒度变成「全有或全无」 |
| D10 | `ChatDelta` 类型处置 | 切换后**保留** `ChatDelta` 定义，不删 | 它是存量 wire 载荷的构造源（`RetryNotification` / `TokenUsage` 仍被 DTO 桥接使用），也是测试替身的现成输入。删除属于清理，不是接线，见 §8 O2 |
| D11 | 每批的回退点 | 每批以「独立提交 + 门禁通过」为回退单位，批内不引入跨批共享的临时适配层 | 临时适配层一旦跨批存活，回退单批就会把它变成悬空引用 |
| D12 | 用量字段命名 | 线上字段名不变，仅在 `core::llm::Usage` 内部使用中性命名 | 改名会破坏前端契约；中性命名是内部收益，不需要外部代价 |
| D13 | 可证伪信号 | 每批必须有一个「切换前会失败、切换后通过」的用例，而不只是「测试仍绿」 | 只靠回归测试通过无法区分「接线生效」与「接线没接上但没报错」 |

---

## 1 范围与交付

### 1.1 交付功能

| 编号 | 功能 |
|---|---|
| F1 | provider 流出口类型切换为 `StreamEvent`（`assistant-providers` 端口） |
| F2 | 四个 provider 适配器的下行转换改为经 `core_bridge` 产出 `StreamEvent` |
| F3 | agent 折叠层改写为消费 `StreamEvent`，并保留现有 `StreamOutcome` / `PartialOutcome` 口径 |
| F4 | 工具调用累积改为按 `PartIndex` 分组，去掉「id 缺失即按 index 合成」的启发式 |
| F5 | 适配层从 `StreamEvent` 投影出既有线上载荷，`ChatDeltaPayloadDto` 字段不变 |
| F6 | 请求侧与磁盘侧改以 `core::llm::Message` 为唯一真相源，消除重复的块解析实现 |

### 1.2 不做

| 编号 | 不做 | 理由 |
|---|---|---|
| X1 | 不改 `ChatDeltaPayloadDto` / `RetryNotificationDto` / `TokenUsageDto` 的任何字段 | 见 D3 |
| X2 | 不改前端任何文件 | 见 D3、D4 |
| X3 | 不改 provider 的 SSE 解析与 `UnifiedResponse` 形状 | 下行桥接是新增的转换层，不是重写适配器；重写会把风险从「接线」扩大到「协议解析」 |
| X4 | 不改重试策略、超时预算、TTFT 口径、`seq` 递增规则 | 这些是内核行为契约，切换只换数据形状 |
| X5 | 不新增第三方依赖 | 沿用 I98 A8 的约束 |
| X6 | 不删 `ChatDelta` 类型、不改测试替身的对外签名 | 见 D10 |

---

## 2 现状盘点（实测）

### 2.1 改动面

| 事实 | 实测 | 位置 |
|---|---|---|
| 端口类型定义 | 1 处 | `assistant-providers/src/base.rs` 的 `ChatStream` |
| 端口实现（生产） | 4 家 provider + 1 个门面 trait 声明 | `openai/mod.rs`、`gemini/mod.rs`、`anthropic/mod.rs`、`base.rs` |
| 端口实现（测试） | 1 处 | `assistant-agent/src/kernel/ports/test_doubles.rs` |
| 端口调用点 | 2 处 | `assistant-agent/src/kernel/request.rs`、`src-tauri/src/cmd/compaction.rs` |
| 下行转换调用点 | 8 处 / 5 文件 | `openai/chat.rs` 2、`openai/responses_stream.rs` 1、`gemini/code_assist.rs` 1、`gemini/request.rs` 1、`anthropic/request.rs` 3 |
| `ChatDelta` 出现 | 143 次 / 26 文件（其中 agent 源码 19 次 / 6 文件） | 全仓 |
| `ChatMessage` 构造点 | 7 处 / 3 文件 | `prompt_builder.rs` 4、`loop_executor/budget.rs` 2、`loop_executor/persist.rs` 1 |
| 块解析重复实现 | 4 份 | `providers/types/message.rs` 的 `blocks_of`、`agent/request_projection.rs`、`agent/token_estimate.rs`、`agent/multimodal/blocks.rs` |
| 磁盘 content 编解码重复实现 | 2 份 | `assistant-storage/src/content_codec.rs`、`providers/types/message.rs` 的 `parse_content` |
| 线上载荷构造点 | 2 处 | `src-tauri/src/adapters/event_sink.rs` |
| `core_bridge` 生产引用 | 0 处 | 文件顶部 `#![allow(dead_code)]` 即此事实的标记 |

### 2.2 启动门复核

| 条件 | 结论 | 实测依据 |
|---|---|---|
| C1「文本 → 工具 → 文本」顺序丢失 | **未复现**，仅结构性存在 | 四家适配器都把单个 SSE chunk 拆成多条 `UnifiedResponse`（Gemini 按 `parts` 逐条、OpenAI 正文与工具分条），因此「同一条 `UnifiedResponse` 同时含正文与工具」在现有适配器里不会发生；I98 N3-3 描述的固定「先文本后工具」顺序没有触发面 |
| C2 新方言无法用现有字段组合表达 | **未出现** | 无新增 provider 方言的待办 |
| C3 `Option` 组合判断语义超过 3 个分支 | **成立** | `ChatDelta` 有 11 个可选字段加 1 个布尔；消费侧实际分支为：重试、正文、推理、工具身份/参数、快照标记、结束原因、用量独占、错误。其中工具分支还要判「三字段全空即非工具」的组合，正文与用量之间还要判「用量是否已被前一条消费」 |

---

## 3 目标形状与归属

### 3.1 流出口

`ChatStream` 的 `Item` 从 `ChatDelta` 换成 `core::llm::StreamEvent`。错误通道保持 provider 错误不变，`Failed` 变体只承载「模型侧失败载荷」，两者不重叠：传输层错误仍走 `Err`。

### 3.2 折叠层

`StreamAccumulator` 保留在 agent（D5），输入从 `&ChatDelta` 改为 `&StreamEvent`。映射口径：

| 现有字段 | 切换后来源 |
|---|---|
| `delta_text` | `PartDelta::Text` |
| `delta_reasoning` | `PartDelta::Reasoning` |
| `finish_reason` | `MessageEnd { finish }` |
| `usage` | `MessageEnd { usage }` |
| `delta_retry` | `Retry` 变体 |
| `attempt_usages` 的分段点 | `Retry` 变体（与现状同义） |

`UsageSnapshot` 与 `StreamOutcome` / `PartialOutcome` 的字段口径不变（X4）。

### 3.3 工具累积

`ToolCallAccumulator` 改为消费 `PartStart` / `PartDelta` / `PartEnd`：`index` 即分组键，`ArgumentsChunk` 追加、`ArgumentsSnapshot` 覆盖。`ToolCallStreamKey` 的「无索引」分支随切换消失，但为兼容存量测试替身保留到 B1 门禁通过后再决定（§8 O3）。

### 3.4 适配层投影

`src-tauri/src/adapters/event_sink.rs` 从 `StreamEvent` 生成 `ChatDeltaPayloadDto`：

| `StreamEvent` | 线上载荷 |
|---|---|
| `PartDelta::Text` | `delta_text` |
| `PartDelta::Reasoning` | `delta_reasoning` |
| `MessageEnd` | `finish_reason` + `usage` |
| `Retry` | `delta_retry` |
| `Failed` | `error` |
| `PartStart` / `PartEnd` / 工具片段 | 不投影（D4） |

`seq` 仍由内核递增（X4）；`TurnEvent::Delta` 的 `delta` 字段类型随 `ProviderDelta` 别名一起更换。

### 3.5 请求侧与磁盘侧

`core::llm::Message` 成为出站请求与落盘内容的共同真相源：

- 请求侧：`ChatMessage` 与 `Message` 之间只在装配/投影边界做一次转换，四份 `blocks_of` 收敛为一份。
- 磁盘侧：`from_stored_content` / `to_stored_content` 成为唯一编解码入口，`content_codec.rs` 与 `parse_content` 的重复逻辑收口。

---

## 4 切换步骤

每批一个独立提交，门禁通过后才进入下一批。

### 4.1 B1 流出口切换（F1–F5）

- 端口类型与四家适配器同步切换；下行桥接从 `core_bridge` 转正，移除 `dead_code` 豁免。
- agent 折叠层与工具累积同步改写；测试替身跟着改。
- 适配层投影改写。
- 可证伪信号：新增「同一轮内正文 → 工具调用 → 正文」的交错用例，断言折叠后正文按到达顺序拼接。**切换前该用例拿不到部件边界，必然无法通过**。
- 回退点：本批单独 revert，`ChatDelta` 仍是端口类型。

### 4.2 B2 请求侧收口（F6 前半）

- 四份 `blocks_of` 收敛；`ChatMessage` 构造点改经 `core_bridge`。
- 可证伪信号：出站请求的块序列与切换前逐字节一致（对比用例在切换前以旧路径生成基线）。
- 回退点：本批单独 revert，流出口不受影响。

### 4.3 B3 磁盘编解码收口（F6 后半）

- `content_codec.rs` 与 `parse_content` 的重复逻辑收口到 `core::llm::Message` 的编解码。
- 可证伪信号：存量库样本（纯文本、块 JSON、损坏 JSON、空串）解码结果与切换前一致；损坏 JSON 的降级行为不变。
- 回退点：本批单独 revert，不影响 B1 / B2。

---

## 5 契约与前端影响裁决

| 项 | 裁决 |
|---|---|
| `src/types/protocol.contract.ts` | 必须零 diff（I98 A2 的判据继续适用） |
| `npm run contract:check` | 必须通过 |
| 前端 | 零改动（X2） |
| 新增 DTO | 无（D3） |
| `core::llm` 的 serde | 仍然禁止（I98 Z7）；测试轨迹不例外，改在测试侧投影（D6） |

若实施中发现契约产物出现非零 diff，该批不得合入：非零 diff 意味着 wire 被间接改动，与 D3 冲突，必须先消除再继续。

---

## 6 风险

| 编号 | 风险 | 处置 |
|---|---|---|
| R1 | 端口切换导致编译面一次性铺开，难以定位失败点 | B1 内部按「端口类型 → 适配器 → 折叠层 → 投影」顺序改，每完成一段即 `cargo check` 一次；门禁只认最终结果，但定位靠分段编译 |
| R2 | `seq` / `iteration` 语义在投影改写中漂移 | 投影只换数据来源，不改递增逻辑（X4）；以现有 `kernel_emit` 轨迹用例为对照 |
| R3 | 工具调用累积从「启发式」改为「按 index」后，个别方言的 index 缺失 | `PartIndex` 由适配器分配；Gemini 已有 `part_index`、OpenAI 已有 `index`、Anthropic 需在桥接层按 content block 序号分配。缺索引的方言在桥接层补齐，不在折叠层兜底 |
| R4 | `TurnEvent` 去掉 `Serialize` 后测试轨迹失去逐字节能力 | 轨迹投影写成稳定文本（变体名 + 关键字段），`kernel_emit` 的「两遍运行逐字节相同」用例保留 |
| R5 | B2 收敛 `blocks_of` 时误改降级行为 | 收敛只允许「等价搬运」；差异必须写成用例固化，不得顺手改语义 |
| R6 | B3 触碰落盘格式导致历史会话读错 | 以存量样本对照为准；编解码失败路径的降级行为（整体降级为单 `Text`）不得改变 |
| R7 | 切换后 `ChatDelta` 残留引用变成死代码告警 | 见 D10 / §8 O2：先保留并显式登记，清理另立批次（已由 B5 关闭） |
| R8 | 投影把 `Failed` 与传输错误混为一谈 | `Failed` 只承载模型侧失败载荷，传输错误仍走 `Err`（§3.1）；投影时 `Failed` 映射 `error` 字段，`Err` 走内核终态 |

---

## 7 验收

| 编号 | 判据 | 验证命令 |
|---|---|---|
| A1 | providers 全部测试通过 | `cargo test -p assistant-providers`（cwd = `src-tauri`） |
| A2 | agent 全部测试通过（含改写后的折叠层用例） | `cargo test -p assistant-agent` |
| A3 | 主 app 编译通过 | `cargo check` |
| A4 | 契约产物零 diff | `npm run contract:gen` 后 `git --no-pager diff --stat src/types/protocol.contract.ts` 为空 |
| A5 | 契约同步校验通过 | `npm run contract:check` |
| A6 | 非契约区无 serde / TS 违规 | `cargo test -p assistant-protocol --test no_internal_deps` |
| A7 | 交错保序用例通过且切换前不可通过 | B1 新增用例在切换前失败、切换后通过 |
| A8 | 无新增第三方依赖 | `git --no-pager diff src-tauri/crates/assistant-providers/Cargo.toml src-tauri/crates/assistant-agent/Cargo.toml` 为空 |
| A9 | 前端零改动 | `git --no-pager status --porcelain src/` 只允许 `src/types/protocol.contract.ts` 出现且内容不变 |

---

## 8 待定与延后

| 编号 | 事项 | 状态 |
|---|---|---|
| O1 | `PartIndex` 在 Anthropic 侧的分配口径 | 由 B1 桥接层决定：按 content block 出现序号分配；若某方言无法给出稳定序号，记录在该批回写中 |
| O2 | `ChatDelta` / `ToolCallStreamKey` 的无索引分支的清理 | 已关闭（B5）。`ToolCallStreamKey` 与 `apply_chat_delta` / `apply_unified_response` 删除，分组键收敛为 `usize`；`ChatDelta` 仅作测试脚本输入，由测试侧 trait 摊平 |
| O3 | `StreamEvent` 是否需要「首包耗时」变体 | 不做。TTFT 由内核在收到首个数据面事件时记录，不需要事件携带时间戳 |
| O4 | `core::llm` 是否需要 `Serialize` 用于调试 | 不做（D3、D6）。调试用 `Debug` |