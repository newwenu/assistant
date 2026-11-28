# I83 — 一致性门禁可消除性设计

| 项 | 值 |
|---|---|
| 日期 | 2026-11-27 |
| 复核 | 2026-11-27 对照代码逐条核对，新增 J13、§2.5、§3.7（M30–M33）、S9、R9–R10、P1b、X8–X9、A8–A9；修正 M1 / M3 / M7 / M20 / M26 的处置与前置 |
| 类型 | 设计（判定矩阵与方案） |
| 关联 | [test-lifecycle-spec](./test-lifecycle-spec.md)（C2 自我印证、C10 回收触发、C14 golden）、[CODE-REVIEW-PRINCIPLE](../principle/CODE-REVIEW-PRINCIPLE.md)（D2 契约单一来源、D5 重复块收敛、D13 测试策略、D14 构建与质量门禁）、[I82-slicability-optimization-spec](./I82-slicability-optimization-spec.md)（同批生成链与门禁范式）、[feature-gating-spec](./feature-gating-spec.md)（关闭态门禁不得放宽）、I75-startup-layering-spec（已归档）（启动门禁口径）、[doc-naming-spec](./doc-naming-spec.md) |
| 一句话 | 用「独立真源数减一」作为唯一判据，把每条非生成类一致性门禁判成**消除 / 改造 / 保留**，并要求删除必须带替代门禁与反向验证；宏展开**不是**收敛手段，找不到合适手段的条目一律不做 |

编号前缀约定：`J` 判定、`M` 现状与判定矩阵、`S` 方案、`R` 风险与反模式、`X` 不做、`P` 实施切片、`A` 验收。前缀互不重叠，正文引用不再歧义。`P` 序号仅用于本文内部排序，不等同于全库实施阶段编号。

---

## 0 判定

| 编号 | 判定 | 依据 |
|---|---|---|
| J1 | 一条一致性门禁**可消除**，当且仅当满足其一：① 两份可独立读取的载体能被合并为一份（单源化）；② 两份载体之间的一致性可由编译器或构造期断言表达（编译期化 / 构造期化）。两条都不成立的，测试就是唯一判据，不得以「测试太多」为由删除 | 一致性测试的增量信息 = 独立真源数 − 1；真源不减，删测试就是删判据 |
| J2 | 一致性门禁分三种形态：**对账型**（两侧各自独立存在，测试做差集 / 相等，可消除）、**结构型**（断言代码里不出现某符号 / 某形状，不可清零，可换工具或下沉逻辑）、**事实型**（期望值来自规格、顺序、运行期行为，保留） | 三种形态的失效模式不同，处置手段也不同（§2.1） |
| J3 | 事实型与运行期型**一律保留**：规格期望值（工具分类、文案值）、启动顺序、serde 序列化行为（`Option` 键恒在、camelCase）、装配结果 golden。类型系统与编译器都无法表达这些语义 | 见 §5 逐条失效模式 |
| J4 | **删除必须带替代门禁，并做反向验证**：把实现改错后，替代门禁必须变红。只删不加、或新增门禁无法演示变红的删除，一律驳回 | 否则「消除一致性测试」等价于降低质量（D13、D14） |
| J5 | 类型化闭集**必须引用契约侧生成类型**，禁止引用实现侧导出的数组 / 枚举（自我印证，test-lifecycle-spec C2）。把常量数组搬进 `Record<Union, …>` 只在 `Union` 来自生成契约时才算消除 | C2；实现侧数组与 locale 对账属于规则副本，删了等于两侧同时失守 |
| J6 | 生成物一律走既有 `contract:gen` + `contract:verify`（`git diff --exit-code`），**不引入第二条构建链** | I82 J9 已确立；新增生成目标而不是新工具 |
| J7 | 结构型门禁不改「更聪明的正则」，改走 AST 级工具（ESLint `no-restricted-imports` / `eslint-plugin-boundaries`、`dependency-cruiser`、`stylelint`、`cargo-deny`）或把判定下沉为纯函数。自研文本扫描只在工具无法表达时保留，并必须带非空自检 | 文本扫描会因注释、字符串、格式化误判 / 漏判；口径漂移后静默通过 |
| J8 | 实施顺序固定：**P1 删恒真冗余 → P1b 命令真源单源化 → P2 闭集类型化 → P3 构造期与编译期前移 → P4 装配面单源生成**。P1/P2/P3 不改构建链；P1b 只把既有 `build.rs` 派生结果落盘（复用同一条链，不新增构建链，J6）；只有 P4 新增装配面生成。因此风险递增、可独立回滚 | 与 I82 的生成链分阶段策略一致；先拿零成本收益；P1b 处理「一份真源被多套解析器重复解析」（J13），收益大于 P2/P3，故紧随 P1 |
| J9 | 关闭态产物门禁（[feature-gating-spec](./feature-gating-spec.md) §5）与双语对齐门禁的判定口径**只允许加强**，不得以「消除重复」为由放宽或跳过 | 这两类门禁是既有硬约束，本文只处理它们之外的重复层 |
| J10 | 本文只出判定与方案，不改代码；代码改动按 P 切片另立任务清单，每片独立验收 | 避免「设计文档顺带重构」把判定与实现混在一次提交 |
| J11 | **宏展开不作为收敛手段**。`macro_rules!` / proc-macro 只在「实例完全同构、无独立语义、无独立注释」的机械样板场景使用，一致性门禁的消除一律不用宏。理由：报错定位退化（指向宏而非调用点）、`rustfmt` 不格式化宏体、IDE 补全 / 跳转 / 找引用失效、`cargo doc` 只剩宏调用、每条实例的设计注释无处安放；且 `macro_rules!` 是 token 层，不能切分字符串（`"orb_conf"` 无法变成 `"orb"`）、不能做类型分支，稍复杂即需 proc-macro crate（新依赖 + 编译期成本 + hygiene 约束）。跨语言 / 跨 crate 门禁物理上不可用宏 | 宏把「可导航、可审查的数据表」变成「人脑需展开的 token 流」，门禁的可解释性下降，与 J4 的「反向验证」要求冲突 |
| J12 | **找不到合适手段就不做**。若一条门禁的载体无法在低档机制（删一侧 / 删约定 / 运行期派生 / 泛型 / 枚举 / const 断言 / 纯函数校验 / 生成物）内消除或改造，则**保持现状并判「保留」**，不得为「清零」引入宏、proc-macro 或运行期兜底（如把编译期 / 测试期断言换成启动期 panic）。判「保留」不是失败，是承认它已是该事实的唯一判据 | 与 J1 互补：J1 判「能否消除」，J12 判「消除的代价是否值得」；与 R7 同向 |
| J13 | 同一份源码被 N 套手写解析器解析时，**真源数仍是 1，但派生规则有 N 份**：处置是让派生规则收敛为 1 份（生成器 / `build.rs`），测试退化为 1 条派生规则向量；**不得把「删掉其中一个解析器」当作消除**（规则仍散落在其余 N−1 份里，判据没有减少） | 派生器自身正确性也要 1 条向量守住（§2.4）；4 套解析器任一规则漂移都会让门禁静默漏判（R6） |

