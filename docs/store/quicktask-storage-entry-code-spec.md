# 存储条目代号收敛

> 性质：轻量任务（quicktask）。单议题：把 `E*` 代号从寻址路径与 wire 载体上收回到「跨 crate 身份 + 日志文案」这一处，消除 `CoreEntry` → `E*` 字符串 → 线性回查的往返转换，以及为维持三套名字而写的映射注释。采样、对账、回收的数值与判定不变；不动构建链；无新增依赖。
> 状态：已执行
> 依据：[doc-naming-spec](./doc-naming-spec.md) §7、[tasklist-writing-spec](./tasklist-writing-spec.md)。
> 关联：I61 存储管理器规格（已归档）、I67 存储余量规格（已归档）。

---

## 0 现状事实

| 编号 | 事实 | 位置 |
|---|---|---|
| N1 | 登记表按 `E*` 字符串回查：入参是字符串，内部线性扫 `root.entry.id() == entry` | `src-tauri/src/app_dirs/registry.rs` L417-419 |
| N2 | `managed_path_of` 入参已是 `CoreEntry`，却先取 `id()` 再回查，形成一次纯往返 | `src-tauri/src/app_dirs/roots.rs` L157-161 |
| N3 | 三处调用点先取 `CoreEntry::…id()` 再回查 | `src-tauri/src/cmd/storage/sample/rows.rs` L253、`src-tauri/src/cmd/storage/sample/cache.rs` L555、`src-tauri/src/cmd/storage/mod.rs` L219 |
| N4 | 按条目 id 取视图的函数只被对账缓存使用 | `src-tauri/src/cmd/storage/entries/view.rs` L123、`src-tauri/src/cmd/storage/inventory/cache.rs` L75 |
| N5 | 样本覆写按条目 id 定位；调用点全在测试，同时覆盖 core 与分区两种身份 | `src-tauri/src/cmd/storage/entries/slot.rs` L31-42 |
| N6 | 采样超时标签与结果归位都用条目 id，标签只用于日志 | `src-tauri/src/cmd/storage/sample/collect.rs` L174-286、`src-tauri/src/cmd/storage/sample/timeout.rs` L63-99 |
| N7 | 对账节点的 wire 字段携带条目 id；前端不读取该字段，只有后端 `is_unreconciled` 回查 | `src-tauri/crates/assistant-protocol/src/storage.rs` L301-313、`src-tauri/src/cmd/storage/inventory/classify.rs` L26、`src-tauri/src/cmd/storage/inventory/subtract.rs` L94-107、`src/settings/pages/storage/residualView.ts` |
| N8 | 视图的条目 id 字段自称「对外调试标签」，清掉 N4–N7 后无生产读点 | `src-tauri/src/cmd/storage/entries/view.rs` L17-21 |
| N9 | 跨 crate 唯一性校验以 core 的 `id()` 与分区自述 `entry` 比较；这是代号唯一不可替代的用途 | `src-tauri/src/cmd/storage/section.rs` L226-235、L252 |
| N10 | ~~I93d 的 local-models 分区自述占用 `E1`/`E2`，与 core 撞号~~ | **已关闭**：I93d 已把分区条目改名为 `LM1`/`LM2`（`docs/store/I93d-local-model-storage-spec.md` §7.2），不再与 core 的 `E1`/`E2` 撞号 |

## 1 判定

| 编号 | 判定 |
|---|---|
| J1 | 代号只作跨 crate 身份、日志与 panic 文案；不作寻址键 |
| J2 | core 寻址只走枚举，混合清单寻址只走 `key`；不得先构造再解析 `E*` 字符串 |
| J3 | 对账节点只携带 `key`；wire 不出现 `E*` |
| J4 | 采样、对账、回收的数值与判定不变；本任务只换身份载体 |
| J5 | `E*` 字面量只保留在登记表声明、分区自述、分区查重与日志文案 |

## 2 决策

| 编号 | 决策 | 依据 |
|---|---|---|
| D1 | 登记表增加按枚举取登记项的入口，删除按字符串取登记项的入口 | N1–N3 |
| D2 | 视图与样本寻址统一走 `key`；样本覆写收窄为测试专用 | N4、N5 |
| D3 | 采样超时标签与结果归位改用 `key` | N6 |
| D4 | 对账节点 wire 字段由条目 id 改为 `key`，生成物随 `contract:gen` 更新 | N7、J3 |
| D5 | 删除视图的条目 id 字段 | N8 |
| D6 | 注释收敛到「跨 crate 查重 + 日志文案」两处，删除编号映射说明 | N8、J5 |
| D7 | I93d 撞号只作为已知风险记录，修正留在 I93d 自身清单 | N10 |

## 3 影响面

