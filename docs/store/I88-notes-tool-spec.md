# I88 — 便签工具规格

| 项 | 值 |
|---|---|
| 状态 | 设计规格（待实施）；v2 已按 I27 v5 重定存储层，并按 feature-gating-spec §7.1 重定特性判定 |
| 日期 | 2026-11-29 |
| 类型 | **特性工具**（`notes` feature：前端 `src/features/notes/` + 可选 crate `assistant-notes`）+ 特性自治数据文件 + mini 适配 + 验收 |
| 依据 | [I27-tool-data-store-spec](./I27-tool-data-store-spec.md)（v5：只提供**扩展配置组** `ExtConf` / `E20` / 三命令 / 单值 64 KiB · 整文件 512 KiB；`D12` 与 §3.4 明确**不做数据存储**）、[feature-gating-spec](./feature-gating-spec.md)（§7.1 新增特性 11 步、`R5` 可选依赖用 `dep:`、`R6` cfg 只落两处、`R18` 只禁止**纯前端**工具占 feature）、[dom-identifier-spec](./dom-identifier-spec.md)、[tasklist-writing-spec](./tasklist-writing-spec.md)、[CODE-SPLIT-PRINCIPLE](../principle/CODE-SPLIT-PRINCIPLE.md) |
| 关联 | CLOCK-NOTES-REFERENCE-ANALYSIS（已归档）、I26-mini-mode-clock-spec（已归档）（便签的存储选型、mini 结论、防抖与软删均在这两份里定过；其「便签落 SQLite」与「便签是可选特性」两条结论在本版重新生效，理由见 §2 `C1` / `C3`）、参考项目 `references/6-productivity/notes`（列表行信息层次、分区底色、上下文菜单与快捷键取舍的来源）、[ARCHITECTURE](../ARCHITECTURE.md)、[crate-architecture](./crate-architecture.md)（`assistant-storage` 唯一持有 `assistant.db`，`assistant-notes` 唯一持有 `notes.db`）、`src/features/__tests__/coreBoundary.test.ts`（新增特性改动 core 文件数 = 0 的机器化清单，§8 `E11` 逐条对齐） |
| 一句话 | 便签是**特性工具**（`notes` feature，`default: true`）：**偏好**（排序 / 默认色）落 `extensions.json` 的 `notes` 顶层键（I27），**条目**落**特性自有**的 `notes.db`（`assistant-notes` crate 自述 schema + 六个自有命令）；前端不碰任何通用「工具数据」API，不做索引、不做富文本、不做悬浮窗 |

历史文档给的是结论不是设计：本文只做三件事——把结论**落到可执行的布局与接口**、把与 I27 v5 口径冲突的落点**明确改写**、把「数据不丢」拆成可断言的不变量与验收。

**本版相对 v1 有两处实质改动**：

1. **存储层**：v1 把条目做成 `<tool-data>/notes/` 的定长分片、依赖 I27 的 `tool_data_*` 五命令与 `defineToolStorage`；I27 收窄为「扩展配置组」后该前提整体消失（`D12`、§3.4、`N20`），条目改回 SQLite 表——但**落在特性自有的 `notes.db`，不并进 `assistant.db`**（§2 `C1`、§4.2、§5）。
2. **特性判定**：v1 判「可选特性」，v2 曾以「无 Rust 独占 crate」为由改成 core；条目存储一旦自带 schema 与命令，该理由即失效，判定**回到特性**（§2 `C3`、§8、§12）。代价是完整走一遍 feature-gating 的 11 步装配，收益是 UI、命令、建表、数据文件随同一个开关整体进退。

布局、交互、视觉、mini、验收框架与全部排除项结论不变，只把「分片 / 损坏分片 / 整片重写」的表述换成「表 / 命令失败 / 单行 upsert」，把「core 工具、不挂 `#[cfg]`」换成「特性工具、双 `#[cfg]`」。

---

## 0. 判定

