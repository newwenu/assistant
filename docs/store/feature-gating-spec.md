# 特性门控规格

| 项 | 值 |
| 状态 | 规格（定义终态与可失败判定，不含实施记录） |
| 日期 | 2026-11-28（与 §2 事实基线逐条核对日期一致） |
| 取代 | 《feature-optional-binary-spec》（已归档）：该文基线停留在 N=1（仅 vault），其 D2 阻塞点、预置判据、生成器触发判据均已失效；本文按 N=3 现状重写，编号空间独立，旧文 R/B/F 编号作废 |
| 关联 | 拆分判据：`docs/principle/CODE-SPLIT-PRINCIPLE.md`（只引用不复述）；一致性去重：`docs/store/I83-consistency-gate-elimination-design.md`；启动分层：I75-startup-layering-spec（已归档，窗口单一来源的出处） |
| 影响面 | `config/features.json`、`config/presets.json`、`src-tauri`（`Cargo.toml` / `lib.rs` / `feature_mounts.rs` / `feature_plugins/` / `cmd/mod.rs`）、`src/features/`、`src/tools/framework/registry.ts`、`scripts/`、`.github/workflows/ci.yml` |

本文只回答三件事：一个特性**怎么被关掉**（§3）、关掉这件事**凭什么算成立**（§5）、哪些诉求**不许**用特性表达（§6）。选型论证在 §4，操作序列在 §7，验收在 §8。

## 0 结论速览

| 结论 | 内容 |
|---|---|
| 成立 | 声明层单源（`config/features.json`，N=3）；后端 cfg 收敛为每特性 3 行；前端「编译期字面量守卫 + 动态 import」；关闭态证据三层（编译 / 依赖图 / 产物）已在 CI 常驻 |
| 已修 | `config/presets.json` 的 `full` 预置漏 `serial_debug`（清单由 N=1 扩到 N=3 时未同步），并补 `serial-debug-only`；见 §2.5 |
| 已补 | 三条数据类常驻门禁：F11 预置一致性、F12 CI lane 集合覆盖、F13 按特性增长的手工表键集合闭包；见 §5.1 |
| 维持否决 | 「清单 → 挂载表 / 前端 loader 生成器」：两条旧触发判据已命中，但按「可机械生成行数」重评后仍否决，判据已改写；见 §4.3 |
| 已解除 | D2 的静态窗口阻塞：`tauri.conf.json` 的 `windows` 已为空数组，窗口规格唯一来源在 `assistant_config::window_spec`；见 §6.1 |

## 1 口径与基线纪律

### 1.1 三条自由度

| 编号 | 自由度 | 回答的问题 | 承载机制 | 本文范围 |
|---|---|---|---|---|
| D1 | 功能集合 | 编译进不编译进 | 清单 + Cargo feature + 一对互斥 cfg 块 + 遍历挂载 | 主体（§3–§5） |
| D2 | 形态 | 同一个二进制怎么跑 | 运行期建窗 / 托盘 / 视图注册 | 只定边界（§6.1） |
| D3 | 产物 | 打几个包、各自发 | 多 package，各自 `tauri.conf.json` | 只定边界（§6.2） |

D1 的判定标准只有一条：**关闭态下，该特性的代码、文案、依赖都不在产物里，且这件事由可失败断言证明**。

### 1.2 编号空间

`R*` 终态规则；`B*` 后端门禁（`src-tauri/tests/assembly_contract.rs`）；`A*` 后端静态装配断言（同上文件）；`F*` 前端门禁（`src/features/__tests__/coreBoundary.test.ts`）；`S*` 独立脚本门禁（`scripts/`）；`CI-*` CI lane；`X*` 尚未落地的门禁（当前为空，登记后即转为正式编号）；`AC*` 验收判定。

### 1.3 基线纪律

- 表头「日期」必须等于 §2 事实基线的**逐条核对日期**。正文任何一条事实变更而日期未变，即视为文档缺陷，按缺陷处理。
- §2 每条事实必须能落到具体文件或具体测试名，不接受「约」「大概」「应该」。
- 旧文失真的根因不是写错一次，而是**只改正文、从不改日期**：日期停在 N=1 阶段，读者据此判断「文档是最新的」，实际基线已落后两个特性。本文以日期与基线绑定作为防复发手段。
- 本文不复述其它文档的条款：拆分判据引用 `docs/principle/CODE-SPLIT-PRINCIPLE.md`，窗口规格引用 I75-startup-layering-spec（已归档）。

## 2 事实基线（2026-11-28 逐条核对）

### 2.1 声明层

| 事实 | 现状 |
|---|---|
| 清单 | `config/features.json` 三条：`vault` / `timekeeper` / `serial_debug`，每条只写 `default: true` |
| Cargo 集合 | `[features] default = ["vault", "timekeeper", "serial_debug"]`；`vault = ["dep:assistant-vault", "dep:assistant-sync", "dep:assistant-security"]`、`timekeeper = ["dep:assistant-clock"]`、`serial_debug = ["dep:assistant-serial"]` |
| 派生值 | env = `<ID 大写>_ENABLED`；cargo feature = id 原样；ACL 名 = id 的 `_` 换 `-` |
| 消费方 | `vite.config.ts` 与 `vitest.config.ts`（共用 `scripts/feature-manifest.mjs`）、`scripts/feature-build.ps1`、`src/features/__tests__/coreBoundary.test.ts`、`src-tauri/tests/assembly_contract.rs` |
| 双侧断言 | 前端「清单 schema v2」与后端 `b2_manifest_schema_and_implicit_features` 同时校验 id 正则、闭键、派生值逐字一致 |

