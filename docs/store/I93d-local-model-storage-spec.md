# I93d — 本地模型存储规格

| 项 | 值 |
|---|---|
| 状态 | 设计规格（待实施）；父规格 [I93](./I93-local-model-embedded-spec.md) |
| 日期 | 2026-12-03 |
| 类型 | **子规格**（本地模型存储域：位置选择、目录布局、两类来源、文件层动作、存储分区、7 条存储命令与 DTO、conf 落点） |
| 依据 | [I93](./I93-local-model-embedded-spec.md)（父规格：引擎、错误码总表、装配与门禁）、[I93a](./I93a-app-dir-managed-base-pre-spec.md)（第四基根 `Portable` 的位置事实）、[I93b](./I93b-disk-free-space-pre-spec.md)（余量事实 `available_space`）、[I93c](./I93c-unmanaged-root-pre-spec.md)（不受管根与只读引用）、[I93e](./I93e-custom-root-spec.md)（第五基根 `Custom` 与 `app-root` 声明）、[I97](./I97-external-dir-spec.md)（外部目录通用分类与共享层 `validate_root` / `probe_openable_dir`）、[I27](./I27-ext-data-store-spec.md)（`ExtStore`）、[doc-naming-spec](./doc-naming-spec.md)、[CODE-SPLIT-PRINCIPLE](../principle/CODE-SPLIT-PRINCIPLE.md) |
| 关联 | [quicktask-storage-entry-code-spec](./quicktask-storage-entry-code-spec.md)（`N10`：原 `E1`/`E2` 与 core 撞号，本文改 `LM1`/`LM2` 后关闭）、[ARCHITECTURE](../ARCHITECTURE.md)、[crate-architecture](./crate-architecture.md) |
| 一句话 | 受管模型只落在**用户显式选择的**一个受管基根下的 `<root>/local-models/`；位置是一份**单字段声明**（三档互斥、无默认回退），`portable` 档额外写一个 0 字节的 `assistant.maker` 作为「这个 `data` 目录被选中且当时可写」的证据；外部目录只读、不持久化、不盘点 |

**职责边界（本文存在的前提）**：

| 文档 | 负责 | **不负责** |
|---|---|---|
| **I93d（本文）** | 位置声明的形态与落点、三档解析与切换序列、标记文件、目录布局、两类来源、文件层动作（扫描 / 校验 / 导入 / 删除）、存储分区与条目自述、7 条存储命令与存储 DTO、conf 组落点 | 引擎与流式、提示词、错误码总表、前端页面结构、装配与门禁（[I93](./I93-local-model-embedded-spec.md)） |
| [I93](./I93-local-model-embedded-spec.md)（父规格） | 引擎（`engine.rs`）、提示词与模板、错误码总表（§4.7）、命令装配与事件、前端页面、聊天接入、装配与门禁、不变量全集与验收框架 | 磁盘上的任何布局与位置判据（本文） |
| [I97](./I97-external-dir-spec.md) | 外部目录的**通用**分类（空间 × 权属）、策略档、共享层 `validate_root` / `probe_openable_dir` | 本地模型的存储模型与落点 |
| [I93a](./I93a-app-dir-managed-base-pre-spec.md) | 第四基根 `RootScope::Portable` 的**位置事实**（`<exe 目录>/data`）与按 `scope` 建树 | 标记、准入判定、进程级缓存（本文） |
| [I93e](./I93e-custom-root-spec.md) | 第五基根 `RootScope::Custom`、`app-root` 声明、`custom_root::state()` 三态、`set_storage_custom_root` | 本地模型**怎么用**这个根（本文） |
| [I93c](./I93c-unmanaged-root-pre-spec.md) | 不受管根与只读引用的边界（零写入、不持久化、不盘点） | 受管落点与受管目录布局 |

**单源事实**：位置怎么选、落点在哪、标记是什么，**只**在本文定义；父规格与兄弟规格凡涉及此处只给结论与链接，**不提供第二套判据**。反向亦然：本文不定义引擎行为、不定义错误码语义（只引用父规格 §4.7 的码值）。

**编号约定**：`T1–T6` 术语、`S1–S12` 判据、`LM1`–`LM2` 分区条目、`C1–C13` 代码改动、`INV2` / `INV7` / `INV13`–`INV18`（沿用父规格 §14 序列）、`X1–X12` 不做、`OQ1–OQ3` 待决、`K1–K4` 风险、`R1–R3` 批次、`§10.1` / `§10.2` 验收（父规格 §13 引用这两个锚点）。跨文档引用一律带文档前缀（`I93 §4.7`、`I93e §2.1`），裸写 `§` 指本文。

---

## 0 术语与判据

| 编号 | 术语 | 含义 |
|---|---|---|
| `T1` | **受管基根（`<root>`）** | 用户显式选择的那一个基根：`Portable` = `<exe 目录>/data`（I93a J3）、`Local` = 系统本地数据目录（`AppDirs::local()`）、`Custom` = `app-root` 声明的绝对路径（I93e §2）。**未选择时不存在任何 `<root>`** |
| `T2` | **位置声明** | `ExtStore` 单条目 `local-model` 的 `{"location": ...}`，落点固定在配置区、与所选根无关 |
| `T3` | **标记（`assistant.maker`）** | `portable` 档独有的 0 字节文件，**只**表达「这个 `data` 目录被选中过且当时可写」；不承载内容、不解析 |
| `T4` | **受管模型目录** | `<root>/local-models/models/`，受管模型的唯一落点（`ManagedModelDir`） |
| `T5` | **两类来源** | 受管（`<T4>`，读写删）与不受管（用户本次会话打开的外部目录，只读、不持久化、不盘点） |
| `T6` | **位置事实** | `LocalModelStorageDto`（§4.1），由一次解析（`location_state()`）派生出的全部字段 |

| 编号 | 判据 | 理由 |
|---|---|---|
| `S1` | **受管落点唯一**：受管模型与 conf 只落在 `<root>/local-models/`，不存在第二处写入路径 | 目录即真源（I93 D6）；第二落点必然产生「哪份才算」的分叉 |
| `S2` | **位置声明单源**：三档写在**同一个** `ExtStore` 条目的**同一个**字段里，单值枚举 ⇒ 至多一个有效档位；未声明即无落点，任何命令不得回退到任一基根 | 三个标记文件的组合表达「互斥」需要 4 种状态机，且天然允许「两个都写」；单值声明把互斥交给类型（I93 D16 的「无默认回退」） |
| `S3` | **标记只证明可写与「同一目录」**：仅在 `portable` 档写 `assistant.maker`；每次选择 `portable` 都重写一次（原子替换），写成功即可写，**不做探针**；启动期只判「是否存在且为普通文件」 | `create_dir_all` 对已存在目录恒成功，证明不了可写；一次真实文件写入才是判据（I93a J5）。存在性另有不可替代的用途：`<exe>` 被搬走后派生根会变成**另一个**目录，标记缺失即「不是用户确认过的那个 `data`」 |
| `S4` | **标记落点必须在分区条目覆盖范围内**：标记落在 `<T4>`（被 `LM1` 的 `RecursiveTree` 覆盖），**不得**落在 `<root>` 首层或 `local-models/` 首层 | 落在 `<root>` 首层 → 首层分类为 `Unregistered`（假告警）；落在 `local-models/` 首层 → 成为分区「不可命名」余量（0 字节但仍计 1 个）。两种都是「自己制造的噪音」 |
| `S5` | **`local` 档不写标记** | 系统本地数据目录是应用自己创建并长期使用的固定目录，标记无事实可承载；为「机制统一」保留一个空标记就是杂乱（I93e `X26` 的反向教训） |
| `S6` | **`custom` 档不写标记** | 该根的**路径**已经由 `app-root` 声明（I93e §2），目录内再放标记即第二真源（I93e INV27）；可写性由「建 `<root>/local-models/models` 目录」这一次真实写入暴露（失败 → `customWriteFailed`） |
| `S7` | **目录即真源**：不建索引文件、不建模型索引表、不写 `extensions.json`；`id` = 文件名主干 | 索引 = 第二真源（I93 D6）；元数据从 GGUF 头现读（I93 §4.2） |
| `S8` | **两类来源的权限固定**：受管 = 读 / 写 / 删；不受管 = 只读（I93c J2） | 外部目录归用户；删除权在文件管理器 |
| `S9` | **外部根不进盘点**：不声明条目、不进 `OPTIONAL_SEGMENTS`、不计入任何 `totals` | 「我们管了多少」不含用户自己的目录（I93 D20、I93c J4 / J5） |
| `S10` | **切换重启生效**：`available_root()` 是进程级 `OnceLock`；本进程用旧根直到重启，`root`（生效）与 `target`（声明解析）表达差异 | `ConfGroup::get_conf_dir()` 是静态函数，落点若在会话中热变，conf 与已加载模型会各说各话；缓存保留「一个进程一个根」 |
| `S11` | **切换不迁移、不删旧数据**：旧根下的模型与 conf 原样留在盘上 | 模型是大文件；跨盘搬移是独立功能（`X5`），静默搬移还会让「用户选 A 结果数据在 B」 |
| `S12` | **位置事实单次解析、多处投影**：`state` / `location` / `root` / `target` / `portableSelectable` / `custom` / `availableBytes` 全部来自同一次 `location_state()` 结论；**唯一下发路径**是 `custom.path`（用户输入身份，与 `externalRoots[].path` 同档） | 多真源会立刻出现「声明 `portable` 而落点是 `local`」这类组合（父规格 INV13）；受管数据落点不下发，避免把本机路径进 wire |

