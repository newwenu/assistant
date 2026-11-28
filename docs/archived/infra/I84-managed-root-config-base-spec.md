# I84 — 受管目录配置基根规格

| 项 | 值 |
|---|---|
| 状态 | 已实施（V1–V12 全部完成；OQ1–OQ3 已决） |
| 日期 | 2026-11-27 |
| 类型 | 设计规格（基根模型、登记表归位、外部校验、验收） |
| 依据 | [CODE-REVIEW-PRINCIPLE](../../principle/CODE-REVIEW-PRINCIPLE.md) D2（契约单一来源，§3.5 / §3.7 / INV2）、D4（职责边界，§2 D1）、D11（安全与隐私，§1.2 / V5）、D15（平台兼容与国际化，§1.1 / §3.6 / V8）；[CODE-SPLIT-PRINCIPLE](../../principle/CODE-SPLIT-PRINCIPLE.md)（模块职责，§3.4 第 2–3 项 / §3.5）；[doc-naming-spec](../../store/doc-naming-spec.md)（本文文件名） |
| 关联 | [I81 存储条目打开目录规格](../ui/I81-storage-entry-open-dir-spec.md) OQ7 / OQ9：本文承接其 §3.6.3 五项，并修订第 1 项（`inventory` 取值）、第 3 项（调用点计数）、第 4 项（`layer_of` 收敛）、第 5 项（A / B 两组拆分），修订清单见 §10；I67 存储余量对账规格（已归档）§3.5：`inventory = false` 的减法语义，本文 §3.6 据此推翻该取值；[I79 存储条目异步统计规格](../ui/I79-storage-entry-stats-mode-spec.md) §7.2：`complete` 判据口径，本文 V12 断言不受影响；[I83 一致性门禁可消除性设计](../../store/I83-consistency-gate-elimination-design.md) M14：登记表 ↔ getter 对账矩阵，本文 §3.7 是其扩表；M14 的处置（`key` 由 `segments` 派生、getter 一致性判保留）决定 A 组只保留路径对照、把 `key ↔ segments` 子断言交还 M14 |
| 影响范围 | 后端：`src-tauri/src/app_dirs/{registry.rs, roots.rs}`、`src-tauri/src/cmd/storage/{mod.rs, entries/assemble.rs, inventory/{classify.rs, subtract.rs, walk.rs, cache.rs}, sample/rows.rs, open_dir.rs}`、`src-tauri/src/boot/build/tools.rs`（只加断言）、`src-tauri/crates/assistant-protocol/src/storage.rs`、`src-tauri/tests/storage_inventory.rs`；前端：`src/settings/pages/storage/lexicon.ts`、两份 locale、`src/types/protocol.contract.ts`（生成）。**无新增 crate、无新增第三方依赖** |
| 一句话 | 把「配置放哪」从 `Data` 基根的隐含假设里拆出来，成为第三个受管基根 `Config`：三条登记 `scope` 归位、`AppDirs` 增第三基根、`layer` 不再谎称数据层，并以 `assistant-config` 的独立实现作为外部校验来源。 |

**文档性质**：设计规格。本文只定契约、判据与不变量，不记进度。实施顺序见 §6，验收见 §8；任务级进度只在 [I84 tasklist](./I84-managed-root-config-base-tasklist.md) 勾选，两者冲突以本文为准。

**编号约定**：`D1–D8` 判定、`INV1–INV6` 不变量、`R0–R3` 实施批次、`X1–X6` 拒绝方案、`OQ1–OQ3` 已决问题（§7）、`V1–V12` 验收判据。跨文档引用一律带文档前缀（`I81 §3.6.3`、`I67 §3.5`），裸写 `§` 一律指本文。

本文中的「必须 / 禁止」为可验收约束；「应当」为默认做法。

---

## 1 现状与问题

### 1.1 真实落点由执行者决定，登记表已与执行者分叉

| 环节 | 事实 | 位置 |
|---|---|---|
| 执行者 | `ConfGroup` 契约自带默认实现：`get_conf_dir() = dirs::config_dir() + APP_IDENTIFIER`，`get_conf_path() = get_conf_dir() + FILE_NAME` | `src-tauri/crates/assistant-config/src/conf_group.rs` |
| 三个实现 | `AppConf` / `OrbConf` / `MascotConf` 均**未覆写**默认实现，即三条都写在 `dirs::config_dir()` 下 | 同上 |
| 登记表 | `E15` / `E17` / `E18` 的 `scope` 登记为 `RootScope::Data` | `src-tauri/src/app_dirs/registry.rs`（`MANAGED_ROOTS` 三条） |
| 拼串 | `join_segments` 按 `scope` 选基根字段：`Data` → `AppDirs.data`，`Local` → `AppDirs.local`；两个字段由 `resolve()` 从 `dirs::data_dir()` / `dirs::data_local_dir()` + `APP_IDENTIFIER` 得到 | `src-tauri/src/app_dirs/roots.rs` |

