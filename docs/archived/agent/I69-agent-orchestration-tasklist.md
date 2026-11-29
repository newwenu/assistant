# I69 — 编排层任务清单

| 项 | 值 |
|---|---|
| 状态 | 任务清单（**唯一任务级进度**；进度只在本文件勾选，DU 结果与阶段结论不在此登记） |
| 日期 | 2026-11-25 |
| 设计 | [I69-agent-orchestration-roadmap.md](I69-agent-orchestration-roadmap.md)（波次、前置、退出条件、回退点唯一来源；本文只列改动点与验收入口，不复述规则） |
| 判据 | 每波退出条件见 I69 §4；验收编号 A1–A24、A26、A28–A32 见 [I69a §13](I69a-agent-orchestration-base-spec.md)，A25 / A27 见 [I69b §4](I69b-agent-orchestration-contract-spec.md)；DU 切分与覆盖见 I69 §1.4.1 |
| 范围 | 后端：`src-tauri/crates/assistant-orchestrator/`（新增）、`src-tauri/crates/assistant-storage/src/orchestration.rs`、`src-tauri/src/cmd/agent/mod.rs`、`src-tauri/src/cmd/orchestration/`、`src-tauri/src/adapters/orchestration/`（目录，R4 起由单文件拆出）、`src-tauri/crates/assistant-protocol/src/orchestration.rs`；前端：`src/features/orchestration/`（接缝）；生成物 `src/types/protocol.contract.ts`（DTO）与 `src/types/commands.contract.ts`（命令名） |
| 边界 | 不新增执行语义（执行节点只有 `turn`，`hitl` 只等待、`group` 只分组）；不建第二个 turn 发射点；R0–R3 零契约 diff、R4 一次出齐；界面段 W3 / W4（DU7）与卡片形态不属本文，任务级进度见 [I69c tasklist](I69c-agent-orchestration-canvas-tasklist.md) / [I69d tasklist](I69d-agent-orchestration-card-tasklist.md) |

批次：R0 骨架与归属键 → R1 模板 schema v1 与保存期校验 → R2 持久化与崩溃收口 → R3 并行、取消树与条件路由 → R4 HITL、预算归因与对外契约 → R5 前端接缝与断线补齐。逐波严格串行（I69 §5），每波对应 DU1–DU6（I69 §1.4.1）。

> 勾选表示**代码已改且对应验收已跑**。每波交付后按 I69 §1.4.5 写功能实现总结（本文该波末尾的总结项），并在 I69 §1.4.6 台账登记「已交付 / 覆盖 DoD / 未覆盖 DoD / 总结位置」；本文不写 DU 结论与 DoD 覆盖判定，也不写阶段结论。

> 验收写法：波内放一个 gate-accept 代码块（`- name:` 起条目，字段 `run` / `cwd` / `manual: true` / `note`；cargo 默认在 `src-tauri` 执行），`node scripts/gate.mjs <本文> <波次>` 直接读块执行，写错带行号报错。旧写法 `> 验收：...` 已不再支持，命中会报错并提示改写。`manual: true` 只用于没有命令能验的条目（视觉 / 交互 / 文案），能写成 `run` 的一律写 `run`；执行前脚本还会校验命令，自指涉（验收项里再调 gate）与会改仓库状态的命令直接拒绝执行。

---

## 开工检查（I69 §4.1）

- [x] 建立 P18 tasklist 并登记 R0–R5（2026-11-25）
- [x] 记录契约基线（2026-11-28）：I83 P1b 已合入（`src/types/commands.contract.ts` 已入 git 索引，`git ls-files --error-unmatch` 通过），前置解除；`npm run contract:check` 通过（5 个生成物与源码一致），检查前后 `git status` 均干净 → 作为 R0–R3 零 diff 起点
- [x] 改动面交叠确认（2026-11-28 复核）：在途改动为 I83 P1b 命令真源单源化（`src-tauri/build.rs` / `src-tauri/src/ipc.rs` / `src-tauri/tests/{assembly_contract.rs, support/mod.rs}` 改动、新增 `src-tauri/tests/command_contract.rs` 与 `src-tauri/tests/support/command_source.rs`、删除 `assistant-vault/tests/command_registry.rs` 与 `src/test-utils/rustCommands.ts`、新增生成物 `src/types/commands.contract.ts`），与 R0 的 `src-tauri/src/cmd/agent/mod.rs` 不交叠（该文件最近改动仍为 2026-11-20，I61 存储管理器）；`docs/store/` 未提交改动为 I82 / I83 文档，同样不交叠

---

## R0 — 骨架与归属键（I69 §4.1 / DU1）

crate 与依赖：

- [x] `src-tauri/crates/assistant-orchestrator/`（新增 crate）+ `src-tauri/Cargo.toml` 的 `[workspace].members` 注册；依赖只允许通用库（serde / serde_json / thiserror / tracing / async-trait / tokio），不依赖 `assistant-agent` / `assistant-tools` / `tauri`（I69a §5.2）
- [x] `lib.rs`：对外 API `Orchestrator` / `RunHost` / `RunLedger` / `OrchestratorError`（I69a §5.1）
- [x] `model.rs`：最小模板结构（节点 / 边；完整 schema 与校验留 R1）；类型名不含 turn 模板相关词，不引用 `src/stores/agent/observation/template.ts` 与内核侧 turn 模板常量（I69a §5.1 命名纪律）
- [x] `port.rs`：`RunHost` / `TurnTap` / `LaunchTurnSpec` / `StartedTurn` / `LaunchError`；`LaunchTurnSpec` 只带纯数据（字符串与 tap），不带任何 `assistant-protocol` DTO（I69a §7.1）
- [x] `port.rs`：`TurnStatusTap` 四值在编排 crate 内独立定义，不依赖内核 `TurnStatus`（I69a §7.2）
- [x] `schedule.rs`：就绪集合最小实现，只推进单节点串行（并行、条件边、冲突域、并行上限留 R3）
- [x] `run.rs`：run / node_run 状态机骨架，只含串行所需迁移；非法迁移在测试中即 panic
- [x] `ledger.rs`：`RunLedger` trait + `MemoryLedger`（内存台账）
- [x] `event.rs`：`RunEvent` 与广播端口骨架，与宿主接线分离；R0 不接 wire、不接宿主事件（I69a §5.1）

宿主侧（I69a §5.4，最小面）：

