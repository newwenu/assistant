# 测试套件整改任务清单

| 项 | 值 |
|---|---|
| 状态 | 唯一任务级进度表；只记「改哪里、改没改、怎么验收」，判据见 §1 |
| 日期 | 2026-11-27 |
| 索引 | `docs/CODE-INDEX.md`（路径 / 领域 / 角色 / 关键导出 / 行数）；本文所有生产文件路径以该索引为准 |
| 判据 | [test-lifecycle-spec](../../store/test-lifecycle-spec.md)（写作 C1–C9、回收 C10–C15、验收 V1–V6）；本文只记动作，不复述判据 |
| 范围 | 前端 `src/**/*.test.ts(x)`（整改前 99 文件，R1 归位 + R4 删除后 98 文件 / 305 `describe`）、`scripts/**/*.test.mjs`、Rust 各 crate `tests/` 与 `src` 内联单测 |

> 本文只记「改哪个文件、做什么动作」，不复述测试断言内容。
> 勾选 = 代码已改且 §1 对应命令已跑。
> `npm` / `node` / `npx` 在仓库根执行；`cargo` 在 `src-tauri` 执行（不带 `--manifest-path`）。
> PowerShell 先执行 `$OutputEncoding = [System.Text.Encoding]::UTF8; [Console]::OutputEncoding = [System.Text.Encoding]::UTF8;`。

---

## 1 验收命令

```powershell
node scripts/check-i18n.mjs
npx vitest run src/tools/serial_debug src/services/__tests__/commandNames.test.ts src/chat/message/__tests__/nodeLayoutGates.test.ts src/features/__tests__/orchestrationBoundary.test.ts src/chat/tool/__tests__/approvalRulesUi.test.ts src/settings/pages/storage
npx tsc -p tsconfig.json --noEmit
npx eslint src/tools/serial_debug src/services/__tests__/commandNames.test.ts src/chat/message/__tests__/nodeLayoutGates.test.ts src/features/__tests__/orchestrationBoundary.test.ts src/chat/tool/__tests__/approvalRulesUi.test.ts --max-warnings 0
```

Rust 侧本批次不改，不跑 `cargo test`。

---

## 2 盘点结论（本次梳理的事实）

| 维度 | 结论 |
|---|---|
| 位置 | 整改前 99 个前端测试中 96 个在模块 `__tests__/`，1 个在 `src/__tests__/`，**2 个破例**在 `src/tools/serial_debug/` 与源码同目录（同域 `timekeeper`、`password-generator` 都在 `__tests__/`）；R1 归位后无破例 |
| 内容 | 约 55% 是源码文本 / 契约门禁，约 40% 是纯函数与状态机单测，约 5% 是真实 IO 集成；无「测的不是本项目代码」的用例 |
| 覆盖 | 无 UI 运行时测试（无 `@testing-library` / `jsdom`，`src/testSetup.ts` 只打 `window` 桩）；组件分支靠「逻辑下沉成纯函数 + 源码断言」兜底，属有意设计 |
| 跳过 | `it.skip` / `it.todo` / `#[ignore]` / `#[should_panic]` 全仓 0 处 |
| 更正 | 先前判断 `vitest.config.ts` 的 `scripts/**/*.test.mjs` 为死配置 **是错的**：`scripts/assert-feature-shed.test.mjs`、`scripts/feature-bundle-guard.test.mjs` 存在且被该 include 命中。**本条不动作** |

---

## 3 事实副本与规则副本（本清单的取舍依据）

测试里重复出现同一内容有两种性质，处理相反：

| 类型 | 例子 | 漂移后果 | 处理 |
|---|---|---|---|
| **事实副本**（期望值，独立判据） | `approvalRulesUi.test.ts` 的 `LEVELS` 硬编码 4 个审批级别，断言两份 locale 的键集恰好等于它 | 生产常量增删成员而文案没跟 → **测试失败** | ~~保留~~ 改判：按 I83-consistency-gate-elimination-design（已归档）§1.4 / S1，生产侧改为 `Record<ApprovalLevelDto, …>` 后键集与文案均由 `tsc` 断言，该键集断言改由 I83 P2 删除；文案**值**断言仍属事实副本，保留 |
| **规则副本**（解析 / 归一化实现） | `flatten()` 与 `placeholders()` 在脚本与 2 个测试里共 3 份 | 两侧相等型断言：规则收紧后两侧同时缩小，仍然相等 → **静默漏检**；正向事实型断言：提取为空 → 测试失败 | 两侧相等型**删除**，交给脚本；正向事实型可保留 |

依据：`docs/principle/CODE-REVIEW-PRINCIPLE.md` D2（契约单一来源）、D5（重复块收敛到单点）、D13（测试策略）；`docs/analysis/AGENT-OPERABLE-TESTING-ANALYSIS.md` §7「单一来源：三处文本解析不得各自维护规则；解析规则落后于源码形态时失败而非跳过」。
**没有任何文档支持「测试要多维护一份事实」；被支持的是「对账双方必须彼此独立」——这是事实副本，不是规则副本。**

## 4 批次 R1 — 测试归位

