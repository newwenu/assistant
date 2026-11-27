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

- [ ] R0-1 `src-tauri/src/app_dirs/registry.rs` 新增 `openable(root: &ManagedRoot) -> bool`：判据 `root.coverage != RootCoverage::SingleFile`，不接收登记表参数；**不新增登记字段**（INV9、X2）
- [ ] R0-2 同文件 `#[cfg(test)]` 加 3 项单测：集合锁（9 条可开 key 逐条断言 `openable == true`，4 条单文件逐条断言 `false`）；父/子同开（`attachments` 与 `attachments/derived` 各自 `true`）；伪造 `SingleFile` 负例（`ManagedRoot { coverage: RootCoverage::SingleFile, ..MANAGED_ROOTS[0] }`，结构体是 `Copy`，可直接构造）（V1–V4、INV2/INV8）
- [ ] R0-3 `src-tauri/src/cmd/storage/entries/view.rs`：`EntryView` 增 `pub open_dir: bool`；`core_view` 取 `registry::openable(root)`；`section_view` 恒 `false`；加分区条目 `open_dir == false` 单测（V5、INV3/INV7）
- [ ] R0-4 两处测试 `EntryView` 字面量补 `open_dir: false`：`src-tauri/src/cmd/storage/inventory/classify.rs::section_view()`、`src-tauri/src/cmd/storage/entries/assemble.rs` 单测 `section_entry()`（`EntryView` 全字段、无 `..Default`，漏一处 `cargo test` 编译失败）
- [ ] R0-5 `src-tauri/crates/assistant-protocol/src/storage.rs`：`StorageEntryDto` 增 `pub can_open_dir: bool`，输出字段不加 `skip_serializing_if`
- [ ] R0-6 `npm run contract:gen:protocol`（cwd = 仓库根）生成 `src/types/protocol.contract.ts`；生成文件不手改（V14）
- [ ] R0-7 `src-tauri/src/cmd/storage/entries/assemble.rs::build_entry` 填 `can_open_dir: view.open_dir`；加 `serde_json::to_value` 断言 `canOpenDir` 键恒在（V14）
- [ ] R0-8 `src/settings/pages/storage/__tests__/fixtures.ts`：`makeEntry` 补 `canOpenDir: false` 默认值（全仓唯一 `StorageEntryDto` 字面量构造点；不随 R2 推迟，否则 `typecheck` 立刻红）
- [ ] R0-9 R0 门禁：`cargo test --lib`（cwd = `src-tauri`）、`npm run typecheck`、`npm run contract:verify`、`npm test`；页面行为不变（wire 多一字段但无消费方）

---

## R1 命令与注册

- [ ] R1-1 新增 `src-tauri/src/cmd/storage/open_dir.rs`：`open_target(key: &str) -> Option<&'static ManagedRoot>`（`registry::find` + `registry::openable`，纯函数不碰磁盘）（V6–V9）
- [ ] R1-2 同文件 `probe_openable(path: &Path) -> Result<bool, String>`：`metadata` → `Ok(meta.is_dir())`；`NotFound` → `Ok(false)`；其它 IO 错误 → `Err`；**不调 `open_path`、不创建目录**（INV4/INV5、X9）
- [ ] R1-3 同文件 `#[command] open_storage_entry_dir(key: String) -> Result<bool, String>`：`spawn_blocking` 内 `open_target` → `AppDirs::resolve()` → `managed_path_of` → `probe_openable`，仅 `true` 时 `tauri_plugin_opener::open_path`；无 `AppHandle`、命令内无段字面量（INV1/INV7、D10）
- [ ] R1-4 `open_target` 单测：未登记 key → `None`（V6）；分区 key `security/vault` → `None`（V7）；`assistant.db` → `None`（V8）；可开 key → `Some` 且 `AppDirs::with_bases` 注入下 `managed_path_of` 路径等于 `segments` 展开（V9）
- [ ] R1-5 `probe_openable` 单测：不存在路径 → `Ok(false)` 且探测后仍不存在（V10）；普通文件 → `Ok(false)`（V11）；不可读路径 / 平台等价物 → `Err`（V12）
- [ ] R1-6 `src-tauri/src/cmd/storage/mod.rs`：`mod open_dir;` + `pub use open_dir::open_storage_entry_dir;`
- [ ] R1-7 `src-tauri/src/ipc.rs`：`generate_handler!` 增 `cmd::open_storage_entry_dir` 一行；core 命令不加 ACL（`opener:default` 已含）
- [ ] R1-8 R1 门禁：`cargo test --lib`（cwd = `src-tauri`）、`cargo test --test assembly_contract`（cwd = `src-tauri`）、`npm test -- commandNames`（非 `vault_` 前缀不做反向差集，单独合入可通过）

---

## R2 前端