基根在不同平台上是否同值，决定了缺陷是否可见：

| 平台 | `data_dir()` | `config_dir()` | 登记表拼出的路径 vs 真实写入点 |
|---|---|---|---|
| Windows | `%APPDATA%`（Roaming） | 同 `%APPDATA%` | 偶然相等 |
| macOS | `~/Library/Application Support` | 同上 | 偶然相等 |
| Linux | `~/.local/share` | `~/.config` | **不等** |

即：这条缺陷在 Windows / macOS 上被「两个基根同值」掩盖，只在 Linux 上暴露。这正是它长期没被发现的原因。

### 1.2 三条已发生的后果

| # | 后果 | 位置 |
|---|---|---|
| 1 | Linux 上三条采样恒 `missing`：`sample_config_file(dirs.managed_path_of(..))` 探的是数据基根下的文件，那里从来没有这三个文件 | 两处采样入口 `cmd/storage/sample/collect.rs`（异步）与 `sample/cache.rs::sample_core`（同步），函数与平台注释在 `sample/rows.rs` |
| 2 | Linux 上沙箱拒读清单静默丢三条：`sandbox_host_paths` 按登记表逐项枚举 `managed_path_of(entry)` 作候选，再 `retain(\|path\| path.exists())`；三条因拼错基根而恒不存在 → 被滤掉，模型可读配置文件。Windows / macOS 上基根同值，拼出的路径存在，`retain` 不会滤掉 | `boot/build/tools.rs` |
| 3 | 登记表外部校验只覆盖 7 / 13：`segments_first_matches_roots_getters` 的对照列表只有 7 条 | `app_dirs/registry.rs` 单测 |

### 1.3 根因

`RootScope` 是二元封闭集合（`Data` / `Local`），把「配置放哪」这条**策略**硬编码成「数据基根」。三条条目照抄了「其余 core 条目都在 `Data`」的模式，而它们的执行者在另一个 crate 里用另一条规则算路径——两条事实从未被交叉验证，所以错的那一条从未被任何测试点名。

---

## 2 判定

| # | 判定 | 理由 |
|---|---|---|
| D1 | **执行者决定落点，登记表镜像执行者** | 写入由 owner 完成，登记表只是观测侧的镜像。镜像与执行者冲突时，改镜像，不改执行者（`assistant-config` 的落点是既有用户数据的位置，改了就要迁移） |
| D2 | **禁止让登记表委托执行者计算路径** | `registry` 若调用 `get_conf_path()`，`registry == owner` 恒真，校验变成同义反复（I81 §3.6.3 已判）。基根必须由两条独立实现各算一次，再交叉验证 |
| D3 | **基根是策略，允许两处独立实现** | `AppDirs` 与 `assistant-config` 各自算 `dirs::config_dir()`。重复的是「配置放哪」这条策略，不是路径字面量；由 §3.7 的交叉测试锁住漂移 |
| D4 | **`RootScope` 增第三值，不新增平行字段** | 若给 `ManagedRoot` 加 `base: BaseRoot` 而保留 `scope`，同一个「落点基根」就有两份事实；穷尽匹配也不再点名 |
| D5 | **wire 层 `StorageLayerDto` 必须增 `Config`** | `StorageEntryDto.layer` 是给用户看的落点标签。三条实际在配置目录，标成「数据层」是事实错误，与 §1.1 是同一个谎 |
| D6 | **三条 `inventory` 保持 `true`**（推翻 I81 §3.6.3 第 1 项的 `false`） | 见 §3.6：`false` 会在 Windows / macOS 上把「已对账」降级成「未对账」假告警，`true` 在 Linux 上只是空转 |
| D7 | **`layer_of` 两处收敛为一处 `From` 实现** | 同一映射在两个模块各写一份 = 双写事实；加 `Config` 时两处都要改，改一处漏一处编译器只报错不纠错 |
| D8 | **配置基根不接入 inventory 首层扫描** | 见 X1。接入意味着第三个基根的遍历、合计与「未登记余量」语义，属独立扩展，不在本规格 |

---

## 3 设计

### 3.1 `RootScope` 三值

```rust
pub enum RootScope {
    Data,
    Local,
    Config,
}
```

三条配置条目的 `scope` 改为 `RootScope::Config`，`segments` **不动**（仍是 owner 的 `FILE_NAME` 常量，零字面量复制）：

