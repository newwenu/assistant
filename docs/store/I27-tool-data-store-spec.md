# I27 — 工具数据集中目录与工具自治存储规格

| 项 | 值 |
|---|---|
| 状态 | 设计规格（v2，取代 2026-11-01 草案） |
| 日期 | 2026-11-27 |
| 类型 | 目录登记 + 所有者契约 + IPC + 前端接入 + 验收 |
| 依据 | CODE-REVIEW-PRINCIPLE（D1 单一职责、D2 无镜像、D4 边界、D5 观测、D6 契约、D11 原子性、D13 失败可见）；CODE-SPLIT-PRINCIPLE（唯一遍历口径） |
| 关联 | I77（`E19` 工具临时区所有者，本文沿用其范式）、I79（`stats_mode` 分档）、I81（目录覆盖规则与「打开目录」）、I85（存储条目管理弹窗）、I61（已归档）、I73（已归档） |
| 一句话 | 新增 `tool-data` 一个受管目录（`E20`），每个前端工具在 `<tool-data>/<tool_id>/` 内**自治**决定文件格式；应用只提供目录、原子读写、限额与观测，**不做可重定位、不做统一数据库、不做加密** |

草案版本（独立 SQLite 库 + SQLCipher 混淆 + 可重定位目录）已整体否决，否决理由逐条见 §11 X1–X3。

---

## 1. 判定

| 编号 | 判定 |
|---|---|
| D1 | 只新增**一个**受管目录 `tool-data`，位置固定为 `<data>/tool-data`，不提供用户重定位、不提供第二个活动根 |
| D2 | 目录下按 `tool_id` 一工具一子目录；**文件格式由工具自决**（JSON / NDJSON / 纯文本均可），应用不定义、不解析 schema |
| D3 | 应用只提供「目录 + 五个窄命令 + 限额」，不镜像任何工具的数据结构，不为任何工具新增表或字段 |
| D4 | 明文 UTF-8 存储，不加密、不混淆、不压缩 |
| D5 | 不建统一数据库：无 SQLite、无 KV 表、无迁移编排 |
| D6 | 登记为 `E20`：`coverage: RecursiveTree`、`stats_mode: Inline`、`risk: Forbidden`、`inventory: true`（§4） |
| D7 | 存储管理器不提供清空：`action: None` / `eligibility: NotEligible` / `reason: UserData`；清空入口在工具自身（§7.4、§8） |
| D8 | v1 只允许**单层文件**，不允许子目录；文件名白名单 + 长度上限（§5.2） |
| D9 | 写入一律**原子替换**（临时文件 + `persist`），读不加锁（§5.3） |
| D10 | `tool_id` 取 `src/tools/framework/registry.ts` 的 `id`，白名单 `[a-z0-9-]`；MCP 工具与 LLM 工具不属本单元 |
| D11 | `tool-data` 是 core 能力，不随 `serial_debug` / `timekeeper` 特性门控（§9） |
| D12 | `serial_debug` 从 `localStorage` 迁入（R3），迁移成功后删除旧键，不留双写（§7.3） |

---

## 2. 现状（事实基线）

| 事实 | 位置 |
|---|---|
| 工具全部是前端组件（`index.tsx` + 可选 `.service.ts`），注册表在 `src/tools/framework/registry.ts`；后端没有「前端工具数据」这个概念 | `src/tools/`、`src/tools/framework/registry.ts` |
| 唯一持久化先例：串口工具的偏好存 `window.localStorage["serial_debug.prefs"]`，内含 `history`（上限 20 条） | `src/tools/serial_debug/localPrefs.ts` |
| `localStorage` 落在 `EBWebView` 条目（`E14`）；其资格判定把 `available` / `missing` 都映射为 `Eligible + DerivedCache` | `src-tauri/src/cmd/storage/entries/eligibility.rs` 的 `webview_eligibility` |
| `tool-results`（`E3`）是 **LLM 工具输出**的落盘缓存，按保留天数过期；`tool-scratch`（`E19`）是 shell 会话临时区 | `runtime/storage/`、`runtime/scratch.rs` |
| `MANAGED_ROOTS` 13 条，`EXPECTED_ENTRY_COUNT = 13`；目录名常量集中在 `dir_name` 并由 `ALL` 枚举（V19 自检） | `src-tauri/src/app_dirs/registry.rs`、`dir_name.rs` |
| `sandbox_host_paths` 把除 `ToolScratch` 外的**全部**受管目录加入沙箱读拒绝列表 | `src-tauri/src/boot/build/tools.rs` |
| 全仓无 `tool_data` 代码（草案未实施） | — |

