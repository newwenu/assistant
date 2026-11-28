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

- [x] P0-1 用既有索引取候选，不另做全仓扫描：`npm run docs:index -- --summary` 取域规模 → `--grep` / `--domain` 定位大文件 → 仅对候选补算非空行（CODE-INDEX 计物理行，判据用非空行）；逐项记录「职责数」与「候选动作（不动 / 切模块 / 切 crate）」
- [x] P0-1b crate 级规模与依赖边取 `npm run probe:structure`（输出到 `temp-backup/`），与 `crate-architecture.md` 核对是否仍一致
- [x] P0-2 补测 `zh-CN` 其余 9 个文案域的叶子键数（现有索引与脚本均无此口径，用一次性 `node -e` 现算，不新增常驻脚本），写入规格 §3.2 表（表格标为快照）
- [x] P0-3 实测 G8 基线：`cmd/storage/**` 的 `rusqlite` 符号与 SQL 关键字字面量计数
- [x] P0-4 实测 G9 基线：前端与 Rust 两份 locale 目录的扁平键集合差异（数量 + 抽样）
- [x] P0-5 记录默认态 / slim 态的既有门禁基线（`check-i18n-parity` / `assert-feature-absent` / `feature-bundle-guard` / `assembly_contract`）
- [x] P0-6 产出：P0 结论表附在本清单末尾；若结论与规格 §2 取证冲突，先改规格再开工

> P0-6 结论：发现 3 处与规格取证冲突，已按本条规定先修订规格（§2 新增 N15–N17、§3.2 补测表、§4.1 S7、§7 G9、§3.5 / §4.4 D1–D2、§5.1 / §5.5、§10 新增 X10），修订记录见规格文末「修订记录」。
> 另发现 1 处规格未覆盖的连带改动面（12 个文件硬编码 locale JSON 路径），已补为 P1a-8。

---

## P1 文案分域（G1 / G2 / G3 / G9）

> P0 修订：Rust 侧不目录化（规格 X10 / N15），原 P1b 整段撤销；G4 撤销，G9 改为「Rust 目录内双语一致」。

### P1a 前端

- [x] P1a-1 建 `src/i18n/locales/zh-CN/` 与 `en-US/` 目录，按 13 个顶级域各切一个文件，文件内容为域对象本身（S2）
- [x] P1a-2 校验切分结果：同语言跨域扁平键唯一、键名不含 `.`、两语言域文件集合相等（G1 预检）。切分时发现 `settings.json` 有 5 对扁平点号键（`format.openai` 等），已改为 `label` / `description` 嵌套结构并同步 `providerDefinitions.ts` 的键路径
- [x] P1a-3 新增 `scripts/gen-i18n-index.mjs`，产出 `src/i18n/locales/index.generated.ts`（显式 import + 字面量合并，禁止 `Record<` / `as`）
- [x] P1a-4 `package.json` 增 `i18n:index` / `i18n:index:check`，接入 `scripts/check.mjs` 的 i18n 阶段
- [x] P1a-5 改 `src/i18n/index.ts` 的 resources 来源；`I18nPath` 仍为深度键联合类型（typecheck 通过即证）
- [x] P1a-6 删除 `src/i18n/locales/zh-CN.json` / `en-US.json` 单文件
- [x] P1a-7 改造 `scripts/check-i18n-parity.mjs` 为按域文件名配对遍历（G3）
- [x] P1a-8 12 处硬编码 locale 路径改指向生成索引（N16）：`src/i18n/i18next.d.ts`、`src/i18n/index.ts`、`vault/core/__tests__/vaultEvents.test.ts`、`settings/__tests__/permissionOutcomes.test.ts`、`settings/pages/storage/__tests__/{entryManageDialog,entryOpenDir,lexicon}.test.ts`、`features/orchestration/__tests__/cardKinds.test.ts`、`features/canvas/__tests__/preset.test.ts`、`chat/tool/__tests__/{approvalPresentation,approvalRulesUi}.test.ts`、`chat/tool/__tests__/panelStructure.test.ts`（路径字符串数组）

### P1b Rust 侧（已撤销）