- [x] `src-tauri/src/cmd/agent/mod.rs`：`start_turn` 改为回传 `StartedTurn`（`turn_id` / `assistant_message_id` / `turn_index`）；既有调用方忽略返回值，零行为变化
- [x] 同上：`TauriEventSink` 外包 `TappedSink`（转发 + 通知 tap）；**不改** `EventSink` trait，tap 失败只记日志、不 panic 传播
- [x] 同上：`cancel_conversation` 复用 `TurnTasks::cancel`，不新增取消路径
- [x] 宿主 `RunHost` 实现：`launch_turn` 内部调 `start_turn`（禁止 `block_on`）/ `cancel_conversation` / `is_conversation_busy` / `workspace_root`
- [x] 宿主 `now_ms`：以进程启动 `Instant` 为基准的单调毫秒；**禁止**复用 `src-tauri/src/adapters/system_time_source.rs` 的系统时间实现（I69a §7.1 时钟约束）
- [x] 收尾补项 G12：新增 `src-tauri/src/adapters/tool_assembly.rs`（唯一装配入口 `assemble_turn_tools`）；有效配置 = 会话持久值 ?? 模式初始值 ?? 契约缺省，且仅 `agent` 链路下发；`send_agent_message` 与 `launch_turn` 共用，编排层只传会话归属与节点既有 `mode_id`（I69f §5 / §6）

测试与门禁：

- [x] 集成测试（假 `RunHost` + 真内存台账）：两个 `turn` 节点串行 run 跑完，节点与 run 状态正确，`assistant_message_id` 指向真实消息行（A1）
- [x] 单测：宿主返回 `SessionBusy` 时节点 `failed(busy)`、run 不挂死（A4）
- [x] 单测：tap 内 panic 时 turn 仍正常终态（A5）
- [x] 门禁：`cargo tree -p assistant-orchestrator` 不含 `tauri` / `assistant-agent` / `assistant-tools`（A3）；全仓仍只有命令层一处 turn 发射点、编排层不构造 `TurnSpec`（A2）
- [x] 单测（收尾补项）：有效配置优先级（会话覆盖模式 / 会话空取模式 / 皆无取缺省）、脏 JSON 向下兜底不放宽、`chat` 链路恒缺省（I69f §7 AT7–AT9）
- [x] 门禁（收尾补项）：`resolve_available_tools` / `policy_for_tool_config` 调用点只在装配模块（AT12）；`send_chat_message` 仍不挂工具（AT3）
- [x] 门禁：契约文件零 diff（A6）＋ 共性门禁（编译 / 测试 / clippy / fmt 全绿、无新增警告、验证资产随交付物同波完成，C7）
- [x] 功能实现总结（I69 §1.4.5 五条）已写入本节，并在 I69 §1.4.6 台账登记 DU1

> 回写（2026-11-29）：I69f §7 的 AT 覆盖核对——AT7–AT9 / AT12 有单测落点（`tool_assembly.rs` 7 例），AT3 由 `send_chat_message` 不挂工具保证；AT1 / AT2 / AT10 / AT11 静态未见断言（`src-tauri/tests/orchestration_contract.rs` 只覆盖 A2 / A5，`assembly_contract.rs` 是特性挂载契约，`host.rs` 与 `cmd/agent/mod.rs` 无 `#[cfg(test)]`，编排 crate 测试不涉工具快照），待补宿主集成测试或按 §1.4.6 规则第 5 条登记为已知缺口。

```gate-accept
wave: R0
- name: 编排 crate 测试
  run: cargo test -p assistant-orchestrator
- name: 应用层测试
  run: cargo test -p assistant-app
- name: clippy
  run: cargo clippy --workspace --all-targets -- -D warnings
- name: fmt
  run: cargo fmt --check
- name: 契约零 diff
  run: npm run contract:check
```

> 回退点：整个 crate 删除即可回退；无 schema、无 wire、无迁移。

### R0 功能实现总结（DU1）

1. **DU 编号与覆盖波次**：DU1 / R0（骨架与归属键）。
2. **能力一句话**：编排层可在无持久化、无 wire、无前端的前提下驱动一次串行 run，并从宿主控制端口读回 turn 终态。
   **演示方式**：`cargo test -p assistant-orchestrator --test serial_run` 可见两节点按模板声明顺序跑完、run 收口为 `finished`、节点行带 `assistant_message_id`；`--test layering` 可见依赖隔离断言通过；`cargo test -p assistant-app --test orchestration_contract` 可见唯一发射点扫描与 tap panic 隔离。
3. **覆盖的 DoD**：无（DU1 是后续 DU 的前置，不直接覆盖 DoD1–DoD7）。
   **未覆盖的 DoD**：DoD1–DoD7 全部（本 DU 不覆盖）。
4. **自证条件逐条结论**：
   1. 退出条件全绿 — 通过。① 两节点串行 run 跑完且节点状态正确（`serial_run` 5 例）；② 全仓无第二个 turn 发射点（`orchestration_contract::a2` 扫描 `src/`，只有 `src/cmd/` 构造 `TurnSpec`，编排 crate 无 `TurnSpec::`）；③ crate 依赖图无宿主 / UI 框架（`layering` + `cargo tree -p assistant-orchestrator` 实测只有 serde / thiserror / async-trait / tokio / log）；④ 宿主拒绝并发时节点 `failed(busy)`、run 不挂死（`busy_conversation_fails_node_with_busy_reason`）；⑤ 编排层 panic 不影响 turn 终态（`a5` 用 panic tap 验证宿主 `EventSink` 照常收到终态事件，且 turn 在宿主独立 task 中运行，编排层不在其调用栈上）；⑥ 契约零 diff（`contract:check` 5 个生成物一致）。
   2. 共性门禁 — 通过。`cargo clippy --workspace --all-targets -- -D warnings`、`cargo fmt --check`、`cargo test -p assistant-orchestrator`、`cargo test -p assistant-app` 全绿，无新增警告；验证资产（`crates/assistant-orchestrator/tests/{serial_run,layering}.rs`、`src-tauri/tests/orchestration_contract.rs`）随本波同批提交。
   3. 契约纪律 — 通过。`contract:check` 无重新生成；`git status` 无 `src/types/*.contract.ts` 改动。
   4. 唯一执行路径 — 通过。适配层不构造 `TurnSpec`，改调命令层 `agent_turn_spec_with_tools()`；`start_turn` 仍是唯一发射点，tap 只挂在 `EventSink` 外侧。
      **收尾补项 G12**：工具装配入口唯一（`adapters::assemble_turn_tools`），`send_agent_message` 与编排 `launch_turn` 共用；编排层只传 `conversation_id` 与节点既有 `mode_id`，`LaunchTurnSpec` 未新增字段，编排 crate 无任何工具类型（`tool_assembly` 单测 7 例 + `cargo tree` 实测仍无 `assistant-tools`）。
   5. 零回归（DoD6） — 通过。普通发送与 chat 链路均传 `tap = None`，`EventSink` 行为与改动前逐字节一致；chat 链路不装配工具（`TurnSpec::chat()` 的 `tools` 仍未设），`cargo test -p assistant-app` 全绿。
   6. 可回退 — 通过。删 `crates/assistant-orchestrator/` + 摘 `members` / `workspace.dependencies` 条目 + 还原 `start_turn` 签名与 `TappedSink` 调用即回到改动前；无 schema、无 wire、无迁移。
5. **回退点与已落库数据处置**：回退点见上条；R0 全程用内存台账，**无任何落库数据**，无需清理，也无不可逆动作。


---

## R1 — 模板 schema v1 与保存期校验（I69 §4.2 / DU2）

