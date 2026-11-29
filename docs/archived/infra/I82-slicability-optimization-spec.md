# I82 — 可切分性优化规格

| 项 | 值 |
|---|---|
| 日期 | 2026-11-27 |
| 类型 | 设计规格（机制与契约） |
| 关联 | [CODE-SPLIT-PRINCIPLE](../../principle/CODE-SPLIT-PRINCIPLE.md)（拆分唯一判据）、[crate-architecture](../../store/crate-architecture.md)（规模与依赖现状）、[compile-time-attribution](../../store/compile-time-attribution.md)（编译耗时归属实测）、[feature-gating-spec](../../store/feature-gating-spec.md)（特性门控与关闭态验证）、I75-startup-layering-spec（已归档）（同系列格式范式）、[doc-naming-spec](../../store/doc-naming-spec.md) |
| 一句话 | 把「代码多了就不好分头改」收敛成四个可断言的边界：文案按域切文件、注册表按目录收集、crate 按依赖面切、命令层只做转发 |

编号前缀约定：`N` 现状、`J` 判定、`S` 文案结构契约、`C` 注册表契约、`K` crate 契约、`D` 命令层契约、`F` 前端改动、`G` 门禁、`I` 不变式、`A` 验收、`X` 不做、`R` 风险、`P` 阶段。前缀互不重叠，正文内引用不再歧义。`P` 序号仅用于本文档内部排序，不等同于全库实施阶段编号。

---

## 0 判定

本规格要拍板的内容。未列入此表的取舍由实施者按 [CODE-SPLIT-PRINCIPLE](../../principle/CODE-SPLIT-PRINCIPLE.md) §1 判据自行定档。

| 编号 | 判定 | 依据 |
|---|---|---|
| J1 | 拆分的验收指标是三条：**变化原因隔离**（一个文件只对应一个需求方向）、**边界由编译器强制**（越界即编译失败，而非靠注释）、**依赖闭包可裁剪**（关闭某能力时其专属依赖从依赖图消失）。行数只作初筛，不作验收 | CODE-SPLIT-PRINCIPLE §1/§2；行数达标但职责仍混杂的文件不算完成 |
| J2 | i18n 按**顶级域**切文件，一个域一个文件；文件内容是该域对象本身，**禁止扁平化成点分键** | 扁平化会让 `assert-feature-absent` 的点分键探针在关闭态产物里命中所有特性键，把门禁直接打红（N6） |
| J3 | 前端 i18n 的域聚合走**生成的静态索引**（显式 `import` + 字面量合并），不用 `import.meta.glob` | `glob` 的返回类型是 `Record<string, unknown>`，会让 `I18nPath` 退化为 `string`，等于删掉全仓文案的类型检查（项目规则禁止 `Record<string, unknown>` 中转） |
| J4 | 注册表自动收集只覆盖**核心**工具与设置页；特性工具、特性设置页由 `FeatureModule` 提供，不进 glob 根 | 特性代码一旦落进 core 的 glob 根，关闭态产物必然带上它的文案与符号，`feature-bundle-guard` 与 `assert-feature-absent` 同时红（N9 的 `aggregate` 已是正确范式） |
| J5 | `assistant-tools` 先**消环**再谈拆 crate：`runtime` 与 `os` 今日互相引用，直接按目录拆 crate 会把模块环升级为 crate 环 | CODE-SPLIT-PRINCIPLE §6：出现 `A → B` 与 `B → A` 即说明归属错了，此时加 crate 只是把错误固化 |
| J6 | ~~本规格只拆出两个 crate：`assistant-tool-contract`（零内部依赖）与 `assistant-mcp`（能力独立）~~ **（P3a 后复审，见 J6′）** | 拆 crate 自身编译收益近零（workspace 自身仅占 6.5%，N12）；`runtime` 与 `os` 有真实双向调用，拆开无依赖裁剪收益却引入 crate 环 |
| J6′ | **本规格最终不拆任何 crate**：P3a 消环即为 P3 的终态，`contract` 与 `mcp` 均保留在 `assistant-tools` 内、用模块边界隔离。两个候选都不满足 crate 内再拆口径——① 按「拆出后」计数均只有 1 个消费者（`contract` 的 app 侧消费经 `tools` 转发；`mcp` 拆后新增的唯一消费者是 `dto_bridge` 反向引用，属「拆出后引入新反向边」）；③ 均无依赖裁剪收益（`contract` 所需 `serde` / `serde_json` / `async-trait` / `tokio-util`、`mcp` 的 `sha2` / `hex` 本就在 `assistant-tools` 依赖面内）。拆出净效果为「crate 数 +1、编译单元 +1、公开面 +41 类型」 | 判据见 [crate-architecture.md](../../store/crate-architecture.md) §5 / §5.1；P3a 已把「不得反向依赖」由 grep 约定提升为模块内事实，P3b/P3c 的增量收益只剩 Cargo 依赖图强制，成本高于收益 |
| J7 | `cmd/storage` 下沉的落点是 `assistant-storage` 的 `ops` 模块（收 `&Connection`），**不新建中间服务层 crate** | `assistant-storage` 已有 `conversations/ops.rs` 同形范式；再加一层只增加一跳调用，与 CODE-SPLIT-PRINCIPLE §5「cmd 只做校验 + 调 domain + 发事件」不符 |
| J8 | 大文件体检是**持续过程**而非一次性任务：每次新增 ≥900 非空行的文件即触发一次职责数判定；触发源统一为 `npm run docs:index -- --summary`（现生成、不入库，不会过期），不另写扫描脚本 | CODE-SPLIT-PRINCIPLE §2 只给初筛档位；凭印象挑文件拆，必然拆错对象 |
| J9 | 生成物一律走脚本 + `git diff --exit-code` 新鲜度断言，不引入第二条构建链 | 与既有 `contract:gen` / `contract:verify` 同机制；I75 §6.2 已确立该范式 |
| J10 | 全部改动不得改变关闭态产物断言、slim 态 CI 流程与双语对齐门禁的判定口径 | [feature-gating-spec](../../store/feature-gating-spec.md) 是既有硬约束；本规格只允许**扩展**门禁覆盖范围，不允许放宽 |

---

## 1 定位与范围

### 1.1 本规格管什么

- 文案资源的**物理切分**与聚合方式（前端 + Rust 两侧）。
- 两处手写中心注册表（工具、设置页）改为**目录收集**，以及特性条目的正确归口。
- `assistant-tools` 的**环消除**与 crate 边界划分。
- `cmd/storage` 的业务逻辑下沉落点与「命令层薄」的判定方式。
- 上述四项对应的结构门禁、验收与阶段顺序。

### 1.2 本规格不管什么

- 具体某个函数的性能或语义改写；本规格的改动以**机械搬移**为主，语义改写必须单独提交。
- 新增业务功能；任何方向都不以「顺手重构」为理由扩大范围。
- `assistant-agent` / `assistant-providers` 的 crate 结构（规模大，但与「难分头改」无直接因果，等实测数据再说，见 X8）。
- 前端 UI 视觉与交互。

### 1.3 与既有文档的关系

`crate-architecture.md` 是**现状快照**，`compile-time-attribution.md` 是**实测结论**，两者都不修改。本规格引用其数据作设计输入，此后以本规格为唯一执行口径。拆分判据一律回指 CODE-SPLIT-PRINCIPLE，不复述条款。