---

## 1 位置选择

### 1.1 位置声明（唯一真源）

| 项 | 值 |
|---|---|
| `ext_id` | `local-model`（= 工具 id，I93 D4 的默认规则；I93e §2.1 的 `app-root` 是唯一例外） |
| 文件名 | `ext-local-model.json`（由 `ext_file_name()` 拼出，不手写） |
| 落点 | `<config>/com.assistant/config/extensions/`（`CoreEntry::ExtConf` 的受管目录，I27 §5） |
| 内容 | 单字段对象：`{"location": "portable" \| "local" \| "custom"}` |
| 上限 | 64 KiB（I27 `MAX_ENTRY_BYTES`）；实际序列化约 40 字节 |
| 写入 | `ExtStore::set("local-model", value)`（原子替换 + 目录级锁 `EXT_LOCK_KEY`，I27 §4.2） |
| 读取 | `ExtStore::get("local-model")` → `Option<Value>` |
| 构造 | **必须** `ExtStore::for_default_dir()`，**不得**经 `ConfGroup::get_conf_dir()` | 

最后一行是硬要求：本特性的 `LocalModelConf::get_conf_dir()` 已被覆盖到 `<root>/local-models/`（§6），用它去读位置声明就会「读声明先要知道根、知道根要先读声明」——自循环。`for_default_dir()` 的落点与所选根无关，循环解除（I93e INV31 的同一条理由）。

**读取降级**（与 I93e §2.2 同一口径，不另立判据）：

| 情况 | 处理 |
|---|---|
| 条目不存在 | 未声明 → `state = notSelected`（不写盘、不建目录） |
| 解析失败 / 非对象 / 超 64 KiB | `ExtStore::get` 返回 `Err`；按未声明处理 + 一行 warn，**不**让应用启动失败、**不**覆盖用户文件 |
| 缺 `location` / 非字符串 / 值不在三档内 | 按未声明处理 + 一行 warn（同一套判据，避免「半合法」状态） |

### 1.2 三档与解析（`location_state()`）

`root_policy.rs` 提供**一次**解析，返回封闭七值。`state` 与命令失败原因码同名（`notSelected` / `platformUnsupported` / `exeDirUnresolved` / `markerMissing` / `customRootNotDeclared` / `customRootMissing`），`ok` 不带原因码。

| `state` | 触发 | 落点 |
|---|---|---|
| `ok` | 声明有效且目标可用（见下三行） | `Some(<root>)` |
| `notSelected` | 未声明 / 声明不可解析 | `None` |
| `platformUnsupported` | 声明 = `portable`，且本机不允许（macOS 签名包内写 `<exe 目录>` 会破坏签名完整性，I93 §8.6） | `None` |
| `exeDirUnresolved` | 声明 = `portable`，取不到 `<exe 目录>` | `None` |
| `markerMissing` | 声明 = `portable`，`<T4>/assistant.maker` 不存在或不是普通文件 | `None` |
| `customRootNotDeclared` | 声明 = `custom`，`app-root` 为 `NotDeclared` | `None` |
| `customRootMissing` | 声明 = `custom`，`app-root` 为 `Missing(path)`（`is_dir()` 为假） | `None` |
| （`ok` 的三种来源） | `portable`：标记存在；`local`：`AppDirs::local()` 可取；`custom`：`app-root` 为 `Ok(path)` | 对应根 |

规则：

- **`local` 档不检查目录是否存在、不建目录**：基根恒存在（I93a 的「无条件位置事实」同构），目录缺失由首次写入的 `ioError` 暴露；
- **`markerMissing` 不是「标记机制失效」而是设计意图**：用户把 `<exe>` 搬到别的文件夹后，派生根指向**另一个** `data` 目录，标记缺失即拒绝使用（否则会静默把新空目录当成用户的存储位置，违反 `S2` 的无默认回退）；
- **`custom` 档的路径只从 `custom_root::state()` 取**，消费方不自己读 `app-root`、不自己拼路径（I93e S9）；
- 平台判定**只**在 `portable` 档生效；`local` / `custom` 不受平台约束；
- `state` 是**读侧**七值，只描述「现在能不能用」；**写侧**失败另有原因码（§1.4 的 `platformUnsupported` / `exeDirUnresolved` / `markerWriteFailed` / `customRootNotDeclared` / `customRootMissing` / `customWriteFailed`），两者不共用一个字段（`state` 里没有 `markerWriteFailed`，写侧也不报 `markerMissing`）。

### 1.3 标记（`assistant.maker`，唯一）

| 项 | 值 |
|---|---|
| 路径 | `<exe 目录>/data/local-models/models/assistant.maker` |
| 内容 | 空（0 字节）。**不**写版本、不写时间、不写路径 |
| 写入时机 | 仅 `set_location(portable)` 时（每次选择都重写，原子替换） |
| 判定时机 | 每次 `location_state()` 解析 `portable` 时（一次 `metadata`，`is_file()`） |
| 删除时机 | 应用**不**删它。用户手动删除的后果只有一个：`markerMissing` → 需重选（`OQ1`） |
| 切换离开 `portable` | **不删**。标记无独立语义（选择只由声明表达），留着不构成第二真源；重新选回 `portable` 时覆盖写 |

**为什么恰好是这一个标记**（三档逐一）：

| 档位 | 标记 | 结论 |
|---|---|---|
| `portable` | 有 | 唯一一个「不可替代」：派生根随 `<exe>` 位置变化，只有目录内的痕迹能证明「这就是用户确认过的 `data`」，且写入这一次是唯一免探针的可写证据（`S3`） |
| `local` | 无 | 固定目录 + 应用自建，标记无事实可承载（`S5`）。原 `local.marker` 还落在本地基根**首层**，被盘点判成 `Unregistered` 假告警（`S4` 的反面） |
| `custom` | 无 | 路径已在配置区声明（I93e §2.1），目录内再写一份即第二真源（`S6`） |

**标记不是配置**：它不参与任何判定分支的输入组合（`location_state()` 只判「有 / 无」），因此不需要版本号与迁移——这也是它保持 0 字节的理由。

### 1.4 切换序列（`set_location`）

入参 `LocalModelLocationInputDto { location }`，**无任意路径入参**（父规格 INV14 的复原；`custom` 的路径由 core 的 `set_storage_custom_root` 提供，I93e §4）。

