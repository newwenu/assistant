# I93c — 不受管根（只读引用）

| 项 | 值 |
|---|---|
| 状态 | 设计规格（待实施；OQ1 待实测，OQ2 / OQ3 已按默认收敛） |
| 日期 | 2026-12-01 |
| 类型 | 目录模型补充（第五类根：只读引用；不声明条目、不盘点、不清理、不迁移） |
| 依据 | [I93-local-model-embedded-spec](./I93-local-model-embedded-spec.md)（消费方：模型来源的两种形态）、[I93a-app-dir-managed-base-pre-spec](./I93a-app-dir-managed-base-pre-spec.md)（受管基根的定义，本文是它的**补集**）、[I93b-disk-free-space-pre-spec](./I93b-disk-free-space-pre-spec.md)（余量事实只作用于受管根）、[doc-naming-spec](./doc-naming-spec.md)、[CODE-SPLIT-PRINCIPLE](../principle/CODE-SPLIT-PRINCIPLE.md) |
| 关联 | I84-managed-root-config-base-spec（已归档，受管根模型的来历）、I61 / I67 / I79 / I81（已归档，存储条目、对账、可开目录）、[dom-identifier-spec](./dom-identifier-spec.md)、`src-tauri/crates/assistant-storage/src/workspaces.rs`（登记表的直接范本）、`src-tauri/src/app_dirs/form.rs`（路径形态规范化） |
| 一句话 | 引入**不受管根**：用户显式登记的一个绝对路径目录，应用只在其中**读取** `*.gguf` 并就地使用，**永不写入、永不删除、永不声明为存储条目、永不参与盘点**；移除登记只删一行记录，盘上的文件原样保留。 |

**文档性质**：设计规格。本文只定契约、判据与不变量，不记进度。实施顺序见 §8，验收见 §9。

**编号约定**：`T1–T6` 术语、`J1–J12` 判定、`N1–N6` 现状基线、`C1–C7` 代码改动清单、`V1–V9` 验收判据、`INV1–INV6` 不变量、`X1–X7` 不做、`OQ1–OQ3` 待决、`K1–K4` 风险、`R1–R3` 批次。跨文档引用一律带文档前缀（`I93 §5.1`、`I93a J1`），裸写 `§` 指本文。

本文中的「必须 / 禁止」为可验收约束；「应当」为默认做法。

---

## 0 术语

| 编号 | 术语 | 含义 | 禁止 |
|---|---|---|---|
| T1 | **受管根（managed root）** | 由 `AppDirs` 解析、可被 `SectionRegistry` 声明条目、可被盘点、可被回收的基根（`data` / `local` / `config` / `portable` 四者） | 不把「可写」当定义——`config` 也是受管根但只存配置 |
| T2 | **不受管根（unmanaged root）** | 用户显式登记的绝对路径目录，应用对它只有读权限的**引用**关系 | 不叫「外部基根」——它不是基根，没有 `RootScope`，不参与任何路径拼装 |
| T3 | **引用（reference）** | 不受管根上的一条模型条目，身份是 `(规范化根路径, 文件名主干)` 二元组 | 不用「导入」描述——导入是复制进受管根（§3.3） |
| T4 | **登记（registration）** | `local_model_roots` 表里的一行，记录「用户曾指定这个目录」这一事实 | 不叫「绑定」——绑定暗示双向约束，这里应用侧无任何义务 |
| T5 | **受管路径 / 不受管路径** | 类型层面互斥的两类路径（`ManagedModelDir` / `ReadOnlyDir`），写操作只接受前者 | 不用 `PathBuf` 裸传——裸 `PathBuf` 让「哪类路径」退化为注释 |
| T6 | **清点边界（jurisdiction）** | 存储页统计所覆盖的范围：仅受管根 | 不叫「统计范围」——边界是**权属**声明，不只是计算范围 |

---

## 1 现状与问题

### 1.1 受管模型只覆盖「搬进来」，不覆盖「原地用」

I93 的模型来源是「用户自备 GGUF 经文件选择器**导入**受管分区」，即：复制一份进 `<root>/local-models/models/`。这条路径对「刚从网上下载一个模型」成立，但对另一类真实场景不成立：

