# I93e — 应用自选根（第五基根，通用收管根）

| 项 | 值 |
|---|---|
| 状态 | 设计规格（待实施） |
| 日期 | 2026-12-03 |
| 类型 | 应用级能力规格（存储域通用能力：第五基根 + 声明 + 校验 + 观测面；**不绑定任何消费方**） |
| 依据 | [I93a](./I93a-app-dir-managed-base-pre-spec.md)（受管基根范式、按 `scope` 建树）、[I27](./I27-ext-data-store-spec.md)（`ExtStore` 与启动期点查豁免）、[I93c](./I93c-unmanaged-root-pre-spec.md)（不受管根边界与原因码）、[I93d](./I93d-local-model-storage-spec.md)（当前唯一消费方，集成细节见该文）、[doc-naming-spec](./doc-naming-spec.md)、[CODE-SPLIT-PRINCIPLE](../principle/CODE-SPLIT-PRINCIPLE.md) |
| 关联 | 本文修订：I93 `X16` / `D16` / §14；I93a `X2` / `J11`；I93d §1 / §4 / §5 / §7 / `INV13` / `INV14`（清单见 §7）。代码落点：`src-tauri/crates/assistant-config/src/custom_root.rs`（新增）、`src-tauri/src/app_dirs/registry.rs`、`src-tauri/src/cmd/storage/section.rs`、`src-tauri/src/cmd/storage/inventory/walk.rs`、`src-tauri/src/cmd/storage/custom_root.rs`（新增） |
| 一句话 | 引入第五基根 `RootScope::Custom`：用户可把**应用受管数据**放到任意绝对路径目录。声明存在 I27 `ExtStore` 的**已知单条目**（落点固定、不随选择变化），因此不存在「配置落在被选根下」的循环；根路径由分区在运行期自述，core 只按 `scope` 建树。本文只定**通用能力**（基根、声明、校验、观测、命令、DTO、消费方契约）；「某个特性怎么用这个根」在消费方文档（当前 = I93d）。 |

**文档性质**：设计规格。本文只定契约、判据与不变量，不记进度；实施顺序见 §8，验收见 §10。

**编号约定**：`T1–T6` 术语、`S1–S10` 判据、`C1–C16` 改动项、`INV27`–`INV32`（接 I93 主规格序列末尾，避开 `INV20`–`INV23` 的聊天接入条目与 `INV26` 的推理方式条目；I97 的 `INV30`–`INV35` 是那篇的文档自有序列，与本序列无关，引用时必须带前缀）、`X20`–`X28`（新起段）、`OQ1`–`OQ3` 本文自有。跨文档引用一律带文档前缀（`I93d §1`、`I93a J11`、`I27 D13`），裸写 `§` 指本文。

**与 I93d 的关系**：两篇的分工是「通用能力 vs 消费方集成」。本文定义**根本身**——它是什么、声明怎么存、路径怎么校验、盘点怎么看见它；I93d 定义**本地模型怎么用这个根**——三档优先级、标记互斥、`<root>/local-models/` 布局、七条存储命令。**同一事实只在一处定义**：优先级与互斥在 I93d §1，根的定义与能力面在本文。

---

## 0 术语与范围

| 编号 | 术语 | 含义 | 禁止 |
|---|---|---|---|
| T1 | **自选根（custom root）** | 用户选定的一个**绝对路径目录**，作为应用**受管基根**使用：可写、可声明条目、参与盘点与 `totals`、可被消费方写入数据 | 不叫「外部根」——外部根是 I93c 的只读不受管目录，权限面相反；也不叫「用户目录」，本根是应用拥有的 |
| T2 | **声明（declaration）** | 「用户选了哪个目录」的唯一证据：I27 `ExtStore` 的**已知单条目** `ext-app-root.json`，内容 `{"customRoot": "<绝对路径>"}` | 不写进标记文件、不写进 `assistant.db`、不写进任何配置组 |
| T3 | **第五基根（`RootScope::Custom`）** | 基根枚举的第五值，语义是「本进程生效的自选根」；根路径**不**来自 `AppDirs`，由自述分区块在运行期给出（§3.2） | 不在 `AppDirs` 加字段；不为它新增 core 条目 |
| T4 | **自述根路径（self-described root）** | 分区块通过 `StorageSection::root_path(scope)` 声明「本分区为某 `scope` 提供树、根在哪」；`SectionRegistry::scope_roots()` 汇总 | 不让 core 持有第二份路径 |
| T5 | **消费方（consumer）** | 以 `RootScope::Custom`（或任何非 core `scope`）声明条目、并把自己的数据落在该根下的特性分区。当前唯一消费方 = `local-models`（I93d §7） | 消费方不自己拼根路径、不自己读声明文件 |
| T6 | **不受管根（unmanaged root）** | 用户在**本次会话**显式打开的绝对路径目录，只读、零写入、不声明条目、不盘点、不持久化；策略档 `UnmanagedRef`（I97 §1.2 / §2.1；本地模型特化见 I93c） | 不与自选根混用同一个词；自选根是受管根 |

**范围**：能力面与边界（§1，含与不受管根 / 工作区的对照）、声明的存储与校验（§2，含「受管」的可见性与管理点）、基根与观测面（§3）、命令与 DTO（§4）、路径校验与拒绝策略（§5）、消费方契约与清理权限分层（§6）、对既有规格的修订（§7）、改动清单（§8）、不变量（§9）、验收（§10）。

**不在范围**：三档优先级与标记互斥（I93d §1）、`<root>/local-models/` 目录布局与文件层动作（I93d §2 / §3）、特性装配与门禁（I93 §9）、错误码总表（I93 §4.7）。

---

## 1 能力面：自选根具备什么、不具备什么

**为什么需要这一档**：应用里「数据放哪」长期只有两个固定答案——便携根（`<exe 目录>/data`）与本地基根（`dirs::data_local_dir()/<identifier>`）。两者都不覆盖最常见的诉求：「把 GiB 级的大件放到我自己那块大盘上」。I93c 的外部根通道解决的是「**已有的**目录就地只读使用」，它不管理、不盘点、不写入；需要「应用拥有、可写、可盘点」的自选盘时，两档与外部根都答不了。

**为什么过去否决、现在可行**：I93 `X16` / I93a `X2` 否决「任意绝对路径作受管基根」，理由是两条事实，本次各自解除一条：

| 旧障碍 | 解除方式 |
|---|---|
| 没有「不随选择变化」的声明位（配置若落在被选根下就循环：读配置要先知道根，知道根要先读配置） | I27 `ExtStore` 的落点固定在 `<config>/com.assistant/config/extensions/`，与所选根无关；读声明不需要先知道根 → 循环解除（`INV31`） |
| core 只有固定的基根树 | `RootScope` 增第五值 `Custom`，根路径由自述分区块在运行期给出，core 只按 `scope` 建树、不认识任何分区首段 → 基根树解除（`S5`） |