| 目标 | 序列 | 失败 |
|---|---|---|
| `local` | ① 单次 `ExtStore::set("local-model", {"location":"local"})` | ① `ioError`，盘上仍是旧值（原子替换） |
| `portable` | ① 平台判定（不允许 → 拒绝，**不写盘**）② 取 `<exe 目录>` ③ `create_dir_all(<T4>)` + 原子写 `assistant.maker` ④ 单次 `ExtStore::set(..., {"location":"portable"})` | ① `locationUnavailable(platformUnsupported)`；② `locationUnavailable(exeDirUnresolved)`；③ `locationUnavailable(markerWriteFailed)`；④ `ioError`（标记留在盘上，声明仍是旧值——标记无独立语义，故不构成半状态） |
| `custom` | ① `custom_root::state()`：`NotDeclared` → 拒绝；`Missing` → 拒绝；`Ok(path)` → ② `create_dir_all(<path>/local-models/models)` ③ 单次 `ExtStore::set(..., {"location":"custom"})` | ① `locationUnavailable(customRootNotDeclared)` / `locationUnavailable(customRootMissing)`；② `locationUnavailable(customWriteFailed)`；③ `ioError` |

三条硬约束：

1. **顺序固定为「先证明、后提交」**：可写证据（标记 / 建目录）先于声明写入；声明是唯一提交点，写失败即整次切换失败。
2. **不写不删 `app-root`**：自选根的声明生命周期完全归 core（I93e `S10`）；本特性只读它。
3. **不迁移、不删旧数据**（`S11`）：切换只改声明，旧根下的 `local-models/` 原样留在盘上。

**切换后本进程仍用旧根**（`S10`）：`available_root()` 的 `OnceLock` 不会因声明变化而重置，`set_location` 的返回值里 `root`（旧）与 `target`（新）不同，前端显示「重启后生效」（父规格 §8.5）。

### 1.5 缓存与生效

```rust
/// 本进程生效的受管落点（一次解析 + OnceLock）；未选择 / 不可用时 None。
pub fn available_root() -> Option<&'static Path>;

/// 按**当前**声明现算的落点（不缓存）；供 set_location 的 target 与位置事实用。
pub fn resolve_target() -> LocationState;
```

| 判据 | 结论 |
|---|---|
| `available_root()` 的消费者 | `LocalModelConf::get_conf_dir()`（§6）、7 条存储命令的路径解析、引擎加载路径 |
| `available_root()` 的解析次数 | 进程内**一次**（`OnceLock`）；首次在插件 `on_setup` 的装配期（分区注册前必须知道根） |
| 缓存保留三态 | 缓存的是 `LocationState` 的完整结论，**不得**塌缩成 `Option<PathBuf>`（I93e INV30 的同一条理由：要能区分「没选」与「选了但盘不在」） |
| 声明被外部改动 | 不热生效；重启后按新声明解析（`OQ2` 与本条同结论） |

---

## 2 目录布局与两类来源

```
<root>/                                  ← 受管基根（三档之一；未选择时不存在任何 <root>）
└── local-models/                        ← 分区首段（SectionEntry.scope = 当前档位）
    ├── local-model-config.json          ← LM2：conf 组落点（§6）
    └── models/                          ← LM1：受管模型目录（T4 / ManagedModelDir）
        ├── <id>.gguf                    ← 受管模型（id = 文件名主干）
        ├── <id>.gguf.tmp                ← 导入临时（原子改名的前半段，§3）
        └── assistant.maker              ← 仅 portable 档：0 字节标记（§1.3）
```

| 项 | 规则 |
|---|---|
| 首段名 | `local-models`（kebab-case，与 `security` 同形；core 只登记这一处首段事实，`OPTIONAL_SEGMENTS`） |
| 受管目录 | 末两段**必须**恰为 `local-models/models`；`ManagedModelDir::open()` 构造时校验（I93c §3.1 同一不变量） |
| 模型文件名 | `<id>.gguf`；`id` 取主干，单段名校验同 `is_safe_segment`（不含分隔符 / 上跳 / NUL / 控制符） |
| 事实字段 | `sizeBytes` 来自 `metadata.len()`；`architecture` / `contextTrain` / `quantization` 来自 GGUF 头现读，缺失即 `null`（I93 D8） |
| 模型文件可回收性 | **不可回收**（`action: None`，§7）——盘点是只读观测（父规格 §7） |

**两类来源**：

| 维度 | 受管 | 不受管（外部目录） |
|---|---|---|
| 位置 | `<root>/local-models/models/` | 用户本次会话打开的任意绝对路径（I97 §4.1 校验） |
| 权限 | 读 / 写 / 删 | **只读**（I93c J2） |
| 身份 | `managed:<id>` | `external:<rootPath>\|<id>`（I93 D3a 的复合串） |
| 持久化 | 目录即真源 | **不持久化**：只存在于前端 store 的会话内列表（I93c J7） |
| 盘点 | 进 `LM1` 条目与 `totals` | 不声明条目、不盘点（`S9`） |
| 删除 | 允许（二次确认，父规格 §8.7） | 拒绝：`unmanagedRoot`（I93c J2） |
| 关闭 | — | 只从会话列表移除引用，不碰文件 |

**两类来源的边界是编译期的**：写函数只接受 `&ManagedModelDir`，`ReadOnlyDir` 不暴露任何可变路径（§3 末）。

---

## 3 文件层动作（`files.rs`）

### 3.1 扫描（`scan`）

| 项 | 规则 |
|---|---|
| 输入 | `&ManagedModelDir`（受管）或 `&ReadOnlyDir`（外部） |
| 筛选 | `is_file()` 且扩展名 `.gguf`（**大小写不敏感**） |
| 排除 | 伴生后缀（`-journal` / `-wal` / `-shm` / `.tmp` / `.lock`，与 `classify.rs` 的 `COMPANION_SUFFIXES` 同口径）+ 标记文件 `assistant.maker` |
| `id` | 文件名主干（原样）；重名判定按 `to_ascii_lowercase()` 比较（Windows / macOS 大小写不敏感，Linux 采用同一口径，避免跨平台行为漂移） |
| 单段名校验 | `is_safe_segment` 同口径；不合法的名字**跳过并记一行 warn**（不因一个脏文件让整次列表失败） |
| 损坏文件 | **照常列出**：`sizeBytes` 有值、`valid: false`、事实字段全 `null` | 
| 排序 | `id` 升序（稳定，便于前端做快照比对） |
| 不递归 | 只看 `<models>/` 首层（模型不嵌套；嵌套会让「目录即真源」变成遍历整棵树） |

损坏文件必须列出的理由：父规格 D18 的「已占用 = 列表 `sizeBytes` 之和」若漏掉坏文件，就会与存储页的分区字节数对不上——两个口径必须同源。

### 3.2 校验（`validate`）

| 检查 | 失败 |
|---|---|
| 扩展名 `.gguf`（大小写不敏感） | `invalidModelFile`（`detail: "extension"`） |
| `is_file()` | `invalidModelFile`（`detail: "notFile"`） |
| 主干通过单段名校验、非空、不以 `.` 开头 | `invalidModelFile`（`detail: "invalidName"`） |
| GGUF 头解析（magic `GGUF`、版本 2/3、KV 上限） | `invalidModelFile`（I93 §4.2 的判据与上限，本文不复述） |

只读文件头，**不读张量数据**；解析实现与上限全部在父规格 §4.2。

### 3.3 导入（`import`）

```
① 位置 ok（否则 locationUnavailable）
② validate(source)
③ alreadyExists 判定（目标 <models>/<id>.gguf 已存在 → 拒绝，不覆盖）
④ 余量预检（available_space(<root>) 现取；源大小 > 可用 → insufficientSpace）
⑤ 复制到 <models>/<id>.gguf.tmp（失败即删除 .tmp，尽力而为）
⑥ fs::rename(.tmp → .gguf)（同目录改名，原子）
⑦ 返回 LocalModelInfoDto（现读头 + metadata.len()）
```

| 规则 | 说明 |
|---|---|
| **不覆盖** | 目标存在即 `alreadyExists`（`X11`）；用户要先删除再导入 |
| **原子** | 只经 `.tmp` + 同目录 `rename`；中途失败不产生「半个模型」（INV7） |
| **余量预检在命令层** | `available_space()` 属 `assistant-resource-probe`（I93b），crate 不新增该依赖（父规格 C1）；预检在 `cmd/local_model/models.rs`，crate 只做复制 |
| **源文件不动** | 复制，不移动（用户源目录里的文件保持原样） |
| **导入后必 `valid`** | 已在 ② 校验通过，故 `valid: true` 恒成立 |