- [x] ~~P1b-1 Rust 目录化~~ 撤销：`assistant-i18n/locales/` 保持两份单文件（规格 X10 / N15，81 行 / 49 键）
- [x] ~~P1b-2 `build.rs` 遍历生成清单~~ 撤销：既有 FNV 指纹机制已覆盖两份文件，不改
- [x] ~~P1b-3 `lib.rs` 改 `include!`~~ 撤销：无目录化即无需生成清单
- [x] P1b-4 复核：`build.rs` 对两份 catalog 均声明 `rerun-if-changed` 并做 FNV-1a 累积指纹注入 `ASSISTANT_I18N_CATALOG_REVISION`，机制完整（代码复核，未改动 Rust 侧）

### P1c 门禁与验收

- [x] P1c-1 新增 `scripts/check-i18n-structure.mjs`（G1），含「索引文件不含 `Record<` / `as `」断言（R1）
- [x] P1c-2 新增 `scripts/check-i18n-rust-parity.mjs`（G9）：Rust 两份 JSON 的扁平键集合与占位符一致
- [x] P1c-3 A2 等价校验：切分后逐域比对，域对象与原单文件对应子树完全相等（比抽样更强的全量校验）；G3 逐域键集 / 占位符 / 空文案全绿
- [x] P1c-4 A1 判定：G1–G3 / G9 全绿；`zh-CN.json` / `en-US.json` 已删除；12 处硬编码路径已改指向
- [x] P1c-5 实测记录：zh-CN 侧 13 域共 2,742 行；最大域 `settings.json` 955 行 / 36,950 字节；原单文件 2,735 行（拆分后多出的行来自 13 个独立根对象的花括号）
- [x] P1c-6 测试侧存在性断言收敛（S9 两分法）：A 类（逐特性 en-US 存在性循环）删除 —— `vaultEvents` / `permissionOutcomes` / `entryOpenDir` / `entryManageDialog` / `lexicon`（条目名 / `noReportYet`）/ `preset`（`UI_KEYS` 双语循环）/ `cardKinds` / `panelStructure`；B 类（字面量键数组）升级为 `as const satisfies readonly I18nPath[]` —— `entryOpenDir` / `entryManageDialog` / `cardKinds` / `panelStructure`；C 类（语义断言：占位符、撞词、措辞规则）保留 `en-US` 校验
- [x] P1c-7 新增 `scripts/check-i18n-usage.mjs`（G11）：`src/**` 字面量键必须命中 zh-CN 键表，实测 1,451 处全命中、零豁免；`translateKey` 入参保持 `string`（I1），收窄会连带 38 文件 / 83 处调用报错（多为注册表派生的动态键），改由本脚本兜底

---

## P2 注册表收集（G5 / G6 / G10）

### P2a 工具注册表

- [x] P2a-1 抽出 `src/tools/framework/defineTool.ts`（`defineTool` + `classifyKeywords`），`ToolDefinition` 增可选 `order`
- [x] P2a-2 24 个工具各建 `meta.ts`，默认导出 `defineTool(...)`；`id` 与目录名一致（核心 22 个在 `src/tools/<id>/`，特性 2 个在 `src/features/<id>/tool/`）
- [x] P2a-3 按现状数组下标回填 `order`（10/20/…/240，步长 10），保证工具页顺序不变
- [x] P2a-4 `timekeeper` / `serial_debug` 工具迁到 `src/features/<id>/tool/`（`git mv` 保留历史）；`FeatureModule` 增可选 `tools`
- [x] P2a-5 `registry.ts` 改为 glob 收集 + `(order ?? MAX, id)` 排序，删除全部 `defineTool` 字面量与静态图标 import（375 行 → 63 行）
- [x] P2a-6 复核 `scripts/assert-feature-absent.mjs` 的探针候选集已含 `src/features/<id>/tool/`（R9），无需改动
- [x] P2a-7 新增 `scripts/check-tool-registry.mjs`（G5），含「`src/tools` 目录名与 `config/features.json` id 无交集」断言；按 error/warn 两档定级（见下「P2a 实测」）
- [x] P2a-8 A4 判定：工具总数开启态 24 / 关闭态 22；工具页顺序快照一致（`src/features/__tests__/toolRegistryOrder.test.ts` 固化快照）