### 2.2 后端装配

| 事实 | 现状 |
|---|---|
| 挂载表 | `src-tauri/src/feature_mounts.rs` 单张 `MOUNTS` + 单入口 `mounts()`，3 个表项，文件内零 `#[cfg]`；该文件由 `scripts/gen-feature-assembly.mjs` 从 `config/features.json` 生成（表项按 id 字典序，改清单键序不产生哈希漂移），生成物入库并由 `contract:check` 校验 |
| 表项字段 | `FeatureMount { id, plugin, on_setup, on_exit }`，四项皆必填 |
| 特性 capability | `src-tauri/capabilities/<id>.json` 三个，同样由 `scripts/gen-feature-assembly.mjs` 生成（最小面 `permissions: ["<id>:default"]`，`windows` 默认 `["main","orb"]`、`serial_debug` 覆盖 `["main"]`）；`capabilities/default.json` 为 core 权限面，手写不生成 |
| 插件边界 | `src-tauri/src/feature_plugins/` 三个 `<id>_plugin.rs` + `mod.rs` 三条 `pub(crate) mod <id>_plugin;`，目录内零 `#[cfg]` |
| 互斥块 | 每个插件文件一对 `#[cfg(feature = "<id>")] mod mounted` / `#[cfg(not(feature = "<id>"))] mod mounted`，块外 `pub(crate) use mounted::{init, on_exit, on_setup}` |
| cfg 预算 | 每特性后端 cfg 行数 = 3（插件 2 + `cmd/mod.rs` 1），上限 `FEATURE_CFG_LIMIT = 3` |
| 命令模块 | `cmd/mod.rs` 每特性恰好一行 `#[cfg(feature = "<id>")] pub(crate) mod <id>;`（`b6` 断言行数与清单条数相等） |
| 插件派生 | `build.rs` 用 `read_dir` 扫 `feature_plugins/*_plugin.rs`，派生插件名（连字符）与 ACL 命令表；**不读** `CARGO_FEATURE_*` |
| 插件注册 | `plugins.rs` 遍历 `crate::feature_mounts::mounts()` 逐个 `builder.plugin((mount.plugin)())` |
| 启动期 | `boot/build/state.rs` 的 `feature_on_setup` 资源遍历 `mounts()` 调 `on_setup`：单个失败只记日志，全部失败才向本阶段报错 |
| 退出期 | `lifecycle.rs` 遍历 `mounts()` 调 `on_exit` |
| 装配层 | `lib.rs` 只有 `mod feature_plugins;` 与 `mod feature_mounts;`，整文件 ≤ `LIB_RS_LINE_LIMIT = 40` 行 |

### 2.3 前端装配

| 事实 | 现状 |
|---|---|
| 装配入口 | `src/features/registry.ts` 保留常驻段（`observation` / `orchestration`），特性条件分支由 `src/features/registry.features.generated.ts` 承接：`scripts/gen-feature-assembly.mjs` 逐条产出 `if (__<ENV>__) { const { <x>Module } = await import("./<id>/module"); modules.push(...) }`，按清单顺序（模块聚合顺序有语义）。生成器**不得**产出 loader map（对象恒构造会使 `import()` 逃过 define 替换后的 DCE） |
| 非特性模块 | `observation` / `orchestration` 两条无条件 `await import`，不参与特性体系 |
| 聚合 | `aggregate(modules)` 统一产出 `tools` / `confs` / 其余设置输入；`setFeatureTools` 是**聚合级**回填，不存在按特性手写的装配分支 |
| 工具真源 | core 工具由 `import.meta.glob<ToolMetaModule>("../*/meta.ts")` 收集，glob 根在 `src/tools/`，特性工具目录在其之外，关闭态零收集 |
| 类型声明 | `src/featureFlags.generated.d.ts` 三条 `declare const __<ENV>__: boolean`（生成物，按 id 字典序）；`src/vite-env.d.ts` 只保留手写面（`__BUILD_DATE__` / `Window`） |
| 探针前缀 | `FEATURE_PROBE_PREFIX` 只登记工具型：`timekeeper` / `serial_debug` → `tools`；未登记的特性走缺省 `settings` |
| 足迹豁免 | `FEATURE_FOOTPRINT_ALLOWLIST` 共 6 条、落在 4 个文件：`vault` 4 条（`cmd/mod.rs`、`protocol/events.rs`、`app_dirs/registry.rs`、`settings/pages/storage/lexicon.ts`），`timekeeper` 1 条、`serial_debug` 1 条（均 `cmd/mod.rs`）；豁免粒度是行，每条必须带非空 `reason` |

### 2.4 门禁与 CI

