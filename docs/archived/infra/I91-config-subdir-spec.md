# I91 — 配置子目录收拢：`config/`

| 项 | 值 |
|---|---|
| 状态 | 设计规格（B1–B6 已实施，A1–A5 通过；A6 待手工核对） |
| 日期 | 2026-11-30 |
| 类型 | 目录模型变更 + 配置组落点 + 受管登记表 + 冗余测试简化 |
| 依据 | [test-lifecycle-spec](../../store/test-lifecycle-spec.md)、[tasklist-writing-spec](../../store/tasklist-writing-spec.md)、[doc-naming-spec](../../store/doc-naming-spec.md)、[ARCHITECTURE](../../ARCHITECTURE.md) |
| 关联 | I84-managed-root-config-base-spec（已归档，三基根模型）、I27-ext-data-store-spec（扩展配置草案，本次同步 §3.6 / N16）、I79-storage-entry-stats-mode-spec（已归档）、I81-storage-entry-open-dir-spec（已归档）、I85-storage-entry-manage-dialog-spec（已归档） |
| 一句话 | 配置基根下**统一**收拢一层 `config/` 子目录，`E15`/`E17`/`E18` 与未来的扩展配置一律落 `<配置基根>/config/<FILE_NAME>`；Windows/macOS 上配置基根与数据基根同值，因此实际落点是 `<app_data_dir>/config/`，使配置文件不再与 `attachments/`、`assistant.db` 等业务数据混在数据基根首层 |

本文只改「配置文件在配置基根内的相对位置」与随之而来的登记、测试口径。三基根模型、`RootCoverage` 判据、对账减法、存储页行渲染全部沿用既有设计，不新增形态（§7）。

编号前缀：`T` 术语、`J` 判定、`N` 现状基线、`C` 代码改动、`V` 测试简化与补强、`D` 文档同步、`X` 不做、`A` 验收、`O` 实施顺序。前缀互不重叠。

---

## 0 术语与命名

| 编号 | 术语 | 含义 | 禁止 |
|---|---|---|---|
| T1 | **配置基根（config base）** | `dirs::config_dir()/APP_IDENTIFIER`，即 `AppDirs::config()`；`RootScope::Config` 条目的基根 | 不叫「配置目录」——「配置目录」留给 T3 |
| T2 | **配置子目录（config subdir）** | 配置基根下唯一的 `config/` 目录，名由 `CONF_SUBDIR` 常量提供 | 不叫「配置根」——它是基根之下的一层，不是基根 |
| T3 | **配置落点（conf path）** | `<配置基根>/config/<FILE_NAME>`，配置组读写与受管条目采样共同的唯一路径 | 不叫「配置路径」以外的别名，避免与基根混淆 |
| T4 | **同基根平台** | `dirs::config_dir()` 与 `dirs::data_dir()` 解析到同一父目录的平台（Windows / macOS）；Linux 上两者分离 | 不用「Windows 平台」表述——判定依据是基根是否同值，不是平台名 |

---

## 1 判定

