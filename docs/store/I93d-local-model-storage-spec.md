# I93d — 本地模型文件存储

| 项 | 值 |
|---|---|
| 状态 | 设计规格（待实施） |
| 日期 | 2026-12-01 |
| 类型 | 子规格（自 [I93](./I93-local-model-embedded-spec.md) 拆出：位置选择 + 目录布局 + 文件层 + 存储分区 + 存储类命令与 DTO） |
| 依据 | [I93-local-model-embedded-spec](./I93-local-model-embedded-spec.md)（主规格：引擎、命令装配、前端与验收框架）、[I93a-app-dir-managed-base-pre-spec](./I93a-app-dir-managed-base-pre-spec.md)（位置事实）、[I93b-disk-free-space-pre-spec](./I93b-disk-free-space-pre-spec.md)（余量事实）、[I93c-unmanaged-root-pre-spec](./I93c-unmanaged-root-pre-spec.md)（只读引用通道）、[doc-naming-spec](./doc-naming-spec.md)、[CODE-SPLIT-PRINCIPLE](../principle/CODE-SPLIT-PRINCIPLE.md) |
| 关联 | I93 主规格的 N10 / N12 / N20 / N22 / N26 / N27 / N28（分区首段、契约渲染、分区自述、conf 落点、登记表、模块自持 schema、路径规范化）；`src-tauri/src/app_dirs/registry.rs`、`src-tauri/src/cmd/storage/section.rs`、`src-tauri/crates/assistant-storage/src/workspaces.rs` |
| 一句话 | 本特性**只回答一件事**：模型文件放在哪、怎么放进去、怎么被盘点看见。位置**必须由用户显式选择**（两个固定路径上的空标记文件），**无默认回退**；受管模型只在 `<root>/local-models/models/`，外部根只读零写入、不声明条目、不盘点。 |

**文档性质**：设计规格。本文只定契约、判据与不变量，不记进度；实施顺序见 §9，验收见 §10。

**编号约定**：`T1–T5` 术语、`S1–S9` 判定、`INV*` 沿用主规格编号（本文只列与存储相关的子集）、`X*` 沿用主规格编号、`R*` 批次沿用主规格编号。跨文档引用一律带文档前缀（`I93 §5.1`、`I93a J5`、`I93c J10`），裸写 `§` 指本文。

**与主规格的关系**：本文是 [I93](./I93-local-model-embedded-spec.md) 的**下位规格**，只拆出「磁盘上的模型文件」这一域。引擎（`engine.rs`）、提示词、流式生成、错误码总表、前端页面、装配与门禁仍在主规格。主规格引用本文时写「见 I93d §n」，本文引用主规格时写「I93 §n」——**同一事实只在一处定义**，另一方只引用不复述。

---

## 0 术语与范围

| 编号 | 术语 | 含义 | 禁止 |
|---|---|---|---|
| T1 | **受管位置（managed location）** | 用户显式选择的一个基根：`portable`（`<exe 目录>/data`）或 `local`（`dirs::data_local_dir()/<identifier>`）。未选择即**不存在**受管位置 | 不叫「默认根」——没有默认 |
| T2 | **声明（declaration）** | 固定路径上一个**空标记文件**的存在性，唯一语义是「用户选了这一档」；不承载路径、版本、可写性 | 不解析标记内容，不给标记加字段 |
| T3 | **受管模型目录（managed model dir）** | `<root>/local-models/`，含 `models/`（模型文件）与 `local-model-config.json`（conf 落点） | 不把模型放进任何其它目录 |
| T4 | **不受管根（unmanaged root）** | 用户登记的外部绝对路径目录，应用只读、零写入、不声明条目（I93c T2） | 不叫「外部基根」——它不是基根 |
| T5 | **存储分区（storage section）** | 首段为 `local-models` 的可选分区，供存储页观测受管模型体积 | 不让外部根进分区 |

**范围**：位置选择（§1）、目录布局与来源（§2）、文件层动作（§3）、位置事实装配与切换（§4）、存储类命令与 DTO（§5）、conf 落点（§6）、存储分区（§7）。

**不在范围**：GGUF 头解析细节（I93 §4.2）、引擎状态机（I93 §4.4）、提示词与流式（I93 §4.5 / §4.6）、错误码总表（I93 §4.7）、前端页面布局（I93 §8）、特性装配与门禁（I93 §9）。

---

## 1 位置选择策略