- [ ] R2-1 `src/services/desktop/storageService.ts` 增 `openStorageEntryDir: (key: string) => invoke<boolean>("open_storage_entry_dir", { key })`
- [ ] R2-2 新增 `src/settings/pages/storage/useOpenDir.ts`：`openingKeys` + `activeRef` 单飞 + `Ok(false)` → `message.warning` 4s + `Err` → `message.error`（`errorDetailOf` 复用 `cleanupFlow.ts`）；**不维护 key 白名单**（INV11）、不触发快照刷新
- [ ] R2-3 `src/settings/pages/storage/EntryBlock.tsx`：`const openDir = useOpenDir()`，透传 `onOpenDir` / `openingKeys` 给 `EntryTable`
- [ ] R2-4 `src/settings/pages/storage/EntryTable.tsx`：props 增 `onOpenDir` / `openingKeys`；操作单元格改 `span.storage-entry-actions`（打开 + 清理）；`entry.canOpenDir === true` 才渲染打开按钮（`FolderOpenOutlined`，`openingKeys.has(row.key)` 时 `disabled`）；`canOpenDir === false` 不渲染、不留 `disabled` 分支；`entry === undefined` 保留原破折号兜底（V15、INV6/INV11）
- [ ] R2-5 同文件 `renderCleanup` 的 `kind === "none"` 分支改返回 `null`；破折号上移到组合层（`openButton === null && cleanupNode === null` 才渲染 `—`）；清理按钮 `disabled` 仍只受 `cleanupBusy` 控制（打开进行中不阻塞清理）
- [ ] R2-6 `src/settings/pages/storage/entryColumns.ts`：`ENTRY_COLUMN_WIDTHS.cleanup` 由 `minmax(88px, 0.6fr)` 改为 `minmax(104px, 0.65fr)`（`ENTRY_GRID_TEMPLATE` 自动派生）
- [ ] R2-7 `src/settings/styles/settings.css` 新增 `.storage-entry-actions`（`display: inline-flex; align-items: center; gap: 2px;`）
- [ ] R2-8 i18n 增 4 键 `open_dir_button` / `open_dir_unavailable` / `open_dir_failed` / `open_dir_failed_generic`（`settings.storage.entries` 域）。**路径按 I82 状态**：I82 P1a 未落地写 `src/i18n/locales/{zh-CN,en-US}.json`；已落地写 `src/i18n/locales/<locale>/settings.json`（V16）
- [ ] R2-9 新增 `src/settings/pages/storage/__tests__/entryOpenDir.test.ts`：① 4 键两语言齐备；② 源码结构断言打开分支以 `canOpenDir` 为条件、且无 `canOpenDir === false` 的 `disabled` 分支；③ `EntryTable.tsx` 无 core `key` 字面量（V15/V16、INV11）
- [ ] R2-10 需要按钮的既有用例显式传 `makeEntry({ canOpenDir: true })`；确认 `__tests__/lexicon.test.ts` 通过
- [ ] R2-11 R2 门禁：`npm run typecheck`、`npm test`、`npm run lint:fix`（不复查 lint）；人工真实环境点一次，断言文件管理器落点等于条目目录（V13）

---

## R3 文档收口

- [ ] R3-1 `docs/ARCHITECTURE.md` §5.2 结构树补 `tool-index/`、`tool-scratch/` 两条目录（`config_dir/` 段表述随 OQ7 独立规格落地，本期不动）
- [ ] R3-2 `docs/store/I77-tool-scratch-owner-spec.md` §9 OQ4 状态改「已落地（I81）」，删掉「只对 `RootScope::Local` 且非敏感条目开放」启发式，改为「可开集合由 I81 §3.1 判据决定」
- [ ] R3-3 回填规格 §11 已决结论与 §13 修订表，核对与实现一致（无新增待拍板项）
- [ ] R3-4 R3 门禁（人工自查，仓库无文档链接脚本）：`docs/` 内相对链接可解析、无本机绝对路径、活跃文档不指向 `docs/archived/`

---

## 验收对照

| # | 判据摘要 | 落点条目 | 状态 |
|---|---|---|---|
| V1 | 可开集合恰为 9 条 | R0-1 / R0-2 | 待验 |
| V2 | 9 条 `key` 唯一 ⇒ 落点唯一；`E1`/`E2` 各自可开 | R0-2 | 待验 |
| V3 | 4 条单文件恒不可开 | R0-2 | 待验 |
| V4 | `attachments/derived` 可开且落点为自己 | R0-2 | 待验 |
| V5 | 分区条目 `open_dir` 恒 `false` | R0-3 | 待验 |
| V6 | 未登记 key → `None`，不触盘 | R1-4 | 待验 |
| V7 | 分区 key → `None`（即使目录存在） | R1-4 | 待验 |
| V8 | 不可开 core key → `None` | R1-4 | 待验 |
| V9 | 可开 key → `Some`，路径 = `segments` 展开 | R1-4 | 待验 |
| V10 | 落点不存在 → `Ok(false)` 且不创建 | R1-5 | 待验 |
| V11 | 落点是普通文件 → `Ok(false)` | R1-5 | 待验 |
| V12 | 非 `NotFound` IO 错误 → `Err` | R1-5 | 待验 |
| V13 | 成功 → `Ok(true)` 且打开该目录 | R2-11（人工） | 待验 |
| V14 | `canOpenDir` 键恒在；生成文件无手改 | R0-5 / R0-6 / R0-7 | 待验 |
| V15 | 仅 `canOpenDir === true` 渲染；无禁用分支；无 key 白名单 | R2-4 / R2-9 | 待验 |
| V16 | 4 键两语言齐备；命令名双向差集通过 | R2-8 / R2-9 | 待验 |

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

## 实测记录（待填）

| 日期 | 批次 | 命令 / 动作 | 结果 |
|---|---|---|---|
| — | R0 | `cargo test --lib` | 待填 |
| — | R0 | `npm run typecheck` | 待填 |
| — | R0 | `npm run contract:verify` | 待填 |
| — | R1 | `cargo test --lib` | 待填 |
| — | R1 | `cargo test --test assembly_contract` | 待填 |
| — | R1 | `npm test -- commandNames` | 待填 |
| — | R2 | `npm run typecheck` / `npm test` | 待填 |
| — | R2 | 人工打开一次（条目 + 落点） | 待填 |
| — | R3 | 文档链接检查 | 待填 |