---

## 1 定位与范围

### 1.1 本文管什么

- DTO / `confTypes` 生成物**之外**的一致性门禁：前后端命令面、配置槽位、特性装配、受管目录、文案对称、依赖方向与分层。
- 每条门禁的**载体 A / 载体 B**、形态、处置（消除 / 改造 / 保留）、替代机制。
- 同一份真源被**多套手写解析器**重复解析的情形（§2.5，J13）。
- 删除测试的前置条件与验收方式。

### 1.2 本文不管什么

- 生成物新鲜度（`scripts/contract-check.mjs` 已覆盖，按需求排除）。
- 测试本身写得好不好（CODE-REVIEW-PRINCIPLE D13 唯一来源，本文不复述）。
- 具体排期、任务拆分与人力（P 切片只给顺序与依赖）。
- 任何业务语义改写；P3/P4 的改动以机械搬移与生成替换为主。

### 1.3 与既有文档的关系

I82 处理「代码多了不好分头改」（切分与目录收集），本文处理「同一事实写了两遍」。两者共用同一条生成链（`contract:gen`），但对象不同：I82 是文件与 crate 边界，本文是跨载体一致性。[feature-gating-spec](./feature-gating-spec.md) 与 `test-lifecycle-spec` 是本文的硬边界，不复述其条款。

---

## 2 判据模型

### 2.1 三种形态

| 形态 | 判据 | 典型门禁 | 处置上限 |
|---|---|---|---|
| 对账型 | 同一个事实存在两份可独立读取的载体，测试做差集 / 相等 | 命令名、ACL、conf 分组、特性清单、条目名映射 | 可**消除**：单源化或编译期化 |
| 结构型 | 断言「源码里不出现某符号 / 某 import / 某种 JSX 形状 / 某个字面量」 | 依赖方向、`cfg` 只许在边界、CSS 无颜色字面量、面板控件数量 | 不可清零：换 AST 工具或下沉逻辑，保留最小门禁 |
| 事实型 | 期望值来自规格、顺序或运行期行为，无法由类型表达 | 启动顺序、serde 行为、文案值、统计档位、golden 装配 | **保留** |

### 2.2 三条消除通道

| 通道 | 机制 | 能表达 | 不能表达 |
|---|---|---|---|
| 单源化 | 一侧改为另一侧的生成物（`contract:gen` / `build.rs` / 分布式注册） | 「两侧条目集合相同」 | 生成器自身是否正确（需 1 条向量测试） |
| 编译期化 | 闭集联合类型 + `Record` / 新类型 / 私有字段 / 穷尽 `switch` + `never` | 「集合成员合法」「字段存在」「分支齐全」 | 「值是否等于某个字面量」「两侧顺序一致」 |
| 构造期化 | builder / `validate_*` / 构造函数抛错 | 「引用指向已声明项」「表内自洽」 | 「跨进程 / 跨语言两侧一致」 |

### 2.3 判定流程

```text
这条门禁的两侧是什么？
├─ 同一份真源上已有 ≥ 2 套手写解析规则（§2.5）
│  └─ 先收敛为 1 套（生成器 / build.rs），再删其余解析器与测试 ──> 改造（S2，J13）
├─ 两侧是同一事实的两份手写载体
│  ├─ 能否删掉其中一侧，或删掉造成重复的约定？ ──是──> 消除（档 0，零成本）
│  │                                    └─否──> 能否由另一侧运行期派生？ ──是──> 消除（档 1）
│  │                                            └─否──> 能否改成生成物？ ──是──> 消除（S5/S2，档 4）
│  │                                                    └─否──> 能否让编译器断言？ ──是──> 消除（S1/S3，档 2）
│  │                                                            └─否──> 能否构造期 / 纯函数校验？ ──是──> 改造（S4，档 3）
│  │                                                                    └─否──> 保留（J12，不做）
├─ 两侧之一是生成物，另一侧是手写 ──> 生成器内置断言（panic）──> 改造（S6）
├─ 两侧是不同层 / 不同语言的运行时事实 ──> 保留（§5）
└─ 断言的是「代码形状」 ──> 换 AST 工具或下沉纯函数 ──> 改造（S7/S8）
```

**机制阶梯**（由低到高，低档可行时不得用高档；J11 已把宏整档排除在收敛手段之外）：

| 档 | 机制 | 新增依赖 | 报错定位 | IDE / 文档 | 适用 |
|---|---|---|---|---|---|
| 0 | 删一侧 / 删约定 | 无 | — | 无影响 | 重复本身无价值（命名约定、多余常量） |
| 1 | 运行期派生（一侧由另一侧算出） | 无 | — | 无影响 | 两个字段互为函数关系（`key` ↔ `segments`） |
| 2 | 类型层收敛（泛型关联常量、枚举、newtype、`const _: () = assert!`） | 无 | 精确 | 正常 | 闭集、索引对齐、穷尽分支、同 trait 多实现 |
| 3 | 纯函数校验 + 负例测试 | 无 | 精确 | 正常 | 表内自洽（`validate_registry` 范式） |
| 4 | 单源生成（`contract:gen` / `build.rs`） | 无（复用既有链） | 生成物内 | 正常（生成物可读） | 跨语言 / 跨 crate |
| — | ~~宏展开（`macro_rules!` / proc-macro）~~ | — | 指向宏 | **退化** | **不作为收敛手段**（J11）；仅限同构机械样板，且不用于门禁消除 |

### 2.4 反例判据（看起来能消除、实际不能）

| 反例 | 为什么不能消除 |
|---|---|
| 占位符对称（`{{max}}` 两侧一致） | 占位符是字符串内部结构，类型系统无法比较；只有脚本能解析 |
| 启动顺序（`single_instance` 在 `log_plugin` 之前） | 顺序是运行期语义，类型与构造期都无法表达「先于」 |
| `Option` 键恒在 / camelCase | 这是 serde 的**运行期**输出行为，只有真实序列化能验证 |
| 派生器自身正确（build.rs 的命令名提取规则） | 单源化后仍需要一条向量测试守住派生规则，否则规则漂移会静默产出空集 |
| 规格事实（工具分类、审批文案、统计档位） | 期望值不来自代码，删掉即失去唯一判据（C2 例外） |
| 用宏展开「一次生成」两份载体 | 宏是 token 层：不能切分字符串（`"orb_conf"` 无法变成 `"orb"`）、不能做类型分支；报错指向宏、`rustfmt` 不格式化宏体、IDE 补全 / 跳转失效、每条实例的设计注释无处安放。等于把可审查的门禁变成人脑需展开的 token 流（J11） |

