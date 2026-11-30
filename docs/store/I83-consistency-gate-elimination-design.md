# I83 — 一致性门禁可消除性设计

| 项 | 值 |
|---|---|
| 日期 | 2026-11-27 |
| 复核 | 2026-11-27 对照代码逐条核对，新增 J13、§2.5、§3.7（M30–M33）、S9、R9–R10、P1b、X8–X9、A8–A9；修正 M1 / M3 / M7 / M20 / M26 的处置与前置 |
| 复核 | 2026-11-28 二次核对（I82 P1 / P2b 与 I84 落地后）：新增 J14、§1.4、§3.8（M34–M38）、R11、A10–A11、P5；修正 M13 / M14 改判保留、M19 / M20 / M26 / M28 的现状与门禁落点、S1 的 locale 与条目名落点、S2 的解析器与落盘约束、S3 / S6 的不做项；修正档 1 的示例与 R10 的口径 |
| 复核 | 2026-11-28 三次核对（P1 已落地、`build.rs` 实测 112 行）：判据层 J1–J14 经实测确认无需改动；落点层改判 M19 为**保留**、M33 改「枚举 + ts-rs」、M7 前置改 AST、S5 的 Cargo 断言改只读 `CARGO_FEATURE_*`、S2 改「消费 ACL 派生产物 + 测试侧生成」并删 S6 的恒真断言、新鲜度登记点由「三处」更正为「每生成物 5 处」；新增 J15、R12、A12–A13 |
| 复核 | 2026-11-28 四次核对（`build.rs` 逐行复核）：确认其现有职责全部落在 §1.2 允许范围（`read_dir` 发现插件、`generate_handler!` 解析、`InlinedPlugin::commands()` + `try_build` 必需；3 处解析自检属 R10 允许的 0/1 阈值自检）；新增 `P0` 就地精简切片（删 `rerun-if-changed=src`、删循环内重复声明、合并 `Box::leak`），不改 ACL 产物与解析面 |
| 复核 | 2026-11-29 五次核对（`M20` 裁决）：实测 `I18nPath = DeepKeys<typeof zhCN>`（`src/i18n/index.ts:49`）已是 zh-CN 全键闭集、`check-i18n.mjs --only parity` 覆盖双语键集对称，判 `M20` **消除**（撤销「暂停待裁决」），`P2-1`～`P2-3` 恢复执行；裁决记入 §1.4 |
| 复核 | 2026-11-29 六次核对（`M21`–`M38` 逐条定档）：`M15` 加前置条件（`owner` 须为无 `&'static str` 变体的封闭枚举，否则 V22 的两条 marker 断言必须留）；`M21` 修正为「两个 locale 根各一套 Record」（`chat` / `settings` 不可合并）；`M22` 修正删测试理由为「测试恒真（`tsc` 已捕获 `TS2366`）」，`never` 仅为定位收益；`M23` 定档「5 项换 lint + 2 条语义必留」；`M24` 定档「import 禁令 + stylelint 可换，`"detail"` / `frame` 与 JSX 守卫必留」；`M32` 逐条定档为「b7 消除、b1 / b8 / b10 改造、b4 / b6 / b9 / b12 保留」；`M33` 确认 15 处 `TOOL_ID` 基线成立。保留清单补 `M32 残留`、`M23 / M24 残留` 两行 |
| 类型 | 设计（判定矩阵与方案） |
| 关联 | 执行台账：[I83-consistency-gate-elimination-tasklist](./I83-consistency-gate-elimination-tasklist.md)；[test-lifecycle-spec](./test-lifecycle-spec.md)（C2 自我印证、C10 回收触发、C14 golden）、[CODE-REVIEW-PRINCIPLE](../principle/CODE-REVIEW-PRINCIPLE.md)（D2 契约单一来源、D5 重复块收敛、D13 测试策略、D14 构建与质量门禁）、[I82-slicability-optimization-spec](./I82-slicability-optimization-spec.md)（同批生成链与门禁范式）、[feature-gating-spec](./feature-gating-spec.md)（关闭态门禁不得放宽）、I75-startup-layering-spec（已归档）（启动门禁口径）、[doc-naming-spec](./doc-naming-spec.md) |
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
| J8 | 实施顺序固定：**P1 删恒真冗余 → P1b 命令真源单源化 → P2 闭集类型化 → P3 构造期与编译期前移 → P4 装配面单源生成**。P1/P2/P3 不改构建链；P1b 只改既有 `contract:gen` 的接线（新增 1 个生成目标与登记点），不引入第二条构建链（J6）；只有 P4 新增装配面生成。因此风险递增、可独立回滚 | 与 I82 的生成链分阶段策略一致；先拿零成本收益；P1b 处理「一份真源被多套解析器重复解析」（J13），收益大于 P2/P3，故紧随 P1 |
| J9 | 关闭态产物门禁（[feature-gating-spec](./feature-gating-spec.md) §5）与双语对齐门禁的判定口径**只允许加强**，不得以「消除重复」为由放宽或跳过 | 这两类门禁是既有硬约束，本文只处理它们之外的重复层 |
| J10 | 本文只出判定与方案，不改代码；代码改动按 P 切片另立任务清单，每片独立验收 | 避免「设计文档顺带重构」把判定与实现混在一次提交 |
| J11 | **宏展开不作为收敛手段**。`macro_rules!` / proc-macro 只在「实例完全同构、无独立语义、无独立注释」的机械样板场景使用，一致性门禁的消除一律不用宏。理由：报错定位退化（指向宏而非调用点）、`rustfmt` 不格式化宏体、IDE 补全 / 跳转 / 找引用失效、`cargo doc` 只剩宏调用、每条实例的设计注释无处安放；且 `macro_rules!` 是 token 层，不能切分字符串（`"orb_conf"` 无法变成 `"orb"`）、不能做类型分支，稍复杂即需 proc-macro crate（新依赖 + 编译期成本 + hygiene 约束）。跨语言 / 跨 crate 门禁物理上不可用宏 | 宏把「可导航、可审查的数据表」变成「人脑需展开的 token 流」，门禁的可解释性下降，与 J4 的「反向验证」要求冲突 |
| J12 | **找不到合适手段就不做**。若一条门禁的载体无法在低档机制（删一侧 / 删约定 / 运行期派生 / 泛型 / 枚举 / const 断言 / 纯函数校验 / 生成物）内消除或改造，则**保持现状并判「保留」**，不得为「清零」引入宏、proc-macro 或运行期兜底（如把编译期 / 测试期断言换成启动期 panic）。判「保留」不是失败，是承认它已是该事实的唯一判据 | 与 J1 互补：J1 判「能否消除」，J12 判「消除的代价是否值得」；与 R7 同向 |
| J13 | 同一份源码被 N 套手写解析器解析时，**真源数仍是 1，但派生规则有 N 份**：处置是让派生规则收敛为 **1 份实现**（生成器 / `build.rs` / 共享模块），测试按**独立规则数**保留向量——同一真源上若存在两条互不替代的规则（「注册块解析」与「`#[command]` 声明扫描」各对应一份真源），各留 1 条；**不得把「删掉其中一个解析器」当作消除**（规则仍散落在其余 N−1 份里，判据没有减少），也**不得把两条规则压成「1 条向量」后只守其中一条** | 派生器自身正确性也要向量守住（§2.4）；4 套解析器任一规则漂移都会让门禁静默漏判（R6） |
| J14 | 本文与下游任务清单冲突时，**以本文判定为准**，但裁决必须记入 §1.4：下游「连续 N 个版本无独立捕获才允许合并」一类的时间型判据，只在本文判「保留」的条目上生效；本文判「消除」的条目按 J4 直接删，不得叠加上游未要求的时间窗 | 时间型判据没有可观察的完成条件，叠加后会让「消除」永久不落地；反向验证（J4）比「等三个版本」更早暴露误删 |
| J15 | **编译期化的收益与闭集规模反相关**：类型层收敛（档 2）的价值在「报错可读」——闭集越小，`tsc` / `rustc` 的报错越接近脚本级定位；闭集大到数千键时，编译器会把整个类型打印出来，定位能力反而不如脚本。故档 2 需同时满足「集合规模小」与「报错可读」，否则按 J12 判保留 | M19：2083 个叶子键的 `SameShape` 一旦失配，`tsc` 输出整份对象类型，而脚本直接给出 `missing key: <path>` |

---

## 1 定位与范围

### 1.1 本文管什么

- DTO / `confTypes` 生成物**之外**的一致性门禁：前后端命令面、配置槽位、特性装配、受管目录、文案对称、依赖方向与分层。
- 每条门禁的**载体 A / 载体 B**、形态、处置（消除 / 改造 / 保留）、替代机制。
- 同一份真源被**多套手写解析器**重复解析的情形（§2.5，J13）。
- 删除测试的前置条件与验收方式。

### 1.2 本文不管什么

