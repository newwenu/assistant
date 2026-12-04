# I93c — 本地模型外部目录（只读引用）

| 项 | 值 |
|---|---|
| 状态 | 设计规格（待实施；**不持久化**：外部目录只存于当前会话） |
| 日期 | 2026-12-03 |
| 类型 | 本地模型外部目录的特化：`UnmanagedRef` 策略档下「只读 `*.gguf` 就地使用」的引用契约。通用分类、策略档与共享层见 [I97-external-dir-spec](./I97-external-dir-spec.md) |
| 依据 | [I97-external-dir-spec](./I97-external-dir-spec.md)（外部目录分类、`RootProfile`、共享层 `external_dir`）、[I93-local-model-embedded-spec](./I93-local-model-embedded-spec.md)（消费方：模型来源的两种形态）、[I93a-app-dir-managed-base-pre-spec](./I93a-app-dir-managed-base-pre-spec.md)（受管基根的定义，本文是它的**补集**）、[I93b-disk-free-space-pre-spec](./I93b-disk-free-space-pre-spec.md)（余量事实只作用于受管根）、[doc-naming-spec](./doc-naming-spec.md)、[CODE-SPLIT-PRINCIPLE](../principle/CODE-SPLIT-PRINCIPLE.md) |
| 关联 | I38h-workspace-spec（已归档，同原语另一实例）、[I93d-local-model-storage-spec](./I93d-local-model-storage-spec.md)（存储域装配）、[I93e-custom-root-spec](./I93e-custom-root-spec.md)（同原语受管实例）、`src-tauri/crates/assistant-storage/src/workspaces.rs`（同机制参照） |
| 一句话 | 本地模型把「用户已有的模型目录」当作**只读引用**：用户在**本次会话**显式打开一个绝对路径目录，应用只在其中**读取** `*.gguf` 并就地使用，**永不写入、永不删除、永不声明为存储条目、永不参与盘点、永不持久化**；关闭目录只丢弃会话内引用，盘上的文件原样保留。 |

**文档性质**：设计规格。本文只定本域契约、判据与不变量，不记进度。实施顺序见 §8，验收见 §9。

**编号约定**：`T1–T5` 术语、`J1–J13` 判定（编号沿用，便于跨文档引用稳定）、`N1–N3` 现状基线、`C1–C6` 代码改动清单、`V1–V6` 验收判据、`INV1–INV4` 不变量、`X1–X9` 不做、`OQ1–OQ2` 待决、`K1–K4` 风险、`R1–R2` 批次。跨文档引用一律带文档前缀（`I97 J2`、`I93d §7`），裸写 `§` 指本文。

本文中的「必须 / 禁止」为可验收约束；「应当」为默认做法。

---

## 0 术语

| 术语 | 定义 |
|---|---|
| **不受管根** | 用户在**本次会话显式打开**的绝对路径目录；在 I97 分类里是「基根外 + 非受管」，策略档 `UnmanagedRef`（I97 §1.2 / §2.1） |
| **引用** | 「某个模型文件位于某目录」这一事实；**不是**所有权，不产生清理 / 迁移 / 盘点义务 |
| **打开的目录** | 本次会话内前端持有的外部目录引用（canonical 原文）。**禁止**称为「登记」——它不是持久状态，进程退出即消失 |
| **会话内引用** | 前端 `localModelStore` 中的 `openedRoots` 列表；生命周期 = 进程生命周期 |
| **受管路径 / 不受管路径** | 落在受管根内 / 外的路径。判据是「是否为受管根的子树」，不是「是否存在」 |

共享层、原因码、生命周期档的定义见 I97 §0 / §4 / §5，本文不复述。

---

## 1 现状与问题

### 1.1 现状