> P2a 实测（2026-11-27）：
> ① 工具数：核心 glob 收集 22（`src/tools` 下 `framework` / `ui` / `__tests__` 三目录排除）；开启态并入 `timekeeper`（order 130）与 `serial-debug`（order 240）共 24，与改造前 `tools` 数组逐项一致。
> ② 顺序快照：24 项 id 序列与改造前数组完全相同（见上条测试文件的 `CORE_ORDER` / `ALL_ORDER`），`order` 无并列。
> ③ G5 分级：**error** = 无默认导出 `defineTool` / 缺 `name` `description` `icon` `component` / `id` 缺失或与目录名不一致 / `id` 重复 / 目录名与特性 id 相交（草稿同样拦）/ `registry.ts` 残留 `defineTool(` 或未用 `import.meta.glob`；**warn** = 目录无 `meta.ts`（未接入草稿，不显示即合法）/ `order` 未声明或重复 / 缺 `keywords`（分类退化）。实测 22 个已登记工具零 error、零 warn。
> ④ 入口判定修正：原按全路径比较 `argv[1]` 与 `import.meta.url`，因仓库经目录联接（Junction）访问时 `import.meta.url` 为 realpath（`assistant`）、`argv[1]` 保留 `assistant1`，导致 `main()` 静默不执行、门禁假绿；改为仓库既有约定的 basename 比较（同 `assert-feature-shed.mjs`）。

### P2b 设置页注册表

- [x] P2b-1 9 个设置页各建 `src/settings/core/registry/pages/<id>.ts`，默认导出 `definePage(...)`
- [x] P2b-2 章节定义拆到 `sections.ts`，配置槽定义拆到 `confSlots.ts`（数据数组 + 注册表统一注册，见实测 ⑦）
- [x] P2b-3 `builtinRegistry.ts` 改为 glob 收集 + 按 `order` 排序（`id` 兜底），删除 `definePage` 字面量
- [x] P2b-4 新增 `scripts/check-settings-registry.mjs`（G6）
- [x] P2b-5 A5 判定：9 页全部由文件提供；顺序一致；`order` 唯一

> P2b 实测（2026-11-27）：
> ① 页面文件化：9 个文件 `pages/{overview,general,appearance,shortcuts,providers,agents,mcp-servers,resource,about}.ts`，`order` 照抄 0/10/20/30/40/50/55/60/70；`builtinRegistry.ts` 305 行 → 166 行，`definePage` 字面量 9 → 0。
> ② 默认落地页处理（方案 A）：`overview` 不进 `builtinPages`，只由 `getOverviewPage()` 静态导出并进入 `pageMap`，与改造前「`builtinPages` 只有 8 项 + `[getOverviewPage(), ...pages]` 拼 pageMap」完全等价；过滤条件用既有常量 `DEFAULT_SETTINGS_PAGE_ID`，`SettingsPageManifest` 类型零改动。
> ③ 常量归属：`DEFAULT_SETTINGS_PAGE_ID` / `AGENT_SETTINGS_PAGE_ID` 移到各自页面文件（`pages/overview.ts` / `pages/agents.ts`）并在 `builtinRegistry.ts` 原地 `export {}` 转发，4 个外部引用（`pageRegistry` / `ConversationView` 等）零改动，且避免「页面文件反向依赖注册表」的循环。
> ④ 等价校验：`settingsSnapshot.golden.test.ts` / `confSlotContract.test.ts` / `startupBoundary.test.ts` 全绿（178 项），快照零差异。
> ⑤ G6 分级：**error** = 页面文件未默认导出 `definePage` / 缺 `categoryId` `label` `icon` `load` / `id` 无法解析或与文件名不一致 / `id` 重复 / `builtinRegistry.ts` 残留 `definePage(` 或未用 `import.meta.glob` / 未把 `DEFAULT_SETTINGS_PAGE_ID` 从 `getBuiltinPages()` 剔除（默认页会漏进导航）；**warn** = `order` 未声明或重复 / 缺 `keywords`。实测 9 页零 error、零 warn。
> ⑥ 顺序快照：`src/settings/__tests__/pageRegistryOrder.test.ts` 固化改造前 8 页序列与 9 个 order 值，断言 `order` 唯一。
> ⑦ 章节/配置槽抽离（P2b-2）：7 个章节定义从 `field/fieldDefinitions.ts` 移到 `registry/sections.ts`（`BUILTIN_SECTIONS` 纯数据数组），3 个配置槽定义从 `builtinRegistry.ts` 末尾移到 `registry/confSlots.ts`（`BUILTIN_CONF_SLOTS` 纯数据数组）；`builtinRegistry.ts` 只保留两行 `for (...) defineSection/defineConfSlot` 统一注册。选纯数据而非「文件内直接调 `define*`」，是为避免 `sections.ts → fieldRegistry → builtinRegistry` 的回环；注册时机仍在 `builtinRegistry` 模块加载时，`getBuiltinSections()` / `getBuiltinConfSlots()` 的调用方（`snapshot.ts` / `initSettingSystem.ts` / 各契约测试）零改动。`fieldDefinitions.ts` 由 377 行降至 327 行，只留 `defineSetting` 定义；`builtinRegistry.ts` 由 166 行降至 162 行。typecheck、171 项设置/启动边界测试、`npm run check`（G6 含）全绿。