| 编号 | 判定 | 依据 |
|---|---|---|
| D1 | 便签是 **特性工具**（`notes` feature，`config/features.json` 里 `default: true`）：前端落 `src/features/notes/`，后端落 `src-tauri/src/cmd/notes/` + 可选 crate `assistant-notes`，按 feature-gating-spec §7.1 的 11 步完整装配；不建 `src/tools/notes/` | 便签有 Rust 面（自有 `notes.db` + 六个命令），按特性装配；`R18` 只禁止**纯前端**工具占 feature，反向不成立；特性化让 UI、命令、建表、数据文件随同一开关整体进退 |
| D2 | 条目的**唯一**读写入口是便签自有的六个命令（`notes_list` / `notes_save` / `notes_delete` / `notes_restore` / `notes_purge` / `notes_clear_trash`）；不新增通用工具数据命令，也不复用 I27 的三命令存条目 | I27 `D12` / §3.4：数据自建；通用入口会让应用镜像工具 schema（I27 `D3`） |
| D3 | 存储形态由特性自决：**特性自有** `notes.db` 的 `notes` 表，表结构、保留规则与六个动作写在 `assistant-notes/src/notes.rs` 自述；`assistant-storage` 不感知（`assistant.db` 不加表）；wire 类型 `NoteDto` / `NoteSaveInputDto` 在 `assistant-protocol`，改 DTO 必跑 `npm run contract:gen` | I27 §3.4.2：排序键、去重键、保留期只有工具知道；`notes.db` 是特性数据，随特性进退（D15），与 vault 的 `security.db` 同构（N20） |
| D4 | 容量由**工具口径上界**保证：单条文本 ≤ 8 KiB、全库 ≤ 1488 条（含回收站）。这不是存储限额（SQLite 没有文件数/字节限额），而是「一次性全量加载 + 内存派生」的上界，也让「存储已满」的解释与 `D9` 自洽 | 上界可算才能让加载耗时（TBR4）与内存占用可预期；无上界时 `notes_list` 的 wire 体积不可控 |
| D5 | **写库成功才算保存**；草稿改动进 800ms 防抖，防抖计时器与写队列都在**模块级**（store 内），不在 React 生命周期内 | I26 已定 800ms；计时器放组件里会在 remount 时丢待写状态，直接违反 INV7 |
| D6 | 草稿槽位**全局唯一**：同一时刻只有一个便签处于草稿态，切换前必须 flush 成功，失败则不切换 | 便签是原始不可重建数据（已归档分析的核心结论），多草稿等于多份未落库数据 |
| D7 | 列表选中、草稿、搜索词、当前视图、回收站展开**全部外置到工具 store**，组件重建（含 mini 切换、离开再进入）不丢 | 与 D6 同源：状态丢失 = 用户数据丢失的近似体验 |
| D8 | 列表行只渲染 `title` / `excerpt` / 时间，**不渲染全文**；`excerpt` 由前端从全文派生，**不入列** | 1488 条 × 8 KiB 全文渲染会卡死列表；派生字段入列会让同一事实存两份（§2 `C2`） |
| D9 | 软删 + 回收站；不自动清理、不设保留期；回收站条目**计入 1488 条上限** | 便签是用户原始数据，自动清理是静默数据删除；计入口径才能让「存储已满」可解释、可恢复 |
| D10 | 布局档位按**容器宽**判定（`ResizeObserver`），不读窗口 mode；但 compact 阈值用便签自有常量 `NOTES_COMPACT_BREAKPOINT = 600`，**不复用** `MINI_DENSITY_BREAKPOINT`(320)。mini 形态由 `miniFriendly: true` 经 `resolveNavigateMode` 放行 | 320 是 timekeeper 单列布局的阈值；便签是「列表 240 + 编辑」双栏，容器 336px 时双栏只剩 80px 编辑区，必须更早降级（§7.2/§7.3） |
| D11 | v1 只做**纯文本**：不做 Markdown 渲染、不做富文本、不做标签、不做提醒、不做附件 | 每一项都要额外的存储与迁移设计；纯文本已覆盖便签的原始用途 |
| D12 | 分类 `productivity` 由 keywords 自动推断，`meta.ts` 不写 `category` | `defineTool` 的 `category?: never`；keywords 需全部命中 `CATEGORY_SIGNATURES.productivity` 且不命中其它域 |
| D13 | 命令失败**只报错、不降级、不静默**：加载失败显示 `load_failed` + 重试，写失败显示 `save_failed` + 重试，单条校验失败只丢该条并记日志（不因此判定整库失败） | 失败可见（`CODE-REVIEW` 的失败可见原则，同 I27 `D6` 契约精神）；v1 的「损坏分片跳过」在表形态下没有对应层级 |
| D14 | 不做搜索索引，不做 FTS：全量在内存后做子串过滤 | 上界 1488 条、≈11.6 MiB，子串过滤在毫秒级；索引会引入第二份真源 |
| D15 | 便签**不进 slim 构建**：`slim` 是零特性集合，`notes` 关闭即 UI、命令、建表一并消失；`notes.db` 若已存在则原样留在盘上、条目不可达，重新开启即恢复 | D1 的直接推论；与 vault 同一取舍——特性关闭是「不可达」不是「删除」。`assistant.db` 不因此受影响 |
| D16 | 文案全部走 `tools.notes.*`；DOM 标识按 dom-identifier-spec（`data-note-id` 身份、`data-selected` / `data-view` / `data-empty` 状态、`data-notes-list` / `data-notes-editor` 标记） | 既有规范 |
| D17 | 编辑器滚动位置**只存内存**（`NotesState.scrollTops`），**不进 `NoteEntry`、不入 `notes` 表、不进 `extensions.json`**；重启后从顶部开始 | 滚动位置是视图状态不是用户数据；落库会让同一条便签在不同窗口宽度/字号下打开时跳变（参考项目 notes 存 `scrollbar_position` 即有此问题）；同时避免为一个纯 UI 量引入数据格式迁移 |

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
| N10 | I27 v5 只提供**扩展配置组**：`extensions.json`（`E20`：`scope: Config`、`coverage: SingleFile`、`stats_mode: Inline`、`risk: Forbidden`、`action: None`）、三命令 `get_ext_conf` / `set_ext_conf` / `delete_ext_conf`、限额单值 64 KiB / 整文件 512 KiB、错误前缀 `invalidId` / `notObject` / `tooLarge` / `corrupt` / `io`；**不含任何数据存储命令** | I27 §4.6、§5.2、§6.1、§7.1 |
| N11 | `npm run check` 含 registry / i18n 五道 / contract；`i18n:index` 是生成步骤，`--check` 是门禁 | `scripts/check.mjs` |
| N12 | 工具文案按 `tools.<tool_id>.<snake_key>` 组织，一个工具的全部文案在同一个对象内 | `src/i18n/locales/zh-CN/tools.json` |
| N13 | mini 形态放行由 `resolveNavigateMode` 决定：`/` 恒可 mini，`/tools/<id>` 仅当该工具 `miniFriendly === true` 时返回 `mini`，否则 `normal`；`navigateInCurrentMode` 会在需要时先展开窗口 | `src/tools/framework/miniNavigate.ts`、`src/tools/__tests__/miniNavigate.test.ts` |
| N14 | `MainLayout` 的标题栏切换按钮：目标路由 `resolveNavigateMode` 非 `mini` 时弹 `mini.page_unsupported` 并拒绝切换 | `src/layouts/MainLayout.tsx` |
| N15 | mini 窗口 280×420（`MINI_WINDOW_WIDTH` / `MINI_WINDOW_HEIGHT`），normal 窗口最小宽 300；`ToolPage` 在 mini 下 padding `8px 12px`、隐藏描述与收藏、保留返回箭头（→ `/`） | `src/config/constants.ts`、`src-tauri/crates/assistant-config/src/constant.rs`、`src/tools/ui/ToolPage.tsx` |
| N16 | `MiniToolBox` 列**全部**工具（不按 `miniFriendly` 过滤），点击统一走 `openTool` → `navigateInCurrentMode` | `src/tools/ui/MiniToolBox.tsx` |
| N17 | 已有相对时间格式化 `formatRelativeTime`（`common.time.just_now` / `minutes_ago` / `hours_ago` / `yesterday` / 本地日期），vault 与 history 均在使用；便签的行内时间与编辑器头直接复用，不自造日期阶梯 | `src/utils/formatRelativeTime.ts` |
| N18 | `assistant.db` 由 `assistant-storage` 唯一持有：`init_db_localized` 用一次 `execute_batch` 建表，**模块自述 DDL** 的既有先例是 `crate::orchestration::ensure_schema(&conn)`（在本函数末尾同批调用）；`CREATE TABLE IF NOT EXISTS` 对存量库直接生效，`db.rs` 的 migration pattern 只用于「给已有表加列」 | `src-tauri/crates/assistant-storage/src/db.rs`、`.../src/orchestration.rs` |
| N19 | 命令层与存储层各有固定范式：命令取 `app.state::<DbState>()` + `super::get_db_conn(&state)`，存储层是「纯函数 + `&Connection`」；wire DTO 必须放 `assistant-protocol` 并在 `lib.rs`（`pub mod` + `pub use`）与 `tests/protocol_bindings.rs`（`use` + `declarations`）两处注册；`npm run contract:gen` 从 `ipc.rs` 与 protocol 重生成 `src/types/*.contract.ts`，生成物不手改；前端调用命令必须用**字面量**命令名，`src/services/__tests__/commandNames.test.ts` 做双向差集 | `src-tauri/src/cmd/tool.rs`、`.../src/cmd/mod.rs`、`.../src/ipc.rs`、`src-tauri/crates/assistant-protocol/tests/protocol_bindings.rs` |
| N20 | 可选 crate 自述存储分区：`assistant-vault` 用 `storage_section` 声明 `security.db`（`E7`–`E10`，`SingleFile` / `Forbidden`），`vault_plugin` 实现 `StorageSection` 适配并在 `on_setup` 里 `SectionRegistry::register`；`SEGMENT` 首段由 `register` 校验，与注册者 id 不一致即 panic；插件组命令由 `tauri-build` 的 `acl-manifests.json` 派生进 `commands.contract.ts`（core 组仍只来自 `ipc.rs` 的 `generate_handler!`） | `src-tauri/crates/assistant-vault/src/storage_section.rs`、`src-tauri/src/feature_plugins/vault_plugin.rs`、`src-tauri/src/storage_inventory.rs`、`src-tauri/tests/command_contract.rs` |
| N21 | 新增特性的装配点被 `coreBoundary.test.ts` 机器化枚举：`config/features.json` 声明 → `Cargo.toml` `[features]` 用 `dep:` 且进 `default` 集合 → `src-tauri/src/feature_plugins/<id>_plugin.rs`（双 `#[cfg]` + 非空 `generate_handler!`）→ `feature_plugins/mod.rs` 声明 `mod` → `feature_mounts.rs` 的 `MOUNTS` 登记 `id` → `capabilities/<id>.json` 授予 `<id>:default` 且 `capabilities/default.json` **不**授予 → `permissions/<id>/default.toml` → `src/features/<id>/module.ts` → `registry.ts` 只允许 `await import("./<id>/module")` 动态导入 → `vite-env.d.ts` 声明 `__<ID>_ENABLED__` → `ci.yml` 三条 lane + 关闭态字符串探针（`--prefix`）+ slim 构建 `__<ID>_ENABLED__=0`；三张手工表（`FEATURE_FOOTPRINT_ALLOWLIST` / `FEATURE_PROBE_PREFIX` / `FEATURE_ALIASES`）必须显式登记，`cmd/mod.rs` 的 `#[cfg]` 声明要进豁免表并带 reason | `src/features/__tests__/coreBoundary.test.ts`、`.github/workflows/ci.yml` |