### 2.5 派生规则重复（复核新增）

对账型门禁里有一类特殊情形：真源只有 1 份，但**读取真源的解析器有多套**。此时独立真源数仍为 1，可删的却不是一个「载体」——删掉任一解析器，剩下 N−1 套仍各自漂移，判据并没有减少。J1 的算式在这里按「派生规则数」而非「载体数」来读（J13）。

判据：**同一份真源上存在 ≥ 2 套手写解析规则 → 先收敛为 1 套（生成器或 `build.rs`），再删测试**；收敛后保留 1 条向量测试守派生规则本身（§2.4「派生器自身正确」）。

现场：`generate_handler![` 这一份真源被 4 套手写解析器解析——`src-tauri/build.rs`（只认 `crate::cmd::{id}::` 前缀）、`src-tauri/tests/assembly_contract.rs`（括号深度配对）、`src/test-utils/rustCommands.ts`（第三套 + 自写注释剥离）、`assistant-vault/tests/command_registry.rs`（`#[command]` 属性 + 8 行 lookahead）。规则彼此不同，任一套漂移都会造成漏判或假红（见 M31）。

---

## 3 现状盘点与判定矩阵

载体 A / B 列写的是**独立可读的两份来源**；同一事实存在第三份载体时在「载体」列内并列标出（见 M20、M31）。处置含义：**消除**＝门禁可删；**改造**＝门禁缩到最小或换实现；**保留**＝不动。

### 3.1 命令与接口面

| 编号 | 一致性内容 | 门禁 | 载体 A | 载体 B | 形态 | 处置 | 方案 |
|---|---|---|---|---|---|---|---|
| M1 | 前端调用点命令 ↔ 后端注册命令（双向差集 + vault 子集 + 不重复） | `src/services/__tests__/commandNames.test.ts` | `src/**` 中 `invoke("…")` / `tauriInvoke("…")` / `invoke: "…"` 槽位 | `src-tauri/src/ipc.rs` 与 `src-tauri/src/feature_plugins/*_plugin.rs` 的 `generate_handler!`（前端侧由 `src/test-utils/rustCommands.ts` 第三套解析器读出，见 M31） | 对账 | 消除 | S2（**P1b**：复用 `build.rs` 派生结果落盘，同批删 `rustCommands.ts`） |
| M2 | 插件注册命令 ↔ ACL 权限清单（双向 + 跨特性不重名） | `src-tauri/tests/assembly_contract.rs` a4 / a7 | 插件文件 `generate_handler!` | `src-tauri/gen/schemas/acl-manifests.json`（build.rs 从同一真源派生） | 对账（同源 + 派生器） | 改造 | S6 |
| M3 | 宿主与插件命令不重叠 | `assembly_contract.rs` a6 | `ipc.rs` 注册块 | 插件注册块 | 对账 | 消除 | S5 生成器断言（可提前到 **P1b**：`build.rs` 内加跨插件重名 panic，不必等整条装配面生成链） |
| M4 | 配置槽位 `invoke` ↔ 后端命令清单 | `src/settings/__tests__/confSlotContract.test.ts` | 前端 `conf.ts` 的 `invoke` 字面量 | Rust 命令清单 | 对账 | 消除 | S2 + S4 |
| M5 | 槽位 `group` / `namespace` ↔ 特性名与生成 `ConfGroup` | `confSlotContract.test.ts` | 前端槽位声明 | `config/features.json` + 生成 `confTypes` | 对账 | 消除 | S2 |

### 3.2 特性装配面

| 编号 | 一致性内容 | 门禁 | 载体 A | 载体 B | 形态 | 处置 | 方案 |
|---|---|---|---|---|---|---|---|
| M6 | 特性清单四方一致：`features.json` ↔ `Cargo.toml [features]` ↔ `feature_mounts.rs` ↔ `*_plugin.rs` | `assembly_contract.rs` b2 / b2 schema | 手写清单 | 手写挂载表 + 磁盘文件 + Cargo 清单 | 对账（四方） | 消除 | S5 |
| M7 | 特性「足迹」：7 个装配点 + 12 个遍历文件（含 `*_ENABLED`、cargoFeature、前端 registry、`vite-env`、capabilities） | `src/features/__tests__/coreBoundary.test.ts` | 手写足迹白名单 | 扫描源码 | 对账 + 结构 | 改造 | S5 收缩白名单；**前置**：扫描先剥注释 + 词边界匹配（现状是整份文本 `includes`，一句含特性名的注释即误报，只能加行级豁免，见 R9） |
| M8 | `FeatureModule` 内部引用完整性（`navParent→sidebar`、`categoryId→categories`、`pageId→pages`、`field.group→confs`、`field.section→sections`、sidebar 无孤儿） | `src/features/__tests__/featureModuleRefs.test.ts` | 模块对象自身 | 模块对象自身集合 | 结构（自洽） | 改造 | S4 |
| M9 | 生成窗口首帧配置需求 ↔ 已注册 conf 槽位 | `src/__tests__/startupBoundary.test.ts` G6 | 生成的需求文件 | 前端运行时槽位注册表 | 对账（跨语言） | 保留 | — |
| M10 | `RESOURCES` 表自洽：`build` 文件↔函数存在、`needs` 指向表内且声明在前、集合成员唯一、`severity` 由集合派生、`needs` 与源码是否读 `ctx.boot()` 一致 | `src-tauri/tests/startup_contract.rs` g1 | `boot/resources.rs` 的 `RESOURCES` 表（`BuildFn` 指针 + `needs` 字符串） | 各 `boot/build/*.rs` 函数体 | 对账 + 结构 | 保留 | 不做（J12：`build` 已是 `BuildFn` 指针，表序即启动顺序是设计事实；改拓扑排序会把编译期可判的不变量降级为启动期 panic） |

### 3.3 配置面