| 编号 | 判定 |
|---|---|
| J1 | 配置基根下统一收拢一层 `config/` 子目录；`E15`（`config.json`）、`E17`（`orb-config.json`）、`E18`（`mascot-config.json`）与 I27 的 `E20`（`extensions.json`）全部落 `<配置基根>/config/<FILE_NAME>` |
| J2 | 全平台使用**同一段序列** `[CONF_SUBDIR, FILE_NAME]`，不按平台分叉；平台差异只体现在基根本身——同基根平台上配置基根等于数据基根，故实际落点为 `<app_data_dir>/config/`，Linux 上为 `<~/.config/com.assistant>/config/` |
| J3 | 三基根模型不变：`AppDirs::resolve()` / `with_bases()` / `with_bases_and_config()` 不改，`RootScope::Config` 基根仍是 `dirs::config_dir()/APP_IDENTIFIER`；新增的一层只在 `segments` 里表达 |
| J4 | 子目录名 `config` 由 `assistant-config::constant::CONF_SUBDIR` 单一提供；`json_config::get_conf_dir()` 与登记表 `segments` 都引用它，全仓只有一份字面量 |
| J5 | 登记表 `E15`/`E17`/`E18` 的 `segments` 改为 `[CONF_SUBDIR, <XConf as ConfGroup>::FILE_NAME]`，`key` 随之改为 `config/<FILE_NAME>`；`key == segments.join("/")` 是 V19 的硬不变量，`key` 仍是字面量、由 V19 自检守住与 `segments` 一致 |
| J6 | `OWNER_DECLARED_SEGMENTS` 由「三个 `FILE_NAME`」收缩为「一项 `CONF_SUBDIR`」：三条登记的首段不再是 owner 的文件常量，而是 owner 的子目录常量 |
| J7 | 不做自动迁移：旧位置（`<配置基根>/<FILE_NAME>`）的文件不搬、不接管，留盘即视为未认领余量；开发机手动移动即可（当前无外部用户） |
| J8 | `E16`（`VaultConf`）不受影响：它已重写 `get_conf_dir()` 落到 `<data>/security`，不经过默认实现，也不进入 `config/` |
| J9 | 不改 `RootCoverage` / `openable` / 对账口径：三条仍是 `SingleFile`（不可开）；配置子目录在数据基根首层表现为**单个** `Declared` 节点（三条视图首段同为 `CONF_SUBDIR`，声明值按首段命中累加），余量口径不变 |
| J10 | 前端 `StorageEntryId` 闭集随登记表 `key` 自动更新（生成物），词表左键改为 `config/<FILE_NAME>`、右值（文案键）不变；`groupOfKey` 前缀为 `config`，不在 `COLLAPSIBLE_GROUPS`（仅 `security`），故三条仍各自成行、不折叠 |

---

## 2 现状基线

实施前必须成立；实施后除本文列明的改动外不得变化。

| 编号 | 事实 | 位置 |
|---|---|---|
| N1 | `json_config::get_conf_dir()` = `dirs::config_dir()/APP_IDENTIFIER`；`ConfGroup::get_conf_dir()` 默认委托它（`conf_dir_root()`），`get_conf_path()` = 目录 + `FILE_NAME` | `crates/assistant-config/src/json_config.rs`、`conf_group.rs` |
| N2 | 三条配置条目 `scope: Config`、`segments: &[<XConf as ConfGroup>::FILE_NAME]`、`key: "<FILE_NAME>"` | `src-tauri/src/app_dirs/registry.rs` |
| N3 | `OWNER_DECLARED_SEGMENTS` = 三个 `FILE_NAME`；`validate_registry` 校验 `key == segments.join("/")` 与首段来源（`dir_name::ALL` 或 `OWNER_DECLARED_SEGMENTS`） | `registry.rs` |
| N4 | `walk.rs::scan` 对 `RootScope::Config => continue`（配置条目不进两棵首层树）；但随后的 `data.named` 循环仍把同名首层项列为 `Data` 节点，`classify` 按 `segments.first()` 命中即 `Declared` | `cmd/storage/inventory/walk.rs`、`classify.rs` |
| N5 | 对账减法按 `segments.first() == node.name` 累加声明值（多条共享首段时累加） | `cmd/storage/inventory/subtract.rs` |
| N6 | 前端 `groupOfKey` 取 key 首个 `/` 之前的前缀，`COLLAPSIBLE_GROUPS` 仅 `security` | `src/settings/pages/storage/entryColumns.ts` |
| N7 | `STORAGE_ENTRY_IDS` 由 `MANAGED_ROOTS.key` 生成 | `src-tauri/tests/storage_entry_bindings.rs` → `src/types/storage.contract.ts` |
| N8 | `atomic_write` 写前 `create_dir_all(parent)`；`boot/conf.rs` 用 `get_conf_dir()` 定位目录 | `crates/assistant-config/src/atomic_write.rs`、`src-tauri/src/boot/conf.rs` |
| N9 | `AppConf`/`OrbConf`/`MascotConf` 均未重写 `adopt_legacy`（默认 `None`），加一层子目录不改变其接管语义 | `crates/assistant-config/src/conf_group.rs` |
| N10 | `find_by_first_segment` 仅供目录型条目的 `path_for()` 便捷 getter使用，无 `path_for("config")` 调用点 | `src-tauri/src/app_dirs/roots.rs` |
| N11 | `crates/assistant-config/tests/app_conf.rs`、`orb_conf.rs` 的 `get_conf_dir` 断言只查 `contains(APP_IDENTIFIER)` 与 `ends_with(FILE_NAME)` | `crates/assistant-config/tests/` |

