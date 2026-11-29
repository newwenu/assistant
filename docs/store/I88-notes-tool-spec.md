# I88 — 便签工具规格

| 项 | 值 |
|---|---|
| 状态 | 设计规格（待实施） |
| 日期 | 2026-11-29 |
| 类型 | 前端工具 + 工具自治存储 + mini 适配 + 验收 |
| 依据 | [I27-tool-data-store-spec](./I27-tool-data-store-spec.md)（存储目录、五命令、限额、错误前缀）、[feature-gating-spec](./feature-gating-spec.md)（`R18`：纯前端工具不占 cargo feature）、[dom-identifier-spec](./dom-identifier-spec.md)、[tasklist-writing-spec](./tasklist-writing-spec.md)、[CODE-SPLIT-PRINCIPLE](../principle/CODE-SPLIT-PRINCIPLE.md) |
| 关联 | CLOCK-NOTES-REFERENCE-ANALYSIS（已归档）、I26-mini-mode-clock-spec（已归档）（便签的存储选型、mini 结论、防抖与软删均在这两份里定过）、参考项目 `references/6-productivity/notes`（列表行信息层次、分区底色、上下文菜单与快捷键取舍的来源）、[ARCHITECTURE](../ARCHITECTURE.md) |
| 一句话 | 便签是**核心工具**（非特性），数据全部落在 `<tool-data>/notes/` 的**定长分片文件**里，前端只经 I27 的五个命令读写；不做数据库、不做索引、不做富文本、不做悬浮窗 |

历史文档给的是结论不是设计：本文只做三件事——把结论**落到可执行的布局与接口**、把与 I27 口径冲突的三处（SQLite 表、`excerpt` 列、feature 门控）**明确改写**、把「数据不丢」拆成可断言的不变量与验收。

---

## 0. 判定

| 编号 | 判定 | 依据 |
|---|---|---|
| D1 | 便签是 **core 工具**，落 `src/tools/notes/`，不建 `src/features/notes/`、不动 `config/features.json` 与 `config/presets.json` | feature-gating-spec `R18`；便签无 Rust 侧依赖、无独占 crate，做成 feature 只会让 slim 构建丢功能 |
| D2 | 便签**唯一**的磁盘入口是 I27 的五个命令（`tool_data_list` / `read` / `write` / `delete` / `clear`），不新增 Rust 命令、不新增 DTO、不产生 `contract:gen` 产物 | I27 D3「应用不镜像工具数据结构」；D2 让本次改动零契约风险 |
| D3 | 文件格式由工具自决：**定长分片 JSON**（`notes-01.json` … `notes-62.json`）+ `prefs.json`，后端不解析 | I27 D2 |
| D4 | 容量由**结构上界**保证，不靠「满了再扩容」：单条序列化 ≤ 8 KiB、每片 24 条、62 片 | 定长容量才能让「条目永不跨片迁移」成立（INV3），也才能让每片字节数在编译期可证小于 I27 的 256 KiB（INV4） |
| D5 | **写盘成功才算保存**；草稿改动进 800ms 防抖，防抖计时器与写队列都在**模块级**（store 内），不在 React 生命周期内 | I26 已定 800ms；计时器放组件里会在 remount 时丢待写状态，直接违反 INV7 |
| D6 | 草稿槽位**全局唯一**：同一时刻只有一个便签处于草稿态，切换前必须 flush 成功，失败则不切换 | 便签是原始不可重建数据（已归档分析的核心结论），多草稿等于多份未落盘数据 |
| D7 | 列表选中、草稿、搜索词、当前视图、回收站展开**全部外置到工具 store**，组件重建（含 mini 切换、离开再进入）不丢 | 与 D6 同源：状态丢失 = 用户数据丢失的近似体验 |
| D8 | 列表行只渲染 `title` / `excerpt` / 时间，**不渲染全文**；`excerpt` 由前端从全文派生，不落盘 | 1488 条 × 8 KiB 全文渲染会卡死列表；落 `excerpt` 会让同一事实存两份（违反 I27 D3 的「不镜像」精神） |
| D9 | 软删 + 回收站；不自动清理、不设保留期；回收站条目**计入分片容量** | 便签是用户原始数据，自动清理是静默数据删除；容量计入才能让「存储已满」的解释自洽 |
| D10 | 布局档位按**容器宽**判定（`ResizeObserver`），不读窗口 mode；但 compact 阈值用便签自有常量 `NOTES_COMPACT_BREAKPOINT = 600`，**不复用** `MINI_DENSITY_BREAKPOINT`(320)。mini 形态由 `miniFriendly: true` 经 `resolveNavigateMode` 放行 | 320 是 timekeeper 单列布局的阈值；便签是「列表 240 + 编辑」双栏，容器 336px 时双栏只剩 80px 编辑区，必须更早降级（§7.2/§7.3） |
| D11 | v1 只做**纯文本**：不做 Markdown 渲染、不做富文本、不做标签、不做提醒、不做附件 | 每一项都要额外的存储与迁移设计；纯文本已覆盖便签的原始用途 |
| D12 | 分类 `productivity` 由 keywords 自动推断，`meta.ts` 不写 `category` | `defineTool` 的 `category?: never`；keywords 需全部命中 `CATEGORY_SIGNATURES.productivity` 且不命中其它域 |
| D13 | 损坏分片**只跳过、不重写、不删除**，并在 UI 常驻提示；解析失败的条目不计入内存 | I27 §7.2 对 `prefs.json` 同款处理；静默删除用户数据是最坏失败 |
| D14 | 不做搜索索引，不做 FTS：全量在内存后做子串过滤 | 上界 1488 条、12 MiB，子串过滤在毫秒级；索引文件会引入第二份真源 |
| D15 | 便签在 **slim 构建**（`config/presets.json` 的 `slim`，零特性）下必须可用 | core 工具无条件随包，D1 的直接推论 |
| D16 | 文案全部走 `tools.notes.*`；DOM 标识按 dom-identifier-spec（`data-note-id` 身份、`data-selected` / `data-view` / `data-empty` 状态、`data-notes-list` / `data-notes-editor` 标记） | 既有规范 |
| D17 | 编辑器滚动位置**只存内存**（`NotesState.scrollTops`），**不进 `NoteEntry`、不落分片、不落 `prefs.json`**；重启后从顶部开始 | 滚动位置是视图状态不是用户数据（与 I27 D3「不镜像」同源）；落盘会让同一条便签在不同窗口宽度/字号下打开时跳变（参考项目 notes 存 `scrollbar_position` 即有此问题）；同时避免为一个纯 UI 量引入数据格式版本迁移 |