- 用户的模型早已躺在某个盘上的目录里（可能几十 GiB、多个模型、还混着其它文件）；
- 复制一份意味着**空间翻倍**（7B 模型动辄 4–8 GiB，多模型场景直接吃掉整个盘）；
- 用户并不希望应用管理这个目录——不希望它出现在存储页、不希望被回收流程碰、不希望被当作应用自己的数据。

现有模型里**没有**表达「我只读、我不拥有」的位置。

### 1.2 受管根的三处硬约束不适用于这类目录

`I93a §1.2` 已确认：`RootScope` 封闭、`OPTIONAL_SEGMENTS` 白名单、盘点只走受管树——因此「用户自选任意路径」**不能**作为受管基根。本文的结论不是推翻它，而是给出**补集**：同一批路径约束恰恰说明这类目录必须走另一条通道（只读引用），而不是硬塞进受管模型。

### 1.3 已有范式：最近工作区登记表

`assistant-storage/src/workspaces.rs` 已经在做结构相同的事：

| 特征 | 工作区 | 本文 |
|---|---|---|
| 主键 | 规范化绝对路径 | 同 |
| 用户显式选择 | `choose_workspace_dir` | 同 |
| 移除登记 | `forget(conn, path)` **只删行** | 同 |
| 失效容忍 | `probe_missing` 逐条 `is_dir()` | 同 |
| 路径规范化 | `tool_setup::validate_workspace_root`（绝对 + `canonicalize` + `is_dir`） | 复用同一函数 |
| 显示形态 | `app_dirs::strip_verbatim_prefix` 剥离 Windows verbatim 前缀 | 复用同一函数 |

差异只有一处：工作区目录会被**写入**（工具在其内改文件），本文的目录**只读**。所以本文额外需要一条类型级约束（§3.1）。

### 1.4 基线

| 编号 | 事实 | 位置 |
|---|---|---|
| N1 | 盘点只遍历 `data()` / `local()` 两棵首层树，`RootScope::Config => continue`（I93a 之后再加 `portable` 一棵） | `src-tauri/src/cmd/storage/inventory/walk.rs` |
| N2 | `RootScope` 是封闭枚举，`SectionEntry.scope` 是 `&'static` | `src-tauri/src/app_dirs/registry.rs`、`src-tauri/src/cmd/storage/section.rs` |
| N3 | 存储条目的「打开目录」只接受 registry 里的 key，外部路径天然不可经存储页打开 | `src-tauri/src/cmd/storage/open_dir.rs` |
| N4 | 登记表范式：`path TEXT PRIMARY KEY` + `created_at` / `used_at`，`forget` 只删行 | `src-tauri/crates/assistant-storage/src/workspaces.rs` |
| N5 | 模块自持 schema 的范式：特性模块内 `const SCHEMA` + `ensure_schema(conn)`，由 `db.rs` 调一次 | `src-tauri/crates/assistant-storage/src/orchestration.rs`、`db.rs` |
| N6 | `open_path` 在 Windows 上是 `ShellExecute`，传可执行文件即执行 | `src-tauri/src/cmd/workspace.rs` 注释 |

---

## 2 判定

