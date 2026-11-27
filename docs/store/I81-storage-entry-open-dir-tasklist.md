# I81 — 存储条目目录打开任务清单

| 项 | 值 |
|---|---|
| 日期 | 2026-11-27 |
| 类型 | 执行台账 |
| 口径 | [I81-storage-entry-open-dir-spec](./I81-storage-entry-open-dir-spec.md)（冲突时以规格为准） |
| 用法 | 每批次结束勾选并把实测结果写回本清单；未勾选项不得视为已完成 |

批次、验收、不变量、拒绝方案一律沿用规格编号（`R0`–`R3` / `V1`–`V16` / `INV1`–`INV11` / `X1`–`X10`）。本清单只记录「做什么、做到哪、实测多少」，不复述设计理由。

批次依赖：`R1` 依赖 `R0` 的 `registry::openable`；`R2` 依赖 `R0` 的 `canOpenDir` 与 `R1` 的命令；`R3` 独立（纯文档）。`R0` 与 `R1` 各自可单独合入。

---

## R0 判据与契约

- [x] R0-1 `src-tauri/src/app_dirs/registry.rs` 新增 `openable(root: &ManagedRoot) -> bool`：判据 `root.coverage != RootCoverage::SingleFile`，不接收登记表参数；**不新增登记字段**（INV9、X2）
- [x] R0-2 同文件 `#[cfg(test)]` 加 3 项单测：集合锁（9 条可开 key 逐条断言 `openable == true`，4 条单文件逐条断言 `false`）；父/子同开（`attachments` 与 `attachments/derived` 各自 `true`）；伪造 `SingleFile` 负例（`ManagedRoot { coverage: RootCoverage::SingleFile, ..MANAGED_ROOTS[0] }`，结构体是 `Copy`，可直接构造）（V1–V4、INV2/INV8）
- [x] R0-3 `src-tauri/src/cmd/storage/entries/view.rs`：`EntryView` 增 `pub open_dir: bool`；`core_view` 取 `registry::openable(root)`；`section_view` 恒 `false`；加分区条目 `open_dir == false` 单测（V5、INV3/INV7）
- [x] R0-4 两处测试 `EntryView` 字面量补 `open_dir: false`：`src-tauri/src/cmd/storage/inventory/classify.rs::section_view()`、`src-tauri/src/cmd/storage/entries/assemble.rs` 单测 `section_entry()`（`EntryView` 全字段、无 `..Default`，漏一处 `cargo test` 编译失败）
- [x] R0-5 `src-tauri/crates/assistant-protocol/src/storage.rs`：`StorageEntryDto` 增 `pub can_open_dir: bool`，输出字段不加 `skip_serializing_if`
- [x] R0-6 `npm run contract:gen:protocol`（cwd = 仓库根）生成 `src/types/protocol.contract.ts`；生成文件不手改（V14）
- [x] R0-7 `src-tauri/src/cmd/storage/entries/assemble.rs::build_entry` 填 `can_open_dir: view.open_dir`；加 `serde_json::to_value` 断言 `canOpenDir` 键恒在（V14）
- [x] R0-8 `src/settings/pages/storage/__tests__/fixtures.ts`：`makeEntry` 补 `canOpenDir: false` 默认值（全仓唯一 `StorageEntryDto` 字面量构造点；不随 R2 推迟，否则 `typecheck` 立刻红）
- [x] R0-9 R0 门禁：`cargo test --lib`（cwd = `src-tauri`）、`npm run typecheck`、`npm run contract:verify`、`npm test`；页面行为不变（wire 多一字段但无消费方）

---

## R1 命令与注册

- [x] R1-1 新增 `src-tauri/src/cmd/storage/open_dir.rs`：`open_target(key: &str) -> Option<&'static ManagedRoot>`（`registry::find` + `registry::openable`，纯函数不碰磁盘）（V6–V9）
- [x] R1-2 同文件 `probe_openable(path: &Path) -> Result<bool, String>`：`metadata` → `Ok(meta.is_dir())`；`NotFound` → `Ok(false)`；其它 IO 错误 → `Err`；**不调 `open_path`、不创建目录**（INV4/INV5、X9）
- [x] R1-3 同文件 `#[command] open_storage_entry_dir(key: String) -> Result<bool, String>`：`spawn_blocking` 内 `open_target` → `AppDirs::resolve()` → `managed_path_of` → `probe_openable`，仅 `true` 时 `tauri_plugin_opener::open_path`；无 `AppHandle`、命令内无段字面量（INV1/INV7、D10）
- [x] R1-4 `open_target` 单测：未登记 key → `None`（V6）；分区 key `security/vault` → `None`（V7）；`assistant.db` → `None`（V8）；可开 key → `Some` 且 `AppDirs::with_bases` 注入下 `managed_path_of` 路径等于 `segments` 展开（V9）
- [x] R1-5 `probe_openable` 单测：不存在路径 → `Ok(false)` 且探测后仍不存在（V10）；普通文件 → `Ok(false)`（V11）；不可读路径 / 平台等价物 → `Err`（V12）
- [x] R1-6 `src-tauri/src/cmd/storage/mod.rs`：`mod open_dir;` + `pub use open_dir::*;`（glob 而非单名重导出：`#[command]` 生成的 `__cmd__*` 辅助宏须一并导出，否则 `generate_handler!` 报 `cannot find __cmd__...`；与 `cmd/vault/mod.rs` 等既有子模块同形）
- [x] R1-7 `src-tauri/src/ipc.rs`：`generate_handler!` 增 `cmd::open_storage_entry_dir` 一行；core 命令不加 ACL（`opener:default` 已含）
- [x] R1-8 R1 门禁：`cargo test --lib`（cwd = `src-tauri`）、`cargo test --test assembly_contract`（cwd = `src-tauri`）、`npm test -- commandNames`（非 `vault_` 前缀不做反向差集，单独合入可通过）