### 3.4 删除（`remove`）

| 前置 | 失败 |
|---|---|
| `rootPath != null`（外部） | `unmanagedRoot`（`detail` 固定文案「外部模型不由本应用删除」，I93c J2 / J8） |
| 引擎加载中 / 推理中 | `busy`（父规格 §4.4） |
| 文件不存在 | `notFound` |
| 删除失败 | `ioError` |

只删 `<models>/<id>.gguf`：不删 `models/`、不删 conf、不删标记、不清理父目录。

### 3.5 两类路径类型（`paths.rs`）

```rust
/// 受管模型目录：只能由 open() 构造，末两段必须恰为 local-models/models。
pub struct ManagedModelDir(PathBuf);

/// 只读目录：只能由 open(已校验的 canonical 路径) 构造，不暴露任何写入口。
pub struct ReadOnlyDir(PathBuf);
```

| 项 | 规则 |
|---|---|
| `ManagedModelDir::open(root)` | 校验末两段 + `create_dir_all`（导入前确保目录存在）；失败 → `ioError` |
| `ReadOnlyDir::open(path)` | 不校验（校验在共享层 `external_dir::validate_root`，I97 §4.1）；只读使用 |
| 写函数签名 | 只接受 `&ManagedModelDir`；**不存在**接受 `&Path` 或 `&ReadOnlyDir` 的写函数 |
| 保证 | 外部目录零写入是**编译期**的，不靠运行时判空（INV16） |

---

## 4 位置事实与 `set_location` / `open_dir`

### 4.1 `LocalModelStorageDto` 字段与来源

| 字段 | 类型 | 来源 |
|---|---|---|
| `location` | `LocalModelLocationDto \| null` | 声明的原值；`null` = 未声明（`state` 必为 `notSelected`） |
| `state` | `LocalModelLocationStateDto` | `location_state()` 的封闭七值（§1.2） |
| `root` | `String \| null` | `available_root()`（**本进程生效**）的显示形态；不可用时 `null` |
| `target` | `String \| null` | `resolve_target()`（**按当前声明现算**）的显示形态；不可用时 `null` |
| `portableSelectable` | `bool` | 平台是否允许选 `portable`（macOS 签名包 `false`）；用于设置页置灰，不随声明变化 |
| `custom` | `LocalModelCustomRootDto \| null` | `custom_root::state()` 的三态投影；`null` 仅当 `app-root` 条目本身不可读（§1.1 的降级） |
| `availableBytes` | `u64 \| null` | `available_space(<root>)` **现取**（I93b J4 不缓存）；`root == null` 或取数失败 → `null` |

规则：

- **显示形态**：路径一律 `strip_verbatim_prefix`（`app_dirs/form.rs`，父规格 N28），不下发 verbatim 前缀；
- **不发明路径**：受管数据落点只在 `root` / `target` 两处出现，`custom.path` 是唯一「用户输入路径」例外（`S12`、I93e §7）；
- **不另算第二套**：`root` / `target` 的字符串比较由前端做（`root !== target` → 显示「重启后生效」），后端不做「是否生效」布尔（INV13）。

### 4.2 `set_location`

见 §1.4。返回 `LocalModelStorageDto`（按**写入后**的声明现算 `target`，`root` 仍是本进程生效值）。

### 4.3 `open_dir`

| 项 | 规则 |
|---|---|
| 打开目标 | `<root>/local-models/models/`（用户可见的模型文件所在目录） |
| 位置不可用 | 返回 `Ok(false)`，不报错（与 I81 INV3 同构：无落点即无可打开） |
| 目录不存在 | `Ok(false)`；**不** `create_dir_all`（打开目录不是写操作） |
| 打开方式 | 只经 `external_dir::probe_openable_dir`（I97 §4.2）：先 `is_dir()` 判定，再由命令体 `open_path` |

---

## 5 存储类命令与 DTO

### 5.1 命令（7 条，全部注册在插件 `invoke_handler`）

引擎与状态类 6 条在父规格 §5.1；本节 7 条与之同属插件 `invoke_handler`，装配口径不变。

| 命令 | 入参 | 出参 | 前置 / 失败 |
|---|---|---|---|
| `local_model_list` | — | `LocalModelListDto` | 无前置；位置不可用 → `models: []`（**不报错**，事实在 `storage`） |
| `local_model_import` | `LocalModelImportInputDto` | `LocalModelInfoDto` | 位置 `ok`；`locationUnavailable` / `invalidModelFile` / `alreadyExists` / `insufficientSpace` / `ioError` |
| `local_model_remove` | `LocalModelRefDto` | `()` | 受管（`rootPath === null`）；`unmanagedRoot` / `notFound` / `busy` / `ioError` |
| `local_model_set_location` | `LocalModelLocationInputDto` | `LocalModelStorageDto` | **无任意路径入参**；`locationUnavailable`（`platformUnsupported` / `exeDirUnresolved` / `markerWriteFailed` / `customRootNotDeclared` / `customRootMissing` / `customWriteFailed`）/ `ioError` |
| `local_model_scan_dir` | `LocalModelOpenDirInputDto` | `LocalModelScanDto` | `invalidRoot`（`notAbsolute` / `notDirectory` / `notUtf8` / `unreadable`，I97 §4.1） |
| `local_model_describe` | `LocalModelRefDto` | `LocalModelInfoDto` | `notFound`（受管文件缺失、外部根不可用都归 `notFound`；`detail` 只说明成因，不含路径） |
| `local_model_open_dir` | — | `bool` | 位置不可用 → `Ok(false)`；§4.3 |

约定（与父规格 §5.1 同一套，不重复）：

- 同步命令体只做状态读写与 `spawn_blocking` 派发，阻塞工作不在命令体内；
- 入参 `#[serde(deny_unknown_fields)]` + `Option` 用 `#[ts(optional = nullable)]`；出参 `Option` **不**加 `skip_serializing_if`；
- 前端一律字面量命令名；命令出现在 `commands.contract.ts` 的 `local-model` 组，**不出现**在 core 组。

### 5.2 DTO（11 个，全部落 `assistant-local-model/src/dto/storage.rs`）

| DTO | 字段（camelCase wire） |
|---|---|
| `LocalModelLocationDto` | `portable` \| `local` \| `custom` |
| `LocalModelLocationStateDto` | `ok` \| `notSelected` \| `platformUnsupported` \| `exeDirUnresolved` \| `markerMissing` \| `customRootNotDeclared` \| `customRootMissing` |
| `LocalModelCustomRootDto` | `state: notDeclared \| missing \| ok`、`path: String \| null`（仅 `missing` / `ok` 有值） |
| `LocalModelStorageDto` | 见 §4.1 |
| `LocalModelRefDto` | `rootPath: String \| null`（`null` = 受管）、`id: String` |
| `LocalModelInfoDto` | `ref: LocalModelRefDto`、`displayName: String`、`sizeBytes: u64`、`valid: bool`、`architecture: String \| null`、`contextTrain: u32 \| null`、`quantization: String \| null` |
| `LocalModelListDto` | `storage: LocalModelStorageDto`、`models: LocalModelInfoDto[]` |
| `LocalModelScanDto` | `rootPath: String`、`models: LocalModelInfoDto[]` |
| `LocalModelLocationInputDto` | `location: LocalModelLocationDto` |
| `LocalModelOpenDirInputDto` | `path: String`（`scan_dir` 的入参；语义 = 「用户要打开 / 扫描的目录」） |
| `LocalModelImportInputDto` | `sourcePath: String` |