| 区域 | 文件 |
|---|---|
| 登记表与路径 | `src-tauri/src/app_dirs/registry.rs`、`src-tauri/src/app_dirs/roots.rs` |
| 条目视图与槽位 | `src-tauri/src/cmd/storage/entries/view.rs`、`entries/mod.rs`、`entries/slot.rs`、`entries/assemble.rs` |
| 采样 | `src-tauri/src/cmd/storage/sample/collect.rs`、`sample/timeout.rs`、`sample/cache.rs`、`sample/rows.rs` |
| 对账与回收 | `src-tauri/src/cmd/storage/inventory/classify.rs`、`inventory/mod.rs`、`inventory/subtract.rs`、`inventory/cache.rs`、`src-tauri/src/cmd/storage/mod.rs` |
| 契约与前端 | `src-tauri/crates/assistant-protocol/src/storage.rs`、`src/types/protocol.contract.ts`（生成物）、`src/settings/pages/storage/__tests__/fixtures.ts` |
| 集成测试 | `src-tauri/tests/storage_inventory.rs`、`src-tauri/tests/storage_breakdown.rs` |

## 4 清单

### B1 登记表寻址（N1–N3；D1）

- [x] B1-1 `src-tauri/src/app_dirs/registry.rs`：新增按枚举取登记项的入口，删除按 `E*` 字符串取登记项的入口。验收：`cargo check`（cwd = `src-tauri`）通过，且 `registry.rs` 内不再有字符串入口
- [x] B1-2 `src-tauri/src/app_dirs/roots.rs`：`managed_path_of` 改走枚举入口，panic 文案保留条目 id。验收：`cargo test --test storage_inventory`（cwd = `src-tauri`）通过
- [x] B1-3 `src-tauri/src/cmd/storage/sample/rows.rs`、`src-tauri/src/cmd/storage/sample/cache.rs`、`src-tauri/src/cmd/storage/mod.rs`：三处改走枚举入口。验收：三文件不再出现 `CoreEntry::…id()` 后接回查的组合
- [x] B1-4 `src-tauri/tests/storage_inventory.rs`：配置条目循环改用枚举列表。验收：该文件不再出现 `"E15"` / `"E17"` / `"E18"` 字面量

### B2 采样与对账载体（N6、N7；D3、D4）

- [x] B2-1 `src-tauri/src/cmd/storage/sample/collect.rs`、`src-tauri/src/cmd/storage/sample/timeout.rs`：超时标签与结果归位改用 `key`。验收：`src-tauri/src/cmd/storage/sample` 内不再出现视图的条目 id 读取
- [x] B2-2 `src-tauri/src/cmd/storage/sample/cache.rs`：`sample_entry` 的日志标签改用 `key`。验收：该文件不再出现视图的条目 id 读取
- [x] B2-3 `src-tauri/src/cmd/storage/inventory/classify.rs`、`src-tauri/src/cmd/storage/inventory/mod.rs`、`src-tauri/src/cmd/storage/inventory/subtract.rs`：对账节点的身份载体改用 `key`。验收：`cargo test --test storage_inventory`（cwd = `src-tauri`）通过
- [x] B2-4 `src-tauri/crates/assistant-protocol/src/storage.rs`、`src/settings/pages/storage/__tests__/fixtures.ts`、`src-tauri/tests/storage_inventory.rs`：对账节点 wire 字段改名为 `key`，执行 `npm run contract:gen` 同步 `src/types/protocol.contract.ts` 并同步断言。验收：`npm run contract:gen` 的 diff 只含该 DTO 与其生成物，`npm run typecheck` 通过

### B3 视图与样本寻址（N4、N5、N8；D2、D5）

- [x] B3-1 `src-tauri/src/cmd/storage/entries/view.rs`、`src-tauri/src/cmd/storage/entries/mod.rs`、`src-tauri/src/cmd/storage/inventory/cache.rs`：删除按条目 id 取视图的函数与导出，`is_unreconciled` 改按 `key` 回查。验收：`rg find_by_entry src-tauri` 无匹配
- [x] B3-2 `src-tauri/src/cmd/storage/entries/slot.rs`、`src-tauri/src/cmd/storage/entries/assemble.rs`、`src-tauri/src/cmd/storage/inventory/subtract.rs`：样本覆写改按 `key` 定位并收窄为测试专用，调用点改传对应 `key`。验收：`cargo test`（cwd = `src-tauri`）通过
- [x] B3-3 `src-tauri/src/cmd/storage/entries/view.rs`、`src-tauri/src/cmd/storage/inventory/classify.rs`、`src-tauri/src/cmd/storage/entries/assemble.rs`、`src-tauri/tests/storage_breakdown.rs`：删除视图的条目 id 字段及其构造与断言。验收：`rg 'view\.entry' src-tauri` 无匹配，`cargo test` 通过

### B4 注释与门禁（N8、N9；D6）

- [x] B4-1 `src-tauri/src/app_dirs/registry.rs`、`src-tauri/src/cmd/storage/entries/view.rs`、`src-tauri/src/app_dirs/roots.rs`：注释收敛为「跨 crate 分区自述查重」与「日志 / panic 文案」两处，删除编号映射说明。验收：`src-tauri/src` 内 `E*` 只出现在登记表声明、分区自述、`section.rs` 查重与日志文案
- [x] B4-2 门禁：`cargo test`（cwd = `src-tauri`）、`npm run contract:gen`、`npm run typecheck`、`npm run lint` 全绿