---

## 2. 对历史结论的改写

已归档文档的结论在存储落点与特性判定上与当前基线冲突，以本文为准，不再回头改归档文档。

| 编号 | 历史结论 | 本文口径 | 理由 |
|---|---|---|---|
| C1 | 便签表 `note_entries(id, title, excerpt, body, …)` 落 SQLite | **表回来了，但落点与形状都不同**：`notes(id, text, color, pinned, created_at, updated_at, deleted_at)` 落**特性自有** `notes.db`；`title` / `excerpt` 不入列（C2） | I27 v5 不收数据存储（`D12`、§3.4、`N20`），`tool-data` 目录与五命令不存在；便签按特性装配（D1），数据只能落在特性 crate 自有的库文件里，`assistant.db` 不加表。v1 的分片方案随该前提一起作废 |
| C2 | `excerpt` 作为列参与 SQL 排序/搜索 | `excerpt` 是**前端派生**，不入列；排序与搜索在内存 | 派生字段入列 = 双真源；全文已在内存，没必要下推 |
| C3 | 便签作为可选特性（`src/features/notes`） | **回到可选特性**（D1）：`notes` feature，`default: true`，前端 `src/features/notes/`、后端 `cmd/notes/` + `assistant-notes` | v2 曾改成 core，唯一理由是「无 Rust 独占 crate」；条目存储自带 schema + 六个命令后该理由失效。特性关闭时 UI、命令、建表一并消失，`notes.db` 留在盘上 |

保留不变的历史结论：`miniFriendly: true`、`widthMode: "wide"`、800ms 自动保存、软删 + 回收站、不做独立悬浮窗口、不做多窗口同步。

---

## 3. 边界

### 3.1 与 I27 的分工

| 事项 | I27 负责 | 便签负责 |
|---|---|---|
| 偏好（`sort` / `color`） | `extensions.json` 的 `notes` 顶层键：原子替换、单值 64 KiB / 整文件 512 KiB、三命令、错误前缀 | 只决定「存什么偏好」，经 `defineToolConfig` 读写（§4.4） |
| 条目 | **不提供任何数据接口**（`D12`、§3.4、`N20`） | 特性自有 `notes.db` 的表结构、六个命令、保留期与清理规则、排序键（§4.2、§5） |
| 受管条目 | `E20` 一个文件、`SingleFile`、`canOpenDir: false`、不可清空 | **新增自述条目 `E21`**（`notes/notes.db`、`SingleFile`、`Inline`、`Forbidden`、`action: None`、`canOpenDir: false`），由 `assistant-notes` 的 `storage_section` 声明、`notes_plugin` 注册（N20）；不并入 `assistant.db`（INV12） |
| 观测 | `E20` 的 `stats_mode: Inline` | `E21` 独立条目、体积单列；`assistant.db`（`E6`）的体积不因便签增长（V25） |
| 构建门控 | 不涉及 | `notes` feature 关闭时命令、建表、前端模块一并消失（D15） |

### 3.2 与相邻工具的分工

| 工具 | 数据性质 | 存储 |
|---|---|---|
| 串口调试 | 可重建（历史片段只是方便） | 特性 crate 自建（I27 §3.4.4） |
| 计时器 | 可重建（会话状态） | `extensions.json` 存偏好，运行态快照可重建 |
| **便签** | **不可重建（用户原创内容）** | 特性自有 `notes.db` 的 `notes` 表 + 无损上界 + 软删 |

便签因此比其它工具多三条硬要求：写失败必须可见且可重试（D5、D13）、切走必须先落盘（D6）、删除必须可撤销（D9）。

### 3.3 明确不做

见 §10 `X`。

---

## 4. 数据模型

### 4.1 条目

```ts
type NoteEntry = NoteDto;   // wire 与内存同形，无本地扩展字段

interface NoteDto {
  id: string;                // crypto.randomUUID()
  text: string;              // 全文，唯一内容真源
  color: NoteColor;          // "yellow" | "pink" | "blue" | "green" | "purple" | "gray"
  pinned: boolean;
  createdAt: number;         // ms
  updatedAt: number;         // ms，仅内容/颜色变化时更新（置顶不改）
  deletedAt: number | null;  // ms，非 null = 在回收站
}
```

| 字段 | 写入时机 | 说明 |
|---|---|---|
| `id` | 新建时一次性 | 全局唯一，同时作为表主键与 DOM `data-note-id` |
| `text` | 每次 flush | 空串在**从未落库**时不写库，已落库的便签被清空则照写空串（§5.3） |
| `color` | 新建（取 prefs 默认）、用户改色 | 封闭集合（wire 用 `NoteColorDto` 枚举），读回非法列值回落 `yellow` |
| `pinned` | 用户置顶 | 不改 `updatedAt`（避免置顶把条目顶到列表首） |
| `createdAt` | 新建 | 不变 |
| `updatedAt` | 内容/颜色变化（前端随草稿写）；恢复（**后端**写 `now`） | 排序键 |
| `deletedAt` | 软删（**后端**写 `now`）/ 恢复（**后端**写 `null`） | 回收站排序键，软删不改 `updatedAt` |

时间戳归属只有一条规则：**草稿动作（内容、颜色）的时间由前端随草稿维护**（与 800ms 防抖同源，否则「保存中」与「已保存」会看到两个时间）；**非草稿动作（软删、恢复）的时间由后端写**，前端不猜。

`NoteEntry` **不含滚动位置**：该值只存 `NotesState.scrollTops`（D17），因此表结构里没有它，也就不存在跨窗口宽度失真的问题。

派生（不入列，每次渲染前由 `notesDerive.ts` 计算）：

| 派生 | 规则 |
|---|---|
| `title` | 全文第一个非空行 `trim` 后取前 40 个 code point；无内容 → 文案 `tools.notes.untitled` |
| `excerpt` | 标题行之后**第一个非空行**折叠空白后取前 80 个 code point；该行不足 80 时用后续内容补齐；无后续内容 → 显示相对时间（§6.3） |
| `sortKey` | `pinned ? 0 : 1` → `sort === "updated" ? updatedAt : createdAt` 降序 → `id` 升序 |

### 4.2 表结构

```sql
CREATE TABLE IF NOT EXISTS notes (
    id          TEXT PRIMARY KEY,
    text        TEXT NOT NULL,
    color       TEXT NOT NULL DEFAULT 'yellow',
    pinned      INTEGER NOT NULL DEFAULT 0,
    created_at  INTEGER NOT NULL,
    updated_at  INTEGER NOT NULL,
    deleted_at  INTEGER
);

CREATE INDEX IF NOT EXISTS idx_notes_sort
    ON notes (pinned DESC, updated_at DESC, created_at DESC, id);
```