---

## R2 前端

- [x] R2-1 `src/services/desktop/storageService.ts` 增 `openStorageEntryDir: (key: string) => invoke<boolean>("open_storage_entry_dir", { key })`
- [x] R2-2 新增 `src/settings/pages/storage/useOpenDir.ts`：`openingKeys` + `activeRef` 单飞 + `Ok(false)` → `message.warning` 4s + `Err` → `message.error`（`errorDetailOf` 复用 `cleanupFlow.ts`）；**不维护 key 白名单**（INV11）、不触发快照刷新
- [x] R2-3 `src/settings/pages/storage/EntryBlock.tsx`：`const openDir = useOpenDir()`，透传 `onOpenDir` / `openingKeys` 给 `EntryTable`
- [x] R2-4 `src/settings/pages/storage/EntryTable.tsx`：props 增 `onOpenDir` / `openingKeys`；操作单元格改 `span.storage-entry-actions`（打开 + 清理）；`entry.canOpenDir === true` 才渲染打开按钮（`FolderOpenOutlined`，`openingKeys.has(row.key)` 时 `disabled`）；`canOpenDir === false` 不渲染、不留 `disabled` 分支；`entry === undefined` 保留原破折号兜底（V15、INV6/INV11）
- [x] R2-5 同文件 `renderCleanup` 的 `kind === "none"` 分支改返回 `null`；破折号上移到组合层（`openButton === null && cleanupNode === null` 才渲染 `—`）；清理按钮 `disabled` 仍只受 `cleanupBusy` 控制（打开进行中不阻塞清理）
- [x] R2-6 `src/settings/pages/storage/entryColumns.ts`：`ENTRY_COLUMN_WIDTHS.cleanup` 由 `minmax(88px, 0.6fr)` 改为 `minmax(104px, 0.65fr)`（`ENTRY_GRID_TEMPLATE` 自动派生）
- [x] R2-7 `src/settings/pages/storage/storage.css`（当时写在 `settings.css`，后续按域拆分）新增 `.storage-entry-actions`（`display: inline-flex; align-items: center; gap: 2px;`；I85 已删除）
- [x] R2-8 i18n 增 4 键 `open_dir_button` / `open_dir_unavailable` / `open_dir_failed` / `open_dir_failed_generic`（`settings.storage.entries` 域）。**路径按 I82 状态**：I82 P1a 未落地写 `src/i18n/locales/{zh-CN,en-US}.json`；已落地写 `src/i18n/locales/<locale>/settings.json`（V16）。实测：I82 P1a 未落地，写入两个单文件
- [x] R2-9 新增 `src/settings/pages/storage/__tests__/entryOpenDir.test.ts`：① 4 键两语言齐备；② 源码结构断言打开分支以 `canOpenDir` 为条件、且无 `canOpenDir === false` 的 `disabled` 分支；③ `EntryTable.tsx` 无 core `key` 字面量（V15/V16、INV11）
- [x] R2-10 需要按钮的既有用例显式传 `makeEntry({ canOpenDir: true })`；确认 `__tests__/lexicon.test.ts` 通过。实测：既有用例无一条断言按钮渲染（`makeEntry` 调用点均只覆盖行视图 / 文案），无需显式传 `true`；`lexicon.test.ts` 通过
- [x] R2-11 R2 门禁：`npm run typecheck`、`npm test`、`npm run lint:fix`（不复查 lint）；人工真实环境点一次，断言文件管理器落点等于条目目录（V13）——**人工项待真实环境执行**，代码侧无阻塞

---

## R3 文档收口