取数工具不重复实现：`CODE-STRUCTURE.md` 承载语义层（分层 / 边界 / 改动路由），`CODE-INDEX.md` 是现生成的逐文件事实（不入库），crate 级规模与依赖边由 `npm run probe:structure` 产出。本规格的 P0 / P5 体检只读这三处 + 必要的补算，不新增扫描脚本。

---

## 2 现状取证

以下为撰写本规格时逐条核对代码得到的事实，作为设计输入。行数为**非空行**口径（含注释与内联测试），是某一时点快照，允许偏差。

规模类数据一律复用既有工具，不另做全仓扫描：逐文件事实取 `npm run docs:index`（`scripts/structure-index.mjs` 现生成 `docs/CODE-INDEX.md`，不入库、不会过期，支持 `--summary` / `--grep` / `--domain`），crate 级规模与依赖边取 `npm run probe:structure`（`scripts/probe-structure.mjs`）。注意口径差异：CODE-INDEX 计**物理行**，本文与 CODE-SPLIT-PRINCIPLE §2 计**非空行**，两者不可直接比较，候选文件需补算一次。

| 编号 | 事实 | 位置 |
|---|---|---|
| N1 | `zh-CN.json` 2,735 行 / 83,427 字节，13 个顶级域 / 2,082 个叶子键（P0 实测，逐域见 §3.2） | `src/i18n/locales/zh-CN.json` |
| N2 | `en-US.json` 2,762 行 / 117,718 字节，13 个顶级域 / 2,082 个叶子键，与 zh-CN 键集完全对齐（`check-i18n-parity` 现全绿）；两文件是全仓最易冲突的单文件 | `src/i18n/locales/en-US.json` |
| N3 | 前端 `i18n.init` 静态 `import` 两份 JSON，并把 `I18nPath` 由 `typeof zhCN` 的深度键联合类型推导 | `src/i18n/index.ts` |
| N4 | Rust 侧 `include_str!` 嵌入两份 JSON，`build.rs` 对两文件逐字节算 FNV 指纹写入 `ASSISTANT_I18N_CATALOG_REVISION` | `src-tauri/crates/assistant-i18n/src/lib.rs`、`build.rs` |
| N5 | `check-i18n-parity.mjs` 以 zh-CN 为基准，逐文件比对键集、占位符与空文案；它假定「一个 locale 一个文件」 | `scripts/check-i18n-parity.mjs` |
| N6 | `assert-feature-absent.mjs` 从特性源码目录提取 i18n **点分键**字符串，校验关闭态产物里不出现；该机制成立的前提是「点分键不以整串形式落盘」——嵌套 JSON 满足，扁平 JSON 不满足 | `scripts/assert-feature-absent.mjs` |
| N7 | 工具注册表 374 行 / 345 非空：24 个 `defineTool` 硬编码、24 个静态 antd 图标 `import`、24 个 `lazyWithRecovery(() => import(...))`；`timekeeper` / `serial_debug` 工具用 `__TIMEKEEPER_ENABLED__` / `__SERIAL_DEBUG_ENABLED__` 编译期常量分支注册 | `src/tools/framework/registry.ts` |
| N8 | 设置页注册表 305 行 / 274 非空：9 个 `definePage` 硬编码 + 章节定义 + `defineConfSlot`；页面组件分散在 `src/settings/{pages,overview,provider,mcp}` 四处 | `src/settings/core/registry/builtinRegistry.ts` |
| N9 | 特性聚合已是正确范式：`loadFeatures()` 按 `__VAULT_ENABLED__` / `__TIMEKEEPER_ENABLED__` / `__SERIAL_DEBUG_ENABLED__` 条件 `import`，再 `aggregate` 合并路由、侧边栏、配置槽 | `src/features/registry.ts` |
| N10 | `assistant-tools` 17,499 非空行 / 97 文件（`src/`），22 个第三方直接依赖，5 个子模块 `contract` / `mcp` / `os` / `runtime` / `sandbox`；`runtime` 引用 `os`、`os` 引用 `runtime`，`mcp` 无内部引用 | `src-tauri/crates/assistant-tools/`、`crate-architecture.md` 的 crate 规模表 |
| N11 | `cmd/storage` 6,064 非空行 / 29 文件（P0 实测），`mod.rs` 213 行，已按 `entries` / `inventory` / `reclaim` / `sample` 四域切分；但**原始 SQL 只剩一处**：`ledger.rs` 的 1 个 `.prepare(` + 1 个 `.query_map(`（跨 `attachment_refs` / `conversations` 的 LEFT JOIN），其余 28 个文件已是纯计算（清单遍历、采样缓存、条目装配），只调 `assistant_storage::*` | `src-tauri/src/cmd/storage/` |
| N12 | 编译耗时归属：workspace 自身 13 crate 合计 71.2s（6.5%），第三方 93.5%；vault 三件套整体关闭可省 48 包 / 78.2s / 7.2%，wall 收益 5~15s | `compile-time-attribution.md` |
| N13 | `ipc.rs` 114 行 / 112 非空，`generate_handler!` 集中注册且**无任何 `#[cfg]`**；`assembly_contract.rs` 对此有硬断言 | `src-tauri/src/ipc.rs` |
| N14 | `cmd/mod.rs` 175 行 / 162 非空，`CONF_APPLIERS` 为静态注册表；后端命令注册已是「单一来源 + 生成式宏」，不存在手写中心表问题 | `src-tauri/src/cmd/mod.rs` |
| N15 | Rust 侧 locale 是**独立小目录**，不是前端目录的副本：10 个顶级域 / 49 个叶子键 / 每文件 81 行 / 2.3 KB 与 3.5 KB，键集合（`app` / `tray` / `orb` / `chat` / `conversation` / `window` / `timekeeper` / `error` / `agent` / `agent_mode`）与前端 13 域**无交集**（P0 实测：`onlyRust` 49、`onlyFe` 2,082） | `src-tauri/crates/assistant-i18n/locales/` |
| N16 | 12 个文件硬编码 locale JSON 路径，直接 `import zhCN from "@/i18n/locales/zh-CN.json"`：`src/i18n/i18next.d.ts`、`src/i18n/index.ts` 与 10 个测试文件（`vault/core/__tests__/vaultEvents.test.ts`、`settings/__tests__/permissionOutcomes.test.ts`、`settings/pages/storage/__tests__/{entryManageDialog,entryOpenDir,lexicon}.test.ts`、`features/orchestration/__tests__/cardKinds.test.ts`、`features/canvas/__tests__/preset.test.ts`、`chat/tool/__tests__/{approvalPresentation,approvalRulesUi}.test.ts`、`chat/tool/__tests__/panelStructure.test.ts` 用路径字符串数组） | 见左列 |
| N17 | `src/tools` 的 27 个目录中 `serial_debug` / `timekeeper` 与 `config/features.json` 的 id 集合相交（G5 的「无交集」断言现状即红）；`framework` / `ui` / `__tests__` 三个目录不是工具条目，G5 的「目录与 `meta.ts` 一一对应」需排除名单 | `src/tools/`、`config/features.json` |
| N18 | `permission_grants` / `permission_audit` 两张表的生命周期被切成两半：建表与过期清理在 `assistant-storage`（`db.rs`），而全部 DML 在主 app——`cmd/permission/grants.rs`（列表 / 撤销 / 改作用域 / 全清 + 事务 + 审计）、`cmd/permission/audit.rs`（分页查询 + 审计写入）、`adapters/permission_store.rs`（授权判定 / 保存 / 审计写入）、`cmd/conversation/mutate.rs`（工作区切换审计行）；同时 `assistant-storage` 内部 `workspaces.rs` / `conversations/{crud,ops}.rs` / `db.rs` 各自复制了同一张表的清理 SQL 与 `s:<id>|` 前缀拼接 | `src-tauri/src/cmd/permission/`、`src-tauri/src/adapters/permission_store.rs`、`src-tauri/crates/assistant-storage/src/` |