两条关键推论：

1. 用户数据放进 `localStorage` 会被存储管理器判为「派生缓存、可回收」，用户点一次清理即丢。这是**数据分类错误**，必须在 `E14` 之外另立条目（§3.5）。
2. 工具数据既不是 LLM 工具输出、也不是会话临时物，现有的四类目录都不适合承载（§3.1）。

---

## 3. 边界

### 3.1 与既有受管目录的分工

| 目录 | 内容 | 生命周期 | 写入者 | 存储管理器动作 |
|---|---|---|---|---|
| `tool-results`（`E3`） | LLM 工具输出（供模型重读） | 按保留天数过期 | 工具运行时 | `SweepExpired` |
| `tool-index`（`E4`） | 行索引缓存 | 可重建 | `super_read` | `RebuildCache` |
| `tool-scratch`（`E19`） | shell 会话临时区 | 会话结束 / 用户清空 | shell 工具 | `ClearAll` |
| `tool-data`（`E20`，本文） | 前端工具的**持久状态**（用户产出） | 用户删除为止 | 工具经 IPC | `None`（用户数据） |
| `workspace`（按会话绑定） | 用户工程文件 | 用户决定 | agent 工具 | 不在存储管理器内 |

### 3.2 目录布局

```text
<data>/tool-data/                  # E20 根：AppDirs::tool_data() / managed_path_of(CoreEntry::ToolData)
  serial-debug/
    prefs.json                     # 工具自决格式
  hash-text/
    favorites.json
  <tool_id>/
    <name>
```

- 目录由首次 `write` 创建（`create_dir_all`），**不在启动期预建**：二十个空目录会让存储页出现一批 0 B 假条目，且违背「探测期只读、不创建」的既有纪律。
- 每个工具只能看到自己的子目录：路径由 `tool_id + name` 拼出，调用方无法指定其它工具的目录（§5.2、INV2）。

### 3.3 为什么取消「可重定位」

草案要求「根目录可切到任意路径（含网络盘）」。取消的三条理由：

1. **成本与收益倒挂**。草案为此要交付：位置读 / 写 / 校验三个命令、迁移状态机（校验 → 拷贝 → 切换 → 落盘 → 广播 → 回滚）、`switching` 原子标志、`busy` 错误码、设置页位置分组、三处配置同步 + `contract:gen`。而工具数据的量级是「每工具一个 JSON、几十 KiB」。
2. **观测与对账失效**。活动根可指向任意目录后，「登记路径」≠「实际扫描路径」，「登记值 − 扫描值」的减法必然产生假余量；草案只能把 `inventory` 关成 `false` 来掩盖。取消重定位后路径唯一同源，`inventory: true` 得以保留——工具数据仍能被存储页观测与对账（D6）。
3. **失败面全部落在低价值数据上**。跨盘拷贝中断、目标不可写、UNC 路径规范化、网络盘锁语义，这些风险换来的是「把几十 KiB 的偏好放到另一块盘」，且草案自己列了 5 个未验证前提。

### 3.4 为什么取消「统一数据库 + 混淆」

- **形态差异**：串口偏好是「单份 JSON、整体读改写」，而列表型工具是「按时间排序、增量追加 + 搜索」。统一 KV 表会让追加型工具整份重写（写放大）；专用表又要求应用镜像工具的 schema——工具是前端组件，类型定义在前端（`SerialPrefs`），后端镜像意味着每改一个工具字段都要动 Rust 与 `contract:gen`，直接违反 D2 / D3。
- **固定密钥是安全剧场**：`bundled-sqlcipher` + 编译期常量密钥不承诺抵抗逆向，却把 cipher 参数集变成 **on-disk format**：改一次 pragma，已有用户库就打不开，且报错形似「文件损坏」。为「低敏感度的工具偏好」承担格式冻结成本不划算。
- **明文的代价正是优点**：用户与开发者能直接读、能手工修、能 diff。这在本场景是特性而非缺陷（D4）。