| 条目 | key | `segments` | 新 `scope` | 基根 |
|---|---|---|---|---|
| `E15` | `config.json` | `[<AppConf as ConfGroup>::FILE_NAME]` | `Config` | `dirs::config_dir()/APP_IDENTIFIER` |
| `E17` | `orb-config.json` | `[<OrbConf as ConfGroup>::FILE_NAME]` | `Config` | 同上 |
| `E18` | `mascot-config.json` | `[<MascotConf as ConfGroup>::FILE_NAME]` | `Config` | 同上 |

其余 10 条登记不变（`E1`–`E6` 为 `Data`，`E12`–`E14`、`E19` 为 `Local`）。

`validate_registry` 不改：它校验条数、key 唯一、首段来源（`dir_name::ALL` 或 `OWNER_DECLARED_SEGMENTS`），`scope` 不在其判据内。

### 3.2 `AppDirs` 三基根

```rust
pub struct AppDirs {
    data: PathBuf,
    local: PathBuf,
    config: PathBuf,
}

pub enum DirError {
    DataDirUnavailable,
    LocalDataDirUnavailable,
    ConfigDirUnavailable,   // 新增：Display 匹配必须同时增臂（穷尽匹配点名）
}

impl AppDirs {
    pub fn resolve() -> Result<Self, DirError> {
        let data = dirs::data_dir().ok_or(DirError::DataDirUnavailable)?;
        let local = dirs::data_local_dir().ok_or(DirError::LocalDataDirUnavailable)?;
        let config = dirs::config_dir().ok_or(DirError::ConfigDirUnavailable)?;
        Ok(Self::with_bases_and_config(
            data.join(APP_IDENTIFIER),
            local.join(APP_IDENTIFIER),
            config.join(APP_IDENTIFIER),
        ))
    }

    /// 两参注入保留（11 处调用点零改动）：`config` 取 `data` 同值，与 Windows / macOS 生产语义一致。
    pub fn with_bases(data: PathBuf, local: PathBuf) -> Self {
        Self::with_bases_and_config(data.clone(), local, data)
    }

    pub fn with_bases_and_config(data: PathBuf, local: PathBuf, config: PathBuf) -> Self {
        Self { data, local, config }
    }

    pub fn config(&self) -> &Path {
        &self.config
    }
}
```

约束：

1. `resolve()` 必须**逐项** `ok_or`，不得用 `dirs::config_dir().unwrap_or_else(|| data.clone())` 之类的回退——回退会把「解析失败」变成「静默写错地方」，与 `DirError` 的存在理由（不落默认值）相悖。
2. `with_bases` 的两参签名是**测试与现有调用点契约**，11 处调用点（`tests/storage_reclaim.rs` 1、`tests/storage_inventory.rs` 4、`cmd/attachment.rs` 2、`boot/build/tools.rs` 1、`cmd/storage/open_dir.rs` 1、`app_dirs/registry.rs` 单测 1、`app_dirs/roots.rs` 单测 1）零改动；`resolve()` 内部那一处改调 `with_bases_and_config`，不计入这 11 处。
3. `with_bases` 令 `config = data` 是**刻意的**：它让 `tests/storage_inventory.rs` 现有的「三条配置在数据基根被登记并对账」用例继续有效（该用例在 Windows / macOS 语义下本就成立），同时把「基根分离」场景留给 `with_bases_and_config` 的新用例。

### 3.3 拼串仍是单点

`managed_path_of` / `path_for` 不变，`join_segments` 增一臂：

```rust
let base = match root.scope {
    RootScope::Data => &self.data,
    RootScope::Local => &self.local,
    RootScope::Config => &self.config,
};
```

**禁止**为配置条目新增 `config_json()` 之类的 getter（I81 §13.4.3 第 5 条）：路径只经 `managed_path_of(entry)` 出口，调用方只给条目身份。

### 3.4 穷尽匹配的处置

| # | 位置 | 加 `Config` 后 | 处置 |
|---|---|---|---|
| 1 | `roots.rs::join_segments` | 编译报错 | 增臂 `RootScope::Config => &self.config` |
| 2 | `entries/assemble.rs::layer_of` | 编译报错 | **删除**，收敛到 §3.5 的 `From` 实现 |
| 3 | `inventory/classify.rs::layer_of` | 编译报错 | **删除**，收敛到 §3.5 的 `From` 实现 |
| 4 | `inventory/walk.rs::scan` 首层匹配 | 编译报错 | 增臂 `RootScope::Config => continue`（§3.6） |
| 5 | `cmd/storage/open_dir.rs` 单测 `openable_keys_resolve_to_segment_paths` 的 `match root.scope` | 编译报错 | 增臂 `RootScope::Config => PathBuf::from("/data/root")`（该单测注入 `with_bases`，`config == data`）；不写 `unreachable!()`——配置条目在 `with_bases_and_config` 下本可展开，把可展开情形做成 panic 是另一种兜底 |
| 6 | `inventory/cache.rs::totals_dto` | **不报错**（显式构造 `Data` / `Local` 两值，无 match） | **不改**，由 V9 测试锁住 |
| 7 | `feature_plugins/vault_plugin.rs::map_scope` | **不报错**（匹配 `VaultScope` 两值） | **不改** |