| 层 | 载体 | 条数 | 覆盖 |
|---|---|---|---|
| 后端静态装配 | `assembly_contract.rs` `a1`–`a8` | 8 | `ipc.rs` 无 cfg；cfg 只允许在边界文件；`lib.rs` 装配层；插件注册与 ACL 双向一致；解析地板；命令注册分区；命令表与 build ACL 一致；conf applier 分组 |
| 后端规则 | 同上 `b1`–`b12`（`b2` 拆成漂移与 schema 两条） | 13 | 挂载表无 cfg；清单漂移 + 清单 schema；调用方不点名特性；cfg 预算与互斥块；关闭块镜像签名；`cmd/mod.rs` 行数；单表单入口；capability 拆分；单 handler 块；capability 最小权限；单 package 单产物；命令前缀 |
| 前端 | `coreBoundary.test.ts` | 12 条 `it` | 扫描产物非空；清单 schema v2；装配点齐备；装配点双向一致；core 足迹冻结；CI lane 集合覆盖；三张手工表键集合闭包；`registry.features.generated.ts` 只允许守卫 + 动态 import；`featureFlags.generated.d.ts` 声明齐备；调用方不点名特性；特性契约不回流主契约；关闭态产物无特性专有字符串 |
| 脚本 | `scripts/` | 4 + 1 自测 | `feature-bundle-guard.mjs`（Vite `generateBundle` 产物图断言，含负向自测）；`assert-feature-absent.mjs`（字符串探针）；`assert-feature-shed.mjs`（normal-edge 依赖图，含负向自测）；`check-tool-registry.mjs`（core 工具目录与清单 id 不相交）；`feature-manifest.mjs` 的 `presetProblems()` 由 `feature-manifest.test.mjs` 常驻断言（正向 + 6 条负向） |
| CI | `.github/workflows/ci.yml` | 4 类 lane | 前端（typecheck / format / eslint / test + full 构建 + slim 构建 + 三条探针）；Rust matrix（ubuntu + macos 的 fmt、沙箱用例、workspace 用例）；Linux 额外（`contract:check`、slim `cargo check`、slim `assembly_contract`、`assert-feature-shed`）；三条单特性 lane（各 `check` + `assembly_contract` + `assert-feature-shed`） |
| 平台策略 | 同上文件头 | — | Windows 不进 CI（开发机覆盖）；关闭态硬证据只在 Linux 产出 |

要点：关闭态证据必须**在关闭态下跑**。full lane 通过不构成任何关闭态证据——`workspace` 全量测试会把特性 crate 自身编译进去，因此后端关闭态一律用 `-p assistant-app --no-default-features`。

### 2.5 变体与预置

| 事实 | 现状 |
|---|---|
| 隐式两态 | `full` = 清单 `default` 集合；`slim` = 空集合，由清单直接表达 |
| 预置文件 | `config/presets.json` 五条：`full` / `slim` / `vault-only` / `timekeeper-only` / `serial-debug-only` |
| 预置校验 | 只允许 `features` 键；`features ⊆` 清单；`full` == 全集；`slim` == 空；`-Preset` 与 `-Features` / `-Without` 互斥 |
| 预置常驻断言 | F11：`presetProblems()` 由 `scripts/feature-manifest.test.mjs` 常驻执行，比 `feature-build.ps1` 的 `Get-PresetFeatures` 更严（另查重复特性、每特性至少一条单特性预置、空表即失败），不再依赖「有人用 `-Preset` 才校验」 |
| 构建入口 | `scripts/feature-build.ps1`，`-Task` ∈ `dev|build|check|test|lint|typecheck|clean`，`-Target` 为 rust target triple（不复用为变体名） |
| 已修缺陷 | 修复前 `full: ["vault", "timekeeper"]`，与清单全集不一致，`-Preset full` 必抛「预置 full 必须等于清单全集」。根因：预置校验只在 `-Preset` 被使用时执行，CI 不走 presets，漂移无门禁 → 补 F11 常驻断言 |

### 2.6 旧文失效条目对照

| 旧文结论 | 现状 | 处置 |
|---|---|---|
| 基线 N=1，仅 vault | N=3（vault / timekeeper / serial_debug） | 全文按 N=3 |
| 预置「N≥2 才启用」 | 已启用，五条；且曾因未同步而漂移 | 转为 R24 + F11 |
| D2 被静态窗口阻塞 | `tauri.conf.json` 的 `windows` 为空数组，窗口规格唯一来源 `assistant_config::window_spec`，`window/create.rs` 为唯一建窗路径 | 阻塞解除，§6.1 只留残余点 |
| 装配点 7 条 | 仍 7 条，但路径已变：`window.rs` → `window/mod.rs`，`boot/setup.rs` → `boot/build/state.rs` | §2.2 / §3 |
| 调用方遍历化一份清单 | 现为两份：后端 `CALLER_FILES` 8 条 + 前端 `TRAVERSAL_FILES` 12 条 | §2.4 |
| 足迹豁免 2 条 | 6 条、落在 4 个文件；`vault` 的 4 条属历史豁免，新特性不得复制 | §2.3 / §7.1 |
| 生成器触发「挂载表 ≥3」 | 已命中（3 个表项），但重评后仍否决，判据改写为「可机械生成行数」 | §4.3 |
| 探针前缀固定 `settings` | 按特性前缀表，工具型特性用 `tools` | §2.3 / R17 |
| CI 只有 vault 单特性 lane | full / slim + 三条单特性 lane；Windows 仍不进 CI | §2.4 |
| 新增特性 7 步 | 11 步（新增预置、CI lane、探针前缀三处） | §7.1 |

## 3 终态规则

