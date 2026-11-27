# I83 — 一致性门禁可消除性设计

| 项 | 值 |
|---|---|
| 日期 | 2026-11-27 |
| 类型 | 设计（判定矩阵与方案） |
| 关联 | [test-lifecycle-spec](./test-lifecycle-spec.md)（C2 自我印证、C10 回收触发、C14 golden）、[CODE-REVIEW-PRINCIPLE](../principle/CODE-REVIEW-PRINCIPLE.md)（D2 契约单一来源、D5 重复块收敛、D13 测试策略、D14 构建与质量门禁）、[I82-slicability-optimization-spec](./I82-slicability-optimization-spec.md)（同批生成链与门禁范式）、[feature-optional-binary-spec](./feature-optional-binary-spec.md)（关闭态门禁不得放宽）、[I75-startup-layering-spec](./I75-startup-layering-spec.md)（启动门禁口径）、[doc-naming-spec](./doc-naming-spec.md) |
| 一句话 | 用「独立真源数减一」作为唯一判据，把每条非生成类一致性门禁判成**消除 / 改造 / 保留**，并要求删除必须带替代门禁与反向验证 |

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
| J8 | 实施顺序固定：**P1 删恒真冗余 → P2 闭集类型化 → P3 构造期与宏 → P4 装配面单源生成**。P1/P2 不改构建链，P3/P4 才引入生成，因此风险递增、可独立回滚 | 与 I82 的生成链分阶段策略一致；先拿零成本收益 |
| J9 | 关闭态产物门禁（feature-optional-binary-spec）与双语对齐门禁的判定口径**只允许加强**，不得以「消除重复」为由放宽或跳过 | 这两类门禁是既有硬约束，本文只处理它们之外的重复层 |
| J10 | 本文只出判定与方案，不改代码；代码改动按 P 切片另立任务清单，每片独立验收 | 避免「设计文档顺带重构」把判定与实现混在一次提交 |

---

## 1 定位与范围

### 1.1 本文管什么

- DTO / `confTypes` 生成物**之外**的一致性门禁：前后端命令面、配置槽位、特性装配、受管目录、文案对称、依赖方向与分层。
- 每条门禁的**载体 A / 载体 B**、形态、处置（消除 / 改造 / 保留）、替代机制。
- 删除测试的前置条件与验收方式。

### 1.2 本文不管什么

- 生成物新鲜度（`scripts/contract-check.mjs` 已覆盖，按需求排除）。
- 测试本身写得好不好（CODE-REVIEW-PRINCIPLE D13 唯一来源，本文不复述）。
- 具体排期、任务拆分与人力（P 切片只给顺序与依赖）。
- 任何业务语义改写；P3/P4 的改动以机械搬移与生成替换为主。

### 1.3 与既有文档的关系

I82 处理「代码多了不好分头改」（切分与目录收集），本文处理「同一事实写了两遍」。两者共用同一条生成链（`contract:gen`），但对象不同：I82 是文件与 crate 边界，本文是跨载体一致性。`feature-optional-binary-spec` 与 `test-lifecycle-spec` 是本文的硬边界，不复述其条款。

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
| 单源化 | 一侧改为另一侧的生成物（`contract:gen` / `build.rs` / 宏展开 / 分布式注册） | 「两侧条目集合相同」 | 生成器自身是否正确（需 1 条向量测试） |
| 编译期化 | 闭集联合类型 + `Record` / 新类型 / 私有字段 / 穷尽 `switch` + `never` | 「集合成员合法」「字段存在」「分支齐全」 | 「值是否等于某个字面量」「两侧顺序一致」 |
| 构造期化 | builder / `validate_*` / 构造函数抛错 | 「引用指向已声明项」「表内自洽」 | 「跨进程 / 跨语言两侧一致」 |

### 2.3 判定流程

```text
这条门禁的两侧是什么？
├─ 两侧是同一事实的两份手写载体 ──> 能否把一侧改成生成物 / 宏展开？ ──是──> 消除（S5/S3）
│                                                        └─否──> 能否让编译器断言？ ──是──> 消除（S1/S2）
│                                                                              └─否──> 改造：构造期化（S4）
├─ 两侧之一是生成物，另一侧是手写 ──> 生成器内置断言（panic）──> 改造（S6）
├─ 两侧是不同层 / 不同语言的运行时事实 ──> 保留（§5）
└─ 断言的是「代码形状」 ──> 换 AST 工具或下沉纯函数 ──> 改造（S7/S8）
```