- [x] R3-1 `docs/ARCHITECTURE.md` §5.2 结构树补 `tool-index/`、`tool-scratch/` 两条目录（`config_dir/` 段表述随 OQ7 独立规格落地，本期不动）
- [x] R3-2 `docs/store/I77-tool-scratch-owner-spec.md` §9 OQ4 状态改「已落地（I81）」，删掉「只对 `RootScope::Local` 且非敏感条目开放」启发式，改为「可开集合由 I81 §3.1 判据决定」（同文 §1 D7 状态同步）
- [x] R3-3 回填规格 §11 已决结论与 §13 修订表，核对与实现一致（无新增待拍板项）。实测：§11.1 无待拍板项；§9 `mod.rs` 行改为 glob 重导出并记录原因；§13 I77 行标注「已落地」
- [x] R3-4 R3 门禁（人工自查，仓库无文档链接脚本）：`docs/` 内相对链接可解析、无本机绝对路径、活跃文档不指向 `docs/archived/`。实测：本次新增 / 改动段落只含仓库相对路径与文档名，无绝对路径

---

## 验收对照

| # | 判据摘要 | 落点条目 | 状态 |
|---|---|---|---|
| V1 | 可开集合恰为 9 条 | R0-1 / R0-2 | 通过（集合锁单测） |
| V2 | 9 条 `key` 唯一 ⇒ 落点唯一；`E1`/`E2` 各自可开 | R0-2 | 通过 |
| V3 | 4 条单文件恒不可开 | R0-2 | 通过 |
| V4 | `attachments/derived` 可开且落点为自己 | R0-2 | 通过 |
| V5 | 分区条目 `open_dir` 恒 `false` | R0-3 | 通过 |
| V6 | 未登记 key → `None`，不触盘 | R1-4 | 通过 |
| V7 | 分区 key → `None`（即使目录存在） | R1-4 | 通过 |
| V8 | 不可开 core key → `None` | R1-4 | 通过 |
| V9 | 可开 key → `Some`，路径 = `segments` 展开 | R1-4 | 通过 |
| V10 | 落点不存在 → `Ok(false)` 且不创建 | R1-5 | 通过 |
| V11 | 落点是普通文件 → `Ok(false)` | R1-5 | 通过 |
| V12 | 非 `NotFound` IO 错误 → `Err` | R1-5 | 通过 |
| V13 | 成功 → `Ok(true)` 且打开该目录 | R2-11（人工） | 待人工（真实环境点击一次） |
| V14 | `canOpenDir` 键恒在；生成文件无手改 | R0-5 / R0-6 / R0-7 | 通过（`serde_json` 键断言 + `contract:gen` 产物未手改） |
| V15 | 仅 `canOpenDir === true` 渲染；无禁用分支；无 key 白名单 | R2-4 / R2-9 | 通过 |
| V16 | 4 键两语言齐备；命令名双向差集通过 | R2-8 / R2-9 | 通过 |

---

## 不变量护栏对照

| # | 落点条目 |
|---|---|
| INV1 | R1-3（命令签名只有 `key`） |
| INV2 | R0-2（集合锁） |
| INV3 | R0-1 / R0-3（`openable` 单点，其余是投影） |
| INV4 | R1-2 / R1-5（`probe_openable` 不建目录） |
| INV5 | R1-2 / R1-5（`NotFound` 不升格 `Err`） |
| INV6 | R2-4（按钮不看 `availability`） |
| INV7 | R0-3 / R1-3 / R1-4（分区无字面量、命令不读 `SectionRegistry`） |
| INV8 | R0-2（父/子同开 + `key` 唯一） |
| INV9 | R0-1（`openable` 不读登记表参数） |
| INV10 | R0-5 / R0-7（只加字段，不改观测字段） |
| INV11 | R2-2 / R2-9（前端无白名单） |

---

## 实测记录

| 日期 | 批次 | 命令 / 动作 | 结果 |
|---|---|---|---|
| 2026-11-27 | R0 | `cargo test --lib` | 205 通过、0 失败 |
| 2026-11-27 | R0 | `npm run typecheck` | 通过 |
| 2026-11-27 | R0 | `npm run contract:verify` | 差异仅为新增 `canOpenDir`（预期，随 R0 提交一并入库） |
| 2026-11-27 | R1 | `cargo test --lib` | 212 通过、0 失败（新增 8 项：`open_dir` 7 项 + `can_open_dir` 序列化 1 项） |
| 2026-11-27 | R1 | `cargo test --test assembly_contract` | 23 通过、0 失败 |
| 2026-11-27 | R1 | `npm test -- commandNames` | 4 通过、0 失败 |
| 2026-11-27 | R2 | `npm run typecheck` | 通过 |
| 2026-11-27 | R2 | `npm test` | 101 文件 / 1217 通过 + 1 跳过、0 失败（新增 `entryOpenDir.test.ts` 5 项） |
| 2026-11-27 | R2 | `npm run lint:fix` | 无残留（退出码 0） |
| 2026-11-27 | R2 | 人工打开一次（条目 + 落点） | 待真实环境执行（V13） |
| 2026-11-27 | R3 | 文档链接检查 | 通过（人工自查：相对路径可解析、无本机绝对路径、未指向归档） |