- [x] `model.rs` 冻结模板 v1：`id` / `name` / `version` / 语义字段（节点、边、分组）/ 呈现字段（布局）；语义与坐标分列（I69a §6.1）
- [x] 节点类别闭集恰 `turn` / `hitl`；`TurnNodeParams` 为常量参数，不接受引用
- [x] 边条件闭集恰 `always` / `onSuccess` / `onFailure`；分组结构（`id` / `title` / 成员）
- [x] `validate.rs`：纯函数 `Template -> Result<(), Vec<ValidateError>>`；`ValidateErrorKind` 为 10 值闭集；错误可累积、不首错即停；每项至少带 `node_id` / `edge_id` / `group_id` 之一
- [x] 十类非法各被拒并定位（重复 id / 悬空边 / 环 / 缺必填参数 / 未知类别 / 条件与类别不匹配 / 分组引用不存在节点 / 空分组 / 分组 id 或 title 重复 / 节点属多个分组）（A7）
- [x] 检测顺序：`1 → 2 → 3` 先于其余项；环检测跳过未知端点；自环按该边单独报、长环逐回边各报一条且带 `edge_id`；同一缺陷不被报成两类（A30 / A9）
- [x] 条件与类别匹配：`hitl` 源的 `always` 被拒、`onSuccess` / `onFailure` 通过；`turn` 源三种条件全通过（A31）
- [x] 未知节点类别被拒、不降级为默认态（A11）；只改 `layout` 不改变任何校验结果与 `spec_json`（A10）
- [x] `version` 与当前 schema 版本不等即拒绝加载，不降级、不迁移（A32 加载侧）
- [x] 编译层：合法模板编译出正确的 `LaunchTurnSpec` 序列（A8 / G6）
- [x] 功能实现总结（I69 §1.4.5 五条）已写入本节，并在 I69 §1.4.6 台账登记 DU2

```gate-accept
wave: R1
- name: 编排 crate 测试
  run: cargo test -p assistant-orchestrator
- name: clippy
  run: cargo clippy --workspace --all-targets -- -D warnings
- name: fmt
  run: cargo fmt --check
- name: 契约零 diff
  run: npm run contract:check
```

> 回退点：schema 只存在于 crate 内部与内存、未落库 → 改结构零迁移成本。

### R1 功能实现总结（DU2）

1. **DU 编号与覆盖波次**：DU2 / R1（模板 schema v1 与保存期校验）。
2. **能力一句话**：模板 v1 的语义与坐标分列冻结，保存期即拒非法图并逐条定位，合法模板可编译出 `LaunchTurnSpec` 序列；版本不等拒绝加载。
   **演示方式**：`cargo test -p assistant-orchestrator --test validate`（22 例：十类非法各被拒并带 `node_id` / `edge_id` / `group_id`、环逐回边报、条件相容表、layout 不影响 `spec_json`、版本门禁、自产 JSON 回读）；`--test compile`（3 例：声明序编译、缺参数拒绝、未知绑定拒绝）；`--test serial_run` 的 `cycle_template_is_rejected_before_launch` 可见带环模板在发起前即被拒。
3. **覆盖的 DoD**：无（DU2 与 DU1 同为前置，不直接覆盖 DoD1–DoD7）。
   **未覆盖的 DoD**：DoD1–DoD7 全部（本 DU 不覆盖）。
4. **自证条件逐条结论**：
   1. 退出条件全绿 — 通过。① schema v1 冻结在 `model.rs`（`SCHEMA_VERSION = 1`，节点类别 `turn` / `hitl`、边条件 `always` / `onSuccess` / `onFailure` 均为编译期闭集）；② 保存期校验为纯函数 `validate(&WorkflowTemplate) -> Result<(), Vec<ValidateError>>`；③ 十类非法各自被拒且定位（`a7_*` 十组用例）；④ 版本不等即拒绝加载（`a32_load_rejects_version_mismatch`，`found` / `expected` 原样回传）；⑤ 只改 `layout` 不改变校验结果与 `spec_json`（`a10_layout_does_not_affect_validation_or_spec_json`）；⑥ 合法模板编译出正确序列（`a8_valid_template_compiles_turn_specs_in_declaration_order`）。
   2. 共性门禁 — 通过。`cargo test -p assistant-orchestrator` 33 例全绿；`cargo clippy --workspace --all-targets` 零警告；`cargo fmt` 已应用；验证资产（`tests/{validate,compile}.rs`）随本波同批提交。
   3. 契约纪律 — 通过。本波只改 crate 内部结构与文档，无 DTO / wire 变更，`npm run contract:check` 零 diff。
   4. 唯一执行路径 — 通过。编译层只产出 `CompiledTurn` 数据（tap 由运行期 `into_spec` 注入），编排层仍不构造 `TurnSpec`；`orchestration_contract::a2` 继续通过。
   5. 零回归（DoD6） — 通过。`run()` 在 `EmptyTemplate` 之后新增 `validate` 前置，合法模板行为逐字节不变（`serial_run` 原有 5 例仍全绿）；普通发送与 chat 链路未受影响（`cargo test -p assistant-app --test orchestration_contract` 通过）。
   6. 可回退 — 通过。删 `src/{validate,compile}.rs` + 还原 `model.rs` / `lib.rs` 即可回到 R0 状态；schema 未落库，零迁移。
5. **回退点与已落库数据处置**：回退点见上条；本波全程内存结构，**无任何落库数据**，无需清理。

---

## R2 — 持久化与崩溃收口（I69 §4.3 / DU3）

- [x] `src-tauri/crates/assistant-storage/src/orchestration.rs`：三表 `workflow_templates` / `workflow_runs` / `workflow_node_runs` + 索引 + 迁移（I69a §8.1）
- [x] 三表时间列一律由宿主 `now_ms()` 写入（单调毫秒，不是 Unix 时间戳）；读取侧不把它当墙钟时间展示（I69a §8.1）
- [x] `ledger.rs` 增 `StorageLedger`（落库版）；`RunLedger` trait 不因落库而改签名
- [x] 发起幂等：同一 `(template_id, origin_conversation_id, client_run_key)` 重复发起返回既有 run，不双执行（A13 / I69a §8.3）
- [x] 启动扫描收口孤儿 run：在跑 run 置 `orphaned`、节点置 `failed(orphaned)`；活跃判定只来自 `TurnTasks`，禁止按时间戳判定（A14 / I69a §8.4）
- [x] 删除会话：台账行保留、引用按「结果已删除」呈现、无外键错误（引用列不加外键，A15 / I69a §8.5）
- [x] 台账写失败：run 置 `failed(ledger)`，turn 终态不变、不回滚 turn（A16）
- [x] 不落原始事件（I69a §8.6）
- [x] 集成测试（真 DB）：重启后 run / node_run 可读且状态与终止前一致（A12）；模板行可读，`spec` 与 `layout` 仍分列、`version` 不变、内容与保存时一致（A29）
- [x] 回退登记：删表按 I69 §2 C9 单列并登记为不可逆动作；已落库数据默认保留
- [x] 功能实现总结（I69 §1.4.5 五条）已写入本节，并在 I69 §1.4.6 台账登记 DU3