### 2.4 反例判据（看起来能消除、实际不能）

| 反例 | 为什么不能消除 |
|---|---|
| 占位符对称（`{{max}}` 两侧一致） | 占位符是字符串内部结构，类型系统无法比较；只有脚本能解析 |
| 启动顺序（`single_instance` 在 `log_plugin` 之前） | 顺序是运行期语义，类型与构造期都无法表达「先于」 |
| `Option` 键恒在 / camelCase | 这是 serde 的**运行期**输出行为，只有真实序列化能验证 |
| 派生器自身正确（build.rs 的命令名提取规则） | 单源化后仍需要一条向量测试守住派生规则，否则规则漂移会静默产出空集 |
| 规格事实（工具分类、审批文案、统计档位） | 期望值不来自代码，删掉即失去唯一判据（C2 例外） |

---

## 3 现状盘点与判定矩阵

载体 A / B 列写的是**独立可读的两份来源**。处置含义：**消除**＝门禁可删；**改造**＝门禁缩到最小或换实现；**保留**＝不动。

### 3.1 命令与接口面

| 编号 | 一致性内容 | 门禁 | 载体 A | 载体 B | 形态 | 处置 | 方案 |
|---|---|---|---|---|---|---|---|
| M1 | 前端调用点命令 ↔ 后端注册命令（双向差集 + vault 子集 + 不重复） | `src/services/__tests__/commandNames.test.ts` | `src/**` 中 `invoke("…")` / `tauriInvoke("…")` / `invoke: "…"` 槽位 | `src-tauri/src/ipc.rs` 与 `src-tauri/src/feature_plugins/*_plugin.rs` 的 `generate_handler!` | 对账 | 消除 | S2 |
| M2 | 插件注册命令 ↔ ACL 权限清单（双向 + 跨特性不重名） | `src-tauri/tests/assembly_contract.rs` a4 / a7 | 插件文件 `generate_handler!` | `src-tauri/gen/schemas/acl-manifests.json`（build.rs 从同一真源派生） | 对账（同源 + 派生器） | 改造 | S6 |
| M3 | 宿主与插件命令不重叠 | `assembly_contract.rs` a6 | `ipc.rs` 注册块 | 插件注册块 | 对账 | 消除 | S5 生成器断言 |
| M4 | 配置槽位 `invoke` ↔ 后端命令清单 | `src/settings/__tests__/confSlotContract.test.ts` | 前端 `conf.ts` 的 `invoke` 字面量 | Rust 命令清单 | 对账 | 消除 | S2 + S4 |
| M5 | 槽位 `group` / `namespace` ↔ 特性名与生成 `ConfGroup` | `confSlotContract.test.ts` | 前端槽位声明 | `config/features.json` + 生成 `confTypes` | 对账 | 消除 | S2 |

### 3.2 特性装配面

| 编号 | 一致性内容 | 门禁 | 载体 A | 载体 B | 形态 | 处置 | 方案 |
|---|---|---|---|---|---|---|---|
| M6 | 特性清单四方一致：`features.json` ↔ `Cargo.toml [features]` ↔ `feature_mounts.rs` ↔ `*_plugin.rs` | `assembly_contract.rs` b2 / b2 schema | 手写清单 | 手写挂载表 + 磁盘文件 + Cargo 清单 | 对账（四方） | 消除 | S5 |
| M7 | 特性「足迹」：7 个装配点 + 12 个遍历文件（含 `*_ENABLED`、cargoFeature、前端 registry、`vite-env`、capabilities） | `src/features/__tests__/coreBoundary.test.ts` | 手写足迹白名单 | 扫描源码 | 对账 + 结构 | 改造 | S5 收缩白名单 |
| M8 | `FeatureModule` 内部引用完整性（`navParent→sidebar`、`categoryId→categories`、`pageId→pages`、`field.group→confs`、`field.section→sections`、sidebar 无孤儿） | `src/features/__tests__/featureModuleRefs.test.ts` | 模块对象自身 | 模块对象自身集合 | 结构（自洽） | 改造 | S4 |
| M9 | 生成窗口首帧配置需求 ↔ 已注册 conf 槽位 | `src/__tests__/startupBoundary.test.ts` G6 | 生成的需求文件 | 前端运行时槽位注册表 | 对账（跨语言） | 保留 | — |
| M10 | `RESOURCES` 表自洽：`build` 文件↔函数存在、`needs` 指向表内且声明在前、集合成员唯一、`severity` 由集合派生、`needs` 与源码是否读 `ctx.boot()` 一致 | `src-tauri/tests/startup_contract.rs` g1 | `boot/resources.rs` 字符串表 | 各 `boot/build/*.rs` 函数体 | 对账 + 结构 | 改造 | S3 |

