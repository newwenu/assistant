# 测试生命周期规范

| 项 | 值 |
|---|---|
| 状态 | 现行（§5 的 G3 对新增门禁有效，存量接入见 §9 T3；不脚本化的取舍与重开条件见 §5 G3） |
| 日期 | 2026-11-27 |
| 适用 | `src/**/*.test.{ts,tsx}`、`scripts/**/*.test.mjs`、`src-tauri/**/tests/*.rs`、Rust `mod tests`、`src/**/__tests__/fixtures/*` |
| 依据 | [CODE-REVIEW-PRINCIPLE](../principle/CODE-REVIEW-PRINCIPLE.md) D13（测试策略）、D2（契约单一来源）、D5（重复块收敛）、D14（构建与质量门禁）；[AGENT-OPERABLE-TESTING-ANALYSIS](../analysis/AGENT-OPERABLE-TESTING-ANALYSIS.md) §7（单一来源判据） |
| 关联 | test-suite-remediation-tasklist（已归档）（整改批次与执行状态）；[code-comment-spec](./code-comment-spec.md)（同一「载体分工」判据）；[doc-naming-spec](./doc-naming-spec.md) |

> 一句话：测试只有三种留存理由——**守住一个独立事实**、**守住别处没守住的约束**、**走真实装配路径**。重复别人的覆盖、复制别人的规则、锁住已经无人认领的旧形状，都属于待回收。

本文中的「必须 / 禁止」为可验收约束；「应当」为默认做法，偏离需在测试文件头注释写明理由。

**编号约定**：`N1–N9` 现状事实、`C1–C15` 条款、`G1–G4` 门禁、`V1–V6` 验收判据、`T1–T3` 实施切片、`X1–X3` 拒绝方案、`OQ1–OQ5` 开放问题裁决。跨文档引用一律带文档前缀（`CODE-REVIEW-PRINCIPLE D13`、`I41 §1.2`），裸写 `§` 一律指本文。`D*` 沿用 CODE-REVIEW-PRINCIPLE 定义，本文不重复定义。

---

## 1 定位与边界

### 1.1 本文管什么

| 问题 | 归属 |
|---|---|
| 一条测试是不是缺陷（写错、测偏、不稳、混层） | CODE-REVIEW-PRINCIPLE D13，本文不复述 |
| 测试写在哪、守什么、什么形状 | 本文 C1–C9 |
| 测试何时该删、删之前必须做什么 | 本文 C10–C15 |
| 怎么机器守住 | 本文 §5 |

### 1.2 三种留存理由

1. **独立事实**：期望值来自规格、缺陷单或外部契约，不来自被测实现。
2. **未被别处守住的约束**：同一约束在别处没有更强或更早的门禁。
3. **真实装配路径**：D13 要求的「产品可见路径必须真实组合」。

三者之外没有留存理由。「以后可能有用」「删了心里没底」不是理由。

### 1.3 纳入与排除

**纳入**：测试的写作约束、回收判据与顺序、位置与命名、夹具与快照管理、门禁与验收。

**排除**：

1. 测试的缺陷判据（D13 唯一来源）；
2. 覆盖率阈值——本仓库不设覆盖率门禁，本文也不引入；
3. 组件渲染测试方案（见 X3）；
4. Rust 内联单测的搬迁——按语言惯例保留，见 C6。

---

## 2 现状事实（以仓库为准）