```gate-accept
wave: R2
- name: 存储 crate 测试
  run: cargo test -p assistant-storage
- name: 编排 crate 测试
  run: cargo test -p assistant-orchestrator
- name: clippy
  run: cargo clippy --workspace --all-targets -- -D warnings
- name: fmt
  run: cargo fmt --check
- name: 契约零 diff
  run: npm run contract:check
```

> 回退点：代码路径可整体下线（删模块 + 停写）；已落库数据默认保留。

### R2 功能实现总结（DU3）

1. **DU 编号与覆盖波次**：DU3 / R2（持久化与崩溃收口）。
2. **能力一句话**：run 与节点结果引用成为业务事实——模板 / run / 节点 run 三表落库，重启后原样可读；重复发起被幂等键吸收，进程被杀后孤儿 run 在下次启动被收口。
   **演示方式**：`cargo test -p assistant-storage --test orchestration`（9 例：三表建表幂等且无事件表、`run` / `node_run` 关库重开后状态一致、模板行 `spec` 与 `layout` 分列且 `version` 不变、同幂等键只留一条 run、`client_run_key` 为 NULL 时允许并发、孤儿扫描只收口无活跃 turn 的 run、删会话不被台账阻塞、更新不存在的 run 返回 `false`）；`cargo test -p assistant-orchestrator --test storage_ledger`（4 例：落库版台账经 `init_db` 重开后 run / 节点原样回读、幂等发起、缺行报 `RunNotFound`、孤儿扫描只收口无活跃会话的 run）；`--test serial_run` 的 `ledger_write_failure_marks_run_failed_without_touching_turn` 可见台账写失败时 run 收口为 `failed(ledger)`、已启动 turn 不被重放或回滚。
3. **覆盖的 DoD**：DoD4 的两个子项——**重启可读**（A12 / A29：关库重开后 run、节点、模板行状态与内容一致）、**可审计**（审计键走 `assistant_message_id` 而非进程内 `turn_id`，跨重启稳定）。
   **未覆盖的 DoD**：DoD1 / DoD2 / DoD3 / DoD5 / DoD6 / DoD7 全部；DoD4 的另两个子项（**取消幂等**、**成本可按节点归因**）留待 DU4 / DU5。
4. **自证条件逐条结论**：
   1. 退出条件全绿 — 通过。① 重启后 run / 节点 run 可读且状态一致（`run_and_node_rows_survive_reopen`、`ledger_round_trips_through_reopen`，均用真 DB 关连接重开）；② 模板行可读、`spec` 与 `layout` 分列、`version` 不变、内容与保存时一致（`template_row_survives_reopen_with_spec_and_layout_split`，含「只改坐标不动语义列与 `created_at`」）；③ 重复发起不双执行（`duplicate_start_with_same_client_key_returns_existing_run`、`create_run_is_idempotent_on_client_key`，唯一键 `(template_id, origin_conversation_id, client_run_key)` + 约束冲突回退既有行）；④ 进程被杀后孤儿 run 被启动扫描收口（`orphan_scan_marks_run_only_when_no_active_turn`、`recover_orphaned_closes_dead_runs_only`：run 置 `orphaned`、在跑节点置 `failed(orphaned)`，活跃判定**只**来自 `is_busy` 回调，无时间戳参与）；⑤ 删除会话不因台账失败、悬空引用按已删除呈现（`deleting_conversation_keeps_ledger_rows`，引用列无外键）；⑥ 台账写失败不回滚 turn，run 标 `failed(ledger)` 并注明原因（`ledger_write_failure_marks_run_failed_without_touching_turn`）。启动层装配按 I75 资源表：`orchestration_ledger` 声明 `needs = ["storage", "runtime_state"]`（`TurnTasks` 由 `runtime_state` 注册，孤儿扫描前必须已就位），失败归 `OBSERVABLE` 降级、不阻断启动；`cargo test -p assistant-app --test startup_contract` 10 例全绿。
   2. 共性门禁 — 通过。`cargo test -p assistant-storage`（9 个集成测试 target 全绿）、`cargo test -p assistant-orchestrator` 38 例全绿、`cargo clippy --workspace --all-targets -- -D warnings` 零警告、`cargo fmt --check` 无 diff；验证资产（`crates/assistant-storage/tests/orchestration.rs`、`crates/assistant-orchestrator/tests/storage_ledger.rs`、`serial_run.rs` 的 A16 用例）随本波同批提交。
   3. 契约纪律 — 通过。本波只落库与启动装配，无 DTO / wire 变更；`npm run contract:check` 报告「5 个生成物与源码一致（无需重新生成）」。
   4. 唯一执行路径 — 通过。`StorageLedger` 只实现既有 `RunLedger` trait，签名未改；台账不构造 `TurnSpec`、不发起 turn，`start_turn` 仍是唯一发射点（`orchestration_contract` / `layering::src_has_no_host_wiring` 继续通过）。
   5. 零回归（DoD6） — 通过。无 run 时既有 chat / agent 单轮链路不变（`cargo test -p assistant-app` 全绿）；R0 / R1 退出条件在本波交付后仍全绿（`serial_run` 7 例、`validate` 22 例、`compile` 3 例、`layering` 2 例全部通过，`serial_run` 5 例逐字节沿用内存台账路径）；`db.rs` 只在既有 `init_db` 执行流末尾追加一条幂等 `ensure_schema`，既有会话 / 消息 / 工具表结构未改。
   6. 可回退 — 通过。删 `assistant-storage/src/orchestration.rs` + 还原 `ledger.rs` / `db.rs` / `lib.rs` / `Cargo.toml` / 资源表即可整体下线代码路径（停写）；**已落库数据默认保留**；删三表属不可逆动作，按 C9 单列登记于下条。
5. **回退点与已落库数据处置**：回退点见上条。**不可逆动作（C9 单列）**：`DROP TABLE workflow_templates` / `DROP TABLE workflow_runs` / `DROP TABLE workflow_node_runs` 及索引 `idx_node_runs_turn` / `idx_runs_origin` —— 执行后该库内的模板、run、节点 run 事实不可恢复，须单独登记；默认回退**不删表**，只停写并保数据（残留行不会被任何读取路径消费，直到 R4 接缝上线）。

---

## R3 — 并行、取消树与条件路由（I69 §4.4 / DU4）