- `LocalModelRefDto` 由 `load` / `remove` / `describe` 共用（二元身份属于存储域，父规格 §5.3 只引用），定义留在本表，**不**另立 `LocalModelLoadInputDto`：`rootPath === null` 即受管，非空即外部根，路径形态与 `externalRoots[].path` 同档；
- 入参 DTO（`LocalModelRefDto` / `LocalModelLocationInputDto` / `LocalModelOpenDirInputDto` / `LocalModelImportInputDto`）全部 `#[serde(deny_unknown_fields)]`，`Option` 字段用 `#[ts(optional = nullable)]`；
- 出参 DTO 的 `Option` **不加** `skip_serializing_if`：键恒在、值 `null`（父规格 §5.1 约定）；
- `sizeBytes` 是 `u64`，契约渲染必须 `Config::from_env().with_large_int("number")`（父规格 N12），与 protocol 口径一致；
- `displayName` = 文件名主干**原样**（不翻译、不截断；省略号由前端加）；
- `valid: false` 时 `architecture` / `contextTrain` / `quantization` 必为 `null`（父规格 INV5 的「不编造」），`sizeBytes` 仍有值（§3.1 的损坏文件照常列出）；
- 存储 DTO 全部落在 `dto/storage.rs`，与引擎类 DTO（`dto/engine.rs`）分开：前者被 7 条存储命令消费，后者被 6 条引擎命令消费，两者只在 `LocalModelRefDto` / `LocalModelErrorDto` 两处交叉（交叉项只在一处定义）。

---

## 6 配置组落点（`LocalModelConf`）

| 项 | 值 |
|---|---|
| 组 | `LocalModelConf`（字段、默认值与 `settings.fields` 声明见父规格 §6，本文不重复） |
| 落点 | `<root>/local-models/local-model-config.json`（覆写 `ConfGroup::get_conf_dir()`，`<root>` = `root_policy::available_root()` 的**同一结论**） |
| 未选择位置 | `get_conf_dir()` 返回 `Err`，**不**落到任何基根（无默认回退） |
| 分区归属 | 被 `LM2` 覆盖（§7），与 `models/` 同层（`SectionEntry` 首段必须命中 `OPTIONAL_SEGMENTS`，故不能再落配置基根；与 vault 的 `get_conf_dir()` 同款，父规格 N22） |
| 旧位置 | **不接管、不迁移**：`adopt_legacy` 保持默认 `None`。旧布局下配置落在配置基根，而「旧布局对应哪个根」已不可判定，接管等于猜测 |

### 6.1 读写语义

| 场景 | 行为 |
|---|---|
| 读（位置 `ok`） | `LocalModelConf::load()`；首次读取时 `load_conf` 会写一份默认文件（既有语义，不是本特性新增的写） |
| 读（位置非 `ok`） | 命令层**先**判 `available_root() == None` → 直接返回内存默认值，**不读不写**（父规格 §5.1 的 `local_model_get_conf` 不报错） |
| 读（文件损坏） | `LenientWithMigrate` 回退默认值并写回（既有语义） |
| 写（位置 `ok`） | settings 保存链 → `apply_conf` → `LocalModelConf::save()` → `atomic_write`（自动建父目录，`.tmp` + 同目录改名） |
| 写（位置非 `ok`） | `save()` 返回 `Err`，core 的保存链**如实报失败**；不改落到任何基根 |

### 6.2 切换位置对配置的影响

- 配置随 `<root>` 一起换位置：新根首次读取生成默认值，**旧根下的 `local-model-config.json` 原样留存**（`S11`，不搬移、不删除）；
- 因此「切换后参数回到默认」是设计结果而非缺陷：设置页在切换确认时提示这一点（父规格 §8.5 的文案），后端不做参数迁移（父规格 D16 的「不迁移、不删旧数据」）；
- 位置非 `ok` 时设置页参数区只读并提示「先选择存储位置」（父规格 §8.5），后端语义仍是「读回默认、写报错」——两层都拦，避免绕过 UI 的写入落到某个基根。

### 6.3 为什么不能复用 `ConfGroup` 去读位置声明

`get_conf_dir()` 依赖 `available_root()`，而 `available_root()` 依赖位置声明；若位置声明经 `ExtStore::for_default_dir()` 之外的路径读取（例如借 `ConfGroup` 的落点），就形成「读声明 → 求根 → 读声明」的自循环，`OnceLock` 重入会死锁（I93e INV31 的同一条理由）。本特性的三条读取路径因此固定为：

| 数据 | 读取入口 | 是否依赖 `<root>` |
|---|---|---|
| 位置声明（`local-model` 条目） | `ExtStore::for_default_dir()` | 否（落点固定） |
| 自选根声明（`app-root` 条目） | `custom_root::state()`（内部同样只经 `for_default_dir()`，I93e §2.2） | 否（落点固定） |
| 引擎参数（`local-model-config.json`） | `LocalModelConf::load()` → `get_conf_dir()` → `available_root()` | **是**（允许，因为它不是位置事实的输入） |

---

## 7 存储分区（`local-models`）

### 7.1 首段、注册与范围

| 项 | 值 |
|---|---|
| 首段 | `local-models`；core 只加这一处事实：`app_dirs/registry.rs` 的 `OPTIONAL_SEGMENTS` 由 `["security"]` 变 `["security", "local-models"]`（父规格 N10） |
| 分区标识 | `local-model`（只用于诊断日志与去重，不是 feature 名 / 类型名） |
| 注册时机 | 插件 `on_setup`，且 `available_root()` 为 `Some`；为 `None` 时**不注册** |
| 注册失败 | 只记一行 warn、不阻断启动（与 vault 的注册口径一致：分区是可选能力，注册失败不该让应用起不来） |
| 观测范围 | 只覆盖生效根（`available_root()`）下的 `<root>/local-models/`；其它根上的同名首段**不主张登记值**（`S11` 的旧数据不产生账目）。分类要求「首段命中 **且** `scope` 命中」（`C12b`），故旧根副本最差也只会落到 `optionalNotMounted`，绝不会被记成 `Declared` |
| 根自述 | 仅当生效档为 `custom` 时 `root_path(RootScope::Custom)` 返回 `Some(available_root())`，其余 scope 一律 `None`（core 基根路径只由 `AppDirs` 给出，I93e `INV32`）；自述与 `entries()` 的 `scope` 必须同档，否则 `register()` 返回 `Err` |

### 7.2 条目（`LM1` / `LM2`）

| 条目 | `key` | `segments` | `coverage` | `stats_mode` | `owner` | `inventory` | `counts_self_logs` | `action` | `eligibility` | `reason` | `policy` | `auto_active` | `risk` | `note` |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| `LM1` | `local-models/models` | `["local-models", "models"]` | `RecursiveTree` | `Deferred` | `LocalModelStore` | `true` | `false` | `none` | `notEligible` | `userData` | `none` | `false` | `forbidden` | `None` |
| `LM2` | `local-models/local-model-config.json` | `["local-models", "local-model-config.json"]` | `SingleFile` | `Inline` | `LocalModelConf` | `true` | `false` | `none` | `notEligible` | `userData` | `none` | `false` | `forbidden` | `None` |

判据：

- **两条都不可回收**（`action: none`）：模型是用户数据，删除只能经本应用的二次确认（父规格 §8.7）；配置是用户设定，回收即丢参数；
- **`risk: forbidden`**：core 据此派生「不提供手动回收入口」，不需要在命令层再拦一次；
- **`stats_mode`**：`LM1` 子树体积随模型数量线性增长且单文件可达 8 GiB，用 `Deferred`；`LM2` 单文件、上限 64 KiB 级，用 `Inline`；
- **`inventory: true`**：两者都参与余量对账（存储页要回答「本地模型占了多少」）；`counts_self_logs: false`（本特性不写日志到该分区）；
- `key == segments.join("/")` 与「首段命中 `OPTIONAL_SEGMENTS`」由 `SectionRegistry::register` 校验，本文件不另写第二套断言（单测只守自己的静态表，§10.1）。

### 7.3 三套静态条目集（按 `scope`）

`SectionEntry.scope` 是**静态**字段，而档位在运行期才确定，因此 crate 内定义三套等值条目集：

```rust
const PORTABLE_ENTRIES: &[LocalModelEntry] = &[/* LM1, LM2, scope = Portable */];
const LOCAL_ENTRIES:    &[LocalModelEntry] = &[/* LM1, LM2, scope = Local    */];
const CUSTOM_ENTRIES:   &[LocalModelEntry] = &[/* LM1, LM2, scope = Custom   */];
```

