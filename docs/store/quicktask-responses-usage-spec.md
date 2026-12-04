# Responses 用量缺失可观测

> 性质：轻量任务（quicktask）。单议题：让 Responses 端点的 usage 解析从「单字段缺失即整条丢弃且无日志」变为「单字段缺失可容错、未上报与解析失败分别告警」；不改 `UnifiedTokenUsage` / `TokenUsage` 主字段类型，不动 wire 契约与构建链，无新增依赖；源码落点 2 个文件（`crates/assistant-providers/src/openai`）。
> 状态：已执行（B1–B2 已落地；`cargo test -p assistant-providers --features internal-tests` / `cargo clippy -p assistant-providers --features internal-tests --all-targets` / `cargo fmt --check` 全绿）。
> 依据：[doc-naming-spec](./doc-naming-spec.md) §7、[tasklist-writing-spec](./tasklist-writing-spec.md)。
> 关联：I9 provider 多 API 规格（已归档）、I29 token 用量规格（已归档）。

---

## 0 现状事实

> 以下为改动前快照（行号以改动前文件为准）。

| 编号 | 事实 | 位置 |
|---|---|---|
| N1 | `ResponsesUsage` 的 `input_tokens` / `output_tokens` / `total_tokens` 与 `input_tokens_details.cached_tokens` 均为必填 `u32`，上游少任一字段整条反序列化失败 | `src-tauri/crates/assistant-providers/src/openai/responses_types.rs` L44-57 |
| N2 | `From<ResponsesUsage> for UnifiedTokenUsage` 直接搬运三个主字段与缓存字段，无缺失分支 | 同上 L59-75 |
| N3 | `response.completed` / `response.incomplete` 两处提取 usage 均用 `serde_json::from_value::<ResponsesDone>(..).ok()`，失败静默 | `src-tauri/crates/assistant-providers/src/openai/responses_stream.rs` L633-638、L690-695 |
| N4 | `UnifiedTokenUsage` 与 `TokenUsage` 的三个主字段是非可选 `u32`；`UsageSnapshot::apply` 仅在值 > 0 时置 `Some` | `src-tauri/crates/assistant-providers/src/types/unified.rs` L35-45、`src-tauri/crates/assistant-providers/src/types/chat_delta.rs` L118-130、`src-tauri/crates/assistant-agent/src/kernel/turn/stream.rs` L47-69 |
| N5 | 全空快照被 `flush_attempt` 丢弃：不落库、turn 汇总按 0 打印 | `src-tauri/crates/assistant-agent/src/kernel/turn/stream.rs` L22-34、L153-158 |
| N6 | Chat Completions 侧 `ChatUsage` 三个主字段已是 `Option`，可容忍缺字段；Responses 侧与之一致性缺失 | `src-tauri/crates/assistant-providers/src/openai/types.rs` L80-97 |
| N7 | dev 日志（2026-12-03 23:35–23:40）两轮 turn、6 次模型调用全为 `prompt=0 completion=0`，全程无 usage 相关告警 | `temp-backup/assistant-dev.log` |
| N8 | 只带 usage 的 `UnifiedResponse` 会产出携带 usage 的 delta，可排除「用量被 delta 合并逻辑丢弃」 | `src-tauri/crates/assistant-providers/src/types/chat_delta.rs` L195-220 |

## 1 判定

| 编号 | 判定 |
|---|---|
| J1 | 用量缺失必须可观测：区分「上游未上报」与「解析失败」，两者各至少一条 warn |
| J2 | 单个主字段缺失不得导致整条 usage 丢失；缺失字段按 0 搬运，是否落库由 `UsageSnapshot` 既有语义决定 |
| J3 | 不改 `UnifiedTokenUsage` / `TokenUsage` 主字段类型，不改 wire 契约 |
| J4 | 不新增依赖、不动构建链、不改既有日志级别策略以外的行为 |

## 2 决策

| 编号 | 决策 | 依据 |
|---|---|---|
| D1 | `ResponsesUsage` 三个主字段与 `input_tokens_details.cached_tokens` 改可选并加默认反序列化 | N1、J2 |
| D2 | `From` 实现按「缺失即 0」搬运主字段；缓存字段缺失映射为 `None` | N1、N2、J2 |
| D3 | 新增 usage 解析入口与主字段缺失清单，供调用方区分三种结果 | N3、J1 |
| D4 | `completed` / `incomplete` 两处共用同一入口，告警带事件名 | N3 |
| D5 | 单元测试覆盖部分字段缺失、details 空对象、无 usage、usage 形状非法 | J1、J2 |

## 3 影响面

| 区域 | 文件 |
|---|---|
| 类型与解析 | `src-tauri/crates/assistant-providers/src/openai/responses_types.rs` |
| 流式调用点 | `src-tauri/crates/assistant-providers/src/openai/responses_stream.rs` |

## 4 清单

### B1 类型与解析入口（N1–N3；D1–D3）

- [x] B1-1 `responses_types.rs`：`ResponsesUsage` 与 `ResponsesInputTokensDetails` 字段改可选并加默认反序列化。验收：`cargo test -p assistant-providers --features internal-tests`（cwd = `src-tauri`）通过
- [x] B1-2 `responses_types.rs`：`From` 实现按 D2 映射。验收：既有 usage 映射用例仍通过
- [x] B1-3 `responses_types.rs`：新增 usage 解析入口与主字段缺失清单。验收：新增用例覆盖 D5 的四类输入

### B2 调用点与门禁（N3；D4）

- [x] B2-1 `responses_stream.rs`：两处 usage 提取改走新入口，分别告警「未上报」「解析失败」「主字段缺失」。验收：该文件内不再出现 `from_value::<ResponsesDone>` 后接 `.ok()`
- [x] B2-2 门禁：`cargo test -p assistant-providers --features internal-tests`、`cargo clippy -p assistant-providers --features internal-tests --all-targets`、`cargo fmt --check`（cwd = `src-tauri`）全绿