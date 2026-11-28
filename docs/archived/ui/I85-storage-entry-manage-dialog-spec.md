# I85 — 存储条目管理弹窗与操作入口规格

| 项 | 值 |
|---|---|
| 状态 | 已实施（R0–R5 全部落地；V10 门禁全绿，V8 焦点回还为源码结构门禁） |
| 日期 | 2026-11-27 |
| 类型 | 设计规格（交互入口、视图模型、渲染规则、词表收敛、验收） |
| 依据 | [CODE-REVIEW-PRINCIPLE](../../principle/CODE-REVIEW-PRINCIPLE.md) D1（确定行为）、D2（契约单一来源）、D4（职责边界、无双实现）、D5（一致性收敛到单点）、D6（文档与代码一致）、D13（测试策略）、D15（可访问性）；[CODE-SPLIT-PRINCIPLE](../../principle/CODE-SPLIT-PRINCIPLE.md)（模块职责）；[doc-naming-spec](../../store/doc-naming-spec.md)（本文文件名） |
| 关联 | [I81 存储条目目录打开规格](./I81-storage-entry-open-dir-spec.md)：本文 R3 迁移其 §6.2 的**渲染落点**（`EntryTable` → 管理弹窗），判据 `registry::openable`、命令契约、`canOpenDir` 字段与 V6–V12 全部不变；[I79 存储条目异步统计规格](./I79-storage-entry-stats-mode-spec.md)：`autoActive` 语义不变，本文只改其文案形态；I61 存储管理器规格（已归档）：本文修正其把 `eligibility` 结论渲染进操作列的做法，`action` / `eligibility` / `policy` 三张表的取值与判据全部沿用 |
| 影响范围 | 前端：`src/settings/pages/storage/{entryView.ts, EntryTable.tsx, EntryBlock.tsx, EntryDetail.tsx, entryColumns.ts, EntryManageDialog.tsx（新增）}`、`src/settings/pages/storage/storage.css`、`src/i18n/locales/{zh-CN,en-US}.json`、`src/settings/pages/storage/__tests__/{entryView.test.ts, lexicon.test.ts, entryOpenDir.test.ts, entryManageDialog.test.ts（新增）}`。**不改**：后端任何 crate 与 `src-tauri/src/cmd/storage/**`（`action` / `eligibility` / `policy` / `autoActive` / `canOpenDir` 的产生逻辑与取值不变）、`src/types/protocol.contract.ts`（DTO 无字段增删）、`useOpenDir.ts`、`cleanupFlow.ts`、`useCleanup.ts`、`CleanupDialog.tsx`。**无新增依赖**（`antd` Modal 已在用） |
| 一句话 | 操作列收敛为**唯一入口**「管理」；打开目录、清理、详情、规则说明全部进入管理弹窗，表格行不再承载任何动作或状态说明 |

**文档性质**：设计规格。本文只定入口分工、弹窗结构、视图模型与验收判据，不记进度。

**编号约定**：`D1–D13` 判定、`INV1–INV6` 不变量、`X1–X5` 拒绝方案、`R0–R3` 实施批次、`OQ1–OQ4` 已决问题、`V1–V10` 验收判据。裸写 `§` 指本文。

---

## 1 现状与缺口

### 1.1 四列各自的职责（事实）

| 列 | 渲染来源 | 代码 |
|---|---|---|
| 存储项 | `entry.key` → 本地化名称；点击行内展开详情 | `EntryTable.tsx` |
| 占用 / 数量 | `bytes` / `count` / `availability` | `entryView.ts` `entryRowView` |
| 清理规则 | `reclaim.policy` + `reclaim.autoActive` 拼成 chip 序列 | `lexicon.ts` `policyChips` |
| 操作 | `canOpenDir`（原始 DTO）+ `cleanup`（`reclaim` 派生）组合渲染 | `EntryTable.tsx` `renderActions` |

### 1.2 缺口（四项）