### 3.5 为什么不用 `localStorage`

`E14` 的资格判定把 localStorage 归为「派生缓存、可回收」（`webview_eligibility`），用户清理 WebView 缓存即丢；且它与真正的浏览器缓存同条目，无法只保护工具数据。数据分类错误只能靠「换目录」解决，不能靠「加保护标记」解决。

---

## 4. 目录登记 `E20`

### 4.1 常量与枚举

```rust
// src-tauri/src/app_dirs/dir_name.rs
pub const TOOL_DATA: &str = "tool-data";
// 同时并入 ALL（V19 的枚举清单自检）

// src-tauri/src/app_dirs/registry.rs
pub enum CoreEntry {
    // ...
    /// `E20`：前端工具自治存储（本文 §4）
    ToolData,
}
// ALL 末尾追加 Self::ToolData
// id(): Self::ToolData => "E20"
const EXPECTED_ENTRY_COUNT: usize = 14;
```

`roots.rs` 加 getter（与 `tool_scratch()` 同形）：

```rust
pub fn tool_data(&self) -> PathBuf {
    self.path_for(dir_name::TOOL_DATA)
}
```

### 4.2 登记行

```rust
ManagedRoot {
    entry: CoreEntry::ToolData,
    key: "tool-data",
    scope: RootScope::Data,
    segments: &[dir_name::TOOL_DATA],
    coverage: RootCoverage::RecursiveTree,
    owner: "ToolDataStore",
    stats_mode: StatsMode::Inline,
    risk: RiskTier::Forbidden,
    inventory: true,
}
```

### 4.3 字段取值理由

| 字段 | 取值 | 理由 |
|---|---|---|
| `scope` | `Data` | 工具状态是用户产出，应随应用数据一起备份 / 迁移；`Local` 根是「机器本地、可丢」语义（`E12`/`E13`/`E14`） |
| `coverage` | `RecursiveTree` | 目录内是 `<tool_id>/<file>`，只扫首层会漏掉全部内容；同时登记表的 `openable` 由覆盖规则派生为真（I81），存储页自动获得「打开目录」而无需第二份声明 |
| `stats_mode` | `Inline` | 限额给出**结构性上界**（≤ 64 文件 × 工具数，百级条目），遍历在毫秒级；与 `E5`（有 `MAX_ASSET_BYTES` 上界 → `Inline`）同构。若实测超出 500 ms 预算，按 I79 的分档规则改 `Deferred`，**不得**调大预算 |
| `risk` | `Forbidden` | 工具数据是用户产出，存储管理器不得提供任何自动或手动回收 |
| `inventory` | `true` | 路径唯一、登记与扫描同源（D1 的直接收益）；不计入对账则全部落入「未认领余量」 |
| `owner` | `"ToolDataStore"` | 与 `E3`/`E19` 同款展示标签，且本条目**有**同名真实所有者（§5） |

### 4.4 穷尽 match 补齐清单（由编译器点名）

| 文件 | 改法 |
|---|---|
| `src-tauri/src/cmd/storage/entries/decl.rs` | `static_for` 加 `CoreEntry::ToolData`：`action: None`、`eligibility: NotEligible`、`reason: UserData`、`policy: 默认`、`auto_active: false`、`counts_self_logs: false`、`note: Some("工具数据由各工具自行管理；清理入口在各工具页面")` |
| `src-tauri/src/cmd/storage/entries/eligibility.rs` | `ToolData` 并入「其余 core 条目」分支（无动态资格） |
| `src-tauri/src/cmd/storage/reclaim/execute.rs` | `executor_action` 返回 `None`；`execute` 的 match 把 `ToolData` 并入「无执行器」组 |
| `src-tauri/src/cmd/storage/sample/mod.rs` | `SampleInputs` 加 `tool_data: Option<Arc<dyn ToolDataStore>>` |
| `src-tauri/src/cmd/storage/sample/collect.rs` | 注入 `boot::tool_data(app).ok()`；`owner_missing` 的 match 加 `Some(CoreEntry::ToolData) => tool_data.is_none()` |
| `src-tauri/src/cmd/storage/sample/rows.rs` | 新增 `sample_tool_data`：`store.stats()` → `from_dir_stats`；`reclaimable = None` |
| `src-tauri/src/cmd/storage/open_dir.rs` | 测试的 key 列表加 `"tool-data"`（生产逻辑零改动） |
| `src/settings/pages/storage/lexicon.ts` | `ENTRY_NAME_KEYS` 加 `"tool-data": "settings.storage.entries.names.tool_data"` |
| `src/i18n/locales/zh-CN.json`、`en-US.json` | `names.tool_data`（「工具数据」/「Tool data」） |