---

## 3 目录模型

同基根平台（Windows / macOS，`config_dir == data_dir`）：

```text
<app_data_dir>/                 # 数据基根 == 配置基根
├── assistant.db
├── attachments/
├── tool-results/
├── tool-index/
├── mascot-assets/
├── security/                   # vault 分区（E16，不受本次影响）
└── config/                     # 配置子目录（T2）
    ├── config.json             # E15 AppConf
    ├── orb-config.json         # E17 OrbConf
    └── mascot-config.json      # E18 MascotConf
```

分离基根平台（Linux）：

```text
~/.local/share/com.assistant/   # 数据基根：业务数据
├── assistant.db
├── attachments/
└── ...

~/.config/com.assistant/        # 配置基根
└── config/                     # 配置子目录（T2）
    ├── config.json
    ├── orb-config.json
    └── mascot-config.json
```

- 两条路径的共同点是「配置基根之下固定一层 `config/`」，段序列恒为 `[CONF_SUBDIR, FILE_NAME]`（J2）。
- 同基根平台收拢后，数据基根首层只剩业务数据与 `config/`，配置不再与数据平铺混排。

---

## 4 代码改动

### 4.1 常量

`crates/assistant-config/src/constant.rs` 新增：

```rust
/// 配置基根下统一收拢的子目录名（I91）：所有 `ConfGroup` 的默认落点为
/// `<配置基根>/config/<FILE_NAME>`。放在 owner crate，登记表与默认实现都引用它。
pub const CONF_SUBDIR: &str = "config";
```

### 4.2 默认落点

`crates/assistant-config/src/json_config.rs` 的 `get_conf_dir()`：

```rust
pub fn get_conf_dir() -> Result<std::path::PathBuf, Box<dyn std::error::Error>> {
    let config_dir = dirs::config_dir()
        .ok_or("Cannot determine config directory")?
        .join(APP_IDENTIFIER)
        .join(CONF_SUBDIR);          // 新增
    Ok(config_dir)
}
```

`ConfGroup::get_conf_dir()` 默认实现（`conf_group.rs`）委托 `conf_dir_root()`，因此自动跟随；`get_conf_path()` = 目录 + `FILE_NAME` 也自动跟随。`VaultConf` 重写了 `get_conf_dir()`，不经过此处（J8）。

### 4.3 登记表

`src-tauri/src/app_dirs/registry.rs` 三条配置条目：

```rust
ManagedRoot {
    entry: CoreEntry::Config,
    key: "config/config.json",
    scope: RootScope::Config,
    segments: &[CONF_SUBDIR, <AppConf as ConfGroup>::FILE_NAME],
    // coverage / owner / stats_mode / risk / inventory 不变
},
// OrbConfig / MascotConfig 同构
```

`OWNER_DECLARED_SEGMENTS`：

```rust
pub const OWNER_DECLARED_SEGMENTS: &[&str] = &[CONF_SUBDIR];
```