---

## 1. 现状基线

实施前必须成立的事实，实施后除本规格列明的改动外不得变化。

| 编号 | 事实 | 位置 |
|---|---|---|
| N1 | 核心工具由 `import.meta.glob` 从 `src/tools/*/meta.ts` 自动收集；`id` 必须等于目录名；`meta.ts` 必须默认导出 `defineTool(...)` | `src/tools/framework/registry.ts`、`scripts/check-tool-registry.mjs` |
| N2 | 排序键 `(order ?? MAX, id)`；现有 order：`hash-text` 10 … `cron-parser` 120、`timekeeper` 130、`text-diff` 140 … `fs-link` 230、`serial-debug` 240 | 各 `meta.ts` |
| N3 | 顺序快照测试固定了关闭态 22 个、开启态 24 个工具，且 `CORE_ORDER` / `ALL_ORDER` 逐项比对 | `src/features/__tests__/toolRegistryOrder.test.ts` |
| N4 | 分类回归测试逐工具比对 `EXPECTED_CATEGORIES`，`timekeeper` 单独断言 productivity | `src/tools/__tests__/categories.test.ts` |
| N5 | `productivity` 签名词含 `note` / `notes` / `memo` / `scratchpad` / `sticky` / `todo` / `checklist` / `journal` / `diary`；打分是**精确匹配**，非子串 | `src/tools/framework/categories.ts` |
| N6 | `defineTool` 按 keywords 自动分类，`isNew` = `createdAt` 在两周内 | `src/tools/framework/defineTool.ts` |
| N7 | `ToolPage` 按 `widthMode` 给最大宽度（`wide` = 960px），按 `miniFriendly` 决定窄容器可用性 | `src/tools/ui/ToolPage.tsx`、`src/config/constants.ts` |
| N8 | 已有 `PersistQueue`（串行 `Promise` 队列）可复用，settings / chat / history 均用它保证写序 | `src/utils/persistQueue.ts` |
| N9 | `crypto.randomUUID()` 在本 webview 可用（orchestration 已在用） | `src/features/orchestration/RunPanel.tsx` |
| N10 | I27 限额：单文件 256 KiB、单工具 64 文件；文件名 `[A-Za-z0-9._-]`、≤64 字符、不以 `.` 开头；错误前缀 `invalid` / `too_large` / `too_many` / `io` | I27 §5 |
| N11 | `npm run check` 含 registry / i18n 五道 / contract；`i18n:index` 是生成步骤，`--check` 是门禁 | `scripts/check.mjs` |
| N12 | 工具文案按 `tools.<tool_id>.<snake_key>` 组织，一个工具的全部文案在同一个对象内 | `src/i18n/locales/zh-CN/tools.json` |
| N13 | mini 形态放行由 `resolveNavigateMode` 决定：`/` 恒可 mini，`/tools/<id>` 仅当该工具 `miniFriendly === true` 时返回 `mini`，否则 `normal`；`navigateInCurrentMode` 会在需要时先展开窗口 | `src/tools/framework/miniNavigate.ts`、`src/tools/__tests__/miniNavigate.test.ts` |
| N14 | `MainLayout` 的标题栏切换按钮：目标路由 `resolveNavigateMode` 非 `mini` 时弹 `mini.page_unsupported` 并拒绝切换 | `src/layouts/MainLayout.tsx` |
| N15 | mini 窗口 280×420（`MINI_WINDOW_WIDTH` / `MINI_WINDOW_HEIGHT`），normal 窗口最小宽 300；`ToolPage` 在 mini 下 padding `8px 12px`、隐藏描述与收藏、保留返回箭头（→ `/`） | `src/config/constants.ts`、`src-tauri/crates/assistant-config/src/constant.rs`、`src/tools/ui/ToolPage.tsx` |
| N16 | `MiniToolBox` 列**全部**工具（不按 `miniFriendly` 过滤），点击统一走 `openTool` → `navigateInCurrentMode` | `src/tools/ui/MiniToolBox.tsx` |
| N17 | 已有相对时间格式化 `formatRelativeTime`（`common.time.just_now` / `minutes_ago` / `hours_ago` / `yesterday` / 本地日期），vault 与 history 均在使用；便签的行内时间与编辑器头直接复用，不自造日期阶梯 | `src/utils/formatRelativeTime.ts` |

---

## 2. 对历史结论的三处改写

已归档文档的结论在存储细节上与 I27 冲突，以本文为准，不再回头改归档文档。

| 编号 | 历史结论 | 本文口径 | 理由 |
|---|---|---|---|
| C1 | 便签表 `note_entries(id, title, excerpt, body, ...)` 落 SQLite | 无表、无 SQL：分片 JSON 文件 | I27 D5 已否决工具自带数据库；工具数据走 `tool-data` |
| C2 | `excerpt` 作为列参与 SQL 排序/搜索 | `excerpt` 是**前端派生**，不落盘；排序与搜索在内存 | 派生字段落盘 = 双真源；全文已在内存，没必要下推 |
| C3 | 便签作为可选特性（`src/features/notes`） | core 工具（D1） | 无 Rust 依赖、无独占 crate，feature 门控只会让 slim 构建缺功能 |

保留不变的历史结论：`miniFriendly: true`、`widthMode: "wide"`、800ms 自动保存、软删 + 回收站、不做独立悬浮窗口、不做多窗口同步。

---

## 3. 边界

### 3.1 与 I27 的分工

| 事项 | I27 负责 | 便签负责 |
|---|---|---|
| 目录 | `<data>/tool-data/notes/` 的创建与登记（`E20`） | 不创建目录、不拼路径 |
| 读写 | 原子替换、256 KiB / 64 文件限额、错误码 | 只决定「写哪个文件、写什么内容」 |
| 校验 | `toolId` / `name` 白名单 | 文件名固定形态，天然合规 |
| 观测 | `E20` 的 `stats_mode: Inline` | 不新增目录、不新增统计 |

### 3.2 与相邻工具的分工

| 工具 | 数据性质 | 存储 |
|---|---|---|
| 串口调试 | 可重建（历史片段只是方便） | `tool-data` + 有损上限 |
| 计时器 | 可重建（会话状态） | `tool-data` / 内存 |
| **便签** | **不可重建（用户原创内容）** | `tool-data` + 无损上界 + 软删 |

