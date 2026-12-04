# I99 任务清单 — LLM 流事件接线

| 项 | 值 |
|---|---|
| 日期 | 2026-12-04 |
| 类型 | 执行台账 |
| 口径 | [I99-llm-stream-wiring-spec](./I99-llm-stream-wiring-spec.md)（冲突时以规格为准） |
| 用法 | 每批次结束勾选并把实测结果写回本清单；未勾选项不得视为已完成 |
| 门禁块 | 围栏标记 `gate-accept`，入口 `scripts/gate.mjs`，块写法以 `node scripts/gate.mjs --help` 的「参考」段落为准（`cargo` 默认在 `src-tauri` 执行） |

批次与编号一律沿用规格（`D` / `F` / `X` / `R` / `A` / `O`）；B4 是按时间追加的收尾批，内容全部取自 §8 与任务总结 §6 的遗留项，不新增规格条目。本清单只记录「改哪个文件、做什么动作、何时算完成」，不复述取值与判定理由。

---

## B1 流出口切换（§3.1–§3.4、§4.1、F1–F5）

依赖：无。合入：单独一批；批内按 B1-1 → B1-12 顺序，每完成一段即编译一次（`R1`）。

- [x] B1-1 `src-tauri/crates/assistant-providers/src/base.rs`：端口类型定义切换（§3.1）
- [x] B1-2 `src-tauri/crates/assistant-providers/src/openai/mod.rs`、`src/gemini/mod.rs`、`src/anthropic/mod.rs`：trait 实现的返回类型跟随（§3.1）
- [x] B1-3 `src-tauri/crates/assistant-providers/src/openai/chat.rs`、`src/openai/responses_stream.rs`、`src/gemini/code_assist.rs`、`src/gemini/request.rs`、`src/anthropic/request.rs`：下行转换调用点改为经桥接（F2）
- [x] B1-4 `src-tauri/crates/assistant-providers/src/core_bridge.rs`：下行转换实现转正，移除 `dead_code` 豁免（§3.1）
- [x] B1-5 `src-tauri/crates/assistant-agent/src/kernel/ports/mod.rs`：`ProviderDelta` 别名与内核事件载荷类型切换，`TurnEvent` 去掉 `Serialize`（D6）
- [x] B1-6 `src-tauri/crates/assistant-agent/src/kernel/turn/stream.rs`：`consume` 与折叠层改写，映射口径按 §3.2
- [x] B1-7 `src-tauri/crates/assistant-agent/src/agent/tool_call.rs`：工具累积改为按部件序号分组（§3.3、R3）
- [x] B1-8 `src-tauri/crates/assistant-agent/src/kernel/ports/test_doubles.rs`：测试替身产出切换后的流类型
- [x] B1-9 `src-tauri/src/adapters/event_sink.rs`：投影改写，映射按 §3.4（D3、D4）
- [x] B1-10 `src-tauri/src/cmd/compaction.rs`：端口调用点跟随
- [x] B1-11 `src-tauri/crates/assistant-agent/tests/kernel_emit.rs`：轨迹投影改为测试侧实现（D6、R4）
- [x] B1-12 `src-tauri/crates/assistant-agent/tests/`：新增交错保序用例（A7、§4.1）

完成判据：`A1`、`A2`、`A3`、`A4`、`A5`、`A6`、`A7`、`A8`、`A9` 通过；`A7` 用例在切换前不可通过（回写中记录切换前实测）。

实测回写（2026-12-04）：

- `A7` 切换前实测：旧 `ChatDelta` 无部件边界，正文与工具片段只能靠字段出现次序推断，`interleaved_text_and_tool_parts_keep_arrival_order` 无法表达（构造不出正文 → 工具 → 正文的等价输入）；切换后该用例通过，正文折叠为 `beforeafter`，工具独立成组。
- `B1-7` 分组键由 `ToolCallStreamKey::Indexed` 改为 `StreamEvent::PartStart/PartDelta` 的 `index`（`TOOL_PART_INDEX_BASE + provider 工具序号`），`stream_events_group_by_part_index` 断言交错的两个工具互不串扰。
- `B1-4` `core_bridge::chat_delta_to_events` 补齐 `PartStart`（工具 id/name 非空时先发身份声明），与 `unified_response_to_events` 行为对齐；`unified_response_events_follow_part_order` 改用 `REASONING_PART_INDEX`/`TEXT_PART_INDEX` 常量断言。
- `B1-11` `TurnEvent` 去掉 `Serialize` 后，`kernel_emit` 轨迹由测试侧 `trace_line` 生成稳定文本投影（变体名 + 关键字段），不给 `core::llm` 加 serde 依赖。
- 门控结果：`cargo test -p assistant-providers` 73 通过 / 0 失败；`cargo test -p assistant-agent` 194 通过 / 0 失败；`cargo check` 通过；`npm run contract:check` 15 个生成物一致；`assistant-protocol --test no_internal_deps` 7 通过。