**I93a 只给位置，不给准入**（I93a T4 / X7）：它无条件提供 `AppDirs::portable()`（`<exe 目录>/data`，仅 `current_exe()` 失败时为 `None`）。「本机该不该用这个位置」全部在本特性判定，落在 `assistant-local-model/src/root_policy.rs`。**位置必须由用户显式选择，无默认回退**——未选择即无可用受管位置。

**标记只回答「声明了没有」**：两个标记都是**空文件**，内容一个字节也不解析，不承载路径、版本、可写性结论、模型文件名——它们唯一的语义是「这个固定路径上存在一个声明」。两个标记各自落在**固定已知路径**（不随选择变化），因此读取时不需要先知道「模型存在哪」，循环依赖被绕开。`MARKER_LOCAL` 存在的意义不是证明可写（本地基根由应用自建、恒可写），而是把「明确选了本地」与「从未选择」区分开：**没有它，`portable.marker` 缺失就只能表示未选择，绝不表示「默认本地」**（用户规则：没有指定放在哪里就是没有地方放）。

| 判据 | 取值 | 说明 |
|---|---|---|
| `MARKER_PORTABLE` | `<exe 目录>/portable.marker` | 空文件，存在即「用户声明用便携根」；内容不解析 |
| `MARKER_LOCAL` | `<本地基根>/local.marker` | 空文件，存在即「用户声明用本地基根」；内容不解析 |
| `portable_state()` | `available` \| `platformUnsupported` \| `exeDirUnresolved` | 三值封闭，按序判定：exe 目录 → 平台。**不含可写性、不含是否已声明**——它只答「便携根能不能用」，声明与否由标记存在性表达 |
| `marker_state()` | `Option<LocalModelRootDto>` | 只读两个固定路径的标记存在性：`portable.marker` 存在 → `Some(portable)`；否则 `local.marker` 存在 → `Some(local)`；都不存在 → `None`（**未声明 = 无位置**） |
| `available_root()` | `Option<PathBuf>`，进程内 `OnceLock` | 生效根；`None` = **无受管位置**（判定见下表，不默认任何基根） |
| `target_root()` | `Option<LocalModelRootDto>` | 即 `marker_state()`，只表达声明，不判平台、不回退 |

`available_root()` / `target_root()` 的判定（**便携标记优先**，两标记并存时以 `portable` 为准，`set_location` 每次都清掉另一个）：

| 便携标记 | 本地标记 | `available_root()` | `target_root()` |
|---|---|---|---|
| 存在 · `portable_state() == available` | 任意 | `Some(<exe 目录>/data)` | `Some(portable)` |
| 存在 · `platformUnsupported` / `exeDirUnresolved` | 任意 | `None`（明确要便携根但不可用，**不回退本地**） | `Some(portable)` |
| 不存在 | 存在 | `Some(<本地基根>)` | `Some(local)` |
| 不存在 | 不存在 | `None`（**未选择，无位置**） | `None` |

五条硬约束：

1. **平台**：macOS 恒 `platformUnsupported`（签名包内写 exe 目录会破坏签名完整性）；本特性不写、不探。macOS 上用户只能选 `local`（写 `<本地基根>/local.marker`）。
2. **exe 目录与本地基根**：crate 不依赖 app crate（I93 N20），`root_policy` 自行 `std::env::current_exe()` 并拼 `<exe 目录>/data`，与 I93a `AppDirs::portable()` 同源同值（同一进程内 `current_exe()` 不变）；解析失败即 `exeDirUnresolved`。`MARKER_LOCAL` 路径取 `dirs::data_local_dir()/<identifier>`，与 I93a `RootScope::Local` 同源同值（该基根固定已知、恒可写，故本地标记的写入无平台 / 可写性障碍）。
3. **缓存**：`available_root()` 是 `OnceLock`，运行期不可变——这是「切换重启生效」的唯一理由（I93 D16），不做热切换。
4. **一致性**：`get_conf_dir()`（§6）与模型落点共用同一个 `available_root()`；`available_root()` 为 `None` 时 `get_conf_dir()` 返回 `Err`（未选择存储位置），命令层映射为 `locationUnavailable(notSelected)`，**不写任何默认位置**。
5. **不做可写性探针**：不写临时探针文件、不在启动期试写盘。**写标记本身就是可写性的证据**——`portable.marker` 写成功即 `<exe 目录>` 当时可写；写失败即 `locationUnavailable`。可写性在真实写入时由 `ioError` 暴露，不在选择阶段预判（INV15）。