**取证结论**：四个根因按 ROI 排序为

1. 文案单文件（N1–N5）：全仓冲突频率最高，且拆分零语义风险。
2. 手写中心注册表（N7/N8）：新增一个工具或设置页必须改公共文件，冲突面随功能线性增长。
3. 单体 crate 与命令层职责混杂（N10/N11）：所有权与增量编译粒度不匹配。
4. 其它大文件：需先体检再定对象（J8）。

---

## 3 模型

### 3.1 拆分判据落点

| 判据 | 本规格的落地形式 | 断言手段 |
|---|---|---|
| 变化原因隔离 | 一个域一个文案文件；一个工具一个 meta 文件；一个设置页一个定义文件；一个能力一个 crate | 文件集合与目录结构断言 |
| 边界强制 | 越界不靠注释：特性代码不能出现在 core glob 根；`contract` crate 不能反向依赖 | 目录名与 `cargo metadata` 依赖边断言 |
| 依赖闭包可裁剪 | 关闭特性时其专属依赖消失（复用既有 slim 态流程） | 既有 `feature-bundle-guard` + 依赖图断言 |

### 3.2 文案域划分

域文件命名 = **顶级键名**，文件内容 = 该域对象本身。因此「新增顶级域」= 新增一对文件（两语言各一），不产生嵌套冲突。

| 域 | 叶子键 | 变化原因 |
|---|---|---|
| `settings` | 673 | 设置页文案，随设置项增长 |
| `vault` | 501 | 保险库特性，随 vault 特性演进 |
| `chat` | 351 | 会话与对话流 |
| `tools` | 134 | 工具名与描述 |
| `common` | 101 | 跨域共用词 |
| `observation` | 90 | 观察页 |
| `history` | 88 | 历史会话列表 |
| `canvas` | 66 | 画布特性 |
| `orch` | 32 | 编排特性 |
| `command` | 18 | 命令面板 |
| `workspace` | 12 | 工作区 |
| `screenshot` | 12 | 截图 |
| `mini` | 4 | 迷你窗 |
| **合计** | **2,082** | 13 域，两语言一致（P0 实测快照） |

规模已明显偏大的域（`settings` / `vault`）在 P1 只做「文件级」切分，**不做二次拆分**：域内再按子域切会破坏「文件内容即该域对象」这条简单规则，且 `settings` 的 673 键按子页分布本就随功能变化，冲突面已被文件边界挡住（J1 的变化原因判据不要求进一步细分）。

### 3.3 注册表收集模型

```text
工具：    src/tools/<tool-id>/meta.ts        → glob（eager）→ 排序 → 导出数组
设置页：  src/settings/core/registry/pages/<page-id>.ts → glob（eager）→ 按 order 排序 → 导出
特性条目：FeatureModule.{tools, pages, confs} → aggregate（既有范式，N9）
```

三条约束：

- **glob 根只含核心条目**：`src/tools/*/meta.ts` 与 `pages/*.ts` 的目录集合不得与 `config/features.json` 的 id 集合相交（G5 / G6）。特性工具迁到 `src/features/<id>/tool/`，由 `FeatureModule.tools` 提供。
- **meta 只放元数据与 loader**：`id` / `name` / `description` / `icon` / `keywords` / `component`（lazy）/ `widthMode` / `order`。组件本体仍是 `lazy`，eager 收集只把 24 个元数据对象拉进 registry chunk（现状已如此，N7）。
- **顺序显式化**：`ToolDefinition` 增可选 `order?: number`；排序键 `(order ?? MAX, id)`。迁移时按现状数组下标回填 `order`（10/20/30…），保证 UI 顺序与今日一致。

### 3.4 crate 边界模型

```text
assistant-tool-contract   零内部依赖（仅 serde 等）       ← runtime / os / mcp / app 共用
assistant-tool-runtime    → contract                      ← exec / pipeline / policy / gateway / compact
assistant-tools           → contract                      ← os / sandbox（模块边界隔离 runtime）
assistant-mcp             → contract                      ← bridge / manager / stdio
assistant-app             → 以上全部 + 既有 13 crate
```

消环方式：`runtime` 与 `os` 的双向引用中，被两侧共同使用的类型与 trait 全部下沉到 `contract`（`Tool` trait、`ToolContext`、`ToolResult`、`ToolDefinition` 已在 `contract/`，N10 显示缺口在 `runtime/exec` 与 `os/shared` 之间）。消环后 `runtime` 不再 `use crate::os::*`，`os` 不再 `use crate::runtime::*`，`os` 通过 `contract::Tool` 注册即可被 runtime 调度。

### 3.5 命令层薄化模型

主 app（`src-tauri/src/**`）的命令层与适配器层职责收窄为三段，**表的读写实现**一律下沉到 `assistant-storage`：

| 层 | 只允许 | 禁止 |
|---|---|---|
| `cmd/**`、`adapters/**` | 取 `State<DbState>` / `AppHandle`、参数校验、调 `assistant_storage::*`、DTO 映射、发事件、DTO 侧装配与遍历计算、领域结构 → 契约类型的翻译、`unchecked_transaction()` 作为**本层业务流程**的原子边界（事务体内只调 storage） | SQL 语句字面量、`rusqlite` 读写 API（`prepare` / `query` / `query_row` / `query_map` / `execute` / `execute_batch`）、DDL / 迁移、主键编码规则、事务体内出现 SQL |
| `assistant_storage::ops::*` | 收 `&Connection`（或 `&Transaction`），完成读写与事务，返回领域结构 | 依赖 `tauri`、依赖 DTO、发事件、反向依赖主 app |

> 口径澄清（P0 修订）：本规格不要求把命令层与适配器层的全部代码搬进 `assistant-storage`。只有「表的读写实现」属于越界职责；`entries/assemble`（607 行）、`sample/cache`（680 行）、`inventory/walk`（419 行）等是面向 DTO 的装配与计算，留在命令层不违反「命令层薄」——它们不含 SQL，也不改多表顺序。

> 事务口径（P4b）：**单表读写的事务**必须在 `ops` 内（如「删授权行 + 写审计行」这类同域原子操作）；**跨多个 storage 调用的业务流程原子边界**留在调用方，因为它同时包含取号、状态推进、事件与错误文案等业务判定，下沉只会把业务流程搬进存储层。

> 范围修订（P4b）：P0 基线把范围写成「`cmd/storage` 仅 `ledger.rs` 1 处」。实测**全主 app 的 SQL 并不只这一处**：`permission_grants` / `permission_audit` 两张表的 DML 散落在 `cmd/permission/{grants,audit}.rs`、`adapters/permission_store.rs`、`cmd/conversation/mutate.rs`，而建表与清理却在 `assistant-storage`——同一张表的生命周期被切成两半，编译器无法强制「改表结构时两侧同步」。因此 G8 的适用范围扩展到**整个主 app**，并以权限表作为核心落地对象。

