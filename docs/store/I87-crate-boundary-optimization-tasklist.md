# I87 — crate 边界优化任务清单

| 项 | 值 |
|---|---|
| 日期 | 2026-11-28 |
| 类型 | 执行台账 |
| 口径 | [I87-crate-boundary-optimization-spec](./I87-crate-boundary-optimization-spec.md)（冲突时以规格为准） |
| 用法 | 每阶段结束勾选并把实测数据写回本清单；未勾选项不得视为已完成 |

阶段顺序、门禁编号、验收编号一律沿用规格的编号体系（`P` / `G` / `A` / `R`）。本清单只记录「改哪个文件、做什么动作、何时算完成」，不复述取值与判定理由。

---

## P0 基线复测（规格 §2 / §12 P0，无门禁）

依赖：无。合入：不单独合入，结论随 P1 首批提交；产出只落 `temp-backup/` 与本清单末尾。

- [ ] P0-1 复测 G1 基线：读 `src-tauri/crates/assistant-crypto/Cargo.toml`，按 N2 / N3 口径记录现状依赖与 `[features]` 计数
- [ ] P0-2 复测 G2 基线：跑 `cargo metadata --no-deps`，按 N4 口径记录 `assistant-crypto` 的声明消费者集合
- [ ] P0-3 导出 `app_dirs` 引用清单（文件 + 行号）到 `temp-backup/`，按 N10 的两个口径分别计数；**另列 `dir_name` 专项核查**（它是 `pub(crate) mod`、垫片 glob 不带出，须确认 app 侧除 `app_dirs` 内部外无引用，否则 M5 的「可见面不变」假设不成立）
- [ ] P0-4 导出 `RiskTier` 引用清单（文件 + 行号）到 `temp-backup/`，与 N9 逐条核对
- [ ] P0-5 导出 `insert.rs` 错误构造逐站点对照表（原行号 + 现 `code` + 现文案键）到 `temp-backup/`，作为 K3 的机械改写依据
- [ ] P0-6 实测 G3 可行性：在 slim 态下对 N3 的 vault-only 纯密码学包逐个跑 `cargo tree -p assistant-app --no-default-features -e normal -i`，记录是否受 N13 影响
- [ ] P0-7 复核 N19：读 `src-tauri/crates/assistant-config/tests/structure.rs`，确认扫描口径与无豁免机制仍成立
- [ ] P0-8 产出结论表（附本清单末尾）；与规格 §2 取证冲突的，先改规格再开工（规格 §13 记一条修订）

---

## P1 crypto 依赖面切分（规格 §3.2 / §4.1 / §5.1 / §7 G1–G3）

依赖：P0 完成。合入：P1 独立提交，不与 P2 / P3 同批；本批内纯配置改动与脚本改动可同一提交。

- [ ] P1-1 `src-tauri/crates/assistant-crypto/Cargo.toml`：按 N3 的三分类给依赖加 `optional = true`（F2）
- [ ] P1-2 同文件：重写 `[features]` 表（F1）
- [ ] P1-3 `src-tauri/crates/assistant-crypto/src/lib.rs`：模块声明加 `#[cfg(feature = ...)]`（F3 / F4）
- [ ] P1-4 `src-tauri/crates/assistant-crypto/tests/api_key.rs`、`tests/vault_crypto.rs`、`tests/totp.rs`：首行各加文件级 `#![cfg(feature = ...)]`（F7）
- [ ] P1-5 `src-tauri/crates/assistant-vault/Cargo.toml`、`src-tauri/crates/assistant-security/Cargo.toml`：依赖声明加 `features`（F5）
- [ ] P1-6 新增 `scripts/assert-crypto-shed.mjs`：实现 G1 的静态锁与 G2 的声明图闭包（F6 一并断言；**含 G2 ③**：主 app 的 `vault` 特性必须含 `dep:assistant-vault`）
- [ ] P1-7 `scripts/gate-core.mjs`：`GATE_CATALOG` 注册 `assert-crypto-shed.mjs`
- [ ] P1-8 跑 G1 / G2 至绿；据 P0-6 结论定档 G3（R1），定档结果回写规格 §7 与 §13
- [ ] P1-9 默认态验证：`cargo test --workspace`（cwd `src-tauri`）全绿；`cargo test -p assistant-crypto --features vault_crypto` 全绿（R11）
- [ ] P1-10 slim 态验证：`cargo check -p assistant-app --no-default-features` 通过；按 A1 口径记录依赖包集合变化与耗时（只记录，不作验收条件）