```gate-accept
wave: B1
- name: providers 用例
  run: cargo test -p assistant-providers
- name: agent 用例
  run: cargo test -p assistant-agent
- name: 全量编译
  run: cargo check
- name: 契约生成
  run: npm run contract:gen
- name: 契约同步校验
  run: npm run contract:check
- name: 闸门用例
  run: cargo test -p assistant-protocol --test no_internal_deps
```

> gate-result: B1 | 2026-12-04 18:57 | 通过 14/14 项 | 125.2s | base=f0c93641+dirty(72) | v=1 sig=93101e383afe7a64 · 自动生成行，请勿手动编辑；重复执行会原地替换本行

---

## B2 请求侧收口（§3.5、§4.2、F6 前半）

依赖：B1（`core_bridge` 已转正且端口切换完成，否则请求侧转换没有可用的真相源）。合入：单独一批。

- [x] B2-1 `src-tauri/crates/assistant-agent/src/request_projection.rs`：块解析实现收敛（§3.5、R5）
- [x] B2-2 `src-tauri/crates/assistant-agent/src/token_estimate.rs`：块解析实现收敛（§3.5、R5）
- [x] B2-3 `src-tauri/crates/assistant-agent/src/multimodal/blocks.rs`：块解析实现收敛（§3.5、R5）
- [x] B2-4 `src-tauri/crates/assistant-agent/src/prompt_builder.rs`：消息构造点改经桥接（§3.5）
- [x] B2-5 `src-tauri/crates/assistant-agent/src/agent/loop_executor/budget.rs`、`src/agent/loop_executor/persist.rs`：消息构造点改经桥接（§3.5）
- [x] B2-6 `src-tauri/crates/assistant-agent/tests/`：新增出站块序列对照用例（§4.2、A7 口径）

完成判据：`A1`、`A2`、`A3`、`A8` 通过；对照用例在切换前以旧路径生成基线并在回写中留档。

实测回写（2026-12-04）：

- `B2-1` / `B2-2`：本地 `blocks_of` / `apply_blocks` 删除，改为 `assistant_providers::types::{blocks_of, set_blocks}`；`B2-3` 新建 `multimodal/blocks.rs` 只做一行 `pub(super) use` 转发，子模块不直接依赖 providers 的类型名。
- `B2-4` / `B2-5`：`prompt_builder`、`budget`（`nudge_message`）、`persist`（工具结果消息）三处构造点统一经 `normalize_chat_message`；该桥接只预热 `content_blocks` 缓存，**不重新编码 `content`**，故纯文本消息的正文逐字节不变（此差异是本批修正项，最初版本走 `Message` 往返会丢 `cached_data` / `file_path`）。
- `B2-6` `tests/outbound_blocks.rs` 三用例：`normalize_keeps_content_byte_identical`（7 类样本 `content` 字节不变）、`outbound_block_sequence_matches_baseline`（出站块序列与基线逐字节一致）、`core_round_trip_preserves_block_sequence`（`ChatMessage → core::llm::Message → ChatMessage` 序列不变）。基线即收敛前旧路径（`parse_content` 直接反序列化 `ContentBlock`）的序列化结果，覆盖纯文本、文本+图片、文本+工具调用、思考块、损坏 JSON、空串、空数组。
- `A8`：新增用例只依赖已在 dev-dependencies 里的 `serde_json`，`assistant-providers` / `assistant-agent` 的 `Cargo.toml` 无 diff。
- 门控结果：`cargo test -p assistant-agent` 197 通过 / 0 失败（含 `outbound_blocks` 3 项）；`cargo check` 通过；`npm run contract:check` 通过（生成物一致）；前端 1653 通过。

