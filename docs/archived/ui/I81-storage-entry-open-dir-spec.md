# I81 — 存储条目目录打开规格

| 项 | 值 |
|---|---|
| 状态 | 已实施（R0–R3 全部落地；OQ1–OQ9 全部已决，OQ7 / OQ9 由 I84 落地；V13 真机点击待人工） |
| 日期 | 2026-11-27 |
| 类型 | 设计规格（能力判据、命令契约、前端契约、不变量、验收） |
| 依据 | [CODE-REVIEW-PRINCIPLE](../../principle/CODE-REVIEW-PRINCIPLE.md) D1（确定行为）、D2（契约单一来源）、D3（失败可分类）、D4（职责边界）、D11（安全与隐私）；[CODE-SPLIT-PRINCIPLE](../../principle/CODE-SPLIT-PRINCIPLE.md)（模块职责）；[doc-naming-spec](../../store/doc-naming-spec.md)（本文文件名） |
| 关联 | I77 工具临时区所有者规格（已归档）OQ4：本文落地该保留条目，并取代其「只对 `RootScope::Local` 开放」的启发式（§13）；[I79 存储条目异步统计规格](./I79-storage-entry-stats-mode-spec.md)：`stats_mode` 与本文 `open_dir` 正交，互不改动；[I80 保险库审计摄取规格](../vault/I80-vault-audit-ingest-spec.md)：`E11` 已删除，分区条目以本文 §3.3 为准；I61 存储管理器规格（已归档）：沿用「管理器是唯一发起通道、owner 是唯一执行者」与「core 不感知功能名」；I67 存储余量对账规格（已归档）：本文不改对账口径；I44 应用目录管理规格（已归档）§6.4：配置目录的「既有例外」与本文 §3.5 相邻缺陷相关，按 OQ7 方案 A 收编为 `Config` 基根；[I85 存储条目管理弹窗规格](./I85-storage-entry-manage-dialog-spec.md)：I85 R3 迁移本文 §6.2 的渲染落点（`EntryTable` → 管理弹窗），本文判据 `registry::openable`、命令契约、`canOpenDir` 字段与 V6–V12 全部不变 |
| 影响范围 | 后端：`src-tauri/src/app_dirs/registry.rs`（新增 `openable`）、`src-tauri/src/cmd/storage/entries/view.rs`（`open_dir` 字段）、`src-tauri/src/cmd/storage/open_dir.rs`（新增）、`src-tauri/src/cmd/storage/mod.rs`、`src-tauri/src/ipc.rs`、`src-tauri/src/cmd/storage/entries/assemble.rs`、`src-tauri/crates/assistant-protocol/src/storage.rs`；文档：`docs/ARCHITECTURE.md` §5.2（结构树补两条目录）；前端：`src/services/desktop/storageService.ts`、`src/settings/pages/storage/{EntryTable.tsx, EntryBlock.tsx, entryColumns.ts, useOpenDir.ts（新增）, __tests__/fixtures.ts, __tests__/entryOpenDir.test.ts（新增）}`、`src/settings/styles/settings.css`、i18n 两份 locale、`src/types/protocol.contract.ts`（生成）。**不改**：`src-tauri/src/app_dirs/roots.rs`、`src-tauri/src/cmd/storage/section.rs`、`src-tauri/src/feature_plugins/vault_plugin.rs`、`src-tauri/tests/support/fake_section.rs`、`assistant-vault` crate。**无新增 crate、无新增第三方依赖**（复用已注册的 `tauri_plugin_opener`） |
| 一句话 | 在存储管理器条目行提供「打开目录」入口：后端新增只收条目 `key` 的命令，路径由登记表拼出；条目是否可开由**登记表已有的结构事实**（`coverage`）派生，不新增任何逐条声明。 |

**文档性质**：设计规格。本文只定判据、契约与不变量，不记进度。

**编号约定**：`D1–D13` 判定、`INV1–INV11` 不变量、`X1–X10` 拒绝方案、`R0–R3` 实施批次、`OQ1–OQ9` 开放问题、`V1–V16` 验收判据。跨文档引用带文档前缀（`I77 OQ4`、`I79 §3.2`），裸写 `§` 指本文。本文中的「必须 / 禁止」为可验收约束。

---

## 1 现状与缺口

### 1.1 链路中已经存在的部分（事实）

| 环节 | 现状 | 位置 |
|---|---|---|
| 条目身份 | core 13 条登记在 `MANAGED_ROOTS`（`key / scope / segments / coverage / inventory / stats_mode / risk`），分区条目由功能 crate 自述 | `src-tauri/src/app_dirs/registry.rs`、`src-tauri/src/cmd/storage/section.rs` |
| 结构事实 | `segments` 已给出落点段序列、`coverage` 已区分单文件 / 目录（`SingleFile` / `SelfFilesOnly` / `RecursiveTree`）；两者都在登记表里，且由 `validate_registry` 校验 `key == segments.join("/")` | `src-tauri/src/app_dirs/registry.rs` |
| 统一视图 | `views(&sections)` 产出 core + 分区**同一份**清单；`find_by_key` 按 `key` 精确匹配，core 与分区同一入口 | `src-tauri/src/cmd/storage/entries/view.rs` |
| core 拼串 | `managed_path_of(entry)` 是 core 条目唯一拼串点；未登记即 panic（编译期常量，未登记属代码错误） | `src-tauri/src/app_dirs/roots.rs` |
| 分区拼串 | 不需要：分区条目不开放，命令不读 `SectionRegistry`（D10） | — |
| 打开目录能力 | `open_workspace_dir` 已用 `tauri_plugin_opener::open_path` 打开**目录**，入参只有 `conversation_id` | `src-tauri/src/cmd/workspace.rs` |
| 打开文件范式 | `open_attachment` 同形：入参只有 id，「不可打开」返回 `Ok(false)` 而非 `Err`，IO 与 opener 失败才 `Err` | `src-tauri/src/cmd/storage/mod.rs` |
| 权限 | `capabilities/default.json` 已含 `opener:default`；`gen/schemas/desktop-schema.json` 已暴露 `opener:allow-open-path` | `src-tauri/capabilities/default.json` |
| 命令注册校验 | 前端字面量命令与 `ipc.rs` 注册表做双向差集 | `src/services/__tests__/commandNames.test.ts`、`src/test-utils/rustCommands.ts` |

### 1.2 缺口（三项，缺一不可）

1. **无命令**：没有「条目 `key` → 打开其落点目录」的命令。
2. **无判据函数**：登记表里没有任何代码回答「这条是否可打开」。`coverage` 只被用来分采样与回收口径，从未被读作「有无目录可打开」；`risk` 只说「回收风险」，`scope` 只说「哪个基根」——后两者都不等于可打开性（§3.4.2 反例）。
3. **无 wire 能力位**：`StorageEntryDto` 不带「这条能不能开」的信息，前端只能靠白名单猜。

### 1.3 不可动约束

| # | 约束 | 依据 |
|---|---|---|
| C1 | 管理器是唯一发起通道、owner 是唯一执行者：打开目录是**只读观测**，不得写入任何文件，也不得替代 owner 的回收职责 | I61 存储管理器规格（已归档）§3 三分 |
| C2 | 前端不得传路径：可达集合必须由后端收窄为「登记表落点」 | I77 OQ4 ① |
| C3 | 打开功能不得改写观测语义：`availability` 的取值与含义保持不变，`open_dir` 是独立字段 | I79 §5.2 |
| C4 | 可打开性不得成为**第二份需要与 `segments` / `coverage` 同步维护的事实**：结构事实已经唯一决定目录形态，再逐条写 `bool` 就是双写 | §3.4 |

---

## 2 判定