**能力对等矩阵**（「与其它收管根一样提供合适的能力」的准确定义）：

| 能力 | `Data` | `Local` | `Config` | `Portable`（I93a） | `Custom`（本文） |
|---|---|---|---|---|---|
| `RootScope` 枚举值 | 有 | 有 | 有 | 有 | **新增** |
| 根路径来源 | `AppDirs::data()` | `AppDirs::local()` | `AppDirs::config()` | `AppDirs::portable()` | 声明（§2）+ 分区自述（§3.2）；core 不持有 |
| core 条目（`CoreEntry` / `MANAGED_ROOTS`） | 有 | 有 | 有 | 无 | **无** |
| `join_segments` / `managed_path_of` | 可用 | 可用 | 可用 | 不可达 panic | 不可达 panic |
| 分区条目（`StorageSection::entries()`） | 有 | 有 | 有 | 有 | 有 |
| 盘点首层树（`walk`） | 有 | 有 | 无（`Config => continue`） | 有 | 有（且有分区自述时） |
| `totals` 字段 | `data` | `local` | 无 | `portable`（I93a） | `custom`（本文） |
| 条目回收 / 采样 | 按条目 `decl` | 同 | 同 | 同 | 同（与 `scope` 无关） |
| 打开落点目录 | core 条目经 `open_storage_entry_dir` | 同 | 同 | 分区条目 `open_dir` 恒 `false`（I81 INV3） | 同；**根目录本身**另有 `open_storage_custom_root_dir`（§4） |
| 声明持久化 | 不需要（基根恒存在） | 同 | 同 | 需要标记（I93a） | 需要声明（§2） |
| 不可用时的表现 | — | — | — | 声明存在但不可用 → 不回退（I93a） | 未声明 / 路径缺失 → 无树、`totals.custom = null`（§3.3） |

**「合适」的含义**：上表里凡是「按 `scope` 成立的能力」（枚举值、分区条目、建树、`totals`、回收、声明）自选根**全部具备**；凡是「只有固定目录才成立的能力」（core 条目登记、`join_segments` 拼路径）自选根**一律不具备**——core 条目描述的是「应用自己固定目录里的固定文件」，自选根不是固定目录，core 既不知道它，也不该知道（`S5`）。硬把这两项套上去，等于让 core 认识特性语义，与 I93 N20 冲突。

### 1.1 与其它「用户选定目录」的关系

自选根是「用户选定绝对路径」三种形态中的**受管**一种，策略档 `ManagedBase(Custom)`。三种形态的逐维对照（内容归属 / 写入 / 读取范围 / 盘点 / 数量 / 声明落点 / 处置权）、**空间 × 权属两轴分类**、为什么工作区不能成为 `RootScope` 值、为什么不用「外部目录」做权属断言，全部在 [I97 §1 / §2](./I97-external-dir-spec.md)，本文不复述。

本文只保留本域特有的一条边界：

| 项 | 自选根（本文） | 与另两种形态的区别 |
|---|---|---|
| 内容归属 | **应用** | 不受管根 / 工作区归用户 |
| 盘点 | 参与、进 `totals.custom` | 两者都不盘点（`I97 §1.4`） |
| 处置 | 条目级 `reclaim`，不处置目录（§6.2） | 不受管根从不处置；工作区只解绑 |

**路径校验已统一**：自选根与另两种形态共用 I97 §4.1 的 `validate_root`（终裁仍调 `validate_workspace_root`）。本文 §5 直接复用该入口。

**交叉风险（本文不解决，见 `OQ3`）**：工作区 ⊂ 自选根时，工具可在边界内写到 `<custom>/<分区首段>/` 内，绕过「分区首段之外不许写」；自选根 ⊂ 工作区时，工具可删改应用管理的模型文件。§5 只做持久可判的 `equalsBaseRoot`，**不含工作区重叠判据**；该判据落在工作区绑定侧（此时自选根是 1 个确定值，校验完备），属跨域事项。

---

## 2 声明存储

### 2.1 条目形态

| 项 | 值 |
|---|---|
| `ext_id` | `app-root`（`[a-z0-9-]`、长度 8、首尾非 `-`，满足 I27 `validate_ext_id` 的 ≤ 32 上限） |
| 文件名 | `ext-app-root.json`（由 `ext_file_name()` 拼出，不手写字符串） |
| 落点 | `<config>/com.assistant/config/extensions/`（`CoreEntry::ExtConf` 的受管目录，I27 §5） |
| 内容 | 单字段对象：`{"customRoot": "<绝对路径>"}` |
| 上限 | 64 KiB（I27 `MAX_ENTRY_BYTES`）；实际序列化后约 200 字节 |
| 写入 | `ExtStore::set("app-root", value)`（原子替换 + 目录级锁 `EXT_LOCK_KEY`，I27 §4.2） |
| 读取 | `ExtStore::get("app-root")` → `Option<Value>` |
| 删除 | `ExtStore::delete("app-root")`（用户清除自选根时） |

字段语义**只属于本文**：`assistant-config` 只存不解析（I27 D3 / §3.4），「`customRoot` 是什么」由 `assistant-config/src/custom_root.rs` 判定。`ext_id` 不是前端工具 id（I27 D10 的默认规则），因为这条声明属于**应用**而不是某个工具——这是 I27 D10 的唯一例外（§7 修订表）。

### 2.2 读取与校验（只影响「有效与否」，不影响启动）

| 情况 | 处理 |
|---|---|
| 条目文件不存在 | 未声明（`NotDeclared`），不写盘、不建目录（`ExtStore::get` 的既有语义） |
| 解析失败 / 非对象 / 超过 64 KiB | `ExtStore::get` 返回 `Err`；本模块**按未声明处理**并记一行 warn，**不**让应用启动失败、**不**覆盖用户文件 |
| 对象存在但缺 `customRoot` / 非字符串 / 空串 / 非绝对路径 | 按未声明处理 + 一行 warn（同一套判据，避免「半合法」状态） |
| `customRoot` 合法但 `is_dir()` 为假 | **声明有效**：`CustomRootState::Missing(path)`；路径原样保留，不自动建目录、不回退到任何基根 |

**三态是硬要求**：`CustomRootState` = `NotDeclared` / `Missing(PathBuf)` / `Ok(PathBuf)`。**不得**塌缩成 `Option<PathBuf>`——那会丢掉「声明是否存在」这一位，消费方就无法区分「用户没选」（`notSelected`）与「选了但盘不在」（`customRootMissing`）（`INV30`）。

**为什么不把坏条目升成装配级错误**：位置事实在装配期被读取（§2.4），把它升成装配级错误等于「一个手改坏的偏好文件让应用起不来」；I27 `Strict` 的失败可见性针对的是**工具读写时的点查**，本文在装配期把「坏条目」降级为「未声明」是刻意取舍——用户在设置页重选一次即可覆盖。