> 依赖方向（P4b 硬约束）：`assistant-storage` 是纯存储领域 crate，只能被主 app 侧调用。`assistant-storage` 内部已有模块（`workspaces.rs` / `conversations/*` / `db.rs`）与主 app 侧（`cmd/**` / `adapters/**`）**都**调用 `ops::permission`，方向恒为「外层 → ops」，禁止出现 ops 反向引用外层、或主 app 侧逻辑被存储 crate 引用。

---

## 4 契约

### 4.1 文案文件契约

| 编号 | 契约 |
|---|---|
| S1 | 目录为 `src/i18n/locales/<locale>/<domain>.json`；`<locale>` 与 `SUPPORTED_LOCALES` 一致。Rust 侧 `src-tauri/crates/assistant-i18n/locales/*.json` 保持现状（N15 / X10） |
| S2 | 文件名（去 `.json`）必须属于 13 个允许域名集合；文件根是**该域对象本身**（不加域名外壳），合并时以文件名为键；根必须是对象，不允许数组或标量 |
| S3 | 文件内键名**不得包含 `.`**（禁止扁平化，J2 / N6） |
| S4 | 同一 locale 跨域扁平键集合唯一；两语言的域文件集合相等 |
| S5 | 前端生成索引 `src/i18n/locales/index.generated.ts` 由脚本产出，导出 `zhCN` / `enUS` 两个字面量对象（显式 `import` 各域 JSON + 以域名为键合并，保持字面量类型）；禁止手改（J3 / J9） |
| S6 | Rust 侧 `include_str!` 清单与 `build.rs` 指纹机制维持现状（已覆盖两份 JSON）；本规格不改其结构，只在其键集发生变化时保持指纹重算（既有行为） |
| S7 | 前端目录是文案的**唯一权威副本**；Rust 目录是独立小目录（10 域 / 49 键，N15），与前端键集不要求相等，但**其内部两语言键集必须一致**（G9） |
| S8 | `src/i18n/i18next.d.ts` **不参与生成**，仅声明 module augmentation，并从 `index.generated` 取类型；不得再出现 `locales/zh-CN.json` / `locales/en-US.json` 字面路径（G1）。生成索引同时是运行时资源与类型来源 |
| S9 | `I18nPath` 是 zh-CN 的编译期唯一真源。`translateKey` 的 `key` 参数**保持 `string`**（I1 公开 API 不变，实测收窄会连带 38 文件 / 83 处调用报错，其中绝大多数是注册表派生的动态键）；字面量键的存在性由 G11 扫描门禁兜底，组件内 `useTranslation()` 的 `t` 由 i18next 的 `CustomTypeOptions.resources = typeof zhCN` 在编译期约束。测试里的文案键数组用 `as const satisfies readonly I18nPath[]`，不得用 `string[]` + 运行时 `pick` 做存在性断言；**en-US 存在性由 G3 独占**，测试不得重复 |

### 4.2 注册表契约

| 编号 | 契约 |
|---|---|
| C1 | `src/tools/<id>/meta.ts` 默认导出一个 `defineTool(...)` 结果；`id` 与目录名一致。未接入的草稿目录可不提供 `meta.ts`（glob 收集不到即不显示，G5 判 warn） |
| C2 | `src/tools/framework/registry.ts` 只做 glob + 排序 + 导出，不含任何 `defineTool` 字面量调用（G5） |
| C3 | `src/settings/core/registry/pages/<id>.ts` 默认导出一个 `definePage(...)` 结果；`id` 与文件名一致（字面量或本文件导出的常量，常量须在该文件内声明以避免反向依赖注册表）；`order` 唯一（G6） |
| C4 | `builtinRegistry.ts` 只做 glob + 排序 + 聚合导出 + 章节 / 配置槽定义，不含 `definePage` 字面量调用（G6）；默认落地页（`DEFAULT_SETTINGS_PAGE_ID`）只经 `getOverviewPage()` 进 `pageMap`，须从 `getBuiltinPages()` 剔除 |
| C5 | 特性条目的唯一入口是 `FeatureModule`（`tools` / `pages` / `confs`），由 `loadFeatures()` 在编译期常量门控下收集；核心 glob 根不得包含特性目录（J4） |
| C6 | `defineTool` / `definePage` 的**签名与语义不变**，`ToolDefinition` 仅新增可选 `order`（公开 API 兼容） |

### 4.3 crate 契约

| 编号 | 契约 |
|---|---|
| K1 | ~~`assistant-tool-contract` 的 workspace 内部依赖为空~~ **（J6′ 后改判）**：`contract` 保留为 `assistant-tools` 内的私有模块，其「零内部反向依赖」改为模块级断言——`contract/**` 不出现 `crate::(os|runtime|sandbox|mcp)::` |
| K2 | `assistant-tools` 内 `runtime/**` 不出现 `use crate::os::`，`os/**` 不出现 `use crate::runtime::`（G7） |
| K3 | ~~`assistant-mcp` 不依赖 `os`~~ **（J6′ 后不适用）**：`mcp` 不拆出，边界改为模块级——`mcp/**` 不出现 `use crate::os::` |
| K4 | 所有既有公开路径保持可解析：`assistant_tools::os::…` 等由原 crate 的 `pub use` 转发，或由 app 侧同步改 `use` 并一次性完成（CODE-SPLIT-PRINCIPLE §7「不改公开 API」按 crate 重导出兑现） |
| K5 | ~~新增 crate 必须登记 `members` 与 workspace 依赖表~~ **（J6′ 后不适用）**：P3 不新增 crate；若 X12 / X13 触发后重开，本条款恢复生效 |

### 4.4 命令层契约

| 编号 | 契约 |
|---|---|
| D1 | 主 app 的 `cmd/**`、`adapters/**` 生产代码不出现 `rusqlite` 读写 API（`prepare(` / `query(` / `query_row` / `query_map` / `execute(` / `execute_batch(`）与 SQL 关键字字面量（G8）；`&Connection` 类型本身可作参数与调用入口；`unchecked_transaction()` 允许作业务流程原子边界，但事务体内不得出现 SQL；DTO 侧装配与遍历计算不在约束范围内（§3.5） |
| D2 | `assistant_storage::ops` 不依赖 `tauri`、不依赖 `assistant-protocol` 的 DTO、不发事件，且不反向引用主 app 侧逻辑 |
| D3 | 命令签名、命令名、事件名、DTO 形状全部不变（前端零改动） |

---

## 5 目录切分

### 5.1 文案

| 现状 | 目标 |
|---|---|
| `src/i18n/locales/zh-CN.json`（2,735 行 / 2,082 键） | `src/i18n/locales/zh-CN/<domain>.json`（13 个文件，单文件最大 `settings` 673 键） |
| `src/i18n/locales/en-US.json`（2,762 行 / 2,082 键） | `src/i18n/locales/en-US/<domain>.json` |
| 静态 `import` 两份 JSON | `src/i18n/locales/index.generated.ts`（生成，显式 import + 合并） |
| 12 个文件硬编码 `zh-CN.json` / `en-US.json` 路径（N16） | 改为从生成索引导入（`src/i18n/i18next.d.ts` + 10 个测试文件 + `src/i18n/index.ts`） |
| `src-tauri/crates/assistant-i18n/locales/*.json`（81 行 / 49 键） | **不动**（X10）：独立小目录，与前端键集无交集，目录化收益为零 |

### 5.2 工具注册表