### P2c 关闭态复核

- [ ] P2c-1 G10 复核：`src/tools` / `pages` 的 glob 结果不含任何特性 id
- [ ] P2c-2 A6 双向验证：关闭 `timekeeper` / `serial_debug` 时产物无其元数据与文案；开启时功能一致
- [ ] P2c-3 记录 registry chunk 体积变化（R5，不设阈值）

---

## P3 crate 边界（G7）

### P3a 消环（模块内，不新增 crate）

- [x] P3a-1 列出 `runtime ↔ os` 的双向引用点（`use crate::os::` / `use crate::runtime::`）清单
- [x] P3a-2 把被两侧共享的 trait 与类型下沉 `contract/`（仅收 ≥2 使用者共享者，R10）
- [x] P3a-3 消除双向引用：`runtime/**` 无 `use crate::os::`、`os/**` 无 `use crate::runtime::`
- [x] P3a-4 全量测试基线通过后再进 P3b（R6）

> P3a-1 实测（2026-11-28）：双向引用共 **18 处 / 17 文件**，且两个方向消费的**不是同一批符号**（两组独立符号集互相依赖），故消环不是「移动单个符号」，而是把被跨侧消费的符号下沉 `contract/`，让 `contract` 成为两侧公共底座、且自身不依赖任何一侧。
>
> **runtime → os（8 处 / 7 文件）**：`runtime/storage/receipt.rs:107` → `os::path::is_component_prefix`；`runtime/storage/mod.rs:64` → `os::path::tool_output_ref`；`runtime/gateway/context.rs:10` → `os::path::{workspace_membership, WorkspaceMembership}`、同文件 `:424` → `os::path::canonicalize_lenient`；`runtime/gateway/approval_key.rs:130` → `canonicalize_lenient`；`runtime/compact/truncation.rs:2` → `os::footer`；`runtime/compact/mod.rs:161` → `os::output::{truncate_output, OutputLimits, TruncationStrategy}`；`runtime/compact/head.rs:3` → `os::output::human_bytes`。
>
> **os → runtime（10 处 / 10 文件）**：`os/tools/super_read/mod.rs:29`、`os/tools/agent_read/mod.rs:18`、`os/tools/agent_grep/request.rs:8` → `runtime::args::optional_u64`；`os/tools/agent_list.rs:12` → `args::{optional_bool, optional_u64}`；`os/tools/super_edit/mod.rs:31` → `args::{optional_bool, optional_u64, required_u64}`；`os/tools/super_index/mod.rs:19` → `runtime::storage::{dir_tree_stats, purge_tree_files, DirStats, PurgeReport}`；`os/tools/agent_shell/{spawn.rs:8, run.rs:20, mod.rs:26}` 与 `os/mod.rs:26` → `runtime::scratch::ToolScratchStore`。
>
> **下沉候选（R10「≥2 使用者」判定，crate 内计数）**：`path` 5 符号（`is_component_prefix` / `tool_output_ref` / `workspace_membership` / `WorkspaceMembership` / `canonicalize_lenient`，path 子树 96 处 / 16 文件）；`output` 4 符号（`truncate_output` / `OutputLimits` / `TruncationStrategy` / `human_bytes`，99 处 / 9 文件）；`footer`；`args` 3 符号（`optional_u64` / `optional_bool` / `required_u64`，10 处 / 1 文件定义）；`storage::tree` 4 符号（`dir_tree_stats` / `purge_tree_files` / `DirStats` / `PurgeReport`，59 处 / 9 文件）；`ToolScratchStore` trait（18 处）。全部 ≥2 使用者，均符合 R10；未发现单侧独用符号混入。
>
> **环的位置**：`crate::runtime` 反引全部落在 `os/tools/**` 与 `os/mod.rs`；`os/shared/**` 无任何 `crate::runtime` 引用。即环在「工具实现层」，不在 `os` 底层设施层，这是消环可行性的关键前提。
>
> **依赖陷阱（P3a-2 必须按拓扑序解，不能批量搬）**：`runtime::scratch::ToolScratchStore` 依赖 `runtime::storage::{dir_tree_stats, scratch_root_for, session_namespace, DeleteReport, DirStats}`，而 `runtime/storage/mod.rs` 的 `PersistedRef::model_ref` 又调 `os::path::tool_output_ref`（os 侧）。若一次性把 `scratch` / `storage` 搬入 `contract`，会形成 `contract → os::path → …` 的新环。安全顺序：① 先下沉 `os::path::tool_output_ref` 与 `os::output` / `footer`（叶子，无跨侧依赖）→ ② `runtime::args` → ③ `runtime::storage::tree` → ④ 最后 `runtime::scratch::ToolScratchStore`（此时其依赖已在 `contract` 内）。