第 4 项用 `continue` 而非「把 `Config` 指向 `data_map`」：配置条目不在 `scan` 的两棵首层树里。若让 `Config` 也查 `data_map`，Windows 上会命中同名文件并产出 `scope: Config` 的节点——而合计只按 `Data` / `Local` 求和（`scope_totals_dto` 按 `node.scope` 过滤），该文件的字节会从 `scanBytes` 里消失，变成「合计凭空少算」。`continue` 明确表达「本条目不参与首层定位」，该文件随后由 `data.named` 循环按物理位置（`scope: Data`）建节点（§3.6）。

第 5 项是 `join_segments` 的**测试侧副本**（同一「按 `scope` 选基根」逻辑，期望值手写在测试里），与第 1 项同形：它不是第二份生产事实，但同样不得留 `_ =>` 兜底臂——否则 V1 的「全仓无 `RootScope` 兜底」判据就出现例外。

### 3.5 `StorageLayerDto` 增 `Config` 与映射收敛

```rust
pub enum StorageLayerDto {
    Data,
    Local,
    Config,
}
```

映射只留一处（`src-tauri/src/cmd/storage/mod.rs`）：

```rust
impl From<RootScope> for StorageLayerDto {
    fn from(scope: RootScope) -> Self {
        match scope {
            RootScope::Data => Self::Data,
            RootScope::Local => Self::Local,
            RootScope::Config => Self::Config,
        }
    }
}
```

`subtract.rs` 的 `layer_of(node.scope)` 与 `assemble.rs` 的 `layer_of(view.scope)` 改为 `StorageLayerDto::from(..)`。删除两处 `layer_of` 会牵出 import 与单测引用，一并登记：

| 文件 | 改动 |
|---|---|
| `cmd/storage/mod.rs` | 新增 `impl From<RootScope> for StorageLayerDto`。该文件当前只 `use crate::app_dirs::registry::CoreEntry`、未导入 `StorageLayerDto`，需补两条 `use`。orphan rule 无阻碍：`RootScope` 是本地类型 |
| `entries/assemble.rs` | 删 `fn layer_of`；`build_entry` 改 `StorageLayerDto::from(view.scope)`（该文件另有 `StorageLayerDto` 使用，import 保留）。`RootScope` 在删函数后只剩单测用（`section_entry` 的 `scope: RootScope::Data`），非测试构建会报 `unused_imports`，故从模块级 `use crate::app_dirs::registry::{RootScope, StatsMode}` 摘掉 `RootScope`、加进单测的 `use crate::app_dirs::registry::{RootCoverage, RootScope, StatsMode}`。**单测** `assert_eq!(entry.layer, layer_of(views[index].scope))` 必须同步改为 `StorageLayerDto::from(views[index].scope)`，否则删函数即编译失败 |
| `inventory/classify.rs` | 删 `pub(super) fn layer_of` 与随之失效的 `StorageLayerDto` import（`use crate::protocol::dto::{StorageInventoryClassDto, StorageLayerDto}` → 只留 `StorageInventoryClassDto`）；`RootScope` 同样只剩单测用（`scope: RootScope::Data`），从 `use crate::app_dirs::registry::{self, RootScope}` 摘掉、加进单测的 `use crate::app_dirs::registry::{RootCoverage, RootScope, StatsMode}` |
| `inventory/subtract.rs` | 删 `use super::classify::layer_of`；改用 `StorageLayerDto::from(node.scope)`，并把 `StorageLayerDto` 补进 `crate::protocol::dto` 的 import 列表 |

前端同步：

| 位置 | 改动 |
|---|---|
| `src/settings/pages/storage/lexicon.ts` | `LAYER_KEYS` 增 `config: "settings.storage.entries.layer.config"` |
| `src/i18n/locales/zh-CN/settings.json` / `en-US/settings.json` 的 `settings.storage.entries.layer` 对象 | 各加一条 `config` 键（中文「配置目录」/ 英文「Config directory」）；locale 按域分文件（`settings.json`），不是单文件 `zh-CN.json` |
| `src/types/protocol.contract.ts` | 由 `npm run contract:gen` 生成，禁止手改 |