| 编号 | 判定 | 理由 |
|---|---|---|
| J1 | 不受管根**只能**是用户显式登记的绝对路径；登记不改变任何基根、不产生 `RootScope`、不影响 `available_root()` | 受管根的判定必须保持「一次判定、全进程一致」（I93d §1 的 `OnceLock`）；若登记能改基根，两套判定会分叉 |
| J2 | 对不受管根**禁止**任何写操作：不建目录、不写文件、不 `rename`、不 `remove`、不改时间戳 | 「我们并不清除」是本文的全部意义；只要允许一次写，就无法再向用户承诺所有权边界 |
| J3 | 写操作签名**只接受** `&ManagedModelDir`；`ManagedModelDir` 只能由 `open()` 构造，而 `open()` 校验路径末两段恰为 `local-models/models` | 把「只读」从约定变成**编译期不可违反**：外部路径无法构造出该类型，因此进不了任何写函数 |
| J4 | 不受管根**不声明**为存储条目：不进 `OPTIONAL_SEGMENTS`、不进 `SectionRegistry`、不进 `registry::MANAGED_ROOTS` | 声明条目就意味着「应用拥有它」，与 T2 矛盾（I93a X2 的理由同源） |
| J5 | 不受管根**不参与盘点**：`walk.rs` 不新增分支，`StorageInventoryTotalsDto` 不新增字段，存储页不出现任何相关行 | 盘点是「我们管了多少」的账；把不受管目录算进来会让账目失真，且用户会以为这些目录受应用保护 |
| J6 | 路径即身份：登记表主键是 `canonicalize` 后的绝对路径；同一目录重复登记幂等（`upsert`），不产生第二行 | 与 `workspaces` 完全同构；用派生 id 会引入第二真源 |
| J7 | 登记存 **DB**（`local_model_roots`），不进配置组 | 配置组文件落在 `local-models/` 分区内、随基根切换而移动（I93 D16）；登记是**机器级状态**，必须在切换基根后存活。DB 落 `Data` 基根，不随切换移动 |
| J8 | 移除登记**只删行**，不碰文件；UI 文案必须是「仅取消引用，不删除文件」 | 用户最怕的是「点了一下，模型没了」；文案与行为必须同时到位 |
| J9 | 失效容忍：路径不存在 / 不是目录 / 不可读时，登记行**保留**并标 `missing = true`，不自动删除 | 外接盘未插、网络盘未挂载都是常态；自动删登记等于丢掉用户的选择（同 `workspaces` 的 `probe_missing`） |
| J10 | 扫描范围**只到首层**：只列该目录下的 `*.gguf`，不递归、不跟随软链 | 递归扫未知目录可能命中巨量文件、软链环、权限错误；首层是可预测、有界、与受管 `models/` 同构的。需要更深时把子目录登记为另一个根 |
| J11 | 身份消歧：模型引用是 `(rootPath, id)`；受管模型 `rootPath = null`，不受管模型 `rootPath = 登记路径` | 两个目录里都有 `qwen2.5-7b.gguf` 是常态；只用文件名当键必然串台 |
| J12 | **就地加载，不复制**；「复制进受管根」是独立的显式动作（导入），由用户自己触发 | 用户选择外部目录的动机就是省空间；自动复制会立刻推翻这个动机 |

---

## 3 设计

### 3.1 两类路径（`assistant-local-model/src/paths.rs`）

```rust
pub struct ManagedModelDir(PathBuf);

impl ManagedModelDir {
    /// 唯一构造入口：末两段必须是 `local-models` / `models`。
    pub fn open(dir: PathBuf) -> Result<Self, PathError>;
    pub fn path(&self) -> &Path;
}

pub struct ReadOnlyDir(PathBuf);

impl ReadOnlyDir {
    /// 构造只做「绝对 + is_dir」，不校验首段（外部目录本就不在分区体系内）。
    pub fn open(dir: PathBuf) -> Result<Self, PathError>;
    pub fn path(&self) -> &Path;
}
```

签名约束（J3）：

| 函数 | 参数 | 说明 |
|---|---|---|
| `import` / `remove` / `open_part` / `rename_part` | `&ManagedModelDir` | 所有写操作 |
| `scan` | `&ManagedModelDir` + `&[ReadOnlyDir]` | 读操作两类都收 |
| `read_header` | `&Path` | 纯读，两类共用 |

`ManagedModelDir::open` 的校验不依赖任何全局状态，所以它是**内容式**保证：即便调用方传入外部路径，也只会得到 `Err`，不可能得到可写句柄。负例单测（`V2`）覆盖这一点。

### 3.2 登记表（`assistant-storage/src/local_model_roots.rs`）

```sql
CREATE TABLE IF NOT EXISTS local_model_roots (
  path     TEXT PRIMARY KEY,
  added_at INTEGER NOT NULL,
  used_at  INTEGER NOT NULL
);
```

| 函数 | 语义 |
|---|---|
| `ensure_schema(conn)` | 由 `db.rs` 在迁移链末尾调一次（N5 范式） |
| `list(conn)` | 按 `used_at DESC` 返回全部登记（含失效行） |
| `upsert(conn, path)` | 幂等登记；已存在则只更新 `used_at` |
| `forget(conn, path)` | **只删行**（J8） |
| `touch(conn, path)` | 加载/扫描命中时更新 `used_at` |