- 生成物新鲜度机制本身（`scripts/contract-check.mjs` 已覆盖）；但**新增生成物必须登记进这套既有机制**（R11），登记动作属方案前置，不在本文设计范围。
- `build.rs` 的职责边界（结论已定，本文只引用不复述）：**只保留 tauri-build ACL 输入（`InlinedPlugin::commands()`）、`rerun-if-changed` 与链接 / 环境配置**；纯校验与生成职责一律移到测试侧，与既有 `contract:gen` 目标同构。`build.rs` 的失败出口是 `failed to run custom build command`，对「内容对账」类失败过于粗暴，且无法区分「构建坏了」与「契约不一致」。
- `build.rs` 职责**之内**的就地精简不属本文判定对象，但允许并登记为 `P0`（实测 112 行）：① `rerun-if-changed=src` 与读取面不匹配——`build.rs` 只读 `src/feature_plugins/**`（`plugin_commands()` 的唯一 `read_to_string`），capabilities 在 `src-tauri/capabilities/`，故全目录声明是历史残留，改任意前端源码都会白重跑一次 build script；② 循环内逐文件 `rerun-if-changed` 与目录声明重复（Cargo 对目录声明递归扫描，新增 / 删除文件也覆盖）；③ `Box::leak` 三段式（`Vec<String>` → 逐个 leak → 整片 leak）可合并为解析时一次 leak。精简**不得**改变 ACL 产物、不得新增解析面或断言，否则退回本节第一条与 §S6 的约束。
- 测试本身写得好不好（CODE-REVIEW-PRINCIPLE D13 唯一来源，本文不复述）。
- 具体排期、任务拆分与人力（P 切片只给顺序与依赖）。
- 任何业务语义改写；P3/P4 的改动以机械搬移与生成替换为主。

### 1.3 与既有文档的关系

I82 处理「代码多了不好分头改」（切分与目录收集），本文处理「同一事实写了两遍」。两者共用同一条生成链（`contract:gen`），但对象不同：I82 是文件与 crate 边界，本文是跨载体一致性。[feature-gating-spec](./feature-gating-spec.md) 与 `test-lifecycle-spec` 是本文的硬边界，不复述其条款。

### 1.4 与下游任务清单的裁决（J14）

下游任务清单对同一条门禁给出不同处置时，本文判定优先，裁决记录在此，下游清单不得反向覆盖。

| 冲突项 | 下游口径 | 本文裁决 | 依据 |
|---|---|---|---|
| 前端 DTO 字面量断言（M27） | [test-suite-remediation-tasklist](./test-suite-remediation-tasklist.md) §8：前端 `protocolContract.test.ts` 与后端 `protocol_contract.rs` 合并需「连续 3 个版本无独立捕获」 | **直接删前端文件**（P1）；后端 `protocol_contract.rs` / `protocol_dto_roundtrip.rs` 与 `contract-check` 原样保留 | 前端断言的对象是本地构造的字面量自身，无第二真源可对账；等待期没有可观察的完成条件（J14、J2「恒真」）。后端 serde 往返与生成物哈希分属运行期事实与新鲜度，不在本文消除范围（§5） |
| 审批四档键集断言（M21） | 同清单 §3：`approvalRulesUi.test.ts` 的 `LEVELS` 硬编码 4 档属「事实副本」，判保留 | **键集部分直接删**（P2），文案值断言保留 | 下游的保留理由是「改成 `import APPROVAL_LEVELS` 会退化为自我印证」；S1 改走 `Record<ApprovalLevelDto, …>` 且值为 `I18nPath`，键与文案两侧都由 `tsc` 断言，不存在自我印证，也不依赖该测试 |
| `reasonText` 源码扫描（M22） | 无下游清单条目；断言来自 I72 A11（已归档），归档文档不改 | **直接删**（P2） | 穷尽性由 `never` 兜底在 `tsc` 层表达，测试扫描 `case` 文本是同一事实的第三份载体（J5、§2.2 编译期化） |
| 存储条目名闭集化（M20） | 本文 `P2-1` 试做后按「暂停待裁决」撤回（台账 2026-11-28 回写块），未进下游清单 | **判消除**（P2-1～P2-3 恢复执行） | 实测 `I18nPath = DeepKeys<typeof zhCN>`（`src/i18n/index.ts:49`），即 zh-CN 全键闭集，故 `Record<StorageEntryId, I18nPath>` 同时表达「13 条 core 键齐备」与「每个 path 在 zh-CN 存在」；en-US 存在性由保留的 `check-i18n.mjs --only parity` 键集对称覆盖（M19）。现状用例只遍历手写 13 项并断言 `entryNameText(key) !== key`，判据被上述两层完全包含（J4 替代门禁完整）；4 条 `security/*` 由 `src/features/vault/module.ts` 运行时 `registerEntryNames` 登记、从未被该用例覆盖，闭集化不缩窄覆盖面。`key → path` 的**单射性**与「语义对应」两侧都未守，属既存缺口而非删除造成的净损失 |

冲突消解原则：下游的时间窗判据只对本文判「保留」的条目生效（J14）。下游清单若与新裁决不一致，按本文修订下游清单，而不是让本文迁就下游。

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
│  └─ 先收敛为 1 套（测试侧生成器，`build.rs` 只保留 ACL 输入），再删其余解析器与测试 ──> 改造（S2，J13）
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
| 1 | 运行期派生（一侧由另一侧算出） | 无 | — | 无影响 | 两个字段互为函数关系（`end` = `start + len`、`size` = `end - start`） |
| 2 | 类型层收敛（泛型关联常量、枚举、newtype、`const _: () = assert!`） | 无 | 精确 | 正常 | 闭集、索引对齐、穷尽分支、同 trait 多实现 |
| 3 | 纯函数校验 + 负例测试 | 无 | 精确 | 正常 | 表内自洽（`validate_registry` 范式） |
| 4 | 单源生成（`contract:gen` / `build.rs`） | 无（复用既有链） | 生成物内 | 正常（生成物可读） | 跨语言 / 跨 crate |
| — | ~~宏展开（`macro_rules!` / proc-macro）~~ | — | 指向宏 | **退化** | **不作为收敛手段**（J11）；仅限同构机械样板，且不用于门禁消除 |

**档 2 不是「只要可行就更好」**：类型层收敛的收益全部落在「报错可读」上，而报错可读性随闭集规模递减——4 档 / 6 分支时 `tsc` 直接指到缺的那个键，2083 键时会把整份对象类型打印出来。因此档 2 的适用前提是「集合规模小 + 报错可读」，越过阈值应按 J12 / J15 判保留，而不是硬上 `SameShape`。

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

判据：**同一份真源上存在 ≥ 2 套手写解析规则 → 先收敛为 1 份实现（生成器 / `build.rs` / 共享模块），再删其余解析器与测试**；收敛后按独立规则数保留向量（J13）——`generate_handler!` 的注册块与 `#[command]` 的声明面是两份真源，各留 1 条。

现场：`generate_handler![` 这一份真源被 4 套手写解析器解析——`src-tauri/build.rs`（只认 `crate::cmd::{id}::` 前缀，实测 112 行、只做 ACL 输入）、`src-tauri/tests/assembly_contract.rs`（括号深度配对）、`src/test-utils/rustCommands.ts`（第三套 + 自写注释剥离）、`assistant-vault/tests/command_registry.rs`（`#[command]` 属性 + 8 行 lookahead）。规则彼此不同，任一套漂移都会造成漏判或假红（见 M31）。

**插件组已有一份派生产物，不要再为它造解析器**：`build.rs` 把各插件的命令名传给 `InlinedPlugin::commands()`，`tauri-build` 据此产出 `src-tauri/gen/schemas/acl-manifests.json`（`allow-<plugin>-<command>` 键），`assembly_contract.rs` 的 `a4` / `a7` 已在消费它，`permission_to_command`（`allow-vault-get-conf` → `vault_get_conf`）与 `acl_plugin_name`（`serial_debug` → `serial-debug`）两条转换也已现成。插件组的解析器因此可以整体消失，只剩「读产物 + 两条命名转换」；真正需要源码解析的只有 core 组（`ipc.rs`），因为 app 级命令不进 ACL（ACL 里的 `core` 键是 tauri 内置 core 插件，不是本项目命令）。为插件组再写一套 `*_plugin.rs` 解析器属 R12。

---

## 3 现状盘点与判定矩阵

载体 A / B 列写的是**独立可读的两份来源**；同一事实存在第三份载体时在「载体」列内并列标出（见 M20、M31）。处置含义：**消除**＝门禁可删；**改造**＝门禁缩到最小或换实现；**保留**＝不动。

### 3.1 命令与接口面