便签因此比其它工具多三条硬要求：写失败必须可见且可重试（D5）、切走必须先落盘（D6）、删除必须可撤销（D9）。

### 3.3 明确不做

见 §10 `X`。

---

## 4. 数据模型

### 4.1 条目

```ts
interface NoteEntry {
  id: string;          // crypto.randomUUID()
  text: string;        // 全文，唯一内容真源
  color: NoteColor;    // "yellow" | "pink" | "blue" | "green" | "purple" | "gray"
  pinned: boolean;
  createdAt: number;   // ms
  updatedAt: number;   // ms，仅内容/颜色变化时更新（置顶不改）
  deletedAt: number | null; // ms，非 null = 在回收站
}
```

| 字段 | 写入时机 | 说明 |
|---|---|---|
| `id` | 新建时一次性 | 全局唯一，同时作为分片内定位键与 DOM `data-note-id` |
| `text` | 每次 flush | 空串在**从未落盘**时不写盘，已落盘的便签被清空则照写空串（§5.3） |
| `color` | 新建（取 prefs 默认）、用户改色 | 封闭集合，非枚举值回落 `yellow` |
| `pinned` | 用户置顶 | 不改 `updatedAt`（避免置顶把条目顶到列表首） |
| `createdAt` | 新建 | 不变 |
| `updatedAt` | 内容/颜色变化 | 排序键 |
| `deletedAt` | 软删 / 恢复 | 回收站排序键，软删不改 `updatedAt` |

`NoteEntry` **不含滚动位置**：该值只存 `NotesState.scrollTops`（D17），因此数据格式里没有它，也就不存在跨窗口宽度失真的问题。

派生（不落盘，每次渲染前由 `notesShard.ts` 计算）：

| 派生 | 规则 |
|---|---|
| `title` | 全文第一个非空行 `trim` 后取前 40 个 code point；无内容 → 文案 `tools.notes.untitled` |
| `excerpt` | 标题行之后**第一个非空行**折叠空白后取前 80 个 code point；该行不足 80 时用后续内容补齐；无后续内容 → 显示相对时间（§6.3） |
| `sortKey` | `pinned ? 0 : 1` → `sort === "updated" ? updatedAt : createdAt` 降序 → `id` 升序 |

### 4.2 分片布局

```
<data>/tool-data/notes/
  notes-01.json
  notes-02.json
  …
  notes-62.json
  prefs.json
```

```ts
interface ShardFile {
  version: 1;
  entries: NoteEntry[];
}
```

| 规则 | 值 |
|---|---|
| 文件名 | `notes-` + 两位零填充序号（`01`…`62`）+ `.json`；满足 I27 N10 白名单 |
| 序号范围 | 1..62，固定不增不减；**空分片保留文件**，不删除（INV12） |
| 每片条目上限 | 24 |
| 全库条目上限 | 62 × 24 = 1488 |
| 条目分配 | 新建时取**编号最小**的 `count < 24` 且未被标记损坏的分片（`count` 含回收站条目，D9）；条目写入后**永不迁移**（INV3） |
| 损坏分片 | 解析失败 / `version !== 1` / 含非法条目 → 整片跳过，记入 `blockedShards` 与 `corruptFiles`，不参与分配（D13） |

### 4.3 容量与限额推导

| 量 | 计算 | 值 |
|---|---|---|
| 单条序列化上限 | 常量 `NOTE_MAX_ENTRY_BYTES` | 8192 B |
| 单分片上界 | 24 × 8192 + 容器开销（`{"version":1,"entries":[` + `]}` + 23 个逗号 = 49 B） | ≤ 196 657 B（= 192 KiB + 49 B） |
| I27 单文件上限 | — | 256 KiB ✔ |
| 文件数 | 62 分片 + `prefs.json` | 63 ≤ 64 ✔ |
| 全库内容上界 | 62 × 196 657 | ≈ 11.6 MiB |
| 单条可见字符量 | 8 KiB 序列化约等于 | 中文 ~2.7k 字 / 英文 ~8k 字符 |

三个上限由常量与单测锁定（V6），运行期只需两处检查：单条字节超限（本地拒绝，不发 IPC）、无可用分片（`too_many` 提示）。

### 4.4 `prefs.json`

```ts
interface NotesPrefs {
  sort: "updated" | "created";
  color: NoteColor;
}
```

- 经 `defineToolStorage<NotesPrefs>("notes", "prefs.json", DEFAULTS, parse)` 读写（I27 §7.2），不手写 IO。
- `parse` 必须兜底：未知字段忽略、缺字段补默认、非法枚举回落 `yellow` / `updated`。
- 无 `version` 字段：prefs 是偏好不是数据，字段级兜底已足够；加版本号会与 `defineToolStorage` 的无版本写入产生不一致。
- 写失败**不阻塞编辑**：`sort` / `color` 的持久化失败只影响下次打开的默认值，进日志即可。

---

## 5. 读写流程

### 5.1 加载（`ensureLoaded`）

1. `status !== "idle" && status !== "error"` → 直接复用内存态（不重复读盘）。
2. `dirty` 为真 → 先 `flush()`；失败则中止加载，保留内存态并显示保存错误（不能为了刷新而丢草稿）。
3. 先 `tool_data_list("notes")` 拿到实际存在的文件列表（1 次 IPC），再并发 `read` **已存在的**分片 + `prefs.json`；`read` 返回 `null` 仍按不存在处理，不建文件。
4. 逐片解析：`version` 校验 → 条目字段校验（`id` 非空字符串、`text` 字符串、`color` 合法、时间为有限数字、`deletedAt` 为 `null` 或数字）→ 非法条目丢弃并计入 `corruptFiles`。
5. `id` 去重：后读到的重复 `id` 丢弃并记日志（分片被外部拷贝才会发生）。
6. 写入 `entries`、`shardOf`（`id → 分片序号`）、`blockedShards`、`corruptFiles`、`status = "ready"`。
7. `selectedId` 若仍在 `entries` 中则保留并重建 `draft`，否则置 `null`。

> 全量加载是 1 次 list + N 次 read（N = 实际存在的分片数，上界 62），不是 62 次盲读——I27 没有批量读命令，也不新增（D2）。上界 12 MiB 的耗时见 TBR4。

### 5.2 新建

1. 无可用分片（全部满或损坏）→ 直接提示 `tools.notes.storage_full` 并建议清空回收站，**不进入草稿态**（不留一个注定写不下的草稿）。
2. 若当前草稿 `dirty` → 先 `flush()`，失败则中止。
3. 分配分片序号 → 生成 `NoteEntry`（`text: ""`、`color: prefs.color`、`pinned: false`、`createdAt = updatedAt = now`），序号存 `draftShard`。
4. 进入草稿态，`dirty = true`，**不写盘**：空便签不该产生磁盘垃圾（§5.3）。