| 编号 | 事实 |
|---|---|
| N1 | 规模：前端 `src/**/*.test.{ts,tsx}` 116 个文件（OQ4 / OQ5 回收后，含 I27 新增 2 个）、`scripts/**/*.test.mjs` 2 个、Rust 集成测试 114 个文件、Rust 内联 `mod tests` 116 处 |
| N2 | 位置约定：前端测试在模块 `__tests__/`，跨模块门禁在 `src/__tests__/`；`src/tools/serial_debug` 的两处同目录破例已在整改 R1 归位，当前无破例 |
| N3 | 测试不是 `npm run check` 的一环：`scripts/check.mjs` 只跑格式 / 类型 / 规则 / 吞没 / 文案 / 契约；测试单独 `npm run test`（`vitest run`）。「测试必须绿」目前靠人，不靠 check |
| N4 | `vitest.config.ts` 的 include 为 `src/**/*.test.{ts,tsx}` 与 `scripts/**/*.test.mjs`，无 exclude；测试放在这两个 glob 之外等于不执行 |
| N5 | 17 个测试文件用 `src/test-utils/paths.ts` 的 `readRepoFile`（含非门禁用例；OQ4 / OQ5 回收后）；`commandNames.test.ts` 自行 `fs` 递归扫描 |
| N6 | 扫描型门禁的非空自检：`expectNonEmpty()` 仅在 `coreBoundary`（2 处）与 `chat/attachment/__tests__/structure.test.ts`（2 处）调用；`commandNames` 用显式 `length > 0` 自检、`nodeLayoutGates` 在 `code()` 内断言剥离注释后非空；`dependencyDirection` 只读固定文件（`readRepoFile` 缺失即抛错）；`orchestrationBoundary` 存量扫描未接入自检，按 G3 评审口径核对；`approvalPresentation` 以硬值 fail-safe；`startupBoundary` / `panelStructure` 只读固定文件。`confSlotContract` 已随 OQ4 回收 |
| N7 | `chatStreamCharacterization.test.ts` 已回收（R5）：11 个 `describe` 中 9 个与 `chatStreamStore.test.ts` 同名同断言；独有的 `manualCompact` 运行期取消 / 失败两例迁入 `chatManualCompact.test.ts`，其余 11 例随文件删除 |
| N8 | `settingsSnapshot.golden.test.ts` 用两份文件快照（`snapshot.vaultless.json` 337 行 / `snapshot.full.json` 423 行）；`diff` 由前两份按构造推导，改用显式 `toEqual` 对账，`snapshot.diff.json` 已删除 |
| N9 | 该投影已刻意收窄：只含 `id` / `order` / `visibility` / `navParent` / `type` / `section` / `group` 等结构字段，不含任何文案 |

---

## 3 写作要求

| 编号 | 条款 |
|---|---|
| C1 | 每个 `describe` 必须能指向它守的约束（规格编号、缺陷编号或外部契约）；指不出的即为待回收 |
| C2 | 期望值必须独立：禁止把被测实现导出的常量、枚举、清单当作期望值（自我印证）；唯一例外是被测实现本身就是契约来源，且已有另一侧独立对账 |
| C3 | 解析 / 归一化实现只能有一份：测试需要文本解析时调用脚本或共享 util，禁止在测试里再写一份正则 |
| C4 | 需要「提取结果」参与断言时用正向事实断言（`toEqual(["a","b"])`）；禁止只写「两侧相等」型断言——规则退化后两侧同时缩水仍相等，静默通过 |
| C5 | 断言必须比较完整结果：整对象或整集合一次深比较；禁止逐字段拆分比较、只断言长度或存在性（D13） |
| C6 | 位置：前端测试进 `__tests__/`；Rust 集成测试进 crate 的 `tests/`；只有需要访问私有项时才用内联 `mod tests` |
| C7 | 扫描型门禁必须先断言「扫描产物非空」，再做差集 / 相等断言；否则解析口径退化时整组断言空跑通过 |
| C8 | 回归测试必须走修复路径，断言外部可观察结果；用「直接调用被修复的函数」冒充回归即为缺陷 |
| C9 | 测试之间必须隔离：重置共享 store、不依赖执行顺序、不用固定等待、不共享端口或临时目录 |

---

## 4 回收要求