| 编号 | 一致性内容 | 门禁 | 载体 A | 载体 B | 形态 | 处置 | 方案 |
|---|---|---|---|---|---|---|---|
| M1 | 前端调用点命令 ↔ 后端注册命令（双向差集 + vault 子集 + 不重复） | `src/services/__tests__/commandNames.test.ts` | `src/**` 中 `invoke("…")` / `tauriInvoke("…")` / `invoke: "…"` 槽位 | `src-tauri/src/ipc.rs` 的 `generate_handler!`（core）+ `src-tauri/gen/schemas/acl-manifests.json` 的 `allow-*` 键（插件组；前端侧现状由 `src/test-utils/rustCommands.ts` 第三套解析器读出，见 M31） | 对账 | 消除 | S2（**P1b**：生成物入库，同批删 `rustCommands.ts`） |
| M2 | 插件注册命令 ↔ ACL 权限清单（双向 + 跨特性不重名） | `src-tauri/tests/assembly_contract.rs` a4 / a7 | 插件文件 `generate_handler!` | `src-tauri/gen/schemas/acl-manifests.json`（build.rs 从同一真源派生） | 对账（同源 + 派生器） | 改造 | S6 |
| M3 | 宿主与插件命令不重叠；跨插件命令不重名 | `assembly_contract.rs` a6 | `ipc.rs` 注册块 | 插件注册块 / ACL 键 | 对账 | 消除 | S2（**P1b**）：由 `command_contract.rs` 的四组统一对账承担（core + 每个插件组同一循环，代码内无 `vault` 常量）。**不放进 `build.rs`**：重名不会让 ACL 产出错误（`allow-vault-x` 与 `allow-timekeeper-x` 是两个独立权限），只是运行期路由歧义，失败出口应是测试红而非 `failed to run custom build command` |
| M4 | 配置槽位 `invoke` ↔ 后端命令清单 | `src/settings/__tests__/confSlotContract.test.ts` | 前端 `conf.ts` 的 `invoke` 字面量 | Rust 命令清单 | 对账 | 消除 | S2 + S4 |
| M5 | 槽位 `group` / `namespace` ↔ 特性名与生成 `ConfGroup` | `confSlotContract.test.ts` | 前端槽位声明 | `config/features.json` + 生成 `confTypes` | 对账 | 消除 | S2 |

### 3.2 特性装配面

| 编号 | 一致性内容 | 门禁 | 载体 A | 载体 B | 形态 | 处置 | 方案 |
|---|---|---|---|---|---|---|---|
| M6 | 特性清单四方一致：`features.json` ↔ `Cargo.toml [features]` ↔ `feature_mounts.rs` ↔ `*_plugin.rs` | `assembly_contract.rs` b2 / b2 schema | 手写清单 | 手写挂载表 + 磁盘文件 + Cargo 清单 | 对账（四方） | 消除 | S5 |
| M7 | 特性「足迹」：7 个装配点 + 12 个遍历文件（含 `*_ENABLED`、cargoFeature、前端 registry、`vite-env`、capabilities） | `src/features/__tests__/coreBoundary.test.ts` | 手写足迹白名单 | 扫描源码 | 对账 + 结构 | 改造 | S5 收缩白名单；**前置**：改用 TypeScript AST（`typescript` 已是依赖，`createSourceFile` 后按「字符串字面量节点等于某特性名」判定），替代「剥注释 + 词边界正则」——后者仍是自研文本扫描，R9 列的注释 / 字符串 / 格式化误判只是缩小、没有消失，仍要靠豁免清单兜底（J7） |
| M8 | `FeatureModule` 内部引用完整性（`navParent→sidebar`、`categoryId→categories`、`pageId→pages`、`field.group→confs`、`field.section→sections`、sidebar 无孤儿） | `src/features/__tests__/featureModuleRefs.test.ts` | 模块对象自身 | 模块对象自身集合 | 结构（自洽） | 改造 | S4 |
| M9 | 生成窗口首帧配置需求 ↔ 已注册 conf 槽位 | `src/__tests__/startupBoundary.test.ts` G6 | 生成的需求文件 | 前端运行时槽位注册表 | 对账（跨语言） | 保留 | — |
| M10 | `RESOURCES` 表自洽：`build` 文件↔函数存在、`needs` 指向表内且声明在前、集合成员唯一、`severity` 由集合派生、`needs` 与源码是否读 `ctx.boot()` 一致 | `src-tauri/tests/startup_contract.rs` g1 | `boot/resources.rs` 的 `RESOURCES` 表（`BuildFn` 指针 + `needs` 字符串） | 各 `boot/build/*.rs` 函数体 | 对账 + 结构 | 保留 | 不做（J12：`build` 已是 `BuildFn` 指针，表序即启动顺序是设计事实；改拓扑排序会把编译期可判的不变量降级为启动期 panic） |

### 3.3 配置面

| 编号 | 一致性内容 | 门禁 | 载体 A | 载体 B | 形态 | 处置 | 方案 |
|---|---|---|---|---|---|---|---|
| M11 | conf applier 分组 ↔ 配置组结构体（双向 + 不重复） | `assembly_contract.rs` a8 | `register_conf_applier("…")` 字符串 | `assistant-config` 与特性 crate `conf.rs` 的 `GROUP` | 对账 | 消除 | S3（泛型） |
| M12 | 模块名 ↔ `GROUP` 常量逐字相等 | `assembly_contract.rs` a8 前半 | `*_conf` 模块名 | `GROUP: &str` 字面量 | 对账 | 保留 | 不做（J12：`GROUP` 来自 crate 语义而非模块名——`vault` 定义在 `assistant-vault/src/conf.rs`，`orb` 定义在 `orb_conf.rs`；`macro_rules!` 无法切分 `"orb_conf"` 后缀，proc-macro 成本超过收益。约定本身无独立价值，若日后真要收敛，只允许档 0「删约定」） |
| M13 | `tauri.conf.json` 的 `identifier` ↔ `APP_IDENTIFIER`；`assetProtocol.scope.allow` ↔ `AppDirs::asset_scopes()` | `src-tauri/tests/app_dirs_contract.rs` | 手写 JSON | Rust 常量 / 函数 | 对账 | **保留**（改判） | 不做（J12；见 §5。`build.rs` 不能链接本 crate 的 lib，前移只能靠新增 build-dependency 或重写一份资产作用域计算，两者都增加真源或依赖） |
| M14 | `MANAGED_ROOTS` ↔ `dir_name::ALL`；`key` ↔ `segments.first()` ↔ 各 getter | `src-tauri/src/app_dirs/registry.rs` 内联单测 | 登记表 | 常量数组 + getter 实现 | 对账 | **保留**（改判） | 不做（J12；见 §5。`key` 是 `&'static str`、`segments` 是 `&'static [&'static str]`，二者都在 `const` 表里；由其一算出另一个需要编译期字符串拼接（不稳定）或 `concat!` 宏（J11 排除），运行期派生又会打破 `'static` 键假设。getter 与 `dir_name::ALL` 本就不同构） |
| M15 | `owner` 标签不得冒充路由 token（feature 名 / 可选 crate 类型名） | `registry.rs` 内联单测 V22 | `owner: &str` 字面量 | 手写 feature 名 / 类型名清单 | 结构 | 消除（**带前置条件**，2026-11-29 判定） | S3（枚举）：**前置条件**是 `owner` 收敛为**无 `&'static str` 变体**的封闭枚举（13 条各一枚举值）。只要保留 `External(&'static str)`，V22 的「不得含 `assistant_vault`」「不得是 `Probe` / `Section` / `Vault` 形态」两条断言就无法被类型消除（任意字符串仍可写入），必须留 1 条；仅 `contains("::")` 那条可删。另注：V10 `config_entries_match_owner_conf_paths` 比对的是 `get_conf_path()` 独立 oracle，与 owner 标签无关，不受本改造影响 |
| M16 | vault 命令里的 `.vault_*` 访问 ↔ `VaultConf` 的 `pub` 字段（含字段数下限） | `src-tauri/crates/assistant-vault/tests/conf_keys.rs` | 源码文本 | 结构体字段 | 对账 | 消除 | 删除 |
| M17 | `assistant-config` 无特性 schema / 无按特性分叉 | `src-tauri/crates/assistant-config/tests/structure.rs` | 源码文本 | 特性 id 清单 | 结构 | 改造 | S7 |
| M18 | `assistant-protocol` 零内部依赖 / 依赖白名单 / 不导出 TS | `src-tauri/crates/assistant-protocol/tests/no_internal_deps.rs` | 源码 + `Cargo.toml` | 白名单 | 结构 | 改造 | S7 |

### 3.4 文案面