`validate_registry` 的文档注释同步为「放行配置子目录首段」，逻辑不变（`dir_names.contains(&first) || OWNER_DECLARED_SEGMENTS.contains(&first)` 仍成立）。

### 4.4 过期注释

`src-tauri/src/cmd/storage/sample/rows.rs` 的 `sample_config_file` 文档注释现写「仅 Linux 上 config 基根与数据基根分离，这些条目恒 `missing`；Windows / macOS 上两基根同值，文件在数据基根下被读到」。收拢后配置在 `<数据基根>/config/` 下，该描述仍成立，但「数据基根下」应改为「数据基根的 `config/` 子目录下」，与 §3 对齐。

### 4.5 零改动清单（列出并说明理由）

| 文件 | 不改的理由 |
|---|---|
| `app_dirs/roots.rs` | `resolve()` / `with_bases()` / `with_bases_and_config()` / `managed_path_of()` 全按 `scope + segments` 拼串，`segments` 变化自动生效（J3） |
| `cmd/storage/inventory/walk.rs` | `RootScope::Config => continue` 语义不变：配置条目不预填 `used`，`config/` 目录作为 `Data` 节点由 `data.named` 循环列出 |
| `cmd/storage/inventory/classify.rs` | 按 `segments.first()` 命中；三条首段同为 `CONF_SUBDIR`，`config` 节点归 `Declared` |
| `cmd/storage/inventory/subtract.rs` | 按 `segments.first()` 累加；三条视图对同一 `config` 节点累加声明值（J9） |
| `cmd/storage/sample/collect.rs`、`cache.rs` | 分派按 `CoreEntry` 枚举，路径由 `managed_path_of(core)` 拼出 |
| `cmd/storage/entries/decl.rs`、`eligibility.rs`、`reclaim/execute.rs` | 按 `CoreEntry` 枚举分支，与 `key` 无关 |
| `cmd/storage/open_dir.rs` | `SingleFile` 恒不可开，`open_target` 按 `registry::find(key)` + `openable` 判定 |
| `boot/build/tools.rs` | `sandbox_host_paths` 遍历 `MANAGED_ROOTS` 逐项 `managed_path_of`，自动跟随 |
| `boot/conf.rs`、`boot/resources.rs`、`boot/access.rs` | 用 `get_conf_dir()` / `get_conf_path()`，自动跟随 |
| `src/settings/pages/storage/entryColumns.ts` | `groupOfKey("config/<FILE>")` = `config`，不在 `COLLAPSIBLE_GROUPS`（J10） |

### 4.6 前端词表

`src/settings/pages/storage/lexicon.ts` 的 `ENTRY_NAME_KEYS` 左键改为 `config/config.json` / `config/orb-config.json` / `config/mascot-config.json`，右值（`settings.storage.entries.names.*`）不变；`src/i18n/locales/*.json` 不改（文案键不变）。`STORAGE_ENTRY_IDS` 由 `npm run contract:gen` 重生成。

---

## 5 测试简化与补强

判据来自 [test-lifecycle-spec](../../store/test-lifecycle-spec.md)：只保留「独立事实」「未被别处守住的约束」「真实装配路径」三类；删除同义反复、自我印证、零强度与锁旧形状的断言。

### 5.1 删除（冗余）