| 现状 | 目标 |
|---|---|
| `registry.ts` 内 24 个 `defineTool` | `src/tools/<id>/meta.ts`（24 个文件）+ `registry.ts` 只保留 glob 收集 |
| `defineTool` 与 `classifyKeywords` 在 registry 内 | 抽到 `src/tools/framework/defineTool.ts`，registry 只 import |
| `timekeeper` / `serial_debug` 由常量分支就地注册 | 迁到 `src/features/<id>/tool/`，由 `FeatureModule.tools` 提供 |
| 无顺序字段，顺序即数组下标 | `ToolDefinition.order?: number`，迁移时按现状下标回填 10/20/30… |

### 5.3 设置页注册表

| 现状 | 目标 |
|---|---|
| `builtinRegistry.ts` 内 9 个 `definePage` | `src/settings/core/registry/pages/<id>.ts`（9 个文件）+ `builtinRegistry.ts` 只做 glob 收集 |
| 页面组件分散在 `pages` / `overview` / `provider` / `mcp` | **不动**：定义与组件本就分离（N8），本次只是把「一个文件里的 9 个定义」变成「9 个文件」，不新增分离度 |
| 章节 / 配置槽定义与页面定义混在同一文件 | P2b 单独拆到 `sections.ts` / `confSlots.ts`，页面定义文件只留 `definePage` |

### 5.4 crate

| 现状 | 目标 |
|---|---|
| `assistant-tools/`（17,499 行 / 97 文件） | `assistant-tool-contract/`（`contract/` 迁入）+ `assistant-tools/`（`os/` `runtime/` `sandbox/`）+ `assistant-mcp/`（`mcp/` 迁入） |
| `runtime ↔ os` 双向引用 | 共同类型下沉 `contract`；`runtime` / `os` 只依赖 `contract` |
| 单一 `pub use` 出口 | 三个 crate 各自 `pub use`，`assistant_tools` 保留对 `contract` 与 `mcp` 的转发以兼容既有 `use` |

### 5.5 命令层

| 现状 | 目标 |
|---|---|
| `cmd/storage/ledger.rs` 直接持有 1 处 SQL（LEFT JOIN `attachment_refs` × `conversations`） | 该查询迁到 `assistant-storage/src/ops/ledger.rs`（收 `&Connection`）；命令体只剩取锁 + 调用 + DTO 装配 |
| 其余 28 个文件已是纯计算，无 SQL（N11） | **不动**：`entries/assemble`、`sample/cache`、`inventory/walk` 等是 DTO 侧装配与遍历计算，下沉只会搬家不减少职责；D1 只约束 SQL 与 `rusqlite` 符号 |
| `cmd/storage/mod.rs` 213 行汇总 | 保持为子模块声明与命令入口清单，行数目标不设（J1） |
| `cmd/permission/grants.rs` 持有 `permission_grants` 的全部 DML、事务与审计写入 | 全部迁到 `assistant-storage/src/ops/permission.rs`；命令体只保留 DTO 映射、摘要计算与目标键编码 |
| `cmd/permission/audit.rs` 持有 `permission_audit` 的分页查询与写入 | 查询与写入迁到 `ops::permission`（`query_audit` / `append_audit`）；命令层保留 `limit` / `offset` 夹取与 DTO 映射 |
| `adapters/permission_store.rs` 持有授权判定与保存、审计写入的 SQL | 改为调用 `ops::permission`（`is_granted` / `save_grant` / `append_audit`）；主键编码规则也归 `ops::permission` |
| `cmd/conversation/mutate.rs` 直接写工作区切换审计行 | 改为调用 `ops::permission::append_audit`，事务边界不变 |
| `assistant-storage` 内部 `workspaces.rs` / `conversations/{crud,ops}.rs` / `db.rs` 各自复制权限表清理 SQL 与主键前缀 | 统一调用 `ops::permission`（`clear_session_grants` / `purge_session_grants` / `cleanup_expired_audit`），对外签名不变；`db.rs` 只保留表结构 |

---

## 6 前端改动

| 编号 | 改动 | 影响面 |
|---|---|---|
| F1 | `src/i18n/index.ts` 改为从 `./locales/index.generated` 取 `zhCN` / `enUS`，`I18nPath` 仍由 `zhCN` 推导 | 只改 import 来源，`translateKey` 与 `t` 签名不动 |
| F2 | 新增 `scripts/gen-i18n-index.mjs` 与 `npm run i18n:index` / `i18n:index:check`，与 `contract:gen` 同机制 | `package.json` 加两条脚本 |
| F3 | `src/tools/framework/registry.ts` 改为 glob 收集 + 排序；新增 `defineTool.ts` | 工具页、搜索、`ToolId` 类型来源改为从收集结果推导 |
| F4 | `src/settings/core/registry/builtinRegistry.ts` 改为 glob 收集 + 按 `order` 排序 | 设置页路由与侧边栏顺序不变 |
| F5 | `src/features/registry.ts` 的 `FeatureModule` 增加可选 `tools?: ToolDefinition[]`（与既有 `pages` / `confs` 同形） | 特性工具的唯一入口 |
| F6 | `src/test-utils` 中若存在工具/设置页清单快照，改为从收集结果取 | 避免测试里出现第二份手写清单 |

**类型安全**：全部改动不得新增 `as unknown as`；`I18nPath`、`ToolId`、`SettingsPageId` 仍为字面量联合类型。若某处不得不放宽，必须回指项目规则允许的两处例外并说明，否则视为设计错误。

---

## 7 门禁

新增门禁一律为**源码 / 元数据扫描**（`scripts/*.mjs`），不引入运行时测试；与既有 `check-i18n-parity` / `assert-feature-absent` / `feature-bundle-guard` / `assembly_contract` 并列。