1. **同一列出现两种形态**：操作列可能是「打开 + 清理」两个按钮并排，也可能只有「打开」一个，也可能是纯文本说明，也可能是破折号。四种形态宽度不同，`cleanup` 列宽被迫从 88px 加到 104px 才容得下两个按钮，且形态差异对用户不可预期。
2. **资格结论被渲染进操作列**：`eligibility === "ownerManaged"` 曾渲染为纯文本「由系统自动管理」——一句无法操作的说明出现在承诺「这里能做什么」的列。R0 已将其改为无节点，但根因是「操作列承载了非动作内容」，不是单个分支。
3. **判据落点分裂**：`EntryRowView` 携带 `name` / `sizeText` / `cleanup` 等派生结果，`canOpenDir` 却由组件直接读原始 DTO（R0 已收拢进行视图，但操作列仍由两个独立字段组合，加第三种操作就要再加一组「回调 + 忙集合 + 渲染分支」）。
4. **详情与动作分居两处**：详情走行内展开，动作在操作列，用户要判断「这个条目该不该清」必须在两处来回。分区条目（`security/backups`）可清理但不可打开，`assistant.db` 两者皆无但详情有价值——这些差异无法在单列按钮里表达。

### 1.3 不可动约束

| # | 约束 | 依据 |
|---|---|---|
| C1 | 不改后端任何取值：`action` / `eligibility` / `reason` / `policy` / `autoActive` / `canOpenDir` 的产生逻辑与取值集合一律不动，本文只改**入口与渲染** | 后端是唯一事实源 |
| C2 | 不新增 DTO 字段，不触发 `npm run contract:gen` | DTO 已携带全部所需信息 |
| C3 | 不新增第三方依赖；弹窗复用 `antd` `Modal` | 仓库已有 `CleanupDialog` 先例 |
| C4 | 清理确认流程不重写：`useCleanup` / `cleanupFlow` / `CleanupDialog` 原样复用 | 强确认、计划摘要、不可逆警示已在其中，重写即双实现 |
| C5 | 可打开性仍由 `coverage` 派生（I81 D2 / INV9），不改为逐条声明 | 避免双写事实 |

---

## 2 判定

| # | 判定 | 依据 |
|---|---|---|
| D1 | 「操作」列只有一个控件：**管理**按钮。禁止在操作列放第二个按钮、纯文本说明或破折号 | §4.1 |
| D2 | 「管理」按钮**恒渲染**：任何条目都有可展示的详情（大小、规则、原因、`note`），因此不存在「不可管理」的条目 | §4.1；X1 |
| D3 | 行内展开详情取消。详情迁入管理弹窗，表格行只保留名称 / 占用 / 规则 / 操作四列静态内容 | §4.2 |
| D4 | 管理弹窗是打开目录、清理、详情、规则说明的**唯一落点**。弹窗内可以出现状态说明（如「由系统自动清理，无需手动操作」），因为弹窗的职责是「说明 + 操作」，不是「只有动作」 | §5 |
| D5 | 弹窗内清理按钮的不可用原因用**内联文字**表达，不用 tooltip：弹窗空间充足，悬停提示在触屏与键盘下不可达 | §5.3 |
| D6 | 点「清理」先**关闭**管理弹窗，再复用 `CleanupDialog` 完成确认与执行（串行，不嵌套 Modal） | §6；X2 |
| D7 | 打开目录在弹窗内以 `canOpenDir` 为条件渲染；为假时不渲染按钮，也不显示禁用态（沿用 I81 D9 / INV6） | §5.3 |
| D8 | `ownerManaged` 与 `action === "none"` 在弹窗内都不渲染清理按钮，改为一行原因说明 | §5.3、§7 |
| D9 | `policy.source` 回答「规则由谁定义、能否配置」，不回答「能否手动执行」；`source === "owner"` 只表示数值由所有者模块自持 | §3；`tool-index` 反例 |
| D10 | `autoActive` 回答「该自动规则当前是否生效」，是状态不是动作；文案用状态词，禁止完成态 | §3、§8 |
| D11 | 同一语义只允许一个文案键：删除 `eligibility.auto_managed` | §8、INV4 |
| D12 | 弹窗视图模型是操作判据的唯一来源：`EntryManageView` 携带 `canOpenDir` 与 `cleanup`，组件不再读原始 DTO 的 `reclaim` / `canOpenDir` | §7、INV5 |
| D13 | 弹窗必须做焦点回还：打开前记录 `document.activeElement`，关闭后 `focus()` 回原处（沿用 `CleanupDialog` 的 `triggerRef` 先例） | §5.4、V8 |