| 规则 | 说明 |
|---|---|
| 选择依据 | `entries()` 按 `available_root()` 的档位返回其中一套；未注册分区时根本不会被调用 |
| 除 `scope` 外逐字段相等 | 单测做三套的逐字段比对（`entry` / `key` / `segments` / `coverage` / `stats_mode` / `owner` / `inventory` / `decl`），防止三份漂移 |
| 映射责任在 app 侧 | crate 自有 `LocalModelScope` 三值枚举，适配器映射成 `RootScope`（与 vault 的 `VaultScope` → `RootScope` 同款；crate 不依赖 app crate，父规格 N20） |
| 不新增第四套 | 三档即全部；新增档位必须先改 §1.1 的声明枚举，再改本节 |

### 7.4 观测实现

| 条目 | 观测 |
|---|---|
| `LM1` | 递归统计 `<models>/` 整棵子树；**排除 `assistant.maker`**（0 字节标记不是数据）与**伴生后缀**（`COMPANION_SUFFIXES`：`-journal` / `-wal` / `-shm` / `.tmp` / `.lock`，与 core 的 `classify.rs` 同一份口径）。排除后「已占用 = 列表 `sizeBytes` 之和」在导入中途也成立（`.gguf.tmp` 不是模型、也不在列表里） |
| `LM2` | 单文件 `metadata`；**文件不存在 → 全 0**（未写过配置不是故障，不报 `unreadable`） |
| 目录不存在 | 全 0（`local` 档首次使用前即此态；`custom` 档目录被删时 `state = customRootMissing`，分区照旧给 0 行，不产生额外告警） |
| 错误类别 | `Locked` / `Unavailable` / `Unreadable` 只用于**真读不到**（权限、被占用、IO 失败）；「不存在」一律 0，不用错误码冒充空目录（`SectionStats` 的既有纪律） |

### 7.5 未注册时与旧数据的表现

| 情况 | 盘点表现 |
|---|---|
| 未选择位置（分区未注册） | 无 `local-models` 行；若某根上恰好存在 `local-models/`，首层归 `optionalNotMounted`（可选段未挂载），**不**产生 `Unregistered` 假告警 |
| 切换位置后旧根仍有 `local-models/`，且生效根上也有 | 生效根副本经 `scope` 命中 → `Declared`（`LM1` / `LM2`）；旧根副本被 `used` / `seen_first` 的跨树全局去重跳过——不产出节点、不产生账目（I93e §7.1） |
| 切换位置后旧根仍有 `local-models/`，但生效根上还没有（如选 `local` 后尚未导入） | 旧根副本经 `scope` **未**命中 → `optionalNotMounted`；`LM1` 的 `stats` 只读生效根 → 登记值 0，不置 `overRegistered`、不计入 `unregisteredBytes` |
| 关闭 `local_model` 特性 | 分区不注册，行为与「未选择位置」逐字相同；已导入模型仍在盘上（父规格 §13.3 的手工场景） |

后两行的成立前提是 `C12b`：`classify` / `subtract_declared` 必须同时比对 `scope`。只比对首段时，第三种情况会把旧根副本记成 `Declared`（登记值 0 + 全量 `residualBytes`），正是 `S4` 要消除的那类噪音。

### 7.6 外部目录不产生条目

`scan_dir` 打开的外部目录**永不**进分区：不声明条目、不进 `OPTIONAL_SEGMENTS`、不计入任何 `totals`（`S9`、I93c J4 / J5）。盘点只走受管基根，外部路径不在任何基根内，因此这条不是「运行时判断」而是结构结果。

---

## 8 不变量（`INV`）

本文只定义存储域中归属本文件的 8 条（编号沿用父规格 §14 的序列）；其余存储域不变量（声明单源、至多一个有效声明、自选根受管且与不受管根互斥、路径缺失不伪造、声明读取不经过 `ConfGroup` 落点）在 I93e §9。

| 编号 | 不变量 | 检查方式 |
|---|---|---|
| `INV2` | **受管落点唯一**：受管模型只在 `<root>/local-models/models/`、配置只在 `<root>/local-models/`；不存在第二处写入路径，不建索引文件 / 索引表 / `extensions.json` | 代码审查（唯一拼串点 `ManagedModelDir` / `get_conf_dir()`）+ `files.rs` 单测 |
| `INV7` | **导入原子**：只经 `<id>.gguf.tmp` + 同目录 `rename`；中途失败不留半个模型（失败时尽力删除 `.tmp`） | `files.rs` 单测（复制中途失败注入 → `<models>/` 无新 `.gguf`） |
| `INV13` | **位置事实单次解析、多处投影**：`state` / `location` / `root` / `target` / `portableSelectable` / `custom` / `availableBytes` 全部来自同一次 `location_state()` 结论；唯一下发路径是 `custom.path`；后端**不**下发「是否生效」布尔（`root !== target` 的比较在前端） | `storage.rs` 单测（声明 `portable` 而落点为 `local` 的组合不可构造）+ DTO 契约快照 |
| `INV14` | **三档切换**：`set_location` **无任意路径入参**（`custom` 的路径只来自 core 的 `set_storage_custom_root`）；顺序固定「先证明（标记 / 建目录）、后提交（单次声明写）」；不迁移、不删旧数据；本进程不热生效 | `root_policy.rs` 单测（三种失败注入后声明仍是旧值）+ 代码审查（`set_location` 内无路径参数） |
| `INV15` | **单一性**：位置由**单值字段**声明 ⇒ 至多一个有效档位（不存在多标记状态机）；标记**至多一个**（仅 `portable` 档的 `assistant.maker`），且落点被 `LM1` 覆盖；声明与标记都只写一次、都原子替换 | `root_policy.rs` 单测 + 代码审查（仓库内 `MARKER` 常量只有一处、值只有 `assistant.maker`） |
| `INV16` | **外部根零写入**：写函数只接受 `&ManagedModelDir`；`ReadOnlyDir` 不暴露任何写入口（编译期保证，不靠运行时判空） | 代码审查 + `files.rs` 单测（外部全流程只调只读函数） |
| `INV17` | **外部引用不持久化**：外部目录的引用只存在于前端 store 的会话内列表；后端不写 DB、不写 conf、不写 `ExtStore`、不在外部目录自建文件 | 代码审查（`roots.rs` 无写调用）+ 重启后列表为空的集成场景 |
| `INV18` | **外部根不盘点** 且 **标记落点不制造噪音**：外部根不声明条目、不进 `totals`；标记落在 `<models>/` 内（被 `LM1` 覆盖），首层与 `local-models/` 首层都不出现任何标记文件；旧根上的同名首段归 `optionalNotMounted`，**不**产生 `Declared` / `overRegistered`（`C12b`） | 盘点集成测试（三档各跑一次，首层分类无 `Unregistered`）+ 代码审查（`S4`） |

---

## 9 代码改动清单（`C1`–`C13`）