`residualView.ts` 的 `layerText(node.scope)` 不需改：节点 `scope` 只可能是 `data` / `local`（§3.6），`layerText` 的未知值兜底只用于防御。

### 3.6 `inventory` 语义与平台分叉

**`inventory` 保持 `true`**，三条理由：

1. Windows / macOS 上 `config` 基根与 `data` 基根同值，三个文件**真实出现在 `data` 首层并被扫描**，节点存在。此时 `inventory: true` 才能让登记值参与减法、得到 `residual = 0`。
2. 若设 `false`，`subtract_detail` 直接返回 `(None, None)`，`declaredBytes/Count` 与 `residual` 恒 `null`；`scope_totals_dto` 的 `is_unreconciled` 会把该节点的 `scanBytes` 计进 `unreconciledBytes/Count`——页面上「已对账的文件」变成「未对账」告警。**把正确改成了错误**。
3. Linux 上 `data` 首层没有该文件，无节点，取值不影响任何数字。因此 `true` 的最坏情况是空转，`false` 的最坏情况是假告警。

I81 §3.6.3 第 1 项写的 `false` 依据是「`Config` 基根不参与首层扫描，`true` 为空转」——该依据只在 Linux 成立，在 Windows / macOS 上恰好相反。本文取代该取值（§10 第 1 条）。

**平台分叉（Windows / macOS 独有，已知且刻意）**：

| 视角 | 值 | 含义 |
|---|---|---|
| `StorageEntryDto.layer` | `config` | 声明落在哪个基根（`E15` 的 `scope`） |
| `StorageInventoryNodeDto.scope` | `data` | 从哪个基根扫到（该文件在 `data` 首层被枚举） |

两个值都真实，只是回答不同问题。**禁止**为消除分叉而把该文件从 `data` 节点里剔除：`scan` 的合计只由节点求和（`scope_scan_totals(nodes, ..)`），剔除节点会让这部分字节从 `scanBytes` 消失——从「已对账 0 余量」变成「合计凭空少算」。现状（三条登记 `Data`）下同一文件也只计一次，本规格不引入重复计数。

### 3.7 外部校验 13 / 13

现有 `segments_first_matches_roots_getters` 只对照 7 条，且对照方式是「再走一遍 `AppDirs`」——对 10 条目录 / 单文件条目而言，`AppDirs` 本身就是执行者（所有消费方都从它取根），所以这类对照是**结构性**断言：它锁的是「登记表的 `key` / `segments` 与消费方使用的常量不漂移」，不是独立实现交叉验证。对 3 条配置条目则不同：执行者在另一个 crate 里独立算 `config_dir()`，这是本规格唯一真正独立的外部来源。

因此 13 / 13 分两组，两组在本规格内都不得省略（A 组的断言边界见本节末尾）：

**A 组（结构性，注入基根，10 条）** — 扩展现有 `segments_first_matches_roots_getters`（当前 7 条）：

| 条目 | 被测 getter（actual 侧） |
|---|---|
| `E1` `attachments` | `dirs.attachments()` |
| `E2` `attachments/derived` | `dirs.managed_path_of(CoreEntry::AttachmentsDerived)`（无专用 getter：owner 自持 `derived/`，管理器不拼该路径，见 `sample/collect.rs` 的 `E2` 注释） |
| `E3` `tool-results` | `dirs.tool_results()` |
| `E4` `tool-index` | `dirs.indexes()` |
| `E5` `mascot-assets` | `dirs.mascot_assets()` |
| `E6` `assistant.db` | `dirs.database()` |
| `E12` `logs` | `dirs.logs()` |
| `E13` `crashes` | `dirs.crashes()` |
| `E14` `EBWebView` | `dirs.webview_profile()` |
| `E19` `tool-scratch` | `dirs.tool_scratch()` |

`E2` / `E14` / `E19` 是新增的三行（此前「有 getter、无对照」，I81 OQ9）。其中 `E14` / `E19` 有专用 getter；`E2` 没有，actual 侧改走 `managed_path_of(CoreEntry::AttachmentsDerived)`——**不**写 `dirs.attachments().join("derived")`，那会把段字面量 `"derived"` 复制进测试，与「段字面量只在登记表出现一次」相悖。

期望值一律是测试内的硬编码字面量（`Path::new("/data/root/attachments")` 这一形态），**不从 `AppDirs` 推导**——这是 A 组唯一独立的一侧。actual 侧无论走 `path_for`（getter）还是 `managed_path_of`（`E2`），最终都经 `join_segments` 读登记表的 `segments`（`src-tauri/src/app_dirs/roots.rs`），所以 A 组锁的是「登记表的 `segments` ↔ 测试内路径字面量」，不是「表项 ↔ 另一份手写路径实现」；它与 B 组不同，不构成两条独立实现。