**不建目录**：读取与写入声明都**不** `create_dir_all`；`<custom>/<分区首段>/` 由消费方首次真实写入时按既有 `atomic_write` 的建父目录行为产生。目录缺失是合法状态（`Missing`），不是待修复的异常。

### 2.3 写入时机

| 动作 | 序列 | 失败后果 |
|---|---|---|
| 声明（`set_storage_custom_root(Some(path))`） | ① 校验（§5）→ ② 单次 `ExtStore::set("app-root", {"customRoot": ...})` | ① 失败 → `invalidRoot`（不写盘）；② 失败 → `ioError`，盘上仍是旧值（`ExtStore` 原子替换，`INV6`） |
| 清除（`set_storage_custom_root(None)`） | `ExtStore::delete("app-root")` | 失败 → `ioError`，条目仍在（如实报错，不谎报已清除） |

**本文不规定任何「与其它声明互斥」的写入顺序**：自选根的声明与消费方自己的声明（例如 I93d 的两个标记）**没有互斥关系**——声明是**持久偏好**，消费方切换档位时既不写它也不删它（I93d §1 / §4）。因此这里只有「单次原子替换」，没有「先清后写」的多步序列（`INV28`）。

**谁负责清除**：只有用户显式清除（存储页「清除自选根」）才删条目。任何消费方都**不得**在切换自身档位时删除应用级声明——那会让「用户的选择」被别的域静默改写。

### 2.4 启动期点查的豁免（与 I27 的接口）

I27 `D13` / `INV12` 要求「启动期不加载、不遍历任何扩展配置」。位置声明必须在装配期就知道（否则「数据放哪」只能靠猜或回退默认），因此触发**一次**已知单条目点查。豁免的全部条件（I27 §4.3 末的同名条款即本条）：

1. **已知 `ext_id`**：只读 `app-root` 这一个条目，不枚举目录、不知道其它扩展存在；
2. **固定上限**：单文件 ≤ 64 KiB，一次 `recover_temp` + 一次 `metadata` + 一次读；
3. **无写盘**（除 `get` 接管残留 `.tmp` 的既有路径外）；
4. **失败降级**：任何失败按「未声明」处理，不进入启动失败面；
5. **唯一豁免**：其它任何扩展配置**不得**在装配期读取；新增需求必须回到 I27 修订该条款。

### 2.5 「受管」的落点与可见性

**管理关系是一个布尔事实，真源在配置区，不在目录里**：声明条目存在 = 本根受管；`CustomRootState` 的 `NotDeclared` / `Missing(path)` / `Ok(path)` 是同一事实的三种投影。`Missing` 的语义是「盘拔了，管理关系仍在」——声明不随目录走，所以应用仍知道自己管着哪个路径，只是此刻够不着（这正是 `INV30` 要求三态、禁止塌缩成 `Option<PathBuf>` 的原因）。

**core 在这条链上的管理点**（「有管理点」= 能观测与写入，不等于能处置数据，后者见 §6.2）：

| # | 管理点 | 落点 | 管什么 |
|---|---|---|---|
| 1 | `RootScope::Custom` | `src-tauri/src/app_dirs/registry.rs` | 类型层承认该 `scope` 存在；封闭枚举逼所有穷尽匹配点名它 |
| 2 | `SectionRegistry::register()` | `src-tauri/src/cmd/storage/section.rs` | 准入闸门：首段命中 `OPTIONAL_SEGMENTS`、`key` 不重名、与 core 条目不冲突、条目 `scope` 与自述一致（`INV32`） |
| 3 | `SectionRegistry::scope_roots()` | 同文件（新增，§3.2） | 路径汇总：只收非 core `scope` 的自述，core 只收集不裁决 |
| 4 | `walk` 建树 | `src-tauri/src/cmd/storage/inventory/walk.rs` | 真的去扫这棵树、算字节与条数、参与全局去重 |
| 5 | `totals.custom` / `StorageLayerDto::Custom` | `cmd/storage/inventory/cache.rs`、`cmd/storage/mod.rs` | 观测出口，进 wire |
| 6 | 三条 `storage_custom_root` 命令 | `src-tauri/src/cmd/storage/custom_root.rs`（新增，§4） | 写入面：校验 + 原子写 / 删声明 + 打开根目录 |

第 6 条是「有管理点」最实质的含义：**声明的生命周期完全归 core**，消费方切换档位不得删它（`S10`）——收回管理权的动作只属于 core。

**为什么不在目录里写标记**（`X26`）：三条理由各自独立成立——① 声明必须在根不可用时仍可读，写进目录则盘一拔声明消失，永远报不出 `Missing`；② 「选择」不能变成对用户已有目录的写操作；③ 目录内再写一份路径即引入第二真源（`INV27`）。

`portable` 看起来「有标记」，是因为那一档的标记落在**恒存在的固定根**上（`<exe 目录>/data/local-models/models/assistant.maker`），不会随盘消失；`local` 档不写标记（本地基根本身恒存在，没有可写性证据的需求，I93d §1）；`custom` 不满足「固定根」前提，等价物只能退到配置区。**形式上不对称，职责上完全对称**：三档都是「固定落点上的存在性声明」（`local` 档由基根存在本身承担）。

**目录侧能看见的只有分区子树**：应用只写 `<custom>/<分区首段>/…`，首段由消费方自述（当前 = `local-models`）。用户看到的足迹是「应用只在这棵子树里有账」，不是「整个目录归应用」——core 不认识首段（`X21`），范围天然被限制在消费方声明的那部分。

**代价（如实记录）**：① 用户从文件夹本身看不出该目录被管理；② 配置丢失 / 迁移 / 重装后无法从目录痕迹反认领，只能让用户重选（`X25` 不回退、不猜测）；③ 清除声明后分区子树原样留在盘上，无任何提示。三条都源于「管理关系真源在应用侧」这一取舍，换来的是声明在盘不可用时的可读性与零污染。

---

## 3 基根与观测

### 3.1 `RootScope` 五值

```rust
pub enum RootScope {
    Data,
    Local,
    Config,
    /// 便携根：`<exe 目录>/data`（I93a J3）。
    Portable,
    /// 自选根：用户选定的绝对路径；根路径**不在** `AppDirs` 里，
    /// 由自述分区块在运行期给出（本文 §3.2）。
    Custom,
}
```

`join_segments()` 加第五臂，与 `Portable` 同构（I93a §3.2）：

```rust
RootScope::Custom => panic!("custom root has no core entry"),
```

这条 panic **不可达**：`join_segments` 只服务 `managed_path_of` / `path_for` 两条 core 条目路径，而 core 条目永不使用 `Custom` scope（§1 矩阵）；分区条目的路径不经过这里——盘点按 `scope` 建树，分区自己的观测走 `StorageSection::stats`。