### 5.3 更新（`flush`）

`flush` 是唯一的草稿落盘入口，幂等。

1. 无草稿或 `dirty` 为假 → 立即返回。
2. `text` 为空（`trim()` 后为空）且 `shardOf[draft.id]` 不存在（从未落盘）→ 视为「放弃空便签」：丢弃草稿与 `draftShard`、`dirty = false`、不写盘。
3. `text` 为空但 `shardOf[draft.id]` 存在（用户把已保存的便签清空了）→ 照常写入空 `text`（用户可能正在重写，不能因清空而删数据）。
4. 序列化条目，`TextEncoder` 计字节；> `NOTE_MAX_ENTRY_BYTES` → 置 `saveError = too_large`，**保留草稿**，不发 IPC。
5. 取 `draftShard` 对应的分片条目数组：已在 `shardOf` 中则替换同 `id` 项，否则追加到末尾；序列化为 `ShardFile`，经 `PersistQueue` 串行执行 `tool_data_write("notes", "notes-NN.json", content)`。
6. 成功：更新内存 `entries` / `shardOf`（写入 `draft.id → draftShard`）、`dirty = false`、`saving = false`、清 `saveError`。
7. 失败：`dirty` 保持为真、草稿与 `draftShard` 保留、`saveError` 按 §5.6 映射；**不改内存 `entries`**（INV6）。

写的是**整片**而不是单条：I27 没有「部分更新」命令，整片重写是唯一的原子手段；单片上界 ≈ 192 KiB（196 657 B），写放大可接受（TBR3）。

### 5.4 列表操作

| 操作 | 目标非当前草稿 | 目标是当前草稿 |
|---|---|---|
| 置顶 / 改色 | 改条目 → 重写所在分片（同一 `PersistQueue`） | 改 `draft` → `dirty`，并入 800ms 防抖 |
| 软删 | `deletedAt = now` → 重写所在分片 | 先 `flush()`（失败则中止）→ 再软删 → 重写 |
| 恢复 | `deletedAt = null` 且 `updatedAt = now` → 重写所在分片；按默认排序落到首位（不还原原位置，语义简单可预期） | 同左（回收站条目不会是草稿） |
| 永久删除 | 从分片数组移除 → 重写 | 先丢弃草稿（不 flush，因为要删的就是它）→ 移除 → 重写 |
| 清空回收站 | 遍历含软删条目的分片，逐片重写；损坏分片跳过并在结果里报告跳过数 | 同左 |

- 重写后分片变空 → 写回 `{"version":1,"entries":[]}`，文件保留（INV12）。
- 列表操作失败 → toast + 不改内存（与 flush 同一失败口径）。

### 5.5 防抖与 flush 触发点

| 触发 | 时机 |
|---|---|
| 输入 | `TextArea` `onChange` → 800ms 无新输入 |
| 失焦 | `TextArea` `onBlur` |
| 切换便签 | 选中另一条之前 |
| 新建便签 | 新建之前 |
| 视图切换 | 单栏下 列表 ↔ 编辑 之前 |
| 删除当前便签 | 删除之前 |
| 页面隐藏 | `document.visibilitychange` → `hidden` |
| 组件卸载 | `useEffect` cleanup |
| 重新进入工具 | `ensureLoaded` 第 2 步 |
| 手动重试 | 错误条「重试」按钮 |

- 计时器与 `PersistQueue` 都是 **store 模块级单例**：组件重建不重置防抖、不丢待写任务（INV7）。
- 防抖期间 `saving` 不置真（还没发请求）；请求在飞时 `saving = true`，工具栏显示「保存中」。
- 失败后**不再自动重试**：便签是原始数据，静默重试会掩盖磁盘问题；错误条常驻直到用户重试或下一次 flush 成功。

### 5.6 错误映射

| 来源 | 展示 | 后续 |
|---|---|---|
| 本地单条超限 | `tools.notes.too_large` | 草稿保留，提示拆分或缩短 |
| `too_many` / 无可用分片 | `tools.notes.storage_full` | 建议清空回收站 |
| `invalid` | `tools.notes.save_failed` + 详情进日志 | 不应出现（文件名受控）；出现即代码缺陷 |
| `io` | `tools.notes.save_failed` | 「重试」按钮 |
| 加载整体失败 | `tools.notes.load_failed` | 「重试」= 再跑 `ensureLoaded` |
| 分片损坏 | `tools.notes.corrupt_files`（带文件名） | 只提示，不删文件；提供「重试」重读 |

---

## 6. 状态与组件

### 6.1 store

```ts
interface NotesState {
  status: "idle" | "loading" | "ready" | "error";
  entries: NoteEntry[];
  shardOf: Record<string, number>;
  blockedShards: number[];
  corruptFiles: string[];
  selectedId: string | null;
  draft: NoteEntry | null;
  draftShard: number | null;  // 新建时预分配，flush 成功后转入 shardOf
  scrollTops: Record<string, number>;  // id → 编辑器 scrollTop，仅内存（D17）
  dirty: boolean;
  saving: boolean;
  saveError: "too_large" | "storage_full" | "save_failed" | null;
  loadError: boolean;
  query: string;
  view: "list" | "editor";   // 仅单栏（compact）生效，双栏忽略
  trashOpen: boolean;
  sort: "updated" | "created";
}
```

- zustand 单 store，放 `src/tools/notes/notesStore.ts`（工具自治，不进 `src/stores`：便签状态没有跨工具消费者）。
- 不变式：`draft !== null` ⇒ `draft.id === selectedId` 且 `draftShard !== null`；`dirty === false` ⇒ 磁盘内容与 `draft` 一致。
- `scrollTops` 只在选中切换与编辑器滚动时更新，**不参与 `dirty` 判定**（滚动不触发写盘）；永久删除条目时删除对应键，避免无界增长。
- `compact`（是否单栏布局）**不进 store**：它是纯布局派生，由组件按容器宽计算。

### 6.2 组件与文件布局