### 4.5 自动获得、无需改代码的两个既有行为

- **打开目录**：登记表的 `openable` 只判 `coverage` 是否单文件（I81），`E20` 自动可开；目录不存在时按钮不渲染（I81 的「空目录不给入口」判据）。
- **沙箱读拒绝**：`sandbox_host_paths` 把除 `ToolScratch` 外的全部受管目录加入读拒绝列表，`E20` 自动进入。即 **LLM 工具读不到工具数据**——这是预期（工具数据可能含用户隐私），不需要为它开洞，也不要在该函数里特判。

---

## 5. 所有者契约

### 5.1 位置与形状

新增 `src-tauri/crates/assistant-tools/src/runtime/tool_data.rs`，与 `scratch.rs` 并列，`runtime/mod.rs` 加 `pub mod tool_data;`。

放在 `assistant-tools` 而非 `assistant-storage` 的三条理由：

1. 复用 crate 内**唯一**的遍历口径：`runtime/storage/mod.rs` 已 `pub(crate) use tree::{dir_tree_stats, ...}`，`DirStats` 也是 `pub`；换 crate 就要复制一套 `read_dir` 遍历，违反 CODE-SPLIT 与 I61 G4「统计与回收不得各说一套」。
2. `tempfile` 已是该 crate 的正常依赖（`assistant-storage` 只有 dev 依赖）。
3. `sample/rows.rs` 的 `from_dir_stats` 直接接受 `DirStats`，零适配层。

```rust
pub trait ToolDataStore: Send + Sync {
    fn root(&self) -> &Path;
    fn list(&self, tool_id: &str) -> Result<Vec<ToolDataFile>, ToolDataError>;
    fn read(&self, tool_id: &str, name: &str) -> Result<Option<String>, ToolDataError>;
    fn write(&self, tool_id: &str, name: &str, content: &str) -> Result<ToolDataFile, ToolDataError>;
    fn delete(&self, tool_id: &str, name: &str) -> Result<bool, ToolDataError>;
    fn clear_tool(&self, tool_id: &str) -> Result<ToolDataClearReport, ToolDataError>;
    fn stats(&self) -> Result<DirStats, ToolDataError>;
}
```

实现 `FileToolDataStore`，装配期创建**唯一**实例（与 I77 C5 同理：两侧各 `new` 一份会让建目录与观测落到不同基根）。

契约五条：

1. `stats` 必须走 `dir_tree_stats`，不得自写 `read_dir` 循环。
2. `read` 返回 `Option`：`None` = 文件不存在（正常空态），`Err` = 读失败。调用方据此区分「首次使用」与「故障」。
3. `clear_tool` 只删 `root/<tool_id>/` 下的子项，保留该工具目录本身，且不碰其它 `tool_id` 目录。
4. 不提供 `set_root` / `migrate` / `relocate`：不可重定位（D1）。
5. 不提供 `path()` / `open()`：前端不直接接触文件系统（§6.2）。

### 5.2 路径校验（安全边界）

