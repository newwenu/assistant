# I99 任务清单 — LLM 流事件接线

| 项 | 值 |
|---|---|
| 日期 | 2026-12-04 |
| 类型 | 执行台账 |
| 口径 | [I99-llm-stream-wiring-spec](./I99-llm-stream-wiring-spec.md)（冲突时以规格为准） |
| 用法 | 每批次结束勾选并把实测结果写回本清单；未勾选项不得视为已完成 |
| 门禁块 | 围栏标记 `gate-accept`，入口 `scripts/gate.mjs`，块写法以 `node scripts/gate.mjs --help` 的「参考」段落为准（`cargo` 默认在 `src-tauri` 执行） |

批次与编号一律沿用规格（`D` / `F` / `X` / `R` / `A` / `O`）。本清单只记录「改哪个文件、做什么动作、何时算完成」，不复述取值与判定理由。

---

## B1 流出口切换（§3.1–§3.4、§4.1、F1–F5）

依赖：无。合入：单独一批；批内按 B1-1 → B1-12 顺序，每完成一段即编译一次（`R1`）。

- [ ] B1-1 `src-tauri/crates/assistant-providers/src/base.rs`：端口类型定义切换（§3.1）
- [ ] B1-2 `src-tauri/crates/assistant-providers/src/openai/mod.rs`、`src/gemini/mod.rs`、`src/anthropic/mod.rs`：trait 实现的返回类型跟随（§3.1）
- [ ] B1-3 `src-tauri/crates/assistant-providers/src/openai/chat.rs`、`src/openai/responses_stream.rs`、`src/gemini/code_assist.rs`、`src/gemini/request.rs`、`src/anthropic/request.rs`：下行转换调用点改为经桥接（F2）
- [ ] B1-4 `src-tauri/crates/assistant-providers/src/core_bridge.rs`：下行转换实现转正，移除 `dead_code` 豁免（§3.1）
- [ ] B1-5 `src-tauri/crates/assistant-agent/src/kernel/ports/mod.rs`：`ProviderDelta` 别名与内核事件载荷类型切换，`TurnEvent` 去掉 `Serialize`（D6）
- [ ] B1-6 `src-tauri/crates/assistant-agent/src/kernel/turn/stream.rs`：`consume` 与折叠层改写，映射口径按 §3.2
- [ ] B1-7 `src-tauri/crates/assistant-agent/src/agent/tool_call.rs`：工具累积改为按部件序号分组（§3.3、R3）
- [ ] B1-8 `src-tauri/crates/assistant-agent/src/kernel/ports/test_doubles.rs`：测试替身产出切换后的流类型
- [ ] B1-9 `src-tauri/src/adapters/event_sink.rs`：投影改写，映射按 §3.4（D3、D4）
- [ ] B1-10 `src-tauri/src/cmd/compaction.rs`：端口调用点跟随
- [ ] B1-11 `src-tauri/crates/assistant-agent/tests/kernel_emit.rs`：轨迹投影改为测试侧实现（D6、R4）
- [ ] B1-12 `src-tauri/crates/assistant-agent/tests/`：新增交错保序用例（A7、§4.1）

完成判据：`A1`、`A2`、`A3`、`A4`、`A5`、`A6`、`A7`、`A8`、`A9` 通过；`A7` 用例在切换前不可通过（回写中记录切换前实测）。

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

---

## B2 请求侧收口（§3.5、§4.2、F6 前半）

依赖：B1（`core_bridge` 已转正且端口切换完成，否则请求侧转换没有可用的真相源）。合入：单独一批。

- [ ] B2-1 `src-tauri/crates/assistant-agent/src/request_projection.rs`：块解析实现收敛（§3.5、R5）
- [ ] B2-2 `src-tauri/crates/assistant-agent/src/token_estimate.rs`：块解析实现收敛（§3.5、R5）
- [ ] B2-3 `src-tauri/crates/assistant-agent/src/multimodal/blocks.rs`：块解析实现收敛（§3.5、R5）
- [ ] B2-4 `src-tauri/crates/assistant-agent/src/prompt_builder.rs`：消息构造点改经桥接（§3.5）
- [ ] B2-5 `src-tauri/crates/assistant-agent/src/agent/loop_executor/budget.rs`、`src/agent/loop_executor/persist.rs`：消息构造点改经桥接（§3.5）
- [ ] B2-6 `src-tauri/crates/assistant-agent/tests/`：新增出站块序列对照用例（§4.2、A7 口径）

完成判据：`A1`、`A2`、`A3`、`A8` 通过；对照用例在切换前以旧路径生成基线并在回写中留档。

```gate-accept
wave: B2
- name: agent 用例
  run: cargo test -p assistant-agent
- name: 全量编译
  run: cargo check
```

---

## B3 磁盘编解码收口（§3.5、§4.3、F6 后半）

依赖：B2（请求侧的块序列基线已固化，否则磁盘侧收敛没有可比对的参照）。合入：单独一批。

- [ ] B3-1 `src-tauri/crates/assistant-storage/src/content_codec.rs`：编解码收敛到消息模型入口（§3.5、R6）
- [ ] B3-2 `src-tauri/crates/assistant-providers/src/types/message.rs`：重复解码逻辑收敛（§3.5、R6）
- [ ] B3-3 `src-tauri/crates/assistant-storage/tests/` 或 `src-tauri/tests/`：新增存量样本对照用例（§4.3、R6）

完成判据：`A1`、`A2`、`A3` 通过；存量样本对照用例覆盖规格 §4.3 列出的四类输入并在回写中留档。

```gate-accept
wave: B3
- name: storage 用例
  run: cargo test -p assistant-storage
- name: providers 用例
  run: cargo test -p assistant-providers
- name: 全量编译
  run: cargo check
```