---

## 2 目录布局与两类来源

**目录即登记表**（I93 D6）：

```
<root>/local-models/
├── models/
│   ├── <id>.gguf
│   └── ...
└── local-model-config.json   // conf 组落点（§6）
```

`<root>` 由 §1 的位置选择策略决定，**必须由用户显式选择，无默认回退**：`available_root()` 为 `Some` 时取用户所选基根（`portable` → `<exe 目录>/data`，`local` → `RootScope::Local` 基根 `dirs::data_local_dir()/<identifier>`）；用户**未选择任何位置**时 `available_root()` 为 `None`，模型**无处可放**（受管命令返回 `locationUnavailable`，不默认落到任何基根）。I93a 只提供位置（`AppDirs::portable()`），不参与判定。**便携根与本地基根不同盘**是设计目的：模型是 GiB 级大件，不应默认压在系统盘。目录选择必须在 `on_setup` 与 `get_conf_dir()` 之间一致（§1 约束 4），否则会出现「配置在本地目录、模型在便携根」的分叉。

**两类来源**（受管 / 不受管，见前置 [I93c](./I93c-unmanaged-root-pre-spec.md)）：

| 来源 | 位置 | 应用权限 | 列表来源 | 身份 |
|---|---|---|---|---|
| 受管（`managed`） | `<root>/local-models/models/` | 读写删 | 扫描受管目录 | `id`（`rootPath = null`） |
| 不受管（`external`） | 用户登记的任意绝对路径目录 | **只读**（零写入） | 逐根扫描首层 | `(rootPath, id)` |

不受管根存在的理由：用户的模型可能早已躺在别的盘上（几十 GiB、多模型、混着其它文件），复制一份会**空间翻倍**，而用户并不希望应用管理那个目录。因此外部模型**就地加载、不复制**（I93c J12），删除一律拒绝（`unmanagedRoot`），移除登记只删一行记录、不碰文件（I93c J8）。

外部根**不声明条目、不盘点、不进存储页、不计入 `totals`**（I93c J4 / J5）——存储页只回答「我们管了多少」，不受管目录不是我们的账。

---

## 3 文件层动作规则

实现在 `assistant-local-model/src/files.rs` + `paths.rs`（`ManagedModelDir` / `ReadOnlyDir` 两类路径，I93c §3.1）。