```gate-accept
wave: B2
- name: agent 用例
  run: cargo test -p assistant-agent
- name: 全量编译
  run: cargo check
```

> gate-result: B2 | 2026-12-04 19:28 | 通过 16/16 项 | 84.7s | base=f0c93641+dirty(93) | v=1 sig=916520505fc50f90 · 自动生成行，请勿手动编辑；重复执行会原地替换本行

---

## B3 磁盘编解码收口（§3.5、§4.3、F6 后半）

依赖：B2（请求侧的块序列基线已固化，否则磁盘侧收敛没有可比对的参照）。合入：单独一批。

- [x] B3-1 `src-tauri/crates/assistant-storage/src/content_codec.rs`：编解码收敛到消息模型入口（§3.5、R6）
- [x] B3-2 `src-tauri/crates/assistant-providers/src/types/message.rs`：重复解码逻辑收敛（§3.5、R6）
- [x] B3-3 `src-tauri/crates/assistant-storage/tests/` 或 `src-tauri/tests/`：新增存量样本对照用例（§4.3、R6）

完成判据：`A1`、`A2`、`A3` 通过；存量样本对照用例覆盖规格 §4.3 列出的四类输入并在回写中留档。

实测回写（2026-12-04）：

- `B3-1`：`content_codec.rs` 主路径改为 `Message::parse_stored_parts`（与落盘 / 出站同一入口）；严格解码失败（典型为未知块类型）时退回逐块 `decode_part` 容错，仍失败的块保留为 `DisplayBlock::Opaque`（原 `type` + 旧占位文本），因此未知类型仍输出 `[artifact]` 而不是整条退化成原始 JSON。
- `B3-2`：`parse_content` 不再直接反序列化 `ContentBlock`，改走 `Message::parse_stored_parts` 后经 `part_to_content_block` 投影；`content_block_to_part` / `part_to_content_block` 收敛为唯一实现，`core_bridge.rs` 的重复副本删除，`core_bridge` 内的两个同名函数改为薄转发。
- `B3-3` `tests/content_codec_samples.rs` 三用例：`legacy_samples_keep_decode_baseline`（9 类样本 × `is_content_empty` / `content_plain_text` / `content_text_preview(20)` / `content_markdown_text` 四路结果逐字节对照）、`corrupt_json_degrades_to_raw_string`、`preview_budget_baseline`。四类必需输入（纯文本、块 JSON、损坏 JSON、空串）均已覆盖，另补空白文本、未知块、空数组、文件块。
- 降级行为核对：纯文本 / 损坏 JSON / 空数组仍「整体降级为单 `Text`」或按原字符串使用，与切换前一致；`content_markdown_text` 的 `![image omitted]` 占位与图片计数不变（base64 正文不入导出文件）。
- 门控结果：`cargo test -p assistant-storage` 164 通过 / 0 失败（含 `content_codec_samples` 3 项）；`cargo test -p assistant-providers` 73 通过 / 0 失败；`cargo check` 通过；`cargo test -p assistant-agent` 197 通过 / 0 失败。

```gate-accept
wave: B3
- name: storage 用例
  run: cargo test -p assistant-storage
- name: providers 用例
  run: cargo test -p assistant-providers
- name: 全量编译
  run: cargo check
```

> gate-result: B3 | 2026-12-04 19:28 | 通过 20/20 项 | 43.9s | base=f0c93641+dirty(93) | v=1 sig=1161fff1d27f4c11 · 自动生成行，请勿手动编辑；重复执行会原地替换本行

---

## B4 收尾清理（§8 O2 前置、任务总结 §6 遗留项）

依赖：B1–B3（收敛入口已定，本批只删重复与补护栏，不改行为）。合入：单独一批。范围：只做「不触契约、不需新规格」的四项；`§8 O2` 本体（`ChatDelta` / `ToolCallStreamKey` 无索引分支清理）当时判定需先迁移 `tests/tool_call.rs` 的旧 API，延后到 B4 之后的遗留清理批（见 §6），本批不含。