| # | 判定 | 依据 |
|---|---|---|
| D1 | 「打开目录」= 用系统文件管理器打开条目的**落点目录**。不是应用内文件浏览，不是「打开文件」，不是「在文件夹中显示文件」 | §5 |
| D2 | 「能否打开」由**结构事实派生**：core 侧 = `coverage != SingleFile`（单条判据，无祖先条款）；分区侧恒不可开。禁止逐条 `open_dir: bool` 登记 | §3.1、§3.4、X2 |
| D3 | 派生只在 `registry::openable()` 一处；`EntryView.open_dir` 是唯一消费点。**禁止**放进 `EntryStatic`（`entries/decl.rs`）与 `EntryDecl`：那两张表回答「能不能回收」，与「能不能打开」无关 | §4；同 I79 D3 理由 |
| D4 | 单文件条目不开放：`openable == true` 蕴含 `coverage != SingleFile` | §4.1；单文件没有「对应目录」语义 |
| D5 | 命令入参**只有** `key`；路径由后端按登记项拼出；禁止接受任何路径参数 | §5.3；`open_path` 在 Windows 上是 `ShellExecute`，传可执行文件即执行 |
| D6 | 校验强度按**路径来源**分级：受管目录只判 `is_dir`，**不做 `canonicalize`** | §5.2 |
| D7 | 落点不存在 / 不是目录 / 未登记 / 不可开 / 属分区 → `Ok(false)`；`metadata` 的其它 IO 错误、基根解析失败、opener 失败 → `Err` | §5.4；与 `open_attachment` 同形 |
| D8 | 打开是纯读操作：**不创建目录**、不写盘、不改任何登记状态 | §7 INV4 |
| D9 | 前端只在 `canOpenDir === true` 时**渲染**按钮（不是禁用）；按钮可见性与 `availability` 无关 | §6.2；`missing` 不改变可见性（INV6） |
| D10 | 分区条目恒不可开：core 侧不写任何分区 `key` 字面量，命令不读 `SectionRegistry`（分区 `key` 在 `registry::find` 即落空） | §3.3、§5.5；沿用 I61 G17(b) |
| D11 | 祖先与子条目**各自可开**、各开自己的落点（`attachments` 与 `attachments/derived` 是两个不同目录）；同时不存在两条落点相同的条目（`key` 唯一 ⇒ `segments` 唯一）。**不设**「同一落点收敛到祖先」条款 | §3.1、§7 INV8；子条目让给祖先后用户无从知道该点哪一行 |
| D12 | 新增 core 目录条目时，可开集合单测判红，必须在 PR 里明确「开放」或「不开放」；**禁止**只改测试期望值放行 | §4.5 |
| D13 | 路径权威方向：**谁执行写入，谁决定落点**。登记表只镜像执行者的落点，禁止「基根自填 + 段取自 owner」的半填；两者冲突时改登记表声明，不改 owner 的写入行为。校验必须用执行者**独立算出**的路径作 oracle，**禁止**把登记表实现成对 owner hook 的委托（那会让契约测试恒真） | §3.6；`VaultConf` 覆写 `get_conf_dir()` 的先例（`assistant-vault/src/conf.rs`） |

---

## 3 开放集合与判据

### 3.1 判据

> **属 core 登记表 + 目录型（`coverage != SingleFile`）→ 开放。**

两条同时满足才可开；判据只读登记表，不读磁盘、不读配置、不参与运行期推断。

分区条目不在 `MANAGED_ROOTS`，两条判据都不命中，因此恒不可开（D10）。

实质条件只有一条（目录型）。曾经考虑的「无更短可开祖先」条款已删除：祖先与子条目是两个**不同**落点，子条目让给祖先后，用户在「附件预览缓存」这一行看不到按钮，也无从知道该去点上一行「附件文件」——而这行本身是有清理按钮的可见行，空缺无法自解释。「两个按钮弹同一窗口」的顾虑则由 `key` 唯一性（`validate_registry` 强制 `key == segments.join("/")`）构造性排除（D11、§4.1）。

### 3.2 core 13 条归属

| 条目 | `key` | `scope` | `coverage` | 可开 | 判据说明 |
|---|---|---|---|---|---|
| `E1` | `attachments` | `Data` | `SelfFilesOnly` | **true** | 目录型 |
| `E2` | `attachments/derived` | `Data` | `RecursiveTree` | **true** | 目录型；与 `E1` 是两个不同落点，各自可开（D11） |
| `E3` | `tool-results` | `Data` | `RecursiveTree` | **true** | 目录型 |
| `E4` | `tool-index` | `Data` | `SelfFilesOnly` | **true** | 目录型 |
| `E5` | `mascot-assets` | `Data` | `RecursiveTree` | **true** | 目录型 |
| `E6` | `assistant.db` | `Data` | `SingleFile` | **false** | 单文件（D4） |
| `E12` | `logs` | `Local` | `RecursiveTree` | **true** | 目录型 |
| `E13` | `crashes` | `Local` | `RecursiveTree` | **true** | 目录型 |
| `E14` | `EBWebView` | `Local` | `RecursiveTree` | **true** | 目录型 |
| `E15` | `config.json` | `Data` → `Config`（OQ7） | `SingleFile` | **false** | 单文件（D4）；实际基根 `dirs::config_dir()`（§3.5、§3.6.3） |
| `E17` | `orb-config.json` | `Data` → `Config`（OQ7） | `SingleFile` | **false** | 单文件（D4）；实际基根 `dirs::config_dir()`（§3.5、§3.6.3） |
| `E18` | `mascot-config.json` | `Data` → `Config`（OQ7） | `SingleFile` | **false** | 单文件（D4）；实际基根 `dirs::config_dir()`（§3.5、§3.6.3） |
| `E19` | `tool-scratch` | `Local` | `RecursiveTree` | **true** | 目录型（I77 OQ4 的原始诉求） |

合计：**9 条可开 / 4 条不可开**（4 条全是单文件）。其中 `logs`（`tauri-plugin-log`）与 `EBWebView`（WebView2 profile）由外部组件自持，仍**开放**（OQ4 已决，§11.1）。

**9 个可开条目落在 9 个不同目录**：`key` 恒等于 `segments.join("/")` 且 `key` 唯一（`validate_registry` 强制），因此 9 条 `segments` 两两不同、落点两两不同。`E1` 与 `E2` 是父/子关系（树距离 1），但打开的是两个不同目录（`attachments` / `attachments/derived`）。因此 **9 个按钮 = 9 个窗口**，不存在两个按钮弹同一目录。

### 3.3 分区条目

分区条目不参与派生，也不新增字段：`EntryView.open_dir` 在 `section_view` 里恒为 `false`。

| 条目 | `key` | `coverage` | 可开 | 理由 |
|---|---|---|---|---|
| `E7` | `security/security.db` | `SingleFile` | **false** | 单文件 + 安全域 |
| `E8` | `security/backups` | `RecursiveTree` | **false** | 安全域：备份含明文/密文历史副本 |
| `E9` | `security/vault` | `RecursiveTree` | **false** | 安全域：保险库条目目录 |
| `E10` | `security/recovery` | `RecursiveTree` | **false** | 安全域：恢复临时文件 |
| `E16` | `security/vault-config.json` | `SingleFile` | **false** | 单文件 + 安全域 |

`E8` / `E9` / `E10` 是目录型却不可开，这正是 §3.4「单条规则跨 core / 分区不成立」的活反例：安全域默认关闭必须是**构造上的**（分区根本不进入派生），而不是登记出来的。

### 3.4 为什么不再逐条登记

#### 3.4.1 结构事实已经是唯一来源

`segments` 决定落点在哪、`coverage` 决定是文件还是目录。这两条合起来已能回答「有没有目录可打开」；再写一个 `open_dir: bool`，等于把同一事实抄第二份——改 `segments` 忘改 `bool`、或新增条目只改一处，都会静默漂移，而编译器与现有自检都发现不了。

#### 3.4.2 三条「看起来能派生」的规则，各错在哪

| 候选规则 | 反例 | 后果 |
|---|---|---|
| `risk != Forbidden` | `logs` 是 `Forbidden`、`crashes` 是 `Low`、`EBWebView` 是 `Medium` | 排障最需要的 `logs` 被关掉；`risk` 只用于派生 `confirmation` |
| `coverage != SingleFile`（单条规则同时作用于 core 与分区） | `security/backups` / `vault` / `recovery` 都是 `RecursiveTree` | 三个安全目录全部暴露 |
| `scope == Local` | `attachments` / `tool-results` / `mascot-assets` 都是 `Data` | 用户最想打开的目录被关掉（I77 OQ4 ② 的启发式在显式判据出现后已无必要） |

第三条反例说明：错的不是「派生」本身，而是**派生范围没分层**。把规则拆成「core 按目录形态派生」+「分区整体不进派生」之后，反例就落进了 D10，不再是否决理由——这也是第二条候选规则最终被采用（作为**唯一**判据）的原因，它的反例同样只由分层消解。