| 编号 | 门禁 | 断言 | 现状基线 |
|---|---|---|---|
| G1 | 文案域文件自洽 | 两语言域文件集合相等且属于 13 个允许域名；每个文件根为对象；键名不含 `.`；同语言跨域扁平键唯一；`i18next.d.ts` 从 `index.generated` 导入且不含单文件字面路径；生成索引不含 `Record<` / `as `（R1 / S8） | 已落地（P1b，`check-i18n-structure.mjs`） |
| G2 | 生成索引新鲜 | `npm run i18n:index:check`（`git diff --exit-code`） | 已落地（P1a，`gen-i18n-index.mjs --check`） |
| G3 | 双语对齐（沿用） | `check-i18n-parity.mjs` 按**域文件名**配对遍历两语言目录，逐域比对键集 / 占位符 / 空文案；它是**跨语言存在性的唯一门禁**，逐特性的 en-US 存在性循环不得重复（S9） | 已按域遍历（P1a 落地）；测试侧重复断言已清理（P1c） |
| G4 | ~~Rust 目录化~~ **已撤销**（P0 修订）：Rust 目录是 81 行 / 49 键的独立小目录（N15），目录化收益为零，改为 X10；`build.rs` 指纹机制不改 |
| G5 | 工具注册表收集 | `registry.ts` 无 `defineTool(` 字面量且使用 `import.meta.glob`；**已登记**条目（存在 `meta.ts` 的目录，排除 `framework` / `ui` / `__tests__`）须默认导出 `defineTool(...)`、`id` 唯一且等于目录名、`order` 唯一；`src/tools` 目录名与 `config/features.json` id 集合无交集（未接入草稿同样拦）。**两档分级**：`error` = 无默认导出 / 缺 `name` `description` `icon` `component` / `id` 缺失或不等于目录名 / `id` 重复 / 目录名撞特性 id / `registry.ts` 残留 `defineTool(` 或无 glob；`warn` = 目录无 `meta.ts`（未接入草稿，不显示即合法）/ `order` 未声明或重复 / 缺 `keywords`（分类退化） | 已落地（P2a，`check-tool-registry.mjs`；P2a 修订见 §13） |
| G6 | 设置页收集 | `builtinRegistry.ts` 无 `definePage(` 字面量且使用 `import.meta.glob`，并把 `DEFAULT_SETTINGS_PAGE_ID` 从 `getBuiltinPages()` 剔除（默认落地页只经 `getOverviewPage()` 进 `pageMap`）；`pages/*.ts` 均默认导出 `definePage(...)`；`id` 等于文件名（字面量或本文件导出的常量均可）；`id` 唯一。**两档分级**：`error` = 未默认导出 / 缺 `categoryId` `label` `icon` `load` / `id` 无法解析或不等于文件名 / `id` 重复 / 注册表残留 `definePage(` 或无 glob / 未剔除默认页；`warn` = `order` 未声明或重复 / 缺 `keywords` | 已落地（P2b，`check-settings-registry.mjs`） |
| G7 | crate 边界 | **P3a 已绿（模块级）**：源码扫描 `runtime/**` 无 `use crate::os::`、`os/**` 无 `use crate::runtime::`、`contract/**` 无 `crate::(os|runtime|sandbox|mcp)::`、`mcp/**` 无 `use crate::os::`。~~`cargo metadata` 断言 `assistant-tool-contract` 无 workspace 内部依赖~~ 随 J6′ 取消（P3 不新增 crate） | P3a 实测四项计数均为 0（N10 的双向引用已消解） |
| G8 | 命令层薄 | 主 app 生产代码（`src-tauri/src/**` 的 `cmd/**`、`adapters/**`，`#[cfg(test)]` 段除外）的 SQL 关键字字面量与 `rusqlite` 读写 API 计数为 0；权限表的 SQL 只允许出现在 `assistant-storage/src/ops/permission.rs`（DML）与 `db.rs`（DDL / 迁移）。同一张表的 DML 不得跨 crate 分裂（`assistant-storage` 内部仍可按域分模块） | **P4 实测基线非 0**：`cmd/storage/ledger.rs` 1 处（已收口）+ 权限表 DML 散落 4 文件（P4b 收口）。收口后全主 app 生产代码为 0；`scripts/check-cmd-thin.mjs` 落地 |
| G9 | Rust 目录内双语一致 | `assistant-i18n/locales/zh-CN.json` 与 `en-US.json` 的扁平键集合、占位符一致（与前端键集**不**比对，S7 / N15） | **P0-4 实测基线已一致**（各 49 键 / 10 域），但现无门禁 → P1 直接启用 |
| G10 | 关闭态不回退 | 既有 `feature-bundle-guard` + `assert-feature-absent` 在 slim 态全绿；且新增断言：`src/tools` 与 `pages` 的 glob 结果不包含任何特性 id | 现全绿，改造后必须仍全绿 |
| G11 | 文案引用完整性 | `scripts/check-i18n-usage.mjs` 扫描 `src/**` 中 `translateKey("…")` / `t("…")` 的**字面量**键，必须存在于 zh-CN 键表；动态键（模板串 / 变量 / 注册表派生）不在扫描范围，靠 `I18nPath` 与 G3 兜底；豁免清单 `EXEMPT_LITERALS` 显式登记在脚本内并写理由 | 已落地（P1c）。实测 1,451 处字面量键全命中，零豁免 |

门禁接入方式：与既有脚本一致，挂到 `npm run lint` 或 CI 对应步骤；新增脚本必须能在无网络、无构建产物的情况下跑完（纯文件扫描）。

---

## 8 不变式

| 编号 | 不变式 |
|---|---|
| I1 | 公开 API 不变：`translateKey`、`t`、`I18nPath`、`defineTool`、`definePage`、命令名、事件名、DTO 形状；`ToolDefinition` 只新增可选 `order` |
| I2 | 不引入循环依赖：前端模块图、crate 依赖图、crate 内模块图三者都无环 |
| I3 | 关闭态产物不新增任何特性字符串或 chunk；slim 态 CI 流程与判定口径不变（J10） |
| I4 | 文案结构保持嵌套，点分键不落盘（N6 的探针前提） |
| I5 | 纯搬移与语义改写分开提交（CODE-SPLIT-PRINCIPLE §7） |
| I6 | 不新增 `as unknown as`，不引入 `Record<string, unknown>` 中转 |
| I7 | 不新增构建步骤之外的运行时机制：不引入 DI 容器、服务定位器、运行时注册表反射 |
| I8 | 每个阶段可独立回滚：任一阶段的回滚不要求回滚其它阶段 |

---

## 9 验收

| 编号 | 验收项 | 判定 |
|---|---|---|
| A1 | 文案域文件化完成 | 13 域 × 2 语言文件齐备；`zh-CN.json` / `en-US.json` 单文件删除；12 处硬编码路径改为从生成索引导入（N16）；G1–G3 / G9 全绿（G4 已撤销） |
| A2 | 文案行为等价 | 同一组抽样键（每域 ≥3 个，含插值与复数）在两语言下渲染结果与改造前逐字符一致 |
| A3 | 文案冲突面下降 | 单个文案改动触及的文件数 ≤ 2（一个域 × 两语言）；改造前为 2（整文件 × 两语言）但冲突粒度为整文件 |
| A4 | 工具注册表收集完成 | `registry.ts` 行数下降且不含 `defineTool`；工具总数仍为 24（含特性工具关闭态下为 22）；工具页顺序与改造前快照一致 |
| A5 | 设置页收集完成 | 9 页全部由 `pages/*.ts` 提供；设置页顺序与改造前一致；`order` 唯一 |
| A6 | 特性归口正确 | 关闭 `timekeeper` / `serial_debug` 时，产物无其工具元数据、无其文案；开启时功能与改造前一致 |
| A7 | 边界达成（J6′ 后改判） | `runtime ↔ os` 双向引用消失（P3a 已达成）；`contract` 不反向依赖实现侧、`mcp` 不依赖 `os`（模块级断言）；`cargo build` 与全部既有测试通过。~~`assistant-tool-contract` 独立成 crate~~ 随 J6′ 取消 |
| A8 | 命令层薄化达成 | 主 app 的 `cmd/**`、`adapters/**` 生产代码无 SQL 与 `rusqlite` 读写 API（P4 收口 `ledger.rs`，P4b 收口权限表全部 DML）；`assistant-storage` 内权限表只由 `ops::permission` 读写；前端零改动；存储相关测试全绿 |
| A9 | 门禁全绿 | G1–G10 在默认态与 slim 态下均通过；`npm run contract:verify` 无差异 |
| A10 | 文档同步 | `crate-architecture.md` 与 `CODE-STRUCTURE.md` 的 crate 数 / 依赖边 / 统计已更新为实测值（16 crate / 14 边）；本规格的「现状取证」标注为快照，不追改 |

**验收不以编译耗时作为通过条件**（J6 / N12）：P3 若使增量编译变慢，只要 A7 达成即通过，并把实测记录写入任务清单，不回头改设计。

---

## 10 明确不做