| 项 | 规则 |
|---|---|
| `tool_id` | 长度 `1..=32`；字符 `[a-z0-9-]`；不以 `-` 开头或结尾。来源是 `src/tools/framework/registry.ts` 的 `id`（现有最长 `base64-string-converter` 为 23 字符，全部满足） |
| `name` | 长度 `1..=64`；字符 `[A-Za-z0-9._-]`；不以 `.` 开头；不等于 `.` / `..`；不含路径分隔符 |
| 保留名 | 拒绝 Windows 保留设备名（`CON`/`PRN`/`AUX`/`NUL`/`COM1..9`/`LPT1..9`），大小写不敏感，含带扩展名形态（`con.json`） |
| 拼串 | 只允许 `root.join(tool_id).join(name)`，校验在拼串**之前**完成 |
| 不做 | 不做 `canonicalize`（目标可能不存在，且 Windows 上会引入 `\\?\` 前缀差异，破坏与登记路径的相等断言） |
| 单层 | `name` 不含分隔符即天然单层；v1 显式拒绝子目录（§11 X4） |

理由：命令入参来自 webview，必须视为不可信输入；`tool_id` 决定目录归属，允许 `..` 就能越界读写其它工具的数据。

### 5.3 原子写

固定顺序：

```text
create_dir_all(parent)
  -> NamedTempFile::new_in(parent)
  -> write_all
  -> sync_all
  -> persist(path)
```

- 与 `os/tools/agent_write/atomic.rs` 的 `write_atomically` 是**同一机制**，但**不复用其函数**：那个函数绑定「编码转码 + 读取回执 + 大小闸 + 五道闸」，属「写用户文件」的策略；工具数据是「写自己的状态」，不需要转码与回执。机制相同、策略不同，各持一份实现；共享收敛列为 OQ1。
- 覆盖已存在文件是常规操作（工具整体重写 `prefs.json`），不要求先读。
- 读不加锁：`persist` 保证替换原子性，并发读要么见旧内容、要么见新内容，不会读到半写文件。

### 5.4 限额

| 限额 | 值 | 依据 |
|---|---|---|
| 单文件 | 256 KiB | 工具状态是偏好 / 历史片段；串口 `history` 上限 20 条、单条为一段发送文本 |
| 单工具文件数 | 64 | 防止把目录当数据库用；新建文件前先计数 |
| `read` 返回 | ≤ 256 KiB | 与单文件上限一致，避免超大内容经 IPC 进 webview |
| `tool_id` | 32 字符 | 现有 id 最长 23 |
| `name` | 64 字符 | 文件名可读性上限 |

超限返回 `TooLarge` / `TooManyFiles`，**不截断**：静默截断会让工具读到半份 JSON（INV7）。

### 5.5 并发

- 同一进程内 `write` / `delete` / `clear_tool` 共用一把 `Mutex<()>` 写锁；`read` / `list` / `stats` 不加锁。
- 命令层一律 `tauri::async_runtime::spawn_blocking`（与 `open_storage_entry_dir` 同形），不阻塞异步运行时。
- 不做跨进程锁：应用已启用 `single-instance` 插件，第二个实例不会同时运行。
- 不做 per-tool 锁：写操作稀疏（用户点保存），一把锁的争用可忽略；per-tool 锁表的复杂度不划算（OQ2）。

### 5.6 错误

```rust
pub enum ToolDataError {
    InvalidToolId,
    InvalidName,
    TooLarge { limit: u64 },
    TooManyFiles { limit: u32 },
    Io(String),
}
```

wire 映射：命令返回 `Result<T, String>`，字符串为 `"<code>: <detail>"`（如 `"invalid_name: contains separator"`）。前端只按前缀分流（`invalid` / `too_large` / `too_many` / `io`），详情进日志，不解析。

---

## 6. IPC

### 6.1 命令表

| 命令 | 入参 | 出参 | 语义 |
|---|---|---|---|
| `tool_data_list` | `toolId` | `ToolDataEntryDto[]` | 该工具目录下的文件；目录不存在 → 空数组，不建目录 |
| `tool_data_read` | `toolId`, `name` | `string \| null` | 不存在 → `null`（不报错） |
| `tool_data_write` | `toolId`, `name`, `content` | `ToolDataEntryDto` | 原子替换，返回写后元数据 |
| `tool_data_delete` | `toolId`, `name` | `bool` | 不存在 → `false` |
| `tool_data_clear` | `toolId` | `ToolDataClearDto` | 清空该工具目录的子项，返回 `removed` / `failed` |

DTO 定义在 `src-tauri/crates/assistant-protocol/src/tool_data.rs`：

```rust
pub struct ToolDataEntryDto {
    pub name: String,
    pub bytes: u64,
    pub modified_at: i64,   // 秒，与 EntrySample 的 oldest_at / newest_at 同口径
}