- 模型只能放在受管根（`local-models` 分区）里；用户想用散落在别处的模型文件（例如从别处下载、别的工具生成、外接盘上的目录），只能先复制进来。
- 现有存储模型（`I93a`）把「受管根」定义成**应用拥有**的目录：声明条目、参与盘点、可清理、可迁移。这是**正确且必需**的，但它把「用户已有目录里的模型」挡在门外。
- 现有「工作区」（`cmd/workspace.rs` + `workspaces` 表）已经解决了同一形态的问题：用户显式选择目录、路径即身份、移除只删行。但工作区**持久化**且面向任意文件，与模型的读取 / 身份规则不同。

### 1.2 问题

要支持「用别处的模型」，必须回答三个问题：

1. **权属**：这些目录归谁管？→ 归用户，应用不拥有。
2. **边界**：应用对它们能做什么？→ 只能读。
3. **生命周期**：应用要不要记住它们？→ **不要**（见 §2 J7）。

回答 1、2 构成「不受管根」；回答 3 决定本文**没有**登记表。

### 1.3 与其它外部目录的关系

工作区与自选根是同一路径原语的另两个实例，差别只在策略档（工作区 `Workspace`、自选根 `ManagedBase(Custom)`）。三种形态的逐维对照、为什么工作区不能成为 `RootScope` 值、路径包含交叉风险，**全部**在 I97 §1.2 / §1.3 / `OQ5`，本文不复述。

本文只覆盖「`UnmanagedRef` + 本地模型消费」这一格：`*.gguf` 首层扫描、`(rootPath, id)` 二元身份、`describe` 重建、会话内 `openedRoots`。

### 1.4 基线（现状事实）

| # | 事实 |
|---|---|
| `N1` | 盘点只遍历 `data/local`；`OPTIONAL_SEGMENTS` 当前为 `["security"]`（vault 已注册），`local-models` 尚未实施（I93d §7 待加） |
| `N2` | `RootScope` 是封闭枚举（`Data` / `Local` / `Config`），新增成员会牵动 `path_for` 与全部 `match`；`Portable` / `Custom` 由 I93a / I93e 引入 |
| `N3` | `cmd/storage/open_dir.rs` 只接受 `registry` 中的 key，不接受任意路径 |

路径校验、开目录复检、显示剥离、失效探测的基线事实见 I97 §3 / §4。

---

## 2 判定

| # | 判定 | 理由 |
|---|---|---|
| J1 | 不受管根只能是用户在**本次会话**显式打开的绝对路径 | 即 I97 `J1` 在本域的应用：引用关系必须由用户当场授权 |
| J2 | 对不受管根**零写入**：不创建、不修改、不删除、不重命名任何文件；不改 mtime | 即 I97 `J7` + 策略档 `Writable::None`（I97 §2.2）；「我们从不碰你的目录」是这条能力的存在前提 |
| J3 | 所有写入类函数签名只接受 `&ManagedModelDir`；不受管路径**在类型上构造不出可写句柄** | 把策略下沉到类型系统，`J2` 由编译器保证，不靠评审（§3.1） |
| J4 | 不受管根不声明存储条目：不进 `SectionRegistry`、不进 `OPTIONAL_SEGMENTS`、不进 `CoreEntry` | 声明条目即声明所有权，与「引用」语义冲突（I97 `INV30`） |
| J5 | 不受管根不参与盘点：`storage_inventory`、`breakdown`、`totals` 逐字节不变 | 不受管数据不是我们的账（I97 §1.4「不观测」） |
| J6 | 路径即身份：canonical 化后的绝对路径 + 文件名主干构成 `(rootPath, id)` | 与工作区同一判据；不做额外大小写折叠（I97 `J5`、`OQ1`） |
| J7 | **不持久化**：外部目录列表只存在于当前前端会话；进程退出即清空。禁止写入 DB 表、配置组、`ExtStore` 或自建文件 | 会话行已持久化复合身份（I93 D3a），列表是**便利视图**而非真源；持久化会引入第二真源与「损坏即静默清空」的失败面（I97 §5 `P4`） |
| J8 | **旧会话引用可解析**：会话行 `model_id` 是身份唯一真源；当前目录里找不到该模型时，前端调 `local_model_describe` 按复合身份重建一条，**禁止**静默回退到该 provider 的默认模型 | 否则「打开旧会话 → 选择器悄悄换模型 → 发消息写错 `model_id`」，违反 I36b `V3` |
| J9 | 关闭外部目录只丢弃会话内引用，**不删文件**；UI 文案必须写明 | 即 I97 `J7` 在本域的应用；对象从「行」变成「引用」 |
| J10 | 扫描只列**首层**：不递归、不跟随软链、单目录条数有上限 | 即 I97 `J6` 在本域的应用；模型文件天然按目录聚集 |
| J11 | 身份是 `(rootPath, id)` 二元；两个根下的同名文件是两条不同条目 | 避免「同名串台」把 A 根的模型当成 B 根的 |
| J12 | 就地加载：直接用原路径读 header 与推理，不复制、不硬链、不软链进受管根 | 复制会产生第二份数据与清理义务，违背 J4 |
| J13 | 目录不可读时**显式报错**（`invalidRoot`），不得静默变成空列表或空结果 | 失败必须可见；「空列表」会让用户以为模型丢了 |