---

## 3 四层语义分工

| 字段 | 回答的问题 | 落点 | 取值示例 |
|---|---|---|---|
| `reclaim.action` | 能做**哪种**回收 | 弹窗（按钮语义）、弹窗详情 | `rotate` / `pruneToLimit` / `clearAll` / `none` |
| `reclaim.eligibility` | 用户**能不能**手动做 | 仅作弹窗按钮**可用性**判据；结论以说明文字呈现 | `eligible` / `locked` / `notEligible` / `notImplemented` / `ownerManaged` |
| `reclaim.policy` | 规则**由谁定、数值多少、能否配置** | 表格规则列（chip）、弹窗详情 | `source=config/constant/owner/none` |
| `reclaim.autoActive` | 该自动规则**当前是否生效** | 表格规则列（末枚 chip）、弹窗详情 | `true` / `false` |

三个维度正交，反例即 `tool-index`：

```
policy.source = owner        → 规则由模块自持，界面上没有可调数值
eligibility   = eligible     → 用户可以手动清一次
autoActive    = false        → 这条规则没有自动在跑
```

若把 `source = owner` 读成「只有系统能删」，就会与弹窗内可点的「清理」按钮自相矛盾。D9 消除该误读。

---

## 4 操作列与表格

### 4.1 操作列规则

| 项 | 规则 |
|---|---|
| 控件 | 单个 `Button`（`type="text"`，文案 `entries.manage_button`） |
| 渲染条件 | 无条件。所有行恒有「管理」按钮 |
| 破折号 | 删除。不存在「无操作」的行，破折号分支不可达即死代码（X1） |
| 列宽 | `cleanup` 从 `minmax(104px, 0.65fr)` 收回到 `minmax(88px, 0.5fr)`；列键与标签不变 |
| 防御 | `entryByKey.get(row.key)` 为 `undefined` 时按钮 `disabled`（Map 查找返回 `| undefined`，编译期必需，运行期不可达） |

`renderActions` / `renderCleanup` / `renderOpenDir` 三个函数整体删除；`storage-entry-actions`、`storage-entry-dash`、`storage-entry-owner` 三个 CSS 规则删除。

### 4.2 表格行简化

| 移除项 | 理由 |
|---|---|
| `expandedKey` / `onToggleDetail` / `toggleDetail` | 详情迁入弹窗（D3） |
| `detailDomId` / `aria-expanded` / `aria-controls` | 不再有行内可展开区域，这些 ARIA 属性失去指向对象 |
| `EntryDetail` 在行内的渲染 | 组件本身保留，改为在弹窗内使用 |
| `RightOutlined` / `DownOutlined` 作为行展开箭头 | 分组折叠仍用同一对图标，行内不再用 |

条目名由 `<button>` 改为静态 `<span>`：它不再展开任何东西；点击入口统一为操作列的「管理」按钮（D1 保证唯一入口）。名称可点击会形成第二个入口，破坏「单一入口」的可预期性（X3）。

---

## 5 管理弹窗

### 5.1 结构

```
┌─ Modal（title = 条目本地化名称，width 520）────┐
│ 详情区   标识 / 所在位置 / 统计来源 / 时间范围  │
│          统计时刻（0 或 1）/ 可清理 / 清理规则   │
│          口径 chip 序列（0–2）/ 补充说明（0 或 1）│
│ 操作区   打开所在位置（0 或 1）  清理（0 或 1）  │
│ 说明区   清理不可用原因 / 无清理入口原因（0 或 1）│
└──────────────────────────────────────────┘
```

详情区每一行都是「标签 + 值」两段式（`EntryDetailItem.label` 为 `string`，不允许 `null`），标签列宽固定 84px：无标签裸值会让「AttachmentStore」这类字符串无法判断是统计来源还是所在位置。详情行与 `entryDetailView` 一一对应，顺序即实现顺序（标识 → 所在位置 → 统计来源 → 时间范围 → 统计时刻 → 可清理 → 清理规则），口径 chip 与补充说明跟在网格之后。