| 编号 | 一致性内容 | 门禁 | 载体 A | 载体 B | 形态 | 处置 | 方案 |
|---|---|---|---|---|---|---|---|
| M11 | conf applier 分组 ↔ 配置组结构体（双向 + 不重复） | `assembly_contract.rs` a8 | `register_conf_applier("…")` 字符串 | `assistant-config` 与特性 crate `conf.rs` 的 `GROUP` | 对账 | 消除 | S3（泛型） |
| M12 | 模块名 ↔ `GROUP` 常量逐字相等 | `assembly_contract.rs` a8 前半 | `*_conf` 模块名 | `GROUP: &str` 字面量 | 对账 | 保留 | 不做（J12：`GROUP` 来自 crate 语义而非模块名——`vault` 定义在 `assistant-vault/src/conf.rs`，`orb` 定义在 `orb_conf.rs`；`macro_rules!` 无法切分 `"orb_conf"` 后缀，proc-macro 成本超过收益。约定本身无独立价值，若日后真要收敛，只允许档 0「删约定」） |
| M13 | `tauri.conf.json` 的 `identifier` ↔ `APP_IDENTIFIER`；`assetProtocol.scope.allow` ↔ `AppDirs::asset_scopes()` | `src-tauri/tests/app_dirs_contract.rs` | 手写 JSON | Rust 常量 / 函数 | 对账 | 消除 | S6 |
| M14 | `MANAGED_ROOTS` ↔ `dir_name::ALL`；`key` ↔ `segments.first()` ↔ 各 getter | `src-tauri/src/app_dirs/registry.rs` 内联单测 | 登记表 | 常量数组 + getter 实现 | 对账 | 改造 | S3（派生）：只删 `key` 与 `segments` 中的一个并由另一个算出；getter 与 `dir_name::ALL` 保留（`indexes()` 是 `TOOL_INDEX` 的非同名映射、`webview_data_directory()` 直接取 `local()`，两者不同构） |
| M15 | `owner` 标签不得冒充路由 token（feature 名 / 可选 crate 类型名） | `registry.rs` 内联单测 V22 | `owner: &str` 字面量 | 手写 feature 名 / 类型名清单 | 结构 | 消除 | S3（枚举） |
| M16 | vault 命令里的 `.vault_*` 访问 ↔ `VaultConf` 的 `pub` 字段（含字段数下限） | `src-tauri/crates/assistant-vault/tests/conf_keys.rs` | 源码文本 | 结构体字段 | 对账 | 消除 | 删除 |
| M17 | `assistant-config` 无特性 schema / 无按特性分叉 | `src-tauri/crates/assistant-config/tests/structure.rs` | 源码文本 | 特性 id 清单 | 结构 | 改造 | S7 |
| M18 | `assistant-protocol` 零内部依赖 / 依赖白名单 / 不导出 TS | `src-tauri/crates/assistant-protocol/tests/no_internal_deps.rs` | 源码 + `Cargo.toml` | 白名单 | 结构 | 改造 | S7 |

### 3.4 文案面

| 编号 | 一致性内容 | 门禁 | 载体 A | 载体 B | 形态 | 处置 | 方案 |
|---|---|---|---|---|---|---|---|
| M19 | 各 locale 键集完全对称 | `scripts/check-i18n-parity.mjs`（键集部分） | `zh-CN.json` | 其它 locale | 对账 | 消除 | S1 |
| M20 | 存储条目 key ↔ `entries.names.*` 文案路径（两语言都存在） | `src/settings/pages/storage/__tests__/lexicon.test.ts` | 手写 `ENTRY_KEYS` / `ENTRY_NAME_PATHS` 两个数组（**第三份**：`lexicon.ts` 的 `ENTRY_NAME_KEYS`，键类型是 `string` 而非闭集，见 R8） | `lexicon.ts` 映射 + locale | 对账（**缺 key ↔ path 一一对应**：两份数组可各自漂移而不报错） | 消除 | S1 + S2；**前置**：先建 `Record<StorageEntryId, I18nPath>` 并补一一对应校验，再删数组与测试（顺序颠倒会留下「key 与 path 各自漂移」的真实漏洞） |
| M21 | 审批四档 `LEVELS` ↔ locale 选项键集（三处选项对象） | `src/chat/tool/__tests__/approvalRulesUi.test.ts` | 手写 `LEVELS` 数组 | locale 选项对象 | 对账 | 消除（键集部分） | S1 |
| M22 | `reasonText` 覆盖六种原因且无 `default` 兜底 | `approvalRulesUi.test.ts` | 手写原因清单 | 源码 `case` 分支 | 结构 | 消除 | S1 |

### 3.5 结构与分层面

| 编号 | 一致性内容 | 门禁 | 载体 A | 载体 B | 形态 | 处置 | 方案 |
|---|---|---|---|---|---|---|---|
| M23 | 控制路径不依赖观测模块；观测不依赖控制 / 渲染层；组合层唯一接线；投影纯函数 | `src/stores/agent/observation/__tests__/dependencyDirection.test.ts` | 源码 import 语句 | 方向规则 | 结构 | 改造 | S7 |
| M24 | 编排侧与观测侧隔离（禁止 import / 调用）、CSS 无颜色字面量、卡片内控件数量 | `src/features/__tests__/orchestrationBoundary.test.ts` | 源码文本 | 规则清单 | 结构 | 改造 | S7 + S8 |
| M25 | 聊天面板与设置页面板语义同口径（JSX 分支无 `Checkbox`、CSS 声明值） | `src/chat/tool/__tests__/panelStructure.test.ts` | JSX 文本切片 | 规则 | 结构 | 改造 | S8 |
| M26 | `#[cfg]` 只许出现在边界文件；`lib.rs` 行数上限；挂载表无 `cfg` | `assembly_contract.rs` a1 / a3 / b1 | 源码文本 | 规则 | 结构 | 改造（a3 保留） | S5；同文件其余结构型断言（b4 / b6 / b7 / b9 / b12）见 M32，关闭态同签名（b5）见 M30 |

### 3.6 协议运行时

| 编号 | 一致性内容 | 门禁 | 载体 A | 载体 B | 形态 | 处置 | 方案 |
|---|---|---|---|---|---|---|---|
| M27 | 前端对**本地构造**的 DTO 字面量断言 camelCase 键存在 / 缺失，及 `JSON.parse(JSON.stringify())` 往返保字段 | `src/chat/core/__tests__/protocolContract.test.ts` | 字面量对象 | 同一对象的键 | 恒真 | 消除 | 删除 |
| M28 | Rust 侧真实 serde：camelCase、`Option` 键恒在、`deny_unknown_fields` 往返 | `src-tauri/tests/protocol_contract.rs` | 序列化输出 | 契约 | 事实（运行期） | 保留 | — |
| M29 | 设置快照装配结果的两份独立投影 | `src/settings/__tests__/settingsSnapshot.golden.test.ts` | 装配结果 | golden | 事实（golden） | 保留 | — |

### 3.7 复核补充（2026-11-27 代码核对新增）

上表 29 条之外，核对代码时发现四条未被矩阵覆盖的一致性门禁。编号顺延，处置按同一判据（J1 / J13）判定。