#### 3.4.3 成本对比

| | 逐条 `bool` 登记 | 结构派生（本文） |
|---|---|---|
| 新增字面量 | 18 处（core 13 + 分区 5） | 0 |
| 需要同步维护的事实 | 2 份（`segments`/`coverage` + `bool`） | 1 份 |
| 新增目录条目时要改的地方 | 登记 + `bool`（两处，漏一处不报错） | 0（集合锁单测判红，强制人工确认，D12） |
| 分区需要额外字段 | 是（`SectionEntry.open_dir` + 适配器映射 + 夹具） | 否 |
| 分区拼串入口 | 需要 `path_of_segments` | 不需要 |
| 命令依赖 | `AppHandle` + `SectionRegistry` | 仅 `key` |

#### 3.4.4 安全性没有退化

安全边界从「18 个值」换成「1 条结构判据 + 1 道集合锁测试」，且判据是默认拒绝：

1. **分区默认关**：不是登记成 `false`，而是分区根本没有进入派生。
2. **单文件排除**：`SingleFile` 是回收 / 统计口径，同时恰好是「没有目录可打开」的准确判据。
3. **集合锁**：单测逐条断言可开集合恰为 §3.2 的 9 个 `key`。新增目录条目立刻判红，逼人显式确认，而不是自动开放（D12）。

### 3.5 相邻缺陷（本文不改，但需记录）

| 缺陷 | 影响 | 本文的处理 |
|---|---|---|
| `E15` / `E17` / `E18` 登记为 `RootScope::Data`，实际读写落点是 `dirs::config_dir()`（`assistant-config::json_config::get_conf_dir`） | Windows / macOS 上两个基根重合，看不出来；Linux 上 `~/.local/share` 与 `~/.config` 不重合，导致这三条采样恒 `missing`、沙箱拒读清单漏三条真实路径 | **不影响本规格**：三条都是 `SingleFile`，在任何基根下都不可开。修法已决（OQ7）：`RootScope` 补 `Config` 基根、三条 `scope` 改 `Config`（§3.6.3） |
| `docs/ARCHITECTURE.md` §5.2 结构树缺 `tool-index/` 与 `tool-scratch/` | 读者看不到 V12 中两个按钮对应的目录 | 本文 §13 列入必改；`config_dir/` 段原标注为「不归 `AppDirs` 拼串」的既有例外，OQ7 落地后改为「`Config` 基根，由 `AppDirs` 拼串」 |

### 3.6 判据可信度前提（修法另立规格，本文只记录）

本文判据只有一条 `coverage != SingleFile`，**可信度全部集中在这一个字段上**。派生消掉了双写漂移，代价是风险从「两处不一致」变成「单点不可证伪」。`validate_registry` 只验内部自洽——条数、`key == segments.join("/")`、`key` 唯一、首段有 `dir_name` 常量或 owner 放行；它不验任何一条声明与磁盘事实是否一致。

#### 3.6.1 外部校验覆盖 7 / 13

当前唯一的外部校验是 `src-tauri/src/app_dirs/registry.rs` 的 `segments_first_matches_roots_getters`，覆盖 7 / 13 条：

| 覆盖状态 | 条目 | 说明 |
|---|---|---|
| 已锁（7） | `attachments` / `tool-results` / `tool-index` / `mascot-assets` / `assistant.db` / `logs` / `crashes` | 断言与 `AppDirs` getter 同值 |
| 未锁（3） | `attachments/derived` / `EBWebView` / `tool-scratch` | `EBWebView` / `tool-scratch` 有专用 getter（`webview_profile()` / `tool_scratch()`）；`attachments/derived` 无专用 getter（owner 自持 `derived/`，管理器不拼该路径），只能走 `managed_path_of(CoreEntry::AttachmentsDerived)` 对照；三者均无对照断言。`"derived"` 是登记表里唯一不经 `dir_name` 常量的裸字面量 |
| 已证伪（3） | `config.json` / `orb-config.json` / `mascot-config.json` | 登记 `Data`，实际落 `assistant-config` 的 `get_conf_dir()`（`dirs::config_dir()`）；Windows / macOS 两基根同值而掩盖，Linux 上暴露（§3.5） |

#### 3.6.2 权威方向：谁执行写入，谁决定落点

同一张登记表里存在**两种相反的权威方向**，且没有裁决者——这才是 `E15` / `E17` / `E18` 出错的机制原因：

| 条目类型 | 谁决定落点 | 方向 | 现状 |
|---|---|---|---|
| 目录型（`E1`–`E5`、`E12`–`E14`、`E19`） | `AppDirs` 从登记表拼串后**注入**给 owner（`boot/build/attachments.rs`、`boot/build/tools.rs`、`plugins.rs` 的日志 target） | 登记表 → owner | 正确 |
| 配置文件型（`E15` / `E17` / `E18`） | owner 自己调 `ConfGroup::get_conf_dir()`（`assistant-config` 默认实现 = `dirs::config_dir()` + `APP_IDENTIFIER`），`boot/conf.rs` 也只问 owner | owner 自持 | **声明与事实不符** |
| 分区配置（`vault-config.json`） | owner 自持，但**覆写** `get_conf_dir()` 使其等于分区首段（`assistant-vault/src/conf.rs`，`SectionRegistry::register` 校验） | owner 对齐声明 | 正确（先例） |

`E15` / `E17` / `E18` 的登记是**半填**：`segments` 取 owner 的 `FILE_NAME`（文件名信 owner），`scope` 由登记表自填 `Data`（基根信自己）。一个落点由两个权威拼成，出错不是偶然。三个后果：

1. **沙箱拒读清单静默丢三条**：`boot/build/tools.rs` 遍历 `MANAGED_ROOTS` 取 `managed_path_of`，末尾 `retain(|path| path.exists())` 把拼错的 `data_dir/config.json` 当作「未创建」正常丢弃，没有任何报错。
2. **Linux 上采样恒 `missing`**：`~/.local/share` 与 `~/.config` 不重合。
3. **Windows / macOS 上永远看不见**：两基根同值，错误被平台巧合掩盖。

机制原因：`owner` 被 G17(a) 降级为纯展示标签（`entries/view.rs` 注释「只做展示，不参与路由」，并有 `owner_labels_are_not_routing_tokens` 单测禁止它成为路由 token），于是「谁写」这条本可证伪「写在哪」的线索被封死。判定见 D13：执行者定路径 → 声明者镜像 → 测试以执行者为 oracle。

#### 3.6.3 修法：登记表补 `Config` 基根（方案 A）

| # | 改点 | 内容 |
|---|---|---|
| 1 | `app_dirs/registry.rs` | `RootScope` 增 `Config`；`E15` / `E17` / `E18` 的 `scope` 改 `Config`，`segments` 仍取 owner 的 `FILE_NAME`（仍零字面量）；三条 `inventory` **保持 `true`**（本文原写 `false`，[I84](../infra/I84-managed-root-config-base-spec.md) §3.6 已推翻：Windows / macOS 上 `config` 与 `data` 基根同值，文件真实出现在 `data` 首层，设 `false` 会把「已对账」变成「未对账」假告警） |
| 2 | `app_dirs/roots.rs` | `AppDirs` 增 `config: PathBuf`；`DirError` 增 `ConfigDirUnavailable`；`resolve()` 用 `dirs::config_dir().join(APP_IDENTIFIER)`；`join_segments` 增 `Config` 臂 |
| 3 | `with_bases` | 两参签名保留（`with_bases(data, local)` = `with_bases_and_config(data.clone(), local, data)`，与 Windows / macOS 生产环境基根同值），11 处调用点（`tests/storage_reclaim.rs` 1、`tests/storage_inventory.rs` 4、`cmd/attachment.rs` 2、`boot/build/tools.rs` 1、`cmd/storage/open_dir.rs` 1、`app_dirs/registry.rs` 单测 1、`app_dirs/roots.rs` 单测 1）零改动；`resolve()` 内部那一处改调 `with_bases_and_config(data, local, dirs::config_dir() + APP_IDENTIFIER)`（不计入 11 处），另加「`config` 基根 ≠ `data` 基根」单测 |
| 4 | `StorageLayerDto` | 增 `Config`（`assistant-protocol/src/storage.rs`）；`RootScope` 五处穷尽匹配处置见 [I84](../infra/I84-managed-root-config-base-spec.md) §3.4——`roots.rs::join_segments` 增 `Config` 臂；`entries/assemble.rs` 与 `inventory/classify.rs` 的 `layer_of` **收敛为一处** `From<RootScope>` 实现（原写「各增一臂」）；`inventory/walk.rs` 首层匹配增 `Config => continue`（配置条目不在 `data` / `local` 首层定位）；`cmd/storage/open_dir.rs` 单测的 `match root.scope` 增 `Config` 臂。`inventory/cache.rs::totals_dto` **不改**（合计仍只含 `data` / `local`）；`feature_plugins/vault_plugin.rs::map_scope` **不改**（`VaultScope` 只有 `Data` / `Local`）；前端 `lexicon.ts` 的 `LAYER_KEYS` 与两份 locale 的 `settings.storage.entries.layer.config` 同步 |
| 5 | 测试 | 13 / 13 拆两组（详见 [I84](../infra/I84-managed-root-config-base-spec.md) §3.7）：**A 组**扩展现有 `segments_first_matches_roots_getters` 到 10 条（注入基根，期望值为测试内字面量）——补 `attachments/derived`（无专用 getter，actual 走 `managed_path_of(CoreEntry::AttachmentsDerived)`，不复制 `"derived"` 字面量）/ `EBWebView`（`webview_profile()`）/ `tool-scratch`（`tool_scratch()`）；**B 组**新增 3 条独立 oracle（用 `AppDirs::resolve()` 对照 `<AppConf as ConfGroup>::get_conf_path()` 等，**今天即红，红本身是缺陷证据**）。另加「`config` 基根 ≠ `data` 基根时路径跟随 `config`」单测 |