### 3.1 清单（R1–R5）

| 编号 | 规则 | 失败后果 |
|---|---|---|
| R1 | 清单条目只承载 `default` 布尔；闭键；id 满足 `^[a-z][a-z0-9_]*$`；出现未知键即失败 | 清单成为第二真源，派生值不可预测 |
| R2 | 三个派生值（env / cargo feature / ACL 名）由 id 唯一确定；显式写出时必须逐字相等 | 前后端与 capability 三处各自算名，静默错配 |
| R3 | `default` 集合 = 默认构建集合；当前产品默认 = 全集 | 默认构建与发布集合分叉而无记录 |
| R4 | 清单不承载 `requires` / `windows` / `product` / 图标 / cargo 参数 / 产物名 | 特性体系变成打包配置仓库 |
| R5 | 清单特性所拥有的 optional 依赖必须用 `dep:` 引用 | 产生未声明的隐式 feature，清单与 Cargo 集合不可比 |

### 3.2 后端（R6–R13）

| 编号 | 规则 | 失败后果 |
|---|---|---|
| R6 | `#[cfg]` 只允许出现在 `cmd/mod.rs` 与 `feature_plugins/<id>_plugin.rs` | cfg 撒到业务代码，真删除退化为条件编译 |
| R7 | 每特性后端 cfg 行数 ≤ `FEATURE_CFG_LIMIT = 3` | 特性成本不可度量，审查疲劳 |
| R8 | 插件文件一对互斥块，块外 `pub(crate) use mounted::{init, on_exit, on_setup}`；关闭块必须镜像启用块签名 | 关闭态缺符号或签名漂移，错误从编译期推迟到运行期 |
| R9 | 插件注册命令以 `crate::cmd::<id>::` 前缀；插件名由 `build.rs` 派生为连字符形式 | 关闭态 ACL 引用了不存在的命令 |
| R10 | `register_conf_applier` 只在启用块内调用 | 关闭态注册了空 applier，配置语义静默缺失 |
| R11 | `feature_mounts.rs` 零 cfg、单表、单入口；四个字段齐全；**表序即插件 setup 顺序**，特性之间不得依赖彼此的初始化顺序（出现依赖先改设计，不得靠排序解决） | 挂载表退化为隐式语义容器 |
| R12 | `lib.rs` 装配层只留两行 `mod`，整文件 ≤ 40 行 | 装配层随 N 线性膨胀，回归到逐特性改动 |
| R13 | `build.rs` 按目录遍历派生；不读 `CARGO_FEATURE_*`；不生成 `capabilities/*.json`；不用 `OUT_DIR` + `include!` 生成装配块 | 关闭态 capability 解析失败；或生成物逃出源码扫描与 review |

### 3.3 前端（R14–R19）

| 编号 | 规则 | 失败后果 |
|---|---|---|
| R14 | `registry.ts` 只允许「字面量守卫 + 动态 import」；禁止静态 import 特性模块、禁止 `import.meta.glob("./*/module.ts")`、禁止运行期 `flags[id]` 查表 | 关闭态 chunk 仍在产物里，或常量折叠失效 |
| R15 | 每特性 `src/features/<id>/module.ts` 导出 `FeatureModule`；装配由聚合层统一处理（tools → `setFeatureTools`，confs → `registerConfSlot`，其余 → `bindExtensionInput`），不得按特性手写装配分支 | 新增特性必须改公共文件，且漏接无告警 |
| R16 | 特性契约类型留在特性契约域，不得 import `@/types/protocol.contract` | 关闭态特性类型回流主契约 |
| R17 | 关闭态产物图不得含 `src/features/<id>/` 模块；字符串探针按前缀（缺省 `settings`，工具型 `tools`） | 产物图断言与文案断言双双失效 |
| R18 | 纯前端工具走工具注册表、纯设置项走设置注册表，不占 cargo feature | 为一行前端代码新增 cargo feature |
| R19 | `vite-env.d.ts` 每条特性一条 `declare const __<ENV>__: boolean`，与清单双向一致 | 守卫常量无声明，或声明残留于已下线特性 |

### 3.4 capabilities（R20–R22）

| 编号 | 规则 | 失败后果 |
|---|---|---|
| R20 | `capabilities/default.json` 不得出现 `<id>:*`；每特性 `<id>.json` 的 `permissions` 只允许 `<id>:*`（白名单为空） | 特性权限被授予核心窗口 |
| R21 | 特性 capability 的 `windows` ⊆ `WINDOW_SPECS` 的标签集合 | 引用了不存在的窗口标签 |
| R22 | 关闭态保留 `<id>.json` 与 ACL 惰性声明（`build.rs` 无条件声明 `<id>:default`） | **这是有意残余**：删掉会让 slim 产物因缺 ACL 启动失败；不是遗漏，不得作为「清理项」删除 |
| R22a | `<id>.json` 由 `scripts/gen-feature-assembly.mjs` 无条件覆盖全部特性生成（`permissions` 只含 `<id>:*`，`windows` 取「默认 `["main","orb"]` + 逐特性覆盖表」，`serial_debug` 覆盖为 `["main"]`）；`default.json` 不生成；生成物入库并由 `contract:check` 校验 | 手写漂移；窗口作用域的语义层无静态门禁（`b10` 只校验标签 ⊆ `WINDOW_SPECS`） |