| 编号 | 一致性内容 | 门禁 | 载体 A | 载体 B | 形态 | 处置 | 方案 |
|---|---|---|---|---|---|---|---|
| M19 | 各 locale 键集完全对称 | `scripts/check-i18n.mjs --only parity`（键集部分） | `src/i18n/locales/zh-CN/` 下 13 个域文件（实测 107,535 字符、约 2083 个叶子键） | `src/i18n/locales/en-US/` 同构域文件 | 对账 | **保留**（改判） | 不做（J12 / J15）：两份 locale 是「译文不同的两份必需载体」，无法合并成一份，只剩编译期化一条通道；而 `SameShape<typeof zhCN>` 在 2083 键规模上虽能实例化（深度 2–3 层，不会「实例化过深」），失配时 `tsc` 会把整份对象类型打印出来，几千行噪声里找不到缺的那一个键，脚本却直接给出 `missing key: <path>`。编译期化的报错可读性随闭集规模递减，越过阈值后脚本是该事实的唯一可用判据 |
| M20 | 存储条目 key ↔ `entries.names.*` 文案路径（两语言都存在） | `src/settings/pages/storage/__tests__/lexicon.test.ts` | 测试内手写 `ENTRY_KEYS`（13 项，与 `MANAGED_ROOTS` 的 `key` 逐字重复） | `lexicon.ts` 的 `ENTRY_NAME_KEYS`（17 项，`Readonly<Record<string, I18nPath>>`）+ 特性运行时登记的 `FEATURE_ENTRY_NAME_KEYS` | 对账（**缺 key ↔ path 一一对应**：三处可各自漂移而不报错，且用例只断言「文案 ≠ key」，不查第二语言） | S1 + S2；**前置**：先建 `Record<StorageEntryId, I18nPath>` 并补 key ↔ path 一一对应与双语存在性，再删 `ENTRY_KEYS` 与用例（顺序颠倒会留下「key 与 path 各自漂移」的真实漏洞；特性动态条目须由登记函数校验而非闭集强约束）。**2026-11-29 裁决确认消除**：`I18nPath` 实为 zh-CN 全键闭集（`src/i18n/index.ts:49`），故 `Record<StorageEntryId, I18nPath>` 已同时表达「键齐备」与「path 在 zh-CN 存在」；「双语存在性」由保留的 `check-i18n.mjs --only parity` 键集对称覆盖（M19），无需另补；现状「不查第二语言」的缺口因此不是删除造成的净损失。`key → path` 单射性与语义对应两侧都未守（既存缺口），若要守由登记校验顺带加一条「值集合大小 == 键集合大小」的纯函数断言，不在本批强制 |
| M21 | 审批四档 `LEVELS` ↔ locale 选项键集（三处选项对象） | `src/chat/tool/__tests__/approvalRulesUi.test.ts` | 手写 `LEVELS` 数组 | locale 选项对象 | 对账 | 消除（键集部分） | S1（**2026-11-29 修正**）：四档文案分属**两个 locale 根**（`chat` 与 `settings` 各一套 `{ label, desc }`），不能合并成一个 `Record`；落为 `Record<ApprovalLevelDto, { chat: { label: I18nPath; desc: I18nPath }; settings: { label: I18nPath; desc: I18nPath } }>`（或两张平行 Record），键集由 `ApprovalLevelDto` 闭集守、path 存在由 `I18nPath` 守。文案**值**断言（M21 残留）不动 |
| M22 | `reasonText` 覆盖六种原因且无 `default` 兜底 | `approvalRulesUi.test.ts` | 手写原因清单 | 源码 `case` 分支 | 结构 | 消除 | S1（**2026-11-29 修正**）：删测试的真实理由不是「第三条载体」——`tsconfig` 已开 `strict`，六分支漏一分支时 `reasonText` 返回值类型不完整即 `TS2366`，该测试属**恒真**（源码扫描只验证 `case` 文本存在，与类型无关）。补 `never` 兜底的价值是**把报错定位到 switch 处**（否则错误出现在调用方返回值使用点），属可读性收益；因此按「删恒真测试 + 加 `never`」执行，不宣称新增门禁 |

### 3.5 结构与分层面

| 编号 | 一致性内容 | 门禁 | 载体 A | 载体 B | 形态 | 处置 | 方案 |
|---|---|---|---|---|---|---|---|
| M23 | 控制路径不依赖观测模块；观测不依赖控制 / 渲染层；组合层唯一接线；投影纯函数 | `src/stores/agent/observation/__tests__/dependencyDirection.test.ts` | 源码 import 语句 | 方向规则 | 结构 | 改造 | S7（**2026-11-29 定档**）：可换 lint 的 5 项——控制路径禁 import 观测、观测禁 import 控制 / React / 渲染、组合层禁 import projections / schedule、页面禁直连传输层、投影禁读 store；**必须保留 2 条**：组合层「**必须** import observation / store」的正向接线（`no-restricted-imports` 只能表达「禁」，表达不了「必须」）、三投影互不引用（同目录互斥需 boundaries 插件且易碎）。另 1 条「编排骨架只声明结构型端口」是类型声明存在性断言、非一致性门禁，直接删 |
| M24 | 编排侧与观测侧隔离（禁止 import / 调用）、CSS 无颜色字面量、卡片内控件数量 | `src/features/__tests__/orchestrationBoundary.test.ts` | 源码文本 | 规则清单 | 结构 | 改造 | S7 + S8（**2026-11-29 定档**）：import / 调用禁令换 `no-restricted-imports`（禁 import 即禁调用，命名空间用法一并拦下）；CSS 颜色字面量换 stylelint；**必须保留 2 条**——`OBSERVATION_CONTENT` 不含 `"detail"` / `"frame"`（语义：投影不得预知新卡片形状）、渲染带仅在状态守卫后出现（JSX 结构），lint 与 stylelint 均不可表达 |
| M25 | 聊天面板与设置页面板语义同口径（JSX 分支无 `Checkbox`、CSS 声明值） | `src/chat/tool/__tests__/panelStructure.test.ts` | JSX 文本切片 | 规则 | 结构 | 改造 | S8 |
| M26 | `ipc.rs` 无 `#[cfg]`（a1）；特性 `#[cfg]` 只许出现在边界文件（a2）；`lib.rs` 行数上限且不内联注册表（a3）；挂载表无 `cfg`（b1） | `assembly_contract.rs` a1 / a2 / a3 / b1 | 源码文本 | 规则 | 结构 | 改造（a1 / a2 / a3 保留，b1 随生成物消除） | S5；b1 在 `feature_mounts.rs` 变成生成物后由「生成器不产出 `cfg`」保证，只留 1 条生成器自检。同文件其余结构型断言（b4 / b6 / b7 / b9 / b12）见 M32，关闭态同签名（b5）见 M30 |

### 3.6 协议运行时

| 编号 | 一致性内容 | 门禁 | 载体 A | 载体 B | 形态 | 处置 | 方案 |
|---|---|---|---|---|---|---|---|
| M27 | 前端对**本地构造**的 DTO 字面量断言 camelCase 键存在 / 缺失，及 `JSON.parse(JSON.stringify())` 往返保字段 | `src/chat/core/__tests__/protocolContract.test.ts` | 字面量对象 | 同一对象的键 | 恒真 | 消除 | 删除 |
| M28 | Rust 侧真实 serde：camelCase、`Option` 键恒在、`deny_unknown_fields` 往返、落盘配置 struct ↔ DTO 键集合 | `src-tauri/tests/protocol_contract.rs` + `src-tauri/tests/protocol_dto_roundtrip.rs`（后者含 `config_dtos_cover_every_config_field` 的 struct ↔ DTO 键集合对账） | 序列化输出 | 契约 | 事实（运行期） | 保留 | — |
| M29 | 设置快照装配结果的两份独立投影 | `src/settings/__tests__/settingsSnapshot.golden.test.ts` | 装配结果 | golden | 事实（golden） | 保留 | — |

### 3.7 复核补充（2026-11-27 代码核对新增）

§3.1–§3.6 的 29 条之外，核对代码时发现四条未被矩阵覆盖的一致性门禁。编号顺延，处置按同一判据（J1 / J13）判定。

| 编号 | 一致性内容 | 门禁 | 载体 A | 载体 B | 形态 | 处置 | 方案 |
|---|---|---|---|---|---|---|---|
| M30 | 关闭态 `mod mounted` 与启用态同签名（`init` / `on_setup` / `on_exit`） | `assembly_contract.rs` b5（`fn_signature()` 把两侧签名文本归一化后逐字比对） | 启用态函数签名文本 | 关闭态函数签名文本 | 结构（文本比对，参数顺序 / 换行 / `where` 一变即误报） | **消除** | S9：`feature_mounts.rs` 的 `MOUNTS` 已用显式 fn 指针类型（`PluginFactory` / `SetupHook` / `ExitHook`），关闭态签名不匹配**赋值即编译错误**；CI 已有 `cargo check --no-default-features [--features <id>]` 全 lane（I78 三件套），替代门禁已存在，只缺一次反向验证 |
| M31 | `generate_handler!` 真源的解析规则（§2.5） | `src-tauri/build.rs`、`assembly_contract.rs` a4 / a5 / a7、`src/test-utils/rustCommands.ts`、`assistant-vault/tests/command_registry.rs` | 真源文本（**1 份**）+ 插件组已有的派生产物 `acl-manifests.json` | 手写解析规则（**4 套**，规则各不相同） | 对账（派生规则重复） | 改造（收敛为 1 份实现） | S2（**P1b**）：`assembly_contract.rs`（a6 的 `ipc.rs` 侧）与 `command_contract.rs` 共用 `src-tauri/tests/support/command_source.rs`（注释剥离 + 深度配对 + 条目校验 + `#[command]` 声明扫描），`build.rs` 保持零改动、其 `body.find(']')` 只服务 ACL 输入（§1.2）；插件组改为读 `acl-manifests.json`（不再解析 `*_plugin.rs`，§2.5）；`command_registry.rs` 的 `#[command]` 扫描并入共享实现并把覆盖范围从 vault 扩到 core + 每个插件组；收敛后按独立规则数留向量（J13） |
| M32 | 装配契约其余结构型断言：b4（cfg 预算与互斥块）、b6（`cmd/mod.rs` cfg 恒 1 条）、b7（`MOUNTS` 恰好出现 2 次）、b9（每插件单 handler 块）、b12（插件命令前缀） | `assembly_contract.rs` | 源码文本 | 规则常量 | 结构 | 改造（**逐条定档，2026-11-29 判定**） | **消除**：b7（`feature_mounts.rs` 生成后「出现 2 次」是生成内容的形状，数量魔法数随生成物消失，R10）。**改造**：b1 / b8 / b10（装配面生成后留 1 条生成器自检）。**保留**：b4 / b6 / b9 / b12——四者的载体都是**手写源文件**，生成器不覆盖：b4 的「一对互斥块」与 cfg 预算读 `crates/*_plugin.rs` 与全 `src_root`，b6 读 `cmd/mod.rs`（P3-4 泛型化后仍是手写文件），b9 读各插件文件的 `generate_handler!` 块数，b12 读插件注册命令的前缀——删掉 b12 会让 `vault_plugin.rs` 注册别的插件的命令并通过、ACL 随即错误授权（权限面泄漏），属安全边界而非冗余 |
| M33 | 审批工具 id ↔ 前端 `TOOL_PROFILES` 键集（含 `agentTools.size === 14`） | `src/chat/tool/__tests__/approvalPresentation.test.ts` 的 `rustToolIds()` | `assistant-tools` 15 个文件里的 `const TOOL_ID: &str = "…";`（单行正则） | 前端 `TOOL_PROFILES` | 对账 | 消除 | S3 档 2（**P4**）：把 15 个 `const TOOL_ID` 收敛为 `ToolId` 枚举，各工具取 `ToolId::X.as_str()`，再按既有 `assistant-vault --lib export_bindings` 同款模式用 `ts-rs` 导出前端类型——真源从 15 处变 1 处，`rustToolIds()` 的正则解析器随之消失（不为它造第 4 套手写解析器，R12）。残留 `TOOLBOX_ONLY_IDS` 的差集语义保留 1 条，魔法数 14 删除（R10） |