---

## 3 设计

### 3.1 两类路径（类型级只读保证）

```rust
pub struct ManagedModelDir(PathBuf);   // 只能由 open() 构造：末两段必须恰为 local-models/models
pub struct ReadOnlyDir(PathBuf);       // 只能由 open_readonly() 构造：绝对路径 + is_dir()

impl ManagedModelDir {
    // 入参是命令层已用 I97 §4.1 `validate_root` 校验过的 canonical 路径；
    // 这里只断言「末两段恰为 local-models/models」，不重复磁盘校验
    pub fn open(canonical: &Path) -> Option<Self>;
}
impl ReadOnlyDir {
    // 入参同上；只做 `is_dir()` 兜底。本 crate 不依赖 `assistant-app`，
    // 因此**不定义第二份 `PathError`**（I97 `OQ6`）
    pub fn open_readonly(canonical: &Path) -> Option<Self>;
}
```

规则：

- `files.rs` 中所有写函数（`write_model` / `remove_model` / `rename_model` / `import_model`）**只接受** `&ManagedModelDir`；
- `scan` 接受 `&[ReadOnlyDir]` 与 `&ManagedModelDir`，只读；
- 不受管路径**无法**构造 `ManagedModelDir`（`open()` 会因末两段不匹配而失败），于是 J2 在编译期成立。

`PathError` 的原因码由 I97 §4.1 定义（`notAbsolute` / `notDirectory` / `notUtf8` / `unreadable`），**只在命令层产生**（`cmd/local_model/external.rs`）；本 crate 的构造函数用 `Option` 表达单一失败面，不重复定义枚举。

### 3.2 会话内引用（前端 `localModelStore`）

```ts
openedRoots: string[];        // canonical 原文，按打开顺序
models: LocalModelInfoDto[];  // 受管条目 + 各已打开根的首层条目 + 会话行 describe 条目
```

| 动作 | 语义 |
|---|---|
| `openRoot(path)` | 调 `local_model_scan_dir(path)`；成功后把返回的 `rootPath` 追加进 `openedRoots`（字符串相等则只刷新，不新增） |
| `refreshRoot(rootPath)` | 重扫同一根，替换该根的全部条目 |
| `closeRoot(rootPath)` | 从 `openedRoots` 移除，该根条目从 `models` 消失；**不删文件**（J9） |
| `describeRef(modelId)` | 会话行模型不在 `models` 中时，调 `local_model_describe(modelId)` 补一条（J8） |

规则：

- **不落任何持久存储**（J7）：`openedRoots` 的生命周期等于进程生命周期；
- 重启后列表为空，但**旧会话照常可运行**（J8）；
- 目录不可读 → `invalidRoot` 显式报错（J13）；
- 去重只做「canonical 字符串相等」，不做大小写折叠（I97 `J5`）。

### 3.3 引用身份与扫描