分区内容全部来自 `EntryManageView`（§7），组件不做任何判据。

### 5.2 详情复用

弹窗内的标识 / 状态 / 规则 / 说明区直接渲染 `entryDetailView(entry)` 的产物（`EntryDetail` 组件）：`items`、`chips`、`note` 三项已覆盖 §5.1 中除操作区以外的全部内容。弹窗不新增详情字段，避免两套详情口径。

### 5.3 操作区

| 操作 | 渲染条件 | 状态 | 点击行为 |
|---|---|---|---|
| 打开所在位置 | `view.canOpenDir === true` | `loading = openingKeys.has(key)` | `onOpenDir(key)` |
| 清理 | `view.cleanup.kind === "button"` | `disabled = cleanup.disabled \|\| cleanupBusy`；`danger`；`strongConfirm` 时带 `SafetyOutlined` | `onCleanup(key, action)` |
| 原因说明 | `view.cleanup.kind === "none"` 且 `view.cleanupHint !== null` | 纯文本，`storage-entry-manage-hint` | 无 |
| 不可用原因 | `view.cleanup.kind === "button"` 且 `view.cleanup.reason !== null` | 纯文本，`storage-entry-manage-hint` | 无 |

`cleanup.disabled === true` 时，原因不再走 tooltip（D5），而是紧贴操作区下方渲染 `cleanup.reason`：该字段只装原因本身（`reasonText` 或后端 `note`），不再拼接动作前缀——按钮的语义已由「清理」二字与 `danger` 表达，再写「删除孤儿文件 · 无可删除项」是同义重复。

`canOpenDir === false` 时不渲染打开按钮，也不渲染「不可打开」说明：单文件条目（`assistant.db` / `config.json`）打开其所在目录等价于打开配置根，语义上不成立（I81 D4），静默不提供比解释「为什么没有」更清晰。

操作区与详情区之间用一条 `--color-border-secondary` 分隔线切开，说明文字用 `--color-fill-quaternary` 底色的小块承载：三者是「看什么 / 做什么 / 为什么不能做」，靠间距与底色分层，不靠字号堆叠。

### 5.4 焦点与关闭

| 项 | 规则 |
|---|---|
| 焦点回还 | 打开前记录触发元素，关闭后 `focus()` 回原处（D13） |
| 关闭方式 | 关闭按钮 / 点击遮罩 / `Esc` 三者等价（无执行中态，均可关） |
| 执行中 | 弹窗内无长任务；打开目录的等待态由按钮 `loading` 表达，不锁弹窗 |
| 弹窗期间列表刷新 | 不做特殊处理：打开目录不触发快照刷新（I81 INV5）；清理串行时弹窗已先关（D6） |

---

## 6 与清理确认弹窗的关系

串行（D6）：

```
点「清理」→ 关闭管理弹窗 → useCleanup.requestCleanup → CleanupDialog 打开
          → 确认 / 取消 → （不回管理弹窗）列表刷新
```

| 拒绝的替代方案 | 理由 |
|---|---|
| 嵌套 Modal（管理弹窗不关，确认弹窗叠上） | 双层遮罩、`Esc` 归属、焦点回还三层叠加，`CleanupDialog` 的 `triggerRef` 会指向将被遮挡的按钮；强确认输入在两层弹窗中视觉压迫过重 |
| 弹窗内联确认（同一 Modal 切换为确认态） | 需要重写 `cleanupFlow` 的状态机与 `CleanupDialog` 的布局，属 C4 禁止的双实现 |
| 清理后自动回到管理弹窗 | 清理会改变条目占用与可清理量，回到一个刚失效的弹窗会让用户误读旧数字；且 `onFinished` 已触发列表刷新 |

---

## 7 视图模型

### 7.1 行视图收缩

```ts
interface EntryRowView {
  key: string;
  name: string;
  sizeText: string;
  countText: string | null;
  availabilityBadge: EntryAvailabilityBadge | null;
  policyChips: string[];
}
```