收益：沙箱拒读清单补回三条真实路径；Linux 采样恢复；详情面板 `layer` 不再谎称「数据层」；外部校验从 7 / 13 到 13 / 13。

**不采用「登记表委托 `get_conf_path()`」（方案 B）**：那会让 registry 与 owner 由同一段代码算出路径，`registry == owner` 恒真，OQ9 想要的「登记表之外的外部来源」自动消失——校验变成同义反复。方案 A 保留两条**独立**实现（`AppDirs` 与 `assistant-config` 各自算一次 `config_dir`）并交叉验证，这才是可证伪的结构。代价是基根被写两处，但基根是**策略**（配置放哪）而非数据字面量，且被第 5 项测试锁住。

#### 3.6.4 对本文的结论

对本文的影响：可开集合 9 条里 6 条已锁、3 条有 getter 但无对照断言（`attachments/derived` / `EBWebView` / `tool-scratch`），且 `attachments/derived` 的可开性只取决于 `coverage: RecursiveTree`，与落点是否拼对无关——落点拼错时命令只会因 `is_dir` 失败返回 `Ok(false)`，不会误开其它目录。因此**本文结论不依赖那 6 条未锁 / 已证伪条目**，但必须成立两个前提：

1. **9 条可开条目的 `coverage` 声明为真**（实际是目录）。若某条实际是文件却登记为目录，按钮会出现、点击返回 `Ok(false)`，用户看到「目录不存在」——错误被推迟到运行期，且归因错误。
2. **`segments` 拼出的落点等于 owner 的真实写入点**。这条今天没有任何测试保证（`owner` 被明令禁止参与路由，见 `src-tauri/src/cmd/storage/entries/view.rs` 的 G17(a) 注释），只能人工核对；§3.6.3 第 5 项落地后由测试保证（[I84](../infra/I84-managed-root-config-base-spec.md) §3.7 的 A / B 两组，13 / 13）。

修复路径不在本文范围（OQ7 与 OQ9 并入同一份独立规格）：§3.6.3 的五项改动，加跨 crate 消费点契约测试（日志 target、崩溃 install、`data_directory`、索引 / 临时区 / 工具产物根），把 `owner` 从展示标签升级为可校验承诺。两项都不新增第二份事实，只是给已有声明配上登记表之外的外部来源。

---

## 4 结构与派生

### 4.1 `registry::openable`

```rust
/// 该登记项是否提供「打开目录」入口（I81 D2 / D4 / D10）。
///
/// 单条结构判据：目录型（`coverage != SingleFile`）。
/// 只读登记表：不读磁盘、不读配置、不产生第二份事实。
pub fn openable(root: &ManagedRoot) -> bool {
    root.coverage != RootCoverage::SingleFile
}
```

单条比较，无遍历、无表扫描；不引入缓存、不新增字段。**不接收登记表参数**：判据不再依赖其它条目（祖先条款已删），负例单测直接构造伪造 `ManagedRoot` 调用即可（§4.4），无需注入伪造表。

**为什么没有「祖先条款」**（§3.1、D11）：若 `attachments/derived` 因 `E1` 而不可开，用户在这一行看不到按钮，也无从知道该去点上一行；而这行本身有清理按钮、是可见行，空缺无法自解释。删掉条款后「点哪行开哪个目录」，而「两个按钮弹同一窗口」由 `key` 唯一性构造性排除。

### 4.2 `EntryView.open_dir`

`EntryView` 新增 `pub open_dir: bool`：

- `core_view`：`open_dir: registry::openable(root)`；
- `section_view`：`open_dir: false`（D10，不读任何分区自述字段）。

视图是装配、采样、对账、回收的唯一结构，打开能力也走这一份，不另建查找。

### 4.3 `StorageEntryDto.can_open_dir`

```rust
pub struct StorageEntryDto {
    // ...既有字段不变
    /// 该条目是否提供「打开目录」入口（I81）。键恒在，值恒为 `bool`。
    pub can_open_dir: bool,
}
```

输出 DTO 字段不加 `skip_serializing_if`（键恒在）。改后必须 `npm run contract:gen:protocol` 重新生成 `src/types/protocol.contract.ts`；**禁止手改生成文件**。

### 4.4 自检与单测

| 层 | 检查 | 位置 |
|---|---|---|
| 集合锁 | `openable == true` 的 `key` 恰为 §3.2 的 9 条（逐条断言，改判据 / 增删条目即判红） | `registry.rs` 内联测试 |
| 父/子同开 | `E1` 与 `E2` 均 `openable == true`，且 `E2.segments` 严格扩展 `E1.segments`（若「祖先条款」被重新引入即判红） | `registry.rs` 内联测试 |
| 负例 | 构造 `coverage: SingleFile` 的伪造条目（`segments` 为目录名）→ `openable == false` | `registry.rs` 内联测试 |
| 分区侧 | `section_view` 产出的 `open_dir` 全 `false`（含 `E8` / `E9` / `E10` 三个目录型条目） | `entries/view.rs` 内联测试 |

`validate_registry` **不新增**校验项：可开性由派生得到，没有可被写错的字面量，也就没有需要判红的字面量。安全性由「集合锁 + 父/子同开」两道单测承担：前者锁开放面，后者锁「祖先不吞子条目」这一决策。

### 4.5 新增 core 目录条目时的行为

新增一个目录型 core 条目（`coverage != SingleFile`）时，它**自动进入可开集合**，集合锁单测随即判红。此时必须在同一 PR 里二选一：

1. **开放**：把新 `key` 加入集合锁期望值，并在 §3.2 增行；
2. **不开放**：本期没有排除机制，需先在本规格增补排除判据（例如安全域条目改由分区自述），**不得**只改期望值以外的测试放行。

这是本文唯一的「自动放宽」点，用构建期红灯换取人工决策；违反即在 review 中拦下（D12）。

---

## 5 路径解析与命令契约

### 5.1 拼串唯一

`AppDirs::managed_path_of(entry)` 仍是 core 条目唯一拼串点，内部私有 `join_segments` 仍是唯一段遍历实现。本文**不新增** `path_of_segments`：分区条目不开放，命令只接受 core `key`，因此不存在「没有 `CoreEntry` 身份」的拼串需求。

若将来要开放某个分区条目，必须先补 `(scope, segments)` 拼串入口与该分区的可开声明——那是一次独立扩展，不在本期（OQ2）。

### 5.2 校验强度按来源分级