> **P3a-2 实测（2026-11-28）**：按上条拓扑序实际落地，`git mv` 物理移动以保留历史，`contract` 现为两侧公共底座：
>
> | 原位置 | 新位置 | 说明 |
> | --- | --- | --- |
> | `os/shared/path/**`（6 文件） | `contract/path/**` | 叶子，先搬 |
> | `os/shared/output.rs` | `contract/output.rs` | 叶子 |
> | `os/shared/footer.rs` | `contract/footer.rs` | 叶子 |
> | `os/shared/test_support.rs` | `contract/test_support.rs` | `#[path]` 指向集成测试树，随夹具搬 |
> | `runtime/args.rs` | `contract/args.rs` | 第二步 |
> | `runtime/storage/{naming,tree,retention}.rs` | `contract/storage/**` | 第三步，另建 `contract/storage/mod.rs` 做聚合 |
> | `runtime/scratch.rs` | `contract/scratch.rs` | 第四步（依赖已在 `contract` 内） |
> | `runtime/storage::PersistedRef` | `contract/storage` | 执行中新发现的双消费符号：`contract/result.rs`（`ToolResult::persisted`）与 `runtime/storage` 都要用，R10「≥2 使用者」成立 |
> | `sandbox::SandboxEnforcement` | `contract/sandbox.rs` | 执行中新发现的双消费符号：`contract/trait.rs`（`Tool` 契约）与 `sandbox` 实现两侧都要用；`sandbox/mod.rs` 保留 `pub use` |
>
> 与 P3a-1 候选清单的差异：原清单只列了被**跨侧**消费的符号，执行时发现 `PersistedRef`、`SandboxEnforcement` 属于「被 `contract` 与实现侧同时消费」的第二类共享符号——若不一起下沉，P3b 拆 crate 时 `contract` 仍会反向依赖 `runtime` / `sandbox`。两者均满足 R10，故一并归口。
>
> **路径零变化（K4 前置）**：旧公开路径全部用 `pub use` 转发，40+ 处调用方无需改动——
> `os/mod.rs`：`pub use crate::contract::{output, path}`、`pub(crate) use crate::contract::footer`、`pub use crate::contract::test_support`（`cfg(any(test, feature = "test-support"))`）；
> `runtime/storage/mod.rs`：`scratch_root_for` / `session_namespace` / `PersistedRef` / `result_stats` / `DirStats` / `PurgeReport` / 回收三件套全部 `pub use crate::contract::storage::…`，仅 `naming` 三个 `pub(crate)` 辅助函数改由 `contract::storage` 提供；
> `lib.rs`：`pub use contract::{args, …, scratch}`、`pub use runtime::{…}`，`crate::args` / `crate::scratch` / `crate::storage` 等既有短路径不变。
>
> **P3a-3 实测（2026-11-28）**：全仓 grep 计数归零——
> `crate::os::` 在 `runtime/**` = **0**；`crate::runtime::` 在 `os/**` = **0**（原 18 处全部改为 `crate::contract::…`）；
> `crate::(os|runtime|sandbox|mcp)::` 在 `contract/**` = **0**，即 `contract` 不再反向依赖任何实现侧模块，K1「零内部依赖」在模块层面已成立，P3b 只需物理拆分。
> `os/shared/` 只剩 `fs_util` / `scope` / `walk` / `process_output` / `text_encoding`，`runtime/` 只剩 `compact` / `gateway` / `storage`（仅 `preview` / `receipt` / `sink`）/ `exec` / `pipeline` / `policy` / `question` / `registry`。
>
> **P3a-4 实测（2026-11-28，R6 基线）**：`cargo build -p assistant-tools`、`cargo check --workspace --all-targets`、`cargo clippy -p assistant-tools --all-targets`、`cargo fmt --all -- --check` 均零 error 零 warning；`cargo test -p assistant-tools` 全部通过（353 单元 + 26 集成套件）；`cargo test --workspace` 全绿。`docs/CODE-INDEX.md` 已重新生成（`assistant-tools` 130 文件 / 31458 行，`contract` 23 / 4332）。