| 编号 | 条款 |
|---|---|
| C10 | 回收触发四类：**重复覆盖**（同一断言集在别处已存在）、**characterization 到期**（判据成立）、**派生夹具**（可由其它已校验产物推导）、**死配置**（glob 无命中或引用的文件已不存在） |
| C11 | 回收顺序固定：先迁移独有用例，再删文件；禁止先删后补 |
| C12 | 独有用例迁到同域既有文件；没有归属时才建最小新文件，并在头注释写明归属理由 |
| C13 | characterization 测试必须在文件头写「退役判据」与「负责切片」；判据成立即回收，不得以「还是绿的」为由留存 |
| C14 | golden 只保留独立投影；可由已校验产物推导的投影改用显式断言，不再落文件快照 |
| C15 | 回收后必须同步：活跃文档的验收命令、`docs/CODE-INDEX.md`（生成物，用 `npm run docs:index`）、任务清单批次状态；`docs/archived/**` 冻结不改 |

---

## 5 门禁

| 编号 | 门禁 |
|---|---|
| G1 | `npm run test` 全绿；回收动作前后都必须跑，用于核对用例数下降量 |
| G2 | `npm run check` 全绿（格式 / 类型 / 规则 / 吞没 / 文案 / 契约） |
| G3 | 扫描型门禁自检：**新增的必须带非空自检**（`expectNonEmpty`，见 C7）；存量按 T3 逐批接入。不做脚本化——需解析 TS AST，成本高于收益（§7 OQ3）。替代核对方式：评审时逐条检查「凡用 `readRepoFile` / 目录扫描的断言，是否先断言产物非空」。**重开条件**：再出现一次「扫描产物为空 → 整组断言空跑通过」的漏检事故，或扫描型门禁超过 20 处，则改为文本级脚本断言（含 `readRepoFile(` 的测试文件必须同时含 `expectNonEmpty(`），不引入 AST |
| G4 | 任何删除测试的动作必须能在 §7 裁决表或整改清单找到对应条目，禁止无记录的删除 |

---

## 6 验收判据

| 编号 | 判据 |
|---|---|
| V1 | 删除测试文件后，用例数下降量等于被删文件的用例数（无静默丢失） |
| V2 | 迁移的独有用例在新位置可单独选中（`vitest run <file> -t "<name>"`）且通过 |
| V3 | 无测试文件位于 vitest include 之外（N4） |
| V4 | 扫描型门禁均含非空自检（T3 完成后由 G3 覆盖） |
| V5 | 活跃文档中不再出现已删除测试路径作为验收命令 |
| V6 | 回收不引入 `npm run check` 的新失败 |

---

## 7 开放问题裁决