| 动作 | 规则 |
|---|---|
| 扫描 | 只认 `models/` 下 `*.gguf`（大小写不敏感后缀）；`id` = 文件名主干；按 `id` 字典序返回；单目录条目上限 `256` |
| 扫描（外部） | 逐根扫**首层**（不递归、不跟随软链，I93c J10），同一套后缀与 `id` 规则；根不存在 / 不可读 → 该根产出 0 条并标 `missing`，不让整个列表失败 |
| 校验 `id` | 非空、不含 `/` `\`、不含 `..`、不以 `.` 开头；违规文件**跳过并在日志记一行**，不因此让整个列表失败 |
| 导入 | 源路径由前端文件选择器给出；先校验 magic 与大小上限，再用 I93b 的 `available_space()` 预检目标盘（可用字节 < 文件大小 + 余量 → `InsufficientSpace`，余量取 `max(512 MiB, 文件大小的 5%)`）；预检通过才复制到 `models/<id>.gguf.part`，成功后 `rename` 成 `.gguf`；失败删除 `.part`（INV7）。`available_space()` 返回 `None` 时**不拦截**（不可得 ≠ 不足，I93b T3） |
| 导入源在不受管根内 | 允许，但仍是**显式复制**动作（用户自己点导入）；不因「已在外部根里」自动跳过或自动登记 |
| 大小上限 | 单文件 ≤ 8 GiB；超出 `InvalidModelFile` |
| 重复 id | 已存在同 `id` → `AlreadyExists`，**不覆盖**（覆盖会静默毁掉用户已导入的模型）；跨来源同名不算重复（I93c J11 的二元身份） |
| 删除 | 仅在**未被加载**时允许；`Busy` 时拒绝。删除即删文件，不进回收站（模型可由用户重新导入，且体积大不适合留副本）。`rootPath != null` 的条目**一律**返回 `unmanagedRoot` |
| 路径下发 | 受管模型的落点（`<root>`、`models/` 全路径）**不出现在任何 DTO 里**，前端只拿 `id` / `fileName`；不受管根的路径**必须**下发——它本身就是用户输入的身份，且是移除登记与显示的唯一键（I93c J6） |

**零写入的编译期保证**：写操作（导入 / 删除 / 建目录）的签名只接受 `ManagedModelDir`，`ReadOnlyDir` 无法传入（INV16）。外部根上「扫一下、读一下」是仅有的两种动作。

---

## 4 位置事实装配与切换

`assistant-local-model` 不依赖 app crate（I93 N20），所以**位置与余量都在命令层组装**（`cmd/local_model/storage.rs`），crate 只提供策略与 DTO 定义：

| 字段 | 来源 |
|---|---|
| `root` | `root_policy::available_root()` → `Some(<exe 目录>/data)` 记 `portable`、`Some(<本地基根>)` 记 `local`、`None` 记 `null` |
| `target` | `root_policy::target_root()`（`Option`；只读标记，不碰可写性） |
| `portableState` | `root_policy::portable_state()`（与 `available_root()` 同源 `OnceLock`） |
| `availableBytes` | `root` 为 `null` 时 `null`；否则 `assistant_resource_probe::available_space(<生效根的 local-models 目录>)`（I93b J5 上溯，目录不存在也成立） |
| `externalRoots` | `assistant_storage::local_model_roots::list(conn)` 逐行 + 每根首层扫描计数 + `is_dir()` 复检（`missing` 由复检结果定，I93c J9） |
| `models[i].rootPath` | 受管模型为 `null`；外部模型为该根登记行的显示形态路径 |

`local_model_set_location` 的写入顺序：`target = portable` → 先看 `portable_state()`，若为 `platformUnsupported` / `exeDirUnresolved` 直接返回 `locationUnavailable`（`detail` 即该状态值），不尝试写盘；否则**直接写 `portable.marker`**，写失败返回 `locationUnavailable`（`detail = markerWriteFailed`）且不留标记，成功后删除 `local.marker`（删不掉报 `ioError`）。`target = local` → **写 `local.marker`**（本地基根固定已知、恒可写，写失败报 `ioError`），成功后删除 `portable.marker`。两个标记互斥，`set_location` 每次都清掉另一个。两者都不改本进程已缓存的 `available_root()`，因此响应里的 `root` 仍是旧值，`target` 已是新值。

**写标记即唯一一次写盘**：不写探针文件、不做写前预检。`portable.marker` 能写进去，说明 `<exe 目录>` 此刻可写——这就是可写性结论本身；写不进去即失败返回，用户看到的是明确原因而不是「先探后写」的两套时刻。

**不受管根不参与本节的字段**：外部根既不贡献 `availableBytes`（余量只答「我们管的盘还剩多少」），也不贡献 `root` / `target`（它们不是受管基根）。`local_model_root_add` / `forget` 只改登记表，`local_model_list` 下次调用自然反映（无缓存，I93c J9）。

---

## 5 存储类命令与 DTO

十三条命令中，下列 **7 条**属于存储域；其余 6 条（`get_conf` / `status` / `load` / `unload` / `chat` / `cancel`）见 I93 §5.1。

| 命令 | 入参 | 出参 | 前置 / 失败 |
|---|---|---|---|
| `local_model_list` | — | `LocalModelListDto`（模型数组 + 位置/余量 + 外部根） | 无前置；**未选择位置**时 `root` / `target` 为 `null`、受管数组为空（不报错）、外部根照常返回；目录不存在返回空数组、`availableBytes` 可为 `null`、单个外部根失效不影响整体 |
| `local_model_import` | `LocalModelImportInputDto` | `LocalModelInfoDto` | 源文件必须存在且为 GGUF；**未选择位置 → `locationUnavailable(notSelected)`**；空间预检；`alreadyExists` / `invalidModelFile` / `insufficientSpace` / `ioError` |
| `local_model_remove` | `LocalModelRefDto` | `()` | 非加载中；`notFound` / `busy`；**`rootPath != null` → `unmanagedRoot`** |
| `local_model_set_location` | `LocalModelLocationInputDto`（`target: LocalModelRootDto`） | `LocalModelLocationDto` | 无在飞 run；`target = portable` 时直接写 `portable.marker`（不预探可写性）并删 `local.marker`，写失败报 `locationUnavailable`；`target = local` 时写 `local.marker` 并删 `portable.marker`；两个标记互斥；`busy` |
| `local_model_root_add` | `path: String` | `LocalModelExternalRootDto` | 绝对 + 目录 + 可读；`invalidRoot` / `duplicateRoot`；**只登记不写入该目录**（I93c J2） |
| `local_model_root_forget` | `path: String` | `()` | `notFound`；**只删登记行，不删文件**（I93c J8） |
| `local_model_open_dir` | `LocalModelOpenDirInputDto`（`rootPath: String \| null`） | `bool` | `null` → 受管目录；非 `null` → 该外部根。目标必须是**目录**才打开（`Ok(false)` = 正常不可开）；`ioError` |

错误码取值与 `detail` 口径见 I93 §4.7；其中 `locationUnavailable` 的四种成因（`notSelected` / `platformUnsupported` / `exeDirUnresolved` / `markerWriteFailed`）、`insufficientSpace`、`unmanagedRoot`、`invalidRoot`、`duplicateRoot` 由本域产生。

存储域 DTO（wire 字段全在 `assistant-local-model/src/dto/`）：

| DTO | 字段（camelCase wire） |
|---|---|
| `LocalModelInfoDto` | `id: String`、`displayName: String`、`fileName: String`、`sizeBytes: u64`、`quantization: String \| null`、`contextTrain: u32 \| null`、`rootPath: String \| null`（`null` = 受管，非 `null` = 该外部根的显示形态路径）、`loaded: bool` |
| `LocalModelRefDto` | `id: String`、`rootPath: String \| null`（`deny_unknown_fields`；二元身份，I93c J11） |
| `LocalModelRootDto` | `portable` \| `local`（**只有两档**，I93 D16 / X16） |
| `LocalModelPortableStateDto` | `available` \| `platformUnsupported` \| `exeDirUnresolved`（三值封闭；§1 `root_policy::portable_state()` 的投影，只答「便携根在这台机器上能否使用」，**不含**可写性、**不含**是否已声明） |
| `LocalModelStorageDto` | `root: LocalModelRootDto \| null`（**生效中**的基根；`null` = 未选择 / 不可用）、`target: LocalModelRootDto \| null`（标记表达的**意图**；`null` = 未选择）、`portableState: LocalModelPortableStateDto`、`availableBytes: u64 \| null`（I93b 现取） |
| `LocalModelExternalRootDto` | `path: String`（显示形态，`strip_verbatim_prefix`）、`modelCount: u32`、`missing: bool`（I93c J9） |
| `LocalModelListDto` | `storage: LocalModelStorageDto`、`externalRoots: LocalModelExternalRootDto[]`、`models: LocalModelInfoDto[]` |
| `LocalModelLocationInputDto` | `target: LocalModelRootDto`（`deny_unknown_fields`） |
| `LocalModelLocationDto` | 与 `LocalModelStorageDto` 同形（切换后立即回读一次位置事实） |
| `LocalModelOpenDirInputDto` | `rootPath: String \| null`（`deny_unknown_fields`；`null` = 受管目录） |
| `LocalModelImportInputDto` | `sourcePath: String` |

`sizeBytes` 是 `u64`：契约渲染必须用 `Config::from_env().with_large_int("number")`（I93 N12），与 protocol 口径一致。

`root` 与 `target` **必须分开**：`root` 是本进程**已生效**的基根（§1 的缓存结论），`target` 是标记表达的选择。刚点完「切换到便携根」但未重启时，`target = portable`、`root` 仍是旧值（`local` 或 `null`）——前端据此显示「重启后生效」，**不**由后端额外下发 `restartRequired`（那是可由两者派生的冗余事实，INV13）。两者均可为 `null`：都 `null` 即**用户尚未选择任何受管位置**。

---

## 6 配置组落点

`LocalModelConf` 的字段与写入链见 I93 §6；本节只固定**落点**，因为它是存储域的一部分。

| 项 | 规则 |
|---|---|
| `get_conf_dir()` | 覆盖为 `<root>/local-models/`（与分区同目录，I93 N22 的 vault 同款；否则配置文件落在配置基根、与条目分区首段不一致，注册会被拒）。`<root>` 取 §1 `root_policy::available_root()` 的**同一结论**，保证配置落点与模型落点同根；**`available_root()` 为 `None`（未选择位置）时返回 `Err`**，命令层映射为 `locationUnavailable(notSelected)`，不写任何默认位置 |
| 未选择位置时的读语义 | `get_conf_dir()` 返回 `Err` 只影响落盘，不影响读：`local_model_get_conf` 在 `available_root()` 为 `None` 时返回**内存默认值**（各字段的 `default`），不报错，设置页仍可渲染参数表单 |
| 未选择位置时的写语义 | `save` 在 `available_root()` 为 `None` 时返回 `locationUnavailable(notSelected)`（无处可写），**不落到任何默认目录**。选择位置后重启，配置读写恢复正常 |
| 外部根登记不进配置组 | 配置组文件本身落在 `<root>/local-models/` 内，随基根切换而移动；登记必须在切换基根后存活。因此登记表落 `assistant.db`（`Data` 基根，不随切换移动），见 I93 §9.2 的 `local_model_roots.rs`（I93c J7） |

**同源约束是硬约束**：`get_conf_dir()` 与模型落点若各算各的，会出现「配置在本地目录、模型在便携根」的分叉，`local-models` 分区注册会因首段不匹配被拒（I93 N20 的 `SEGMENT` 校验）。因此两处**只能**调用同一个 `available_root()`。

---

## 7 存储分区

新增可选分区首段 `local-models`（`OPTIONAL_SEGMENTS` 从 `["security"]` 变为 `["security", "local-models"]`，I93 N10）。条目细节全部在 `assistant-local-model/src/storage_section.rs` 自述，core 不识别任何条目 `key`（I93 N20）。

`scope` 不由本特性在运行期决定：`SectionEntry.scope` 是 `&'static`，因此分区声明**两套静态条目集**（`RootScope::Portable` 套与 `RootScope::Local` 套，除 `scope` 外逐字段相同），注册时按 §1 的 `available_root()` 三选一：`portable` → 注册 `Portable` 套；`local` → 注册 `Local` 套；**`None`（未选择位置）→ 两套都不注册**，存储页不出现 `local-models` 条目（与「没有位置就没有地方放」一致）。