删除 `cleanup` 与 `canOpenDir`（R0 曾加入后者供操作列使用，R3 后操作列不再需要）。

### 7.2 弹窗视图

```ts
interface EntryManageView {
  key: string;
  name: string;
  detail: EntryDetailView;
  canOpenDir: boolean;
  cleanup: CleanupActionView;
  cleanupHint: string | null;
}

export function entryManageView(entry: StorageEntryDto): EntryManageView;
```

| 字段 | 来源 |
|---|---|
| `detail` | `entryDetailView(entry)`，原样复用 |
| `canOpenDir` | `entry.canOpenDir` 透传 |
| `cleanup` | `cleanupView(entry)`，沿用 R0 的决策顺序 |
| `cleanupHint` | `cleanup.kind === "none"` 且 `action !== "none"` 时给出原因（`ownerManaged` → `eligibilityText("ownerManaged")`）；其余为 `null` |

`cleanupView` 的决策顺序（R0 已落地，R3 不变）：

| 顺序 | 条件 | 输出 |
|---|---|---|
| 1 | `action === "none"` | `none`（同时 `eligible` 时告警，属后端数据矛盾） |
| 2 | `eligibility === "ownerManaged"` | `none`（D8） |
| 3 | `eligibility === "eligible"` | 按钮，可用 |
| 4 | 其余（`notEligible` / `locked` / `notImplemented`） | 按钮，禁用；原因进 `reason` 字段（弹窗按 D5 内联渲染） |

`CleanupActionView` 保持 R0 收敛后的两变体（`button` / `none`），删除 `text` 变体（类型系统强制 `EntryTable` 无残留分支）：

```ts
type CleanupActionView =
  | {
      kind: "button";
      disabled: boolean;
      strongConfirm: boolean;
      reason: string | null;
    }
  | { kind: "none" };
```

`reason` 仅在 `disabled === true` 时有值，取值顺序为「`notImplemented` 且后端给了 `note`」→ `reasonText(reason)` → `eligibilityText(eligibility)` 兜底；只装原因，不含动作名（R4 / OQ6）。字段名用 `reason` 而非 `tooltip`：承载方式已从悬停改为内联文字（D5），名字要跟落点一致。`note` 一旦被按钮原因占用，`entryManageView` 置 `detail.note = null`，同一句话不在「按钮下方」与「补充说明」两处重复（T3 不跨层复述，INV9）。

---

## 8 词表

| 键 | 改动 | 新文案（zh-CN / en-US） |
|---|---|---|
| `entries.manage_button` | **新增**（R3） | 管理 / Manage |
| `entries.manage_dialog.close` | **不引入**（Modal 用默认关闭按钮，无需自定义文案） | — |
| `entries.eligibility.auto_managed` | **删除**（两语言同步，R1） | — |
| `entries.eligibility.ownerManaged` | 保留，为该语义唯一键（R4 改口径） | 由所属模块自动管理 / Managed by its module |
| `entries.policy.source.owner` | 改文案，消除与 `ownerManaged` 撞词（D9 / R4） | 所属模块自持规则（不可配置） / Owned by its module (not configurable) |
| `entries.policy.auto_active` | 改文案为状态词（D10，R1） | 自动清理已开启 / Automatic cleanup on |
| `entries.reason.externalOwner` | 与 `ownerManaged` 同口径（R4） | 由所属模块自动管理 / Managed by its module |
| `entries.hint` | 补「管理」按钮的职责，一句话说清两个按钮的分工（R4） | 见下文 |
| `entries.provided_by` | **删除**：语义已由详情行标签 `facts.owner` 承载（R4） | — |
| `entries.facts.key` / `owner` / `time_range` / `cleanup_rule` | **新增**标签（R4） | 标识 / 统计来源 / 时间范围 / 清理规则；Key / Measured by / Time range / Cleanup rule |
| `entries.facts.observed_at` / `reclaimable` | 改为**纯标签**，时间与数值移入值列（R4） | 统计时刻 / 可清理；Measured at / Cleanable |
| `entries.facts.reclaimable_value` | **新增**值模板（R4） | `{{count}} 项 / {{size}}`；`{{count}} items / {{size}}` |
| `entries.policy.retention_disabled` | 改语义（R5）：`retentionDays === 0` 表示不设期限，与「自动清理是否生效」正交 | 不设保留期限 / No retention limit |
| `entries.action.none` | 改文案（R5）：动作「无」不等于资格「不可清理」 | 无清理动作 / No cleanup action |
| `entries.reason.noReclaimApi` | 统一前缀（R5）：与 `eligibility.notImplemented` 同为「暂不支持」 | 暂不支持一键清理 / One-click cleanup not supported yet |
| `entries.reason.policyDisabled` 与 `cleanup.error_code.policyDisabled` | 同值（R5）：同一事实（规则关闭）在「不可清理原因」与「失败原因」两处口径一致 | 自动清理已关闭 / Automatic cleanup is off |
| `entries.attachment_orphans` | **删除**（R5）：无代码消费，且与 `hint` / `attachments.hint` 重复 | — |