### 3.5 变体与预置（R23–R25）

| 编号 | 规则 | 失败后果 |
|---|---|---|
| R23 | 任何非默认变体一律 `--no-default-features` + 显式 `--features`；不得依赖 `default` 隐式并集 | 变体集合不可枚举，关闭态证据失真 |
| R24 | `presets.json` 只允许 `features` 键；`⊆` 清单；`full` == 全集；`slim` == 空；每特性至少一条单特性预置；`-Preset` 与 `-Features` / `-Without` 互斥 | 预置与清单漂移（§2.5 已发生一次） |
| R25 | 并行构建多个变体必须各自独立 `CARGO_TARGET_DIR` 与 `dist` | feature 变化不触发重编，拿到上一变体产物 |

### 3.6 产物（R26）

| 编号 | 规则 | 失败后果 |
|---|---|---|
| R26 | 持有 `tauri.conf.json` 的 package 恰一份，其 `src/` 下恰一处 `generate_context!`；多产物必须新建 package | 同 package 承载两套 conf / ACL / 契约语义 |

## 4 挂载形态选型

### 4.1 保留项（不因「优化」而改动）

| 保留 | 理由 |
|---|---|
| 清单 + Cargo feature + `dep:` | 真删除的唯一载体；关闭态才能既无代码又无依赖 |
| 一对互斥 cfg 块 + 块外 `pub(crate) use` | 关闭态必须仍能编译出同签名空实现，否则 `mounts()` 无法无 cfg 遍历 |
| 无 cfg 的单一挂载表 | 把「哪些特性存在」收敛成一处可读数据；遍历化让调用方零特性名 |
| 编译期字面量守卫 + 动态 import | 常量折叠后整块被移除，是前端真删除的唯一可靠形态 |
| 插件边界集中在 `feature_plugins/` | 一个目录看完所有特性入口；cfg 白名单可机械断言 |
| 聚合级装配（`setFeatureTools` / `registerConfSlot`） | 装配代码与 N 解耦：新增特性不需要改公共装配逻辑 |

### 4.2 否决项（含 N=3 重评）

| 项 | 判定 | 理由 |
|---|---|---|
| `import.meta.glob("./*/module.ts")` 替代守卫 | 否决 | glob 命中即进入产物图，关闭态仍有 chunk |
| 运行期 `flags[id]` 查表 | 否决 | 失去常量折叠，动态 import 无法消除；且违反类型安全规范 |
| `inventory` / `linkme` 分布式注册 | 否决 | 新增依赖、链接段机制、顺序不可控 |
| 挂载表降为 2 字段 | 否决 | 启动顺序与退出清理退化为框架隐式语义 |
| 把插件装配整体搬进特性 crate | 否决（当前） | core 仍需一行 `mod` 与一个表项，cfg 只是换文件；N=3 下无净收益 |
| `cmd/<id>/` 迁到 `src/<id>/` 以归零 `cmd/mod.rs` | 否决（当前） | 为 1 行收益改 4 处路径解析口径；路径稳定优先 |
| `build.rs` 按 `CARGO_FEATURE_*` 门控插件声明 | 否决 | 关闭态 capability 引用的 `<id>:default` 会解析失败 |
| 在 `build.rs` 生成 `capabilities/*.json` | 否决 | 自修改源码树，生成物脱离 review |
| `OUT_DIR` + `include!` 生成装配块 | 否决 | 源码扫描覆盖不到，cfg 逃逸门禁；IDE 不可导航 |
| 宏 `feature_mounts!` 声明式生成表项 | 否决（N=3） | 稳定 Rust 无 `concat_idents`，要用单 ident 生成表项就必须在 `feature_plugins/mod.rs` 再加一层同名别名 mod（`pub(crate) mod <id> { pub(crate) use super::<id>_plugin::*; }`），`mod.rs` 与 cfg 白名单语义复杂化；净省约 9 行，换来第二层导航。触发：N≥6 |
| 预置组合写入产物名 / cargo 参数 / 图标 | 否决 | 与清单并列成第二真源 |

### 4.3 生成器触发判据（改写）

旧判据四条中有两条已命中（挂载表条目 ≥3、同一特性 core 侧声明 ≥2），但仍否决，原因是判据测的是**行数**，而生成器的收益取决于**可机械生成的行数**：

| 旧判据 | 现状 | 重评结论 |
|---|---|---|
| 挂载表条目 ≥ 3 | 3 个表项 | 单表项结构体字面量展开为 6 行，共 18 行；生成器需脚本 + 漂移门禁 + 入库生成物（第三态），净负 |
| `build.rs` 需要第二套派生规则 | 未命中（仍是一套目录遍历） | 保持 |
| `cmd/mod.rs` cfg 行数 ≥ 6 | 3 行 | 保持 |
| 同一特性 core 侧 ≥ 2 处声明 | 命中（`vault` 4 处足迹） | **判据作废**：这些是域特异集成点（事件枚举变体、目录注册、词表条目），生成器无法安全产出；行数增长不等于可生成 |

新判据（满足任一才重评）：