- DDL 与 CRUD 同在 `assistant-notes/src/notes.rs`，暴露 `ensure_schema(&Connection)`，由 `notes_plugin` 在**打开 `notes.db` 之后**调用一次；不经过 `init_db_localized`（`assistant.db` 与便签无关，N18 的「同批调用」先例不适用）。
- `CREATE TABLE IF NOT EXISTS` 对存量库直接生效，新表不需要 ALTER 迁移。
- `assistant-notes/src/lib.rs` 只导出 `notes`（六动作 + `ensure_schema`）与 `storage_section`（`E21` 声明）；不导出通用「数据层」API（D2）。

| 规则 | 值 |
|---|---|
| 写入 | `INSERT … ON CONFLICT(id) DO UPDATE`：幂等 upsert，单行写，不重写整库 |
| 查询 | `notes_list` 一次全量返回（`SELECT … ORDER BY pinned DESC, updated_at DESC`），**不做 SQL 搜索**：搜索在内存（D14） |
| 软删 | `deleted_at = now`；恢复置 `NULL` 且 `updated_at = now` |
| 物理删 | 只由 `notes_purge`（单条）与 `notes_clear_trash`（全部软删行）触发（INV5） |
| 颜色 | 封闭集合字符串，非法列值读时回落 `yellow`（不写回，避免无谓写） |
| 时间 | `assistant_protocol::Millis`（wire 上是 number，同 I27 §6.2） |

### 4.3 容量与上界

| 量 | 计算 | 值 |
|---|---|---|
| 单条文本上限 | 常量 `NOTE_MAX_TEXT_BYTES`（UTF-8 字节，`TextEncoder` 计） | 8192 B |
| 全库条数上限 | 常量 `NOTE_MAX_ENTRIES`（含回收站，D9） | 1488 |
| 一次加载上界 | 1488 × 8 KiB（`notes_list` 的 wire 体积） | ≈ 11.6 MiB（TBR4） |
| 单条可见字符量 | 8 KiB UTF-8 约等于 | 中文 ~2.7k 字 / 英文 ~8k 字符 |
| 表体积 | 无工具级限额；`notes.db` 体积单列计入 `E21` 条目，`assistant.db` 不受影响 | — |

- 与 v1 的差别：v1 的两个上限是「每片 24 条 × 62 片」的**结构推论**，因此有 `too_many` / `invalid` 这类路径类错误；v2 只剩「单条字节 + 条数」两个**工具口径**常量，SQLite 不需要分片，也没有文件名可违规。
- 两个常量由单测锁定（V5），运行期只有两处检查：单条超限（前端前置拒绝，不发 IPC）、条数已满（`storage_full` 提示）。

### 4.4 偏好 `NotesPrefs`

```ts
interface NotesPrefs {
  sort: "updated" | "created";
  color: NoteColor;
}
```

- 经 `defineToolConfig<NotesPrefs>("notes", DEFAULTS, parse)` 读写（I27 §7.2），落在 `extensions.json` 的 `notes` 顶层键；不手写 IO、**不自建 `prefs.json`**。
- `parse` 必须兜底：未知字段忽略、缺字段补默认、非法枚举回落 `yellow` / `updated`。
- 无 `version` 字段：prefs 是偏好不是数据，字段级兜底已足够（I27 §4 亦无版本字段）。
- 写失败**不阻塞编辑**：`sort` / `color` 的持久化失败只影响下次打开的默认值，进日志即可。
- 重置入口归工具自身（I27 §7.4）；v1 不提供「重置偏好」按钮（文案与位置未定，X 表不单列）。

---

## 5. 读写流程

### 5.1 加载（`ensureLoaded`）

1. `status !== "idle" && status !== "error"` → 直接复用内存态（不重复读库）。
2. `dirty` 为真 → 先 `flush()`；失败则中止加载，保留内存态并显示保存错误（不能为了刷新而丢草稿）。
3. `notes_list()` **一次 IPC** 返回全部条目（含回收站）。
4. 逐条校验：`id` 非空字符串、`text` 字符串、`color` 合法、时间为有限数字、`deletedAt` 为 `null` 或数字 → 非法条目丢弃并记日志（不因此判定整库失败，D13）。
5. `id` 去重：主键已保证唯一，此处只做防御性检查（重复即丢弃并记日志）。
6. 写入 `entries`、`status = "ready"`；失败则 `status = "error"` + `loadError = true`（错误条带「重试」）。
7. `selectedId` 若仍在 `entries` 中则保留并重建 `draft`，否则置 `null`。

> 与 v1 的差别：一次 `notes_list` 取代「1 次 list + 上界 62 次 read」，wire 上界仍是 ≈11.6 MiB，耗时见 TBR4。

### 5.2 新建

1. `entries.length >= NOTE_MAX_ENTRIES` → 直接提示 `tools.notes.storage_full` 并建议清空回收站，**不进入草稿态**（不留一个注定存不下的草稿）。
2. 若当前草稿 `dirty` → 先 `flush()`，失败则中止。
3. 生成 `NoteEntry`（`text: ""`、`color: prefs.color`、`pinned: false`、`createdAt = updatedAt = now`）。
4. 进入草稿态，`dirty = true`，**不写库**：空便签不该产生数据库垃圾（§5.3）。

### 5.3 更新（`flush`）

`flush` 是唯一的草稿落库入口，幂等。

1. 无草稿或 `dirty` 为假 → 立即返回。
2. `text` 为空（`trim()` 后为空）且 `entries` 中不存在同 `id` 条目（从未落库）→ 视为「放弃空便签」：丢弃草稿、`dirty = false`、不写库。
3. `text` 为空但 `entries` 中已有同 `id` 条目（用户把已保存的便签清空了）→ 照常写入空 `text`（用户可能正在重写，不能因清空而删数据）。
4. `TextEncoder` 计字节；> `NOTE_MAX_TEXT_BYTES` → 置 `saveError = "too_large"`，**保留草稿**，不发 IPC。
5. 经 `PersistQueue` 串行调用 `notes_save(input)`（单行 upsert；`input` 为 `NoteSaveInputDto`，不含 `deletedAt`）。
6. 成功：以命令返回的 `NoteDto` **替换**内存中同 `id` 条目（不乐观构造）、`dirty = false`、`saving = false`、清 `saveError`。
7. 失败：`dirty` 保持为真、草稿保留、`saveError` 按 §5.6 映射；**不改内存 `entries`**（INV4）。

> 与 v1 的差别：单行 upsert 取代「整片重写」，写放大问题消失（TBR3 只测写入频率与库体积，不再测单片重写体积）。

### 5.4 列表操作

| 操作 | 目标非当前草稿 | 目标是当前草稿 |
|---|---|---|
| 置顶 / 改色 | `notes_save`（同 `id` upsert，`updatedAt` 不变）→ 以返回的 `NoteDto` 替换内存条目 | 改 `draft` → `dirty`，并入 800ms 防抖 |
| 软删 | `notes_delete(id)` → 以返回的 `NoteDto`（`deletedAt = now`）替换内存条目 | 先 `flush()`（失败则中止）→ 再软删 |
| 恢复 | `notes_restore(id)` → 以返回的 `NoteDto`（`deletedAt = null`、`updatedAt = now`）替换内存条目；按默认排序落到首位（不还原原位置，语义简单可预期） | 同左（回收站条目不会是草稿） |
| 永久删除 | `notes_purge(id)` → 成功后从 `entries` 移除 | 先丢弃草稿（不 flush，因为要删的就是它）→ purge → 移除 |
| 清空回收站 | `notes_clear_trash()` 返回删除数 → 从 `entries` 移除全部软删条目 | 同左 |