| 编号 | 一致性内容 | 门禁 | 载体 A | 载体 B | 形态 | 处置 | 方案 |
|---|---|---|---|---|---|---|---|
| M30 | 关闭态 `mod mounted` 与启用态同签名（`init` / `on_setup` / `on_exit`） | `assembly_contract.rs` b5（`fn_signature()` 把两侧签名文本归一化后逐字比对） | 启用态函数签名文本 | 关闭态函数签名文本 | 结构（文本比对，参数顺序 / 换行 / `where` 一变即误报） | **消除** | S9：`feature_mounts.rs` 的 `MOUNTS` 已用显式 fn 指针类型（`PluginFactory` / `SetupHook` / `ExitHook`），关闭态签名不匹配**赋值即编译错误**；CI 已有 `cargo check --no-default-features [--features <id>]` 全 lane（I78 三件套），替代门禁已存在，只缺一次反向验证 |
| M31 | `generate_handler!` 真源的解析规则（§2.5） | `src-tauri/build.rs`、`assembly_contract.rs` a4 / a5 / a7、`src/test-utils/rustCommands.ts`、`assistant-vault/tests/command_registry.rs` | 真源文本（**1 份**） | 手写解析规则（**4 套**，规则各不相同） | 对账（派生规则重复） | 改造（收敛为 1 套） | S2（**P1b**）：`build.rs` 派生结果落生成物，前端改读生成物；`command_registry.rs` 的 `#[command]` + 8 行 lookahead 改用同一生成物或删除；收敛后留 1 条派生规则向量（J13） |
| M32 | 装配契约其余结构型断言：b4（cfg 预算与互斥块）、b6（`cmd/mod.rs` cfg 恒 1 条）、b7（`MOUNTS` 恰好出现 2 次）、b9（每插件单 handler 块）、b12（插件命令前缀） | `assembly_contract.rs` | 源码文本 | 规则常量 | 结构 | 改造 | S5：装配面生成后多数变成「生成器产出即正确」，只留 1 条生成器自检；b7 的「出现 2 次」属数量魔法数，随生成物一并删除（R10） |
| M33 | 审批工具 id ↔ 前端 `TOOL_PROFILES` 键集（含 `agentTools.size === 14`） | `src/chat/tool/__tests__/approvalPresentation.test.ts` 的 `rustToolIds()` | Rust `const TOOL_ID: &str = "…";` 单行正则 | 前端 `TOOL_PROFILES` | 对账 | 消除 | S2：工具 id 由 `assistant-tools` 侧生成，与 M1 同一条生成链；残留 `TOOLBOX_ONLY_IDS` 的差集语义保留 1 条，魔法数 14 删除（R10） |

---

## 4 方案

### S1 闭集类型化（前端）

**机制**：把「手写数组 + 文案对象」改成「生成联合类型 + `Record<Union, …>`」，让缺键 / 多键 / 漏分支变成 `tsc` 报错。

| 落点 | 现状 | 改法 | 删除的门禁 |
|---|---|---|---|
| 审批四档 | `APPROVAL_LEVELS: ApprovalLevelDto[]` + locale 选项对象，两侧手写 | 声明 `const APPROVAL_OPTIONS: Record<ApprovalLevelDto, { label: I18nPath; desc: I18nPath }>`，UI 顺序由 `Object.entries` 派生 | M21 |
| 审批原因 | `switch` + 六分支，测试扫源码 `case` | `default` 分支写 `const _exhaustive: never = reason;`，漏分支即编译失败 | M22 |
| 存储条目名 | `ENTRY_NAME_KEYS` + 手写 `ENTRY_KEYS` / `ENTRY_NAME_PATHS` 两个数组 | `Record<StorageEntryId, I18nPath>`，`StorageEntryId` 由契约生成（S2） | M20（**前置**：先建映射并补 key ↔ path 一一对应，再删数组与测试） |
| locale 键集 | 脚本比对 `zh-CN` 与 `en-US` 键集 | `const enUS: SameShape<typeof zhCN> = {…}`（叶子映射为 `string`），缺键即编译失败 | M19 键集部分（**前置**：先量 `tsc` 基准——`zh-CN.json` 约 2381 个叶子键，深递归映射可能触发「实例化过深」或显著拖慢 `typecheck`；超阈值则保留脚本、只删对账测试） |

**前置**：`ApprovalLevelDto` / `StorageEntryId` 已是生成类型（前者已生成；后者需 S2 新增生成目标）。

**残留**：占位符对称与空文案仍由 `check-i18n-parity.mjs` 守；M19 只删键集那一半。审批文案的**值**（`dangerous_only` 叫「谨慎 / Cautious」、不得出现「默认」、`workspace_write` 说明含 `.env`）与 `user_rule` 路径独立性属于规格事实，不在消除范围（§5）。

**成本**：低。**风险**：`SameShape` 映射类型若写成 `Record<string, unknown>` 会退化掉键检查，必须保持递归映射（项目规则禁止 `Record<string, unknown>` 中转）。

### S2 契约侧生成类型消费（命令 / 特性 / 条目 id）

**机制**：以 Rust 注册表为真源，生成前端可 import 的联合类型与类型化封装；调用点写错命令名变成 `tsc` 报错，而不是测试红。

| 生成物 | 真源 | 消费方 | 替代 |
|---|---|---|---|
| `src/types/commands.contract.ts`：`CoreCommandName` / `PluginCommandOf<F>` | `ipc.rs` + `*_plugin.rs` 的 `generate_handler!`（`build.rs` 已有解析器） | 类型化 `tauriInvoke` / `pluginCommand<F>` | M1、M4 |
| `FeatureId`（`"vault" \| "timekeeper" \| …`） | `config/features.json` | `ConfSlot.namespace`、`pluginCommand`、`FeatureModule.ipc.namespace` | M5 |
| `StorageEntryId` | Rust 存储条目登记表（`CoreEntry` + 特性条目自述） | `lexicon.ts` 映射键 | M20 |
| `ToolId`（`"read" \| "delete" \| …`） | `assistant-tools` 各工具的 `const TOOL_ID: &str = "…"` | 前端 `TOOL_PROFILES` 键 | M33 |

**前置**：生成器需在 `contract:gen` 内新增目标，并纳入 `contract:verify` 的新鲜度比对（J6）。`commands.contract.ts` 一行**复用 `build.rs` 已有解析器**（它已从同一真源派生 Tauri 插件配置），因此可提前到 P1b 单独落地：把 `build.rs` 的派生结果落盘即可，前端那套解析器（`rustCommands.ts`，见 M31）随之删除，不必等整条装配面生成链（P4）。

**残留**：`pluginCommand(namespace, command)` 的运行时拼接仍需 namespace 是 `FeatureId`；生成器自身正确性靠 1 条向量测试（把真源命令名与生成物抽样比对）。

**成本**：中（生成器 + 调用点类型化改造）。**风险**：类型化 `invoke` 会牵出大量调用点签名改动，需与 P4 一并做，避免中间态既有类型化又有裸字符串。

### S3 泛型与枚举化（Rust 侧类型层收敛）

**机制**：把「字符串登记 + 测试对账」改成「泛型关联常量 / 枚举派生 / 字段派生」，让不可能状态在编译期消失。**不用宏**（J11）：这些落点的实例各带独立语义与设计注释，属数据表而非同构样板。