**B 组（独立 oracle，真实基根，3 条）** — 新增测试，用 `AppDirs::resolve()`：

| 条目 | 对照值（独立实现） |
|---|---|
| `E15` `config.json` | `<AppConf as ConfGroup>::get_conf_path()` |
| `E17` `orb-config.json` | `<OrbConf as ConfGroup>::get_conf_path()` |
| `E18` `mascot-config.json` | `<MascotConf as ConfGroup>::get_conf_path()` |

断言 `dirs.managed_path_of(entry) == <AppConf as ConfGroup>::get_conf_path().expect("配置基根可解析")`（`get_conf_path()` 返回 `Result<PathBuf, Box<dyn Error>>`，测试内 `expect` 即可）。两条路径由两份互不调用的代码各自算出（`AppDirs` 拼 `dirs::config_dir() + APP_IDENTIFIER + FILE_NAME`，`assistant-config` 同义但独立），任一侧改基根都会红。**禁止**在该测试里写文件（会污染开发者真实配置目录），只比对路径。

**A 组不是过渡性断言（与 I83 的关系必须按现状写）**。曾有一版把 A 组判为「I83 P3 落地即退化」，该前提不成立，按 I83 正文与代码复核如下：

- I83 J11 / J12 明令「宏展开**不是**收敛手段」「找不到合适手段就不做」；P3 的标注是「**无宏、无新增依赖**」；A7 的验收是「各 P 切片未新增任何用于门禁消除的 `macro_rules!` / proc-macro」。`managed_dir!` 在 I83 与代码里都不存在，P3 也不会生成 `AppDirs` getter。
- I83 M14 的处置只有一条：`key` 由 `segments.join("/")` 派生（或反向）。`dir_name::ALL` 与 **getter 一致性明确判「保留」**，理由写在 M14 的残留栏——`indexes()` 是 `TOOL_INDEX` 的非同名映射、`webview_data_directory()` 直接取 `local()`，两者不同构，无法由表派生。
- 因此 P3 落地后 getter 仍手写、表项仍是登记表、A 组的期望值仍是测试内字面量，A 组**不会**变成「宏产物 vs 宏产物」。它是长期结构断言。

A 组里唯一会退化的子断言，是现有测试末尾的 `root.segments.first() == root.key.split('/').next()`：`key` 一旦由 `segments` 派生，这条就是对同一事实读两遍，恒真。它归 I83 M14 / P3 处置，不归本文。据此登记三组断言的归属：

| 断言 | 归属 | 处置 |
|---|---|---|
| 路径对照（getter vs 测试内字面量），10 条 | 本文 §3.7 A 组 | 长期保留；登记表新增条目同步加行 |
| `key ↔ segments.first()` | I83 M14 / P3（S3 派生） | `key` 派生化后删除（届时恒真） |
| owner oracle（`get_conf_path()`），3 条 | 本文 §3.7 B 组 | 长期保留，且 `get_conf_path()` 永不参与任何生成 |

B 组不受任何生成链影响：`assistant-config` 的 `get_conf_path()` 必须保持为独立实现（D2 / INV2），否则本文的交叉校验自动消失。

跨 crate 消费点：本规格只补「沙箱拒读清单」这一条真实消费断言（V5）；日志 target、崩溃 install、`data_directory`、索引 / 临时区 / 工具产物根的写读路径对照属 I81 §3.6.3 第 5 项的其余部分，在本规格 R3 一并补上断言（对 `Local` / `Data` 条目只加断言、不改实现）。

---

## 4 不变量

| # | 不变量 |
|---|---|
| INV1 | 登记表 `segments` 只来自 owner 常量；`Config` 基根不引入任何新的路径字面量 |
| INV2 | 登记表不得调用 `ConfGroup::get_conf_dir()` / `get_conf_path()`（D2）。两条实现保持独立 |
| INV3 | inventory 合计仍只含 `data` + `local`（`totals_dto` 不改）；`StorageInventoryNodeDto.scope` 永不出现 `config` |
| INV4 | 不为配置条目新增 `AppDirs` getter；路径只经 `managed_path_of(entry)` |
| INV5 | 不迁移、不改写任何既有文件：Windows / macOS 上基根同值，路径值不变；Linux 上文件本就在 `config` 基根，只是登记错了 |
| INV6 | 三条的 `coverage: SingleFile` / `risk: Forbidden` / `stats_mode: Inline` / `inventory: true` 保持不变；不新增回收执行器（I81 可开集合结论不变） |

---

## 5 拒绝方案