### 3.3 配置面

| 编号 | 一致性内容 | 门禁 | 载体 A | 载体 B | 形态 | 处置 | 方案 |
|---|---|---|---|---|---|---|---|
| M11 | conf applier 分组 ↔ 配置组结构体（双向 + 不重复） | `assembly_contract.rs` a8 | `register_conf_applier("…")` 字符串 | `assistant-config` 与特性 crate `conf.rs` 的 `GROUP` | 对账 | 消除 | S3 |
| M12 | 模块名 ↔ `GROUP` 常量逐字相等 | `assembly_contract.rs` a8 前半 | `*_conf` 模块名 | `GROUP: &str` 字面量 | 对账 | 消除 | S3 |
| M13 | `tauri.conf.json` 的 `identifier` ↔ `APP_IDENTIFIER`；`assetProtocol.scope.allow` ↔ `AppDirs::asset_scopes()` | `src-tauri/tests/app_dirs_contract.rs` | 手写 JSON | Rust 常量 / 函数 | 对账 | 消除 | S6 |
| M14 | `MANAGED_ROOTS` ↔ `dir_name::ALL`；`key` ↔ `segments.first()` ↔ 各 getter | `src-tauri/src/app_dirs/registry.rs` 内联单测 | 登记表 | 常量数组 + getter 实现 | 对账 | 改造 | S3 |
| M15 | `owner` 标签不得冒充路由 token（feature 名 / 可选 crate 类型名） | `registry.rs` 内联单测 V22 | `owner: &str` 字面量 | 手写 feature 名 / 类型名清单 | 结构 | 消除 | S3 |
| M16 | vault 命令里的 `.vault_*` 访问 ↔ `VaultConf` 的 `pub` 字段（含字段数下限） | `src-tauri/crates/assistant-vault/tests/conf_keys.rs` | 源码文本 | 结构体字段 | 对账 | 消除 | 删除 |
| M17 | `assistant-config` 无特性 schema / 无按特性分叉 | `src-tauri/crates/assistant-config/tests/structure.rs` | 源码文本 | 特性 id 清单 | 结构 | 改造 | S7 |
| M18 | `assistant-protocol` 零内部依赖 / 依赖白名单 / 不导出 TS | `src-tauri/crates/assistant-protocol/tests/no_internal_deps.rs` | 源码 + `Cargo.toml` | 白名单 | 结构 | 改造 | S7 |

### 3.4 文案面

| 编号 | 一致性内容 | 门禁 | 载体 A | 载体 B | 形态 | 处置 | 方案 |
|---|---|---|---|---|---|---|---|
| M19 | 各 locale 键集完全对称 | `scripts/check-i18n-parity.mjs`（键集部分） | `zh-CN.json` | 其它 locale | 对账 | 消除 | S1 |
| M20 | 存储条目 key ↔ `entries.names.*` 文案路径（两语言都存在） | `src/settings/pages/storage/__tests__/lexicon.test.ts` | 手写 `ENTRY_KEYS` / `ENTRY_NAME_PATHS` 两个数组 | `lexicon.ts` 映射 + locale | 对账 | 消除 | S1 + S2 |
| M21 | 审批四档 `LEVELS` ↔ locale 选项键集（三处选项对象） | `src/chat/tool/__tests__/approvalRulesUi.test.ts` | 手写 `LEVELS` 数组 | locale 选项对象 | 对账 | 消除（键集部分） | S1 |
| M22 | `reasonText` 覆盖六种原因且无 `default` 兜底 | `approvalRulesUi.test.ts` | 手写原因清单 | 源码 `case` 分支 | 结构 | 消除 | S1 |