| | 工作区根（`open_workspace_dir`） | 受管目录（本文） |
|---|---|---|
| 路径来源 | 数据库里的用户字符串 | 编译期常量登记表 |
| 可能被篡改 | 是 | 否 |
| 校验 | 绝对 + `canonicalize` + `is_dir`（`tool_setup::validate_workspace_root`） | **只 `is_dir`** |
| 不 `canonicalize` 的理由 | — | 目录暂不可达时会把「能打开」误判成「不能打开」；网络盘上会长时间阻塞（`cmd/workspace.rs` 已记录该坑） |

### 5.3 命令

位置：`src-tauri/src/cmd/storage/open_dir.rs`（新增）。`mod.rs` 只加 `mod open_dir;` 与 `pub use`；命令独立成文件，因为「打开受管目录」与「采样 / 对账 / 回收」是互不相关的变化原因（`CODE-SPLIT-PRINCIPLE` §1）。

命令拆成两个纯函数 + 一行装配，**必须如此**：命令体自己 `AppDirs::resolve()` 且直连 `open_path`，则 V10–V12 的「临时目录 + 注入基根」没有可调用入口，单测还会真的弹出资源管理器。落点判定因此从命令体里取出。

```rust
/// 身份判定：`None` = 未登记、不可开，或属分区（D5 / D10）。
///
/// 纯函数：不碰磁盘、不碰 Tauri 状态，单测可直接调用（V6 / V8 / V9）。
fn open_target(key: &str) -> Option<&'static ManagedRoot> {
    let root = registry::find(key)?;
    registry::openable(root).then_some(root)
}

/// 落点判定：`Ok(false)` = 不存在或不是目录；`Err` = 其它 IO 错误（D6 / D7）。
///
/// 路径由调用方给（生产 = `managed_path_of`，单测 = 临时目录），因此 V10–V12 可直接
/// 用任意路径驱动。**不调 `open_path`**：调了单测就会开窗；也不创建目录（INV4）。
fn probe_openable(path: &Path) -> Result<bool, String> {
    match std::fs::metadata(path) {
        Ok(meta) => Ok(meta.is_dir()),
        // 不存在与「不是目录」同为不可打开（`open_attachment` 同形）。
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(e.to_string()),
    }
}

#[command]
pub async fn open_storage_entry_dir(key: String) -> Result<bool, String> {
    tauri::async_runtime::spawn_blocking(move || {
        // 先判 key，再解析基根：未知 key 不该因基根失败而变成 Err。
        let Some(root) = open_target(&key) else {
            return Ok(false);
        };

        let dirs = crate::app_dirs::AppDirs::resolve().map_err(|e| e.to_string())?;
        let path = dirs.managed_path_of(root.entry);
        if !probe_openable(&path)? {
            return Ok(false);
        }

        tauri_plugin_opener::open_path(path.as_path(), None::<&str>)
            .map_err(|e| e.to_string())?;
        Ok(true)
    })
    .await
    .map_err(|e| e.to_string())?
}
```

要点：

1. **无 `AppHandle`**：命令不读 `SectionRegistry`，分区 `key` 在 `registry::find` 即落空（D10）。
2. **判据 / 拼串 / 副作用三段分离**：`open_target` 只做身份，`managed_path_of` 只拼串（命令内不出现段字面量），`probe_openable` 只判落点，`open_path` 是唯一副作用且**只留在命令体**——这是 V10–V12 可测的前提。
3. **只判 `is_dir`**（D6）；`NotFound` 与「不是目录」合并为 `Ok(false)`，其它 IO 错误升为 `Err`。
4. 全程不创建目录、不写盘（D8）。

注册：`src-tauri/src/ipc.rs` 的 `generate_handler!` 增加 `cmd::open_storage_entry_dir` 一行。core 命令无需 ACL 声明（`build.rs` 只为 `feature_plugins` 派生权限）。

### 5.4 返回值语义

| 情形 | 返回 | 前端行为 |
|---|---|---|
| `key` 未登记 / 属分区 / 条目不可开 | `Ok(false)` | 警告提示（正常态，见 §6.3） |
| 落点不存在 / 不是目录 | `Ok(false)` | 同上 |
| `metadata` 其它 IO 错误（如权限） | `Err` | 错误提示（带原因） |
| 基根解析失败 | `Err` | 错误提示（带原因） |
| `open_path` 失败 | `Err` | 错误提示（带原因） |
| 成功 | `Ok(true)` | 不提示 |

「不存在」**不升格为错误**（D7）：`logs` / `crashes` / `tool-results` / `tool-scratch` 在首次使用前本就不存在，这是正常态而非故障。

### 5.5 分区 key 的行为

命令对任何分区 `key`（如 `security/vault`）一律返回 `Ok(false)`，**即使磁盘上该目录存在**。判据不是「目录在不在」，而是「登记表里有没有这条 core 身份」。这样「安全域默认关闭」是构造性的：将来新增分区无需在 core 侧登记任何字面量，也不会被误开（INV7）。

---

## 6 前端契约

### 6.1 服务

`src/services/desktop/storageService.ts` 新增：

```ts
openStorageEntryDir: (key: string): Promise<boolean> =>
  invoke<boolean>("open_storage_entry_dir", { key }),
```

### 6.2 按钮渲染

`src/settings/pages/storage/EntryTable.tsx`：

- props 新增 `onOpenDir: (key: string) => void` 与 `openingKeys: ReadonlySet<string>`。
- 操作单元格改为「打开按钮 + 清理按钮」组合，外层 `span.storage-entry-actions`：
  - `entry.canOpenDir === true` 时渲染打开按钮：`type="text" size="small"`、图标 `FolderOpenOutlined`、`aria-label` 与 `Tooltip` 取 `settings.storage.entries.open_dir_button`；`openingKeys.has(row.key)` 时 `disabled`（防连点）。
  - `canOpenDir === false` 时**不渲染**（不是禁用）：4 条单文件 + 5 条安全域条目（含 3 条目录型）不该出现灰按钮。
  - 该行 `cleanup.kind === "none"` 时仍渲染打开按钮：打开与清理是两个独立能力，不可回收不等于不可打开（`config.json` 这类既不可开也不可清理的行才落到破折号）。
  - 打开按钮与清理按钮同处 `span.storage-entry-actions`；清理按钮的 `disabled` 仍只受 `cleanupBusy` 控制，打开进行中不阻塞清理（两者互不相关）。
- `renderCleanup` 的 `kind === "none"` 分支从「返回破折号」改为「返回 `null`」，破折号上移到组合层兜底：`openButton === null && cleanupNode === null` 时才渲染 `—`。

### 6.3 提示与反馈

| 命令返回 | 提示 | 理由 |
|---|---|---|
| `Ok(true)` | 不提示 | 系统文件管理器窗口本身就是反馈，再弹提示是噪声 |
| `Ok(false)` | `message.warning(open_dir_unavailable)`，4s | 正常态（目录尚未生成 / 落点不是目录），不升格为错误（INV5） |
| `Err(e)` | `message.error(open_dir_failed, { error })`，4s | 带原因，便于排障；`error === null` 时退到 `open_dir_failed_generic` |

按钮只在 `canOpenDir === true` 时出现，因此 `Ok(false)` 在实践中只剩「目录不存在 / 不是目录」两种情形；文案按此写，不写成「该条目不可开」——`security` 组的 `backups` / `vault` / `recovery` 是**可见但无按钮**的目录型条目，若文案声称「条目本身不可开」会与用户看到的目录事实冲突。

### 6.4 `useOpenDir`

位置：`src/settings/pages/storage/useOpenDir.ts`（新增）。与 `useCleanup` 同构：`App.useApp()` 取 `message`、`activeRef` 防重入、`useCallback` 稳定引用；但**不引入状态机**——打开目录没有计划 / 确认 / 执行三阶段，只有「进行中」一个集合。

```ts
export interface OpenDirHandle {
  openingKeys: ReadonlySet<string>;
  openDir: (key: string) => void;
}

export function useOpenDir(): OpenDirHandle {
  const { message } = App.useApp();
  const [openingKeys, setOpeningKeys] = useState<ReadonlySet<string>>(new Set());
  const activeRef = useRef<Set<string>>(new Set());

  const openDir = useCallback((key: string): void => {
    if (activeRef.current.has(key)) return;          // 同一 key 单飞
    activeRef.current.add(key);
    setOpeningKeys(new Set(activeRef.current));

    void (async (): Promise<void> => {
      try {
        const opened = await storageService.openStorageEntryDir(key);
        if (!opened) {
          message.warning(
            translateKey("settings.storage.entries.open_dir_unavailable"),
            4,
          );
        }
      } catch (raw) {
        const detail = errorDetailOf(raw);
        message.error(
          detail === null
            ? translateKey("settings.storage.entries.open_dir_failed_generic")
            : translateKey("settings.storage.entries.open_dir_failed", {
                error: detail,
              }),
          4,
        );
      } finally {
        activeRef.current.delete(key);
        setOpeningKeys(new Set(activeRef.current));
      }
    })();
  }, [message]);

  return { openingKeys, openDir };
}
```