### 3.8 二次复核补充（2026-11-28 代码核对新增）

§3.1–§3.7 的 33 条之外，本次复核又发现五条：四条在 `assembly_contract.rs`（此前只按 a/b 编号笼统归入 M26 / M32），一条在 vault 测试 crate。处置按同一判据判定。

| 编号 | 一致性内容 | 门禁 | 载体 A | 载体 B | 形态 | 处置 | 方案 |
|---|---|---|---|---|---|---|---|
| M34 | 调用方源码不得出现特性名字面量 | `assembly_contract.rs` b3 | 固定 8 个调用方文件清单 + 特性 id 集合 | `config/features.json` | 结构 | **保留** | 不做（J12：`FeatureId` 类型化后字符串字面量仍可合法赋值给该类型，类型层拦不住「用字面量写死某个特性名」；测试是唯一判据。`CALLER_FILES` 是手写固定清单，新增调用方须手工加入，否则漏判——这条残留不做自动发现，`eslint-plugin-boundaries` 无法表达「文件集合 × 字符串白名单」的交叉规则） |
| M35 | 每特性 capability 文件存在、权限含自身插件默认段、`default` 不含特性权限 | `assembly_contract.rs` b8 | `capabilities/default.json` 的权限项 | `capabilities/<id>.json` + `features.json` | 对账 | 消除 | S5：capability 段随插件文件派生，生成即正确（P4） |
| M36 | 特性权限最小面：权限前缀 ∈ 自身插件、窗口 ⊆ `default` 窗口 | `assembly_contract.rs` b10 | 各特性 capability 的权限项与窗口 | `tauri.conf.json` 窗口标签 + 插件前缀 | 对账 + 结构 | 改造 | S5：生成器按最小面产出后，只留 1 条生成器自检（P4） |
| M37 | 每个 package 至多一份 `tauri.conf.json`；无 conf 的 package 不得出现 `context!` 宏 | `assembly_contract.rs` b11 | 磁盘布局 | 规则 | 结构 | **保留** | 不做（J12：断言的是仓库布局事实，没有第二份可合并的载体；`tauri_build` 也不校验这一条） |
| M38 | `// precondition:` 注释声明 ↔ 函数体 gate 调用 | `src-tauri/crates/assistant-vault/tests/command_gate.rs` | 注释里的声明 | 函数体里的 gate 调用 | 对账（注释是第二份载体） | **保留** | 不做（J12：注释是给人工审查看的声明，无法由类型或生成物替代；该文件的条目数下限属 R10，随下次改动收敛为「解析结果非空」） |

---

## 4 方案

### S1 闭集类型化（前端）

**机制**：把「手写数组 + 文案对象」改成「生成联合类型 + `Record<Union, …>`」，让缺键 / 多键 / 漏分支变成 `tsc` 报错。

| 落点 | 现状 | 改法 | 删除的门禁 |
|---|---|---|---|
| 审批四档 | `src/chat/core/toolConfig.ts` 的 `APPROVAL_LEVELS: ApprovalLevelDto[]` + `ToolConfigPanel.tsx` 的 `APPROVAL_LEVELS.map(...)`，两侧手写 | 声明 `const APPROVAL_OPTIONS: Record<ApprovalLevelDto, { label: I18nPath; desc: I18nPath }>`，UI 顺序由 `Object.entries` 派生 | M21 |
| 审批原因 | `ApprovalCard.tsx` 的 `reasonText` 是 `switch` + 六分支，测试扫源码 `case` | `default` 分支写 `const _exhaustive: never = reason;`，漏分支即编译失败 | M22 |
| 存储条目名 | `lexicon.ts` 的 `ENTRY_NAME_KEYS: Readonly<Record<string, I18nPath>>`（17 项，键类型 `string`）+ 特性运行时登记的 `FEATURE_ENTRY_NAME_KEYS` | 静态条目改 `Record<StorageEntryId, I18nPath>`（`StorageEntryId` 由契约生成，S2）；动态条目保持登记函数，但登记时校验键非空且不与静态表冲突 | M20（**前置**：先建映射并补 key ↔ path 一一对应与双语存在性，再删测试里的 `ENTRY_KEYS` 与用例） |
| locale 键集 | `check-i18n.mjs --only parity` 比对 `zh-CN/` 与 `en-US/` 的 13 个域文件（实测 107,535 字符、约 2083 个叶子键） | **不做**（J12 / J15）：技术上可写成 `SameShape<typeof zhCN>`（深度 2–3 层，能实例化），但失配时 `tsc` 会打印整份对象类型，几千行噪声里找不到缺的那一个键；脚本给的是 `missing key: <path>`。编译期化的收益就是报错可读，规模越过阈值后反而更差 | 不删（M19 改判**保留**） |

**前置**：`ApprovalLevelDto` / `StorageEntryId` 已是生成类型（前者已生成；后者需 S2 新增生成目标）。

**残留**：`check-i18n.mjs --only parity` 整条保留（键集、占位符对称、空文案）；M19 改判保留（J15）。审批文案的**值**（`dangerous_only` 叫「谨慎 / Cautious」、不得出现「默认」、`workspace_write` 说明含 `.env`）与 `user_rule` 路径独立性属于规格事实，不在消除范围（§5）。

**成本**：低。**风险**：`Record<Union, …>` 若写成 `Record<string, unknown>` 会退化掉键检查，必须保持键为生成联合类型（项目规则禁止 `Record<string, unknown>` 中转）。

### S2 契约侧生成类型消费（命令 / 特性 / 条目 id）

**机制**：以 Rust 注册表为真源，生成前端可 import 的联合类型与类型化封装；调用点写错命令名变成 `tsc` 报错，而不是测试红。**生成职责放测试侧**（`src-tauri/tests/command_contract.rs`，由 `cargo test -p assistant-app --test command_contract` 驱动），与既有 4 个 `contract:gen` 目标同构；`build.rs` 保持 112 行不变，只做 tauri-build ACL 输入（§1.2）。

| 生成物 | 真源 | 消费方 | 替代 |
|---|---|---|---|
| `src/types/commands.contract.ts`：`CoreCommandName` / `PluginCommandOf<F>` | core：`ipc.rs` 的 `generate_handler!`（**唯一**一条解析器）；插件组：`src-tauri/gen/schemas/acl-manifests.json` 的 `allow-*` 键（`build.rs` → `tauri-build` 派生，**不再解析** `*_plugin.rs`，§2.5） | 类型化 `tauriInvoke` / `pluginCommand<F>` | M1、M4 |
| `FeatureId`（`"vault" \| "timekeeper" \| …`） | `config/features.json` | `ConfSlot.namespace`、`pluginCommand`、`FeatureModule.ipc.namespace` | M5 |
| `StorageEntryId` | Rust 存储条目登记表：core 侧 = `MANAGED_ROOTS` 的 `key` 字段（`attachments` / `tool-scratch` …，即 `StorageEntryDto.key` 的取值面；**不是** `CoreEntry::id()` 的 `E1`–`E19`）；特性条目（`security/*`）是开放集，由特性模块运行时 `registerEntryNames` 自注册，不进生成物 | `lexicon.ts` 静态映射键 | M20 |
| `ToolId`（`"read" \| "delete" \| …`） | `assistant-tools` 的 `ToolId` 枚举（S3 档 2 先行收敛 15 处 `const TOOL_ID`），经 `ts-rs` 导出（与 `assistant-vault --lib export_bindings` 同款模式） | 前端 `TOOL_PROFILES` 键 | M33 |

**前置**（P1b 可直接落地，须同时满足下列三条）：