| 判据 | 说明 |
|---|---|
| 单表项机械行数 ≥ 20（即挂载表条目 ≥5 且字段 ≥4） | 手写成本越过生成器总成本 |
| 出现第二种「按特性机械展开」的装配点（如窗口/托盘也需逐特性登记） | 一处生成可同时覆盖两处，边际成本才下降 |
| `build.rs` 需要第二套派生规则 | 按目录遍历已不足以覆盖 |
| `cmd/mod.rs` cfg 行数 ≥ 6 | 单文件 cfg 密度触发审查疲劳 |

结论：生成器在当前 N=3 下收益为负；判据由「行数」改为「可机械生成行数」，避免再次出现「判据命中却无法据此决策」的悬空状态。

### 4.4 本次采纳的低成本调整（只改文档口径，不改代码）

| 调整 | 落点 |
|---|---|
| 显式写明「表序即插件 setup 顺序，特性间不得依赖彼此初始化顺序」 | R11 |
| 显式写明 `on_setup` 失败聚合语义（单个失败记日志、全部失败报错） | §2.2 |
| 显式写明 capability 关闭态残余是设计而非遗漏 | R22 |
| 把「预置漂移」登记为门禁缺口而非一次性数据修正 | F11 |

## 5 门禁设计

### 5.1 已有门禁（编号 → 断言 → 落点）

| 编号 | 断言 | 落点 | 关闭态适用 |
|---|---|---|---|
| A1 | `ipc.rs` 是纯核心注册表，零 `#[cfg]` | `assembly_contract.rs` | 是 |
| A2 | `#[cfg]` 只允许出现在 `cmd/mod.rs` 与 `feature_plugins/<id>_plugin.rs` | 同上 | 是 |
| A3 | `lib.rs` 装配层 ≤ 40 行且只含两行 `mod` | 同上 | 是 |
| A4 | 插件注册与 ACL 授予双向一致 | 同上 | 是 |
| A5 | 解析地板：清单 / 插件 / 命令解析为空即失败 | 同上 | 是 |
| A6 | 命令注册分区（core 与特性分组不混） | 同上 | 是 |
| A7 | 插件命令表与 `build.rs` 派生 ACL 一致 | 同上 | 是 |
| A8 | conf applier 分组与配置结构体一致 | 同上 | 是 |
| B1 | 挂载表零 cfg | 同上 | 是 |
| B2 | 清单漂移（装配点 ↔ 清单双向）+ 清单 schema 与隐式 feature | 同上 | 是 |
| B3 | `CALLER_FILES` 8 条调用方不出现特性名 | 同上 | 是 |
| B4 | cfg 预算 ≤3 且互斥块成对 | 同上 | 是 |
| B5 | 关闭块镜像启用块签名 | 同上 | 是 |
| B6 | `cmd/mod.rs` cfg 行数 == 清单条数 | 同上 | 是 |
| B7 | 单挂载表、单入口 | 同上 | 是 |
| B8 | capability 按特性拆分（`default.json` 不含 `<id>:*`） | 同上 | 是 |
| B9 | 每插件单 handler 块 | 同上 | 是 |
| B10 | 特性 capability 最小权限 | 同上 | 是 |
| B11 | 单 package 单产物 | 同上 | 是 |
| B12 | 插件命令使用 `crate::cmd::<id>::` 前缀 | 同上 | 是 |
| F1 | 扫描产物非空（core 文件 + 声明特性） | `coreBoundary.test.ts` | 是 |
| F2 | 清单 schema v2（id / 闭键 / 派生值） | 同上 | 是 |
| F3 | 装配点齐备（`vite-env` / `registry.ts` / 模块 / Cargo / 插件 / 表项 / capability） | 同上 | 是 |
| F4 | 装配点集合与声明特性双向一致 | 同上 | 是 |
| F5 | core 足迹被冻结（豁免按行登记） | 同上 | 是 |
| F6 | `registry.ts` 只允许动态 import + 编译期守卫 | 同上 | 是 |
| F7 | 关闭态产物图无特性模块 | `feature-bundle-guard.mjs`（Vite 插件） | 是 |
| F8 | 调用方不点名特性（前端 12 条） | `coreBoundary.test.ts` | 是 |
| F9 | 特性契约类型不回流主契约 | 同上 | 是 |
| F10 | 关闭态产物无特性专有字符串 | `assert-feature-absent.mjs` | 是 |
| F11 | 预置一致性：`presets ⊆` 清单、`full` == 全集、`slim` == 空、每特性至少一条单特性预置 | `presetProblems()`（`scripts/feature-manifest.mjs`）+ `scripts/feature-manifest.test.mjs` | 是 |
| F12 | CI lane 集合覆盖：每个 id 各有 `--features <id>` 的 `check` / `assembly_contract` / `shed` lane、各有一条字符串探针（工具型带 `--prefix tools`）、slim 构建逐个 `<ENV>=0` | `coreBoundary.test.ts`（读 `ci.yml`） | 是 |
| F13 | 按特性增长的三张手工表（`FEATURE_FOOTPRINT_ALLOWLIST` / `FEATURE_PROBE_PREFIX` / `FEATURE_ALIASES`）键集合闭包：允许表必须逐特性登记（无豁免也写空数组），前缀表与别名表只能 ⊆ 清单 | `coreBoundary.test.ts` | 是 |
| S1 | core 工具目录名与清单 id 不相交 | `check-tool-registry.mjs` | 是 |
| S2 | normal-edge 依赖图无禁用特性的 `dep:` crate | `assert-feature-shed.mjs` | 是 |
| CI-1 | 前端 full 构建（F7 不误报） | `ci.yml` | — |
| CI-2 | 前端 slim 构建（三 env=0）+ 三条探针 | 同上 | 是 |
| CI-3 | 后端 slim `check` / `assembly_contract` / `shed`（Linux） | 同上 | 是 |
| CI-4 | 三条单特性 lane（`check` + `assembly_contract` + `shed`） | 同上 | 是 |