| 落点 | 档 | 改法 | 替代 | 保留 / 不做 |
|---|---|---|---|---|
| conf applier 分组（M11） | 2（泛型） | `register_conf_applier::<T>()`，`group` 取 `T::GROUP`，不再手写分组字面量 | a8 的「分组字面量 ↔ `GROUP`」对账 | 「结构体存在但没注册」仍需一条门禁（`conf_side_effects()` 返回值 ↔ `ConfGroup` 清单）；宏列表 / 分布式注册按 J11 排除 |
| 模块名 ↔ `GROUP`（M12） | — | **不做**（J12） | — | 约定本身无独立价值（`vault` 在 `conf.rs`、`orb` 在 `orb_conf.rs`），逐字相等断言保留；若日后真要收敛，只允许档 0「删约定」 |
| 受管目录（M14） | 1（派生） | 只保留 `segments`，`key` 由 `segments.join("/")` 派生（或反向保留 `key`、`segments` 由 `split` 派生） | `key ↔ segments` 一致性断言 | `dir_name::ALL`（守「新增常量忘了登记」）、getter 一致性、`stats_mode` 档位全部保留；getter 不同构（`indexes()` / `webview_data_directory()`），不合并 |
| `owner` 标签（M15） | 2（枚举） | `Owner` 枚举（`Core` / `Feature(FeatureId)` / `External(&'static str)`），展示标签由枚举派生；路由 token 用 `FeatureId` 新类型 | V22 整条 | 无（跨类型比较无法构造） |
| `RESOURCES` 表（M10） | — | **不做**（J12） | — | 表序即启动顺序、`needs` 声明在前、函数体读 `ctx.boot()` 全部保留；不引入运行期拓扑排序 |

**成本**：低（泛型一处改动 + 一处字段派生 + 一个枚举）。**风险**：① 泛型化后 a8 只剩「漏注册」一项，必须保留等价门禁，不能直接删；② `Owner` 的 `External` 若写成 `String` 会退化为运行期比较，必须 `&'static str`；③ `key` 派生化后若改成运行期拼接，会破坏「`'static` 键」假设，需确认调用方都接受 `&'static` 或提供 `const` 派生。

### S4 构造期校验（前端模块）

**机制**：把「逐模块扫描 + 测试对账」改成「构造即拒绝」：`defineFeatureModule()` 在返回前校验跨槽位引用，非法输入直接抛错。

- `FeatureModule` 的 `navParent` / `categoryId` / `pageId` / `group` / `section` 全部在 builder 内对自身集合校验；sidebar 孤儿键同处校验。
- 测试从「遍历所有模块」缩成 3 条 builder 单测：坏引用报错、孤儿 sidebar 报错、合法模块通过。

**替代**：M8、M4 的引用完整性部分。**成本**：中低。**风险**：`defineFeatureModule` 必须在模块定义处被强制使用，否则有人绕过；用类型约束（导出 `FeatureModule` 为 branded 类型，只有 builder 能构造）可封死。

### S5 装配面单源生成

**机制**：以 `config/features.json` 为唯一真源，生成其余载体；Cargo 侧因不支持 `include`，改为 `build.rs` 断言。

| 生成物 / 断言 | 输入 | 替代 |
|---|---|---|
| `feature_mounts.rs`（`MOUNTS` 表） | `features.json` + 命名约定 `feature_plugins::{id}_plugin::{init,on_setup,on_exit}` | M6 的挂载表一侧；插件文件缺失变成编译失败（生成代码引用不存在的路径） |
| `src/vite-env.d.ts` 的 `__*_ENABLED__` 声明 | `features.json` 的 `env` 字段 | M7 的声明点 |
| `src/features/registry.ts` 的条件 `import` 分支 | `features.json` | M7 的 registry 点 |
| `FeatureId` 联合类型 | `features.json` | M5、M7 的 id 清单 |
| `build.rs` 断言 `Cargo.toml [features]` 与清单一致 | `features.json` | M6 的 Cargo 一侧（编译期 panic 代替测试红） |
| `capabilities/*.json` 的插件权限段 | 插件文件派生 | M7 的 capabilities 点 |

**替代**：M3、M6，以及 M7 的大部分足迹断言。M7 收缩为一条「新增特性必须进生成链」门禁（生成器对每个 id 产出条目，缺一即 panic）。

**前置**：`contract:gen` 增加「装配面」目标；生成物入库并纳入 `contract:verify`。

**成本**：高（生成器 + 首次全量替换）。**风险**：① 生成物与手写文件并存期会出现双真源，必须一次性切换并删手写文件；② `build.rs` 读 `Cargo.toml` 需注意 `CARGO_MANIFEST_DIR` 与 feature 解析口径（`CARGO_FEATURE_*` 环境变量只在编译单元内可见，断言应直接解析 TOML 文本）；③ 关闭态门禁口径不得变（J9）。

### S6 编译期前移

**机制**：把「跑测试才发现的手写配置漂移」提前到 `build.rs` 的 `panic`。

| 落点 | 改法 | 替代 |
|---|---|---|
| `tauri.conf.json` 的 `identifier` / `assetProtocol.scope.allow`（M13） | `build.rs` 读取 JSON，与 `APP_IDENTIFIER` / `AppDirs::asset_scopes()` 比较，不一致即 panic | `app_dirs_contract.rs` 第一条 |
| 插件命令 → ACL 派生（M2） | 派生器内断言：解析结果非空、跨特性不重名、每命令都有授权；失败即 panic | a4 / a7 的主体；保留 1 条派生规则向量 |

**成本**：低。**风险**：`build.rs` 失败信息只出现在编译输出，CI 日志需保留；不能把「配置语义」判断塞进 `build.rs`（只做机械相等断言）。

### S7 静态分析工具替代自研扫描

**机制**：把「读源码 + 正则」换成 AST 级规则，进入既有 lint 流程。

| 门禁 | 工具 | 保留部分 |
|---|---|---|
| 依赖方向（M23） | `eslint-plugin-boundaries` 或 `dependency-cruiser` | 「组合层唯一接线」是运行期事实，保留 1 条测试 |
| 禁 import / 禁调用（M24） | ESLint `no-restricted-imports` / `no-restricted-syntax` | CSS 颜色字面量交 `stylelint` |
| 内部依赖白名单（M18） | `cargo-deny` 的 `bans` | 「不导出 TS」保留 1 条（或用 clippy 自定义 lint） |
| 无特性 schema（M17） | `cargo tree` / `cargo-deny` 断言依赖面 | 「按特性分叉」是语义判断，保留人工审查或最小门禁 |

**成本**：中（新增依赖与配置）。**风险**：工具规则与既有 `npm run check` 并行期会出现两套口径，必须同批删旧测试，避免「双门禁」长期共存。