| 文件 | 职责 |
|---|---|
| `meta.ts` | `defineTool`：id / order / name / description / icon / keywords / `createdAt` / `widthMode` / `miniFriendly` |
| `index.tsx` | 容器：`ResizeObserver` 求 `compact`（阈值 `NOTES_COMPACT_BREAKPOINT = 600`，模块内常量，不进 `src/config/constants.ts`）、挂载时 `ensureLoaded`、按 `compact` 与 `view` 渲染 |
| `NotesList.tsx` | 列表头（标题 + 计数）、搜索框、新建、排序切换、回收站开关、行列表（行内三行信息、置顶图标、搜索命中高亮）、空态 |
| `NotesEditor.tsx` | 头部元信息（`updatedAt`）、工具栏（颜色、置顶、删除、保存状态）、`TextArea`、错误条、滚动位置记录与恢复 |
| `notesStore.ts` | zustand store + `PersistQueue` + 防抖计时器 + 全部写动作 |
| `notesShard.ts` | 纯函数：分片命名/解析、分配、字节计数、`title`/`excerpt` 派生、排序 |
| `notes.service.ts` | 薄服务层：`loadAll` / `writeShard` / `readPrefs` / `writePrefs`，只包 `toolDataService` 与 `defineToolStorage` |
| `notes.module.css` | 全部样式 |
| `__tests__/notesShard.test.ts` | 纯函数单测 |
| `__tests__/notes.service.test.ts` | mock `toolDataService`：加载容错、写路径、错误映射 |
| `__tests__/notesStore.test.ts` | 假计时器：防抖、flush 失败保留、切换前 flush、卸载 flush、`scrollTops` 不触发写盘 |

`notesStore.ts` 不直接 `invoke`，`notes.service.ts` 不持有状态——分层与 I27 §7 的前端接入一致。

### 6.3 交互规则

| 场景 | 规则 |
|---|---|
| 搜索 | `trim()` 后大小写不敏感子串匹配 `title` / `excerpt` / 全文；同时作用于列表与回收站；无结果 → `tools.notes.no_match` |
| 搜索高亮 | 搜索词非空时，行内 `title` / `excerpt` 的命中片段加 `--color-primary-bg` 底色（纯 CSS 拼接，无新依赖）；编辑器内**不做**命中高亮（X16） |
| 行信息 | 行内固定三行：标题 1 行截断 → 时间 → 摘要最多 2 行截断；行高 64–72px（§7.4） |
| 行内时间 | 恒显示，统一 `formatRelativeTime`（复用 `src/utils/formatRelativeTime.ts`），不自造日期阶梯 |
| 置顶标记 | 置顶行右侧固定 pin 图标（`--color-text-tertiary`，选中时 `--color-primary`）：「排在最前」必须有可见凭据 |
| 列表头 | 标题 + 计数：`便签 · N` / `回收站 · N`（`tools.notes.name` / `trash_title` + `note_count`） |
| 编辑器头 | 顶部显示 `edited_at` + `updatedAt`（`formatRelativeTime`），与列表行时间同源 |
| 快捷键 | 仅工具内监听：`Ctrl/Cmd+N` 新建、`Ctrl/Cmd+F` 聚焦搜索（列表区 `keydown`，不做全局注册）；`Esc` 在搜索框内清空并退出搜索 |
| 排序 | 置顶恒在最前；`updated` / `created` 切换后写 prefs |
| 空态 | 列表空 → `tools.notes.empty_list`；编辑器无选中 → `tools.notes.empty_editor`；首次加载 → `tools.notes.loading`（加载完成前不渲染空态） |
| 删除 | 行内按钮（悬停 / 选中时显示）与编辑器工具栏都可用；删除后选中相邻条目（无则置 `null`） |
| 回收站 | 同一列表区切换，行内「恢复 / 永久删除」按钮常显；「清空回收站」需二次确认 |
| 保存状态 | 工具栏右侧：`保存中` / `已保存` / `保存失败`；失败时错误条常驻 |
| 损坏提示 | 顶部 `Alert`（`data-notes-corrupt`），列出文件名与数量 |
| 滚动位置 | 选中切换时把当前 `scrollTop` 写进 `scrollTops`，新选中条目挂载后恢复到记录值（无记录 → 顶部）；不触发写盘（D17） |

---

## 7. 布局

### 7.1 `meta.ts` 关键字段

```ts
export default defineTool({
  id: "notes",
  order: 135,            // timekeeper(130) 与 text-diff(140) 之间，唯一
  name: "tools.notes.name",
  description: "tools.notes.description",
  icon: FileTextOutlined,
  keywords: ["note", "notes", "memo", "scratchpad", "sticky", "todo", "checklist", "journal", "diary"],
  createdAt: new Date("2026-11-29"),
  widthMode: "wide",
  miniFriendly: true,
  component: lazyWithRecovery(() => import("./index")),
});
```

- keywords 全部命中 N5 的 productivity 签名词（9 分），与其它域零交集 → `classifyKeywords` 必得 `productivity`。
- `createdAt` 让 `isNew` 生效两周，与现有工具同款。

### 7.2 双栏（容器宽 > `NOTES_COMPACT_BREAKPOINT` = 600）

- 列表 240px 固定 + 编辑器 `1fr`，`gap: 16px`；`ToolPage` 的 `wide` 上限 960px 内不出现横向滚动。
- 阈值取 600 的依据：240 列表 + 16 间距 + 编辑器最小可写宽度约 340，三者之和；容器 600–960 是双栏有效区间。
- 列表与编辑器各自内部滚动；页面本身不产生纵向滚动条（面板高度上限 `62vh`，`min-height: 320px`，见 `notes.module.css` 与 TBR1）。
- 搜索框在列表顶部固定，行列表滚动时不动。

### 7.3 单栏（容器宽 ≤ `NOTES_COMPACT_BREAKPOINT`，含整个 mini 形态）

**何时进入**（两条独立路径，判定都落在容器宽上）：

| 路径 | 结果 |
|---|---|
| mini 形态：`MiniToolBox` 点便签 → `openTool` → `resolveNavigateMode("/tools/notes")` 因 `miniFriendly: true` 返回 `mini`，窗口不展开（N13/N16） | mini 窗口内容宽 280 − 24(padding) ≈ 256px ⇒ 单栏 |
| normal 形态：窗口缩到最小 300px（内容 ≈ 236px）或容器被压窄 | 单栏 |
| normal 便签页点标题栏「切到 mini」 | 允许（`resolveNavigateMode` 为 `mini`），不弹 `mini.page_unsupported`（N14） |

**布局规则**：