- [x] `schedule.rs`：并发键 `(run_id, node_id)` 与就绪集合推进（I69a §9.1）
- [x] run 级取消树（run → 节点 → turn），取消幂等、二次取消无副作用（A19）
- [x] 条件边求值只读 turn 终态（闭集 `always` / `onSuccess` / `onFailure`）；只激活一条下游，其余标跳过且语义为调度阻断（A20 / I69a §9.4）
- [x] 冲突域判据：同 `workspace_root` 的两个 `turn` 节点不并行（A21 / I69a §9.3）
- [x] 会话互斥守门：同一会话同一时刻最多一个运行中节点，`TurnTasks` 不出现 `SessionBusy`（A18）
- [x] 并行上限闸门：同时 `running` 节点数不超过 `maxParallel`（缺省 4），超出的就绪节点排队而非并发，且不丢节点、不标失败（A28 / I69a §9.2）
- [x] 集成测试：两个不同会话的节点并行推进，墙钟区间明显重叠（A17）
- [x] 功能实现总结（I69 §1.4.5 五条）已写入本节，并在 I69 §1.4.6 台账登记 DU4

```gate-accept
wave: R3
- name: 编排 crate 测试
  run: cargo test -p assistant-orchestrator
- name: 应用层测试
  run: cargo test -p assistant-app
- name: clippy
  run: cargo clippy --workspace --all-targets -- -D warnings
- name: fmt
  run: cargo fmt --check
- name: 契约零 diff
  run: npm run contract:check
```

> 回退点：回退到串行只改调度模块，台账与 schema 不动；已落库数据保留。

### R3 功能实现总结（DU4）

1. **DU 编号与覆盖波次**：DU4 / R3（并行、取消树与条件路由）。
2. **能力一句话**：同一 run 内不同会话的节点真实重叠推进，同一会话 / 同一工作区 / 超出并行上限的节点自动排队；边条件按上游 turn 终态只激活一条下游，其余标 `skipped(edge_not_active)`（调度阻断，不是失败）；`cancel_run` 沿 run → 节点 → turn 取消树收口，重复取消无副作用。
   **演示方式**：`cargo test -p assistant-orchestrator --test parallel_run`（7 例：跨会话节点墙钟重叠、同会话不出现双 turn、同工作区不并行、并行上限 2 时三节点排队不丢、成功分支只激活 `onSuccess` 下游且另一支 `skipped`、失败分支反向路由、取消后不再发起且二次取消幂等）；`--test schedule_unit`（15 例：`edge_holds` 闭集全分支、起始节点天然激活、入边未判定则等待、`skipped` 源阻断具名边而 `always` 放行、`admit` 的会话互斥 / 冲突域 / 并行上限 / 稳定排序 / 未知工作区视为独立域）。
3. **覆盖的 DoD**：DoD1（并行分支可用：A17 墙钟重叠）、DoD2（条件路由可用：A20 单分支激活 + 其余 `skipped`）、DoD4 的**取消幂等**子项（A19：`cancel_run` 重复调用无副作用、取消后不再发起）。
   **未覆盖的 DoD**：DoD3（HITL，留待 DU5）、DoD5（前端可读，留待 DU6）、DoD6（零回归由本波自证但 DoD 归阶段级）、DoD7（界面，留待 DU7）；DoD4 的**成本可按节点归因**子项留待 DU5。
4. **自证条件逐条结论**：
   1. 退出条件全绿 — 通过。① 两不同会话节点墙钟明显重叠（`cross_conversation_nodes_run_in_parallel`，延迟宿主记录 `max_active == 2`）；② 同会话被守门串行化、不出现双 turn（`same_conversation_never_runs_two_turns_at_once`，`max_active == 1`；守门在 `admit` 先于 `TurnTasks` 兜底，`busy_conversation_fails_node_with_busy_reason` 仍覆盖兜底路径）；③ 取消使在跑节点收到取消、重复取消无副作用（`cancel_run_stops_further_launches_and_is_idempotent`：`RunControl.cancelled` 置位 → 逐槽位 `cancel_conversation` → 未终态节点统一 `cancelled(cancelled)`，二次调用 `launch_count` 不变）；④ 条件边只激活一条下游、其余 `skipped` 且语义为调度阻断（`condition_edge_activates_single_branch` / `condition_edge_routes_to_failure_branch`，`reason == "edge_not_active"`，`skipped` 为终态并阻断具名边）；⑤ 同工作区写节点不并行（`same_workspace_nodes_do_not_overlap`，`max_active == 1`）；⑥ 同时 `running` 不超并行上限、超出排队（`max_parallel_caps_running_nodes_without_dropping`，`max_active <= 2` 且三节点全部 `finished`）。
   2. 共性门禁 — 通过。`cargo test -p assistant-orchestrator` 60 例全绿（compile 3 / layering 2 / parallel_run 7 / schedule_unit 15 / serial_run 7 / storage_ledger 4 / validate 22）、`cargo test -p assistant-app` 全绿、`cargo clippy --workspace --all-targets -- -D warnings` 零警告、`cargo fmt --check` 无 diff；验证资产（`tests/parallel_run.rs`、`tests/schedule_unit.rs`）随本波同批提交。
   3. 契约纪律 — 通过。本波只改 crate 内部调度与状态机，无 DTO / 命令 / 事件变更；`npm run contract:check` 报告「5 个生成物与源码一致（无需重新生成）」，R0–R3 零契约 diff 成立。
   4. 唯一执行路径 — 通过。并行只改变「同时有几个 `drive_node` 在跑」，发起仍全部经 `RunHost::launch_turn` → 宿主 `start_turn`；crate 依赖图未新增任何宿主 / UI 框架（`layering::declares_only_generic_dependencies`、`src_has_no_host_wiring` 继续通过），无第二个 turn 发射点。
   5. 零回归（DoD6） — 通过。串行链路行为不变（`serial_run` 7 例全绿，仅 `failed_node_stops_serial_run` 按 R3 语义把下游断言由 `pending` 改为 `skipped`，属退出条件④的预期收口）；无 run 时既有 chat / agent 单轮链路未受影响（`cargo test -p assistant-app` 全绿）；R0 / R1 / R2 退出条件在本波交付后仍全绿（`storage_ledger` 4 例、`validate` 22 例、`compile` 3 例全部通过）。
   6. 可回退 — 通过。回退到串行只需还原 `lib.rs` 的 run 循环与 `schedule.rs`（把 `plan`/`admit` 换回单节点推进），台账结构、schema、已落库数据一律不动。
5. **回退点与已落库数据处置**：回退点见上条。本波无新增表、无迁移、无不可逆动作；已落库的 run / 节点行按原 schema 保留，回退后仅由串行调度消费。

---

## R4 — HITL、预算归因与对外契约（I69 §4.5 / DU5）

能力侧（纯后端）：