### S8 逻辑下沉

**机制**：把「JSX 文本切片断言」改成「纯函数 + 纯函数测试」。

- `panelStructure` 的「伴随条目分支无 `Checkbox`」→ 抽 `toolRowKind(tool)` 纯函数，测试断言输出，渲染层只做映射。
- 卡片内控件数量 → 由纯函数返回的控件清单派生。

**替代**：M25、M24 的 JSX 形状部分。**成本**：中。**风险**：抽函数可能把渲染细节带进函数，需保持纯函数只吃数据、不碰组件。

### S9 编译期替代文本签名比对（关闭态同签名）

**机制**：关闭态 `mod mounted` 与启用态同签名本不需要文本断言——`feature_mounts.rs` 的 `MOUNTS` 已把三者收成显式 fn 指针类型（`PluginFactory` / `SetupHook` / `ExitHook`），关闭态分支签名不匹配时**赋值即编译错误**。

| 门禁 | 替代 | 前置 |
|---|---|---|
| `assembly_contract.rs` b5（M30） | `cargo check --no-default-features` 与 `--no-default-features --features <id>` 全 lane（I78 三件套已存在） | 反向验证：把关闭态某 hook 的参数或返回类型改错，确认关闭态 lane 变红，再删 b5 |

**成本**：零（无新增依赖、无生成物）。**风险**：① 依赖「关闭态编译矩阵」这一既存事实，不得以「编译慢」为由缩减 lane（J9）；② 若日后关闭态分支改由 `cfg_if` 或生成物产生，须重新确认 fn 指针类型仍在断言链上（R6）。

---

## 5 保留清单

| 编号 | 保留项 | 失效模式（为什么测试是唯一判据） |
|---|---|---|
| M9 | 首帧需求 ↔ 运行时槽位 | 一侧是 Rust 生成物，一侧是前端运行时注册表；没有共同真源可合并 |
| M10 | `RESOURCES` 表自洽（整条保留） | `build` 已是 `BuildFn` 指针，表序即启动顺序是设计事实；`needs` 与函数体是否读 `ctx.boot()` 属运行期行为，类型无法表达。改用运行期拓扑排序会把编译期可判的不变量降级为启动期 panic（J12） |
| M12 | 模块名 ↔ `GROUP` 逐字相等 | `GROUP` 来自 crate 语义而非模块名（`vault` 在 `assistant-vault/src/conf.rs`、`orb` 在 `orb_conf.rs`）；`macro_rules!` 不能切分 `"orb_conf"`，proc-macro 成本超过收益（J11 / J12） |
| M14 残留 | `dir_name::ALL`、getter 一致性、`stats_mode` 档位 | `dir_name::ALL` 守的是「新增常量忘了登记」这一真实缺陷；getter 不同构（`indexes()` 是 `TOOL_INDEX` 的非同名映射、`webview_data_directory()` 直接取 `local()`），无法由表派生；`stats_mode` 是设计决策事实 |
| M19 残留 | 占位符对称、空文案 | 字符串内部结构，类型系统不可比较 |
| M21 残留 | 审批文案值（`dangerous_only` = 谨慎 / Cautious、不得含「默认」、`workspace_write` 含 `.env`）与 `user_rule` 路径独立 | 期望值来自 I70 的命名决策，属规格事实 |
| M26 a3 | `lib.rs` 行数上限 | 行数是规模事实，只能扫描 |
| M28 | Rust serde 行为 | 运行期序列化，只有真实序列化能验证 |
| M29 | 设置快照 golden | 装配结果的独立投影（C14 明确保留） |
| M31 残留 | 派生规则向量（1 条） | 解析器收敛为 1 套后，规则本身仍需一条「真源抽样 ↔ 生成物」向量；否则规则漂移会静默产出空集（§2.4、J13） |
| 其余 | 启动顺序、工具分类、统计口径 | 期望值来自规格 / 缺陷单，删掉即失去判据（C2 例外） |

---

## 6 风险与反模式

| 编号 | 风险 / 反模式 | 说明 | 对策 |
|---|---|---|---|
| R1 | 自我印证 | 测试或类型引用实现侧同一数组，两侧同源，删掉就没人守 | J5：只消费契约侧生成类型；实现侧数组不进期望值 |
| R2 | 生成物回流 | 有人手改生成物，或生成物入库后与源码不同步 | 生成头注释 + `contract:verify` 的 `git diff --exit-code` |
| R3 | 双门禁长期共存 | 新工具（ESLint / cargo-deny）上了，旧测试没删，维护两套口径 | 每个 P 切片「新增即删旧」，不允许并存超过一个切片 |
| R4 | 真空期 | 先删测试、后补门禁，中间若干提交无判据 | J4 / C11：先迁移后删除，同一次提交内完成 |
| R5 | 用宏兜底收敛 | 低档机制走不通时容易滑向「写个宏一次生成」：报错定位、IDE 补全 / 跳转、`rustfmt`、`cargo doc`、逐条设计注释与审查全部退化，门禁变得不可解释 | J11：宏不作为收敛手段；找不到合适手段即判保留（J12），不得用宏「凑一个消除」 |
| R6 | 门禁口径漂移 | 扫描型门禁因源码改名而解析到空集，断言静默通过 | 保留 `expectNonEmpty()` 类自检；生成器输出非空即 panic |
| R7 | 过度设计 | 为 3 条常量引入代码生成，生成链复杂度超过收益 | 只有「载体数 ≥ 2 且会持续增长」才走生成；一次性清单用类型或纯函数校验，不用宏 |
| R8 | 类型化闭集退化 | `Record<string, unknown>` 中转或 `as` 断言绕过键检查 | 项目规则已禁止 `Record<string, unknown>`；新增闭集必须写 `Record<Union, …>` 且禁止 `as`；现状 `ENTRY_NAME_KEYS: Readonly<Record<string, I18nPath>>` 的键类型是 `string`，看着像闭集实则零键检查（M20） |
| R9 | 白名单自我膨胀 | 行级豁免 + 不剥注释的子串扫描，会让「每加一句含特性名的注释」都变成一条新豁免；白名单越滚越大，实际覆盖面持续收缩 | M7 先剥注释 + 词边界匹配（`\bvault\b` 而非 `includes("vault")`），再考虑 AST 工具（J7）；白名单只允许「文件级、带理由、有归属特性」，禁止行级 |
| R10 | 数量魔法数当内容判据 | `agentTools.size === 14`、`declared.len() >= 12`、`"MOUNTS"` 恰好出现 2 次这类数字既守不住内容，又随数据必然漂移（加一条即误报，删一条即漏判） | 数字只允许作为「解析器未失效」的下限自检（如解析结果非空），不得作为内容判据；内容交给生成物或结构断言（R7） |

---

## 7 实施切片