1. **插件组消费既有派生产物**：`assembly_contract.rs` 已实现 `acl_command_names()`、`permission_to_command()`（`allow-vault-get-conf` → `vault_get_conf`）、`acl_plugin_name()`（`serial_debug` → `serial-debug`），a4 / a7 已在消费 `acl-manifests.json`。生成器沿用这三条，插件组零解析；app 级命令不进 ACL（ACL 里的 `core` 键是 tauri 内置 core 插件，不是本项目命令），因此 core 组必须单独解析 `ipc.rs`——这是全仓唯一保留的命令源码解析器。为插件组再补一套 `*_plugin.rs` 解析器属 R12。
2. **解析规则收敛为 1 份**：`assembly_contract.rs` 的括号深度配对规则抽到 `src-tauri/tests/support/command_source.rs`，供 `assembly_contract.rs`（a6 的 `ipc.rs` 侧）与 `command_contract.rs` 共用；`build.rs` 的 `body.find(']')` 只服务 ACL 输入，两处解析域不重叠（`build.rs` 只扫 `feature_plugins/*_plugin.rs`，测试侧只扫 `ipc.rs`），不构成 J13 的规则重复。插件侧源码解析删除后各用例的归位：a4 的「已注册 ↔ 已授权」两侧同源（都来自 ACL 产物）→ 整条删除（恒真，S6），其中唯一有真实失效面的**跨特性重名**移入 `command_contract.rs`（它按特性分组，天然可做跨组重复检测，A8）；a5 改为「ACL 产物非空」；a7 收缩为命名往返向量 + `build.rs` 派生标记自检；a6 保留（core `ipc.rs` ↔ 插件 ACL 不重名，这是宿主 / 插件两侧唯一真实的重名失效点）。
3. **新鲜度接线（每个生成物 5 处，R11）**：① `package.json` 的 `contract:gen` 新增目标 `cargo test -p assistant-app --test command_contract`——既有目标全是别的 crate 的 `cargo test -p <crate>`，都不会产出该文件；② `contract:verify` 的 `git diff --exit-code` 路径；③ `scripts/contract-check.mjs` 的 `TARGETS`；④ `.prettierignore`；⑤ `eslint.config.ts` 的 `ignores`。落盘位置 `src/types/commands.contract.ts` 在 `src-tauri/src` 之外，不会触发 `rerun-if-changed` 自循环；必须导出**分组**（core + 每特性），因为三个消费方读的是 `commandGroups()` 而非扁平清单。`scripts/check.mjs` 的 `CONTRACT_INPUTS` 已含 `src-tauri/`，任何真源改动已触发契约阶段，**无需登记**。

满足上述三条后，`rustCommands.ts`（见 M31）随之删除，不必等整条装配面生成链（P4）。

**残留**：`pluginCommand(namespace, command)` 的运行时拼接仍需 namespace 是 `FeatureId`；生成器自身正确性靠 1 条向量测试（把真源命令名与生成物抽样比对）。

**成本**：中（1 个生成目标 + 共享解析模块 + 调用点类型化改造）。**风险**：类型化 `invoke` 会牵出大量调用点签名改动，需与 P4 一并做，避免中间态既有类型化又有裸字符串。

**2026-11-29 裁决（`StorageEntryId` 判消除）**：2026-11-28 曾按本节机制试做并撤回（测试侧读类型级常量 `MANAGED_ROOTS` 派生 13 项闭集、落 `src/types/storage.contract.ts`、凑满 5 处登记，`cargo test --test storage_entry_bindings` 通过），撤回原因是「前端是否应因后端新增 core 条目而编译失败」未裁决。现裁决**消除**，理由见 §1.4：`I18nPath = DeepKeys<typeof zhCN>` 是 zh-CN 全键闭集，`Record<StorageEntryId, I18nPath>` 已同时表达「13 条 core 键齐备」与「每个 path 在 zh-CN 存在」，双语存在性由保留的 `check-i18n.mjs --only parity` 覆盖，现状用例的判据被完全包含（J4）。落地顺序按 §3.4 的**前置**执行：先建映射与登记校验，再删 `ENTRY_KEYS`。撤回前已逐项排除的替代路径仍成立：① 走 `protocol_bindings` 不可行（条目集合开放、wire 上 `key` 必须保持 `String`、`assistant-protocol` 零内部依赖见 `M18`）；② 在 `assistant-protocol` 另立 core key 枚举等于把 `MANAGED_ROOTS` 抄成第二份清单（`J5`）；③ 前端手写联合类型与 `M20` 现状等价。撤回时的四处登记回退（`package.json` 的 `contract:gen` / `contract:gen:storage` / `contract:verify`、`scripts/contract-check.mjs` 的 `TARGETS`、`.prettierignore`、`eslint.config.ts`）按原口径重新加回，不恢复旧文件。细节与实测记在任务清单 `P2` 的回写块。

### S3 泛型与枚举化（Rust 侧类型层收敛）

**机制**：把「字符串登记 + 测试对账」改成「泛型关联常量 / 枚举派生 / 字段派生」，让不可能状态在编译期消失。**不用宏**（J11）：这些落点的实例各带独立语义与设计注释，属数据表而非同构样板。

| 落点 | 档 | 改法 | 替代 | 保留 / 不做 |
|---|---|---|---|---|
| conf applier 分组（M11） | 2（泛型） | `register_conf_applier::<T>()`，`group` 取 `T::GROUP`，不再手写分组字面量 | a8 的「分组字面量 ↔ `GROUP`」对账 | 「结构体存在但没注册」仍需一条门禁（`conf_side_effects()` 返回值 ↔ `ConfGroup` 清单）；宏列表 / 分布式注册按 J11 排除 |
| 模块名 ↔ `GROUP`（M12） | — | **不做**（J12） | — | 约定本身无独立价值（`vault` 在 `conf.rs`、`orb` 在 `orb_conf.rs`），逐字相等断言保留；若日后真要收敛，只允许档 0「删约定」 |
| 受管目录（M14） | — | **不做**（J12） | — | `key`（`&'static str`）与 `segments`（`&'static [&'static str]`）都在 `const` 表里，互为派生需要编译期字符串拼接（不稳定）或 `concat!` 宏（J11 排除）；`dir_name::ALL`、getter 一致性、`stats_mode` 档位全部保留 |
| `owner` 标签（M15） | 2（枚举） | `Owner` 枚举（`Core` / `Feature(FeatureId)` / `External(&'static str)`），展示标签由枚举派生；路由 token 用 `FeatureId` 新类型 | V22 整条 | 无（跨类型比较无法构造） |
| `RESOURCES` 表（M10） | — | **不做**（J12） | — | 表序即启动顺序、`needs` 声明在前、函数体读 `ctx.boot()` 全部保留；不引入运行期拓扑排序 |

**成本**：低（泛型一处改动 + 一个枚举）。**风险**：① 泛型化后 a8 只剩「漏注册」一项，必须保留等价门禁，不能直接删；② `Owner` 的 `External` 若写成 `String` 会退化为运行期比较，必须 `&'static str`。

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
| `[features]` 声明集与清单一致（M6 的 Cargo 一侧） | `features.json` | **留在测试侧**：`assembly_contract.rs` b2 的 `cargo_feature_ids()` 已用逐行扫描 `[features]` 段（零依赖）覆盖，随装配面生成物一起只保留这 1 条；`build.rs` 若要再断言，**只允许读 `CARGO_FEATURE_*` 环境变量**（build script 内唯一免费且权威的「已启用集」视图），不得为解析 TOML 新增 build-dependency |
| `capabilities/*.json` 的插件权限段 | 插件文件派生 | M7 的 capabilities 点 |

**替代**：M3、M6，以及 M7 的大部分足迹断言。M7 收缩为一条「新增特性必须进生成链」门禁（生成器对每个 id 产出条目，缺一即 panic）。

**前置**：`contract:gen` 增加「装配面」目标；生成物入库并纳入 `contract:verify`。

**成本**：高（生成器 + 首次全量替换）。**风险**：① 生成物与手写文件并存期会出现双真源，必须一次性切换并删手写文件；② `build.rs` 里 `CARGO_FEATURE_*` 只反映**当前编译单元**的启用集，与 `features.json` 的**声明集**不是同一件事——声明集必须由测试侧逐行扫描 `[features]` 段（b2 现状），两者不可互相替代；③ 关闭态门禁口径不得变（J9）。

### S6 编译期前移

**机制**：只把「编译器本身能判、当前却靠测试才判」的漂移前移到编译期；**内容对账类一律不进 `build.rs`**（§1.2：`failed to run custom build command` 无法区分「构建坏了」与「契约不一致」）。

| 落点 | 改法 | 替代 |
|---|---|---|
| 插件命令 → ACL 派生（M2） | **删「每命令都有授权」**：ACL 是 `build.rs` 自身产物，「断言产物含产物」属自我印证、恒真（J2）。真正会失效的是两条：① 命名往返（`allow-vault-get-conf` ↔ `vault_get_conf`，`serial_debug` ↔ `serial-debug`），② 跨特性命令重名（运行期路由歧义）。二者随 S2 的生成器在**测试侧**各留 1 条，不进 `build.rs` | a4 的自我印证部分删除；命名往返与跨特性重名各留 1 条（与 S2 同批） |
| 关闭态 `mod mounted` 同签名（M30） | 见 S9：`MOUNTS` 的 fn 指针类型使签名不符**赋值即编译错误** | b5 整条删除 |
| ~~`tauri.conf.json` 的 `identifier` / `assetProtocol.scope.allow`（M13）~~ | **不做**（J12）：`build.rs` 是 build script，**不能链接本 crate 的 lib**——`APP_IDENTIFIER` 在 `assistant-config`、`AppDirs::asset_scopes()` 在 `src-tauri/src/app_dirs`，两者都要新增 build-dependency 才能引用；若改为在 `build.rs` 里重算资产作用域，等于造第二份载体（违反 J6 / J13） | 保留 `app_dirs_contract.rs` 原样（§5） |