- [x] `hitl` 节点与 gate 状态机：run 停 `waiting`，proceed / reject 分别置 `finished` / `failed`，`note` 落台账、**不进**对话历史（A22 / I69a §9.5）
- [x] gate 无默认超时：只有显式取消或解决能结束等待
- [x] run 墙钟预算（`now_ms` 单调口径）耗尽 → `failed(timeout)` 且在跑节点被取消（A23 / I69a §9.6）；`RunStartInput` 增加 `wall_clock_ms` / `max_nodes`（`None` = 未配置，不得当 0，I69a §9.6）
- [x] 节点数上限 → 后续节点不发起，run `failed(node_limit)`（A24）；已激活未发起节点 `failed(node_limit)`、未激活节点保持 `pending`（I69a §9.6）
- [x] token 归因只读、按节点分摊；审计与归因一律走 `assistant_message_id`（不依赖进程内 `turn_id`）；`assistant-storage::token_usage::get_usage_by_message_id` 新增按 message 读接口，归因在 `adapters` 层 join（I69a §9.6）
- [x] run 驱动循环按 I69a §9.7 收口：宿主侧 `tokio::spawn`（命令立即返回、不等 run 结束）；循环用 `select!` 在「`join_next` / gate 唤醒通道 / 墙钟剩余」三路择一（未配置 `wall_clock_ms` 时不建定时分支）；`resolve_workflow_gate` 写台账后经唤醒通道通知循环，事件仍由循环单点发出。**落点 `assistant-orchestrator/src/drive.rs`**，不得继续堆进 `lib.rs`（I69a §5.5）
- [x] `hitl` 行的 `conversation_id` 恒 `NULL`、不建 `Slot`（I69a §9.7）；`nodeConversations` 给 `hitl` 写会话不报错但不落该列
- [x] `assistant-orchestrator/src/lib.rs` 收口为纯门面（`mod` 声明 + `pub use` + 共享常量 + `OrchestratorError`，非空行 ≤150、无 `impl` 块体）：`orchestrator.rs`（结构与控制表）、`drive.rs`（驱动循环）、`transition.rs`（台账迁移写）、`tap.rs`（`ChannelTap`）机械搬移，**单独一次提交**后再加 `select!` / gate 唤醒（原则 §7 禁止搬移与改写混合；公开路径零 diff，I69a §5.5）

契约侧（一次性出齐，波内顺序固定：协议类型 → 命令 → 事件 → 生成物 → 绑定登记，I69 §2 C8）：

- [x] `src-tauri/crates/assistant-protocol/src/orchestration.rs`：I69b §2.1 全部 DTO 一次出齐（含 `WorkflowGateInputDto`、`WorkflowValidationIssueDto` / `WorkflowValidationIssueKindDto`、`WorkflowRunEventDto`、`WorkflowRunBudgetsInputDto`）；**按 I69b §2.5.3 类型清点表的 26 个类型逐项勾选**（5 个闭集枚举 + 3 个值对象 + 14 个输出 DTO + 4 个输入 DTO），不以「生成了就算齐」判定；`WorkflowNodeKindDto` 取 3 值（`unknown` 只出现在输出侧，I69b §2.5.1）。`assistant-protocol/src/lib.rs` 只加 `pub mod orchestration;` 与必要 `pub use`，DTO 定义不进 `lib.rs`（I69b §2.6）
- [x] `src-tauri/src/cmd/orchestration/`（**目录，不写单文件 `cmd/orchestration.rs`**）：10 个命令一次出齐，按 I69b §2.6 分文件——`mod.rs`（仅 `generate_handler!` 注册与共享类型，≤80 非空行）、`template.rs`（模板读 / 存）、`run.rs`（发起 / 取消 / 单查 / 列表）、`node.rs`（节点明细 / gate 解决）、`reconcile.rs`（校正）；错误码映射落各自文件，不集中 `errors.rs`
- [x] `src-tauri/src/adapters/orchestration/`（**目录，R4 首次落地即为目录**）：按 I69b §2.6 分文件——`mod.rs`（仅 `pub use`，≤80 非空行）、`template.rs`（模板类 DTO ↔ 领域）、`run.rs`（run 类 DTO + 派生量 `elapsedMs` / `nodeCounts` / `templateName`，I69b §2.5.2）、`node.rs`（节点 DTO + `tokens` 按 `assistantMessageId` join 用量）、`input.rs`（`nodeConversations` / `clientRunKey` / `budgets` 三值语义，I69b §2.2）、`event.rs`（`RunEvent` → `WorkflowRunEventDto` 两级互斥填充）；`WorkflowRunDto.budgets` 对非本进程 / 已终态 run 回 `null`（I69a §8.1）；crate 不依赖 `assistant-protocol`
- [x] `workflow-run-event` 广播（结构见 I69b §1.1，payload `WorkflowRunEventDto` 两级互斥；多 run 不串台，A25）；映射在 `adapters/orchestration/event.rs`、emit 名与 payload 类型在宿主注册处单点声明，命令层不直接 `emit`；crate 内 `RunEvent::NodeStateChanged` 同批补 `kind` / `turn_id` / `assistant_message_id` / `note`（携带台账迁移后的节点行快照，非 wire 变更）
- [x] `save_workflow_template` 的校验失败走 `issues` 返回、不走 `CommandError`（I69b §2.4）
- [x] `reconcile_workflow_run`：丢事件后把台账拉回事实，不发起新 turn、不回退状态（A26 / I69a §8.7）；`messages.status` 经 `RunLedger::message_status` 读（`StorageLedger` 转调 `msg_ops::get_message_status`），不在编排层写 SQL
- [x] 未知 id / 版本不等的错误码按 I69b §2.3 映射表实现（`Validation` + `workflow.*` 文案键，`zh-CN` / `en-US` 同批）
- [x] `save_workflow_template` 入参不带 `version` / `createdAt` / `updatedAt`，宿主写 `SCHEMA_VERSION`；`id` / `name` trim 后为空 → `CommandError(Validation)`，文案键 `workflow.template_id_required` / `workflow.template_name_required`（I69b §2.3 / §2.5）
- [x] `npm run contract:gen` 生成 `src/types/protocol.contract.ts`（DTO）与 `src/types/commands.contract.ts`（10 条命令名，由 I83 P1b 的 `command_contract.rs` 从 `generate_handler!` 单源派生，不再手写 `rustCommands.ts`）；`assistant-protocol/tests/protocol_bindings.rs` 的 DTO 绑定清单登记齐全（新 DTO 必须进 `use` 与 declarations，测试断言漏注册 / 多注册）；`npm run contract:check` 幂等、`npm run contract:verify` 零 diff
- [x] 前端未接入时 run 仍完整推进（无前端依赖）
- [x] 拆分自查（I69a §5.5 硬约束 1–3，逐项核实）：`assistant-orchestrator/src/lib.rs` ≤150 非空行且无 `impl` 块体；`adapters/orchestration/mod.rs` 与 `cmd/orchestration/mod.rs` ≤80 非空行且不是该目录最大文件；无文件同时承载「DTO 映射 + 派生量计算」或「DTO 映射 + SQL」；`assistant-protocol/src/lib.rs` 只多 `pub mod orchestration;` 与 `pub use`
- [x] 功能实现总结（I69 §1.4.5 五条）已写入本节，并在 I69 §1.4.6 台账登记 DU5

```gate-accept
wave: R4
- name: 编排 crate 测试
  run: cargo test -p assistant-orchestrator
- name: 应用层测试
  run: cargo test -p assistant-app
- name: 契约生成后零 diff（幂等）
  run: npm run contract:gen
- name: 契约校验
  run: npm run contract:check
- name: clippy
  run: cargo clippy --workspace --all-targets -- -D warnings
- name: fmt
  run: cargo fmt --check
```