pub struct ToolDataClearDto {
    pub removed: u32,
    pub failed: u32,
}
```

- 输出 DTO 的 `Option` 不加 `skip_serializing_if`（键恒在、值 `null`）。
- 新模块要在 `assistant-protocol/src/lib.rs` 加 `pub mod tool_data;` 与 `pub use tool_data::*;`，并在 `tests/protocol_bindings.rs` 注册两条 `decl`，然后跑 `npm run contract:gen`。
- 入参名沿用仓库约定：Rust 侧 snake_case（`tool_id`），前端 `invoke` 传 camelCase（`toolId`），与 `delete_attachments` / `attachmentIds` 同款。

### 6.2 不提供「返回目录路径」命令

前端在 webview 内没有文件系统权限（未装 fs 插件）；返回路径只会诱导前端用 `fetch` / `asset://` 绕过校验。接触磁盘的入口**只有**上面五个命令。用户要直接看文件时走存储页的「打开目录」（`E20` 自动可开，§4.5）。

### 6.3 注册

- `src-tauri/src/cmd/tool_data/mod.rs`：5 个 `#[command]`。
- `src-tauri/src/cmd/mod.rs`：`mod tool_data; pub use tool_data::*;`。
- `src-tauri/src/ipc.rs`：`generate_handler!` 追加 5 行。

---

## 7. 前端接入

### 7.1 `src/services/desktop/toolDataService.ts`

五个函数 + 类型 `ToolDataEntry`，内部用 `tauriInvoke`。错误按 §5.6 的前缀转成 `ToolDataError`（`invalid` / `tooLarge` / `tooMany` / `io`），供工具展示。

### 7.2 `src/tools/framework/toolStorage.ts`

```ts
export interface ToolStorage<T> {
  load(): Promise<T>;
  save(value: T): Promise<void>;
  clear(): Promise<void>;
}

export function defineToolStorage<T>(
  toolId: string,
  file: string,
  defaults: T,
  parse: (raw: unknown) => T,
): ToolStorage<T>;
```

- `load`：`read` 为 `null` → 返回 `defaults`（不写盘）；解析失败 → 返回 `defaults` 并 `log.warn`，**不删除**损坏文件（留给用户与开发者排查，OQ3）。
- `save`：`JSON.stringify` 后 `write`；序列化失败（循环引用）直接抛给工具。
- 不做自动防抖 / 自动保存：写时机由工具决定。
- `parse` 必须做兜底（缺字段补默认、类型不符回落），因为文件可能被用户手工编辑。

### 7.3 `serial_debug` 迁移（R3）

- `localPrefs.ts` 的 `loadPrefs`：先 `tool_data_read("serial-debug", "prefs.json")`。
  - 文件存在 → 直接使用，不再看 localStorage。
  - 文件不存在 → 读旧键 `localStorage["serial_debug.prefs"]`；解析成功则**先写文件**，写成功后 `removeItem`；写失败则保留旧键并照常使用（下次再试）。
- `savePrefs` 改为 `tool_data_write`；localStorage 读路径整段删除，不留双写。
- 不需要迁移标记文件：判据是「目标文件不存在 + 旧键存在」，天然幂等。
- `__tests__/localPrefs.test.ts` 改为 mock `toolDataService`，补三条用例（首次迁移、写失败保留旧键、文件存在不读旧键）。

### 7.4 清除入口

- v1 只在串口工具的工具栏加「清除保存的偏好」一项（调 `clear()` + 重置为 `defaults`）。
- 不给存储管理器加按钮（D7）；不给「全局清空工具数据」入口——一个工具的入口不该有删掉全部工具数据的破坏力（X5）。

---

## 8. 存储管理器表现