| 编号 | 文件 | 改动 |
|---|---|---|
| `C1` | `src-tauri/crates/assistant-local-model/src/root_policy.rs` | **新增**：`LOCATION_EXT_ID = "local-model"`、`MARKER = "assistant.maker"`、`LocationState`（七值 + `root`）、`location_state()`、`resolve_target()`、`available_root()`（`OnceLock`）、`set_location()`、`portable_root()` / `local_root()` 两个纯路径函数。**不依赖 app crate**（父规格 N20）；`ExtStore` 只经 `for_default_dir()` 构造（`§6.3`） |
| `C2` | `src-tauri/crates/assistant-local-model/src/conf.rs` | 覆写 `ConfGroup::get_conf_dir()` → `available_root()?.join("local-models")`；未选择位置返回 `Err`；`adopt_legacy` 保持默认 `None`（§6） |
| `C3` | `src-tauri/crates/assistant-local-model/src/paths.rs` | **新增**：`ManagedModelDir`（`open()` 校验末两段 + `create_dir_all`）与 `ReadOnlyDir`（不暴露写入口）（§3.5） |
| `C4` | `src-tauri/crates/assistant-local-model/src/files.rs` | **新增**：`scan` / `validate` / `import` / `remove`；排除伴生后缀与标记（§3.1–§3.4） |
| `C5` | `src-tauri/crates/assistant-local-model/src/storage_section.rs` | **新增**：`SEGMENT = "local-models"`、`LocalModelScope`、三套静态条目集、`LM1` / `LM2`、`stats()`（§7） |
| `C6` | `src-tauri/crates/assistant-local-model/src/dto/storage.rs` | **新增**：11 个存储 DTO（§5.2） |
| `C7` | `src-tauri/crates/assistant-local-model/tests/contract_bindings.rs` | 把 `dto/storage.rs` 的类型纳入渲染清单（父规格 N12 的双向差集，漏注册即失败） |
| `C8` | `src-tauri/src/cmd/local_model/storage.rs` | **新增**：位置事实装配（`availableBytes` 现取，I93b）+ `set_location` + `open_dir`（§4） |
| `C9` | `src-tauri/src/cmd/local_model/models.rs` | `list` / `import` / `remove`；**余量预检在命令层**（`available_space` 属 `assistant-resource-probe`，crate 不新增该依赖，父规格 C1） |
| `C10` | `src-tauri/src/cmd/local_model/roots.rs` | `scan_dir` / `describe`；路径校验只经共享层 `external_dir::validate_root`（I97 §4.1），不另写一套 |
| `C11` | `src-tauri/src/cmd/local_model/mod.rs` + `src-tauri/src/feature_plugins/local_model_plugin.rs` | 7 条命令注册进插件 `invoke_handler`；`on_setup` 在 `available_root()` 为 `Some` 时注册分区（`None` 不注册）+ `register_conf_applier::<LocalModelConf>` |
| `C12a` | `src-tauri/src/app_dirs/registry.rs` | `OPTIONAL_SEGMENTS` 增 `local-models`（**首段事实的 core 改动**；`RootScope::Portable` / `Custom` 由 I93a / I93e 提供） |
| `C12b` | `src-tauri/src/cmd/storage/inventory/{classify,subtract}.rs` + `walk.rs`（传 `node.scope`） | **core 语义补强**：首层分类与声明减法由「只比首段」改为「首段 **且** `scope` 同时命中」。没有这一条，`S11` 的旧根副本会在生效根尚无目录时被记成 `Declared`（登记值 0 + 全量余量），即 `S4` 要消除的噪音（§7.5）。与 I93a `J11` / I93e `C5` 的建树改动**同一批落地**（它们已在改 `walk.rs`），不单独立项 |
| `C13` | `src/features/local_model/**` | 三档单选（`portable` 不可选时置灰并显示原因）+ 外部模型目录块 + service / store 接线；页面结构与字段声明见父规格 §8.5 / §8.1，本文不重复 |

**依赖边与边界**：

- `assistant-local-model` 不新增对 `assistant-resource-probe`、app crate、`assistant-storage` 的依赖；
- `C8` 的路径字符串一律 `strip_verbatim_prefix`（父规格 N28）；
- `C13` 的命令名一律字面量（父规格 N25），命令只出现在 `commands.contract.ts` 的 `local-model` 组（父规格 N18）；
- 本清单**不含**前端契约生成物（`local_model.contract.ts` 由 `C7` 的测试产出，跑 `npm run contract:gen`）。

---

## 10 验收

### 10.1 单元（crate 单测 + 命令层单测）

| 对象 | 断言 |
|---|---|
| `root_policy` | 未声明 → `notSelected`（不建目录、不写盘）；声明 `portable` 且标记缺失 → `markerMissing`；标记写入失败 → `markerWriteFailed` 且声明仍是旧值；`custom` 的 `NotDeclared` / `Missing` 两种都拒绝切换；声明改变后 `available_root()` 仍返回旧根（`S10`）；三套条目集除 `scope` 外逐字段相等（§7.3） |
| `paths` | 末两段不是 `local-models/models` 的路径构造 `ManagedModelDir` 失败；`ReadOnlyDir` 无写入口（编译期用例） |
| `files::scan` | 扩展名大小写不敏感；伴生后缀与 `assistant.maker` 被排除；损坏文件照常列出（`valid: false`、事实字段全 `null`）；`id` 升序稳定；非法单段名跳过并 warn |
| `files::validate` | 扩展名 / 非文件 / 非法名 / 非 GGUF 头 四种 `invalidModelFile`（`detail` 分别为 `extension` / `notFile` / `invalidName` / 头解析失败） |
| `files::import` | 目标存在 → `alreadyExists`（不覆盖）；中途失败后 `<models>/` 无新 `.gguf`（`INV7`）；源文件原样不动 |
| `files::remove` | `rootPath != null` → `unmanagedRoot`；文件不存在 → `notFound`；只删 `.gguf`，不动 `models/` 与 conf |
| `storage_section` | `LM1` 的 stats 不计 `assistant.maker`；`LM2` 缺失给全 0 而非 `unreadable`；`key == segments.join("/")` |
| `classify` / `subtract_declared`（`C12b`） | 同名首段但 `scope` 不符 → `optionalNotMounted`（非 `Declared`）；`scope` 相符才带 `key`；减法对 `scope` 不符的节点返回 0 |
| `dto` | 出参 `Option` 键恒在（`null` 而非缺键）；入参 `deny_unknown_fields` 拒绝多余键；`sizeBytes` 渲染为 `number` |

### 10.2 集成场景（app 侧测试 + 手工）

| 场景 | 期望 |
|---|---|
| 全新安装（未选择位置） | `list` 返回 `models: []` 且 `storage.state = notSelected`；存储页无 `local-models` 行；盘上无任何新目录 |
| 选 `portable` → 重启 | 标记落在 `<exe 目录>/data/local-models/models/assistant.maker`；存储页出现 `LM1` / `LM2` 两行；`data` 首层与 `local-models/` 首层都**没有**标记文件（无 `Unregistered` 假告警） |
| 选 `local` → 切到 `portable` | 切换返回的 `root`（旧）与 `target`（新）不同；旧根数据原样留存；重启后 `root == target` |
| 选 `custom` 后把目录删掉 | `storage.state = customRootMissing`；`set_location(custom)` 拒绝且声明不变；`list` 仍可读（`models: []`） |
| 选 `local`（尚未导入）且旧 `portable` 根仍有 `local-models/` | 盘点中旧根 `local-models` 归 `optionalNotMounted`（**非** `Declared`）；`overRegistered` 不置位、`unregisteredBytes` 不含它 |
| 导入 → 列表 → 删除 | 闭环；列表 `sizeBytes` 之和 = `LM1` 的 `bytes`（标记不计）；删除后行消失、目录仍在 |
| 外部根扫描 → 重启 | 扫描只读；`remove` 返回 `unmanagedRoot`；重启后外部列表为空（`INV17`）；盘点无该目录的任何行（`INV18`） |
| 关闭 `local_model` 构建 | 存储页无本地模型行；已导入模型仍在盘上；`optionalNotMounted` 而非 `Unregistered` |
| macOS 签名包 | `portableSelectable = false`、`portable` 置灰；选 `local` / `custom` 正常 |

---

## 11 不做（`X`）

| 编号 | 不做 | 理由 |
|---|---|---|
| `X1` | 默认位置 / 任何形式的回退（含「没选就落 `local`」） | 违反 `S2`；隐性默认会让用户以为数据在某处而实际在另一处（父规格 D16） |
| `X2` | 用多个标记文件的组合表达档位 | 需要 4 种状态机且允许「两个都写」；单值声明把互斥交给类型（`S2`） |
| `X3` | 可写性探针（临时写一个测试文件再删） | `portable` 档的真实标记写入已是证据（`S3`）；`custom` 档的建目录已是证据（`S6`）；额外探针只是多一次写 |
| `X4` | 切换位置时迁移 / 搬移模型与配置 | 大文件跨盘搬移是独立功能；静默搬移还会让「用户选 A 结果数据在 B」（`S11`） |
| `X5` | 切换后删除旧根数据 | 用户没要求删就不删；旧根可能还有其它应用的数据 |
| `X6` | 模型索引文件 / 索引表 / `extensions.json` | 索引 = 第二真源（父规格 D6）；目录即真源（`S7`） |
| `X7` | 记住上次打开的外部目录（持久化外部引用） | 外部目录归用户，持久化会让「我们不清除你的数据」的承诺变成「我们记着你的目录」（`INV17`） |
| `X8` | 外部根进盘点 / 条目声明 / `totals` | 存储页只回答「我们管了多少」（`S9`） |
| `X9` | 模型下载 / sha256 校验 / 签名验证 | 下载推翻隐私前提；全量哈希让 8 GiB 导入耗时不可接受（父规格 X1 / X15） |
| `X10` | `portable` 不可用时静默改用 `local` | 与 `X1` 同源：不可用即报 `locationUnavailable`，由用户重选 |
| `X11` | 覆盖导入（同名替换） | 覆盖不可撤销且无法区分「用户想换新版本」与「手滑」；先删再导（§3.3） |
| `X12` | 递归扫描模型子目录 / 支持非 `.gguf` 格式 | 嵌套会让「目录即真源」变成遍历整棵树；非 GGUF 无法解析头事实（§3.1） |