| 条目 | `key` | `coverage` | `stats_mode` | `owner` | `inventory` |
|---|---|---|---|---|---|
| `E1` | `local-models/models` | `RecursiveTree` | `Deferred` | `LocalModelFiles` | `true` |
| `E2` | `local-models/local-model-config.json` | `SingleFile` | `Inline` | `LocalModelConf` | `true` |

`decl` 取值：

| 条目 | `action` | `eligibility` | `reason` | `policy` | `auto_active` | `counts_self_logs` | `risk` |
|---|---|---|---|---|---|---|---|
| `E1` | `None` | `NotEligible` | `UserData` | `None` | `false` | `false` | `Medium` |
| `E2` | `None` | `NotEligible` | `BusinessData` | `None` | `false` | `false` | `Forbidden` |

理由：

- `E1` 用 `Deferred`：模型目录**没有结构性上界**（用户可无限导入），符合「有上界且无第三方写入才 `Inline`」的判据；
- `E1` 的 `action: None`：模型是用户花时间搬来的大文件，任何自动回收都是静默数据删除；体积只作为观测事实呈现；
- `E2` 与 vault 的配置文件条目同档（`Forbidden`），删了会让偏好静默回到默认。

适配器在插件的 `on_setup` 里注册（与 vault 同一时机，I93 N20）；关闭态下 `SectionRegistry` 槽仍在、只是没人注册（I93 N6 的通用接收槽在 `plugins.rs` 建好）。