### 5.2 guard-the-guard 现状

| 已有 | 做法 |
|---|---|
| 解析地板 | A5：清单 / 插件 / 命令解析为空即失败，而不是「零项全绿」 |
| 非空集合断言 | 前端 `expectNonEmpty` 对每个特性目录断言 |
| 脚本负向自测 | `feature-bundle-guard.test.mjs`、`assert-feature-shed.test.mjs` 用构造输入证明断言会失败 |
| 探针防误绿 | `assert-feature-absent.mjs` 在 `dist/assets` 缺失时直接失败 |
| 数据类断言防误绿 | F11 的 `presetProblems()` 对空预置表直接返回「空表等于断言失效」，并由 6 条负向自测证明每类漂移都会失败；F12 缺 lane 时按缺失项逐条报出；F13 允许表缺键即失败（不区分「空数组」与「未登记」） |

数据类断言（预置、CI lane、手工表）曾是最容易静默漂移的一类，现由 F11–F13 常驻覆盖：三者都按集合遍历，不随特性数 N 膨胀，新增特性只加数据不改断言。

## 6 三条自由度的边界

### 6.1 D2 形态（阻塞已解除）

| 事实 | 现状 |
|---|---|
| 静态窗口 | `tauri.conf.json` 的 `windows` 为空数组 |
| 单一来源 | `assistant_config::window_spec::WINDOW_SPECS`；`src-tauri/src/window/spec.rs` 只做再导出 |
| 唯一建窗路径 | `src-tauri/src/window/create.rs`，启动期与运行期共用，几何在同一路径内套用 |
| 前端分视图 | `src/main.tsx` 按窗口 label 分支，`MainLayout` / `OrbWindow` 均动态 import |

残余静态点（登记，不作为 D1 阻塞）：

| 点 | 现状 | 处理口径 |
|---|---|---|
| 托盘菜单 | `tray.rs` 含 `show_orb` 菜单项 | 形态改动走 D2，不进特性体系 |
| asset protocol scope | `tauri.conf.json` 的 `assetProtocol.allow` 含 `$APPDATA/mascot-assets/**` | 同上 |
| capability `windows` | 特性 capability 的窗口列表需 ⊆ `WINDOW_SPECS` 标签（R21） | 新增窗口标签时同步 |

判据：新增「形态」不改特性体系——改窗口规格、托盘、视图注册；只有「编译进不编译进」才进 D1。

### 6.2 D3 产物

现状：单 package 单产物（B11）。升级判据：出现独立安装包 / 独立 ACL 语义 / 独立更新通道时，新建 package 并各自持有 `tauri.conf.json`、`build.rs`、`capabilities/`——不得在同 package 内多 bin 承载。

### 6.3 反向断言

边界靠断言守住：前端 `TRAVERSAL_FILES` 12 条（含 `tauri.conf.json`、`src/App.tsx`、`src/layouts/AppShell.tsx`）不得出现清单特性名字面量；后端 `CALLER_FILES` 8 条同理。新增边界文件必须加进这两份清单，否则等于允许后人用新特性绕过边界。

## 7 操作序列

### 7.1 新增特性（N=3 现状，11 步）

| 步骤 | 动作 | 漏做的后果 |
|---|---|---|
| 1 | `config/features.json` 加条目（只写 `default`） | 派生值全部缺失，所有门禁失败 |
| 2 | `src-tauri/Cargo.toml` `[features]` 加 `<id> = ["dep:..."]`，并加入 `default`（若默认开启） | 依赖不可裁剪 |
| 3 | `src-tauri/src/feature_plugins/<id>_plugin.rs`：一对互斥块 + 块外 `use` + 注册命令 | 关闭态缺符号，`mounts()` 无法遍历 |
| 4 | `feature_plugins/mod.rs` 加一行 `pub(crate) mod <id>_plugin;`（零 cfg） | 插件不被编译 |
| 5 | `cmd/mod.rs` 加一行 `#[cfg(feature = "<id>")] pub(crate) mod <id>;` | B6 行数不匹配 |
| 6 | `feature_mounts.rs` 加一个表项（四字段） | 启动/退出不挂载 |
| 7 | `capabilities/<id>.json`（`permissions` 只含 `<id>:*`，`windows` ⊆ `WINDOW_SPECS`） | 命令无权限，运行期拒绝 |
| 8 | 前端 `src/features/<id>/module.ts` + `registry.ts` 一条守卫块 + `vite-env.d.ts` 一条声明 | 关闭态产物断言与守卫失配 |
| 9 | 登记探针前缀（工具型写 `tools`；非工具型可省略，缺省 `settings`）；如需 core 足迹豁免，按行登记 | 探针 fail-open |
| 10 | `config/presets.json` 补 `<id>-only`，并同步 `full` | 预置漂移（F11 立即失败） |
| 11 | `ci.yml` 加一条单特性 lane（`check` + `assembly_contract` + `assert-feature-shed`）+ 一条字符串探针 | 关闭态证据出现空洞（F12 立即失败） |