| 项 | 规则 |
|---|---|
| 身份 | `model_id = "external:<canonicalRootPath>\|<fileStem>"`（复合格式见 I93 D3a；反解只在该适配器一处实现） |
| 扫描范围 | `<rootPath>` 首层 `*.gguf`，不递归（J10） |
| 条数上限 | 单根 256 条；超出返回 `tooManyFiles`，不截断静默丢弃 |
| 条目字段 | 与受管条目同构（`id` / `displayName` / `sizeBytes` / `rootPath` / `source: external`）；header 读取失败不剔除条目，标 `invalid: true` |
| 符号链接 | 首层软链不跟随、不计入（避免目录逃逸） |
| `describe` | 入参为会话行 `model_id` 原串；`managed:<id>` 读受管路径，`external:<root>\|<id>` 校验根后读 `<root>/<id>.gguf`；文件缺失 → `notFound`，根不可读 → `invalidRoot`；**无副作用、无状态** |
| 错误码 | `invalidRoot`（含原因码）、`tooManyFiles`、`notFound`、`unmanagedRoot`（删除外部模型时拒绝） |

`local_model_describe` 是 J8 的落点：它让「旧会话引用的模型」在**不打开目录**的情况下也能重建，因此 J7 的「不持久化」不会削弱会话可运行性。

### 3.4 观测面

- 存储页：**零行**。不受管根不出现在任何分区、任何总计里（J5、INV3）。
- 设置页：模型来源页单列一块「本次已打开的外部目录」，每行显示：路径（`stripVerbatimPrefix` 后）、条目数、只读徽章、`打开` / `刷新` / `关闭` 三个动作；顶部一个「打开目录…」按钮。
- 文案：关闭按钮必须写明「仅从列表移除，不会删除目录中的文件」（J9）。

### 3.5 本地模型的三条否定断言

三条可验收的**否定形态**（`git diff` 为空即通过）：

1. 不给 `RootScope` 加成员（本域侧；`Custom` 由 I93e 引入，与本域无关）；
2. 不给 `CoreEntry` / `SectionRegistry` / `OPTIONAL_SEGMENTS` 加登记；
3. 不给 `path_for` 加分支。

---

## 4 代码改动清单

| # | 文件 | 改动 | 类型 |
|---|---|---|---|
| C1 | `assistant-local-model/src/paths.rs` | 新增 `ManagedModelDir` / `ReadOnlyDir`（构造函数收已校验路径、返回 `Option`；`PathError` 只在命令层产生，见 I97 `OQ6`） | 新模块 |
| C2 | `assistant-local-model/src/files.rs` | 写函数签名改收 `&ManagedModelDir`；`scan` 增 `&[ReadOnlyDir]` 参数；`ModelEntry` 增 `root_path: Option<String>`（canonical 原文） | 类型收紧 |
| C3 | `src-tauri/src/cmd/local_model/external.rs` | `local_model_scan_dir(path)` / `local_model_describe(modelId)` / `local_model_open_dir(rootPath)`（OS 打开）；**不提供** add / forget 命令；校验与复检调共享层（I97 §4），本文件不含 `canonicalize`、不含探测循环 | 命令层（组装） |
| C4 | 特性契约域 DTO | 删 `LocalModelExternalRootDto` 与 `LocalModelListDto.externalRoots`；增 `LocalModelScanDto { rootPath: String, models: LocalModelInfoDto[] }`；`npm run contract:gen` | 契约 |
| C5 | `src/features/local_model/` | `ExternalRootsSection.tsx` 改为「本次已打开的外部目录」（打开 / 刷新 / 关闭 / OS 打开 / 导入到受管根）；service 三个函数；只读徽章；路径经 `stripVerbatimPrefix`；`chatProvider` 合并受管 + 已打开外部 + `describeRef` | 前端 |
| C6 | 测试夹具 | 只读目录全流程夹具：跑完扫描 / 加载 / 导入后，断言目录内文件集合与 mtime 不变 | 测试 |

共享层（`external_dir`）的改动与工作区接入在 I97 §7（`C0` / `C1`），本文不重复。

**不得改动**（`git diff` 必须为空）：