| 切片 | 内容 | 可删门禁 | 新增替代门禁 | 验收 |
|---|---|---|---|---|
| P1 | 删除恒真冗余：前端 `protocolContract.test.ts`、`assistant-vault/tests/conf_keys.rs` | M27、M16 | 无（编译期已覆盖）；`protocol_contract.rs` 保持不动 | A1、A5 |
| P1b | 命令真源单源化（J13 / §2.5）：`build.rs` 派生结果落生成物 + 前端 `rustCommands.ts` 改读生成物 + 跨插件重名改 `build.rs` panic | M1 的解析器重复部分、M31、M3 | 生成物非空 panic、`contract:verify` 新鲜度、1 条派生规则向量 | A1、A8 |
| P2 | 闭集类型化：审批四档 / 原因、存储条目名、locale 键集 | M19 键集部分、M20、M21、M22 | `tsc` 键检查 + `never` 兜底；占位符脚本保留；M20 的 key ↔ path 一一对应先行落地 | A2、A5 |
| P3 | 构造期与编译期前移（**无宏、无新增依赖**）：`defineFeatureModule()`、conf applier 泛型化、`Owner` 枚举、`key` / `segments` 单源派生、`build.rs` 断言（`tauri.conf.json`、插件→ACL 派生器）、关闭态同签名交编译期 | M2、M8、M11、M13、M15、M14 的 `key ↔ segments` 一条、M30 | builder 单测（3 条）、派生规则向量测试、泛型化后「漏注册」对账、关闭态编译 lane 全绿 | A3、A5、A9 |
| P4 | 装配面单源生成 + 命令 / 特性 / 条目 / 工具 id 类型化 | M1、M3、M4、M5、M6、M7 大部分、M32、M33 | 生成器非空断言、`contract:verify`、命令名抽样向量 | A4、A5、A6 |

依赖关系：P1b 只复用 `build.rs`（不新增构建链，J6），必须先于 P4 落地——否则 P4 会再写一套解析器，M31 的收益作废；M33 与 M1 共用同一条工具 / 命令生成链，随 P1b 一起接线、在 P4 收口。P4 依赖 P2 的 `Record` 化（条目名映射要接 `StorageEntryId`）；P3 与 P4 可并行，但 P4 的 `FeatureId` 落地后才能删 M5。

**不做项**（J12，已判保留，不进任何切片）：M10 整条（`RESOURCES` 表）、M12（模块名 ↔ `GROUP`）、M14 的 `dir_name::ALL` 与 getter 部分、M9、M28、M29、M31 残留的派生规则向量。这些条目一旦尝试「清零」，唯一能走的就是宏或运行期兜底，按 J11 / J12 一律驳回。

---

## 8 不做

| 编号 | 不做 | 理由 |
|---|---|---|
| X1 | 把 M9 / M28 / M29 也「消除」 | 跨语言运行时事实与 golden，无共同真源可合并（J3） |
| X2 | 为了让 `coreBoundary` 归零而放宽关闭态门禁 | [feature-gating-spec](./feature-gating-spec.md) 是硬约束（J9） |
| X3 | 引入第二条生成链（第二套 codegen 工具 / 第二份 schema） | J6：只扩展现有 `contract:gen` 目标 |
| X4 | 把结构型门禁改成更复杂的正则或「聪明的启发式」 | 误判 / 漏判不可控；要么 AST 工具，要么下沉纯函数（J7） |
| X5 | 用 `Record<string, unknown>` 或 `as unknown as` 打通类型化闭集 | 项目规则禁止；等于用类型逃逸换测试删除，质量净下降 |
| X6 | 把宏展开（`macro_rules!` / proc-macro）当作收敛手段 | J11：报错定位指向宏、`rustfmt` 不格式化宏体、IDE 补全 / 跳转失效、`cargo doc` 只剩调用、逐条设计注释无处安放；`macro_rules!` 是 token 层，不能切分字符串、不能做类型分支；跨语言 / 跨 crate 物理上不可用 |
| X7 | 为「门禁清零」在找不到低档机制时硬造机制（宏、运行期兜底、用启动期 panic 替代编译期 / 测试期断言） | J12：判「保留」即可。保留不是失败，是承认它已是该事实的唯一判据 |
| X8 | 用数量魔法数（`agentTools.size === 14` / `declared.len() >= 12` / `"MOUNTS"` 出现 2 次）当内容判据 | 数字只说明「解析器没空」，不说明「内容对」；加一条即误报、删一条即漏判（R10） |
| X9 | 删掉 4 套解析器中的若干套就算消除 | 真源仍是 1 份、规则仍是 N−1 份，判据没有减少（J13） |

---

## 9 验收

| 编号 | 判据 |
|---|---|
| A1 | P1 删除后，`npm run typecheck` 与 `cargo test` 全绿；`protocol_contract.rs` 仍覆盖 camelCase / `Option` 键恒在 / 往返 |
| A2 | P2 的每个 `Record<Union, …>` 删掉一个键后 `tsc` 必须报错；`reasonText` 删掉一个 `case` 后 `tsc` 必须报错；`en-US` 删掉一个键后 `tsc` 必须报错 |
| A3 | P3 的 builder 对坏引用 / 孤儿 sidebar 必须抛错；conf applier 泛型化后「结构体存在但没注册」仍有门禁拦住；`Owner` 枚举使 `owner` 与路由 token 的跨类型比较无法构造；`key` / `segments` 派生后旧的一致性断言可删且派生值不变 |
| A4 | P4 生成器在 `features.json` 增删一个 id 后，挂载表 / `vite-env` / registry / `FeatureId` 同步变化；漏改任何一侧 `contract:verify` 或编译必须失败 |
| A5 | 每条被删门禁都在提交说明里给出替代门禁与「反向验证」记录（改错后门禁变红的输出） |
| A6 | 关闭态产物门禁（`assert-feature-absent` / `feature-bundle-guard`）与双语对齐脚本的判定口径未放宽；`docs/` 引用与本文判定一致 |
| A7 | 各 P 切片未新增任何用于门禁消除的 `macro_rules!` / proc-macro；§5 判「保留」的条目（M9 / M10 / M12 / M14 残留 / M28 / M29）在实施后仍以测试或纯函数校验存在，未被替换成宏或运行期兜底（J11 / J12） |
| A8 | P1b 后：在 `generate_handler!` 增删一条命令，生成物必须同步变化，`contract:verify` 或编译必须失败；删除 `rustCommands.ts` 后前端命令清单仍与真源一致；`command_registry.rs` 的 lookahead 漏判不得回归（用一条多行 / 带文档注释的签名用例验证）；跨插件重名触发 `build.rs` panic |
| A9 | P3 删除 M30（b5）前，把关闭态某 hook 的参数或返回类型改错，`cargo check --no-default-features` 必须变红；恢复后全 lane 绿（J4 反向验证） |