---

## P2 app_dirs 消环 + 下沉（规格 §3.3 / §4.2 / §5.2 / §6 W1–W2 / §7 G4 / G8）

依赖：P0 完成；与 P1 无依赖，但**不得**与 P1 同批合入。合入：本批内部必须分 2 个提交——① 搬移与引用同步（`risk.rs` 归位、9 处引用、垫片、M9 测试搬迁、W1 / W2 同步，一次提交且测试全绿：M9 与 W2 若落后于搬移，`assistant-config/tests/structure.rs` 与 `coreBoundary.test.ts` 会立即判红）；② 门禁脚本（G4）落地（I5 / J10）。

- [ ] P2-1 新建 `src-tauri/crates/assistant-config/src/app_dirs/risk.rs`：`RiskTier` 定义自 `cmd/storage/section.rs` 原样迁入（M1）
- [ ] P2-2 `src-tauri/crates/assistant-config/src/lib.rs`：加 `pub mod app_dirs;`
- [ ] P2-3 `git mv` 6 个实现文件到 `src-tauri/crates/assistant-config/src/app_dirs/`（M3）；**`mod.rs` 不搬走**——config 侧新建 `app_dirs/mod.rs`（模块声明 / 可见面按 M5），app 侧 `src-tauri/src/app_dirs/mod.rs` 留待 P2-10 原地改垫片
- [ ] P2-4 `crates/assistant-config/src/app_dirs/` 内 `use` 路径改写为 `crate::`（M8）
- [ ] P2-5 `crates/assistant-config/src/app_dirs/mod.rs`：模块可见性按 M5 调整
- [ ] P2-6 `src-tauri/src/cmd/storage/section.rs`：删定义、加 import（M1 / M2）
- [ ] P2-7 `src-tauri/src/cmd/storage/inventory/classify.rs`、`entries/view.rs`、`entries/eligibility.rs`、`entries/assemble.rs`：import 改路径（M2）
- [ ] P2-8 `src-tauri/src/feature_plugins/vault_plugin.rs`：5 处全限定路径改指新位置（M2）
- [ ] P2-9 `src-tauri/tests/support/fake_section.rs`、`src-tauri/tests/storage_breakdown.rs`：引用改路径；`storage_breakdown.rs` 的路径常量同步（W1）
- [ ] P2-10 `src-tauri/src/app_dirs/mod.rs`：**原地改写**为垫片（M4），不删文件、不重建；`src-tauri/src/lib.rs` 的 `pub mod app_dirs;` 保留（G4 第 5 项断言）
- [ ] P2-11 `src-tauri/crates/assistant-config/src/app_dirs/registry.rs`：删除 V22 / V24 两个测试（M9）
- [ ] P2-12 `src-tauri/tests/app_dirs_contract.rs`：迁入 V22 / V24 与 `collect_rs_files` 辅助函数，扫描根与取数路径按 M9 改写
- [ ] P2-13 `src/features/__tests__/coreBoundary.test.ts`：删除 `FEATURE_FOOTPRINT_ALLOWLIST.vault` 中指向 `src-tauri/src/app_dirs/registry.rs` 的条目；`CORE_SCAN_ROOTS` 不改（W2）
- [ ] P2-14 提交①验证：`cargo test -p assistant-config`、`cargo test -p assistant-app --test app_dirs_contract`、`--test storage_breakdown`、`--test startup_contract` 全绿；`assistant-config/tests/structure.rs` 全绿（R9）；`npm run test -- src/features/__tests__/coreBoundary.test.ts` 全绿
- [ ] P2-15 新增 `scripts/assert-app-dirs-owner.mjs`：实现 G4 的全部断言（含 N18 的字面量豁免口径）
- [ ] P2-16 `scripts/gate-core.mjs`：`GATE_CATALOG` 注册 `assert-app-dirs-owner.mjs`
- [ ] P2-17 提交②验证：G4 绿、G7 的 slim 态三件全绿、G8 三条断言全绿（A3 / A4）