### P3b 拆 `assistant-tool-contract`（不做，J6′ / X12）

- [x] P3b-0 **复审结论：不拆**。拆出后 ① 只有 1 个消费者（app 侧消费经 `assistant-tools` 转发，不构成第二个 crate）；③ 所需 `serde` / `serde_json` / `async-trait` / `tokio-util` 本就在 `assistant-tools` 依赖面内，拆出不减包；净效果为「编译单元 +1、公开面 +41 类型」。`contract` 保持 `mod contract;` 私有模块，P3a 已取得的消环收益无需再靠 crate 边界兑现
- [ ] ~~P3b-1 新建 crate 并迁入 `contract/`~~（取消）
- [ ] ~~P3b-2 `pub use` 转发~~（取消，现状已是 `lib.rs` 转发）
- [ ] ~~P3b-3 登记 `members`~~（取消）
- [ ] ~~P3b-4 同步路径常量~~（取消）

> 重开条件（X12）：`contract` 出现第二个 **crate 级**消费者，或 `assistant-tools` 引入一项仅 `contract` 需要且可被 feature gate 跳过的重依赖。

### P3c 拆 `assistant-mcp`（不做，J6′ / X13）

- [x] P3c-0 **复审结论：不拆**。实测与规格假设不符：① `mcp/manager/mod.rs` 依赖 `crate::registry::ToolRegistry`；② `dto_bridge.rs` 反向引用 `crate::mcp::McpServerStatus`，拆出后 `assistant-tools` 必须依赖 `assistant-mcp`，叶节点变中间层（「拆出后引入新反向边」）；③ `sha2` / `hex` 为小包、`tokio-util` 已被 `contract` 占用，依赖裁剪收益 ≈0。`mcp` 留 crate 内用模块边界隔离（`mcp/**` 不出现 `use crate::os::`）
- [ ] ~~P3c-1 新建 crate，只依赖 `contract`~~（取消）
- [ ] ~~P3c-2 app 侧 `use` 路径同步~~（取消）
- [ ] P3c-3 `scripts/check-crate-boundary.mjs`（G7）：**改为纯源码扫描**——四项断言 `runtime/**` 无 `use crate::os::`、`os/**` 无 `use crate::runtime::`、`contract/**` 无 `crate::(os|runtime|sandbox|mcp)::`、`mcp/**` 无 `use crate::os::`；不做 `cargo metadata` 依赖边断言（P3 不新增 crate）

> 重开条件（X13）：`mcp` 的 `ToolRegistry` 依赖被 `contract` 的 trait 对象解耦，**且** `dto_bridge` 不再反向引用 `mcp` 类型。

### P3d 验收与记录

- [x] P3d-1 A7 判定：`runtime ↔ os` 双向引用消失（P3a-3 实测 0/0）；`contract` 不反向依赖实现侧（0）；`cargo build` 与全部既有测试通过（P3a-4 实测）
- [x] P3d-2 更新 `crate-architecture.md` 与 `CODE-STRUCTURE.md` 的 crate 数与统计（A10）：16 crate / 14 内部依赖边 / 规模排序与模块清单按 2026-11-28 实测
- [ ] P3d-3 实测记录：clean / 增量编译耗时前后对比（仅记录，不作验收条件）

---

## P4 命令层薄化（G8）

> P0 修订：实测 `cmd/storage` 只有 `ledger.rs` 1 处原始 SQL（`attachment_refs` × `conversations` LEFT JOIN），其余 28 文件已是纯计算（规格 N11 / §3.5）。本阶段范围收窄为「收口这一处」，不做全量搬移。全主 app 的 SQL 归口另立 P4b。