> gate-result: R4 | 2026-11-29 01:37 | 通过 12/12 项 | 22.3s | base=afb5001+dirty(53) · 自动生成行，请勿手动编辑；重复执行会原地替换本行

> 回退点：DTO 与命令可整体移除（不删台账、不删模板数据）；事件是广播，无订阅者即无影响。

### R4 功能实现总结（DU5）

1. **DU 编号与覆盖波次**：DU5 / R4（HITL、预算归因与对外契约）。
2. **能力一句话**：`hitl` 节点让 run 停在 `waiting`，`resolve_workflow_gate` 的 proceed / reject 分别把节点置 `finished` / `failed` 并唤醒驱动循环，`note` 只落台账、不进对话历史；墙钟与节点数两类预算在驱动循环内按 `now_ms` 单调口径执行，耗尽即 `failed(timeout)` / `failed(node_limit)`；10 条命令、26 个 DTO、`workflow-run-event` 广播一次性出齐并冻结，token 用量按 `assistantMessageId` 只读 join 归因。
   **演示方式**：`cargo test -p assistant-orchestrator --test hitl_run`（5 例：proceed 收口且 `note` 不进对话历史、reject 收口并阻断下游、重复解决幂等、无默认超时、非待决节点报 `gate_not_pending`）；`--test budget_run`（4 例：墙钟耗尽取消在跑节点、节点数超限收口且未激活节点保持 `pending`、只计已发起节点、未配置预算不设闸门）；`--test reconcile_run`（6 例：按消息状态拉回事实且不发起新 turn、不回退已终态、`pending` run 补收口、无新事实不动、终态 run 无操作、缺失 run 报 `RunNotFound`）；`--test multi_run_events`（2 例：两条 run 并发事件按 `(runId, nodeId)` 键控不串台、顺序执行不残留前一条 run 的节点）。
3. **覆盖的 DoD**：DoD3（图级 HITL 可用：A22）、DoD4 的**成本可按节点归因**子项（A23 / A24 预算收口 + `node_tokens` 按 message 归因），至此 DoD4 四个子项（重启可读、可审计、取消幂等、成本归因）由 DU3 / DU4 / DU5 全部覆盖。
   **未覆盖的 DoD**：DoD1 / DoD2（已由 DU4 覆盖，本波零回归自证）、DoD5（前端可读，留待 DU6）、DoD6（零回归由本波自证，DoD 归阶段级）、DoD7（界面，留待 DU7）。
4. **自证条件逐条结论**：
   1. 退出条件全绿 — 通过。① HITL 闭环（`a22_gate_proceed_finishes_node_and_note_stays_out_of_conversation` / `a22_gate_reject_fails_node_and_skips_downstream`：`note` 只写节点行、`origin_conversation` 无新增消息）；② 无默认超时（`gate_without_wall_clock_has_no_default_timeout`：不配置 `wall_clock_ms` 时 `select!` 不建定时分支，等待只能由 resolve / 取消结束）；③ 预算收口与账目分摊（`a23_wall_clock_exhaustion_cancels_running_nodes_and_fails_run` 断言在跑节点 `cancelled` 且 run `failed(timeout)`；`a24_node_limit_fails_next_node_and_keeps_untouched_nodes_pending` 断言已激活未发起节点 `failed(node_limit)`、未激活节点保持 `pending`；归因走 `adapters::orchestration::node::node_tokens` → `token_usage::get_usage_by_message_id`，零记录回 `null` 不用 0 冒充）；④ 契约幂等与绑定齐全（`npm run contract:check` 零 diff，`protocol_bindings` 登记 26 个编排类型、`command_contract` 从 `generate_handler!` 派生 10 条命令名）；⑤ 无前端仍完整推进（全部集成测试用 `MemoryLedger` + 假宿主，`layering` 2 例继续断言 crate 不依赖宿主 / UI 框架）；⑥ 宿主侧校正补齐台账（`reconcile_run` 6 例，A26）。
   2. 共性门禁 — 通过。`cargo test -p assistant-orchestrator` 77 例全绿（budget_run 4 / compile 3 / hitl_run 5 / layering 2 / multi_run_events 2 / parallel_run 7 / reconcile_run 6 / schedule_unit 15 / serial_run 7 / storage_ledger 4 / validate 22）；`cargo test -p assistant-app` 431 例全绿（lib 236 例含 `adapters::orchestration::event` 的 3 例两级互斥映射单测）；`cargo test -p assistant-storage` 26 例全绿（orchestration 9 / token_usage 12 含 `get_usage_by_message_id`）；`cargo clippy --workspace --all-targets -- -D warnings` 零警告、`cargo fmt --check` 无 diff。验证资产 `tests/hitl_run.rs`、`tests/budget_run.rs`、`tests/reconcile_run.rs`、`tests/multi_run_events.rs` 随本波同批提交。
   3. 契约纪律 — 通过。R4 是契约一次出齐波：DTO / 命令 / 事件 / 生成物 / 绑定登记同批落地后 `npm run contract:check` 零 diff（10 条命令名、`src/types/protocol.contract.ts` 与 `commands.contract.ts` 均由生成器产出，无手写命令表）；错误码只复用既有 `CommandErrorCodeDto`，场景靠 `workflow.*` 文案键区分，`zh-CN` / `en-US` 各 11 条同批补齐。
   4. 唯一执行路径 — 通过。run 仍只经宿主 `tauri::async_runtime::spawn` 驱动，命令立即返回 `WorkflowRunDto`；事件只在驱动循环内的台账迁移点发出（`RunEventSink::publish` 单点），命令层不 `emit`；`resolve_workflow_gate` 只写台账 + 唤醒通道，不另发事件。
   5. 零回归（DoD6） — 通过。R3 及更早退出条件在本波交付后仍全绿（parallel_run 7、schedule_unit 15、serial_run 7、storage_ledger 4、validate 22、compile 3 全部通过）；无 run 时既有 chat / agent 单轮链路未受影响（`cargo test -p assistant-app` 全绿）。唯一行为收口：`pending → failed` 迁移仅新增「节点数超限」一种来源（§8.2 迁移表已同步登记该条件），其余迁移集合不变。
   6. 可回退 — 通过。DTO 与 10 条命令可整体移除，事件是广播、无订阅者即无影响；台账三表结构与已落库数据一律不动，模板数据保留。
5. **回退点与已落库数据处置**：回退点见上条。本波无新增表、无迁移、无不可逆动作；`workflow_runs` / `workflow_node_runs` 按原 schema 保留，回退后由 R3 的驱动循环继续消费（`hitl` 行退化为普通未推进节点）。

---

## R5 — 前端接缝与断线补齐（I69 §4.6 / DU6）