**`AppDirs` 不加字段**：`resolve()` 的签名、调用点、失败面逐字不变。自选根不是「无条件存在的基根」（它依赖用户声明与盘可用性），塞进 `AppDirs` 会让 `resolve()` 读扩展配置，把 I93a `J4`（`resolve()` 零副作用）破掉。

### 3.2 分区自述根路径

```rust
pub trait StorageSection: Send + Sync {
    // …既有方法（id / entries / stats / eligibility / policy / reclaim_actions / reclaim）

    /// 本分区为哪个 `scope` 提供首层树、根在哪；`None` = 不为该 scope 提供树。
    fn root_path(&self, _scope: RootScope) -> Option<PathBuf> {
        None
    }
}
```

`SectionRegistry::scope_roots() -> Vec<(RootScope, PathBuf)>` 汇总所有已注册分区的自述；同一 `scope` 被多个分区自述时**先注册者胜**并记一行 warn（core 不做语义裁决，也不 panic）。

**自述范围封闭**（`INV32`）：只接受**非 core** `scope`（当前即仅 `Custom`），`root_path(Data / Local / Config / Portable)` 返回 `Some` 时一律丢弃并 warn——core 的基根路径只由 `AppDirs` 给出，接受第二份既与 `S5` 冲突，又会让同一目录被两棵树扫到（`totals` 双记、`seen_first` 的全局去重前提失效）。

| 判据 | 结论 | 理由 |
|---|---|---|
| 关闭态（无分区注册） | `scope_roots()` 为空 → 不建 `Custom` 树 | 与 I93a `J11` 同构：无条目即无人主张，不产生节点、合计逐字节不变 |
| 分区判定本根不可用（未声明 / 路径缺失） | 分区**不注册**、不自述 → 无树 | 条目观测必然全 `null`，注册只会让页面出现「有账但全未知」的行（`INV30`） |
| `scope` 未被任何分区自述 | 不建该 scope 的树 | 通用：core 不为任何 scope 预建空树 |
| 同一 `scope` 多个自述 | 先注册者胜 + warn | core 不裁决「谁的根才对」——那是消费方的错误，不是 core 的语义 |
| `root_path` 对 core `scope` 返回 `Some` | 丢弃 + 一行 warn | core 基根路径只由 `AppDirs` 给出（`S5`）；接受会让同一目录被两棵树扫到（`totals` 双记） |
| 条目 `scope` 为非 core，但分区未自述该 `scope` 的根 | `register()` 返回 `Err`，拒绝注册 | 该条目的节点永远不会产出（`walk` 拿不到对应首层表），是「有账但不存在」而非「有账但未知」；注册是唯一能在运行前发现它的位置 |

**core 不持有自选路径**（`S5`）：core 若存第二份，就要么在 `AppDirs` 加字段（`resolve()` 依赖特性语义），要么建一张「scope → 路径」表（第二真源）。分区本来就知道自己的根，让它自述是唯一单源做法。

### 3.3 观测面改动

| 落点 | 改动 |
|---|---|
| `walk.rs` | `scan(dirs, views, roots: &[(RootScope, PathBuf)])`：基础两棵树（`Data` / `Local`）之外，为 `roots` 的每一项建一棵首层树；清单里存在对应 `scope` 条目时按既有 `build_node` 产出节点，不存在时不产出（`Config => continue` 同构）。`match view.scope` 的 `Custom` 臂指向该 `roots` 项对应的首层表 |
| `walk.rs` 去重 | `used` / `seen_first` 是**跨三棵树的全局去重**，前提是「同一个首段名只属于一个 `scope`」。该前提由 §5 `equalsBaseRoot`（自选根不得等于任一基根）+「分区首段互不重名」共同维持 |
| `walk.rs` 合计 | `totals_partial` 从 `data_partial \|\| local_partial` 扩为三路析取；`custom` 无树时不参与 |
| `ScanTotals` | 增 `custom: Option<ScopeScanTotals>`；`None` = 本次没有 `Custom` 树（**不是**「空树」，两者不可混同） |
| `StorageLayerDto` | 增 `Custom`；`impl From<RootScope>` 加一臂（唯一映射点，`cmd/storage/mod.rs`） |
| `StorageInventoryTotalsDto` | 增 `custom: StorageInventoryScopeTotalsDto \| null`（`null` = 没有 `Custom` 树；键恒在，值可 `null`） |
| `cache.rs` 映射 | 触发时取 `scope_roots()` 传入 `scan`；`scope_totals_dto(nodes, StorageLayerDto::Custom, &totals.custom, views)` 一处；无树时该字段直接置 `null` |
| `cache.rs` 顶层合计 | 顶层 `scan_bytes` / `scan_count` / `residual_bytes` / `residual_count` 的 `combine(data, local)` 扩为三路 `combine`（`combine` 语义不变：任一 `null` 则 `null`）；**无树时按贡献 0**（`Some(0)`）参与，**不得**以 `null` 参与，否则顶层合计会被一棵不存在的树拖成 `null` |
| `residualView.ts` 不可命名聚合 | `scopeSum` 从两元扩为三元（`custom === null ? 0 : custom.unnameableBytes`）；`custom` 为 `null` 时贡献 0，不得让整个「不可命名」提示消失 |
| `lexicon.ts` / i18n ×2 / `fixtures.ts` | `LAYER_KEYS.custom`、`settings.storage.entries.layer.custom` 双语、快照样本增 `custom`（含 `null` 与有值两种） |

`StorageLayerDto` 是**封闭枚举**且进 wire：新增值必须同步前端词表，否则 `layerText("custom")` 会原样回显英文（`layerText` 的兜底行为）。

**`totals` 口径不变**：`custom` 树的合计只来自「`custom` scope 的首层节点 + 不可命名部分」，与 `data` / `local` 逐字同规则；三棵树互不重叠（§5 `equalsBaseRoot` 已禁止自选根等于任一基根）。

**「没有树」与「空树」的区别只在 `totals.custom` 这一处**：前者为 `null`（未注册 / 本根不可用 / 关闭态），后者是 `Some` 但数字为 0（注册了、目录存在但没有内容）。两者在**顶层合计**里都贡献 0，差别仅在于存储页是否出现该层的合计行。

---

## 4 命令与 DTO 增量

三条通用命令（`cmd/storage/custom_root.rs`），与消费方命令完全解耦：

| 命令 | 入参 | 出参 | 前置 / 失败 |
|---|---|---|---|
| `get_storage_custom_root` | — | `StorageCustomRootDto \| null`（`null` = 未声明） | 无前置；`is_dir()` 复检给 `missing`；读失败按未声明（§2.2） |
| `set_storage_custom_root` | `StorageCustomRootInputDto`（`path: String \| null`，`#[ts(optional = nullable)]`，`deny_unknown_fields`） | `StorageCustomRootDto \| null`（设置后立即回读一次） | `path = null` → 清除（删条目）；非 `null` → 校验（§5）后单次原子写（§2.3）；`invalidRoot` / `ioError` |
| `open_storage_custom_root_dir` | — | `bool` | 打开**自选根目录本身**（不是任何条目落点）；未声明 / 目录不存在 → `Ok(false)`；IO → `Err` |