---

## P3 insert 迁移（规格 §3.4 / §4.3 / §5.3 / §7 G5–G6）

依赖：P0 完成（P0-5 的站点对照表是机械改写依据）；与 P1 / P2 无依赖。合入：本批内部必须分 3 个提交——① 原地行为等价改写（`ChatInsertError` + 映射器 + 调用点，仍在命令层，测试全绿）；② 纯搬移（`git mv` + 公开面 + `lib.rs` + Cargo + 调用点路径，零语义 diff）；③ 门禁扩展（I5 / J10）。顺序不可颠倒：先改语义再搬移，搬移提交才是纯机械 diff。

- [ ] P3-1 `src-tauri/crates/assistant-agent/src/error.rs`：新增 `ChatInsertError` 与 `From<String>`（K2）
- [ ] P3-2 `src-tauri/src/cmd/mod.rs`：新增 `command_error_from_chat_insert`（K3）
- [ ] P3-3 `src-tauri/src/cmd/chat/insert.rs`：返回类型改 `ChatInsertError`，错误站点按 K3 / K4 分流（依据 P0-5 对照表）
- [ ] P3-4 `src-tauri/src/cmd/agent/mod.rs`：`insert_chat_messages` 调用点补 `.map_err(command_error_from_chat_insert)`（K7）
- [ ] P3-5 提交①验证：`cargo test -p assistant-app` 全绿；A5 的 code + 文案与 P0-5 表逐字符一致（I4）
- [ ] P3-6 `git mv src-tauri/src/cmd/chat/insert.rs src-tauri/crates/assistant-agent/src/chat_insert.rs`；公开面按 K1 调整
- [ ] P3-7 `src-tauri/crates/assistant-agent/src/lib.rs`：加 `pub mod chat_insert;`
- [ ] P3-8 `src-tauri/crates/assistant-agent/Cargo.toml`：`[dependencies]` 按 K6 补齐
- [ ] P3-9 `src-tauri/src/cmd/chat/mod.rs`：删 `mod insert` 声明（K7）
- [ ] P3-10 `src-tauri/src/cmd/agent/mod.rs`：两处调用点路径按 K7 改写
- [ ] P3-11 提交②验证：`cargo test -p assistant-agent` 全绿（含随迁的内联测试，K8）；`cargo check -p assistant-app` 通过
- [ ] P3-12 `scripts/check-cmd-thin.mjs`：扫描根与域侧词表按 G5 扩展
- [ ] P3-13 提交③验证：G5 / G6 绿；`cargo test -p assistant-app` 全绿

---

## P4 文档同步与总检（规格 §9 A7 / §7 G7 / G9）

依赖：P1 / P2 / P3 全部收口。合入：可与其他批次同一提交，也可单独提交；本批不含源码改动。

- [ ] P4-1 `docs/store/crate-architecture.md`：§4.1 / §5.2 / §5.2.1 状态改「已落地」
- [ ] P4-2 同文件：按 A7 ① 的 4 处订正 crate 计数并补 `assistant-orchestrator` 条目
- [ ] P4-3 `docs/CODE-STRUCTURE.md`：按 A7 ② 订正 crate 计数、补依赖图边、补两条职责行
- [ ] P4-4 `npm run contract:gen` 后 `npm run contract:verify` 无差异（G9）
- [ ] P4-5 `npm run docs:index -- --summary` 快照更新（G9）
- [ ] P4-6 总检：默认态 `npm run check` + `cargo test --workspace` 全绿；slim 态 G7 三件全绿（A6）
- [ ] P4-7 本规格 §2 标注为快照、不追改；本清单勾选状态与实测记录回写完成

---

## 附：P0 结论表（执行期回写）

| 项 | 实测值 | 与规格 §2 是否一致 |
|---|---|---|
| P0-1 |  |  |
| P0-2 |  |  |
| P0-3 |  |  |
| P0-4 |  |  |
| P0-5 |  |  |
| P0-6 |  |  |
| P0-7 |  |  |