要点：

1. **不做前端兜底判据**：是否可开完全由 `canOpenDir` 决定，hook 不维护 key 白名单（INV11）。
2. **错误文本不复制实现**：`errorDetailOf` 复用 `cleanupFlow.ts` 已有的通用提取函数；`cleanupFlow` 的清理状态机与本文无关，只借这一个纯函数。
3. **不刷新快照**：打开是只读观测，不改任何统计值，因此不触发 `onFinished` / `snapshot.refresh`（与 `useCleanup` 的 `onFinished` 形成对照）。
4. `EntryBlock` 接线：`const openDir = useOpenDir();`，把 `openDir.openDir` 与 `openDir.openingKeys` 透传给 `EntryTable`。

### 6.5 文案

| key | zh-CN | en-US |
|---|---|---|
| `settings.storage.entries.open_dir_button` | 打开目录 | Open folder |
| `settings.storage.entries.open_dir_unavailable` | 该条目的目录不存在或不可打开 | This folder is missing or can't be opened |
| `settings.storage.entries.open_dir_failed` | 打开目录失败：{{error}} | Couldn't open folder: {{error}} |
| `settings.storage.entries.open_dir_failed_generic` | 打开目录失败 | Couldn't open folder |

`open_dir_button` 同时用作 `aria-label` 与 `Tooltip`，不另立 `open_dir_tooltip`：按钮文案已是完整语义。

### 6.6 样式与列宽

| 项 | 现状 | 改为 |
|---|---|---|
| `storage-entry-cleanup` | `display: flex; justify-content: flex-end;` | 保留：仍是右对齐的操作单元格 |
| `storage-entry-actions`（新增） | — | `display: inline-flex; align-items: center; gap: 2px;` |
| `ENTRY_COLUMN_WIDTHS.cleanup` | `minmax(88px, 0.6fr)` | `minmax(104px, 0.65fr)`（两个按钮：`打开目录` 约 48px + `清理` 约 24px + 图标与内边距） |

列宽只动 `cleanup` 一档：`ENTRY_COLUMN_ORDER` 不变，`ENTRY_GRID_TEMPLATE` 由宽度表派生，改一处即生效。

### 6.7 测试与夹具

| 文件 | 改动 |
|---|---|
| `__tests__/fixtures.ts` | `makeEntry` 默认补 `canOpenDir: false`（**R0 落地**，不随 R2：生成类型多出必填字段后 `typecheck` 立刻红）；需要按钮的用例在 R2 显式传 `true` |
| `__tests__/entryOpenDir.test.ts`（新增） | ① 4 个新 i18n 键在 zh-CN / en-US 均存在；② 源码结构断言：`EntryTable.tsx` 的打开按钮渲染分支以 `canOpenDir` 为条件，且 `canOpenDir === false` 时不存在 `disabled` 分支；③ `EntryTable.tsx` 不出现 core `key` 字面量（无白名单） |

仓库无 jsdom 与 `@testing-library/react`（`src/chat/tool/__tests__/panelStructure.test.ts` 已记录该约束），渲染层门禁沿用「源码结构 + 声明」测试，不断言像素（V15）。

---

## 7 不变量

| # | 不变量 | 违反后果 | 护栏 |
|---|---|---|---|
| INV1 | 命令入参只有 `key`：wire 参数集合恒为 `{ key }`，不出现路径、`scope`、`segments` | 构成任意目录打开（Windows 上 `open_path` 即 `ShellExecute`，传可执行文件即执行） | §5.3 签名 + review；X1 |
| INV2 | 可开集合 ⊆ `MANAGED_ROOTS`，且恒等于 `openable == true` 的条目 | 出现登记表之外的落点 | V1 |
| INV3 | `openable` 只在 `registry.rs` 一处实现；`EntryView.open_dir` 与 `can_open_dir` 只是投影 | 两处判据漂移 | V1、V2；§4.4 |
| INV4 | 打开是纯读：不创建目录、不写盘、不改登记 / 缓存 / 配置 | 空目录会被对账扫描算成未登记节点，污染余量 | V10；X9 |
| INV5 | `Ok(false)` 只表示「不可开」，`Err` 只表示「读取 / 打开失败」；`NotFound` 不升格为 `Err` | 前端把正常态当故障弹错 | §5.4；V10–V12 |
| INV6 | `can_open_dir` 与观测态正交：不随 `availability` / `bytes` / `observed_at` 变化，`missing` 行按钮照样可见 | 目录首次使用前按钮消失，用户无从打开 | §6.2；I79 §5.2 |
| INV7 | 分区默认关闭是构造性的：core 侧无分区 `key` 字面量，命令不读 `SectionRegistry` | 新增分区自动被开放 | V5、V7 |
| INV8 | 可开集合内不存在两条落点相同的条目（`key` 唯一 ⇒ `segments` 唯一）；`E1` / `E2` 各自可开、各开自己的目录 | 两个按钮弹同一个窗口 | V2；`validate_registry`；§4.4 父/子同开 |
| INV9 | 登记表不新增「可开」字段：新增条目只改 `segments` / `coverage` 等既有事实 | 双写事实（§3.4.1） | V1；D12 |
| INV10 | `open_dir` 不改 `availability` / `reclaim` / `inventory` / `stats_mode` 的取值与含义 | 观测语义被打开功能牵连 | I79 §5.2；V14 |
| INV11 | 前端不自带可开白名单：按钮可见性完全由 `canOpenDir` 驱动 | 前后端两份判据 | V15 |

---

## 8 拒绝方案

| # | 方案 | 拒绝理由 |
|---|---|---|
| X1 | 前端传路径（`open_storage_dir(path)`） | 任意目录打开漏洞；Windows 上 `ShellExecute` 传可执行文件即执行。可达集合必须由后端收窄为登记表落点（C2） |
| X2 | 逐条 `open_dir: bool` 登记（core 13 + 分区 5） | 18 处字面量、两份同步维护的事实；新增条目漏改一处不报错（§3.4.1 / §3.4.3） |
| X3 | 用 `scope == Local` 派生（I77 OQ4 ② 的启发式） | 关掉 `attachments` / `tool-results` / `mascot-assets`，恰是用户最想打开的目录（§3.4.2） |
| X4 | 用 `risk != Forbidden` 派生 | 关掉 `logs`（`Forbidden`），排障第一现场消失；`risk` 只用于派生 `confirmation` |
| X5 | 把 `coverage != SingleFile` **无差别**作用于 core 与分区（不分层） | 暴露 `security/backups` / `vault` / `recovery` 三个安全目录；分层后（只作用于 core、分区不进派生）由 D10 收口，该判据才成立 |
| X6 | 在 `get_storage_breakdown` 里带 `dirPath`，前端自己调 opener | 路径进 wire、前端成为发起通道（违反 C1 / C2）；路径还会渗进日志与调试面 |
| X7 | 用 `open_path` 打开父目录实现「在文件夹中显示」 | 语义不是「条目的落点目录」（D1）；对 `attachments/derived` 会弹 `attachments`，与它自己的落点不符 |
| X8 | 打开前 `canonicalize`（对齐工作区根校验） | 目录暂不可达会把「能打开」误判成「不能打开」；网络盘上长时间阻塞（§5.2） |
| X9 | 落点不存在时先创建目录再打开 | 违反 D8 纯读；会在 `tool-results` / `tool-scratch` 等落点留下空目录，污染对账扫描 |
| X10 | 为分区条目单独开洞（`SectionEntry.open_dir` + `path_of_segments` + 适配器 + 夹具） | 安全域默认关闭从「构造」退化为「登记」，需逐条复核；改动面翻倍（§3.4.3） |

---

## 9 改动面清单