---

## 12 待决（`OQ`）

| 编号 | 待决 | 影响 | 当前倾向 |
|---|---|---|---|
| `OQ1` | 标记被用户手动删掉后，是否需要在设置页给「一键重建标记」的引导（而非只报 `markerMissing`） | 影响设置页文案与是否新增一条恢复命令 | v1 只报状态 + 文案说明「重新选择便携位置即可恢复」，不新增命令（`set_location(portable)` 本身就是重建入口） |
| `OQ2` | 位置声明被外部进程改动（手工编辑 `ext-local-model.json`）是否需要热生效 | 影响 `OnceLock` 是否改为可刷新 | v1 不热生效（`S10`）；若出现真实诉求再评估「显式刷新命令」而非文件监听 |
| `OQ3` | macOS 签名包是否需要在设置页**隐藏** `portable` 档（而非置灰） | 影响 UI 分支数量 | v1 置灰 + 原因（保留可见性，让用户知道「换非签名包可用」） |

---

## 13 风险与实施批次

### 13.1 风险（`K`）

| 编号 | 风险 | 缓解 |
|---|---|---|
| `K1` | 用户把 `<exe>` 搬到别的文件夹 → 派生 `data` 变成新目录 → `markerMissing`，看起来「模型消失了」 | 设置页文案明确「便携位置跟随应用目录」；旧目录数据仍在盘上（`S11`），换回原路径即恢复 |
| `K2` | `local` 档目录被系统清理工具删除 → 首次写入 `ioError` | `list` 照常返回 0 行 + `state = ok`（目录缺失不算位置不可用）；保存参数时如实报错 |
| `K3` | 导入大模型被中断 → `.tmp` 残留占空间 | 导入前清理同名 `.tmp`；失败时尽力删除；`LM1` 统计把 `.tmp` 计入（可见、可定位） |
| `K4` | `custom` 根在移动硬盘上，盘未挂载 → `customRootMissing` | 只报状态、不建目录、不回退（`INV14` 的反面即「静默建目录」）；重新挂载后无需重选 |

### 13.2 实施批次（`R`）

| 批次 | 范围 | 完成判据 |
|---|---|---|
| `R1` | `C1`–`C7`（crate：位置策略、路径类型、文件层动作、分区自述、存储 DTO） | `cargo test -p assistant-local-model` 通过；§10.1 的 `root_policy` / `paths` / `files` / `storage_section` / `dto` 全绿 |
| `R2` | `C8`–`C12b`（命令层、插件装配、`OPTIONAL_SEGMENTS` 一行、分类 / 减法补 `scope`） | 7 条命令进 `command_contract` 的 `local-model` 组；`assembly_contract` 的 `FEATURE_CFG_LIMIT` 仍为 3；未选择位置时盘点无新行；§10.2「选 `local` 尚未导入」场景归 `optionalNotMounted` |
| `R3` | `C13` + §10.2 手工场景 | 设置页三档单选可用、外部块可开关；§10.2 全部场景手工通过 |

批次依赖：`R1 → R2 → R3`。`R1` 的 `root_policy` 是 `R2` 的装配前提（`on_setup` 要读 `available_root()`）；`R3` 依赖 `R2` 的命令全部可用。

---

## 参考文档

| 主题 | 文档 |
|---|---|
| 父规格（引擎、错误码、装配与门禁） | [I93-local-model-embedded-spec](./I93-local-model-embedded-spec.md) |
| 第四基根 `Portable` 的位置事实 | [I93a-app-dir-managed-base-pre-spec](./I93a-app-dir-managed-base-pre-spec.md) |
| 磁盘可用空间事实 | [I93b-disk-free-space-pre-spec](./I93b-disk-free-space-pre-spec.md) |
| 不受管根与只读引用 | [I93c-unmanaged-root-pre-spec](./I93c-unmanaged-root-pre-spec.md) |
| 第五基根 `Custom` 与 `app-root` 声明 | [I93e-custom-root-spec](./I93e-custom-root-spec.md) |
| 外部目录通用分类与共享层 | [I97-external-dir-spec](./I97-external-dir-spec.md) |
| 扩展配置存储（`ExtStore`） | [I27-ext-data-store-spec](./I27-ext-data-store-spec.md) |
| 分区条目编号（`LM1` / `LM2`） | [quicktask-storage-entry-code-spec](./quicktask-storage-entry-code-spec.md) |

---

## 引用同步状态

本文重写后，下列文档中停留在旧设计（双标记、`portable_state()` 三值、`E1` / `E2` 条目号、五字段位置事实）的表述**已全部对齐**（2026-12-03）。下表保留为审计记录；仅 `C12b` 与「根自述」两条仍待代码落地，其余为纯文档改动、已完成：

| 文档 | 位置 | 处理结果 |
|---|---|---|
| I93 | §5.4、§7、§12 `R1` / `R2`、§14 的 `INV2·INV7·INV13–INV18` 行 | 已完成：去掉「两档固定路径空标记」「`portable_state()` 三值」「`E1` / `E2`」，改引本文 §1 / §7 的 `location_state()`、`LM1` / `LM2` |
| I93 | §4.7 `locationUnavailable` 的 `detail` 码值表 | 已完成：补 `markerMissing` / `customRootNotDeclared`，写侧与读侧分开（见本文 §1.2） |
| I93 | §5.3 存储 DTO 清单 | 已完成：`LocalModelPortableStateDto` / `LocalModelRootDto` → `LocalModelLocationStateDto` / `LocalModelCustomRootDto` |
| I93 | §2 / §5.1 / §8.5 前端字段（`portableState`、`custom.missing`、`setLocation(target, path)`、`describeModel(modelId)`） | 已完成：改为 `storage.state` + `storage.portableSelectable` + `custom.state`；`custom` 档改为先 `set_storage_custom_root(path)` 再 `setLocation({ location: "custom" })`；`setLocation` 签名改 `LocalModelLocationInputDto`、`describeModel` 改 `LocalModelRefDto`；文案键扩到六条非 `ok` 值 |
| I93a | `J4` / `J5` / `J8` / §3.2 的「标记由消费方写」「两套条目集」 | 已完成：标记路径改为 `<exe 目录>/data/local-models/models/assistant.maker`，并注明只有 `portable` 档写、`local` / `custom` 不写；`J8` 由两套（`Portable` / `Local`）改为三套（+`Custom`），指向本文 §7.3 |
| I93a | `J11` / §3.3（`walk` 建树） | 待代码：同批落地本文 `C12b`（分类与减法要求「首段 **且** `scope`」命中） |
| I93e | §1 / §7 / `C16` 的消费方集成引用 | 已完成：`portable.marker` / `local.marker` 的类比改为 `portable` 单标记 + `local` 由基根存在本身承担 |
| I93e | `C5` / §3.3（`Custom` 树建树）与 `INV32`（`root_path` 自述） | 待代码：同批落地本文 `C12b`；本文 §7.1 的「根自述」消费 `INV32`（仅 `custom` 档给 `Some`，档位须与 `entries()` 的 `scope` 一致） |
| I93c | `J7` / `J8` 与「外部引用不持久化」「外部根不盘点」的判据引用 | 已核对一致：指向本文 §2（两类来源）、§3.4（`unmanagedRoot`）、`INV17` / `INV18`；仅 `N1` 的「尚未实施」是状态描述，实施时更新 |
| quicktask-storage-entry-code-spec | `N10` 的 `E1` / `E2` 撞号说明 | 已完成：标记为「已关闭」，指向本文 §7.2 的 `LM1` / `LM2` |