| 编号 | 不做 | 理由 |
|---|---|---|
| X1 | 不把文案改成 i18next 多 namespace 动态加载 | 首帧即需要文案，动态加载会引入缺失键与错帧；域文件已把冲突面降到可接受（J1 的变化原因判据已满足） |
| X2 | 不用 `import.meta.glob` 生成 i18n 索引 | 类型退化为 `Record<string, unknown>`，等于删除 `I18nPath`（J3） |
| X3 | 不把特性工具 / 特性设置页放进 core 的 glob 根 | 关闭态泄漏，直接打红 G10（J4） |
| X4 | 暂不把 `os` / `sandbox` 拆成独立 crate | 其专属依赖（`windows` / `landlock` 等）在 Tauri 应用里本就必选，无依赖裁剪收益；拆开只增加 crate 数（J6） |
| X5 | 不新建「中间服务层 crate」承接 `cmd/storage` 业务 | 多一跳调用，与 CODE-SPLIT-PRINCIPLE §5 不符（J7） |
| X6 | 不按行数设拆分目标，不做「凑行数」的机械切分 | 行数不是判据（J1） |
| X7 | 不改 `assistant-agent` / `assistant-providers` 的 crate 结构 | 规模大但与「难分头改」无直接因果；若 P5 体检认定其职责数 ≥3 且边界可切，另立规格处理，不在本规格内顺手做 |
| X8 | 不在本规格内调整 `settings` / `vault` 域内部的二级切分 | 域内二次切分破坏「文件内容即域对象」规则，收益不确定（§3.2） |
| X9 | 不改命令注册方式（`generate_handler!` / `CONF_APPLIERS`） | 后端已是单一来源 + 生成式宏（N13 / N14），无手写中心表问题 |
| X10 | 暂不把 Rust 侧 locale 目录化（`assistant-i18n/locales/` 保持两份单文件） | P0 实测：10 域 / 49 键 / 81 行 / 2.3 KB，且键集与前端无交集（N15）；切 10 个文件只增文件数，变化原因本已单一（托盘 / 悬浮球 / agent 文案），J1 判据已满足 |
| X11 | 不引入 i18n 类型生成器（`i18next-resources-for-ts` / `i18next-cli` / `typesafe-i18n`） | 生成器解决的是「TS 拿不到资源确切类型」；本项目资源在 `src/` 内、`resolveJsonModule` 已开，`typeof zhCN` 直接是字面量键树（S5 / S8）。生成版还要保留手写 `i18next.d.ts`，净增依赖 + 生成物 + 新鲜度门禁，`I18nPath` 精度零提升 |
| X12 | 不拆 `assistant-tool-contract` crate | 拆出后 ① 只有 1 个消费者（app 侧消费经 `assistant-tools` 转发，不构成第二个 crate）；③ 所需 `serde` / `serde_json` / `async-trait` / `tokio-util` 本就在 `assistant-tools` 依赖面内，拆出不减包。净效果为「编译单元 +1、公开面 +41 类型」；P3a 已使 `contract/**` 对实现侧引用为 0，消环收益无需再靠 crate 边界兑现（J6′） |
| X13 | 不拆 `assistant-mcp` crate | 实测与规格假设不符：`mcp/manager` 依赖 `crate::registry::ToolRegistry`，`dto_bridge.rs` 反向引用 `crate::mcp::McpServerStatus`；拆出后 `assistant-tools` 必须依赖 `assistant-mcp`，叶节点变中间层（「拆出后引入新反向边」）。③ `sha2` / `hex` 为小包、`tokio-util` 已被 `contract` 占用，依赖裁剪收益 ≈0（J6′ / K3 复审） |

### 10.1 不做项的重开条件

X 表多数是原则性拒绝（X1–X3、X5、X6、X9、X11–X13）——判据不成立或无第二消费者，不需要触发条件。四项带时间性的「暂不」必须给触发条件，否则等同永久不做：

| 编号 | 重开触发条件 | 承接 |
|---|---|---|
| X4 | `os` / `sandbox` 的专属依赖出现「可关闭」选项（如 `windows` 可特性化到 slim 态），或关闭态产物实测因它们多带 ≥1 个 crate | 另立规格（本规格 J6 复审） |
| X7 | P0 / P5 体检认定 `assistant-agent` 或 `assistant-providers` 职责数 ≥3 **且**存在可断言的边界（模块环或依赖面），并把结论写入体检记录 | 另立规格；体检节奏见 J8 |
| X8 | P1 完成后按 `git log` 统计一次 `settings` / `vault` 域的冲突频率（同一文件被并行改动次数），若 ≥ 每 20 次提交 1 次则重新评估域内二级切分 | 本规格后续批次或另立规格 |
| X10 | Rust 侧 locale 出现 ≥2 个独立变化方向（如托盘与 agent 文案由不同批次改动），或单文件超过 200 行 / 100 键 | 本规格后续批次（P1 同构范式可直接复用） |
| X12 | `contract` 出现**第二个 crate 级消费者**（如 `mcp` 或新拆出的能力 crate 直接 `use` 它），或 `assistant-tools` 引入一项仅 `contract` 需要、且可被 feature gate 跳过的重依赖 | 另立规格（本规格 J6′ 复审） |
| X13 | `mcp` 的 `ToolRegistry` 依赖被 `contract` 的 trait 对象解耦，**且** `dto_bridge` 不再反向引用 `mcp` 类型（此时拆出后依赖边才真正变净） | 另立规格（本规格 J6′ 复审） |

> 「暂不」与「不做」的差别只在有没有触发条件。X4 / X7 / X8 / X10 若无条件留在「不做」表里，等于把「等实测数据」写成「不做」，而实测数据（P0 / P5）本身没有节奏。X11 无触发条件：其前提（资源在 `src` 内 + `resolveJsonModule`）是本仓的既定结构，若资源移出 `src` 或改用 YAML / JSON5，应先另立规格改资源形态，再谈类型生成器。

---

## 11 风险

| 编号 | 风险 | 应对 |
|---|---|---|
| R1 | 生成索引若写成 `Record<string, unknown>` 或经 `as` 中转，`I18nPath` 失效且 typecheck 不报错 | 生成器只产出显式 `import` + 字面量合并；G1 增加「索引文件不含 `Record<`、不含 `as `」的源码断言 |
| R2 | 两语言域文件漏同步（新增键只加一边） | G3 逐域配对比对；CI 阻断 |
| R3 | 域文件误扁平化导致关闭态探针误报 | G1 禁止键名含 `.`；S3 写入契约 |
| R4 | glob 收集顺序不确定，工具 / 设置页顺序漂移 | 显式 `order` + `id` 兜底排序；迁移时逐项回填现状序号；A4 / A5 用顺序快照比对 |
| R5 | eager glob 让 registry chunk 变大 | meta 只含元数据与 lazy loader；`npm run build` 记录 chunk 体积变化写入任务清单，不设阈值（J1） |
| R6 | ~~crate 拆分让 `assembly_contract` / `coreBoundary` 里的路径常量失效~~ **P3a 已无此风险**：P3 不新增 crate，旧公开路径全部由 `pub use` 转发，`assembly_contract` / `coreBoundary` 常量未改；若 X12 / X13 触发后重开拆 crate，本条恢复生效 | 与拆分同批改常量，沿用 I75 §8.1 的做法；先跑一次全量测试确认基线 |
| R7 | `cmd/storage` 机械搬移 5,856 行，diff 巨大易掩盖语义漂移 | 纯搬移单独提交（含 `git mv`），语义改写另一提交；搬移提交必须测试全绿（I5） |
| R8 | 前后端两份 locale 目录本就不一致，G9 一启用即红 | P1 开工先实测；不一致则先收口差异再启用门禁（G9 基线列已注明） |
| R9 | 特性工具迁移会改变 `assert-feature-absent` 的探针源目录 | 该脚本的探针根是候选集 `src/features/<id>/` 与 `src/tools/<id>/` 自动合并；迁到 `src/features/<id>/tool/` 仍落在候选集内，脚本无需改。若迁往其它路径，必须同批更新候选集常量；A6 覆盖关闭态与开启态双向验证 |
| R10 | 消环过程中把 `contract` 变成「什么都往里塞」的垃圾桶 | `contract` 只收被 ≥2 个使用者共享的 trait 与类型；只被单侧使用的类型留在原模块（K1 的语义边界） |