| 面 | 表现 |
|---|---|
| 观测 | `E20` 行显示整目录字节 / 文件数 / 最早最晚时间，`Inline` 现场采样 |
| 回收 | `action: None` / `eligibility: NotEligible` / `reason: UserData`；管理弹窗只显示原因与「打开目录」，无清理按钮 |
| 打开目录 | `canOpenDir: true`（由 `coverage` 派生）；目录不存在时按钮不渲染 |
| i18n | 名称键 `settings.storage.entries.names.tool_data`；原因文案复用既有 `reason.userData`；`note` 为后端中文字面量（与 `E5`/`E14` 的 note 同形态） |

---

## 9. 与可选特性构建

- `tool-data` 的目录常量、`E20` 登记、所有者、五个命令**全部无条件编译**。
- `serial_debug` 由 `#[cfg(feature = "serial_debug")]`（后端）与 `__SERIAL_DEBUG_ENABLED__`（前端注册表）门控。特性关闭时：目录为空、`E20` 显示 `missing`、五个命令仍存在但无消费者。
- 禁止把 `tool_data` 命令放进 `serial_debug` 的 `#[cfg]`：否则前端在关闭该特性的构建里调用会得到「命令不存在」，而注册表已在编译期剔除该工具——两侧本不需要耦合（D11）。

---

## 10. 不变量

| 编号 | 不变量 |
|---|---|
| INV1 | 目录位置唯一：`<data>/tool-data`，无配置项、无重定位、无第二个活动根 |
| INV2 | 工具隔离：任何命令只能访问 `root/<tool_id>/` 下的单层文件；`tool_id` 与 `name` 校验先于拼串 |
| INV3 | 工具自治：应用不解析、不校验、不迁移任何工具文件的内容 |
| INV4 | 明文：不加密、不混淆、不压缩 |
| INV5 | 不可回收：`E20` 的 `action` 恒为 `None`；存储管理器不得删除工具数据；`clear_tool` 只由工具自身触发 |
| INV6 | 原子写：任何写入要么完整生效、要么完全不变 |
| INV7 | 限额硬拒绝：超限返回错误，不截断、不静默丢弃 |
| INV8 | 登记一致：`dir_name::ALL` 含 `TOOL_DATA`、`MANAGED_ROOTS` 含 `E20`、`EXPECTED_ENTRY_COUNT == 14`，V19 自检通过 |

---

## 11. 拒绝方案

| 编号 | 方案 | 拒绝理由 |
|---|---|---|
| X1 | 可重定位根目录（旧草案的核心设计） | §3.3 |
| X2 | SQLCipher + 固定密钥混淆（旧草案的加密设计） | §3.4 |
| X3 | 统一 SQLite + `tool_kv` 表（旧草案的存储设计） | §3.4 |
| X4 | 允许子目录 / 任意相对路径 | 需逐段校验与「目录 vs 文件」判定，v1 无需求；放开后再收紧会破坏既有布局 |
| X5 | 存储页一键清空全部工具数据 | 一个工具的入口不该有全库破坏力（D7） |
| X6 | 继续用 `localStorage` | 被 `E14` 判为派生缓存，清理即丢（§3.5） |

---

## 12. 实施批次

| 批次 | 内容 | 门禁 |
|---|---|---|
| R0 目录与登记 | `dir_name.rs` 常量 + `ALL`；`registry.rs` 的 `CoreEntry::ToolData` / `ALL` / `id()` / `EXPECTED_ENTRY_COUNT` / 登记行；`roots.rs` 的 `tool_data()`；§4.4 的登记与采样补齐（含 `open_dir.rs` 测试 key）；`lexicon.ts` + 两份 locale | `cargo test`（V19 自检）、`npm run typecheck` |
| R1 所有者与命令 | `assistant-tools/src/runtime/tool_data.rs` + `runtime/mod.rs`；`assistant-protocol/src/tool_data.rs` + `lib.rs` + `tests/protocol_bindings.rs`；`cmd/tool_data/mod.rs`、`cmd/mod.rs`、`ipc.rs`；`boot/build/storage.rs` 装配唯一实例、`boot/access.rs` 加 `tool_data(app)`；`sample/{mod,collect,rows}.rs` 接入观测 | `cargo fmt`、`cargo test`（cwd = `src-tauri`）；`npm run contract:gen` 后 `typecheck` |
| R2 前端服务 | `src/services/desktop/toolDataService.ts`；`src/tools/framework/toolStorage.ts` + 单测（mock 服务） | `npm run lint`、`npm run test` |
| R3 串口迁移 | `localPrefs.ts` 改道 + 迁移逻辑 + 清除入口；`__tests__/localPrefs.test.ts` 改造 | `npm run test`（含三条迁移用例） |