- 列表操作**不做乐观更新**：一律等命令返回，失败 → toast + 不改内存（与 flush 同一失败口径，V13）。
- 回收站里的条目没有「当前草稿」这一说：软删会先 flush，所以草稿恒指向活条目。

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
- 失败后**不再自动重试**：便签是原始数据，静默重试会掩盖库问题；错误条常驻直到用户重试或下一次 flush 成功。

### 5.6 错误映射

| 来源 | 展示 | 后续 |
|---|---|---|
| 本地单条超限 | `tools.notes.too_large` | 草稿保留，提示拆分或缩短 |
| 条数已满 | `tools.notes.storage_full` | 建议清空回收站 |
| 命令返回错误（DB 打不开 / 写失败 / 查询失败） | `tools.notes.save_failed` 或 `tools.notes.load_failed` + 详情进日志 | 「重试」按钮 |
| `not_found`（删除/恢复/永久删除的目标已被别处删掉） | `tools.notes.operation_failed` | 重新 `ensureLoaded` 刷新 |
| 单条校验失败（加载期） | 不提示，只记日志 | 丢弃该条，其余正常（D13） |

命令错误以**结构化前缀**区分（`not_found` / `db` / `io`），前缀由 `notes.rs` 与 `cmd/notes.rs` 产出，前端只做映射，不解析自由文本。

---

## 6. 状态与组件

### 6.1 store