**外部根不产生条目**：`OPTIONAL_SEGMENTS` 只加 `local-models` 一项，外部根路径**不进** registry、不进 `SectionRegistry`、不进 `MANAGED_ROOTS`、不进 `walk.rs`（I93c J4 / J5 / INV2）。因此 `OPTIONAL_SEGMENTS` 与 `git diff` 的范围都不因外部根而扩大——外部根的全部数据面只有 DB 里的 `local_model_roots` 一张表。

---

## 8 不变量

本文只列与存储域相关的子集；编号沿用 I93 §14，**不重新编号**（跨文档引用保持稳定）。其余不变量（INV1 / INV3 / INV4 / INV5 / INV6 / INV8 / INV9 / INV10 / INV11 / INV12）见 I93 §14。

| 编号 | 不变量 | 检查方式 |
|---|---|---|
| INV2 | **受管**模型文件只存在于 `<root>/local-models/models/`；`assistant.db` 与 `extensions.json` 不出现模型内容或受管绝对路径（`local_model_roots` 表里的外部根路径是**用户输入**，不是模型落点） | 单测 + 代码审查（`dto/` 无 `PathBuf`；`assistant-local-model` 不依赖 `assistant-storage`） |
| INV7 | 导入原子：先 `.part` 再 `rename`；失败不留半文件 | `files.rs` 单测 |
| INV13 | 位置事实只下发 `root` / `target` / `portableState` / `availableBytes` 四项，**不**下发 `restartRequired`、**不**下发受管落点路径字符串；`root` / `target` 可为 `null`（都 `null` = 未选择位置）；「重启后生效」由前端 `root !== target` 派生。**例外**：`externalRoots[].path` 与 `models[].rootPath` 是用户登记的外部路径，属于身份而非落点，必须下发 | DTO 契约快照 + 代码审查（`LocalModelStorageDto` 无路径字段；路径字段只出现在外部根相关 DTO） |
| INV14 | 位置切换只有两档（`portable` / `local`），入参枚举封闭且 `deny_unknown_fields`；不存在「任意路径」入参 | `LocalModelLocationInputDto` 单测 + `command_contract` |
| INV15 | 切 `portable` 只有一次写盘：直接写 `portable.marker`，写失败即返回 `locationUnavailable` 且不留标记；**不写探针文件、不做写前预检**（§1 / §4）。切 `local` 写 `local.marker`（本地基根固定已知、恒可写，不涉及可写性预判） | `storage.rs` 单测（只读 exe 目录负例：返回 `locationUnavailable` 且 `portable.marker` 不存在；可写目录正例：标记存在） |
| INV16 | 不受管根内**零写入**：写操作签名只接受 `ManagedModelDir`，`ReadOnlyDir` 无法传入（编译期禁止，I93c J3） | `files.rs` 编译失败用例 + 只读目录全流程单测 |
| INV17 | 移除外部根登记只删行不删文件；外部模型一律不可删除（`unmanagedRoot`） | `roots.rs` 单测（`forget` 后 `path.exists()` 为真）+ `remove` 负例 |
| INV18 | 外部根不声明条目、不盘点、不进存储页与 `totals`：`OPTIONAL_SEGMENTS` 与 `SectionRegistry` 只认 `local-models`；`LocalModelListDto` 的 `externalRoots` 不含模型条目 | `git diff` 只含 I93 §9.2 列出的文件 + `storage_inventory` 前后比对（I93c INV2 / INV3） |