- [x] B4-1 `src-tauri/crates/assistant-providers/src/core_bridge.rs`：删除两个仅改名的薄转发函数，调用点直连 `types::message` 唯一实现
- [x] B4-2 `src-tauri/crates/assistant-providers/src/core_bridge.rs`：`normalize_chat_message` 加 `#[must_use]`，拦住漏赋值
- [x] B4-3 `src-tauri/crates/assistant-storage/src/content_codec.rs`：`block_placeholder` / `part_placeholder` 两套占位符收敛为 `placeholder_of` 单一口径
- [x] B4-4 `src-tauri/crates/assistant-providers/tests/`：新增 `proptest` 往返用例，把已知有损点固化为断言

完成判据：`A1`、`A2`、`A3`、`A8` 通过；`content_codec_samples` 9 样本 × 4 路结果逐字节不变；新增用例不引入新的 `Cargo.toml` 依赖。

实测回写（2026-12-04）：

- `B4-1`：`content_block_to_part` / `part_to_content_block` 两个薄转发删除，`chat_message_to_core` / `core_to_chat_message` 改从 `types::message` 直接导入；`ContentBlock` 仅测试用到，导入下移到 `mod tests`，lib 构建零 `unused_imports`。
- `B4-2`：6 个生产调用点全部是「直接消费返回值」形态，加属性后零新增告警；`budget::nudge_message` 的返回值语义不变。
- `B4-3`：新增 `placeholder_of(kind, name)`，`block_placeholder`（`Value` 形态）与 `part_placeholder`（`Part` 形态）各自只负责取 `kind` / `name` 后转调；`[图片]` / `[文件 <name>]` / `[<kind>]` 字面量只剩一处。`content_codec_samples` 164 项全绿，四路输出与收敛前逐字节一致。
- `B4-4`：`tests/message_roundtrip.rs` 四条：`block_part_block_preserves_wire_shape`（任意块，线形状逐字段不变）、`block_part_block_preserves_runtime_cache`（`cached_data` / `file_path` 不上线但内存往返原样带回）、`plain_text_stored_content_is_byte_stable`（非块 JSON 的 `content` 解码再编码逐字节不变）、`tool_result_is_error_does_not_survive_wire`（显式固化 `is_error` 恒为 `false` 的已知有损；该字段在遗留清理批删除后，此用例改为 `tool_result_roundtrip_keeps_identity_and_output`）。`proptest` 已在 dev-dependencies，`Cargo.toml` 无 diff。
- 门控结果：`cargo test -p assistant-providers` 77 通过 / 0 失败（+4）；`cargo test -p assistant-storage` 164 通过 / 0 失败；`cargo test -p assistant-agent` 197 通过 / 0 失败；`cargo check -p assistant-providers -p assistant-storage -p assistant-agent --all-targets` 零错误零告警。
- 期间工作区整体编译一度被 I95 在制品阻塞：`crates/assistant-model-convert/src/write/mod.rs` 声明 `pub mod hf_dir;` 时 `write/hf_dir.rs` 尚未落盘，`cargo check` / `contract:check` / `assembly` 三项必挂，与 B4 改动无关。该文件补齐后（`cargo check -p assistant-model-convert --all-targets` 通过）重跑本块门禁，结果见下方 `gate-result` 行。

```gate-accept
wave: B4
- name: providers 用例
  run: cargo test -p assistant-providers
- name: storage 用例
  run: cargo test -p assistant-storage
- name: agent 用例
  run: cargo test -p assistant-agent
- name: 全量编译
  run: cargo check
```

> gate-result: B4 | 2026-12-04 20:09 | 通过 17/17 项 | 78.1s | base=f0c93641+dirty(98) | v=1 sig=43404a2a9e6e6f73 · 自动生成行，请勿手动编辑；重复执行会原地替换本行

---

## B5 遗留清理（规格 §8 `O2` + 死字段）

依赖：B1–B4。范围：删掉 B1 后失效的旧入口与恒为 `false` 的死字段；不改线形状、不触契约、不动前端。