| 编号 | 对象 | 裁决 | 依据与动作 |
|---|---|---|---|
| OQ1 | `src/stores/__tests__/chatStreamCharacterization.test.ts` | **回收（R5 已执行）** | N7：9/11 个 `describe` 与 `chatStreamStore.test.ts` 同名同断言，属 C10 重复覆盖；其 `manualCompact error handling — Bug FIXED` 一例直接调用 `cancelStreaming()`，未经过 `manualCompact` 的错误处理器，属 C8 缺陷。真实回归是 `manualCompact` 运行期取消 / 失败两例（I41 §1.2）。动作：两例迁入同域新建的 `chatManualCompact.test.ts`（C12；`chatStreamStore.test.ts` 无 mock 前置，混入会破坏 D13 的层级分工），保持原用例名以便归档文档（I41 A1）仍可读，然后删除文件（C11）。不再等「哪次重构」——集成已完成，`chatStreamStore` 是生产 store，`ConversationView` 直接消费 |
| OQ2 | `src/settings/__tests__/settingsSnapshot.golden.test.ts` | **不降级；回收 `snapshot.diff.json`（R5 已执行）** | N8 / N9：`full` / `vaultless` 是两份独立投影，且投影已收窄到结构字段，D13 的快照层需要它们；`diff` 由前两份按构造推导，属 C14 派生夹具。同文件已有 `diff` 与 `vaultModule` 贡献的 `toEqual` 对账（独立事实），删文件快照不丢信息。降级为「只锁 pages/categories/sections」反而会放过 `fields.section` / `routes.boundary` 落错分区（X2）。动作：删 `toMatchFileSnapshot` 与 fixture，保留显式断言；同步 `I76-process-resource-monitor-spec.md`（已归档）V4 的两份 fixture 表述 |
| OQ3 | 扫描型门禁的非空自检 | **采纳，不新建文件（R5 已执行）** | N5 / N6：落点是 `src/test-utils/paths.ts` 增加 `expectNonEmpty(value, label)`，与既有 `repoRoot` / `readRepoFile` 同处；已接入 `coreBoundary`（2 处）与 `chat/attachment/__tests__/structure.test.ts`（2 处）；`commandNames` / `nodeLayoutGates` 用显式非空断言、`dependencyDirection` 只读固定文件，均 fail-safe（C7）；`confSlotContract` 已随 OQ4 回收。不改成脚本门禁——需解析 TS AST，成本高于收益 |
| OQ4 | `src/settings/__tests__/confSlotContract.test.ts` | **回收（已执行）** | C10 重复覆盖：唯一残留的 `group` 全局唯一断言已由 `settings/core/runtime/snapshot.ts` 的 `normalize` 规则 `duplicate-conf-group` 守住（DEV 抛错、生产记录并丢弃），且该规则本身由 `snapshotInvariants.test.ts` 断言；同时该测试扫描 `src/features/*/conf.ts` 无非空自检，属 C7 缺陷。动作：直接删除文件（无独有用例需迁移，C11） |
| OQ5 | `src/settings/__tests__/pageRegistryOrder.test.ts` | **回收（已执行）** | C10 重复覆盖 + characterization 到期（C13）：`PAGE_ORDER` 与各页文件 `order` 字段逐字重复，页序列 / 数量 / 默认落地页不入导航已由 `settingsSnapshot.golden.test.ts` 的两份文件快照完整锁定；`order` 唯一性不是不变量（`byPageOrder` 已用 `id` 兜底排序）。唯一引用为已归档的 I82 任务清单，无活跃文档以其为验收命令（V5）。动作：直接删除文件 |

---

## 8 拒绝方案

| 编号 | 方案 | 拒绝理由 |
|---|---|---|
| X1 | 发现重复就整文件删除 | 会连带丢掉独有用例，违反 C11；OQ1 的两例正是这种情况 |
| X2 | 把 golden 降级为只锁 `pages` / `categories` / `sections` | 与 D13「断言必须比较完整结果」冲突；N9 的投影已包含 `fields.section` 等关键归属字段，砍掉即失去结构回归的价值 |
| X3 | 引入 `jsdom` / `@testing-library` 补组件渲染测试 | 与「逻辑下沉 + 纯函数测试」的既有路线冲突，成本高于收益（整改清单 §8 已记录） |

---

## 9 实施切片

| 编号 | 内容 | 验收 |
|---|---|---|
| T1 | OQ1：新建 `chatManualCompact.test.ts` 承接 `manualCompact` 两例，删除 characterization 文件，同步整改清单 | V1 / V2 / V6 |
| T2 | OQ2：删除 `snapshot.diff.json` 与其文件快照断言，保留显式差集对账，同步 I76 V4 | V1 / V5 / V6 |
| T3 | OQ3：`paths.ts` 增加 `expectNonEmpty()`，接入存量扫描型门禁（`coreBoundary` / `structure.test.ts`），把 G3 从「靠审查」改为可核对；`confSlotContract` 改判回收（OQ4） | V4 / V6 |
| T4 | OQ4 / OQ5：删除 `confSlotContract.test.ts` 与 `pageRegistryOrder.test.ts`（无独有用例需迁移），同步本文 N1 / N5 / N6 与 OQ3 事实 | V1 / V5 / V6 |