| 编号 | 位置 | 问题 | 处置 |
|---|---|---|---|
| V1 | `app_dirs/roots.rs` 的 `with_bases_places_config_entries_on_data_base` | 对三条配置条目断言 `managed_path_of(...).starts_with(data)`：`with_bases()` 定义 `config == data`，该断言恒真，强度为零 | 保留「`dirs.config() == dirs.data()`」这一定义性断言，删除 `starts_with` 循环，改为对三条落点的**绝对路径**断言（并入 V4） |
| V2 | `cmd/storage/open_dir.rs` 的 `openable_keys_resolve_to_segment_paths` | 用 `root.segments` 现场构造期望路径再与 `open_target` 比对，测的是同一实现的自洽，同义反复 | 改为显式期望路径（9 条可开 key 各给一段固定路径），不再从 `segments` 派生 |
| V3 | `src/settings/pages/storage/__tests__/entryBlocks.test.ts`、`entryOpenDir.test.ts` 的 `CORE_KEYS` | 硬编码 12 条 core key 字面量，`key` 改名后测试仍用旧形状，锁住已无人认领的旧集合 | 改为从生成物 `STORAGE_ENTRY_IDS` 派生（`entryBlocks` 的 `flat` 长度用 `CORE_KEYS.length`，`entryOpenDir` 的「前端不写 key 字面量」检查覆盖全闭集） |

### 5.2 补强（缺失的独立事实）

| 编号 | 位置 | 补什么 | 为什么必须补 |
|---|---|---|---|
| V4 | `app_dirs/registry.rs` 的 `segments_first_matches_roots_getters` | 三条配置条目加入该映射表，断言落点绝对路径为 `<基根>/config/<FILE_NAME>` | 现有 10 条映射不含配置三条，`config/` 前缀此前无任何绝对路径断言；`starts_with` 循环删掉后此处成为唯一守点 |
| V5 | `tests/storage_inventory.rs` 的 `config_files_are_declared_and_reconciled` | 重写：先建 `<data>/config/` 目录再写三个文件；首层只有 1 个 `config` 节点、`class = Declared`、`entry` 为三条之一；三条视图声明值累加后 `declaredBytes == scanBytes`、`residual == 0`；无 `unregistered` | 旧断言 `declared.len() == 3` 与 `node.name == key` 在收拢后不再成立（三个文件在同一目录，首层只有 `config` 一个节点）；这是「配置目录整体被认领、无余量」的唯一装配路径验证 |
| V6 | `cmd/storage/sample/rows.rs` 的 `config_sample_follows_config_base_not_data_base` | 用 `root.segments` 派生数据基根侧的陷阱路径并 `create_dir_all` 父目录；断言采样只读配置基根那份 | 旧代码 `data.join(root.key)` 与 `fs::write(&path)` 在 `segments` 含子目录后因父目录不存在而失败；保留「只读配置基根」的独立事实 |
| V7 | `app_dirs/registry.rs` 的 `openable_set_is_locked` | `NOT_OPENABLE` 字面量改为 `config/<FILE_NAME>` | `key` 改名后旧字面量查不到登记项，`find(key)` 直接 panic；闭集仍需硬编码（改判据即判红） |

### 5.3 保留（不简化）

| 位置 | 保留理由 |
|---|---|
| `app_dirs/registry.rs` 的 `config_entries_match_owner_conf_paths` | 双 oracle：登记表 `segments` vs `ConfGroup::get_conf_path()` 独立实现，收拢后两处都必须落在同一路径 |
| `cmd/storage/inventory/cache.rs` 的 `totals_ignore_config_scope_nodes` | 纯函数独立事实：`totals` 只按 `Data`/`Local` 求和；手工构造 `Config` 节点，不依赖 `scan` |
| `crates/assistant-config/tests/app_conf.rs`、`orb_conf.rs` 的 `get_conf_dir` 断言 | 真实装配路径：`contains(APP_IDENTIFIER)` + `ends_with(FILE_NAME)`；可补一条 `ends_with(CONF_SUBDIR.join(FILE_NAME))` 收紧，但不删既有断言 |

---

## 6 文档同步