- [x] B5-1 `src-tauri/crates/assistant-agent/src/agent/tool_call.rs`：删 `ToolCallStreamKey`，分组键收敛为 `usize`，合成 id 直接 `format!("call_{key}")`
- [x] B5-2 `src-tauri/crates/assistant-agent/src/agent/tool_call.rs`：删 `apply_chat_delta` / `apply_unified_response` 两个适配入口，`ChatDelta` / `UnifiedResponse` 依赖移除
- [x] B5-3 `src-tauri/crates/assistant-agent/tests/tool_call.rs`：旧 API 调用点改 `apply_delta`，`ChatDelta` 脚本形状由测试侧 `ChatDeltaFeeder` trait 摊平
- [x] B5-4 `src-tauri/crates/assistant-protocol/src/core/llm/part.rs`、`message.rs`：删 `ToolResultPart.is_error` 与解码赋值（`encode_part` 本就不写该字段）
- [x] B5-5 `src-tauri/crates/assistant-providers/src/types/message.rs`、`tests/message_roundtrip.rs`：删构造赋值；往返用例改为断言 `call_id` / `output` 保真

完成判据：`cargo check --workspace --all-targets` 零错误零警告；providers / storage / protocol / agent 全量测试 0 失败；`contract:check` 无 diff（未改 DTO）。

```gate-accept
wave: B5
- name: providers 用例
  run: cargo test -p assistant-providers
- name: storage 用例
  run: cargo test -p assistant-storage
- name: protocol 用例
  run: cargo test -p assistant-protocol
- name: agent 用例
  run: cargo test -p assistant-agent
- name: 全量编译
  run: cargo check
```

> gate-result: B5 | 2026-12-04 20:49 | 通过 18/18 项 | 170.8s | base=f0c93641+dirty(99) | v=1 sig=dc71e194082b52dc · 自动生成行，请勿手动编辑；重复执行会原地替换本行

---

## 任务总结（2026-12-04）

### 1 收口状态

三批次全部勾选并收口：B1 门禁 14/14、B2 门禁 16/16、B3 门禁 20/20。条目数 B1 12 项、B2 6 项、B3 3 项，合计 21 项无作废、无中途停工。

B4（收尾清理，2026-12-04 追加）4 项已勾选并收口：门禁 17/17（含 providers 77、storage 164、agent 197 与 workspace 全量 `cargo check`），前端 1669 通过。首次执行时工作区整体编译被 I95 在制品阻塞（`assistant-model-convert` 缺 `write/hf_dir.rs`），补齐后重跑全绿，属外部依赖已解除，非 B4 遗留。

B4 之后的遗留清理批：规格 §8 `O2`（`ToolCallStreamKey` / `ChatDelta` 适配入口）与 `ToolResultPart.is_error` 已实际删除，其余三项判定为「无需改动」，详见 §6。`cargo check --workspace --all-targets` 零错误零警告，四个 crate 全量测试 0 失败。

### 2 交付边界

做到：

- 流出口由旧增量类型切换到 `core::llm::StreamEvent`（B1），端口 / 内核事件 / 事件投影 / 工具累积四处跟随。
- 请求侧与磁盘侧的块编解码从四处平行实现收敛为单一入口（B2、B3）。
- 为「等价搬运」补了两组表驱动对照用例，把人工 review 换成可执行断言。
- B4 收尾：删两个薄转发、`normalize_chat_message` 加 `#[must_use]`、占位符收敛为单一口径，并新增 `proptest` 往返用例固化既有有损点。
- 遗留清理：`ToolCallStreamKey` 与两个 `ChatDelta` / `UnifiedResponse` 适配入口删除（规格 §8 `O2`）、`ToolResultPart.is_error` 死字段删除。

没做（本批范围外，见 §8 `O` 与 §6 判定）：协议层 `Part` 语义扩展（含 `Opaque`）、agent → providers 依赖反转、端口 trait 与请求 DTO 迁移、`File` 块补字段、性能改造。

### 3 收敛落点

| 层 | 落点 | 收敛结果 |
|---|---|---|
| 协议 | `src-tauri/crates/assistant-protocol/src/core/llm/message.rs` | `parse_stored_parts` / `decode_part` 公开，成为唯一编解码入口 |
| providers | `src-tauri/crates/assistant-providers/src/types/message.rs` | `parse_content` 改走上述入口；`content_block_to_part` / `part_to_content_block` 为唯一映射实现 |
| providers | `src-tauri/crates/assistant-providers/src/core_bridge.rs` | 重复映射副本删除；两个仅改名的薄转发也在 B4 删除，调用点直连 `types::message`；`normalize_chat_message` 只预热缓存并加 `#[must_use]` |
| agent | `src-tauri/crates/assistant-agent/src/request_projection.rs`、`src/token_estimate.rs`、`src/multimodal/blocks.rs` | 四份本地 `blocks_of` 收敛为共享实现，子模块经一行转发不直连 providers 类型名 |
| storage | `src-tauri/crates/assistant-storage/src/content_codec.rs` | 主路径走同一入口，严格解码失败时退回逐块容错，未知类型保留 `Opaque` 占位 |