| 文件 | 改动 |
|---|---|
| `src-tauri/src/app_dirs/registry.rs` | `openable()`（单条判据 `coverage != SingleFile`，不接收登记表参数）；3 项内联单测（集合锁 / 父/子同开 / 单文件负例）；`validate_registry` **不改** |
| `src-tauri/src/cmd/storage/entries/view.rs` | `EntryView.open_dir`；`core_view` 取 `registry::openable(root)`；`section_view` 恒 `false`；分区侧单测 |
| `src-tauri/src/cmd/storage/inventory/classify.rs` | 单测 `section_view()` 的 `EntryView` 字面量补 `open_dir: false`（**R0 编译必需**：`EntryView` 是全字段字面量、无 `..Default`） |
| `src-tauri/src/cmd/storage/entries/assemble.rs` | `build_entry` 填 `can_open_dir: view.open_dir`；单测 `section_entry()` 的 `EntryView` 字面量补 `open_dir: false`（**R0 编译必需**） |
| `src-tauri/crates/assistant-protocol/src/storage.rs` | `StorageEntryDto.can_open_dir`（输出字段不加 `skip_serializing_if`） |
| `src-tauri/src/cmd/storage/open_dir.rs`（新增） | `open_target` + `probe_openable` + `open_storage_entry_dir`；`open_target` 单测（未登记 / 分区 / 不可开 / 可开，V6–V9）+ `probe_openable` 单测（不存在 / 普通文件 / 目录 / 权限错误，V10–V12） |
| `src-tauri/src/cmd/storage/mod.rs` | `mod open_dir;` + `pub use open_dir::*;`（glob 而非单名重导出：`#[command]` 生成的 `__cmd__*` 辅助宏也要一并导出，`generate_handler!` 才解析得到；与 `cmd/vault/mod.rs` 等既有子模块同形） |
| `src-tauri/src/ipc.rs` | `generate_handler!` 增 `cmd::open_storage_entry_dir` 一行 |
| `src/services/desktop/storageService.ts` | `openStorageEntryDir` |
| `src/settings/pages/storage/useOpenDir.ts`（新增） | 单飞 + `openingKeys` + 三档提示（§6.4） |
| `src/settings/pages/storage/EntryBlock.tsx` | 接 `useOpenDir`，透传 `onOpenDir` / `openingKeys` |
| `src/settings/pages/storage/EntryTable.tsx` | 操作单元格组合 + 打开按钮；`renderCleanup` 的 `none` 分支返回 `null` |
| `src/settings/pages/storage/entryColumns.ts` | `cleanup` 列宽 `minmax(88px, 0.6fr)` → `minmax(104px, 0.65fr)` |
| `src/settings/pages/storage/__tests__/fixtures.ts` | `makeEntry` 补 `canOpenDir: false` 默认值（**R0 即需**：生成类型新增必填字段后 `typecheck` 立刻红；`makeEntry` 是全仓唯一 `StorageEntryDto` 字面量构造点） |
| `src/settings/pages/storage/__tests__/entryOpenDir.test.ts`（新增） | i18n 键齐备 + 渲染门禁源码断言（§6.7） |
| `src/settings/pages/storage/storage.css`（当时写在 `settings.css`，后续按域拆分） | `.storage-entry-actions`（I85 已删除，操作列收敛为「管理」单入口） |
| `src/i18n/locales/{zh-CN,en-US}.json` | 4 个 `entries.open_dir_*` 键。**路径随 I82 变化**：若 `I82-slicability-optimization-tasklist.md` 的 P1a（`locales/` 目录化、删除两个单文件）已落地，改写到 `locales/<locale>/settings.json` 的 `settings` 域 |
| `src/types/protocol.contract.ts` | `npm run contract:gen:protocol` 生成（不手改） |
| **不改** | `src-tauri/src/app_dirs/roots.rs`、`src-tauri/src/cmd/storage/section.rs`、`src-tauri/src/feature_plugins/vault_plugin.rs`、`src-tauri/tests/support/fake_section.rs`、`assistant-vault` crate、`src-tauri/capabilities/default.json`（`opener:default` 已含）、`src/services/__tests__/commandNames.test.ts` 与 `src/test-utils/rustCommands.ts`（前者扫源码字面量、后者解析 Rust `generate_handler!`，均自动覆盖）、`src-tauri/tests/assembly_contract.rs`（自动覆盖） |

---

## 10 实施批次

| 批次 | 内容 | 可独立合入 |
|---|---|---|
| R0 | 判据与契约：`registry::openable` + 3 项单测；`EntryView.open_dir`（分区恒 `false`，同步 `view.rs` / `inventory/classify.rs` / `entries/assemble.rs` 三处字面量）；`StorageEntryDto.can_open_dir` + `contract:gen`；`assemble` 接线；`__tests__/fixtures.ts` 补 `canOpenDir: false` | 是（wire 多一字段但前端未消费，页面行为不变；`fixtures.ts` 随同落地，`typecheck` 才不红） |
| R1 | 命令与注册：`open_dir.rs`（`open_target` + `probe_openable` + 命令）+ `mod.rs` + `ipc.rs` + `open_target` / `probe_openable` 单测 | 是（无调用方；命令名双向差集自动通过） |
| R2 | 前端：service / `useOpenDir` / `EntryBlock` / `EntryTable` / 列宽 / CSS / i18n / 需要按钮的用例显式传 `canOpenDir: true` / `entryOpenDir.test.ts` | 否（依赖 R0 的 wire 字段与 R1 的命令，需同版或在其后） |
| R3 | 文档收口：`docs/ARCHITECTURE.md` §5.2 补两条目录；I77 OQ4 状态改为「已落地（I81）」；OQ 结论回填本文 | 是（纯文档） |

批次顺序不可颠倒：R1 依赖 R0 的 `openable`；R2 依赖 R0 的 `canOpenDir` 与 R1 的命令——若 R2 先合入，按钮会对不存在的命令报 `Err`。

---

## 11 开放问题

### 11.1 已决（本次定稿，无待拍板项）

| # | 问题 | 结论 | 理由摘要 |
|---|---|---|---|
| OQ1 | 每个条目是否单独登记「可开」 | **否，改为结构派生** | `coverage` 已唯一决定是文件还是目录，再登记就是双写事实（§3.4） |
| OQ2 | 是否本期开放分区条目 | **否** | 需补 `path_of_segments` 拼串入口与分区可开声明，是一次独立扩展（§5.1、X10） |
| OQ3 | 落点不存在时是否「顺手创建」再打开 | **否** | 违反纯读（D8），且空目录会污染对账扫描（X9） |
| OQ4 | 是否开放「外部组件自持」的 `logs`（tauri-plugin-log）与 `EBWebView`（WebView2 profile） | **是，两条都开放** | 判据只读结构事实、不读 `owner` 归属；要排除它们就得新增「外部组件自持」判据，那是第二份需人工维护的事实（与 OQ1 同理）。风险面已由 D8 / INV4 收口：打开是纯读、不创建、不写盘，剩下的只是用户自己在该目录内动手——属用户自主决定，且两者恰是排障第一现场（§3.2、V1） |
| OQ5 | 详情面板是否也提供打开入口 | **本期不做** | 行操作区已是唯一发起位置；详情面板再加一处会产生第二个发起点（C1）。重开条件见 §11.2 |
| OQ6 | 是否为单文件条目提供「在文件夹中显示」 | **本期不做** | 它打开的是**父目录**，不是条目落点，与 D1 语义冲突（X7 已否掉用 `open_path` 打开父目录来实现它）。与「打开文件命令的安全评估」无关：4 条单文件条目里 3 条落在 `config_dir`（OQ7 的 `Config` 基根不进可开集合），第 4 条 `assistant.db` 的父目录即 `data` 基根，打开它等于把整个数据层做成一个可开身份。要支持它必须先定义「父目录可开」这一新身份，属独立扩展。重开条件见 §11.2 |
| OQ7 | `E15` / `E17` / `E18` 登记 `Data` 但实际落在 `config_dir()` | **已决：方案 A（`RootScope` 补 `Config` 基根），另立规格实施** | 三条都是 `SingleFile`，任何基根下都不可开，不影响本文；但会导致 Linux 上采样恒 `missing` 与沙箱拒读清单漏项。修法要点与「为什么不用登记表委托 owner」见 §3.6.3，承接规格为 [I84](../infra/I84-managed-root-config-base-spec.md)。**这是已判定的缺陷，不是未做需求**——承接与开工条件见 §11.2 |
| OQ8 | 子条目 `attachments/derived` 是否因存在可开的祖先而收敛到祖先后不可开 | **否，各自可开** | 两者是不同落点；子条目让给祖先后该行无按钮也无提示，用户无从知道该点哪一行；「弹同一窗口」由 `key` 唯一性构造性排除（§3.1、D11） |
| OQ9 | 登记表声明的可信度：13 条里 6 条无外部来源可证伪（3 条未锁、3 条已证伪），本文判据完全依赖其中 9 条的 `coverage` 与 `segments` | **已决：与 OQ7 并入同一份独立规格** | 内容 = 外部校验扩到 13 / 13（A 组 10 条锁「登记表 `segments` ↔ 测试内字面量」，B 组 3 条以 owner `get_conf_path()` 为 oracle，§3.6.3 第 5 项）+ 跨 crate 消费点契约测试，承接规格为 [I84](../infra/I84-managed-root-config-base-spec.md) §3.7。本文只声明前提（§3.6.4）。**这是已判定的缺陷**——承接与开工条件见 §11.2 |