- [x] `src/tools/serial_debug/byteCodec.test.ts` → `src/tools/serial_debug/__tests__/byteCodec.test.ts`；import 由 `"./byteCodec"` 改为 `"../byteCodec"`
- [x] `src/tools/serial_debug/localPrefs.test.ts` → `src/tools/serial_debug/__tests__/localPrefs.test.ts`；import 由 `"./localPrefs"` 改为 `"../localPrefs"`
> 归位后该域与 `src/tools/timekeeper/__tests__/`、`src/tools/password-generator/__tests__/` 同构；`vitest` 的 `src/**/*.test.{ts,tsx}` 覆盖不变

## 5 批次 R2 — 文本解析型门禁的非空自检

动机：`commandNames.test.ts` 用正则扫前端 `invoke("...")` 字面量，再与生成物 `src/types/commands.contract.ts` 的 `commandGroups` 做双向差集。两侧任一退化为空集时，「空集 vs 空集」照样通过。

- [x] `src/services/__tests__/commandNames.test.ts`：补两条前置断言——前端字面量扫描结果非空、后端声明清单非空；扫描口径不变
- [x] `src/test-utils/rustCommands.ts`：**随 `P1b-5` 删除（2026-11-30 改判）**。原「`handlerBody()` 对缺失 / 未闭合的注册块已抛错」的显式失败，现由生成器承担（`contract:gen` 读不到 `generate_handler![` 注册块即失败）；后端清单改由生成物 `src/types/commands.contract.ts` 的 `commandGroups` 提供，非空自检已由上一行断言覆盖 `Object.keys(groups)` 与 `declared.length` 两侧，本条不再需要独立载体。

## 6 批次 R3 — 「不许出现某符号」门禁的正向锚点

动机：这类门禁只写 `expect(source).not.toMatch(/xxx/)`。一旦目标符号被重命名、或剥注释后源码为空，断言恒真而约束实际已失效。

- [x] `src/chat/message/__tests__/nodeLayoutGates.test.ts`：`code()` 内补「剥离注释后非空」断言；新增 1 条锚点用例，断言 5 个被门禁文件各自仍能解析到预期导出（`groupNodeRows` / `ToolCallRenderer` / `TurnGroup` / `TurnTail` / `MessageList`）
- [x] `src/features/__tests__/orchestrationBoundary.test.ts`：目录扫描结果补「非空」断言，避免 `ORCH_DIR` 扫不到文件时整组断言空跑
- [x] 其余门禁已带正向断言，不动作：`src/__tests__/startupBoundary.test.ts`（含 `toContain`）、`src/chat/tool/__tests__/approvalRulesUi.test.ts`（文案存在性断言）
  > 2026-11-30 改判（`I83` `P5` 收口）：本条原列 4 个文件，其中两个已随 P5 变动，改判如下——`dependencyDirection.test.ts` 7 条 → 2 条（5 条交 eslint 依赖方向 zone），保留的 2 条仍带正向锚点（组合层「**必须** import observation / store」、三投影互不引用）；`panelStructure.test.ts` 12 条 → 8 条（4 条 JSX 切片交纯函数 `toolRowKind`），保留的用例中 `slice()` 仍对起点 / 终点做 `>=0` 断言。`orchestrationBoundary.test.ts` 20 条 → 15 条（OC1 的 4 条交 lint ⑥⑦、OC14 的 CSS 颜色字面量交 stylelint），其目录扫描的非空断言已在上一节保留。三者均**保留正向锚点、未整文件删除**。

## 7 批次 R4 — 文案校验的单一来源

前一版写的是「三份正则改成一样」，那是把规则副本固化成 3 份，按 §3 判据应改为消除副本。具体分布：

| 断言 | 类型 | 脚本是否已覆盖 | 动作 |
|---|---|---|---|
| `localeParity` 键集相等 | 规则 + 子集 | 是 | 删 |
| `localeParity` 存储页占位符跨语言相等 | 规则 + 两侧相等（fail-silent） | 是（脚本覆盖全部键） | 删 |
| `localeParity` 无空文案 | 事实 | **否**（脚本只查键集与占位符） | 并入脚本后删 |
| `approvalRulesUi` 跨语言占位符相等 | 规则 + 两侧相等（fail-silent） | 是 | 删 |
| `approvalRulesUi` 某键恰好含 `action` / `resource` | 正向事实（fail-safe） | 否（脚本只比对两侧相等，不锁具体集合） | 留 |