注意：新特性**不得复制** `vault` 的 4 条历史足迹豁免；除 `cmd/mod.rs` 装配豁免外，core 侧出现特性名应先考虑改代码消除。

### 7.2 下线特性（真删除）

| 步骤 | 动作 |
|---|---|
| 1 | 清单删条目；`Cargo.toml` 删 feature 与 `default` 项；删 optional 依赖 |
| 2 | 删 `feature_plugins/<id>_plugin.rs` 与 `mod.rs` 对应行；删 `cmd/mod.rs` cfg 行与 `cmd/<id>/` |
| 3 | 删 `feature_mounts.rs` 表项 |
| 4 | 删 `capabilities/<id>.json`；确认 `default.json` 未残留 `<id>:*` |
| 5 | 删 `src/features/<id>/`；删 `registry.ts` 守卫块与 `vite-env.d.ts` 声明 |
| 6 | 清 `FEATURE_PROBE_PREFIX` / `FEATURE_FOOTPRINT_ALLOWLIST` 中该特性条目 |
| 7 | 删 `presets.json` 的 `<id>-only`；从 `full` 移除；删 `ci.yml` 对应 lane |
| 8 | 不留注释残骸、不留 `#[allow]`、不留空模块；跑 §8 全套 |

## 8 验收

### 8.1 命令

```powershell
npm run typecheck
npm run test -- src/features/__tests__/coreBoundary.test.ts
scripts/feature-build.ps1 -Preset full -Task build
scripts/feature-build.ps1 -Task build -Without vault,timekeeper,serial_debug
scripts/feature-build.ps1 -Task check -Without <id>
scripts/feature-build.ps1 -Task test  -Without <id>
```

```powershell
# cwd = src-tauri
cargo test -p assistant-app --no-default-features --test assembly_contract
node ../scripts/assert-feature-shed.mjs
node ../scripts/assert-feature-absent.mjs --feature <id> --prefix <settings|tools> --dist ../dist
```

### 8.2 判定表

| 编号 | 判定 |
|---|---|
| AC1 | 默认构建通过，F7 产物图断言不误报 |
| AC2 | 关闭全部特性后前端构建成功，产物无 `src/features/<id>/` 模块，三条探针全过 |
| AC3 | `-p assistant-app --no-default-features` 编译通过 |
| AC4 | 关闭态 `assembly_contract` 21 条（A1–A8、B1–B12）全绿 |
| AC5 | 关闭态 normal-edge 依赖图无禁用特性的 `dep:` crate |
| AC6 | 三条单特性 lane（`check` + `assembly_contract` + `shed`）全过 |
| AC7 | 装配层不随 N 增长：`lib.rs` ≤40 行、`MOUNTS` 表项数 == 清单条数、`registry.ts` 守卫块 == 清单条数 |
| AC8 | 清单与装配点双向一致（B2 + F4） |
| AC9 | capability 最小权限（B8 + B10） |
| AC10 | 五个预置均可执行（`-Preset full` 必须等于全集），且 F11 常驻断言通过 |
| AC11 | 新增特性按 §7.1 十一步零例外，F12 / F13 立即报出漏登记项 |
| AC12 | 关闭态无残留注释 / `#[allow]` / 空模块 |

## 9 风险与残余

| 风险 | 现状 | 处置 |
|---|---|---|
| 手工数据静默漂移（预置、CI lane、手工表） | 已发生一次（§2.5） | F11–F13 |
| CI lane 手工维护 | 新增特性不自动进 CI | F12 |
| capability 关闭态残余 | 有意保留 | R22 写明，不作为清理项 |
| 探针漏报 | 特性文案与 core 文案同词时探针失效 | 探针只作为产物图断言的补充，不作为唯一证据 |
| 产物图误报 | 共享 chunk 引用特性符号时可能命中 | F7 判定按模块路径，不按符号名，误报面已压到最低 |
| 生成器判据再次悬空 | 旧判据命中却无法决策 | §4.3 已改写为「可机械生成行数」 |
| Windows 关闭态无 CI 硬证据 | 平台策略（开发机覆盖） | AC2/AC4 由开发机承担；若需硬证据，只加一个 `cargo check -p assistant-app --no-default-features` job，并同步 `ci.yml` 文件头与本节 |

## 10 与既有文档的关系

| 文档 | 关系 |
|---|---|
| 《feature-optional-binary-spec》（已归档） | 本文取代之；其基线停在 N=1，条款与判据不再引用 |
| `docs/store/I83-consistency-gate-elimination-design.md` | 分工：I83 处理跨载体一致性（生成链），本文的关闭态门禁是 I83 的硬边界，只允许加强 |
| `docs/principle/CODE-SPLIT-PRINCIPLE.md` | 拆分判据唯一来源，本文只引用不复述 |
| I75-startup-layering-spec（已归档） | 窗口单一来源（`WINDOW_SPECS`）由其 §6.2 落地，本文只记结论 |
| `I78-serial-debug-spec.md`（已归档） | 第三条特性的装配按本文 §7.1 序列落地 |
| `docs/store/code-comment-spec.md` | 下线「不留注释残骸」的判据出处，本文 §7.2 与之对齐 |