```ts
interface NotesState {
  status: "idle" | "loading" | "ready" | "error";
  entries: NoteEntry[];        // 已落库条目（含回收站），单一真源
  selectedId: string | null;
  draft: NoteEntry | null;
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

- zustand 单 store，放 `src/features/notes/tool/notesStore.ts`（特性自治，不进 `src/stores`：便签状态没有跨工具消费者）。
- 不变式：`draft !== null` ⇒ `draft.id === selectedId`；`dirty === false` ⇒ 库内容与 `draft` 一致。
- 「是否已落库」由 `entries` 里是否存在同 `id` 条目判定（v1 的 `shardOf` / `draftShard` 随分片方案一起删除）。
- `scrollTops` 只在选中切换与编辑器滚动时更新，**不参与 `dirty` 判定**（滚动不触发写库）；永久删除条目时删除对应键，避免无界增长。
- `compact`（是否单栏布局）**不进 store**：它是纯布局派生，由组件按容器宽计算。

### 6.2 组件与文件布局

特性工具的落点是 `src/features/notes/tool/`（工具元数据由 `src/features/aggregate.ts` 从各特性的 `module.tools` 汇总，`import.meta.glob` 只扫 `src/tools/*/meta.ts`，N1 的 core 路径不适用）。

| 文件 | 职责 |
|---|---|
| `module.ts` | 特性模块声明：`id: "notes"` + `tools: [notesTool]`；**只在这里引用** `./tool/meta`（§8 E2） |
| `ipc.ts` | 契约叶子：`export const notesIpc = { namespace: "notes" } satisfies FeatureIpc`，无出边；`module.ts` 的 `ipc:` 与 service 的 `featureInvoke` 都只引用它（I92 J13 / M25 同构，防混合环） |
| `tool/meta.ts` | `defineTool`：id / order / name / description / icon / keywords / `createdAt` / `widthMode` / `miniFriendly` |
| `tool/index.tsx` | 容器：`ResizeObserver` 求 `compact`（阈值 `NOTES_COMPACT_BREAKPOINT = 600`，模块内常量，不进 `src/config/constants.ts`）、挂载时 `ensureLoaded`、按 `compact` 与 `view` 渲染 |
| `tool/NotesList.tsx` | 列表头（标题 + 计数）、搜索框、新建、排序切换、回收站开关、行列表（行内三行信息、置顶图标、搜索命中高亮）、空态 |
| `tool/NotesEditor.tsx` | 头部元信息（`updatedAt`）、工具栏（颜色、置顶、删除、保存状态）、`TextArea`、错误条、滚动位置记录与恢复 |
| `tool/notesStore.ts` | zustand store + `PersistQueue` + 防抖计时器 + 全部写动作 |
| `tool/notesDerive.ts` | 纯函数：`title` / `excerpt` 派生、`sortKey` 与可见列表、字节计数、颜色兜底 |
| `tool/notes.service.ts` | 薄服务层：六个命令封装（`featureInvoke(notesIpc)`）+ `prefs`（`defineToolConfig`），只做入参整形与错误前缀映射 |
| `tool/notes.module.css` | 全部样式 |
| `__tests__/notesDerive.test.ts` | 纯函数单测 |
| `__tests__/notes.service.test.ts` | mock 命令层：入参形态、错误前缀映射、prefs 兜底 |
| `__tests__/notesStore.test.ts` | 假计时器：防抖、flush 失败保留、切换前 flush、卸载 flush、`scrollTops` 不触发写库 |

`notesStore.ts` 不直接 `invoke`，`notes.service.ts` 不持有状态——分层与 `timekeeper` / `serial_debug` 同款：服务层 `const invoke = featureInvoke(notesIpc)`，命令名用**字面量**（无 `plugin:` 前缀，前缀由 `notesIpc.namespace` 拼出，N19、E2）。测试文件放 `src/features/notes/__tests__/`（与 vault 同构）。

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
| 加载失败 | 顶部 `Alert`（`data-notes-load-error`）+「重试」；不渲染空态，避免把「读不到」误判成「没有便签」 |
| 滚动位置 | 选中切换时把当前 `scrollTop` 写进 `scrollTops`，新选中条目挂载后恢复到记录值（无记录 → 顶部）；不触发写库（D17） |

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
- 文件位置 `src/features/notes/tool/meta.ts`；`component: lazyWithRecovery(() => import("./index"))` 指向同目录的 `tool/index.tsx`，`defineTool` 的入参形状与 core 工具完全一致。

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
| E1 | 工具注册 | 特性工具不经 `import.meta.glob` 的 core 路径：`src/features/notes/tool/meta.ts` 默认导出 `defineTool`，`id` = `notes`，由 `src/features/notes/module.ts` 的 `tools: [notesTool]` 汇总进 `src/features/aggregate.ts`；**不建** `src/tools/notes/` |
| E2 | 特性模块与动态导入 | `src/features/notes/module.ts`：`export const notesModule: FeatureModule = { id: "notes", tools: [notesTool], ipc: notesIpc }`，`notesIpc` 从 `./ipc` 导入（`export const notesIpc = { namespace: "notes" } satisfies FeatureIpc`，`module.ts` 内不写内联字面量，I92 J13 / G1 R8）；`notesTool` 只在此处 `import`；`ipc.namespace` 与插件名 `Builder::new("notes")` 同值，命令才走 `plugin:notes|<cmd>`；`src/features/registry.ts` 增加 `if (__NOTES_ENABLED__) { const { notesModule } = await import("./notes/module"); modules.push(notesModule); }`——`coreBoundary` 禁止静态 import，否则 chunk 无法裁剪 |
| E3 | 分类 | 不写 `category`；靠 keywords 推断（§7.1） |
| E4 | i18n | `src/i18n/locales/{zh-CN,en-US}/tools.json` 的 `tools.notes` 对象，键表见 §8.1；然后 `npm run i18n:index` |
| E5 | 顺序快照 | `src/features/__tests__/toolRegistryOrder.test.ts`：`CORE_ORDER` **不变**（22，便签不在 core）；`ALL_ORDER` 在 `timekeeper`(130) 与 `text-diff`(140) 之间插入 `notes`(135)；开启态用例的 `aggregate([...])` 入参加入 `notesModule`，数量 24→25；关闭态断言仍是 22 |
| E6 | 分类快照 | `src/tools/__tests__/categories.test.ts`：`EXPECTED_CATEGORIES` **不加键**（该用例只遍历 `getTools()` 的 core 集合）；改为新增一条 `classifyKeywords(NOTES_KEYWORDS) === "productivity"` 断言（照 `timekeeper` 的既有用例写法） |
| E7 | 不改的东西 | `src/tools/**`（core 工具目录、`framework/*`、`ui/*`）、`miniNavigate.ts`、`ToolPage.tsx`、`MiniToolBox.tsx`、`src/ipc.rs`（core 命令清单）、`src/cmd/mod.rs` 除新增一行 `#[cfg]` 声明外的部分、`assistant.db`（`assistant-storage/src/db.rs` 与 `migrations.rs`）、`capabilities/default.json`、`src/types/*.generated.ts`；`src/types/commands.contract.ts` 只随 `npm run contract:gen` 变化 |
| E8 | mini 路由断言 | 便签是**特性工具**，`miniNavigate.test.ts` 必须先 `setFeatureTools([notesTool])` 再断言 `resolveNavigateMode("/tools/notes") === "mini"`（特性工具默认不在 registry） |
| E9 | 契约生成 | 改 `NoteDto` / `NoteSaveInputDto` / `NoteColorDto` 后必须 `npm run contract:gen`；protocol 类型在 `lib.rs` 与 `tests/protocol_bindings.rs` 两处注册；插件组命令由 `tauri-build` 的 `acl-manifests.json` 派生（N20），生成后 `commands.contract.ts` 出现 `notes` 组、六个命令名进 `PluginCommandOf<"notes">`；前端命令名用字面量（N19、INV8） |
| E10 | Rust 面（新增，v1 为「零 Rust 改动」） | 新 crate `src-tauri/crates/assistant-notes/`：`notes.rs`（`ensure_schema` + 六动作 + 内联单测）、`storage_section.rs`（`E21` 自述）、`db.rs`（打开 `notes.db`）；`src-tauri/src/feature_plugins/notes_plugin.rs`（`on_setup` 打开连接 + manage `NotesDbState` + `SectionRegistry::register` + 双 `#[cfg]` 的 `generate_handler!`）；`src-tauri/src/cmd/notes/mod.rs` + 六个 `#[command]`（取 `NotesDbState` 的连接，N19 的存储层范式）；wire 类型 `assistant-protocol/src/notes.rs`；`Cargo.toml` 的 workspace `members` 加 crate、`[dependencies]` 加 `assistant-notes = { path = "crates/assistant-notes", optional = true }` |
| E11 | 特性装配 11 步（`coreBoundary.test.ts` 逐条机器化，N21） | ① `config/features.json` 加 `"notes": { "default": true }`；② `config/presets.json` 的 `full` 加 `notes`、新增 `notes-only: ["notes"]`（`slim` 保持空）；③ `src-tauri/Cargo.toml` `[features]` 加 `notes = ["dep:assistant-notes"]` 并进 `default` 集合；④ `src-tauri/src/feature_plugins/notes_plugin.rs`（一对互斥 `#[cfg(feature = "notes")]` / `#[cfg(not(...))]` 的 `mod mounted`，`mounted` 侧 `Builder::new("notes")` + 非空 `generate_handler!`，末尾 `pub(crate) use mounted::{init, on_exit, on_setup}`）；⑤ `feature_plugins/mod.rs` 加一行 `pub(crate) mod notes_plugin;`（**零 `cfg`**，与 `vault_plugin` 同款）+ `cmd/mod.rs` 加一行 `#[cfg(feature = "notes")] pub(crate) mod notes;`（全仓唯一带特性名的 core 行）；⑥ `src-tauri/src/feature_mounts.rs` 的 `MOUNTS` 加 `id: "notes"` 表项；⑦ `capabilities/notes.json`（`permissions: ["notes:default"]`、`windows ⊆ WINDOW_SPECS`）——ACL 由 `build.rs` 的 `InlinedPlugin` + `AllowAllCommands` 从插件文件派生命令清单，**不手写** `permissions/notes/default.toml`，且 `capabilities/default.json` **不**授予 `notes:default`；⑧ `src/features/notes/module.ts`；⑨ `registry.ts` 只加 `await import("./notes/module")`；⑩ `src/vite-env.d.ts` 加 `declare const __NOTES_ENABLED__: boolean;`；⑪ `coreBoundary.test.ts` 三张表显式登记（`FEATURE_FOOTPRINT_ALLOWLIST.notes` 收 `cmd/mod.rs` 的 `#[cfg]` 两行 markers 并带 reason、`FEATURE_PROBE_PREFIX.notes = "tools"`、`FEATURE_ALIASES.notes = ["便签"]`）+ `.github/workflows/ci.yml` 三条 lane（`cargo check` / `assembly_contract` / `assert-feature-shed`）、关闭态探针 `assert-feature-absent --feature notes --prefix tools`、slim 构建 `__NOTES_ENABLED__=0` |
| E12 | 偏好存储与 I27 前置依赖 | `extConfService` 与 `defineToolConfig` 是 **I27 的前置依赖**（I27 R0–R3 尚未落地）；便签的偏好半边不得早于 I27 R3 合入。条目半边**不依赖 I27**（`notes.db` 与六命令自建，E10） |

### 8.1 文案键表

| 键（`tools.notes.` 下） | 用途 |
|---|---|
| `name` / `description` | 工具箱名称与描述 |
| `new_note` / `untitled` / `empty_list` / `empty_editor` / `loading` | 新建、空态与加载中 |
| `search_placeholder` / `sort_updated` / `sort_created` / `no_match` | 搜索与排序、搜索无结果 |
| `save_saving` / `save_saved` / `save_failed` / `retry` | 保存状态与通用重试（保存失败、加载失败、操作失败共用） |
| `delete` / `restore` / `delete_permanent` / `trash_title` / `trash_none` / `trash_open` / `trash_close` | 删除与回收站 |
| `empty_trash` / `empty_trash_confirm` | 清空回收站与二次确认 |
| `pin` / `unpin` | 置顶 |
| `color_yellow` / `color_pink` / `color_blue` / `color_green` / `color_purple` / `color_gray` | 六色 |
| `too_large` / `storage_full` / `load_failed` / `operation_failed` | 限额、容量、加载失败、列表操作失败 |
| `switch_to_editor` / `switch_to_list` | 单栏视图切换 |
| `note_count` | 列表计数（`{{count}}`） |
| `edited_at` | 编辑器头「编辑于 {{time}}」 |

中英两份同步；`check-i18n`（`--only parity` / `usage` / `structure` 三项）覆盖。v1 的 `corrupt_files` 随分片方案删除。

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
| `data-notes-load-error` | 加载失败提示条（标记） |
| `data-notes-trash` | 回收站视图标记 |

不使用类名做查询锚点；类名只服务样式。搜索命中高亮是纯样式，不新增 `data-*`。

---

## 9. 不变式

| 编号 | 不变式 |
|---|---|
| INV1 | 草稿槽位唯一：任何时刻 `draft` 至多一条 |
| INV2 | `notes.db` 的 `notes` 表是唯一真源：无索引文件、无 `localStorage` 镜像、无 `extensions.json` 副本 |
| INV3 | 单条文本 ≤ 8 KiB；全库 ≤ 1488 条（含回收站）⇒ 一次 `notes_list` 上界 ≈ 11.6 MiB |
| INV4 | 写库成功才算保存：失败不改内存 `entries`，不切选中，不删数据 |
| INV5 | 物理删除只由 `notes_purge` / `notes_clear_trash` 触发；软删与恢复都不重写正文 |
| INV6 | 命令失败不静默降级：加载失败进 `loadError`，写失败进 `saveError`，没有「跳过一部分后当作成功」 |
| INV7 | 防抖计时器与写队列外置在 store 模块，组件重建不丢待写状态 |
| INV8 | 契约单向：wire 类型只由 `assistant-protocol` 定义，改 DTO 必跑 `npm run contract:gen`，生成物不手改，前端命令名用字面量（N19） |
| INV9 | 条目只落 `notes.db` 的 `notes` 表，偏好只落 `extensions.json` 的 `notes` 键；不落 `localStorage`（I27 §3.5） |
| INV10 | 列表不渲染全文（只渲染 `title` / `excerpt`） |
| INV11 | 所有可见文案来自 i18n，无中文字面量 |
| INV12 | 条目**不并入** `assistant.db`：`notes.db` 由 `assistant-notes` 唯一持有并自述为受管条目 `E21`（N20）；工具不创建目录、不拼路径、不写 `assistant.db` |
| INV13 | 写入串行：`notes_save` / `notes_delete` / `notes_restore` / `notes_purge` / `notes_clear_trash` 全经同一 `PersistQueue` |
| INV14 | mini 形态可用：`miniFriendly: true` ⇒ `resolveNavigateMode("/tools/notes") === "mini"`，mini 启动器点便签不展开窗口，normal 便签页可切 mini |
| INV15 | 滚动位置只存内存：`notes` 表与 `extensions.json` 中都不出现滚动位置字段（D17） |
| INV16 | 特性门控完整：`notes` 关闭时前端模块、六个命令、建表与 `E21` 注册全部消失，且 core 侧只留 `cmd/mod.rs` 一行 `#[cfg]` 声明（D15、E11） |

---

## 10. 不做（`X`）

| 编号 | 不做 | 理由 |
|---|---|---|
| X1 | 通用「工具数据」目录 / `tool_data_*` 五命令 / `defineToolStorage` | I27 v5 已整体否决（`D12`、§3.4、`N20`）；v1 曾依赖这三样，本版作废 |
| X2 | 把条目塞进 `extensions.json`（单文件全量或定长分片） | 数据走配置组等于把 ≈11.6 MiB 塞进 512 KiB 限额（I27 `D8` 硬拒绝）；「在键名里编码分片」是坏设计（I27 §3.4.1） |
| X3 | 一便签一文件 / 一便签一目录 | 文件系统当索引，列举与删除都退化成目录扫描，且没有事务 |
| X4 | 索引文件 / FTS | 第二份真源，需一致性维护；内存过滤已够（D14） |
| X5 | 子目录 / 附件 / 图片 | 不做二进制载荷：I27 只提供 JSON 对象值，没有字节流通道；附件是另一套数据模型 |
| X6 | Markdown 渲染 / 富文本 | 富文本是另一套数据模型（块级结构、迁移、粘贴清洗） |
| X7 | 标签体系 / 文件夹分组 | 需要跨条目的第二索引；v1 用搜索替代 |
| X8 | 提醒 / 通知 / 截止时间 | 需要调度器与通知权限，属另一特性 |
| X9 | 独立悬浮窗 / 多窗口同步 | 已归档结论明确不做；多窗口会引入跨进程写冲突 |
| X10 | 全局快捷键 | 需系统级注册与冲突处理，与工具页模型不符 |
| X11 | 导入 / 导出 | v1 不做；`E21`（`notes.db`）与 `E20`（`extensions.json`）都是 `SingleFile` + `canOpenDir: false`，且 `action: None`，都不构成工具级导出通道 |
| X12 | `localStorage` 作为缓存或草稿副本 | INV2 / INV9 |
| X13 | 自动清理回收站 | D9：静默删用户数据不可接受 |
| X14 | 滚动位置持久化（入库或进 `extensions.json`） | D17：视图状态不落盘，重启从顶部开始 |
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
| TBR3 | 800ms 防抖下**单行 upsert** 的实际写入频率、`notes.db` 体积与 WAL 增长（不再测整片重写体积；WAL 单独计入 `E21` 的观测口径） | §5.3 / §4.3 |
| TBR4 | 一次 `notes_list` 全量加载（上界 1488 × 8 KiB ≈ 11.6 MiB wire）是否拖慢工具首屏；若拖慢，分页或「列表只取摘要 + 按需取正文」属另一单元（会改动 DTO 与命令） | §5.1 / §4.3 |
| TBR5 | `NOTES_COMPACT_BREAKPOINT = 600` 的实测：容器 600px 时「240 列表 + 16 间距 + 编辑器」是否仍可写；若编辑器过窄则上调阈值 | §7.2 / D10 |
| TBR6 | 行高 64–72px 与正文列 `68ch` 的实测：240px 宽列表里三行信息是否被截断到不可读；双栏编辑器 700px+ 时 68ch 居中是否显得过窄 | §7.4 |

TBR 回填后须同步改本文对应小节，不得只改代码。

---

## 12. 实施批次

| 批次 | 内容 | 完成判据 |
|---|---|---|
| R0 特性装配与骨架 | E11 的 11 步（`features.json` / `presets.json` / `Cargo.toml` / `notes_plugin.rs` / `feature_plugins/mod.rs` / `feature_mounts.rs` / `capabilities` + `permissions` / `module.ts` / `registry.ts` / `vite-env.d.ts` / `coreBoundary` 三表 + `ci.yml`）、`tool/meta.ts`、`tool/index.tsx` 空壳、`tool/notesStore.ts` 类型骨架、`tools.notes` 文案、E5 / E6 / E8 三处快照同步 | `npm run i18n:index` 后 `npm run check` 全绿（含 `coreBoundary` 的装配点齐备 / 足迹冻结 / CI lane 覆盖）；`npm run test` 全绿；`cargo check -p assistant-app --no-default-features --features notes` 通过；开启态工具箱出现便签、分类为 productivity；`setFeatureTools` 后 `resolveNavigateMode("/tools/notes")` 为 `mini` |
| R1 存储层 | **Rust**（E10）：`assistant-notes` crate（`notes.rs` 六动作 + 内联单测、`storage_section.rs` 的 `E21`、`db.rs` 打开库）、`notes_plugin` 打开连接 + manage `NotesDbState` + `register` + `generate_handler!`、`cmd/notes/` 六命令、`assistant-protocol/src/notes.rs`、`contract:gen`；**前端**：`tool/notesDerive.ts`、`tool/notes.service.ts`、两个测试文件；偏好半边接 `defineToolConfig`（依赖 I27，E12） | `cargo test -p assistant-notes` 与 `cargo test -p assistant-app --test assembly_contract` 全绿；`npm run contract:gen` 后无生成物 diff；派生 / 字节上界 / 命令入参 / 错误映射单测全绿；`npm run check` 全绿 |
| R2 状态与交互 | `tool/notesStore.ts`（flush、防抖、队列、列表操作，含「恢复即 `updatedAt = now`」）、`tool/NotesList.tsx`（列表头计数、三行行信息、置顶图标、搜索命中高亮、工具内快捷键）、`tool/NotesEditor.tsx`（头部元信息）、`__tests__/notesStore.test.ts` | 防抖、切换前 flush、失败保留、卸载 flush 单测全绿；恢复后落首位有断言 |
| R3 布局与视觉 | `tool/notes.module.css`、单栏/双栏与视图切换、滚动位置恢复、六色与暗色适配、行形态与选中填充、分区底色、`68ch` 正文列、TBR1–TBR6 回填 | `V14`–`V23`、`V25`–`V29` 手工通过（`V24` 由 R0 走查）；本文 §7 / §11 同步更新 |

批次顺序不可颠倒：R0 先做是因为特性装配点是**全局机器化门禁**（`coreBoundary` 要求每个已声明特性立刻具备完整装配点），且快照测试与 i18n 门禁同样是全局的，后做会让 R1–R3 的每次 `npm run check` 都红。

外部前置：R1 的**偏好半边**依赖 I27 R0–R3（`E20` 登记、三命令、`extConfService` 与 `defineToolConfig`）合入；**条目半边不依赖 I27**（`notes.db` 自建、六命令自建、`E21` 自述，E10）。I27 未落地时 R0 与 R1 的条目半边可先行，但 R1 的整体验收、以及 R2 / R3 不得开始——R2 的 store 动作直接调用 R1 的服务层，缺服务层时 `npm run check` 必然报未解析导入，不存在可独立合入的「纯内存部分」（E12）。

---

## 13. 验收

### 13.1 静态

| 编号 | 断言 |
|---|---|
| V1 | `npm run i18n:index` 后再 `npm run check` 全绿（含 registry / i18n 五道 / contract） |
| V2 | `npm run test` 全绿；新增三个前端测试文件在列；`cargo test`（在 `src-tauri` 目录跑，含 `assistant-notes` 的 `notes` 内联单测与 `assembly_contract`）全绿 |
| V3 | `git --no-pager diff --name-only` 不含 `src/tools/**`、`src/ipc.rs`、`capabilities/default.json`、`assistant-storage/**`（`db.rs` / `migrations.rs` / `notes.rs` 都不得出现）与 `src/types/*.generated.ts`；`src-tauri/**` 的改动只限 E10 / E11 列出的落点，`cmd/mod.rs` 只多一行 `#[cfg]` 声明（INV12 / INV16） |
| V4 | `npm run contract:gen` 之后 `git status` 无生成物 diff（契约与代码同源，E9） |

### 13.2 单元

| 编号 | 用例 |
|---|---|
| V5 | 上界常量：`NOTE_MAX_TEXT_BYTES` 边界（8191 / 8192 / 8193）；`NOTE_MAX_ENTRIES` 边界（1487 / 1488） |
| V6 | `title` / `excerpt` 派生：空文本、单行、多行、超长、emoji 边界；`excerpt` 取「标题行之后第一个非空行」而非剩余全文折叠 |
| V7 | 服务层：`notes_save` 入参形态（camelCase、`deletedAt` 不出现）、错误前缀 → `saveError` / `loadError` / `operation_failed` 映射、`notes_list` 返回项 `deletedAt` 键恒在（值为 `null`） |
| V8 | 排序：置顶最前、`updated` 与 `created` 两档、同值按 `id`；恢复后 `updatedAt = now` 落到首位 |
| V9 | flush：空文本且从未落库 → 丢弃草稿、不发 IPC；已落库条目被清空 → 照写空串（仍发 IPC） |
| V10 | flush 超限：8193 B → `saveError = "too_large"`、不发 IPC、草稿与 `dirty` 保留 |
| V11 | flush 失败：命令 reject → `dirty` 仍为真、`entries` 不变、`saveError = "save_failed"`；下次 flush 成功后错误清除 |
| V12 | 切换前 flush：切换选中 / 新建 / 删除当前 / 单栏视图切换 / 页面隐藏 / 卸载 六处都触发 flush，失败则动作中止 |
| V13 | 列表操作非乐观更新：软删 / 恢复 / 永久删除 / 清空回收站以返回的 `NoteDto`（或删除数）替换内存，reject 时内存与选中都不变；永久删除后 `scrollTops` 对应键被移除 |

### 13.3 手工

| 编号 | 走查 |
|---|---|
| V14 | 双栏（容器 > 600）：列表 240px + 编辑器，`ToolPage` 960px 上限内无横向滚动，两区各自内部滚动、页面不出现第二根纵向滚动条（TBR1） |
| V15 | 单栏（容器 ≤ 600）：列表 / 编辑器同位置切换，切换控件在工具工具栏内、不遮挡 `ToolPage` 返回箭头；离开再进入保持上次 `view`；切换前有未落库草稿时先 flush |
| V16 | mini 形态（280×420）：启动器点便签不展开窗口，内容单栏、随外层滚动；normal 便签页点标题栏「切到 mini」不弹 `mini.page_unsupported`（N14） |
| V17 | 六色与暗色：暗色下正文对比度 ≥ 4.5:1，`color-mix` 比例按 TBR2 回填 |
| V18 | 行形态：三行信息（标题 / 时间 / 摘要 ≤ 2 行）、行高 64–72px、悬停与选中填充、置顶图标常显、行内删除仅悬停 / 选中出现、分区底色无分隔线、正文列 `68ch`（TBR6） |
| V19 | 搜索：子串 + 大小写不敏感、列表行内命中高亮、无结果文案、`Esc` 清空并退出搜索、编辑器内不高亮（X16） |
| V20 | 工具内快捷键：`Ctrl/Cmd+N` 新建、`Ctrl/Cmd+F` 聚焦搜索；不在工具外触发（X20） |
| V21 | 删除链路：软删 → 回收站 → 恢复（落首位）→ 永久删除 → 清空回收站（二次确认）；回收站条目计入计数与条数上限 |
| V22 | 保存状态：`保存中` / `已保存` / `保存失败` 三态可见，失败错误条常驻且「重试」可用，重试成功后错误条消失 |
| V23 | 滚动位置：切换便签再切回恢复到原位置；重启应用后从顶部开始；`notes.db` 与 `extensions.json` 中均无滚动字段（D17） |
| V24 | R0 走查：开启态工具箱出现便签、分类 `productivity`、顺序为 `timekeeper` → `notes` → `text-diff`；文案键全部有中英两份；`notes-only` 预置只含便签 |
| V25 | 存储页：出现独立 `E21` 条目、体积随写入增长；`E6`（`assistant.db`）体积不因便签增长（§3.1） |
| V26 | slim 构建：工具箱无便签、产物中不含 `tools.notes.*`、运行后不创建 `notes.db`（`assert-feature-absent --feature notes --prefix tools` + 手工确认） |
| V27 | 清空回收站后 `notes.db` 体积可回收（`VACUUM` 后明显下降；未清空时行仍占页） |
| V28 | 加载失败：临时让 `notes.db` 不可读 → `load_failed` 错误条 + 重试，恢复权限后重试成功且不渲染空态 |
| V29 | 真实窗口走查 flush：编辑中最小化 / 切到其它工具 / 关闭再打开，内容均已落库（`visibilitychange` 与卸载两条路径都生效） |