路径规范化与显示复用既有两处（`INV6`）：

| 环节 | 复用 |
|---|---|
| 登记前校验 | `tool_setup::validate_workspace_root`（绝对 + `canonicalize` + `is_dir`） |
| 显示 | `app_dirs::strip_verbatim_prefix`（剥离 Windows `\\?\` 前缀） |

存 canonical 形式、显示剥离形式：两者是同一路径的两种形态，**不**在 DB 里存两份。

### 3.3 引用身份与扫描

| 项 | 受管模型 | 不受管模型 |
|---|---|---|
| 来源判定 | `rootPath = null` | `rootPath = 登记路径` |
| `id` | 文件名主干 | 文件名主干（仅在所属根内唯一） |
| 列表来源 | `scan(&ManagedModelDir)` | `scan(&[ReadOnlyDir])`，逐根调用 |
| 加载 | 读受管根内文件 | 读登记路径下文件（**就地**，J12） |
| 删除 | 允许（删受管文件） | **禁止**，命令返回 `unmanagedRoot` |
| 导入到受管根 | — | 允许（显式动作：复制 → `.part` → `rename`） |

`id` 非法字符（`/`、`\`、`:`、`.` 起始等）在扫描时直接跳过，与受管侧同一套过滤。

### 3.4 观测面

| 面 | 行为 |
|---|---|
| 存储页条目行 | **不出现**（J4） |
| 盘点节点与 `totals` | **不计入**（J5） |
| 存储页「打开目录」 | 不可达：`open_dir.rs` 只认 registry key（N3） |
| 设置页（local model） | 单列「外部模型目录」块：路径、模型数、`missing` 徽标、打开、移除登记、添加 |
| 日志 | 登记 / 移除 / 扫描失败各一行；**不**打印目录内容 |

「外部模型目录」块与「存储位置」块是**两块**，语义不同：

| 块 | 回答的问题 |
|---|---|
| 存储位置（I93 D16） | 我们**把新文件写到哪里**（受管，两档） |
| 外部模型目录（本文） | 我们**从哪些目录额外读取**（不受管，任意个） |

### 3.5 边界对照

| 维度 | 受管根 | 不受管根 |
|---|---|---|
| 解析者 | `app_dirs` / `portable` | 用户显式登记 |
| 条目声明 | `SectionRegistry` + `OPTIONAL_SEGMENTS` | 无 |
| 盘点 | `walk` 三棵树 | 不扫 |
| 写入 | 允许（仅 `ManagedModelDir`） | 禁止 |
| 删除文件 | 允许 | 禁止 |
| 存储页可见 | 是 | 否 |
| 体积计入 totals | 是 | 否 |
| 生命周期 | 应用自管 | 用户自管，应用只读 |
| 身份 | 分区首段 key | 规范化绝对路径 |
| 余量事实（I93b） | 适用 | **不适用**（不往里写，无需预检） |

---

## 4 代码改动清单

| # | 文件 | 改动 | 性质 |
|---|---|---|---|
| C1 | `src-tauri/crates/assistant-storage/src/local_model_roots.rs` | **新增**：`SCHEMA` + `ensure_schema` / `list` / `upsert` / `forget` / `touch` | 新模块 |
| C2 | `src-tauri/crates/assistant-storage/src/lib.rs` | `pub mod local_model_roots;` | 导出 |
| C3 | `src-tauri/crates/assistant-storage/src/db.rs` | 迁移链末尾一行 `crate::local_model_roots::ensure_schema(&conn)?;` | 装配 |
| C4 | `src-tauri/crates/assistant-local-model/src/paths.rs` | **新增**：`ManagedModelDir` / `ReadOnlyDir` / `PathError` | 新模块 |
| C5 | `src-tauri/crates/assistant-local-model/src/files.rs` | 写函数签名改 `&ManagedModelDir`；`scan` 增 `&[ReadOnlyDir]`；`ModelEntry` 增 `root_path: Option<String>` | 类型收紧 |
| C6 | `src-tauri/src/cmd/local_model/roots.rs` | `local_model_root_add` / `local_model_root_forget` 两个命令（`local_model_list` 组装 `externalRoots`；打开目录复用 `local_model_open_dir`，入参 `rootPath`） | 命令层 |
| C7 | `src/features/local_model/` | 设置页「外部模型目录」块（添加 / 打开 / 移除登记 / 导入到受管根）+ service 四个函数（`addRoot` / `forgetRoot` / `openDir` / 外部行导入）+ 列表行「外部·只读」徽章 | 前端 |

**不得**改动：`src-tauri/src/cmd/storage/inventory/walk.rs`、`inventory/cache.rs`、`crates/assistant-protocol/src/storage.rs`、`src-tauri/src/app_dirs/registry.rs`、`src-tauri/src/cmd/storage/section.rs`（`OPTIONAL_SEGMENTS` 不加任何外部路径）。这五处**不变**本身就是 J4 / J5 的证据。

---

## 5 装配与门禁

本文件**不是特性**：没有 `features.json` 条目、没有 `#[cfg]`、不进 `FEATURE_CFG_LIMIT`。