- [x] `src/features/orchestration/` 接缝：命令封装统一经 `tauriInvoke`，组件不直接调用底层 `invoke`；落点 `orchestration.service.ts`（沿用 `serial_debug` / `timekeeper` 的 `*.service.ts` 惯例），10 条命令一个文件即可（单一变化原因：命令封装），**不按命令逐条建文件**
- [x] 全仓唯一 run 事件订阅入口，组件不直接 `listen`；落点 `events.ts`（订阅 + 退订 + 事件分发），不得把订阅写进 `module.ts` 或页面组件
- [x] 按 `(runId, nodeId)` 键控投影，不用单缓冲；落点 `projection.ts`（纯函数：事件 + 全量快照 → 投影态，可单测）
- [x] 重连流程：先全量读 → 事件增量 → 漏事件调 `reconcile_workflow_run`，重连后与台账一致；落点 `reconnect.ts`，与 `events.ts` / `projection.ts` 分文件（三者变化原因不同：传输 / 状态推导 / 断线恢复）
- [x] 模块注册只留入口与空态；不改既有卡片投影（卡片形态归 I69d）
- [x] 读取纪律与事件消费按 I69b §3.2 / §3.3；验收 A27（前端接缝）
- [x] 功能实现总结（I69 §1.4.5 五条）已写入本节，并在 I69 §1.4.6 台账登记 DU6

```gate-accept
wave: R5
- name: 前端接缝用例
  run: npx vitest run src/features/orchestration/
- name: 类型检查
  run: npm run typecheck
- name: lint
  run: npm run lint
```

> gate-result: R5 | 2026-11-29 02:28 | 通过 20/20 项 | 119.4s | base=afb5001+dirty(78) · 自动生成行，请勿手动编辑；重复执行会原地替换本行

> 回退点：删除 R5 新增的接缝模块（命令封装 / 事件订阅 / 键控投影 / 重连）即可回退；后端、契约与数据不动；I69d 的卡片投影与既有画布设施不属 R5 回退面。
> 不交付：画布节点渲染、模板编辑器、运行态叠加、任何新 DTO / 命令 / 事件。

### R5 功能实现总结（DU6）

1. **DU 编号与覆盖波次**：DU6 / R5（前端接缝与断线补齐）。
2. **能力一句话**：`orchestrationService` 把 10 条编排命令收成唯一调用入口（全部经 `tauriInvoke`）；`events.ts` 是全仓唯一 `workflow-run-event` 订阅入口（多回调共享一条 Tauri 订阅、坏 payload 就地丢弃、最后一个退订才断开）；`projection.ts` 以 `runId → nodeId` 两级键控维护 run 概览与节点行，事件只覆盖既有行、不凭事件造行、不跨 run 串台；`reconnect.ts` 走「全量读 → 事件增量 → 一致性核对」，`drifted` 只提示、`reconcile_workflow_run` 只由用户显式触发。页面按 A27 收敛为入口 + 空态。
   **演示方式**：`npx vitest run src/features/orchestration/`（58 例，见下条分解）；`orchestration.service.ts` 的 10 条命令名由 `src/services/__tests__/commandNames.test.ts` 双向差集核对（4 例），前端出现未声明命令即失败。
3. **覆盖的 DoD**：DoD5（前端可读：run 状态与节点状态经命令 + 事件读到本地视图，A27）。
   **未覆盖的 DoD**：DoD1 / DoD2（已由 DU4 覆盖，本波零回归自证）、DoD3（已由 DU5 覆盖）、DoD4（已由 DU3 / DU4 / DU5 覆盖）、DoD6（零回归由本波自证，DoD 归阶段级）、DoD7（界面形态，留待 DU7）。
4. **自证条件逐条结论**：
   1. 退出条件全绿 — 通过。① 断开重连后状态与台账一致：`reconnect.test.ts` 断言 `reconnectRun` 丢弃本地增量并以台账全量替换（本地已推进到 `finished` 的节点行重连后回到台账的 `running`），`syncRunView` 对视图 / 台账不一致回 `drifted` 且就地校正；② 命令封装与事件订阅各自唯一入口：编排目录内只有 `orchestration.service.ts` 出现 `tauriInvoke`、只有 `events.ts` 出现 `listen`（`events.test.ts` 断言两个回调共享同一条 `workflow-run-event` 订阅、单个回调抛异常不拖垮其它回调、订阅失败不留半状态可重试、`module.ts` 与页面均无订阅）；③ 投影按键控而非单缓冲：`projection.test.ts` 断言并行两条 run 的同名节点互不影响、未持有的 run / 节点行的事件不新建视图、run 级与节点级事件互斥判定（`eventLevelOf` 对「两级都填」与「两级都不填」均回 `null`）。
   2. 共性门禁 — 通过。`npx vitest run src/features/orchestration/` 58 例全绿（cardKinds 27 / projection 18 / reconnect 7 / events 6）；`src/features/__tests__/orchestrationBoundary.test.ts`（OC1 / OC10 / OC12 / OC14）继续通过；`npm run typecheck` 零错误；`npm run lint` 零警告。
   3. 契约纪律 — 通过。R5 零契约 diff：只消费 R4 冻结的 10 条命令与 `WorkflowRunEventDto`，不新增 DTO / 命令 / 事件，`commandNames.test.ts` 的双向差集仍全绿。
   4. 唯一执行路径 — 通过。前端不产生 run 事件（`events.ts` 只 `listen`、无 `emit`），不拼装 turn 请求、不调会话发送命令；run 级控制只暴露 `resolveWorkflowGate` 与用户显式发起的 `cancelRun` / `reconcileRun`（K8）。
   5. 零回归（DoD6） — 通过。R0–R4 退出条件不受影响（前端零 diff 于 Rust 侧与契约生成物）；`OrchestrationPage` 改为入口 + 空态后，卡片投影 `ORCH_CARD_KINDS` / `orchCardOf` / `orchPaletteItemsOf` 与 `src/features/canvas/` 均未改动，I69d 的 OC1 / OC10 / OC12 / OC14 边界测试照旧通过。
   6. 可回退 — 通过。删除 `orchestration.service.ts` / `events.ts` / `projection.ts` / `reconnect.ts` 及其单测即回退到画布占位前状态；无新表、无迁移、无持久化写入（事件不落 localStorage / IndexedDB）。
5. **回退点与已落库数据处置**：回退点见上条。本波不写任何前端持久化、不新增表 / 迁移；`workflow_runs` / `workflow_node_runs` 由宿主侧继续推进，前端回退后 run 不受影响（K12）。

---

## 阶段收口（不属任何一波）

- [x] 回写 [I38 §2](../../store/I38-agent-roadmap.md)：按 I69 §1.4.6 填写规则第 4 条——仅当该台账汇总为整体完成时，在 P18 行写 `✅ 已完成` + 日期，不改 I38 其它位置、不出现 DU 编号

> 回写（2026-11-29）：R0–R5 条目全勾选、各波次 gate-accept 全绿；§1.4.6 台账 DU1–DU7 全部已交付，DoD1–DoD7 全被已交付行覆盖，阶段判定成立。I38 §2 P18 行已按规则第 4 条回写 `✅ 已完成` + 日期（不改 I38 其它位置、不含 DU 编号）。