R1 落地前三项（删键 + 两处改文案）；R3 新增 `manage_button`；R4 完成标签化与去重；R5 完成全局一致性（后五行）。

文案口径四条（R4 起作为改文案的判据）：

| # | 口径 | 反例 |
|---|---|---|
| T1 | 同一语义只有一个键：`ownerManaged` 与 `reason.externalOwner` 允许同值（同一结论的两个出现位置），但不得出现第三个同义键 | `provided_by`（「由 X 统计」与标签 `owner` 重复） |
| T2 | 标签只写名词短语，值只写数据：标签不内嵌数值或时间 | 旧 `observed_at` = 「统计于 {{time}}」、旧 `reclaimable` = 「可清理 {{count}} 项 / {{size}}」 |
| T3 | 不跨层复述：规则来源（`policy.source`）不复述能否手动执行（`eligibility`），状态（`auto_active`）不复述动作 | `ownerManaged` 旧文案「由系统自动管理」与 `policy.source.owner` 撞词 |
| T4 | 不同维度不得同值：动作、资格、规则来源、状态四层的文案互不相等，同一事实在「原因」与「错误码」两处必须同值 | 旧 `retention_disabled`「自动清理已关闭」与 `auto_active`「自动清理已开启」同屏矛盾；旧 `action.none`「不可清理」与 `eligibility.notEligible` 撞词 |

改后 `logs` 行读作「固定规则 · 最多保留 3 份 · 自动清理已开启」，弹窗内显示「由所属模块自动管理」+ 打开按钮；`tool-index` 行读作「所属模块自持规则（不可配置）」，弹窗内显示可点的「清理」按钮——两处均不再自相矛盾。

顶部提示读作「每一项占用都由负责它的模块统计。点击【管理】可查看详情、打开所在目录或清理；【清理】只删除这一项里可以安全移除的文件。要删除具体附件，请在上方【附件明细】中勾选」，一句话覆盖两个按钮的分工与「具体附件不走这里」的边界。

---

## 9 不变量

| # | 不变量 | 门禁 |
|---|---|---|
| INV1 | 操作列恒渲染且仅渲染一个「管理」按钮，无第二个控件、无破折号、无纯文本 | V1 |
| INV2 | 表格行不含行内展开区域，不含 `aria-expanded` / `aria-controls` | V2 |
| INV3 | 弹窗内清理按钮出现 ⇒ `action !== "none"` 且 `eligibility !== "ownerManaged"`；反之为原因说明 | V3 |
| INV4 | 不存在两个文案键表达同一语义：`policy.source.owner` 与 `eligibility.ownerManaged` 文案不同；`auto_managed` 键不存在 | V6 |
| INV5 | 弹窗组件不读 `entry.reclaim` / `entry.canOpenDir`（判据只在 `entryManageView`） | V4 |
| INV6 | 打开目录按钮出现 ⇒ `canOpenDir === true`；`canOpenDir === false` ⇒ 不渲染也不禁用 | V5 |
| INV7 | 详情每一行都是「标签 + 值」：`EntryDetailItem.label` 类型为 `string`（无 `null` 分支），标签不内嵌数值或时间 | V11 |
| INV8 | 不同维度文案互不相等：`retention_disabled` ≠ `auto_active`、`action.none` ≠ `eligibility.notEligible`；`reason.policyDisabled` = `error_code.policyDisabled` | V12 |
| INV9 | 同一句 `note` 在弹窗内最多出现一次：被 `cleanup.reason` 占用时 `detail.note === null`；未被占用时 `detail.note === note` | V13 |