---

## 9 实施批次

| 批次 | 范围 | 完成判据 |
|---|---|---|
| `R1`（存储部分） | `root_policy.rs`（位置选择） | `available_root()` / `target_root()` 在「仅便携标记 / 仅本地标记 / 两者皆无 / 便携标记但不可用」四种组合下返回预期 `Some` / `None`；`portable_state()` 三值判定正确；不写任何文件（只读） |
| `R2` | `files.rs`（扫描 / 导入 / 删除 / 校验；`ManagedModelDir` / `ReadOnlyDir` 两类路径）+ `storage_section.rs` | 导入-列表-删除闭环的单测通过；`E1`/`E2` 自述与适配器映射一致；外部只读目录全流程无写调用（I93c INV1） |
| `R4`（存储部分） | 命令层 `cmd/local_model/storage.rs` / `roots.rs` + `assistant-storage/src/local_model_roots.rs` | 七条存储命令的失败分支全部有单测；`assembly_contract` / `command_contract` 全绿 |

批次编号沿用 I93 §12（`R1` / `R2` / `R4` 是同一批次在存储域的部分），不新增批次号。

---

## 10 验收

### 10.1 单元

| 对象 | 断言 |
|---|---|
| `root_policy.rs` | 标记存在性 → `marker_state()`；`portable_state()` 三值；`available_root()` 四组合表（§1）；两标记并存时 `portable` 优先 |
| `files.rs` | 非法 `id` 被跳过；重复导入 → `AlreadyExists`；`.part` 在失败后不存在（INV7）；超 8 GiB 拒绝；`ReadOnlyDir` 路径上 `import` / `remove` 无法编译（类型级，INV16） |
| `cmd/local_model/roots.rs` | `root_add` 对相对路径 / 文件 / 不可读目录 → `invalidRoot`；重复登记 → `duplicateRoot`；`root_forget` 后 `path.exists()` 仍为真（INV17）；登记后目录被换成文件 → 列表该根 `missing = true` 且不报错 |
| 跨来源身份 | 受管 `foo` 与外部根 `foo` 并存时，`remove({ id: "foo", rootPath: null })` 只删受管那个；`remove({ id: "foo", rootPath: "<外部根>" })` → `unmanagedRoot` 且文件仍在 |
| `storage.rs`（命令层） | `set_location(portable)` 在写标记失败时返回 `locationUnavailable` 且 `portable.marker` 不存在（INV15）；`set_location(local)` 写 `local.marker` 并删 `portable.marker`；`set_location` 后 `root` 不变、`target` 变（INV13）；**未选择位置时** `list` 的 `root` / `target` 为 `null`、`import` 返回 `locationUnavailable(notSelected)`；`open_dir` 对不存在目录返回 `Ok(false)` 而非 `Err` |
| `LocalModelStorageDto` | 四字段齐全、无路径字符串（INV13）；`root` / `target` 可为 `null`、`availableBytes` 为 `null` 时键仍在 |
| `LocalModelListDto` | `externalRoots` 与 `models` 分离：外部模型只在 `models` 里出现，`externalRoots` 不出现模型条目（INV18） |
| `storage_section.rs` | `E1` / `E2` 的 `decl` 与 §7 表一致；`scope` 两套静态集除 `scope` 外逐字段相同 |