---

## 12 实施阶段

阶段顺序按 ROI 与风险递增排列。每阶段独立可回滚（I8），每阶段结束必须 G 全绿 + 既有测试全绿再进下一阶段。

| 阶段 | 内容 | 主要门禁 | 风险等级 |
|---|---|---|---|
| P0 | 体检取数全部复用既有工具：`npm run docs:index`（逐文件行数 / 角色 / 导出，现生成不入库）+ `npm run probe:structure`（crate 规模与依赖边）；只对初筛候选补算非空行与职责数；补测 9 个未统计文案域的叶子键数；实测 G8 / G9 基线。**已完成**（结论见任务清单「P0 结论」，据此修订本文 §2 / §3.2 / §3.5 / §4.1 / §4.4 / §5.1 / §5.5 / §7 / §9 / §10） | 无（产出记录进任务清单） | 低 |
| P1 | 文案分域（仅前端）：13 域 × 2 语言目录化、生成索引、12 处硬编码路径改指向、G1–G3 / G9 / G11 落地、测试侧存在性断言按 S9 两分法收敛；Rust 侧不动（X10） | G1 G2 G3 G9 G11 | 低 |
| P2 | 注册表收集：P2a 工具 meta 化 + 特性工具归口（含 G5 现状红项 `serial_debug` / `timekeeper`）；P2b 设置页文件化 + 章节 / 配置槽分离 | G5 G6 G10 | 中 |
| P3 | crate 边界：P3a 消环（模块内）**已完成**；~~P3b 拆 `assistant-tool-contract` / P3c 拆 `assistant-mcp`~~ 经 J6′ 复审取消（X12 / X13） | G7 | 中（P3a 已完成；P3b/P3c 不做） |
| P4 | 命令层薄化（第一阶段）：`cmd/storage` 的 SQL 下沉到 `assistant-storage::ops`（P0 实测仅 `ledger.rs` 1 处）；G8 落地 | G8 | 低 |
| P4b | 命令层薄化（第二阶段，替代原 §3.5 的窄范围）：全主 app 的 SQL 与事务统一归口 `assistant-storage::ops`；核心对象为 `permission_grants` / `permission_audit` 两张表的完整读写（`ops::permission`），并把 `assistant-storage` 内部散落的同表清理逻辑一并收敛；命令名 / 事件名 / DTO 形状不变 | G8 | 中 |
| P5 | 持续体检：按 J8 触发条件滚动执行；本规格不设终止点 | 无 | 低 |

阶段内的具体任务、勾选状态与实测记录见 [I82-slicability-optimization-tasklist](I82-slicability-optimization-tasklist.md)。该清单是执行台账，本规格是口径；两者冲突以本规格为准。

---

## 13 修订记录

| 日期 | 修订 | 依据 |
|---|---|---|
| 2026-11-27 | 初版 | — |
| 2026-11-27 | P0 实测修订：§2 更正 N1 / N2 行数字节数，重写 N11，新增 N15（Rust locale 是独立小目录）、N16（12 处硬编码 locale 路径）、N17（`src/tools` 与特性 id 相交现状红）；§3.2 补全 13 域叶子键数（合计 2,082）；§3.5 / §4.4 / §5.5 收窄「命令层薄」到「SQL 与事务」（实测仅 1 处 SQL）；§4.1 S1 / S6 / S7 与 §7 G4 / G9 改写（撤销 Rust 目录化，G9 改为 Rust 目录内双语一致）；§5.1 增补硬编码路径改动面；§9 A1 / A8 对齐；§10 新增 X10 及重开条件；§12 阶段表更新（P1 仅前端、P4 降为低风险） | P0-1 / P0-2 / P0-3 / P0-4 实测；P0-6 规则（结论与取证冲突先改规格） |
| 2026-11-27 | P1c 落地修订：§4.1 S9 改口径（`translateKey` 入参**保持 `string`**，收窄实测连带 38 文件 / 83 处动态键调用报错，与 I1 冲突；字面量键改由 G11 脚本兜底）；§7 G1 / G2 / G3 / G11 标记已落地并改写 G11 断言范围；§12 P1 阶段补 G11 与测试收敛 | P1c-6 / P1c-7 实测；I1 公开 API 不变 |
| 2026-11-27 | P2a 落地修订：§7 G5 改口径——「`src/tools/*/meta.ts` 与目录一一对应」收窄为「**已登记**条目必须合规」，无 `meta.ts` 的目录视为未接入草稿（glob 收集不到即不显示，属合法状态），并引入 `error` / `warn` 两档分级（草稿、`order` 缺失/重复、缺 `keywords` 降为 warn）；§7 G5 标记已落地 | P2a-7 实测；用户口径：功能未完成不想接入属正常行为，门禁不得拦 |
| 2026-11-27 | P2b 落地修订：§4.2 C3 / C4 补「`id` 可用本文件导出的常量」与「默认落地页须从 `getBuiltinPages()` 剔除」；§7 G6 改为与 G5 同口径的两档分级并标记已落地 | P2b-1 / P2b-3 / P2b-4 实测；`builtinPages` 原为 8 项 + overview 单列，glob 收 9 个后必须显式剔除，否则默认页漏进导航 |
| 2026-11-28 | P4b 范围修订（用户口径：新增阶段替代 §3.5 窄范围）：§2 新增 N18（权限表生命周期被切成两半）；§3.5 把命令层薄化从「`cmd/storage` 仅 `ledger.rs`」扩展到**全主 app**，并新增依赖方向硬约束（`assistant-storage` 不得反向依赖主 app）；§4.4 D1 / D2 同步扩范围；§5.5 新增权限表五行现状 / 目标；§7 G8 断言改为全主 app 生产代码为 0 且一张表一个 DML 归属；§9 A8 对齐；§12 新增 P4b 阶段 | 用户指令「主 app 直接做 SQL 操作本身不对，应由存储层 crate 管理」；P4b-1 实测 N18 |
| 2026-11-28 | **P3 终态修订（J6 → J6′）**：P3a 消环完成后复审 P3b / P3c，两个候选 crate 均不满足「拆出后 ≥2 消费者」与「依赖面有变化」两条（`contract` 的 app 侧消费经 `tools` 转发；`mcp` 拆后新增的唯一消费者由 `dto_bridge` 反向引用制造，且 `mcp/manager` 依赖 `registry::ToolRegistry`）。据此：§4.3 K1 / K3 / K5 改为模块级断言；§7 G7 去掉 `cargo metadata` 断言、保留四项源码扫描；§9 A7 / A10 改判；§10 新增 X12 / X13 及重开条件；§11 R6 标注风险消解；§12 P3 标记 P3b / P3c 不做 | P3a-3 实测（`contract/**` 对实现侧引用为 0）；P3 复审实测（`mcp` 的两处反向耦合、依赖面零变化）；判据见 `crate-architecture.md` §5 |