---

## 10 拒绝方案

| # | 方案 | 拒绝理由 |
|---|---|---|
| X1 | 保留破折号，为「无任何可展示内容」的行兜底 | 不存在这样的行（每行至少有大小区与规则）；不可达分支即死代码，且需要一条不存在的判据 |
| X2 | 管理弹窗与确认弹窗嵌套 / 内联确认 | §6 三条理由（遮罩叠加、焦点回还、状态机重写） |
| X3 | 条目名保留为可点击入口（第二入口） | 破坏「操作列唯一入口」的可预期性；且名称按钮的 `aria-expanded` 语义随行内展开一并消失，改为 `aria-haspopup="dialog"` 仍形成两个等价入口 |
| X4 | 弹窗内把不可用的清理按钮改为禁用 + tooltip | 触屏与键盘不可达；弹窗空间充足，内联文字更稳（D5） |
| X5 | 把 `canOpenDir` / `cleanup` 留在 `EntryRowView` 供弹窗复用 | 行视图与弹窗视图职责不同：行视图只服务表格四列，弹窗视图服务详情 + 操作；共用一个模型会让表格被迫承载弹窗字段（当前正是缺口 3 的形态） |

---

## 11 实施批次

| 批次 | 内容 | 状态 |
|---|---|---|
| R0 | `cleanupView` 删 `text` 变体、`ownerManaged` → `none`；`EntryRowView` 增 `canOpenDir`；`EntryTable` 删 `text` 分支、`renderOpenDir` 改读行视图；`storage.css` 删 `.storage-entry-owner` | 已完成 |
| R1 | 两份 locale：删 `auto_managed`、改 `policy.source.owner`、改 `policy.auto_active` | 已完成 |
| R2 | `entryView.test.ts`（`ownerManaged` → `none`、`canOpenDir` 透传）、`lexicon.test.ts`（不撞词断言）、`entryOpenDir.test.ts`（`row.canOpenDir`） | 已完成 |
| R3a | `entryView.ts`：`EntryRowView` 删 `cleanup` / `canOpenDir`；新增 `EntryManageView` 与 `entryManageView()` | 已完成 |
| R3b | 新增 `EntryManageDialog.tsx`（复用 `EntryDetail`）；`entryColumns.ts` 列宽收回；`storage.css` 删 `.storage-entry-actions` / `.storage-entry-dash`，增 `.storage-entry-manage-hint` | 已完成 |
| R3c | `EntryTable.tsx`：删 `renderActions` / `renderCleanup` / `renderOpenDir` / 行内展开；操作列恒渲染管理按钮；`EntryBlock.tsx` 接 `EntryManageDialog`；两份 locale 增 `manage_button`；新增 `entryManageDialog.test.ts`，改 `entryView.test.ts` / `entryOpenDir.test.ts` | 已完成 |
| R4 | 展示与文案打磨：`EntryManageDialog` 详情为首块、操作区加分隔线、按钮补图标、说明文字改小块承载；`EntryDetailItem.label` 收窄为 `string`（详情行全标签化）；`CleanupActionView.tooltip` → `reason`（去掉动作前缀拼接）；两份 locale 删 `provided_by`、改 `hint` / `ownerManaged` / `source.owner` / `reason.externalOwner`、增标签键与 `reclaimable_value`；`storage.css` 详情单列、标签定宽 84px | 已完成 |
| R5 | 全局提示文案一致性：`policy.retention_disabled` 改「不设保留期限」（原「自动清理已关闭」与 `auto_active` 自相矛盾）；`action.none` 改「无清理动作」（原「不可清理」与 `eligibility.notEligible` 撞词）；`error_code.policyDisabled` 与 `reason.policyDisabled` 统一为「自动清理已关闭」；`reason.noReclaimApi` 改「暂不支持一键清理」与资格结论同前缀；删无用键 `attachment_orphans`；`hint` 统一用「点击【管理】」；`entryManageView` 在 `note` 被按钮原因占用时清空 `detail.note`（同一句不在弹窗内重复，INV9） | 已完成 |