| # | 方案 | 拒绝理由 |
|---|---|---|
| X1 | 把 `config` 基根接入 inventory 首层扫描（`scan` 里加 `list_root(dirs.config())`） | 引入第三个基根的遍历成本、合计口径与「未登记余量」语义，且 `StorageInventoryTotalsDto` 要加 `config` 子对象、前端求和要改——属独立扩展，与本缺陷无关 |
| X2 | 给 `assistant-config` 加注入钩子 / 改其默认基根 | 它是本规格的 oracle。改它等于让被校验方定义校验标准（D2） |
| X3 | `ManagedRoot` 加 `base` 字段、保留 `scope` 语义不变 | 同一事实两份字段（D4） |
| X4 | 三条 `inventory` 设 `false`（I81 原建议） | 见 §3.6，会在 Windows / macOS 制造「未对账」假告警（D6） |
| X5 | 保留 `layer: data` 不变，只改路径 | `layer` 会继续对用户说谎（D5） |
| X6 | 用 `unwrap_or_else` 让 `config_dir()` 失败时回退到 `data` | 把解析失败变成静默错位，违反 `DirError` 的「不落默认值」原则 |

---

## 6 实施批次

| 批次 | 改点 | 验收 |
|---|---|---|
| R0 | `RootScope::Config`；`DirError::ConfigDirUnavailable`（含 `Display` 臂）；`AppDirs.config` + `config()` + `with_bases_and_config` + `with_bases` 委托；`resolve()` 三 `ok_or`；`join_segments` 增臂；`open_dir.rs` 单测的 `match root.scope` 增臂 | 编译期点名 §3.4 第 1–5 项；V1 / V3 / V4 |
| R1 | 三条登记 `scope` 改 `Config`；`walk.rs` 增 `continue` 臂 | V2 / V11 |
| R2 | `StorageLayerDto::Config`；`mod.rs` 的 `From<RootScope>` 实现（含两条新 `use`）；删两处 `layer_of`（`assemble.rs` 单测引用同步改 `StorageLayerDto::from`，`classify.rs` / `subtract.rs` 的 import 按 §3.5 清理）；`npm run contract:gen`；前端 `LAYER_KEYS` + 两份 locale | V7 / V8 |
| R3 | 测试：A 组 7 → 10、B 组新增 3、`config ≠ data` 分离基根用例、`totals_dto` 不变式用例、沙箱拒读清单三条断言、跨 crate 写读路径断言；`tests/storage_inventory.rs::config_files_are_declared_and_reconciled` 只改 `scope` 断言（`Data` → `Config`），其余断言保持（`with_bases` 令 `config = data`，该用例继续成立）；`sample/rows.rs` 注释平台口径修正（`sample/collect.rs` 无平台断言，不改） | V5 / V6 / V9 / V10 / V12 |

R0 是编译期红灯批次：`RootScope` 加值后 5 处穷尽匹配同时报错，按 §3.4 逐条处置，不允许加 `_ =>` 兜底。

---

## 7 已决问题

| # | 问题 | 结论 |
|---|---|---|
| OQ1 | `inventory` 取 `true` 还是 `false` | `true`。依据见 §3.6；取代 I81 §3.6.3 第 1 项 |
| OQ2 | `StorageLayerDto` 是否需要 `Config` | 需要。`layer` 是用户可见落点标签，缺失即谎称数据层；代价是一次 wire 扩展 + `contract:gen` + 两份 locale |
| OQ3 | macOS 上是否需要区分两个基根 | 不需要：macOS 的 `data_dir()` 与 `config_dir()` 同为 `~/Library/Application Support`，与 Windows 同构；只有 Linux 分离 |

---

## 8 验收判据