| 编号 | 落点 | 动作 |
|---|---|---|
| D1 | `docs/ARCHITECTURE.md` §5.2 目录树 | 配置基根下的三个文件收进 `config/` 子目录，标注同基根平台实际落点为 `<app_data_dir>/config/` |
| D2 | `docs/store/I27-ext-data-store-spec.md` | 反转 §3.6 的「不开子目录」决策与 §12 `N16`：`E20` 落 `<配置基根>/config/extensions.json`，`segments = [CONF_SUBDIR, FILE_NAME]`、`key = config/extensions.json`、`OWNER_DECLARED_SEGMENTS` 含 `CONF_SUBDIR`；同步 §1 `D1`、§2 事实表、§3.1 分工表、§3.2 文件形态、§5.2 登记行、§5.4 `lexicon` 行、`INV8`、`R1`、验收清单 |
| D3 | `docs/CODE-INDEX.md` | `npm run docs:index -- --summary` 重生成 |

> 两个规格不得并存冲突（[tasklist-writing-spec](../../store/tasklist-writing-spec.md) §2.4）：I27 的 §3.6 / `N16` 必须在本批同步改为「统一 `config/` 子目录」，不得保留「配置基根无子目录」的旧结论。

---

## 7 不做

| 编号 | 不做 | 理由 |
|---|---|---|
| X1 | 不写自动迁移 / 接管旧位置文件 | 当前无外部用户，开发机手动移动即可（J7）；自动迁移需要一条「旧路径 → 新路径」的搬家逻辑，与「留盘即余量」的对账口径冲突 |
| X2 | 不改三基根模型 | 本次只是 `segments` 多一层，基根解析与 `resolve()` 语义不动（J3） |
| X3 | 不按平台分叉 `segments` | 分叉会让同一 `CoreEntry` 在两种平台有两种段序列，`managed_path_of` 需读平台、登记表失去单一事实（J2） |
| X4 | 不新增 `RootCoverage` 组合（如「Config + 目录」） | 三条仍是 `SingleFile`，`config/` 目录只是 `segments` 的中间段，不是条目落点本身（J9） |
| X5 | 不动 `E16`（vault） | 已落 `<data>/security`，与配置子目录无关（J8） |
| X6 | 不改 `COLLAPSIBLE_GROUPS` | `config` 前缀不进折叠组，三条各自成行；是否折叠是前端展示议题，不在本次（J10） |

---

## 8 验收

| 编号 | 判据 |
|---|---|
| A1 | `cargo test` 全绿（含 V4–V7 用例与 `registry_is_consistent` 自检） |
| A2 | `npm run typecheck` 通过（`ENTRY_NAME_KEYS` 覆盖新的 `StorageEntryId` 闭集） |
| A3 | `npx vitest run src/settings/pages/storage/` 通过（V3 派生后不再硬编码 key） |
| A4 | `npm run contract:gen` 后 `src/types/storage.contract.ts` 出现 `config/config.json` 等三条 |
| A5 | `cargo test` 中 `validate_registry` 自检通过：三条 `key == segments.join("/")`、首段 `CONF_SUBDIR ∈ OWNER_DECLARED_SEGMENTS`、`dir_name::ALL` 每个常量仍命中登记 |
| A6 | 手工：Windows 上启动后 `<app_data_dir>/config/` 生成三个配置文件；Linux 上 `<~/.config/com.assistant>/config/` 生成三个配置文件 |

---

## 9 实施顺序

| 编号 | 步骤 | 依赖 |
|---|---|---|
| O1 | 加 `CONF_SUBDIR` 常量、改 `get_conf_dir()`（§4.1–4.2） | — |
| O2 | 改登记表三条 `key`/`segments`、收缩 `OWNER_DECLARED_SEGMENTS`、改 `validate_registry` 注释（§4.3） | O1 |
| O3 | 改过期注释（§4.4）与前端词表（§4.6） | O2 |
| O4 | 测试简化与补强（§5） | O2 |
| O5 | 跑 `npm run contract:gen`，重生成 `STORAGE_ENTRY_IDS`（§4.6） | O2 |
| O6 | 文档同步（§6） | O2 |
| O7 | 门禁：`cargo test` / `npm run typecheck` / `vitest`（§8） | O1–O6 |