- 单栏同一位置渲染列表或编辑器，`view` 存 store，离开再进入保持上次视图（D7）。
- 视图切换控件放在**工具自己的工具栏内**（`data-notes-view-toggle`），不复用、不遮挡 `ToolPage` 已有的返回箭头与标题：mini 下 `ToolPage` 的箭头回启动器 `/`，工具内切换只在本工具的列表/编辑器之间移动，二者语义不同（N15）。
- 切换前 flush（§5.5）；flush 失败则不切换并保留错误条。
- 单栏下不设 `62vh` 高度上限，随内容增长，由外层页面滚动（mini 窗口本身只有 420 高）。

### 7.4 视觉

| 项 | 规则 |
|---|---|
| 六色 | `yellow` / `pink` / `blue` / `green` / `purple` / `gray`，CSS 变量 `--note-bg-<color>` |
| 暗色适配 | 暗色主题下用 `color-mix(in srgb, var(--note-bg-<color>) 18%, var(--color-bg-container))`，避免写死两套色值 |
| 分区底色 | 列表区 `--color-bg-sidebar`，编辑器区 `--color-bg-elevated`；两区之间不画分隔线，靠底色分区（与参考项目「零宽分隔条 + 底色区分」一致） |
| 行形态 | 平面行：无圆角、无阴影、无独立边框；行间 1px `--color-border-secondary` 分隔线，末行不画 |
| 行高 | 64–72px 固定（比参考项目的 106px 更密：列表仅 240px 宽，三行信息已足够） |
| 悬停 | `--color-bg-hover` 整行填充 |
| 选中 | `--color-primary-bg` 整行填充 + 1px `--color-primary-border`（不用 2px 描边：密集列表里描边会切断分隔线节奏；与 vault / history 侧栏一致） |
| 置顶图标 | 行右侧，`--color-text-tertiary`；选中时 `--color-primary` |
| 行内操作 | 置顶图标常显；删除按钮在悬停 / 选中时显示（`--color-text-tertiary`，悬停转 `--color-error`）；回收站的「恢复 / 永久删除」常显 |
| 正文 | 行高 1.6；正文列 `max-width: 68ch` 居中（长行难读，零成本） |
| 字体 | 编辑器用等宽可选（不强制） |
| 透明度 | **不做**窗口透明（I26 已定无运行时透明 setter） |

色值具体取值在实现时按现有主题变量对齐，`V16` 手工核对对比度。

---

## 8. 装配与登记

| 编号 | 事项 | 落点 |
|---|---|---|
| E1 | 工具注册 | 目录即注册：`src/tools/notes/meta.ts` 默认导出 `defineTool`，`id` = 目录名；不手改 `registry.ts` |
| E2 | 分类 | 不写 `category`；靠 keywords 推断（§7.1） |
| E3 | i18n | `src/i18n/locales/{zh-CN,en-US}/tools.json` 的 `tools.notes` 对象，键表见 §8.1；然后 `npm run i18n:index` |
| E4 | 存储 | `toolDataService` 与 `defineToolStorage` 是 **I27 的前置依赖**（I27 R0–R2 尚未落地，仓库内无 `tool-data` 目录、无五个命令、无这两个前端产物）；便签是第一个同时使用两者的消费者，R1 不得早于 I27 R2 合入 |
| E5 | 顺序快照 | `src/features/__tests__/toolRegistryOrder.test.ts`：`CORE_ORDER` 在 `cron-parser` 后插入 `notes`（`order` 135 落在 `timekeeper` 130 与 `text-diff` 140 之间，故关闭态列表里 `notes` 紧跟 `cron-parser`）；`ALL_ORDER` 保持 `slice(0,12) + timekeeper + slice(12) + serial-debug` 的既有拼法**不改**（`timekeeper` 与 `notes` 由 `slice(12)` 起的有序段自然覆盖，不得再单独插入一次）；两处数量 22→23、24→25 |
| E6 | 分类快照 | `src/tools/__tests__/categories.test.ts`：`EXPECTED_CATEGORIES` 增加 `notes: "productivity"` |
| E7 | 不改的东西 | `config/features.json`、`config/presets.json`、`registry.ts`、`miniNavigate.ts`、`ToolPage.tsx`、`MiniToolBox.tsx`、`src-tauri/**`、`src/types/*.generated.ts` |
| E8 | mini 路由断言 | `src/tools/__tests__/miniNavigate.test.ts` 增加 `notes` 用例：便签是核心工具，恒在 registry，故直接断言 `resolveNavigateMode("/tools/notes") === "mini"`（无需 `setFeatureTools`） |

### 8.1 文案键表

| 键（`tools.notes.` 下） | 用途 |
|---|---|
| `name` / `description` | 工具箱名称与描述 |
| `new_note` / `untitled` / `empty_list` / `empty_editor` / `loading` | 新建、空态与加载中 |
| `search_placeholder` / `sort_updated` / `sort_created` / `no_match` | 搜索与排序、搜索无结果 |
| `save_saving` / `save_saved` / `save_failed` / `retry` | 保存状态与通用重试（保存失败、加载失败、损坏重读共用） |
| `delete` / `restore` / `delete_permanent` / `trash_title` / `trash_none` / `trash_open` / `trash_close` | 删除与回收站 |
| `empty_trash` / `empty_trash_confirm` | 清空回收站与二次确认 |
| `pin` / `unpin` | 置顶 |
| `color_yellow` / `color_pink` / `color_blue` / `color_green` / `color_purple` / `color_gray` | 六色 |
| `too_large` / `storage_full` / `corrupt_files` / `load_failed` | 限额、容量、损坏、加载失败 |
| `switch_to_editor` / `switch_to_list` | 单栏视图切换 |
| `note_count` | 列表计数（`{{count}}`） |
| `edited_at` | 编辑器头「编辑于 {{time}}」 |

中英两份同步；`check-i18n-parity` / `check-i18n-usage` / `check-i18n-structure` 覆盖。

### 8.2 DOM 标识

| 标识 | 用途 |
|---|---|
| `data-notes-list` / `data-notes-editor` | 区域标记（裸属性，C2） |
| `data-notes-list-header` | 列表头（标题 + 计数）标记 |
| `data-note-id="<uuid>"` | 行身份（C1；值取 `NoteEntry.id`，不取渲染序数，C19） |
| `data-selected={selected}` | 行选中态（布尔恒渲染 `"true" \| "false"`，C10.2） |
| `data-pinned={pinned}` | 行置顶态（布尔恒渲染，C10.2） |
| `data-view="list" \| "editor"` | 单栏当前视图（封闭枚举） |
| `data-notes-view-toggle` | 单栏视图切换控件（标记） |
| `data-empty={isEmpty}` | 空态容器（布尔恒渲染，C10.2） |
| `data-notes-corrupt` | 损坏提示条（标记） |
| `data-notes-trash` | 回收站视图标记 |