### 3.5 结构与分层面

| 编号 | 一致性内容 | 门禁 | 载体 A | 载体 B | 形态 | 处置 | 方案 |
|---|---|---|---|---|---|---|---|
| M23 | 控制路径不依赖观测模块；观测不依赖控制 / 渲染层；组合层唯一接线；投影纯函数 | `src/stores/agent/observation/__tests__/dependencyDirection.test.ts` | 源码 import 语句 | 方向规则 | 结构 | 改造 | S7 |
| M24 | 编排侧与观测侧隔离（禁止 import / 调用）、CSS 无颜色字面量、卡片内控件数量 | `src/features/__tests__/orchestrationBoundary.test.ts` | 源码文本 | 规则清单 | 结构 | 改造 | S7 + S8 |
| M25 | 聊天面板与设置页面板语义同口径（JSX 分支无 `Checkbox`、CSS 声明值） | `src/chat/tool/__tests__/panelStructure.test.ts` | JSX 文本切片 | 规则 | 结构 | 改造 | S8 |
| M26 | `#[cfg]` 只许出现在边界文件；`lib.rs` 行数上限；挂载表无 `cfg` | `assembly_contract.rs` a1 / a3 / b1 | 源码文本 | 规则 | 结构 | 改造（a3 保留） | S5 |

### 3.6 协议运行时

| 编号 | 一致性内容 | 门禁 | 载体 A | 载体 B | 形态 | 处置 | 方案 |
|---|---|---|---|---|---|---|---|
| M27 | 前端对**本地构造**的 DTO 字面量断言 camelCase 键存在 / 缺失，及 `JSON.parse(JSON.stringify())` 往返保字段 | `src/chat/core/__tests__/protocolContract.test.ts` | 字面量对象 | 同一对象的键 | 恒真 | 消除 | 删除 |
| M28 | Rust 侧真实 serde：camelCase、`Option` 键恒在、`deny_unknown_fields` 往返 | `src-tauri/tests/protocol_contract.rs` | 序列化输出 | 契约 | 事实（运行期） | 保留 | — |
| M29 | 设置快照装配结果的两份独立投影 | `src/settings/__tests__/settingsSnapshot.golden.test.ts` | 装配结果 | golden | 事实（golden） | 保留 | — |

---

## 4 方案

### S1 闭集类型化（前端）

**机制**：把「手写数组 + 文案对象」改成「生成联合类型 + `Record<Union, …>`」，让缺键 / 多键 / 漏分支变成 `tsc` 报错。

| 落点 | 现状 | 改法 | 删除的门禁 |
|---|---|---|---|
| 审批四档 | `APPROVAL_LEVELS: ApprovalLevelDto[]` + locale 选项对象，两侧手写 | 声明 `const APPROVAL_OPTIONS: Record<ApprovalLevelDto, { label: I18nPath; desc: I18nPath }>`，UI 顺序由 `Object.entries` 派生 | M21 |
| 审批原因 | `switch` + 六分支，测试扫源码 `case` | `default` 分支写 `const _exhaustive: never = reason;`，漏分支即编译失败 | M22 |
| 存储条目名 | `ENTRY_NAME_KEYS` + 手写 `ENTRY_KEYS` / `ENTRY_NAME_PATHS` 两个数组 | `Record<StorageEntryId, I18nPath>`，`StorageEntryId` 由契约生成（S2） | M20 |
| locale 键集 | 脚本比对 `zh-CN` 与 `en-US` 键集 | `const enUS: SameShape<typeof zhCN> = {…}`（叶子映射为 `string`），缺键即编译失败 | M19 键集部分 |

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

**前置**：生成器需在 `contract:gen` 内新增目标，并纳入 `contract:verify` 的新鲜度比对（J6）。

**残留**：`pluginCommand(namespace, command)` 的运行时拼接仍需 namespace 是 `FeatureId`；生成器自身正确性靠 1 条向量测试（把真源命令名与生成物抽样比对）。

**成本**：中（生成器 + 调用点类型化改造）。**风险**：类型化 `invoke` 会牵出大量调用点签名改动，需与 P4 一并做，避免中间态既有类型化又有裸字符串。