DTO 增量（`assistant-protocol/src/storage.rs`）：

| DTO | 字段（camelCase wire） |
|---|---|
| `StorageCustomRootDto` | `path: String`（显示形态，`strip_verbatim_prefix`）、`missing: bool`（`is_dir()` 复检结果，与 I93c J9 同款） |
| `StorageCustomRootInputDto` | `path: String \| null`（`null` = 清除；非 `null` 必须是绝对路径，校验见 §5） |
| `StorageLayerDto` | 增 `custom`（封闭枚举第五值） |
| `StorageInventoryTotalsDto` | 增 `custom: StorageInventoryScopeTotalsDto \| null` |

**为什么 `StorageCustomRootDto` 是一个对象而不是两个并列字段**：`path` 与 `missing` 同生同灭（未声明时两者都无意义）。做成 `null` 对象，前端一处判空即可区分「未声明」与「声明了但盘不在」，不会出现「`path` 为 `null` 而 `missing` 为 `true`」这种编造的组合（I93 `D8` 事实不编造）。

**错误码**：`invalidRoot`（`detail` = §5 原因码，I93 §4.7 既有码）+ `ioError`（声明写 / 删失败）。不新增错误码，只增原因码 `equalsBaseRoot`（§5）。

**命令不进消费方命名空间**：命令名以 `storage_` 开头、落 `cmd/storage/`，消费方（例如 `cmd/local_model/`）**只读**通用模块的状态、不重复提供「设置自选根」命令——否则同一事实会有两条写入口。

---

## 5 路径校验与拒绝策略

| 判据 | 原因码 | 说明 |
|---|---|---|
| 空串 / 非绝对路径 | `notAbsolute` | 与 I93c 原因码同名同义 |
| 不存在 / 存在但不是目录 | `notDirectory` | `metadata` 报 `NotFound`，或 `is_dir()` 为假 |
| 其它 IO（权限 / 网络盘超时 / 断链） | `unreadable` | `canonicalize` 失败的其它成因 |
| canonical 后等于任一既有受管基根（`Data` / `Local` / `Config`；I93a 落地后含 `Portable`） | `equalsBaseRoot` | **策略拒绝**：目录完全可读，只是「同一目录被两棵树扫到」会导致 `totals` 双记，并让同一份文件出现两条身份 |

**判据来源唯一**：结构三项（绝对 → `canonicalize` → `is_dir`）**只**复用 `src-tauri/src/tool_setup.rs` 的 `validate_workspace_root`（同 crate 内 `pub(crate)`），本文不写第二套判据；该函数只返回 `Option`，因此命令层在它返回 `None` 时**再分类原因**（不改变判定结果，只补 `detail`）。