不使用类名做查询锚点；类名只服务样式。搜索命中高亮是纯样式，不新增 `data-*`。

---

## 9. 不变式

| 编号 | 不变式 |
|---|---|
| INV1 | 草稿槽位唯一：任何时刻 `draft` 至多一条 |
| INV2 | 分片文件是唯一真源：无索引文件、无缓存副本、无 `localStorage` 镜像 |
| INV3 | 条目写入后永不跨分片迁移（定长容量保证分配一次即稳定） |
| INV4 | 每条序列化 ≤ 8 KiB；每片 ≤ 24 条 ⇒ 每片 ≤ 196 657 B（≈ 192 KiB + 49 B 容器开销）< 256 KiB |
| INV5 | 损坏分片只读跳过，永不重写、永不删除 |
| INV6 | 写盘成功才算保存：失败不改内存 `entries`，不切选中，不删数据 |
| INV7 | 防抖计时器与写队列外置在 store 模块，组件重建不丢待写状态 |
| INV8 | 零 Rust 改动：不新增命令、不新增 DTO、不产生 `contract:gen` 产物 |
| INV9 | 数据只落 `<tool-data>/notes/`，不落 `assistant.db`、不落 `localStorage` |
| INV10 | 列表不渲染全文（只渲染 `title` / `excerpt`） |
| INV11 | 所有可见文案来自 i18n，无中文字面量 |
| INV12 | 空分片保留文件（`{"version":1,"entries":[]}`），文件数恒 ≤ 63 |
| INV13 | 写入串行：所有 `tool_data_write` 经同一 `PersistQueue` |
| INV14 | mini 形态可用：`miniFriendly: true` ⇒ `resolveNavigateMode("/tools/notes") === "mini"`，mini 启动器点便签不展开窗口，normal 便签页可切 mini |
| INV15 | 滚动位置只存内存：任何分片文件与 `prefs.json` 中都不出现滚动位置字段（D17） |

---

## 10. 不做（`X`）

| 编号 | 不做 | 理由 |
|---|---|---|
| X1 | SQLite `note_entries` 表 / 自带数据库 | I27 D5 已否决；工具数据不进 `assistant.db` |
| X2 | 单文件全量 `notes.json` | 一个 11.6 MiB 文件既超 256 KiB，又让每次保存全量重写 |
| X3 | 一便签一文件 | 1488 文件远超 64 文件限额 |
| X4 | 索引文件 / FTS | 第二份真源，需一致性维护；内存过滤已够 |
| X5 | 子目录 / 附件 / 图片 | I27 D8 单层文件；附件需独立字节流通道 |
| X6 | Markdown 渲染 / 富文本 | 富文本是另一套数据模型（块级结构、迁移、粘贴清洗） |
| X7 | 标签体系 / 文件夹分组 | 需要跨条目的第二索引；v1 用搜索替代 |
| X8 | 提醒 / 通知 / 截止时间 | 需要调度器与通知权限，属另一特性 |
| X9 | 独立悬浮窗 / 多窗口同步 | 已归档结论明确不做；多窗口会引入跨进程写冲突 |
| X10 | 全局快捷键 | 需系统级注册与冲突处理，与工具页模型不符 |
| X11 | 导入 / 导出 | v1 不做；「打开目录」（`E20`）已能拿到明文文件 |
| X12 | `localStorage` 作为缓存或草稿副本 | INV2 / INV9 |
| X13 | 自动清理回收站 | D9：静默删用户数据不可接受 |
| X14 | 滚动位置持久化（落分片或 `prefs.json`） | D17：视图状态不落盘，重启从顶部开始 |
| X15 | 折叠置顶区 | 需要「置顶 / 非置顶」双容器结构；v1 用单容器复合排序键（`sortKey`），置顶恒在最前且不可折叠 |
| X16 | 编辑器内搜索命中高亮 | `textarea` 不支持区间着色，需 overlay 或 `contenteditable`，成本高且破坏 IME；只在列表行内高亮（§6.3） |
| X17 | 多选 + Feed View（多条连续编辑） | 与 D6「草稿唯一」直接冲突：多条同时编辑无法维护单一草稿槽位 |
| X18 | 工具内字体 / 字号 / 正文列宽 / 主题设置 | 跟随应用主题，避免第二套视觉体系；仅保留固定的 `68ch` 正文列宽 |
| X19 | 拖拽排序 / 置顶区折叠 / 分区标题（Pinned / Notes） | D 系列已定排序键模型；折叠与拖拽会引入指针状态机与额外持久化 |
| X20 | 行插入 / 删除动画、全局快捷键注册 | 增删频率低，动画收益小、成本是行级虚拟化；快捷键只做工具内 `Ctrl/Cmd+N` 新建、`Ctrl/Cmd+F` 聚焦搜索 |
| X21 | 右键上下文菜单（置顶 / 改色 / 删除） | 工具栏已覆盖全部行操作；浮层需独立定位状态机，且在外层滚动容器里要处理边缘翻转与关闭时机，v1 收益不抵成本 |

---

## 11. 待实测回填（TBR）

| 编号 | 待测项 | 回填位置 |
|---|---|---|
| TBR1 | 面板 `62vh` 在常见桌面高度下的观感；mini 形态（280×420）下改用不限高、随外层滚动，需实测确认不出现「双滚动条」 | `notes.module.css` 与 §7.2 / §7.3 |
| TBR2 | 六色在暗色主题下正文对比度是否 ≥ 4.5:1；`color-mix` 的 18% 可能需上调 | §7.4 |
| TBR3 | 800ms 防抖 + 192 KiB 整片重写的实际写放大（磁盘 IO、输入延迟） | §5.3 |
| TBR4 | 全库加载耗时（1 次 `list` + 上界 62 次 `read`，内容上界 12 MiB）是否拖慢工具首屏 | §5.1 |
| TBR5 | `NOTES_COMPACT_BREAKPOINT = 600` 的实测：容器 600px 时「240 列表 + 16 间距 + 编辑器」是否仍可写；若编辑器过窄则上调阈值 | §7.2 / D10 |
| TBR6 | 行高 64–72px 与正文列 `68ch` 的实测：240px 宽列表里三行信息是否被截断到不可读；双栏编辑器 700px+ 时 68ch 居中是否显得过窄 | §7.4 |