| # | 判据 |
|---|---|
| V1 | `RootScope` 恰为 `Data` / `Local` / `Config`；§3.4 第 1–5 项全部由编译器点名并已处置，全仓无 `RootScope` 的 `_ =>` 兜底臂 |
| V2 | 三条登记 `scope == RootScope::Config`，`segments` 仍为 owner 常量（`registry.rs` 无 `"config.json"` 等字面量） |
| V3 | `AppDirs::resolve()` 的 `config()` 以 `APP_IDENTIFIER` 结尾，且 `data()` / `local()` / `config()` 三者与 `dirs::*` 一致；`resolve_is_idempotent` 扩到 `config()` |
| V4 | `with_bases_and_config(data, local, config)` 下 `managed_path_of(E15/E17/E18)` 跟随 `config` 基根；`with_bases(data, local)` 下等于 `data` 基根（11 处既有调用点零改动仍编译，`open_dir.rs` 单测的 `Config` 臂按 §3.4 第 5 项落地） |
| V5 | `sandbox_host_paths` 在三条配置路径存在时把它们加入 `sensitive_read_deny`；不存在时不加入，且探测期不创建任何目录 |
| V6 | 分离基根用例：`config` 与 `data` 不同目录时，`sample_config_file(managed_path_of(E15))` 对写在 `config` 下的文件返回 `Available`，对 `data` 下的同名文件不误判 |
| V7 | `StorageLayerDto` 序列化为 `"config"`；三条 `StorageEntryDto.layer == "config"`；`npm run contract:gen` 后工作区无差异 |
| V8 | `LAYER_KEYS` 含 `config`；zh-CN / en-US 均含 `settings.storage.entries.layer.config`；`node scripts/check-i18n-parity.mjs`（`npm run check` 的 i18n 项）通过；`layerText("config")` 不等于原始值 |
| V9 | `totals_dto` 不变式：即使 `config` 基根下有已登记文件，`StorageInventoryTotalsDto.scan_bytes` / `residual_bytes` 仍只由 `data` + `local` 节点求和；`totals_dto` 无 `Config` 求和分支（新增单测锁住） |
| V10 | 外部校验 13 / 13：A 组 10 条（注入基根）与 B 组 3 条（`resolve()` + owner `get_conf_path()`）全部有断言；B 组不写任何文件；A 组为长期结构断言，`key ↔ segments.first()` 子断言随 I83 M14 的 `key` 派生化而删除（§3.7） |
| V11 | `scan` 产出的节点中不存在 `scope == Config`；Windows 上同名首层文件作为 `scope: Data` 节点存在且 `class == Declared`、`residual == 0` |
| V12 | `complete` 判据不受影响：三条 `stats_mode == Inline` 且 `availability` 有明确结论时整页 `complete` 与改动前一致 |

---

## 9 风险与回滚

| 风险 | 评估 |
|---|---|
| Windows / macOS 上行为变化 | 路径值不变（基根同值），只有 `layer` 标签从 `data` 变 `config`；`residual` 仍为 `0` |
| Linux 上路径变化 | 路径值从「数据基根下的不存在文件」变为「配置基根下的真实文件」，属纠正，无文件移动 |
| wire 扩展破坏前端 | `StorageLayerDto` 是封闭集合的生成类型，`contract:gen` 后前端 union 自动扩；`layerText` 已有未知值兜底，漏加 locale 只影响文案不影响功能 |
| 回滚 | 只涉及代码与登记表：回退 `scope` 三行即可回到现状；无数据迁移、无缓存格式变化、无 schema 变化 |

---

## 10 对其它文档的修订

| 文档 | 修订 |
|---|---|
| I81 §3.6.3 第 1 项 | 三条 `inventory` 由「改 `false`」改为「保持 `true`」，理由引用本文 §3.6（D6） |
| I81 §3.6.3 第 4 项 | 两处 `layer_of` 由「各增一臂」改为「收敛为 `From<RootScope>` 一处实现」（D7） |
| I81 §11.1 / §11.2 的 OQ7、OQ9 承接栏 | 编号「待分配」→ I84（本文） |
| I81 §3.6.4 第 2 条 | 「`segments` 拼出的落点等于 owner 的真实写入点」的前提，改为「由本文 §3.7 A / B 两组测试保证」 |
| I81 §3.6.3 第 3 项 | `with_bases` 调用点计数 9 → **11**（补 `cmd/storage/open_dir.rs` 1、`app_dirs/roots.rs` 单测 1）；`resolve()` 内部那一处改调 `with_bases_and_config`，不计入 |
| I81 §3.6.3 第 5 项 | 「从 7 条扩到 13 条（同一条测试）」→ 拆为 A 组 10 条（扩展现有测试，期望值为测试内字面量）+ B 组 3 条（新增 `resolve()` + owner `get_conf_path()` 独立 oracle），见本文 §3.7 |
| `sample/rows.rs` 注释 | 「Linux / macOS 上 config 基根与数据基根分离」→ 只有 Linux 分离；Windows / macOS 与数据基根同值（OQ3）。`sample/collect.rs` 只写「路径由 `AppDirs` 按登记表拼出」，无平台断言，不改 |
| `docs/ARCHITECTURE.md` §5.2 结构树 | 已由 I81 §11.3 的 R3 覆盖（`config_dir/` 段改由 `AppDirs` 拼串），本文不重复 |

前六项（I81 §3.6.3 第 1 / 3 / 4 / 5 项、§3.6.4 第 2 条、§11.1 / §11.2 承接栏）已随本文定稿同步写入 I81，I81 现与本文口径一致；`sample/rows.rs` 注释与 `docs/ARCHITECTURE.md` §5.2 属实施批次 R3 的落笔项，代码与文档改动在实施时一并完成。