**成本**：零（无新增断言，只删恒真项）。**风险**：`build.rs` 的失败信息只出现在编译输出，CI 日志需保留；`build.rs` 只做机械的 ACL 输入与链接配置，不得把「配置语义」判断塞进去（§1.2）。

### S7 静态分析工具替代自研扫描

**机制**：把「读源码 + 正则」换成 AST 级规则，进入既有 lint 流程。

| 门禁 | 工具 | 保留部分 |
|---|---|---|
| 依赖方向（M23） | `eslint-plugin-boundaries` 或 `dependency-cruiser` | 5 项换规则（控制路径禁 import 观测、观测禁 import 控制 / React / 渲染、组合层禁 import projections / schedule、页面禁直连传输层、投影禁读 store）；保留 2 条——组合层「**必须** import observation / store」的正向接线（lint 只能表达「禁」）、三投影互不引用（同目录互斥） |
| 禁 import / 禁调用（M24） | ESLint `no-restricted-imports` / `no-restricted-syntax` | CSS 颜色字面量交 `stylelint`；保留 2 条——`OBSERVATION_CONTENT` 不含 `"detail"` / `"frame"`（语义）、渲染带仅在状态守卫后出现（JSX 结构） |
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
| M13 | `tauri.conf.json` 的 `identifier` / `assetProtocol.scope.allow` ↔ Rust 常量与函数 | `build.rs` 是 build script，不能链接本 crate 的 lib：`APP_IDENTIFIER` 在 `assistant-config`、`asset_scopes()` 在 `src-tauri/src/app_dirs`，前移要么新增 build-dependency（新依赖），要么在 `build.rs` 里重算一份资产作用域（第二份载体，违反 J13）。`tauri.conf.json` 与 Rust 之间也没有共同真源可合并（J12） |
| M14 | `MANAGED_ROOTS` ↔ `dir_name::ALL`；`key` ↔ `segments.first()` ↔ 各 getter（整条保留） | `key` 是 `&'static str`、`segments` 是 `&'static [&'static str]`，二者都在 `const` 表里；互为派生需要编译期字符串拼接（不稳定）或 `concat!` 宏（J11 排除），运行期派生会打破 `'static` 键假设。`dir_name::ALL` 守的是「新增常量忘了登记」这一真实缺陷；getter 不同构（`indexes()` 是 `TOOL_INDEX` 的非同名映射、`webview_data_directory()` 直接取 `local()`），无法由表派生；`stats_mode` 是设计决策事实 |
| M19 | locale 键集对称、占位符对称、空文案（整条保留） | 两份 locale 是「译文不同的两份必需载体」，无法合并成一份。唯一的替代是编译期化，但 2083 个叶子键失配时 `tsc` 打印整份对象类型，定位能力反而低于脚本的 `missing key: <path>`（J15）；占位符是字符串内部结构，类型系统不可比较 |
| M2 残留 | 命名往返（`allow-<plugin>-<command>` ↔ `<plugin>_<command>`、`serial_debug` ↔ `serial-debug`）与跨特性命令重名 | 「每命令都有授权」恒真（ACL 是 `build.rs` 自身产物，自我印证，S6）；命名往返与跨特性重名是真实失效点，各留 1 条在测试侧 |
| M21 残留 | 审批文案值（`dangerous_only` = 谨慎 / Cautious、不得含「默认」、`workspace_write` 含 `.env`）与 `user_rule` 路径独立 | 期望值来自 I70 的命名决策，属规格事实 |
| M26 残留 | `ipc.rs` 无 `#[cfg]`（a1）、特性 `cfg` 只在边界（a2）、`lib.rs` 行数上限（a3） | 前两条是源码形状断言，没有第二载体；行数是规模事实，只能扫描 |
| M28 | Rust serde 行为 | 运行期序列化，只有真实序列化能验证 |
| M29 | 设置快照 golden | 装配结果的独立投影（C14 明确保留） |
| M31 残留 | 派生规则向量：**按独立规则数各 1 条**——`generate_handler!` 解析规则、`#[command]` 声明扫描规则 | 收敛为 1 份实现后，每份规则仍需一条「真源抽样 ↔ 产物」向量，否则规则漂移会静默产出空集（§2.4、J13）。两条规则对应两份真源，不能压成 1 条后只守其中一条 |
| M34 | 调用方不得写特性名字面量（b3） | `FeatureId` 类型化后字面量仍可合法赋值，类型层拦不住「用字面量写死特性名」；`CALLER_FILES` 是手写固定清单（8 个），新增调用方需手工加入——属已知残留，不做自动发现 |
| M37 | 每 package 至多一份 `tauri.conf.json`（b11） | 断言的是仓库布局事实，无第二载体可合并；`tauri_build` 不校验这一条 |
| M38 | `// precondition:` 注释 ↔ 函数体 gate 调用 | 注释是给人工审查看的声明，无法由类型或生成物替代；该文件的条目数下限属 R10 |
| M32 残留 | b4（cfg 预算与「一对互斥块」）、b6（`cmd/mod.rs` 无 `#[cfg]`）、b9（每插件单 handler 块）、b12（插件命令前缀） | 四条都读**手写**源文件（`crates/*_plugin.rs`、`cmd/mod.rs`），生成器不产出这些文件，生成物自检不覆盖；b4 的「互斥」是设计事实，b9 / b12 是权限面边界（ACL 授权随之正确），删掉即失去判据 |
| M23 / M24 残留 | M23：组合层「**必须** import observation / store 且不得 import projections / schedule」的正向接线断言、三投影互不引用；M24：`OBSERVATION_CONTENT` 不含 `"detail"` / `frame`、渲染带仅在状态守卫后出现 | `no-restricted-imports` 只能表达「禁」，不能表达「必须」；`"detail"` / `frame` 是语义（投影不得预知新卡片形状），JSX 守卫是结构，lint 与 stylelint 均不可表达 |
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
| R9 | 白名单自我膨胀 | 不剥注释的子串扫描会让「每加一句含特性名的注释」都变成一次误报，于是只能不断加豁免；白名单越滚越大，实际覆盖面持续收缩 | M7 先剥注释 + 词边界匹配（`\bvault\b` 而非 `includes("vault")`），再考虑 AST 工具（J7）；豁免只允许「文件级、带理由、有归属特性」 |
| R10 | 数量魔法数当内容判据 | `agentTools.size === 14`、`declared.len() >= 12`、`command_registry.rs` 的 `>= 65`、`"MOUNTS"` 恰好出现 2 次这类数字既守不住内容，又随数据必然漂移（加一条即误报，删一条即漏判） | 数字只允许作为「解析器未失效」的自检，且只能用 0 / 1 级阈值（结果非空、恰好 1 个注册块）；任何具体条目数（14 / 12 / 65 / 2）都属魔法数，随对应文件下次改动收敛，内容交给生成物或结构断言（R7） |
| R11 | 生成物落盘位置与重跑触发错配 | 生成物写在被 `rerun-if-changed` 监视的目录里会自触发死循环；反之，若生成目标只构建别的 crate，`build.rs` 根本不跑，`contract:verify` 的 `git diff` 永远通过——两种错配都会让「生成物新鲜度」失去意义 | 生成物落在监视目录之外（如 `src/`）；`contract:gen` 必须含一个会产出该文件的测试目标（如 `cargo test -p assistant-app --test command_contract`）；每个生成物登记 5 处：`contract:gen` 目标、`contract:verify` 的 diff 路径、`contract-check.mjs` 的 `TARGETS`、`.prettierignore`、`eslint.config.ts` 的 `ignores`（`check.mjs` 的 `CONTRACT_INPUTS` 已含 `src-tauri/`，无需重复登记，S2 前置 3） |
| R12 | 已有派生产物却再写一套解析器 | 插件命令已由 `build.rs` → `tauri-build` 产出为 `src-tauri/gen/schemas/acl-manifests.json`，`assembly_contract.rs` 也已有 `acl_command_names()` / `permission_to_command()` / `acl_plugin_name()` 三条消费逻辑；工具 id 已有 `scripts/check-tool-registry.mjs` 覆盖全部 15 个 `const TOOL_ID`。若为同一目的再写一套 `*_plugin.rs` 解析器、或给工具 id 造第 4 套正则扫描，就把「1 份真源」退回「2 份派生规则」（J13），收益归零 | 先查有无现成派生产物与消费方（`acl-manifests.json`、`commands.contract.ts`、`check-tool-registry.mjs`）；有则复用，只有确实不存在时才新建，且新建后必须只有 1 份 |

---

## 7 实施切片