TBR 回填后须同步改本文对应小节，不得只改代码。

---

## 12. 实施批次

| 批次 | 内容 | 完成判据 |
|---|---|---|
| R0 骨架与登记 | `meta.ts`、`index.tsx` 空壳、`notesStore.ts` 类型骨架、`tools.notes` 文案、E5 / E6 / E8 三处快照同步 | `npm run i18n:index` 后 `npm run check` 全绿；`npm run test` 全绿；工具箱出现便签且分类为 productivity；`resolveNavigateMode("/tools/notes")` 为 `mini` |
| R1 存储层 | `notesShard.ts`、`notes.service.ts`、`__tests__/notesShard.test.ts`、`__tests__/notes.service.test.ts` | 分片命名/分配/字节上界/容错加载/错误映射单测全绿；`npm run check` 全绿 |
| R2 状态与交互 | `notesStore.ts`（flush、防抖、队列、列表操作，含「恢复即 `updatedAt = now`」）、`NotesList.tsx`（列表头计数、三行行信息、置顶图标、搜索命中高亮、工具内快捷键）、`NotesEditor.tsx`（头部元信息）、`__tests__/notesStore.test.ts` | 防抖、切换前 flush、失败保留、卸载 flush 单测全绿；恢复后落首位有断言 |
| R3 布局与视觉 | `notes.module.css`、单栏/双栏与视图切换、滚动位置恢复、六色与暗色适配、行形态与选中填充、分区底色、`68ch` 正文列、TBR1–TBR6 回填 | `V14`–`V23`、`V25`–`V28` 手工通过（`V24` 由 R0 走查）；本文 §7 / §11 同步更新 |

批次顺序不可颠倒：R0 先做是因为快照测试与 i18n 门禁是**全局**的，后做会让 R1–R3 的每次 `npm run check` 都红。

外部前置：R1 依赖 **I27 R0 / R1 / R2**（`E20` 登记、五个命令、`toolDataService` 与 `defineToolStorage`）合入；I27 未落地时仅 R0 可先行，R1–R3 不得开始——R2 的 store 动作直接调用 R1 的服务层，缺服务层时 `npm run check` 必然报未解析导入，不存在可独立合入的「纯内存部分」（E4）。

---

## 13. 验收

### 13.1 静态

| 编号 | 断言 |
|---|---|
| V1 | `npm run i18n:index` 后再 `npm run check` 全绿（含 registry / i18n 五道 / contract） |
| V2 | `npm run test` 全绿；新增三个测试文件在列 |
| V3 | `git diff` 不含 `src-tauri/**`、`src/types/*.generated.ts`、`config/features.json`、`config/presets.json`（INV8） |

### 13.2 单元

| 编号 | 用例 |
|---|---|
| V4 | `notes-01`…`notes-62` 命名合法且能被解析回序号；非法文件名不匹配 |
| V5 | 分配：空库 → 1；`notes-01` 满 24 → 2；跳过损坏分片；全满 → `null` |
| V6 | 字节上界：24 条 8 KiB 条目同片 → 分片序列化 ≤ 196 657 B（守 INV4） |
| V7 | 加载：损坏 JSON / 错误 `version` / 非法条目 → 跳过并进 `corruptFiles`，其余条目正常 |
| V8 | `title` / `excerpt` 派生：空文本、单行、多行、超长、emoji 边界；`excerpt` 取「标题行之后第一个非空行」而非剩余全文折叠 |
| V9 | 排序：置顶最前、`updated` 与 `created` 两档、同值按 `id`；恢复后 `updatedAt = now` 落到首位 |
| V10 | flush：空文本未落盘 → 不写盘；已落盘清空 → 照写空串 |
| V11 | flush 失败（mock `io`）→ `dirty` 仍真、`entries` 未变、`saveError` 正确 |
| V12 | 防抖：连续输入只触发一次写；卸载与 `visibilitychange` 立即 flush |
| V13 | 切换选中前 flush 失败 → `selectedId` 不变 |

### 13.3 手工

| 编号 | 场景 |
|---|---|
| V14 | 新建 → 输入 → 800ms 后工具栏「已保存」→ 重启应用内容仍在 |
| V15 | 双栏（容器 ≥ 600px）：搜索、排序、置顶、改色、软删、恢复、永久删除、清空回收站全流程 |
| V16 | 暗色主题下六色可读，选中为 `--color-primary-bg` 填充 + 1px 边框且可辨（TBR2） |
| V17 | mini 形态（窗口 280×420，内容宽 ≈ 256px）：单栏、视图切换、切换前落盘、离开再进入保持视图与选中；标题栏在便签页可来回切 mini/normal |
| V18 | 把 `notes-01.json` 设为只读 → 保存失败提示 + 重试；恢复权限后重试成功 |
| V19 | 手工破坏 `notes-03.json` → 顶部损坏提示 + 其余便签可用 + 文件未被删 |
| V20 | 填满 1488 条（可用脚本灌入）→ 新建提示「存储已满」，清空回收站后恢复 |
| V21 | `slim` 预设构建 → 便签可用（D15） |
| V22 | 存储页「打开目录」→ 看到 `notes-01.json` 等明文文件，内容可读 |
| V23 | 容器宽临界：normal 窗口拉到最小 300px → 单栏；拉到 ≥ 600px → 双栏；`compact` 只由容器宽驱动，与窗口 mode 无关 |
| V24 | mini 路由形态：`resolveNavigateMode("/tools/notes") === "mini"`；mini 启动器点便签窗口不展开；`/tools/json-viewer` 等非 `miniFriendly` 页仍弹 `mini.page_unsupported`（守 INV14） |
| V25 | 滚动位置：长便签滚到底 → 切到另一条再切回，回到上次位置；滚动不触发写盘（工具栏仍「已保存」）；重启应用后该便签从顶部开始（守 INV15） |
| V26 | 行信息层级：标题 1 行截断、时间、摘要最多 2 行截断；置顶行右侧有 pin 图标，选中时转主色；列表头显示「便签 · N」/「回收站 · N」 |
| V27 | 回收站恢复：恢复一条较早的便签 → 按 `updated` 排序落到首位（不回到原位置）；编辑器头显示「编辑于 …」且与行内时间同源 |
| V28 | 搜索：命中片段在行内 `title` / `excerpt` 上高亮；无结果显示 `tools.notes.no_match`；`Ctrl/Cmd+F` 聚焦搜索、`Esc` 清空；编辑器内无命中高亮（守 X16） |