无待拍板项。`OQ4` 的拍板结论已回填 §3.2 的开放集表，`V1` 的集合锁是它的护栏：若将来要收回 `logs` / `EBWebView`，改的是 §3.2 与 D-判据（并新增排除事实），而不是在实现里加分支。

### 11.2 未闭环项的重开条件与承接

本表是 §11.1 的补充，只列**没有在本期闭环**的项。「本期不做」若没有触发条件，在长文档体系里等于永久不做；已判定的缺陷则相反——它们不靠需求出现才修，因此**不设触发条件**，只设开工条件。

| # | 项 | 性质 | 重开触发条件 | 承接 |
|---|---|---|---|---|
| OQ5 | 详情面板打开入口 | 范围选择 | 详情面板出现行操作区之外的第二个条目级操作需求（复制路径、定位文件等） | 与 OQ6 合并为「条目操作扩展」规格 |
| OQ6 | 在文件夹中显示 | 范围选择 | 出现真实需求，**且** OQ7 的 `Config` 基根已落地（否则 3 条配置文件的父目录不可开），**且**「父目录可开」身份已定义 | 同上 |
| OQ7 | 三条配置基根错位 | **已判定缺陷** | **不设触发条件**。开工条件 = 本规格 R0–R3 合入后同版或紧随其后，避免登记表与实现长期不一致 | [I84 受管目录配置基根规格](../infra/I84-managed-root-config-base-spec.md)：§3.6.3 五项（其中第 1 项 `inventory` 取值、第 3 项调用点计数 11、第 4 项 `layer_of` 收敛、第 5 项拆 A / B 两组已由 I84 修订）+ 跨 crate 消费点契约测试 |
| OQ9 | 登记表声明可信度 | **已判定缺陷** | **不设触发条件**；与 OQ7 同批 | 同上（I84 §3.7 的 A / B 两组 13 / 13） |

> OQ7 / OQ9 的后果已在发生：Linux 上三条采样恒 `missing`、`boot/build/tools.rs` 的沙箱拒读清单静默丢三条、外部校验只覆盖 7 / 13。因此「另立规格」必须带开工条件，不能只留一句「另立」。

---

## 12 验收判据

| # | 判据 | 验证方式 |
|---|---|---|
| V1 | 可开集合恰为 `attachments` / `attachments/derived` / `tool-results` / `tool-index` / `mascot-assets` / `logs` / `crashes` / `EBWebView` / `tool-scratch` 九条 | `registry.rs` 集合锁单测（逐条断言，改判据 / 增删条目即判红） |
| V2 | 可开集合 9 条 `key` 唯一 ⇒ `segments` 唯一（落点随之唯一）；`E1` / `E2` 各自可开 | `validate_registry` 的 `key` 唯一性 + `registry.rs` 父/子同开单测 |
| V3 | 4 条单文件条目（`assistant.db` / `config.json` / `orb-config.json` / `mascot-config.json`）恒不可开 | 集合锁已覆盖；另加伪造 `SingleFile` 目录名条目的负例 |
| V4 | `attachments/derived` **可开**，落点为 `attachments/derived`（不是 `attachments`） | 集合锁已覆盖；另加父/子同开单测（若「祖先条款」被重新引入即判红） |
| V5 | 分区条目（含目录型 `security/backups` / `vault` / `recovery`）`open_dir` 恒 `false` | `entries/view.rs` 单测 |
| V6 | `open_target` 对未登记 key 返回 `None`，且不触碰磁盘 | 纯函数单测 |
| V7 | `open_target` 对分区 key（如 `security/vault`）返回 `None`，即使磁盘上目录存在 | 纯函数单测 + 临时目录夹具 |
| V8 | `open_target` 对不可开 core key（如 `assistant.db`）返回 `None` | 纯函数单测 |
| V9 | `open_target` 对可开 key 返回 `Some`，且 `managed_path_of` 拼出的路径等于登记表 `segments` 展开 | 单测比对 `AppDirs::with_bases` 注入的路径 |
| V10 | 落点不存在时返回 `Ok(false)`，且探测前后目录仍不存在（不创建） | `probe_openable` 单测（临时基根下不存在的路径）+ 断言执行后仍不存在 |
| V11 | 落点是普通文件时返回 `Ok(false)` | `probe_openable` 单测（临时文件） |
| V12 | `metadata` 返回非 `NotFound` 的 IO 错误时返回 `Err` | `probe_openable` 单测（不可读路径或平台等价物） |
| V13 | 成功时返回 `Ok(true)` 且系统文件管理器打开该目录 | 集成 / 人工：真实环境点击一次，断言窗口落点等于条目目录 |
| V14 | `StorageEntryDto` 恒含 `canOpenDir` 键（`bool` 非 `Option`，键恒在由类型保证）；生成文件无手改 | `npm run contract:verify`（生成差异为空）；另加一条 `serde_json::to_value` 断言 `canOpenDir` 键存在（新写，`protocol` 侧此前无逐字段键断言先例） |
| V15 | 前端只在 `canOpenDir === true` 渲染按钮；`canOpenDir === false` 时不渲染也不出现禁用分支；`EntryTable.tsx` 无 core `key` 字面量 | `entryOpenDir.test.ts` 源码结构断言 |
| V16 | 4 个新 i18n 键在 zh-CN / en-US 均存在；命令名前后端双向差集通过 | `entryOpenDir.test.ts` + `commandNames.test.ts`（自动） |

---

## 13 关联文档修订

| 文档 | 改动 | 时机 |
|---|---|---|
| `I77-tool-scratch-owner-spec.md`（已归档）§9 OQ4（及 §1 D7 状态） | 状态改「已落地（I81）」；删掉「只对 `RootScope::Local` 且非敏感条目开放」的启发式，改为「可开集合由 I81 §3.1 判据决定」 | R3（已落地） |
| `docs/ARCHITECTURE.md` §5.2 结构树 | 补 `tool-index/`、`tool-scratch/` 两条目录；`config_dir/` 段由「不归 `AppDirs` 拼串的既有例外」改为「`Config` 基根，由 `AppDirs` 拼串」（随 OQ7 落地，§3.6.3） | R3 |
| `I79-storage-entry-stats-mode-spec.md`（同目录） | **不改**：`stats_mode` 与 `open_dir` 正交，互不影响取值与含义 | — |
| `../vault/I80-vault-audit-ingest-spec.md` | **不改**：`E11` 已删除，分区条目以本文 §3.3 为准 | — |
| I61 存储管理器规格（已归档）、I67 存储余量对账规格（已归档）、I44 应用目录管理规格（已归档）§6.4 | **不改**：归档文档冻结，本文只引用不复述 | — |

相邻缺陷 `E15` / `E17` / `E18` 的基根不一致不在本文范围内，按 OQ7 另立规格修复（方案 A 已定，要点见 §3.6.3）；本文只保证「三条在任何基根下都不可开」这一结论成立（§3.5）。登记表声明的可信度缺口（13 条中 6 条无外部来源可证伪）同样不在本文范围，按 OQ9 并入同一份独立规格；本文只声明判据成立的前提（§3.6.4）。