- [x] `src/settings/pages/storage/__tests__/localeParity.test.ts`：`placeholders()` 正则与脚本对齐（已在 R1 同批完成）
- [x] `src/chat/tool/__tests__/approvalRulesUi.test.ts`：同上
- [x] `scripts/check-i18n.mjs --only parity`：补「空文案」检查（`emptyKeys()`，基准语言与其他语言都查），使 locale 事实校验收敛到这一个来源
- [x] `src/settings/pages/storage/__tests__/localeParity.test.ts`：已删除（三条断言两条是脚本子集，第三条并入脚本后无剩余内容）
- [x] `src/chat/tool/__tests__/approvalRulesUi.test.ts`：删除跨语言占位符相等与键集相等断言（连同 `stringLeaves` / `GROUPS` / `DIRECT_KEYS`）；保留正向事实断言（`user_rule` 恰好含 `action`+`resource`、`always_confirm` 恰好含 `intents`）
- [x] 引用同步：`I78-serial-debug-tasklist.md`（2 处）、`I76-process-resource-monitor-tasklist.md`（1 处）、`I79-storage-entry-stats-mode-spec.md`（1 处）、`I81-storage-entry-open-dir-spec.md`（3 处）里指向 `localeParity.test.ts` 的验收改为 `check-i18n.mjs --only parity`；`docs/archived/**` 冻结，不改

---

## 8 核实后不执行（记录理由，避免反复提出）

| 项 | 不执行理由 | 重开触发条件 | 承接 |
|---|---|---|---|
| 删除 `vitest.config.ts` 的 `scripts/**/*.test.mjs` | 该 include 有 2 个真实测试命中（见 §2 更正） | 该 include 下的测试数降为 0 | 本规格后续批次 |
| 引入 `@testing-library` / `jsdom` 补组件渲染测试 | 与项目「逻辑下沉 + 纯函数测试」的既有路线冲突；成本远高于收益 | 出现无法用纯函数测试覆盖的交互回归（如事件冒泡 / 焦点 / 受控输入），且已复现两次以上 | 独立规格（需先裁定与「逻辑下沉」路线的关系） |
| ~~合并前端 `src/chat/core/__tests__/protocolContract.test.ts` 与后端 `src-tauri/tests/protocol_contract.rs`~~ | 改判：按 I83-consistency-gate-elimination-design（已归档）§1.4，前端文件断言的是本地字面量自身的键（无第二真源），直接删除，由 I83 P1 承接；后端 `protocol_contract.rs` / `protocol_dto_roundtrip.rs` 与 `scripts/contract-check.mjs` 两层保留 | — | I83 P1 |
| 把 Rust `src` 内联单测迁到 `tests/` | Rust 惯例允许内联单测访问私有项；无约定文档前不搬迁 | 出现「内联单测阻碍模块切分」的实例（I82 拆分时无法迁出私有项测试） | I82 拆分的同批任务 |
| 改 `src-tauri/crates/assistant-*/tests/*` 内容 | 本批次无 Rust 侧问题项，不扩大范围 | 出现归属这些 crate 的失败项 | 下一批测试整改 |

## 9 批次 R5 — 按 test-lifecycle-spec §7 裁决回收

裁决与证据见 [test-lifecycle-spec](../../store/test-lifecycle-spec.md) §7 OQ1–OQ3，此处只列动作。

- [x] 新建 `src/stores/__tests__/chatManualCompact.test.ts`，承接 `manualCompact — 运行期取消 / 失败分支（I41 §1.2）` 两例（取消不提示失败、失败提示一次），用例名保持不变。归入新文件而非 `chatStreamStore.test.ts`：后者无 mock 前置，混入会破坏 D13 的层级分工（C12「没有归属时才建最小新文件」）
- [x] 删除 `src/stores/__tests__/chatStreamCharacterization.test.ts`（14 例：2 例已迁移、11 例与 `chatStreamStore.test.ts` 重复、1 例 `manualCompact error handling — Bug FIXED` 未经错误处理器不计回归）
- [x] `src/settings/__tests__/settingsSnapshot.golden.test.ts`：删除 `diff` 的 `toMatchFileSnapshot`，保留 `diff` 与 `vaultModule` 贡献的 `toEqual` 对账
- [x] 删除 `src/settings/__tests__/fixtures/snapshot.diff.json`（由 `full` − `vaultless` 推导）
- [x] `I76-process-resource-monitor-spec.md`（已归档）V4：`三份 golden fixture` 改为两份 + 显式差集断言
- [x] `src/test-utils/paths.ts`：增加 `expectNonEmpty(value, label)`
- [x] 扫描型门禁接入 `expectNonEmpty()`：`coreBoundary`、`confSlotContract`、`dependencyDirection`，`chat/attachment/__tests__/structure.test.ts` 两处循环内联自检；`approvalPresentation` 已以 `agentTools.size === 14` fail-safe，`startupBoundary` / `panelStructure` 只读固定文件，无需补
  > 2026-11-30 补注（`I83` `P5` 收口）：`dependencyDirection` 的观测扫描用例已随 `P5-5` 删除（扫描对象交 eslint 依赖方向 zone），该文件不再调用 `expectNonEmpty()`；`coreBoundary` / `confSlotContract` / `chat/attachment` 的接入不变。

> 结果：前端测试文件 98 → 98（删 1 增 1）；用例 1222 → 1212（删 14、迁 2、增 2 个非空自检）。`npm run test` 100 文件 / 1212 通过 / 1 跳过，`tsc --noEmit` 与 `eslint --max-warnings 0` 通过。
>
> 验收命令：`npm run test`（V1）；`npx vitest run src/stores/__tests__/chatManualCompact.test.ts -t "运行期取消"`（V2）；`npm run check`（V6）。