- `src-tauri/src/cmd/storage/inventory/walk.rs`、`src-tauri/src/cmd/storage/inventory/cache.rs`、`src-tauri/crates/assistant-protocol/src/storage.rs`（盘点面）；
- `src-tauri/src/app_dirs/registry.rs`（`CoreEntry` / `OPTIONAL_SEGMENTS` / `RootScope`）；
- `src-tauri/crates/assistant-storage/src/section.rs`（`SectionRegistry`）；
- `src-tauri/src/app_dirs/roots.rs`（`managed_path_of` / `path_for` / `join_segments`）；
- `src-tauri/src/tool_setup.rs` 的 `validate_workspace_root` **判定语义**（返回类型改为 `Result<String, PathError>`，见 I97 §7 `C0`）。

---

## 5 门禁

| 门禁 | 通过条件 |
|---|---|
| `storage_inventory` | 增删外部目录前后，`breakdown` / `totals` 逐字节相同（INV3） |
| `storage_entry_bindings` | 不受管路径不产生任何 `StorageEntry`（INV2） |
| `contract:gen` / `contract:check` | `LocalModelExternalRootDto` 已移除、`LocalModelScanDto` 已生成；生成文件无手改 |
| `cargo test --test assembly_contract` | 契约与装配一致 |
| `cargo test`（`assistant-local-model`） | `paths.rs` 负例：外部路径构造 `ManagedModelDir` 必须失败；`describe` 往返；只读夹具通过 |
| i18n 五道 | 新增文案（块标题、只读徽章、关闭确认、错误提示）齐备 |
| `assert-feature-shed` | 关闭 `local_model` 后：无表、无文件、无目录、无残留；共享层不受影响（工作区常驻） |
| `coreBoundary` | core 足迹 +1 文件（`external_dir`，见 I97 §7）；共享层无特性专有字符串 |

---

## 6 不做

| # | 不做 | 理由 |
|---|---|---|
| X1 | 把不受管根当受管基根（可切、可迁移） | 违反 J1 / J4；策略档是 `UnmanagedRef` 而非 `ManagedBase`（I97 §2） |
| X2 | 在不受管根内写 / 删 / 改 / 建索引 | 违反 J2 |
| X3 | 递归扫描 | 违反 J10；耗时无上界 |
| X4 | 把外部模型计入存储页与 `totals` | 违反 J5 |
| X5 | **持久化外部目录列表**（DB 表 / 配置组 / `ExtStore` / 自建 JSON 一律不做） | J7：会话行已是身份唯一真源；持久化列表 = 第二真源 + 损坏即静默清空的失败面 |
| X6 | 让外部模型走 `asset://` 协议 | 该协议只服务受管路径；外部文件走既有读文件通道 |
| X7 | 自动复制 / 硬链 / 软链进受管根 | 违反 J12 |
| X8 | 静默容错（目录不可读时返回空列表 / 换默认模型） | 违反 J13 / J8 |
| X9 | 在本域新增第二个路径校验 / 开目录实现 | 唯一实现见 I97 §4.3（`INV31` / `INV32`） |

---

## 7 待决

| # | 待决 | 现状与默认 |
|---|---|---|
| OQ1 | 同一物理目录的不同写法（大小写、软链、相对路径）是否算两次打开 | 默认与工作区一致：后端 `canonicalize` 后返回 canonical，前端按字符串相等去重，不做额外折叠（I97 `J5`）；实施时用一个大小写样本验一次 |
| OQ2 | 外部条目是否提供「导入到受管根」按钮 | 默认提供，复用既有 `local_model_import`（单向、用户显式触发）；导入后两条并存，不删除源文件 |

---

## 8 实施批次

| 批次 | 内容 | 完成判据 |
|---|---|---|
| R1 | C1 + C2 + C3：路径类型、写函数收紧、命令层 | `paths.rs` 负例通过；`local_model_scan_dir` / `local_model_describe` 可用 |
| R2 | C4 + C5 + C6：DTO 与契约、前端块、只读夹具 | 契约生成一致；设置页块可用；只读夹具通过；门禁全绿 |