R0 必须先于 R1：登记表是编译期常量，`EXPECTED_ENTRY_COUNT` 与穷尽 match 会在 `cargo check` 阶段点名全部漏改点；先把登记补齐，R1 的所有者才有落点可观测。R3 可独立回退（只涉及一个工具的偏好读写）。

---

## 13. 验收

静态：

- [ ] V1 `npm run contract:gen` → `npm run typecheck` → `npm run lint` → `npm run test`；`cargo fmt` → `cargo test`（cwd = `src-tauri`）
- [ ] V2 V19 三条自检通过；`EXPECTED_ENTRY_COUNT == 14`；`dir_name::ALL` 含 `TOOL_DATA`

单元（Rust，`tempfile`）：

- [ ] V3 路径校验：`tool_id` 非法（大写 / 空格 / `..` / 超长 / 空）、`name` 非法（`..`、`/`、`\`、绝对路径、`con.json`、超长）全部返回 `Invalid*`，且**不创建任何文件**
- [ ] V4 越界：`tool_id = "serial-debug"` 无法读写 `tool-data/hash-text/x`（拼串结果固定在该工具目录下）
- [ ] V5 原子写：写入后 `list` 元数据正确；覆盖已有文件成功；`persist` 失败注入不留下半写目标文件
- [ ] V6 限额：256 KiB + 1 字节 → `TooLarge`；第 65 个文件 → `TooManyFiles`
- [ ] V7 清空：`clear_tool("a")` 删掉 `a/` 下全部文件、保留 `a/` 本身、**不碰** `b/`；`removed` / `failed` 正确
- [ ] V8 统计：`stats()` 与 `dir_tree_stats` 同口径（文件数 / 字节 / 最早最晚时间）
- [ ] V9 空态：目录不存在时 `list` → 空数组、`read` → `None`、`stats` → `count == 0`，且**不创建目录**
- [ ] V10 观测：`sample_tool_data` 的 `reclaimable == None`；`E20` 的 `action == None` / `eligibility == NotEligible` / `reason == UserData`
- [ ] V11 打开目录：`open_target("tool-data")` 等于 `<data>/tool-data`；对不存在目录 `probe_openable` 返回 `false` 且不创建
- [ ] V12 沙箱：`sandbox_host_paths` 含 `<data>/tool-data`
- [ ] V13 前端迁移：三条用例通过（首次迁移、写失败保留旧键、文件存在不读旧键）

手工：

- [ ] V14 存储页出现「工具数据」行，大小与数量正确；管理弹窗无清理按钮、有「打开目录」
- [ ] V14 串口工具改波特率 → 关闭重开 → 偏好保留
- [ ] V14 删除 `tool-data/serial-debug/prefs.json` → 重开工具 → 回到默认值，不报错
- [ ] V14 清理 WebView 缓存（`E14`）→ 工具偏好**仍在**（证明已脱离 localStorage）
- [ ] V14 目录设为只读 → 保存失败有提示，不崩溃、不产生半写文件

---

## 14. 未决

| 编号 | 问题 |
|---|---|
| OQ1 | `temp + persist` 与 `agent_write/atomic.rs` 是否收敛到一处（当前两份实现：机制相同、策略不同） |
| OQ2 | 是否改 per-tool 写锁（当前一把全局写锁） |
| OQ3 | 工具文件解析失败时是否自动备份损坏文件（当前保留原文件 + 回落默认值） |
| OQ4 | `name` 是否允许单层子目录（当前拒绝） |
| OQ5 | 是否需要「工具数据总量」上限（当前只有单文件与单工具文件数） |