- [x] P4-1 新建 `assistant-storage/src/ops/ledger.rs`，签名「收 `&Connection`，返回领域结构」（D2）；在 `ops/mod.rs` 登记
- [x] P4-2 把 `cmd/storage/ledger.rs` 的 `.prepare(` + `.query_map(` 与内联 JOIN SQL 搬入 `ops`，**纯搬移单独提交**（I5 / R7）
- [x] P4-3 `cmd/storage/ledger.rs` 只剩取锁 + 调 `ops` + DTO 装配（D1）
- [x] P4-4 复核其余 28 文件无新增 SQL（G8 计数仍为 0），命令名 / 事件名 / DTO 形状零变化（D3）
- [x] P4-5 新增 `scripts/check-cmd-thin.mjs`（G8），接入 `scripts/check.mjs` 前置阶段
- [x] P4-6 A8 判定：G8 全绿；存储相关测试全绿；前端零改动

> P4 实测（2026-11-28）：`ops/ledger.rs` 53 行，只依赖 `std::collections::HashSet` / `rusqlite::Connection` / `crate::{attachment_store, error}`；`cmd/storage/ledger.rs` 的 SQL 与 `query_map` 全部移除，只剩取锁 + 调用 + DTO 装配。

---

## P4b 全主 app SQL 归口（G8 扩范围）

> 用户口径：主 app 直接做 SQL 操作本身不对，表的全生命周期应由存储层 crate 管理。本阶段把 §3.5 的窄范围（仅 `cmd/storage`）扩展为**全主 app**，以 `permission_grants` / `permission_audit` 两张表为核心落地对象（规格 N18 / §3.5 / §5.5）。

- [x] P4b-1 取证：列出主 app 内全部 SQL 落点（`cmd/permission/{grants,audit}.rs`、`adapters/permission_store.rs`、`cmd/conversation/mutate.rs`）与 `assistant-storage` 内部重复的权限表清理逻辑（N18）
- [x] P4b-2 新建 `assistant-storage/src/ops/permission.rs`：主键编码 / 解析、授权列表 / 判定 / 保存、审计追加 / 分页查询 / 过期清理、撤销 / 改作用域 / 全清、会话级清理与全库清理；仅依赖 `rusqlite` + `crate::error`，只收 `&Connection`（D2）
- [x] P4b-3 `ops/mod.rs` 登记 `ledger` / `permission` 两个子模块
- [x] P4b-4 `cmd/permission/{grants,audit}.rs` 的全部 SQL 与事务下沉，命令层只留 DTO 映射、`limit` / `offset` 夹取、摘要计算与目标键组装
- [x] P4b-5 `adapters/permission_store.rs` 的授权判定 / 保存 / 审计写入改为调 `ops::permission`，主键编码规则同步归口
- [x] P4b-6 `cmd/conversation/mutate.rs` 的工作区切换审计改为 `ops::permission::append_audit`，事务边界不变（`unchecked_transaction` 留在命令层作业务流程原子边界）
- [x] P4b-7 `assistant-storage` 内部收敛：`workspaces.rs` / `conversations/{crud,ops}.rs` / `db.rs` 统一调用 `ops::permission`（`clear_session_grants` / `purge_session_grants` / `cleanup_expired_audit`），对外签名不变；`db.rs` 只留表结构、DDL 与迁移
- [x] P4b-8 `boot/build/maintenance.rs` 的启动清理改调 `ops::permission::cleanup_expired_audit`
- [x] P4b-9 G8 门禁扩范围：`check-cmd-thin.mjs` 扫描主 app 全部 `cmd/**` + `adapters/**`（`#[cfg(test)]` 段除外），并断言权限表 SQL 只出现在 `ops/permission.rs`（DML）与 `db.rs`（DDL / 迁移 / `pragma_table_info` 列探测）
- [x] P4b-10 A8 判定：全 workspace 编译通过；`assistant-storage` 全量测试通过；主 app lib 226 测试通过（含 15 个 permission 用例）；前端零改动

> P4b 实测（2026-11-28）：`ops/permission.rs` 619 行（含 9 个边界单测）；主 app 侧 4 个文件的 SQL 计数归零；`check-cmd-thin.mjs` 扫描主 app 167 文件 / 存储 crate 25 文件通过。探针验证：在 `src-tauri/src/` 放入含 `conn.execute("DELETE FROM permission_grants")` 的临时文件后门禁报 2 处越界（SQL DELETE + rusqlite 读写 API），删除后恢复通过。
>
> 依赖方向复核：`ops` 只 `use rusqlite` + `crate::{error, attachment_store, db}`（后者仅测试内）；`assistant-storage` 内部与主 app 侧均为「外层 → ops」单向调用，无反向依赖。

