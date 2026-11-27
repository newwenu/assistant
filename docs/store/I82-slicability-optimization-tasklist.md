# I82 — 可切分性优化任务清单

| 项 | 值 |
|---|---|
| 日期 | 2026-11-27 |
| 类型 | 执行台账 |
| 口径 | [I82-slicability-optimization-spec](./I82-slicability-optimization-spec.md)（冲突时以规格为准） |
| 用法 | 每阶段结束勾选并把实测数据写回本清单；未勾选项不得视为已完成 |

阶段顺序、门禁编号、验收编号一律沿用规格的编号体系（`P` / `G` / `A` / `R`）。本清单只记录「做什么、做到哪、实测多少」，不复述设计理由。

---

## P0 体检（复用既有索引，无门禁）

- [ ] P0-1 用既有索引取候选，不另做全仓扫描：`npm run docs:index -- --summary` 取域规模 → `--grep` / `--domain` 定位大文件 → 仅对候选补算非空行（CODE-INDEX 计物理行，判据用非空行）；逐项记录「职责数」与「候选动作（不动 / 切模块 / 切 crate）」
- [ ] P0-1b crate 级规模与依赖边取 `npm run probe:structure`（输出到 `temp-backup/`），与 `crate-architecture.md` 核对是否仍一致
- [ ] P0-2 补测 `zh-CN` 其余 9 个文案域的叶子键数（现有索引与脚本均无此口径，用一次性 `node -e` 现算，不新增常驻脚本），写入规格 §3.2 表（表格标为快照）
- [ ] P0-3 实测 G8 基线：`cmd/storage/**` 的 `rusqlite` 符号与 SQL 关键字字面量计数
- [ ] P0-4 实测 G9 基线：前端与 Rust 两份 locale 目录的扁平键集合差异（数量 + 抽样）
- [ ] P0-5 记录默认态 / slim 态的既有门禁基线（`check-i18n-parity` / `assert-feature-absent` / `feature-bundle-guard` / `assembly_contract`）
- [ ] P0-6 产出：P0 结论表附在本清单末尾；若结论与规格 §2 取证冲突，先改规格再开工

---

## P1 文案分域（G1 / G2 / G3 / G4 / G9）

### P1a 前端

- [ ] P1a-1 建 `src/i18n/locales/zh-CN/` 与 `en-US/` 目录，按 13 个顶级域各切一个文件，文件内容为域对象本身（S2）
- [ ] P1a-2 校验切分结果：同语言跨域扁平键唯一、键名不含 `.`、两语言域文件集合相等（G1 预检）
- [ ] P1a-3 新增 `scripts/gen-i18n-index.mjs`，产出 `src/i18n/locales/index.generated.ts`（显式 import + 字面量合并，禁止 `Record<` / `as`）
- [ ] P1a-4 `package.json` 增 `i18n:index` / `i18n:index:check`，接入 lint 或 CI 步骤
- [ ] P1a-5 改 `src/i18n/index.ts` 的 resources 来源；确认 `I18nPath` 仍为深度键联合类型（typecheck 通过即证）
- [ ] P1a-6 删除 `src/i18n/locales/zh-CN.json` / `en-US.json` 单文件
- [ ] P1a-7 改造 `scripts/check-i18n-parity.mjs` 为按域文件名配对遍历（G3）

### P1b Rust 侧

- [ ] P1b-1 `assistant-i18n/locales/{zh-CN,en-US}/` 目录化，键集合与前端一致（G9）
- [ ] P1b-2 `build.rs` 改为遍历域目录，生成 `$OUT_DIR/catalog.rs` 的 `include_str!` 清单，指纹覆盖全部域文件
- [ ] P1b-3 `src/lib.rs` 改为 `include!(concat!(env!("OUT_DIR"), "/catalog.rs"))`，移除硬编码 locale 路径（G4）
- [ ] P1b-4 校验 `ASSISTANT_I18N_CATALOG_REVISION` 在改任一域文件后变化（手改一个键 → 重编译 → 指纹变）

### P1c 门禁与验收

- [ ] P1c-1 新增 `scripts/check-i18n-structure.mjs`（G1），含「索引文件不含 `Record<` / `as `」断言（R1）
- [ ] P1c-2 新增 `scripts/check-i18n-dual-copy.mjs`（G9）
- [ ] P1c-3 A2 抽样校验：每域 ≥3 键（含插值与复数）两语言渲染结果与改造前逐字符一致
- [ ] P1c-4 A1 判定：G1–G4 / G9 全绿；`zh-CN.json` / `en-US.json` 已删除
- [ ] P1c-5 实测记录：切分后单文件最大行数 / 最大叶子键数、`i18n` 相关 chunk 体积变化

---

## P2 注册表收集（G5 / G6 / G10）

### P2a 工具注册表

- [ ] P2a-1 抽出 `src/tools/framework/defineTool.ts`（`defineTool` + `classifyKeywords`），`ToolDefinition` 增可选 `order`
- [ ] P2a-2 24 个工具各建 `src/tools/<id>/meta.ts`，默认导出 `defineTool(...)`；`id` 与目录名一致
- [ ] P2a-3 按现状数组下标回填 `order`（10/20/30…），保证工具页顺序不变
- [ ] P2a-4 `timekeeper` / `serial_debug` 工具迁到 `src/features/<id>/tool/`；`FeatureModule` 增可选 `tools`
- [ ] P2a-5 `registry.ts` 改为 glob 收集 + `(order ?? MAX, id)` 排序，删除全部 `defineTool` 字面量与静态图标 import
- [ ] P2a-6 复核 `scripts/assert-feature-absent.mjs` 的探针候选集仍覆盖迁移后的特性工具目录（R9），必要时同批更新
- [ ] P2a-7 新增 `scripts/check-tool-registry.mjs`（G5），含「`src/tools` 目录名与 `config/features.json` id 无交集」断言
- [ ] P2a-8 A4 判定：工具总数开启态 24 / 关闭态 22；工具页顺序快照一致