| 门禁 | 覆盖内容 |
|---|---|
| `storage_inventory` / `storage_breakdown` | 条目集合与 `totals` 字段**零变化**（J5 的反证） |
| `storage_entry_bindings` | `OPTIONAL_SEGMENTS` 与 registry 条目集合**零变化**（J4） |
| `contract:gen` + `contract:check` | `LocalModelExternalRootDto` 进 `local_model.contract.ts` |
| `cargo test -p assistant-local-model` | `paths.rs` 负例（V2） |
| i18n 五道 | 外部目录块文案双语对齐、无孤儿键 |
| `assert-feature-shed` | 关闭 `local_model` 后 `local_model_roots` 表恒空、无读写者；表本身可留（N5 范式） |

---

## 6 不做（`X`）

| 编号 | 不做 | 理由 |
|---|---|---|
| X1 | 把不受管根当受管基根 | 三处硬约束不满足（I93a §1.2）；两者是互补通道，不是同一件事的两种写法 |
| X2 | 在不受管根内写 / 删 / 改任何内容 | J2；一次例外就摧毁所有权承诺 |
| X3 | 递归扫描不受管根 | J10；不可预测且无界 |
| X4 | 不受管根体积计入存储页 | J5；账目失真 |
| X5 | 自动清理失效登记 | J9；外接盘常态性离线，自动删等于丢用户选择 |
| X6 | 不受管根参与 asset 协议 | 与 I93a X4 同源：模型不经 webview 读取 |
| X7 | 自动把不受管模型复制进受管根 | J12；复制会推翻用户选择外部目录的动机 |

---

## 7 待决（`OQ`）

| 编号 | 待决 | 影响 | 关闭方式 |
|---|---|---|---|
| OQ1 | 同一物理目录的不同写法（大小写差异、软链、相对→绝对）是否算两次登记 | 主键是否天然去重 | 默认：`canonicalize` 后主键天然去重，**不额外做**大小写折叠（与 `workspaces` 一致）；实施时用两个大小写样本验一次 |
| OQ2 | 失效登记在 UI 直显还是折叠 | 设置页信息密度 | **已收敛：直显 + `missing` 徽标**（失效行正是用户需要处理的）；落点见 I93 §8.5「外部模型目录块」 |
| OQ3 | 外部模型行是否提供「导入到受管根」按钮 | 是否多一条命令 | **已收敛：提供**，走既有 `local_model_import`（用户显式选择文件，`defaultPath` 指向该根），不新增命令；落点见 I93 §8.5 |

---

## 8 实施批次

| 批次 | 范围 | 完成判据 |
|---|---|---|
| `R1` | C1–C3（登记表 + `ensure_schema`） | 存量库启动后表自动出现；`upsert` 幂等、`forget` 只删行（单测） |
| `R2` | C4–C5（路径类型 + 签名收紧） | `paths.rs` 负例通过（V2）；`files.rs` 单测全部改到新签名 |
| `R3` | C6–C7（命令 + UI + 文案） | 添加/移除/打开/失效四条场景手工通过；`npm run check` 全绿 |

依赖：`R1 → R2 → R3`。I93 主规格的 `R4`/`R5` 依赖本文 `R2`/`R3`。

---