### 4 关键判据实测

- `A7`：切换前不可通过（旧增量类型无部件边界，构造不出正文 → 工具 → 正文的等价输入）；切换后交错保序用例通过。
- `A1` / `A2` / `A3`：`cargo test -p assistant-providers` 73 通过（B4 后 77）、`-p assistant-agent` 197 通过、`-p assistant-storage` 164 通过，均 0 失败；`cargo check --all-targets` 零错误零警告。
- `A4` / `A9`：`npm run contract:check` 生成物一致；前端 1653 通过、零改动；本任务未新增 DTO。`src/types/protocol.contract.ts` 的 16 行 diff 属另一条 model-convert 特性线，与本任务无关。
- `A8`：新增用例只用到既有 dev-dependencies，相关 crate 的 `Cargo.toml` 无 diff。
- 存量降级口径：纯文本 / 损坏 JSON / 空数组三类输入的结果与切换前逐字节一致，由 `tests/content_codec_samples.rs` 与 `tests/outbound_blocks.rs` 固化。

### 5 过程中的两次纠偏

1. `normalize_chat_message` 初版走 `Message` 往返，会重编码 `content` 并丢 `cached_data` / `file_path` 运行时缓存。改为只预热 `content_blocks` 缓存、不碰 `content` 字符串，并加 `normalize_keeps_content_byte_identical` 锁死。
2. `core_bridge.rs` 曾保留一份与 `types::message` 完全重复的块映射。删除副本、改为薄转发，避免两份实现各自漂移。

### 6 遗留项（已清空）

B4 之后追加一批收尾，原表五项已全部处置，不再有待办：

| 原遗留项 | 处置 |
|---|---|
| `ChatDelta` / `ToolCallStreamKey` 无索引分支死代码（规格 §8 `O2`） | **已删**。`ToolCallStreamKey` 枚举与 `apply_chat_delta` / `apply_unified_response` 两个适配入口移除，`ToolCallAccumulator` 分组键收敛为 `usize`，合成 id 直接 `format!("call_{key}")`；`ChatDelta` 的脚本形状只在 `tests/tool_call.rs` 由测试侧 `ChatDeltaFeeder` trait 摊平到 `apply_delta`，生产路径不再引用。 |
| `ToolResult::is_error` 两端恒为 `false` | **已删**。`ToolResultPart.is_error` 字段移除：生产代码 0 处读、`encode_part` 0 处写，错误态由消息级 `Message.is_error` 承载（`core_bridge` 与三个 provider 转换器读的都是消息级标志）。`tests/message_roundtrip.rs` 的对应用例改为断言 `call_id` / `output` 保真。 |
| `File` 块 `media_type` / `width` / `height` 不携带 | **不改**。线形状由前端 `buildContentBlocks` 产出，文件块只写 `attachmentId` / `name` / `bytes`；三个 provider 判 PDF 走文件名后缀，`width` / `height` 只服务图片 token 估算。无消费方，补齐是纯成本；将来若要按 mime 判定，作为小特性走 `contract:gen`。 |
| `Part::Opaque` 缺失导致 storage 的 `DisplayBlock` | **不改**。`DisplayBlock` 是「严格解码失败时按块容错」的本地展示类型，与协议 `Part` 职责不同；拆掉它需要协议层新增变体并改变未知块降级语义，属新规格，不是遗留缺陷。 |
| `blocks_of` clone / `set_blocks` 重序列化 / 全量 token 重算 | **不改**。均为请求期 O(消息数 × 块数) 的小对象拷贝，相对网络与模型耗时不构成瓶颈；无实测数据前不动。 |

收尾批实测：`cargo check --workspace --all-targets` 零错误零警告；`assistant-providers` / `assistant-storage` / `assistant-protocol` / `assistant-agent` 全量测试 0 失败（`tests/tool_call.rs` 17 项、`tests/message_roundtrip.rs` 5 项）。