| 切片 | 内容 | 可删门禁 | 新增替代门禁 | 验收 |
|---|---|---|---|---|
| P0 | `build.rs` 职责内精简（§1.2）：删除与读取面不匹配的 `rerun-if-changed=src`、删除循环内重复的逐文件声明、合并 `Box::leak`；不改 ACL 产物、不新增解析面或断言 | 无（删的是冗余声明与转换层，不是门禁） | 无（`cargo:rerun-if-changed` 行为由构建产物时间戳反向验证） | A1、A5 |
| P1 | 删除恒真冗余：前端 `protocolContract.test.ts`、`assistant-vault/tests/conf_keys.rs` | M27、M16 | 无（编译期已覆盖）；`protocol_contract.rs` / `protocol_dto_roundtrip.rs` 保持不动 | A1、A5 |
| P1b | 命令真源单源化（J13 / §2.5）：新增测试侧生成目标 `src-tauri/tests/command_contract.rs`（`cargo test -p assistant-app --test command_contract`）——插件组读 `acl-manifests.json`（零解析），core 组解析 `ipc.rs`（全仓唯一 1 条，与 `assembly_contract.rs` 共用 `tests/support/command_source.rs` 的深度配对规则），落 `src/types/commands.contract.ts`（含分组导出）；删 `assembly_contract.rs` 的插件侧解析（a4 整条删除并移出跨特性重名、a5 改为「ACL 产物非空」、a7 收缩为命名往返 + 派生标记、a6 保留）、删 `src/test-utils/rustCommands.ts`、`command_registry.rs` 的 `#[command]` 扫描并入共享实现并扩到 core + 每个插件组；跨特性重名在 `command_contract.rs`、命名往返在 `a7` 各留 1 条；新鲜度登记 5 处。**`build.rs` 零改动**（§1.2） | M1 的解析器重复部分、M31、M3、a5 | ACL 产物非空、`contract:verify` 新鲜度、2 条派生规则向量（`generate_handler!` 解析、`#[command]` 声明）、跨特性重名 | A1、A8、A11 |
| P2 | 闭集类型化：审批四档 / 原因、存储条目名 | M20、M21、M22 | `tsc` 键检查 + `never` 兜底；`check-i18n.mjs --only parity` 整条保留（M19 改判保留，J15）；M20 已裁决消除（§1.4），`key ↔ path` 一一对应由 `Record<StorageEntryId, I18nPath>` 覆盖、双语存在性由 parity 覆盖 | A2、A5 |
| P3 | 构造期与编译期前移（**无宏、无新增依赖**）：`defineFeatureModule()`、conf applier 泛型化、`Owner` 枚举、关闭态同签名交编译期 | M2 的恒真部分（S6）、M8、M11、M15、M30 | builder 单测（3 条）、泛型化后「漏注册」对账、关闭态编译 lane 全绿；命名往返 / 跨特性重名已在 P1b 保留，不重复建门禁 | A3、A5、A9 |
| P4 | 装配面单源生成 + 命令 / 特性 / 条目 / 工具 id 类型化（M33 走 `ToolId` 枚举 + `ts-rs` 导出，不为工具 id 造第 4 套解析器，R12） | M1、M3、M4、M5、M6、M7 大部分、M26 的 b1、M32 的 b1 / b7 / b8 / b10、M33、M35、M36 | 生成器非空断言、`contract:verify`、命令名抽样向量；b4 / b6 / b9 / b12 保留（读手写源文件，见 §5） | A4、A5、A6 |
| P5 | 结构型门禁换 AST 工具与逻辑下沉（S7 / S8；新增 lint 依赖，非 build-dependency） | M17、M18、M23、M24、M25 的大部分 | ESLint / `stylelint` / `cargo-deny` 规则；M23 留 2 条（正向接线、三投影互斥）、M24 留 2 条（`"detail"` / `frame` 语义、JSX 守卫）、M17 / M18 各留 1 条 | A5、A6 |

依赖关系：P1b 只新增 1 个测试侧生成目标，复用既有 `contract:gen` 链（J6），`build.rs` 零改动；必须先于 P4 落地——否则 P4 会再写一套解析器，M31 的收益作废。M33 **不**与 M1 共用生成链：它走「`ToolId` 枚举 + `ts-rs` 导出」，枚举化在 P3 档 2、导出随 P4 收口。P4 依赖 P2 的 `Record` 化（条目名映射要接 `StorageEntryId`）；P3 与 P4 可并行，但 P4 的 `FeatureId` 落地后才能删 M5。P1 与其余切片无依赖，可先行落地；与下游清单的处置冲突已由 §1.4 裁决，P1 / P2 不设等待窗口。P5 只改 lint 配置与测试，与 P1–P4 无依赖，但必须同批删旧测试，避免双门禁长期共存（S7 风险）。

**不做项**（J12，已判保留，不进任何切片）：M9、M10 整条（`RESOURCES` 表）、M12（模块名 ↔ `GROUP`）、M13（`tauri.conf.json` ↔ Rust 常量）、M14 整条（受管目录登记表）、**M19 整条（locale 键集，J15）**、M28、M29、M31 残留的派生规则向量、M32 残留（b4 / b6 / b9 / b12，读手写源文件）、M34（特性名字面量扫描）、M37（每 package 单 `tauri.conf.json`）、M38（`precondition` 注释对账）。这些条目一旦尝试「清零」，唯一能走的就是宏、新增 build-dependency 或运行期兜底，按 J11 / J12 一律驳回。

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
| X10 | 把 M13 / M14 前移到 `build.rs` 或用宏拼出派生值 | `build.rs` 不能链接本 crate 的 lib（要引用就得新增 build-dependency）；`key` / `segments` 都是 `const` 表里的 `&'static` 值，编译期拼接不稳定、`concat!` 属宏（J11），运行期派生会打破 `'static` 键假设（J12） |
| X11 | 为让「消除」按期落地而给已判消除的条目叠加下游的时间窗（如「连续 3 个版本无独立捕获才允许删」） | 时间型判据没有可观察的完成条件，反向验证（J4）更早暴露误删；冲突按 §1.4 裁决（J14） |

---

## 9 验收

| 编号 | 判据 |
|---|---|
| A1 | P1 删除后，`npm run typecheck` 与 `cargo test` 全绿；`protocol_contract.rs` 仍覆盖 camelCase / `Option` 键恒在 / 往返 |
| A2 | P2 的每个 `Record<Union, …>` 删掉一个键后 `tsc` 必须报错；`reasonText` 删掉一个 `case` 后 `tsc` 必须报错；`MANAGED_ROOTS` 新增一条 core 条目并跑 `npm run contract:gen` 后，`lexicon.ts` 静态表缺键必须让 `tsc` 报错（`M20` 的反向判据） |
| A3 | P3 的 builder 对坏引用 / 孤儿 sidebar 必须抛错；conf applier 泛型化后「结构体存在但没注册」仍有门禁拦住；`Owner` 枚举使 `owner` 与路由 token 的跨类型比较无法构造 |
| A4 | P4 生成器在 `features.json` 增删一个 id 后，挂载表 / `vite-env` / registry / `FeatureId` 同步变化；漏改任何一侧 `contract:verify` 或编译必须失败 |
| A5 | 每条被删门禁都在提交说明里给出替代门禁与「反向验证」记录（改错后门禁变红的输出） |
| A6 | 关闭态产物门禁（`assert-feature-absent` / `feature-bundle-guard`）与双语对齐脚本的判定口径未放宽；`docs/` 引用与本文判定一致（含 test-suite-remediation-tasklist 对 M27 / M21 的处置已按 §1.4 修订） |
| A7 | 各 P 切片未新增任何用于门禁消除的 `macro_rules!` / proc-macro 与 build-dependency；§5 判「保留」的条目（M9 / M10 / M12 / M13 / M14 / M19 / M28 / M29 / M34 / M37 / M38）在实施后仍以测试或纯函数校验存在，未被替换成宏或运行期兜底（J11 / J12） |
| A8 | P1b 后：在 `generate_handler!` 增删一条命令，生成物必须同步变化，`contract:verify` 必须失败；删除 `rustCommands.ts` 后前端命令清单仍与真源一致；`command_registry.rs` 的 `#[command]` 漏判不得回归（用一条多行 / 带文档注释的签名用例验证）；跨特性重名在 `command_contract.rs` 变红（`build.rs` 不参与内容对账） |
| A9 | P3 删除 M30（b5）前，把关闭态某 hook 的参数或返回类型改错，`cargo check --no-default-features` 必须变红；恢复后全 lane 绿（J4 反向验证） |
| A10 | 本文 §1.4 的三条裁决已同步到下游清单：test-suite-remediation-tasklist 的 M27 合并等待期与 M21「保留」口径改为按本文 P1 / P2 处置；下游清单不再出现与本文相反的处置 |
| A11 | P1b 的生成物新鲜度可被捕获：手工删掉 `src/types/commands.contract.ts` 中的一条命令后，`npm run contract:check` 必须失败（证明 `contract:gen` 的新目标确实执行了生成，而非只构建别的 crate，R11）；恢复后通过 |
| A12 | M19 保留的反向判据：`en-US` 删掉一个叶子键后，`check-i18n.mjs --only parity` 必须失败并给出缺失键路径；`npm run typecheck` 不因此报错（证明脚本是该事实的唯一可用判据，J15） |
| A13 | S5 的 Cargo 断言口径：`build.rs` 内只读 `CARGO_FEATURE_*`、不解析 TOML；在 `Cargo.toml [features]` 删掉一个 id 后，测试侧 b2 的 `cargo_feature_ids()` 必须变红（声明集由测试侧守，两者不可互换） |