R3a → R3b → R3c 顺序不可颠倒：R3a 删字段会让 R3c 之前的 `EntryTable` 编译失败，因此三者必须在同一提交内完成；拆分的意义是审阅边界，不是独立合入。

---

## 12 验收判据

| # | 判据 | 落点 |
|---|---|---|
| V1 | 操作列恒渲染单个管理按钮；源码中无 `renderActions` / `renderCleanup` / `renderOpenDir` / `storage-entry-dash` | `entryManageDialog.test.ts`（源码结构） |
| V2 | `EntryTable.tsx` 无 `aria-expanded` / `aria-controls` / `detailDomId` / `expandedKey` | 同上 |
| V3 | `ownerManaged` 与 `action === "none"` 的 `cleanup.kind === "none"` 且 `cleanupHint` 非空（前者）；`notEligible` / `locked` / `notImplemented` 仍为禁用按钮 | `entryView.test.ts` |
| V4 | `EntryManageDialog.tsx` 不出现 `entry.reclaim` 与 `entry.canOpenDir` | `entryManageDialog.test.ts` |
| V5 | 打开按钮渲染以 `view.canOpenDir` 为条件，无 disabled 兜底 | 同上 |
| V6 | `policy.source.owner` 与 `eligibility.ownerManaged` 的 zh / en 文案均不同；`auto_managed` 键不存在 | `lexicon.test.ts`（已落地） |
| V7 | `auto_active` 的 zh 文案含状态词且不与另外两键同值 | `lexicon.test.ts`（已落地） |
| V8 | 弹窗焦点回还：打开前记录、关闭后 `focus()` | `entryManageDialog.test.ts`（源码结构：存在 `triggerRef` 与 `focus()`） |
| V9 | `manage_button` 在 zh-CN 与 en-US 都存在 | 同上 |
| V10 | 门禁全绿：`npm run typecheck`、`npm test`、`npm run lint:fix` | 命令 |
| V11 | 详情行 `label` 全非空；`cleanup.reason` 为纯原因（不含 `action` 前缀 ` · `）；`provided_by` 键在两语言均不存在 | `entryView.test.ts`（`label` 非空、`reason` 等值）、`lexicon.test.ts`（键不存在） |
| V12 | 维度间文案互不相等（T4 四条），`attachment_orphans` 键不存在，`hint` 用「点击【管理】」 | `lexicon.test.ts` |
| V13 | `notImplemented` 且带 `note` 时 `cleanup.reason === note` 且 `detail.note === null`；`note` 未被按钮占用时 `detail.note === note` | `entryView.test.ts` |

---

## 13 已决问题

| # | 问题 | 结论 |
|---|---|---|
| OQ1 | `ownerManaged` 是否保留禁用按钮？ | 否。它表达「永远不由用户执行」，与 `locked`（「此刻不可执行」）不同 |
| OQ2 | 是否把操作列重构为动作数组？ | 否，已被管理弹窗取代；入口只有一个，数组模型无收益（X5） |
| OQ3 | `eligibility.ownerManaged` 收敛后无人作为「操作列文案」消费，是否删键？ | 不删。它成为弹窗内原因说明的唯一文案来源（`cleanupHint`） |
| OQ4 | 破折号是否保留？ | 否，不可达（X1）。若未来出现「连详情都无」的条目，再按新判据引入 |
| OQ5 | 详情行是否保留无标签的裸值？ | 否。裸值只能靠上下文猜语义（`AttachmentStore` 既可能是来源也可能是位置）；标签定宽 84px 保证值列左对齐（INV7） |
| OQ6 | 不可用原因是否保留「动作名 · 原因」两段？ | 否。按钮文案 + `danger` 已表达动作，原因段重复动作名属同义重复；`reason` 只装原因（§5.3） |