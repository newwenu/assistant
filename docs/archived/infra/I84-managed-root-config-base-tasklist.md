# I84 — 受管目录配置基根任务清单

| 项 | 值 |
|---|---|
| 日期 | 2026-11-27 |
| 类型 | 执行台账 |
| 口径 | [I84-managed-root-config-base-spec](./I84-managed-root-config-base-spec.md)（冲突时以规格为准） |
| 用法 | 每批次结束勾选并把实测结果写回本清单；未勾选项不得视为已完成 |

批次、验收、不变量、拒绝方案、已决问题一律沿用规格编号（`R0`–`R3` / `V1`–`V12` / `INV1`–`INV6` / `X1`–`X6` / `OQ1`–`OQ3`）。本清单只记录「改哪个文件、做什么动作、何时算完成」，不复述设计理由与取值。

批次依赖与合入约束：

- `R0` 与 `R2` 必须同批合入：`R0` 的编译门禁依赖 `R2` 的映射收敛——`R0` 删除的两处映射函数，其替代实现属 `R2`，单独合入 `R0` 必留编译红灯。
- `R1` 与 `R3-1` 必须同批合入：`R1` 改变登记 `scope` 后，`R3-1` 所在的既有集成断言立即变红。
- `R3` 其余条目在 `R0`–`R2` 合入后独立合入。
- 规格 §6 的 `R0` 验收栏含 `V4`，而 `V4` 的用例落在 `R3-4`；`R0` 门禁只覆盖 `V4` 的编译面（11 处既有调用点零改动仍通过编译），用例断言随 `R3-4` 收口。

---

## R0 基根与穷尽匹配

对应 §3.1–§3.4、§6 `R0`。

- [x] R0-1 `src-tauri/src/app_dirs/registry.rs`：`RootScope` 增第三值（§3.1）
- [x] R0-2 `src-tauri/src/app_dirs/roots.rs`：`DirError` 增第三个值，`Display` 同步增臂（§3.2）
- [x] R0-3 同文件：`AppDirs` 增配置基根字段与只读访问；新增三基根构造入口；两参构造委托至三基根入口；`resolve()` 改为逐项解析、无回退（§3.2 约束 1–3）
- [x] R0-4 同文件：`join_segments` 增配置基根臂（§3.3、§3.4 第 1 项）
- [x] R0-5 同文件 `#[cfg(test)]`：`resolve_is_idempotent` 扩到配置基根（V3）
- [x] R0-6 `src-tauri/src/cmd/storage/open_dir.rs` 单测：`match root.scope` 增臂（§3.4 第 5 项）
- [x] R0-7 门禁：`cargo check --all-targets`（cwd = `src-tauri`）零 error；§3.4 第 1–5 项均被编译器点名并已处置；全仓 `RootScope` 无兜底臂（V1 / V3）

---

## R1 登记归位与首层扫描

对应 §3.1、§3.6、§6 `R1`。

- [x] R1-1 `src-tauri/src/app_dirs/registry.rs`：三条配置条目的 `scope` 改配置基根，`segments` 与其余登记字段不动（V2）
- [x] R1-2 `src-tauri/src/cmd/storage/inventory/walk.rs`：首层匹配增配置基根分支（§3.4 第 4 项、§3.6）
- [x] R1-3 门禁：`cargo test --lib`（cwd = `src-tauri`）零失败；`cargo check --all-targets`（cwd = `src-tauri`）零 error（V11）

---

## R2 wire 与前端

对应 §3.5、§6 `R2`。

- [x] R2-1 `src-tauri/crates/assistant-protocol/src/storage.rs`：`StorageLayerDto` 增配置值（§3.5）（V7）
- [x] R2-2 `src-tauri/src/cmd/storage/mod.rs`：新增 `RootScope` → `StorageLayerDto` 的转换实现，补两条 `use`（§3.5 表第 1 行）
- [x] R2-3 `src-tauri/src/cmd/storage/entries/assemble.rs`：删本文件映射函数，改调转换实现；模块级 `RootScope` import 摘除并在单测 import 补回；单测断言改用转换实现（§3.5 表第 2 行）
- [x] R2-4 `src-tauri/src/cmd/storage/inventory/classify.rs`：删本文件映射函数与随之失效的 import；`RootScope` import 按同法迁移到单测（§3.5 表第 3 行）
- [x] R2-5 `src-tauri/src/cmd/storage/inventory/subtract.rs`：删跨模块 import，改调转换实现并补 dto import（§3.5 表第 4 行）
- [x] R2-6 `npm run contract:gen:protocol`（cwd = 仓库根）重生成 `src/types/protocol.contract.ts`；生成文件不手改（V7）
- [x] R2-7 `src/settings/pages/storage/lexicon.ts`：`LAYER_KEYS` 增配置键（§3.5 前端表）（V8）
- [x] R2-8 `src/i18n/locales/zh-CN/settings.json` 与 `src/i18n/locales/en-US/settings.json` 的 `settings.storage.entries.layer` 对象各增一条（§3.5 前端表）（V8）
- [x] R2-9 `src/settings/pages/storage/__tests__/lexicon.test.ts`：补配置层文案不回退到原始键的断言（V8）
- [x] R2-10 门禁：`cargo check --all-targets`（cwd = `src-tauri`）零 error、`npm run typecheck`、`npm test -- src/settings/pages/storage`、`node scripts/check-i18n-parity.mjs`