## 9 验收

### 9.1 静态

- `npm run check` 全绿；
- `cargo test -p assistant-local-model` / `-p assistant-storage` 全绿；
- `npm run contract:gen` 后 `git diff` 只含预期生成物。

### 9.2 单元

| 对象 | 断言 |
|---|---|
| `paths.rs` | `ManagedModelDir::open(外部路径)` → `Err`（V2）；末两段正确时 → `Ok`；`ReadOnlyDir::open(非目录)` → `Err` |
| `files.rs` | 两个根下同名文件产出两条不同 `rootPath` 的条目（J11）；外部目录内**无任何写操作**（用只读目录跑一遍全流程） |
| `local_model_roots` | `upsert` 两次同一路径 → 一行；`forget` 后文件仍在（INV4）；`list` 按 `used_at DESC` |
| `storage_inventory` | 登记一个目录后，盘点结果与登记前**逐字节相同**（J5） |

### 9.3 手工

| 场景 | 期望 |
|---|---|
| 添加一个混着模型与其它文件的目录 | 只列出 `*.gguf`；其它文件不出现、不被改动 |
| 外部模型就地加载 → 生成 | 正常；该目录内文件 mtime 不变（J2） |
| 对外部模型点删除 | 返回 `unmanagedRoot`，界面提示「外部模型不由本应用删除」 |
| 移除登记 | 行消失，文件仍在盘上；重新添加后模型再次出现（J8） |
| 拔掉外接盘后打开设置页 | 该行显示「不可用」徽标，登记保留；插回后恢复（J9） |
| 存储页 | 该目录不出现、`totals` 不变（J4 / J5） |
| 关闭再开启 `local_model` 特性 | 登记仍在（DB 不随特性开关清理），模型列表恢复 |

---

## 10 不变量（`INV`）

| 编号 | 不变量 | 检查方式 |
|---|---|---|
| INV1 | 不受管根内零写入：无 `create_dir` / `write` / `rename` / `remove` 命中外部路径 | 类型约束（J3）+ 只读目录全流程单测 |
| INV2 | 不受管路径不进 `OPTIONAL_SEGMENTS` / `SectionRegistry` / `MANAGED_ROOTS` / `walk.rs` | 上述四文件 `git diff` 为空 |
| INV3 | 不受管根体积不进存储页与 `totals` | `storage_inventory` 前后逐字节比对 |
| INV4 | 移除登记不删文件 | `local_model_roots` 单测（`forget` 后 `path.exists()` 为真） |
| INV5 | 打开目录前必须重新 `is_dir()` 复检 | `root_open` 单测（登记后把目录换成文件 → 返回 `Ok(false)`）；理由见 N6 |
| INV6 | 路径只经两条既有规范化入口：`validate_workspace_root` 与 `strip_verbatim_prefix` | 代码审查（无第二套 `canonicalize` / 前缀剥离实现） |

---

## 11 风险与缓解

| 编号 | 风险 | 缓解 |
|---|---|---|
| K1 | 用户误以为「移除登记」会删文件 | J8 的文案约束 + 二次确认弹窗写明「不删除文件」 |
| K2 | 外部目录读取慢（网络盘、机械盘、超大目录） | 只扫首层（J10）；扫描在 `spawn_blocking` 内跑，界面显示逐根进度 |
| K3 | 同名文件跨根串台 | J11 的 `(rootPath, id)` 身份 + 单测覆盖 |
| K4 | 用户把系统目录登记为根 | 只读（J2）+ 只列 `*.gguf` + 不递归（J10）把影响面限制在「读目录」；日志不打印目录内容 |

---

## 12 交叉引用

| 主题 | 文档 |
|---|---|
| 受管基根与便携根 | [I93a-app-dir-managed-base-pre-spec](./I93a-app-dir-managed-base-pre-spec.md) |
| 磁盘余量事实（仅受管根适用） | [I93b-disk-free-space-pre-spec](./I93b-disk-free-space-pre-spec.md) |
| 消费方：模型来源、命令、界面 | [I93-local-model-embedded-spec](./I93-local-model-embedded-spec.md) |
| 标识约定 | [dom-identifier-spec](./dom-identifier-spec.md) |
</content>
</invoke>