共享层提取（`C0`）是本文的**前置**，批次见 I97 §7 `C0`。

---

## 9 验收

### 9.1 门禁验收

见 §5 全部条目。

### 9.2 单测

- `paths.rs`：外部路径构造 `ManagedModelDir` 失败；`ReadOnlyDir` 对不存在路径失败并给 `notDirectory`。
- `files.rs`：`scan` 合并两个根时，同名文件产出两条不同 `rootPath` 的条目（J11）。
- `files.rs`：所有写函数对 `ReadOnlyDir` 不可调用（编译期负例，`trybuild` 或注释掉的行）。
- `external.rs`：`describe` 对 `managed:` / `external:` 两类往返一致；文件缺失 → `notFound`；根不可读 → `invalidRoot`。
- 前端 store：重复 `openRoot` 同一 canonical 不新增条目；`closeRoot` 后条目消失且不发任何写命令。

### 9.3 手工场景

| 场景 | 期望 |
|---|---|
| 打开一个混着模型与其它文件的目录 | 只列首层 `*.gguf`；其它文件不出现；软链不跟随 |
| 打开后直接加载模型 | 可推理；目录内文件集合与 mtime 不变 |
| 尝试删除外部模型 | 返回 `unmanagedRoot`，文件仍在 |
| 关闭外部目录 | 列表条目消失；目录内文件仍在；重启后列表为空 |
| 重启后打开使用外部模型的旧会话 | 仍按原模型运行；选择器显示该模型（`describe` 重建），**不换成默认模型**（J8） |
| 外接盘拔掉后打开旧会话 | 显式提示不可用（`notFound` / `invalidRoot`），不静默换模型（J13） |
| 打开存储页 | 无任何外部目录行；总计与操作前一致 |
| 关闭 `local_model` 特性后重启 | 无残留表 / 文件 / 目录；工作区功能正常 |

---

## 10 不变量

| # | 不变量 | 验证 |
|---|---|---|
| INV1 | 对不受管根零写入：全流程结束后目录内文件集合与 mtime 不变 | 只读夹具（C6） |
| INV2 | 不受管路径不产生 `StorageEntry`、不进 `SectionRegistry` / `OPTIONAL_SEGMENTS` / `CoreEntry` | 上述文件 `git diff` 为空（= I97 `INV30`） |
| INV3 | `storage_inventory` / `breakdown` / `totals` 逐字节不变 | 前后比对 |
| INV4 | 关闭外部目录不删除任何文件 | 手工 + 夹具 |

共享层不变量（`canonicalize` 唯一、开目录复检唯一、共享层无特性知识）见 I97 `INV31`–`INV33`。

---

## 11 风险

| # | 风险 | 缓解 |
|---|---|---|
| K1 | 用户误以为「关闭目录」会删文件 | 按钮文案写明「仅从列表移除」；首次关闭给一次确认（§3.4） |
| K2 | 外部目录在大盘上扫描慢 | 只扫首层 + `spawn_blocking`；单根 256 条上限（J10、§3.3） |
| K3 | 两个根下同名文件串台 | `(rootPath, id)` 二元身份 + `describe` 按原串反解（J11、§3.3） |
| K4 | 重启后目录列表为空，用户需重新打开 | 已知取舍（J7）；旧会话不受影响（J8）；块标题写明「本次已打开」 |

---

## 12 交叉引用

- **上游（通用契约）**：[I97-external-dir-spec](./I97-external-dir-spec.md)——分类（§1）、策略档（§2）、通用判据（§3）、共享层（§4）、生命周期档（§5）。
- **上游（存储模型）**：`I93` D3a（复合身份）、D5 / D19（两种来源）、D20（不受管不是我们的账）；`I93a` J1（受管根 = 应用拥有）；`I93d` §2（来源分类）。
- **同原语实例**：I38h-workspace-spec（已归档，工作区）、[I93e-custom-root-spec](./I93e-custom-root-spec.md)（自选根）。
- **显示剥离**：`src/chat/core/workspaceDisplay.ts`（I97 §4.3）。