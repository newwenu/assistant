# I98 任务清单 — 协议 crate 分区隔离与中性格式

| 项 | 值 |
|---|---|
| 日期 | 2026-12-04 |
| 类型 | 执行台账 |
| 口径 | [I98-protocol-zone-split-spec](./I98-protocol-zone-split-spec.md)（冲突时以规格为准） |
| 用法 | 每批次结束勾选并把实测结果写回本清单；未勾选项不得视为已完成 |
| 门禁块 | 围栏标记 `gate-accept`，入口 `scripts/gate.mjs`，块写法以 `node scripts/gate.mjs --help` 的「参考」段落为准（`cargo` 默认在 `src-tauri` 执行） |

批次、判据、闸门、格式条目一律沿用规格编号（`X` / `N` / `Z` / `V` / `ZG` / `M` / `P` / `S` / `U` / `D` / `W` / `R` / `A`）。本清单只记录「改哪个文件、做什么动作、何时算完成」，不复述取值与判定理由。

阶段映射：B1 = `P0`（纯搬移），B2 = `P1`（装闸），B3 = `P2`（骨架与桥接）。`P3` 不在本清单内（规格 §7.4）。

---

## B1 纯搬移（§3.1、§7.1）

依赖：无。合入：单独一批。

- [ ] B1-1 `src-tauri/crates/assistant-protocol/src/lib.rs`：改为 §3.1 的根模块结构，`Millis` 留在根（§3.1）
- [ ] B1-2 `src-tauri/crates/assistant-protocol/src/wire/mod.rs`：新建，承接原 `lib.rs` 的全部模块声明与 `pub use`（§3.1、V3）
- [ ] B1-3 `src-tauri/crates/assistant-protocol/src/`：23 个单文件模块整体搬入 `src/wire/`，文件内容不改（§3.1）
  - 落点：`agent.rs`、`agent_mode.rs`、`branch.rs`、`build_info.rs`、`clock.rs`、`config.rs`、`error.rs`、`ext_conf.rs`、`mascot.rs`、`mcp.rs`、`orb.rs`、`orchestration.rs`、`os_tool.rs`、`provider.rs`、`resource.rs`、`screenshot.rs`、`serial_debug.rs`、`shortcut.rs`、`startup.rs`、`storage.rs`、`theme.rs`、`window.rs`、`workspace.rs`
- [ ] B1-4 `src-tauri/crates/assistant-protocol/src/chat/`：目录整体搬入 `src/wire/chat/`，与 `agent.rs` 在 `wire/` 下保持同级（§7.1、R2）
- [ ] B1-5 `src-tauri/crates/assistant-protocol/src/core/mod.rs` 与 `src/core/llm/mod.rs`：新建空骨架（§3.1、V4）
- [ ] B1-6 `src/types/protocol.contract.ts`：执行生成后确认无差异（§7.1、R1）
- [ ] B1-7 9 个消费者 crate 与主 app：源码零改动，确认编译（§7.1、A4）

完成判据：`A1`、`A2`、`A3`、`A4` 通过；9 个消费者源码 `git diff` 为空。

```gate-accept
wave: B1
- name: 协议 crate 用例
  run: cargo test -p assistant-protocol
- name: 契约生成
  run: npm run contract:gen
- name: 契约同步校验
  run: npm run contract:check
- name: 全量编译
  run: cargo check
```

> gate-result: B1 | 待执行 | 本行由 `npm run rust:gate` 执行后原地替换（通过与否都写）

---

## B2 装闸（§4.1–§4.7）

依赖：B1（`wire/` / `core/` 目录必须先就位，否则扫描根为空集会静默通过）。合入：单独一批。

- [ ] B2-1 `src-tauri/crates/assistant-protocol/tests/no_internal_deps.rs`：实现 ZG1 归属闸（§4.2）
- [ ] B2-2 `src-tauri/crates/assistant-protocol/tests/no_internal_deps.rs`：实现 ZG3 方向闸（§4.4）
- [ ] B2-3 `src-tauri/crates/assistant-protocol/tests/no_internal_deps.rs`：实现 ZG4 外溢闸（§4.5）
- [ ] B2-4 `src-tauri/crates/assistant-protocol/tests/no_internal_deps.rs`：内联非 `Dto` 后缀豁免常量（§4.6）
- [ ] B2-5 `src-tauri/crates/assistant-protocol/tests/no_internal_deps.rs`：补闸门表驱动用例（§4.7）
- [ ] B2-6 `src-tauri/crates/assistant-protocol/tests/protocol_bindings.rs`：扫描根收窄为 `src/wire`，并新增「非契约区零 TS」断言（排除式扫描，§4.3）
- [ ] B2-7 `src-tauri/crates/assistant-protocol/tests/no_internal_deps.rs`：对空目录补非空自检，防扫描口径漂移后静默通过（§4.7）
- [ ] B2-8 `src-tauri/tests/protocol_dto_roundtrip.rs`：补 `ConversationToolConfigDto` 的 round-trip 锁定用例（§6.1 D1）

完成判据：`A5`、`A6` 通过；`A2` 仍为空差异；§4.7 的 6 个「应判违规」用例全部判红。

```gate-accept
wave: B2
- name: 闸门用例
  run: cargo test -p assistant-protocol --test no_internal_deps
- name: 契约绑定用例
  run: cargo test -p assistant-protocol --test protocol_bindings
- name: 契约同步校验
  run: npm run contract:check
```

> gate-result: B2 | 待执行 | 本行由 `npm run rust:gate` 执行后原地替换（通过与否都写）

---

## B3 骨架与桥接（§5.1–§5.5、§7.3）

依赖：B2（`core/` 内新增文件须通过 ZG1 / ZG3 / ZG4）。合入：单独一批；批内按 B3-1 → B3-6 顺序，桥接在骨架之后。

- [ ] B3-1 `src-tauri/crates/assistant-protocol/src/core/mod.rs`：声明 `llm` 子模块（§3.1、V4）
- [ ] B3-2 `src-tauri/crates/assistant-protocol/src/core/llm/message.rs`：按 M1–M4 定义消息与角色（§5.1）
- [ ] B3-3 `src-tauri/crates/assistant-protocol/src/core/llm/part.rs`：按 P1–P6 定义部件模型（§5.2）
- [ ] B3-4 `src-tauri/crates/assistant-protocol/src/core/llm/stream.rs`：按 S1–S5 定义流事件（§5.3）
- [ ] B3-5 `src-tauri/crates/assistant-protocol/src/core/llm/usage.rs`：按 U1–U3 定义用量与失败载荷（§5.4）
- [ ] B3-6 `src-tauri/crates/assistant-providers/src/core_bridge.rs`：新建，按 §5.5 映射矩阵实现双向桥接（§5.5）
- [ ] B3-7 `src-tauri/crates/assistant-providers/src/lib.rs`：声明 `core_bridge` 模块（§5.5）
- [ ] B3-8 `src-tauri/crates/assistant-providers/src/core_bridge.rs`：补往返单测，覆盖存量纯文本与各部件消息（§5.5、R5）

完成判据：`A7` 通过；`A1`、`A5` 仍通过；现有链路调用点零改动（§7.3）。

```gate-accept
wave: B3
- name: providers 用例
  run: cargo test -p assistant-providers
- name: agent 用例
  run: cargo test -p assistant-agent
- name: 闸门用例
  run: cargo test -p assistant-protocol --test no_internal_deps
```

> gate-result: B3 | 待执行 | 本行由 `npm run rust:gate` 执行后原地替换（通过与否都写）