---

## P5 持续体检（无终止点）

- [ ] P5-1 把「新增 ≥900 非空行文件即触发职责数判定」写入项目规则或 CI 提示（J8），触发源统一为 `npm run docs:index -- --summary`，不另写扫描脚本
- [ ] P5-2 每次体检结论追加到本清单「P5 体检记录」段，含日期、文件、职责数、结论

---

## P0 结论（2026-11-27 实测）

| 项 | 结论 |
|---|---|
| ≥900 非空行候选（来源 `docs:index` 初筛 + 补算） | 前端生产文件最大 2,026 行（`src/tools/password-generator/effWordlist.data.ts`，纯词表数据，职责数 1 → 不动）；`src/features/canvas/CanvasViewport.tsx` 1,099 行（职责数 ≥2，属 canvas 特性，归 P5 体检）；`src/services/stream/turnOrchestrator.ts` 582、`src/chat/ConversationView.tsx` 549、`src/vault/core/slices/vaultSyncSlice.ts` 536 → 均 <900，不触发。Rust 侧候选 `assistant-tools/os`（17,347 行 / 70 文件，已按域分目录）与 `assistant-providers/openai/responses_stream.rs`（743 行，职责数 1）→ 不动 / 归 P5。结论：本规格四个根因之外无 ≥900 行且职责 ≥3 的候选，P5 从零基线开始 |
| 未统计的 9 个文案域叶子键 | `common` 101 / `observation` 90 / `history` 88 / `canvas` 66 / `orch` 32 / `command` 18 / `workspace` 12 / `screenshot` 12 / `mini` 4；含已统计四域合计 2,082，两语言完全一致（`check-i18n-parity` 现全绿：2 语言包 / 2,082 键） |
| G8 基线（SQL / rusqlite 计数） | **1 处**：`cmd/storage/ledger.rs` 的 1 个 `.prepare(` + 1 个 `.query_map(` + 内联 `LEFT JOIN attachment_refs × conversations`；其余 28 个 `.rs` 文件计数为 0。`cmd/storage` 合计 6,064 非空行 / 29 文件 |
| G9 基线（前后端 locale 差异） | **前提不成立**：Rust 侧不是前端副本。前端 13 域 / 2,082 键；Rust 10 域 / 49 键（`app`/`tray`/`orb`/`chat`/`conversation`/`window`/`timekeeper`/`error`/`agent`/`agent_mode`），交集为空（`onlyRust` 49 / `onlyFe` 2,082）。Rust 两语言自身键集一致（各 49）→ G9 改为「Rust 目录内双语一致」，可直接启用 |
| 既有门禁基线（默认态 / slim 态） | 默认态：`check-i18n-parity` 通过（2 语言包 / 2,082 键）。`npm run docs:index` / `npm run probe:structure` 均退出 0（后者产出 `temp-backup/structure-probe.md`）。slim 态：未在本轮重跑（依赖 `npm run build` 与 `cargo test`，成本高），沿用 CI 最近一次全绿记录；P2c 开工前需在本机重跑一次 `VAULT_ENABLED=0 TIMEKEEPER_ENABLED=0 SERIAL_DEBUG_ENABLED=0 npm run build` + 三条 `assert-feature-absent` 探针 |
| 附加发现（规格未覆盖） | ① 12 处硬编码 locale JSON 路径（N16）；② `src/tools/{serial_debug,timekeeper}` 与 `config/features.json` id 相交，G5 现状即红（N17）；③ `src/tools` 有 `framework` / `ui` / `__tests__` 三个非工具目录，G5 需排除名单；④ `registry.ts` 实为 375 行 / 25 处 `defineTool(`（24 调用 + 1 定义）、26 处 `lazyWithRecovery`；⑤ `builtinRegistry.ts` 306 行 / 274 非空 / 9 处 `definePage`（与规格一致） |

## P5 体检记录（待填）

| 日期 | 文件 | 非空行 | 职责数 | 结论 |
|---|---|---|---|---|
| — | — | — | — | — |