### S3 Rust 注册宏化

**机制**：把「字符串登记 + 测试对账」改成「宏一次展开 / 类型派生」，让不可能状态在编译期消失。

| 落点 | 改法 | 替代 | 残留 |
|---|---|---|---|
| conf applier 分组（M11/M12） | `register_conf_applier::<T>()`，`group` 取 `T::GROUP`；`GROUP` 由宏按 `module_path!()` 末段生成，不再手写字面量 | a8 的分组对账大半 | 「结构体存在但没注册」仍需一条门禁：用分布式注册（`inventory` / `linkme`）或宏列表，把「漏注册」变成「漏进列表」 |
| 受管目录（M14） | `managed_dir!(LOGS, "logs", …)` 一次生成常量与表项；`AppDirs` 的 getter 由宏按表生成 | `MANAGED_ROOTS ↔ dir_name::ALL`、`key ↔ segments`、getter 一致性 | `stats_mode` 档位断言是设计决策事实，保留 |
| `owner` 标签（M15） | `Owner` 枚举（`Core` / `Feature(FeatureId)` / `External(&'static str)`），展示标签由枚举派生；路由 token 用 `FeatureId` 新类型 | V22 整条 | 无（跨类型比较无法构造） |
| `RESOURCES` 表（M10） | `build` 由 `"文件::函数"` 字符串改为 `fn(&mut BootCtx)` 指针；`needs` 改为 `ResourceId` 枚举；顺序由运行期拓扑排序（环即 panic）替代「声明在前」断言 | 文件↔函数存在、`needs` 指向表内、声明在前 | 「函数体是否真读 `ctx.boot()`」仍无法编译期表达，保留一条（可改为 debug 断言） |

**成本**：中。**风险**：宏展开后报错位置指向宏而非调用点，需在宏内 `stringify!` 出原名；分布式注册引入新依赖，须先按 D12 评估。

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

---

## 5 保留清单

| 编号 | 保留项 | 失效模式（为什么测试是唯一判据） |
|---|---|---|
| M9 | 首帧需求 ↔ 运行时槽位 | 一侧是 Rust 生成物，一侧是前端运行时注册表；没有共同真源可合并 |
| M10 残留 | `needs` 与函数体是否读 `ctx.boot()` | 「函数体行为」无法由类型或宏表达 |
| M14 残留 | `stats_mode` 档位 | 设计决策事实（`Inline` / `Deferred` 的取舍理由在规格里） |
| M19 残留 | 占位符对称、空文案 | 字符串内部结构，类型系统不可比较 |
| M21 残留 | 审批文案值（`dangerous_only` = 谨慎 / Cautious、不得含「默认」、`workspace_write` 含 `.env`）与 `user_rule` 路径独立 | 期望值来自 I70 的命名决策，属规格事实 |
| M26 a3 | `lib.rs` 行数上限 | 行数是规模事实，只能扫描 |
| M28 | Rust serde 行为 | 运行期序列化，只有真实序列化能验证 |
| M29 | 设置快照 golden | 装配结果的独立投影（C14 明确保留） |
| 其余 | 启动顺序、工具分类、统计口径 | 期望值来自规格 / 缺陷单，删掉即失去判据（C2 例外） |

---

## 6 风险与反模式

| 编号 | 风险 / 反模式 | 说明 | 对策 |
|---|---|---|---|
| R1 | 自我印证 | 测试或类型引用实现侧同一数组，两侧同源，删掉就没人守 | J5：只消费契约侧生成类型；实现侧数组不进期望值 |
| R2 | 生成物回流 | 有人手改生成物，或生成物入库后与源码不同步 | 生成头注释 + `contract:verify` 的 `git diff --exit-code` |
| R3 | 双门禁长期共存 | 新工具（ESLint / cargo-deny）上了，旧测试没删，维护两套口径 | 每个 P 切片「新增即删旧」，不允许并存超过一个切片 |
| R4 | 真空期 | 先删测试、后补门禁，中间若干提交无判据 | J4 / C11：先迁移后删除，同一次提交内完成 |
| R5 | 宏掩盖错误位置 | 宏展开后编译错误指向宏定义而非调用点 | 宏内 `stringify!` 回显原始标识符；报错文案带模块名 |
| R6 | 门禁口径漂移 | 扫描型门禁因源码改名而解析到空集，断言静默通过 | 保留 `expectNonEmpty()` 类自检；生成器输出非空即 panic |
| R7 | 过度设计 | 为 3 条常量引入代码生成，生成链复杂度超过收益 | 只有「载体数 ≥ 2 且会持续增长」才走生成；一次性清单用类型或宏 |
| R8 | 类型化闭集退化 | `Record<string, unknown>` 中转或 `as` 断言绕过键检查 | 项目规则已禁止 `Record<string, unknown>`；新增闭集必须写 `Record<Union, …>` 且禁止 `as` |