### P2b 设置页注册表

- [ ] P2b-1 9 个设置页各建 `src/settings/core/registry/pages/<id>.ts`，默认导出 `definePage(...)`
- [ ] P2b-2 章节定义拆到 `sections.ts`，配置槽定义拆到 `confSlots.ts`
- [ ] P2b-3 `builtinRegistry.ts` 改为 glob 收集 + 按 `order` 排序（`id` 兜底），删除 `definePage` 字面量
- [ ] P2b-4 新增 `scripts/check-settings-registry.mjs`（G6）
- [ ] P2b-5 A5 判定：9 页全部由文件提供；顺序一致；`order` 唯一

### P2c 关闭态复核

- [ ] P2c-1 G10 复核：`src/tools` / `pages` 的 glob 结果不含任何特性 id
- [ ] P2c-2 A6 双向验证：关闭 `timekeeper` / `serial_debug` 时产物无其元数据与文案；开启时功能一致
- [ ] P2c-3 记录 registry chunk 体积变化（R5，不设阈值）

---

## P3 crate 边界（G7）

### P3a 消环（模块内，不新增 crate）

- [ ] P3a-1 列出 `runtime ↔ os` 的双向引用点（`use crate::os::` / `use crate::runtime::`）清单
- [ ] P3a-2 把被两侧共享的 trait 与类型下沉 `contract/`（仅收 ≥2 使用者共享者，R10）
- [ ] P3a-3 消除双向引用：`runtime/**` 无 `use crate::os::`、`os/**` 无 `use crate::runtime::`
- [ ] P3a-4 全量测试基线通过后再进 P3b（R6）

### P3b 拆 `assistant-tool-contract`

- [ ] P3b-1 新建 `src-tauri/crates/assistant-tool-contract`，迁入 `contract/`，workspace 内部依赖为空（K1）
- [ ] P3b-2 `assistant-tools` 依赖 `assistant-tool-contract` 并 `pub use` 转发既有公开路径（K4）
- [ ] P3b-3 同步 `src-tauri/Cargo.toml` 的 `members` 与 workspace 依赖表（K5）
- [ ] P3b-4 同步 `assembly_contract` / `coreBoundary` 的路径常量（R6）

### P3c 拆 `assistant-mcp`

- [ ] P3c-1 新建 `src-tauri/crates/assistant-mcp`，迁入 `mcp/`，只依赖 `contract`（K3）
- [ ] P3c-2 `assistant-tools` 与 app 侧 `use` 路径同步；`assistant_tools::mcp::…` 保留转发或一次性改齐（K4）
- [ ] P3c-3 新增 `scripts/check-crate-boundary.mjs`（G7）：`cargo metadata` 依赖边 + 源码 `use` 边双断言

### P3d 验收与记录

- [ ] P3d-1 A7 判定：`assistant-tool-contract` 独立且零内部依赖；环消失；`cargo build` 与全部测试通过
- [ ] P3d-2 更新 `crate-architecture.md` 的 crate 数与统计（A10）
- [ ] P3d-3 实测记录：clean / 增量编译耗时前后对比（仅记录，不作验收条件）

---

## P4 命令层薄化（G8）

- [ ] P4-1 建立 `assistant-storage/src/ops/{entries,inventory,reclaim,sample}.rs`，签名为「收 `&Connection`，返回领域结构」（D2）
- [ ] P4-2 逐域把 `cmd/storage/<domain>/*.rs` 中的 SQL 与事务搬入 `ops`，**纯搬移单独提交**（I5 / R7）
- [ ] P4-3 `cmd/storage` 侧只剩：`State<DbState>` 取锁、参数校验、调 `ops`、DTO 映射、发事件（D1）
- [ ] P4-4 校验命令名 / 事件名 / DTO 形状零变化（D3），前端零改动
- [ ] P4-5 新增 `scripts/check-cmd-thin.mjs`（G8）；若 P0-3 基线非 0，先落「不新增」再收口剩余调用点
- [ ] P4-6 A8 判定：G8 全绿；存储相关测试全绿

---

## P5 持续体检（无终止点）

- [ ] P5-1 把「新增 ≥900 非空行文件即触发职责数判定」写入项目规则或 CI 提示（J8），触发源统一为 `npm run docs:index -- --summary`，不另写扫描脚本
- [ ] P5-2 每次体检结论追加到本清单「P5 体检记录」段，含日期、文件、职责数、结论

---

## P0 结论（待填）

| 项 | 结论 |
|---|---|
| ≥900 非空行候选（来源 `docs:index` 初筛 + 补算） | 待填 |
| 未统计的 9 个文案域叶子键 | 待填 |
| G8 基线（SQL / rusqlite 计数） | 待填 |
| G9 基线（前后端 locale 差异） | 待填 |
| 既有门禁基线（默认态 / slim 态） | 待填 |

## P5 体检记录（待填）

| 日期 | 文件 | 非空行 | 职责数 | 结论 |
|---|---|---|---|---|
| — | — | — | — | — |