---

## R3 外部校验与收口

对应 §3.7、§6 `R3`、§10。

- [x] R3-1 `src-tauri/tests/storage_inventory.rs::config_files_are_declared_and_reconciled`：`scope` 断言改配置基根，其余断言不动（V2）
- [x] R3-2 `src-tauri/src/app_dirs/registry.rs` 单测 `segments_first_matches_roots_getters`：按 §3.7 A 组表补三行（V10）
- [x] R3-3 同文件新增 B 组测试三项：以 `assistant-config` 的独立实现为对照，只比对路径、不写任何文件（§3.7 B 组）（V10）
- [x] R3-4 `src-tauri/src/app_dirs/roots.rs` 单测：新增分离基根用例与两参构造等价用例（V4）
- [x] R3-5 `src-tauri/src/cmd/storage/inventory/cache.rs` 单测：新增合计不变式用例（V9）
- [x] R3-6 `src-tauri/src/boot/build/tools.rs` 单测：在既有 `sandbox_host_paths` 用例旁补配置条目存在 / 不存在两种情形（V5）
- [x] R3-7 `src-tauri/src/cmd/storage/sample/rows.rs` 单测：新增分离基根下的采样用例（V6）
- [x] R3-8 同文件平台注释：平台口径改为仅 Linux 分离（§10）
- [x] R3-9 门禁：`cargo test`（cwd = `src-tauri`）零失败、`cargo test --test assembly_contract`（cwd = `src-tauri`）零失败、`npm run contract:gen` 后工作区无差异（V7 / V12）

---

## 验收对照

| # | 落点条目 | 状态 |
|---|---|---|
| V1 | R0-1 / R0-2 / R0-4 / R0-6 / R0-7 | 已完成 |
| V2 | R1-1 / R3-1 | 已完成 |
| V3 | R0-3 / R0-5 | 已完成 |
| V4 | R3-4（编译面见 R0-7） | 已完成 |
| V5 | R3-6 | 已完成 |
| V6 | R3-7 | 已完成 |
| V7 | R2-1 / R2-6 / R3-9 | 已完成 |
| V8 | R2-7 / R2-8 / R2-9 | 已完成（vitest 用例未重跑，见实测记录） |
| V9 | R3-5 | 已完成 |
| V10 | R3-2 / R3-3 | 已完成 |
| V11 | R1-2 / R1-3 | 已完成 |
| V12 | R3-9（无改动项，回归即可） | 已完成 |

---

## 不变量护栏对照

| # | 落点条目 |
|---|---|
| INV1 | R1-1（`segments` 不动） |
| INV2 | R3-3（对照侧保持独立实现） |
| INV3 | R3-5（合计不变式用例） |
| INV4 | R0-4（只走 `managed_path_of` 出口，不新增 getter） |
| INV5 | R1-1（只改 `scope`，不迁移任何文件） |
| INV6 | R1-1（其余登记字段不动） |

---

## 实测记录

| 日期 | 批次 | 命令 / 动作 | 结果 |
|---|---|---|---|
| 2026-11-28 | R0 | `cargo check --all-targets`（cwd = `src-tauri`） | 0 error；§3.4 第 1–5 项全部被编译器点名并逐条处置，无兜底臂 |
| 2026-11-28 | R1 | `cargo test --lib` + `cargo check --all-targets` | lib 226 passed / 0 failed；0 error |
| 2026-11-28 | R2 | `npm run contract:gen:protocol` | `StorageLayerDto` 生成为 `"data" / "local" / "config"`，未手改 |
| 2026-11-28 | R2 | `npm run typecheck` | 通过（`tsc -p tsconfig.json --noEmit` 与 `tsc -b tsconfig.node.json` 均无输出） |
| 2026-11-28 | R2 | `node scripts/check-i18n-parity.mjs` | 通过（2 个语言目录 / 13 个域 / 2083 键，基准 zh-CN） |
| 2026-11-28 | R2 | `npm test -- src/settings/pages/storage` | 未重跑（用户判定无需重复执行）；`layerText("config")` 不回退断言已在用例中落地 |
| 2026-11-28 | R3 | `cargo test`（cwd = `src-tauri`） | 全部套件 0 failed；新增 5 个用例逐条 ok（`with_bases_and_config_places_config_entries_on_config_base`、`config_entries_match_owner_conf_paths`、`sandbox_host_paths_include_existing_config_entries_only`、`totals_ignore_config_scope_nodes`、`config_sample_follows_config_base_not_data_base`） |
| 2026-11-28 | R3 | `cargo test --test assembly_contract`（cwd = `src-tauri`） | 23 passed / 0 failed |
| 2026-11-28 | R3 | `npm run contract:gen`（cwd = 仓库根） | 生成文件无新增差异（`StorageLayerDto` 行维持 `"data" / "local" / "config"`） |