---

## 7 实施切片

| 切片 | 内容 | 可删门禁 | 新增替代门禁 | 验收 |
|---|---|---|---|---|
| P1 | 删除恒真冗余：前端 `protocolContract.test.ts`、`assistant-vault/tests/conf_keys.rs` | M27、M16 | 无（编译期已覆盖）；`protocol_contract.rs` 保持不动 | A1、A5 |
| P2 | 闭集类型化：审批四档 / 原因、存储条目名、locale 键集 | M19 键集部分、M20、M21、M22 | `tsc` 键检查 + `never` 兜底；占位符脚本保留 | A2、A5 |
| P3 | 构造期与编译期前移：`defineFeatureModule()`、conf applier 泛型、`managed_dir!`、`Owner` 枚举、`RESOURCES` 指针化、`build.rs` 断言（`tauri.conf.json`、插件→ACL 派生器） | M2、M8、M10 部分、M11、M12、M13、M14、M15 | builder 单测（3 条）、派生规则向量测试、拓扑排序环断言 | A3、A5 |
| P4 | 装配面单源生成 + 命令 / 特性 / 条目 id 类型化 | M1、M3、M4、M5、M6、M7 大部分 | 生成器非空断言、`contract:verify`、命令名抽样向量 | A4、A5、A6 |

依赖关系：P4 依赖 P2 的 `Record` 化（条目名映射要接 `StorageEntryId`）；P3 与 P4 可并行，但 P4 的 `FeatureId` 落地后才能删 M5。

---

## 8 不做

| 编号 | 不做 | 理由 |
|---|---|---|
| X1 | 把 M9 / M28 / M29 也「消除」 | 跨语言运行时事实与 golden，无共同真源可合并（J3） |
| X2 | 为了让 `coreBoundary` 归零而放宽关闭态门禁 | feature-optional-binary-spec 是硬约束（J9） |
| X3 | 引入第二条生成链（第二套 codegen 工具 / 第二份 schema） | J6：只扩展现有 `contract:gen` 目标 |
| X4 | 把结构型门禁改成更复杂的正则或「聪明的启发式」 | 误判 / 漏判不可控；要么 AST 工具，要么下沉纯函数（J7） |
| X5 | 用 `Record<string, unknown>` 或 `as unknown as` 打通类型化闭集 | 项目规则禁止；等于用类型逃逸换测试删除，质量净下降 |

---

## 9 验收

| 编号 | 判据 |
|---|---|
| A1 | P1 删除后，`npm run typecheck` 与 `cargo test` 全绿；`protocol_contract.rs` 仍覆盖 camelCase / `Option` 键恒在 / 往返 |
| A2 | P2 的每个 `Record<Union, …>` 删掉一个键后 `tsc` 必须报错；`reasonText` 删掉一个 `case` 后 `tsc` 必须报错；`en-US` 删掉一个键后 `tsc` 必须报错 |
| A3 | P3 的 builder 对坏引用 / 孤儿 sidebar 必须抛错；`RESOURCES` 造一个环必须 panic；宏展开的报错信息含原始模块名 |
| A4 | P4 生成器在 `features.json` 增删一个 id 后，挂载表 / `vite-env` / registry / `FeatureId` 同步变化；漏改任何一侧 `contract:verify` 或编译必须失败 |
| A5 | 每条被删门禁都在提交说明里给出替代门禁与「反向验证」记录（改错后门禁变红的输出） |
| A6 | 关闭态产物门禁（`assert-feature-absent` / `feature-bundle-guard`）与双语对齐脚本的判定口径未放宽；`docs/` 引用与本文判定一致 |