### 10.2 手工

| 场景 | 预期 |
|---|---|
| 两个标记都不存在（未选择位置） | 无受管位置：`root` / `target` 均为 `null`；导入报 `locationUnavailable(notSelected)`；存储页不出现 `local-models` 条目；**不默认落任何基根** |
| 选「本地基根」（写 `local.marker`） | 模型落 `<本地基根>/local-models/`；存储页条目 `layer = local`，盘点能看见这块体积 |
| 选「便携根」（写 `portable.marker`，非 macOS、可写） | 模型落 `<exe 目录>/data/local-models/`；存储页条目 `layer = portable`；配置组文件与模型同根 |
| 有 `portable.marker` 但 exe 目录不可写（如安装目录在系统程序目录，标记由管理员会话留下） | 仍采纳便携根（不预判可写性）；首次落盘时以 `ioError` 暴露，不静默回退、不半途迁移 |
| 设置页切到「便携根」→ 重启 | 切换后立即显示「重启后生效」（`root` 为旧值（`local` 或 `null`）、`target = portable`）；重启后 `root = portable`，徽标消失 |
| 设置页切到「便携根」但标记写不进去 | 报 `locationUnavailable`（`detail = markerWriteFailed`），单选回弹到原档，`portable.marker` 不存在（INV15） |
| 设置页从「便携根」切到「本地基根」→ 重启 | 切换后 `target = local`、`root` 仍为旧值；重启后 `root = local`，模型回到 `<本地基根>/local-models/`；便携根里旧模型仍在盘上，存储页以未认领余量显示（I93a J10） |
| 首次导入前点「打开目录」 | 返回 `Ok(false)`，界面提示「目录尚未创建」，不报错 |
| 导入前查看余量 | 显示当前生效根的可用字节；`available_space()` 返回 `None` 时显示「未知」而非 `0` |
| 添加一个装着 3 个 GGUF + 其它文件的目录 | 列表多出 3 条外部模型（来源徽标「外部」）；目录里**其它文件与任何文件都不被改动**（前后 `dir` 列表与修改时间一致） |
| 加载外部模型并生成 | 就地读取成功，输出正常；加载期间该根「移除登记」禁用 |
| 对外部模型点删除 | 按钮不存在；若经命令直调 → `unmanagedRoot`，文件仍在 |

---

## 11 交叉引用

| 主题 | 文档 |
|---|---|
| 主规格（引擎、命令装配、前端、门禁） | [I93-local-model-embedded-spec](./I93-local-model-embedded-spec.md) |
| 第四基根（便携根）只提供位置事实 | [I93a-app-dir-managed-base-pre-spec](./I93a-app-dir-managed-base-pre-spec.md) |
| 磁盘可用空间事实 | [I93b-disk-free-space-pre-spec](./I93b-disk-free-space-pre-spec.md) |
| 不受管根与只读引用 | [I93c-unmanaged-root-pre-spec](./I93c-unmanaged-root-pre-spec.md) |
| 配置组落点与子目录范式 | [I91-config-subdir-spec](./I91-config-subdir-spec.md) |
| 文档命名与编号 | [doc-naming-spec](./doc-naming-spec.md) |
| 拆分判据 | [CODE-SPLIT-PRINCIPLE](../principle/CODE-SPLIT-PRINCIPLE.md) |
</content>