**存储值取 `canonicalize` 原样**：Windows 上可能带 `\\?\` 前缀，该值是身份与比较的唯一键，不做展示层美化；`\\?\` 的剥离只发生在展示侧（`strip_verbatim_prefix`）。**不用** `to_string_lossy`：lossy 会把非 UTF-8 路径改写成另一个字符串，导致「校验的是 A、存下来的是 B」。

**基根比较用 canonical 值**：与 `AppDirs` 的三个基根逐一比较，基根不存在时跳过该比较（不存在即不可能重叠）。比较不做大小写折叠（与 I93c OQ1 同一取舍）。

**与不受管根的重叠不在本校验面内**：不受管根**不持久化**（I93c J7），因此「自选根是否落在某个会话打开的外部根内」是会话内事实，无法在声明写入时判定；本文只做持久可判的 `equalsBaseRoot`。反向的重叠（把生效受管根打开成外部根）属 I93c 的会话内判定。

---

## 6 消费方契约

### 6.1 声明与路径的使用契约

任何要把数据放进自选根的分区块，必须同时满足：

| 编号 | 契约 | 理由 |
|---|---|---|
| `S6` | 只经 `assistant_config::custom_root::{state, declared}` 读事实；**不**自己打开 `ext-app-root.json`、不自己拼 `<config>/.../extensions/` | 声明是单源（`INV27`）；第二条读取路径必然与 §2.2 的降级判据分叉 |
| `S7` | 只经 `ExtStore::for_default_dir()` 间接访问条目（本模块已封装）；**不得**用任何 `ConfGroup::get_conf_dir()` 的返回值构造它 | 否则链变成「读声明 → 消费方 `get_conf_dir()` → 读声明」的真循环，`OnceLock` 重入会死锁（`INV31`） |
| `S8` | 自述根路径必须与 `state()` 的 `Ok(path)` **同源**；本根不可用时**不注册**分区块、不自述 | 两处各算各的会出现「配置在 A、数据在 B」的分叉；不可用时注册只会产生「有账但全未知」的行（§3.2） |
| `S9` | 消费方可以缓存本根事实（例如进程级 `OnceLock`），但**缓存必须保留三态**；缓存策略（重启生效 / 热切换）由消费方自定，本文不规定 | 本文的 `state()` 是实时事实（每次一次 `is_dir()`），是否缓存属消费方语义（I93d §1 约束 3） |
| `S10` | 消费方**不得**在切换自身档位时删除应用级声明 | 声明是用户偏好，跨域静默删除等于替用户撤销选择（§2.3） |

### 6.2 清理权限的三层归属

「受管」**不含**「可删目录」。清理权限与所有权同构，分三层，各自的主体不同：

| 层 | 删什么 | 所有者 | 谁执行 |
|---|---|---|---|
| L1 条目 | `<custom>/<分区首段>/…` 内的应用数据 | 分区（特性） | **特性**，经 `StorageSection::reclaim`（§1 矩阵「条目回收」） |
| L2 根目录 | `<custom>/` 本身 | **无人拥有整个根** | 谁都不做（`X27`） |
| L3 声明 | `ext-app-root.json` | 用户的选择 | core 独占（`S10` / §2.3） |

**L2 不做是结构性决定**：要判断「根已清空、可以整个删」必须知道**所有**分区，而分区集合在运行期才确定（`SectionRegistry` 随特性开关变化，关闭态为空）。任一主体都无法证明「别人的东西都清完了」，就不能删公共容器。这与「当前只有单一消费方」无关——第二个分区到来时该结论仍成立，因此**不得**在出现多分区后重新提出「根空了就删根」。

**即便技术上能删也不该删**：`<custom>/` 是用户选的目录，可能同时装着不属于应用的内容（用户自己的文件、其它工具的目录），应用只拥有自己自述的首段子树。用「对一棵子树的所有权」处置整块地，与 I93c `J2` 的零写入承诺是同一条边界诚实。

**最终处置权归用户**：core 不能删根目录、特性也不能删根目录，因此必须存在一个能处置的主体——`open_storage_custom_root_dir`（§4）把根目录交给用户在 OS 里操作，这是权限分层能闭合的前提。

**特性「清干净自己」的正确做法**：`reclaim` 掉自己的全部条目（L1），必要时删掉自己自述的首段空目录（仍在自己所有权内），**不碰** `<custom>` 本身与声明；用户要处置整个目录走 §4 的打开命令。

**代价**：① 特性清空后 `<custom>/<分区首段>/` 空目录可能残留；② 用户清除声明后分区子树原样留在盘上，无任何提示（`X25`）。取舍是「宁可留孤儿，也不越权删用户目录」。

---

## 7 对既有规格的修订

| 文档 | 位置 | 原结论 | 本文修订 |
|---|---|---|---|
| I93 | `X16` | 否决任意绝对路径作受管基根 | 改为「**无声明**的任意路径不做」；有 `ExtStore` 声明通道后由本文采纳；外部根通道（`D19` / I93c）的只读语义不变 |
| I93 | `D16` | 「不选任意绝对路径作为受管基根」 | 该否决的**循环论证**只对「声明落在被选根下」成立；本文的声明在固定落点的 `ExtStore` 上，循环解除（§1 表） |
| I93 | §14 | 基根 / 观测相关不变量只覆盖 `data` / `local` | 增 `INV27`–`INV32`（§9） |
| I93a | `X2` | 否决任意绝对路径作受管基根 | 同 I93 `X16` |
| I93a | `J11` | 「无条目即无节点」的两树范式 | 推广为「按 `scope` 建树」，`J11` 的判据（无条目即无节点）保留；本文只加 `Custom` 一臂 |
| I93d | §1 | 受管位置两档（`portable` / `local`） | 第三档 `custom` 由本文提供**根**，优先级与互斥由 I93d 自己定义（§1） |
| I93d | §4 / §5 | `set_location` 承载任意路径入参 | 路径入参**退回通用命令** `set_storage_custom_root`；特性命令恢复「无任意路径入参」（I93d `INV14` 复原） |
| I93d | §7 | 两套静态条目集 | 三套（自选套的 `scope = Custom`、`root_path(Custom)` 自述，见 §3.2） |
| I93d | `INV13` | 位置事实四项、**不**下发落点路径 | 增 `custom.path` 例外（用户输入身份，与 `externalRoots[].path` 同档）；受管数据落点仍不下发 |
| I27 | `D10` | `ext_id` 取前端工具 id | 增唯一例外：应用级声明用固定 `ext_id = app-root`（它不是某个工具的配置） |
| I27 | `D13` / §4.3 / `INV12` | 启动期不加载任何扩展配置 | §2.4 的「已知单条目启动点查」豁免（I27 §4.3 已落地，适用对象由「扩展」推广到「应用级声明」，条款不变） |

---

## 8 代码改动清单

| # | 文件 | 改动 | 性质 |
|---|---|---|---|
| C1 | `src-tauri/crates/assistant-config/src/custom_root.rs` | **新增**：`EXT_ID = "app-root"`、`FIELD = "customRoot"`、`CustomRootState` 三态、`declared()` / `state()` / `declare(&Path)` / `clear()`；`ExtStore` **只经** `ExtStore::for_default_dir()` 构造（`INV31`，**不得**手工拼路径、**不得**用任何 `ConfGroup::get_conf_dir()`） | 新模块 |
| C2 | `src-tauri/src/app_dirs/registry.rs` | `RootScope` 增 `Custom`（第五值） | 封闭枚举 |
| C3 | `src-tauri/src/app_dirs/roots.rs` | `join_segments` 加 `Custom` 臂（不可达 panic，§3.1）；`AppDirs` **不加字段** | 穷尽匹配 |
| C4 | `src-tauri/src/cmd/storage/section.rs` | `StorageSection::root_path()` 默认 `None`；`SectionRegistry::scope_roots()`（**只收非 core `scope`**，core 自述丢弃 + warn）；`register()` 增「条目 `scope` ↔ 分区自述」一致性校验（`INV32`，不一致返回 `Err`） | 自述 |
| C5 | `src-tauri/src/cmd/storage/inventory/walk.rs` | `scan` 增 `roots` 形参、按 `scope` 建树（`match view.scope` 加 `Custom` 臂）；`totals_partial` 三路析取；`ScanTotals.custom: Option<ScopeScanTotals>`；条目 `scope` 在 `roots` 中无对应根时不产出节点（不 panic、不伪造空树） | 观测 |
| C6 | `src-tauri/src/cmd/storage/inventory/cache.rs` | 触发时取 `scope_roots()` 传入；`totals.custom` 映射（无树置 `null`）；顶层四项合计从两路 `combine` 扩为三路（无树按 0） | 观测 |
| C7 | `src-tauri/src/cmd/storage/mod.rs` | `From<RootScope>` 加 `Custom` 臂 | 唯一映射点 |
| C8 | `src-tauri/src/cmd/storage/custom_root.rs` | **新增**：三条命令（§4）+ 校验与原因码（§5） | 新命令 |
| C9 | `src-tauri/src/ipc.rs` | 注册三条命令 | 装配 |
| C10 | `src-tauri/crates/assistant-protocol/src/storage.rs` | `StorageLayerDto::Custom`；`StorageInventoryTotalsDto.custom`；`StorageCustomRootDto` + `StorageCustomRootInputDto` | wire |
| C11 | `src/types/protocol.contract.ts` | 生成物，跑 `npm run contract:gen` | 生成 |
| C12 | `src/settings/pages/storage/lexicon.ts` | `LAYER_KEYS` 增 `custom` | 词表 |
| C13 | `src/i18n/locales/{zh-CN,en-US}/settings.json` | `entries.layer.custom` + 自选根卡片文案（路径 / 缺失 / 选择 / 清除 / 打开）双语 | 文案 |
| C14 | `src/settings/pages/storage/residualView.ts` + `__tests__/fixtures.ts` | 不可命名聚合从两 scope 扩到三 scope（`custom` 为 `null` 时贡献 0）；样本增 `custom`（`null` 与有值两种） | 展示 |
| C15 | `src/settings/pages/storage/**`（自选根卡片） | 三条命令接入：显示路径 / `missing` 提示 / 选择 / 清除 / 打开目录；路径经 `stripVerbatimPrefix` | 前端 |
| C16 | 消费方（当前 = `assistant-local-model` + `cmd/local_model/` + `src/features/local_model/**`） | 见 [I93d](./I93d-local-model-storage-spec.md) §7 / §9：读 `custom_root::state()`、三套静态条目集、`root_path(Custom)`、设置页三档单选 | 消费方 |

**依赖边**：`assistant-config` 已是被广泛依赖的基础 crate（`ExtStore` 就在其中），本文**不新增**任何 `Cargo.toml` 依赖边，也不新增主 app 注入点；消费方（`assistant-local-model` 已因 `LocalModelConf` 依赖 `assistant-config`）直接调 `custom_root` 模块。

**不得**改动：`src-tauri/src/app_dirs/roots.rs` 的 `resolve()` 签名与失败面（`AppDirs` 不加字段）、`src-tauri/src/boot/build/tools.rs`（沙箱候选路径按 core 条目枚举，`Custom` 无 core 条目）、`src-tauri/tauri.conf.json` 的 `assetProtocol.scope`（自选根不经 asset 协议暴露）、`OPTIONAL_SEGMENTS`（自选根不新增任何首段）。

**与 I93a 的合入顺序**：两篇都改 `RootScope` 与 `walk.rs`，`Portable` 臂（I93a `C3`–`C9`）与本篇 `C2`–`C8` 落在同一批穷尽匹配里；先落地 I93a 再叠加本篇，两篇各自只加自己的臂，互不覆盖。

---

## 9 不变量

编号从 `INV27` 起：`INV19` 已被 I93 §14 的「注册表是通用装配点」占用，`INV20`–`INV23` 已被 I93 §14 的聊天接入四条占用（身份唯一真源、不编造能力事实、不写 `providers` 表、特性 crate 零新增依赖），`INV26` 是本次新增的推理方式条目。存储域其它不变量见 I93d §8；I97 的 `INV30`–`INV35` 是那篇自有的编号段，与本段数字重合但互不相干（引用必须带文档前缀）。

| 编号 | 不变量 | 检查方式 |
|---|---|---|
| `INV27` | **声明单源**：自选根路径只存在于 `ext-app-root.json` 的 `customRoot`；标记文件、`assistant.db`、任何配置组、`AppDirs` 都不承载它；消费方不持有第二份 | `git grep customRoot` 只命中 `custom_root.rs` 与 DTO / 测试；`git grep app-root` 不含消费方手工拼路径 |
| `INV28` | **写入单次原子**：声明是单次 `ExtStore::set`（成功 = 整份替换，失败 = 盘上仍是旧值），清除是单次 `delete`（失败如实报 `ioError`）；不存在「先清后写」的多步序列，也不存在半写文件 | `custom_root.rs` 单测（写失败注入后 `state()` 仍为旧值）+ 代码审查（`declare` 内只有一次 `set`） |
| `INV29` | **自选根是受管根**：参与盘点、进 `totals.custom`、可声明分区条目；同时**不**产生 core 条目、不进 `MANAGED_ROOTS` / `OPTIONAL_SEGMENTS`、不进 `AppDirs`、不进 asset 协议；`set_storage_custom_root` 拒绝等于任一既有基根的路径（`invalidRoot(equalsBaseRoot)`） | `storage_inventory` 断言 `totals.custom` 有值；`cmd/storage/custom_root.rs` 负例（选成 `<本地基根>` → `equalsBaseRoot`）；`git diff` 不含 `registry.rs` 的 `MANAGED_ROOTS` 新条目 |
| `INV30` | **路径缺失不伪造**：`state() = Missing` 时声明保留、路径原样、不自动建目录、不回退任何基根、不注册分区块、`totals.custom = null`；消费方据此返回「根不可用」而不是「未选择」 | `custom_root.rs` 单测（目录存在 / 被删 / 被换成文件三种）；`state()` 返回三态而非 `Option` |
| `INV31` | **声明读取不经过 `ConfGroup` 落点**：`custom_root.rs` 只用 `ExtStore::for_default_dir()`（其内部只走 `json_config::get_conf_dir()`，固定配置基根）构造 `ExtStore`，**不得**手工拼路径、**不得**调用任何 `ConfGroup::get_conf_dir()`；读声明的链上不存在任何回指消费方位置策略的调用 | 代码审查 + `custom_root.rs` 的 `use` 列表不含任何 `ConfGroup` 实现；`state()` 在「仅声明存在」时单测不 panic（`OnceLock` 重入会死锁） |
| `INV32` | **自述范围封闭**：`scope_roots()` 只接受非 core `scope`（当前仅 `Custom`），core `scope` 的自述一律丢弃 + warn；`register()` 拒绝「条目 `scope` 为非 core、但分区未自述该 `scope` 根」的分区；每个被条目使用的非 core `scope` 必须有且只有一个自述根 | 单测（分区 `root_path(Data)` 返回 `Some` → `scope_roots()` 不含 `Data` 且 warn；条目 `scope = Custom` 而 `root_path(Custom)` 恒 `None` → `register()` 返回 `Err`）+ 代码审查 `scope_roots()` 的过滤分支 |

---

## 10 验收

### 10.1 单元

| 对象 | 断言 |
|---|---|
| `custom_root.rs` | 合法 `{"customRoot": "<abs>"}` → `Ok(path)`；缺字段 / 非字符串 / 空串 / 相对路径 → `NotDeclared` + 一行 warn；文件损坏 → `NotDeclared`（不 panic、不写回）；目录被删 → `Missing(path)`；`declare` 后 `state()` 与 `declared()` 一致；`clear` 后 `NotDeclared`；`use` 列表不含 `ConfGroup`（`INV31`）；`declare` 只调一次 `set`（`INV28`） |
| `cmd/storage/custom_root.rs` | `set(Some("<相对路径>"))` → `invalidRoot(notAbsolute)`；`set(Some("<不存在>"))` / `set(Some("<文件>"))` → `invalidRoot(notDirectory)`；`set(Some("<本地基根>"))` → `invalidRoot(equalsBaseRoot)`；`set(Some(<合法临时目录>))` → 回读 `path` 为 canonical 原文、`missing = false`；`set(None)` → 回读 `null`；`get` 未声明 → `null`；`open_dir` 未声明 / 目录不存在 → `Ok(false)` |
| `section.rs` | `root_path` 默认 `None`；两个分区自述同一 `scope` → `scope_roots()` 只取先注册者并 warn；分区 `root_path(Data)` 返回 `Some` → `scope_roots()` 不含 `Data` 且 warn（`INV32`）；条目 `scope = Custom` 而 `root_path(Custom)` 恒 `None` → `register()` 返回 `Err`（`INV32`） |
| `walk.rs` | `roots` 为空时节点与合计逐字节不变（关闭态等价性）；含 `Custom` 根时出现 `scope: custom` 节点；`roots` 有 `Custom` 但清单无 `custom` 条目时不产出节点；`custom` 树截断时 `totals_partial` 置位；`roots` 缺该 `scope` 的根时不 panic、不伪造空树 |
| `cache.rs` | 无 `Custom` 树时 `totals.custom = null`，且顶层 `scanBytes` / `scanCount` / `residualBytes` / `residualCount` 与只有 `data` + `local` 时**逐字节相同**（不因 `null` 被拖成 `null`）；有 `Custom` 树时顶层四项 = 三路之和 |
| DTO | `StorageCustomRootDto` 两字段齐全、`missing` 与 `is_dir()` 一致；`StorageCustomRootInputDto` 的 `deny_unknown_fields` 生效；`StorageLayerDto` 五值进契约快照 |

### 10.2 手工

| 场景 | 预期 |
|---|---|
| 存储页选一个 D 盘目录作自选根 | 提交后卡片显示该路径、无「缺失」提示；`ext-app-root.json` 出现在 `config/extensions/`；**没有任何分区块因此出现**（无消费方自述 → 无树） |
| 关掉所有消费方特性 → 重启 | `totals.custom = null`、存储页无 `custom` 层合计行；声明与自选根里的数据原样留在盘上；重开特性后恢复 |
| 已声明自选根 → 删掉该目录 → 重启 | `get_storage_custom_root` 返回 `missing = true`、路径保留；`totals.custom = null`；插回盘并重启后恢复，无需重新选择 |
| 选成 `<本地基根>` 或 `<exe 目录>/data` | `invalidRoot`（`detail = equalsBaseRoot`），声明不变（仍是旧值） |
| 选成某个会话中打开的外部根（或其后代） | 允许（§5 不做会话内判定）；该外部根在本次会话内仍是只读引用，数据写入只发生在受管落点 |
| 清除自选根 | 卡片回到「未选择」；条目文件消失；消费方若把该根当作生效根，则重启后回到「无位置」表现（不回退任何基根）；盘上的分区子树原样保留、无提示（§6.2） |
| 选一个有用户自己文件的目录作自选根 | 用户原有文件不受影响；应用只在 `<custom>/<分区首段>/` 内写入；目录里**不出现**任何标记 / 足迹文件（`X26`） |
| 消费方清空自己的数据（L1）后 | `<custom>/<分区首段>/` 可能残留空目录；`<custom>/` 本身与声明原样保留，任何一方都不删除根目录（`X27`） |
| 声明文件被手改坏（非 JSON） | 应用正常启动；`get` 返回 `null`；重选一次即覆盖 |
| 三个基根都不存在（全新机器）+ 未声明自选根 | 存储页照常打开；`custom` 层不出现；不产生任何默认自选路径 |

---

## 11 不做（`X`）

| 编号 | 不做 | 理由 |
|---|---|---|
| `X20` | 多个自选根并存 / 轮换 | 单条目单字段最简；多根要一套「当前选中」的第二真源与切换迁移语义（`OQ1`） |
| `X21` | 在自选根下由 core 规定目录结构 | core 不认识分区首段（I93 N20）；结构由消费方自述 |
| `X22` | 把自选根写进标记文件或配置组 | 标记的语义是「存在即声明」，承载路径会让手改 / 迁移变成新的解析面；配置组落点依赖被选根，会重新引入循环 |
| `X23` | 自选根参与 asset 协议 / 沙箱可读面 | 数据不经 webview 读取（I93a `X4` 同款） |
| `X24` | 自动探测非系统盘并预选 | 猜盘会把用户数据写到意料之外的位置（I93a `X6`） |
| `X25` | 路径缺失时自动回退到任一基根 | 违反「无默认回退」（I93d §1）；静默回退会让数据落到用户没选的盘 |
| `X26` | 在自选根目录内写「受管」标记 / 足迹文件 | 声明必须在根不可用时仍可读（写进目录则盘拔后消失，`Missing` 永远报不出）；选择动作不能写用户已有目录；目录内第二份路径即第二真源（`INV27`）；见 §2.5 |
| `X27` | 任何一方删除自选根目录本身 | 整个根无所有者：分区集合运行期才确定，无人能证明「别人的都清完了」；目录里可能有用户自己的内容；最终处置归用户（§6.2） |
| `X28` | 把工作区（I38h-workspace-spec，已归档）当作 `RootScope` 的一个值 | 工作区是一会话一个根，`scope` 是一 `scope` 一棵树；其数据无回收权，混入 `totals` 会让合计退化为不可行动的统计（§1.1） |

---

## 12 待决（`OQ`）

| 编号 | 待决 | 影响 | 关闭方式 |
|---|---|---|---|
| `OQ1` | 是否需要多自选根（`customRoots[]` + 当前选中） | 条目形态从单字段变数组，`ExtStore` 单条目仍够用（≤ 64 KiB），但「当前选中」成为新的状态位 | 等出现「同一用户在两块盘之间轮换」的真实诉求再评估 |
| `OQ2` | 自选根所在盘热插拔后是否允许免重启重新解析 | 消费方的 `OnceLock` 语义（重启生效）与「插盘即用」冲突 | 与消费方一致：重启生效；若改为可重解析，需先推翻消费方的缓存理由（I93d §1 约束 3）与 I93 `D16` |
| `OQ3` | 自选根与工作区（I38h-workspace-spec，已归档）的路径包含关系是否需要拒绝 | 工作区 ⊂ 自选根时，工具可在边界内写入 `<custom>/<分区首段>/`，绕过「分区首段之外不许写」；自选根 ⊂ 工作区时，工具可删改应用数据。§5 只做持久可判的 `equalsBaseRoot` | 落点在**工作区绑定侧**（此时自选根为 1 个确定值，校验完备）；需由承接该域的新规格引入，本文不改动归档文档 |

---

## 13 交叉引用

| 主题 | 文档 |
|---|---|
| 受管基根范式、「按 scope 建树」 | [I93a-app-dir-managed-base-pre-spec](./I93a-app-dir-managed-base-pre-spec.md) |
| 扩展配置存储（`ExtStore` 与启动期点查豁免） | [I27-ext-data-store-spec](./I27-ext-data-store-spec.md) |
| 外部目录分类、策略档（`RootProfile`）与共享层（`validate_root` / `probe_openable_dir`） | [I97-external-dir-spec](./I97-external-dir-spec.md) |
| 不受管根（只读引用）的本地模型特化 | [I93c-unmanaged-root-pre-spec](./I93c-unmanaged-root-pre-spec.md) |
| 工作区根目录（会话绑定、边界语义、目录簿） | I38h-workspace-spec（已归档） |
| 当前唯一消费方：本地模型存储（三档优先级、目录布局、分区、命令） | [I93d-local-model-storage-spec](./I93d-local-model-storage-spec.md) |
| 磁盘可用空间事实 | [I93b-disk-free-space-pre-spec](./I93b-disk-free-space-pre-spec.md) |
| 主规格（引擎、命令装配、前端、门禁） | [I93-local-model-embedded-spec](./I93-local-model-embedded-spec.md) |
| 文档命名与编号 | [doc-naming-spec](./doc-naming-spec.md) |
| 拆分判据 | [CODE-SPLIT-PRINCIPLE](../principle/CODE-SPLIT-PRINCIPLE.md) |