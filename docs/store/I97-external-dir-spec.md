# I97 — 外部目录（分类与通用契约）

| 项 | 值 |
|---|---|
| 状态 | 设计规格（待实施） |
| 日期 | 2026-12-03 |
| 类型 | 目录模型通用规格：**外部目录**的分类谱系、策略档（`RootProfile`）、共享层（`external_dir`）与各消费方接入契约 |
| 依据 | [I93a-app-dir-managed-base-pre-spec](./I93a-app-dir-managed-base-pre-spec.md)（受管基根范式，本文是它的空间补集）、[doc-naming-spec](./doc-naming-spec.md)、[CODE-SPLIT-PRINCIPLE](../principle/CODE-SPLIT-PRINCIPLE.md) |
| 关联 | [I93c-unmanaged-root-pre-spec](./I93c-unmanaged-root-pre-spec.md)（消费方：本地模型只读引用）、[I93e-custom-root-spec](./I93e-custom-root-spec.md)（消费方：自选根）、I38h-workspace-spec（已归档，消费方：工作区）、`src-tauri/src/tool_setup.rs`（路径校验既有实现）、`src-tauri/src/cmd/workspace.rs`（失效探测与开目录复检的既有实现）、`src/chat/core/workspaceDisplay.ts`（显示剥离唯一实现） |
| 一句话 | 定义「**外部目录**」= 不在 `AppDirs` 基根子树内、由用户显式选定的绝对路径目录；按**空间 × 权属**两个正交维度分成四种实例，用一个运行期**策略档**回答「这个实例允许应用做什么」，并把三份重复实现收敛为共享层。 |

**文档性质**：设计规格。本文只定分类、判据、策略档与共享层契约，不记进度。实施顺序见 §7，验收见 §9。

**编号约定**：`T1–T8` 术语、`P1–P6` 分类判据、`S1–S4` 策略档、`J1–J9` 通用判据、`C0–C1` 代码改动、`V1–V6` 验收、`INV30–INV35` 不变量、`X30–X35` 不做、`OQ4–OQ5` 待决、`K1–K4` 风险。跨文档引用一律带文档前缀（`I93c J2`、`I93e §1`），裸写 `§` 指本文。

本文中的「必须 / 禁止」为可验收约束；「应当」为默认做法。

---

## 0 术语与范围

| 编号 | 术语 | 定义 | 禁止 |
|---|---|---|---|
| T1 | **外部目录** | 不在任何 `AppDirs` 基根子树内、由用户**显式选定**的绝对路径目录。**空间词**，只回答「在哪」，不含权属断言 | 不得用「外部目录」单独暗示「不受管」——权属必须显式写出（`P1`） |
| T2 | **外部根** | 外部目录的一种**关系**称谓：应用对它持有某种引用或所有权关系（只读引用 / 可写边界 / 受管基根） | 不把「外部根」当同义词用；不同关系对应不同策略档（`S1`） |
| T3 | **形态（form）** | 外部目录的**实例**：不受管根、工作区、自选根。形态由「谁拥有内容」决定 | 形态不是 `StorageInventoryClass` 的成员（`P6`） |
| T4 | **策略档（`RootProfile`）** | 描述一个运行期外部目录实例**允许应用做什么**的封闭枚举：`ManagedBase(RootScope)` / `Workspace` / `UnmanagedRef`（§2） | 不是第二张 `ManagedRoot` 常量表；`ManagedRoot` 描述固定路径，策略档描述运行期实例 |
| T5 | **共享层（`external_dir`）** | `src-tauri/src/external_dir/`，只承载两项通用能力：路径校验（含原因码）与开目录前复检（§4） | 不承载特性知识、不承载扫描、不承载登记 |
| T6 | **原因码** | 校验失败时返回的封闭枚举：`notAbsolute` / `notDirectory` / `unreadable` | 不用字符串拼接错误信息 |
| T7 | **生命周期档** | 外部目录关系的三种存续方式：会话内引用 / 跨会话绑定 / 应用级声明（§5） | 不把「登记」「持久化」当同义词；三种落点与失败面完全不同 |
| T8 | **观测等级** | 一个外部目录在盘点体系里的可见程度：不观测 / 仅合计 / 条目行 + 盘点 + 合计 + 回收（§1.4） | 不假设「被观测」必然等于「出现在存储页」 |

**范围**：分类（§1）、策略档（§2）、通用判据（§3）、共享层（§4）、生命周期档（§5）、消费方接入契约（§6）、改动清单（§7）、不变量（§8）、验收（§9）、不做（§10）、待决（§11）。

**不在范围**：受管基根的定义与盘点范式（I93a）、各形态的业务细节（I93c 只读引用、I93e 自选根、I38h-workspace-spec 已归档）、位置选择与目录布局（I93d）、余量事实（I93b）。

---

## 1 分类

### 1.1 两个正交维度

外部目录的分类**不是**按名字，而是按两个互不推导的维度：

| 维度 | 取值 | 判据 |
|---|---|---|
| **A 空间** | 基根内 / 基根外 | 路径是否落在 `AppDirs::data()` / `local()` / `config()` 的子树内 |
| **B 权属** | 受管 / 非受管 | 应用是否拥有内容、可声明条目、可盘点、可回收 |

两者**正交**，四种组合里三种已存在：

| | 权属：受管 | 权属：非受管 |
|---|---|---|
| **空间：基根内** | core 14 条目、vault 分区（I93a） | 空集（应用不会在自家基根里放非受管数据） |
| **空间：基根外** | **自选根**（I93e） | 不受管根（I93c）、工作区（I38h-workspace-spec，已归档） |

**关键事实**：`(基根外, 受管)` 非空，正是自选根。因此**任何以「外部」为名的分类，都必然把自选根错误地划进「非受管」**——这是本文只用「空间 × 权属」两轴、不用「是不是外部」一轴的直接原因（`P1`）。

### 1.2 三种形态

| 维度 | 不受管根（I93c） | 工作区（I38h，已归档） | 自选根（I93e） |
|---|---|---|---|
| 内容归属 | 用户 | 用户 | **应用** |
| 应用写入 | 零写入（`I93c J2`） | 仅 `.assistant/permissions.json` | 分区首段子树内全权 |
| 应用读取范围 | 只读会话内引用 | 工具在边界内任意读写 | 只写自己自述的首段子树 |
| 盘点 / `totals` | 不盘点（`I93c J5`） | 不盘点 | 参与盘点、进 `totals.custom` |
| 数量 | 会话内 N 个 | 每会话 1 个（全局 N 个） | 应用级 1 个 |
| 声明落点 | 不落盘（`I93c J7`） | `conversations.workspace_root` + 目录簿 | `ext-app-root.json` |
| 处置数据 | 从不 | 只解绑，不处置 | 条目级 `reclaim`，不处置目录（`I93e §6.2`） |
| 策略档 | `UnmanagedRef` | `Workspace` | `ManagedBase(Custom)` |

三者**共享同一路径原语**（§3 `J2`：绝对 → `canonicalize` → `is_dir` → 非空），差别只在策略档。共享原语不需要第二套实现：`validate_workspace_root` 是唯一 `canonicalize`（§4.3）。

### 1.3 为什么是「档」而不是「类」

| 方案 | 问题 |
|---|---|
| 新增一个「外部目录」类，把三种形态作为成员 | 类别名是空间词，成员权属相反（`P1`）；且 `StorageInventoryClassDto` 的定义域是「受管根内首层节点」，外部目录不产生节点，无从分类（`P6`） |
| 新增 `RootScope` 值承载工作区 | 一 `scope` 一棵树 vs 一会话一个根；`totals` 口径污染；条目自述无意义（`I93e X28`） |
| **策略档：运行期实例的封闭枚举** | 数量运行期 N 个、身份是用户路径、生命周期各异，只有「允许做什么」可以被封闭枚举描述（§2） |

### 1.4 观测等级

`StorageInventoryClassDto` 的五个值（`declared` / `unregistered` / `ignored` / `companion` / `optionalNotMounted`）只对**受管根内的首层节点**成立。外部目录分三档：

| 观测等级 | 实例 | 条目行 | 盘点视图 | `totals` | 可回收 |
|---|---|---|---|---|---|
| 不观测 | 不受管根、工作区 | ❌ | ❌ | ❌ | ❌ |
| 仅合计（本表之外的特殊情形，未实现） | — | ❌ | ✅ | ✅ | ❌ |
| 完整观测 | 自选根（`ManagedBase(Custom)`） | ✅ | ✅ | ✅ | ✅ |

**「仅合计」这一档在现有体系里不存在**（`I93a T3` 把观测面定义为「条目行 / 盘点节点 / `scope` 合计」三处呈现，三处至少命中一处才算被观测）。若将来需要「被观测但不出现在存储页」，必须同时修订 `I93a T3`，不在本文范围（`OQ4`）。

---

## 2 策略档（`RootProfile`）

### 2.1 枚举

```rust
// 落点：与 RootScope 同模块，保证「谁可以成为 scope」只有一处判断
pub enum RootProfile {
    ManagedBase(RootScope),   // Data / Local / Config / Portable / Custom
    Workspace,                // 会话绑定，可写边界
    UnmanagedRef,             // 会话内只读引用
}
```

三条构造规则：

| # | 规则 |
|---|---|
| `S1` | 策略档由**关系**产生，不由路径产生：同一路径在不同关系下是不同档（例如同一目录既可作为工作区，也可作为自选根，但二者不能同时成立） |
| `S2` | `RootScope` 只能经 `ManagedBase(_)` 取得；`Workspace` / `UnmanagedRef` **在类型上拿不到** `scope`（把 `I93e X28` 从文档禁令变成编译约束） |
| `S3` | 策略档**不进 wire**：DTO 不携带档位，前端从具体命令上下文区分形态；档位是 Rust 侧装配参数 |

### 2.2 七个问题

| 方法 | 返回值 | `ManagedBase` | `Workspace` | `UnmanagedRef` |
|---|---|---|---|---|
| `writable()` | `Writable` | `SectionSubtree` | `PermissionsOnly` | `None` |
| `inventoried()` | `bool` | `true` | `false` | `false` |
| `persisted()` | `Persistence` | `ExtStore` | `ConversationBinding` | `None` |
| `disposable()` | `Disposal` | `EntryReclaim` | `Unbind` | `None` |
| `cardinality()` | `Cardinality` | `AppWide1` | `PerConversation1` | `PerSessionN` |
| `scope()` | `Option<RootScope>` | `Some(_)` | `None` | `None` |
| `validate(raw)` | `Result<PathBuf, RootReason>` | 全部委托 §4.1 | 同 | 同 |

**三个封闭枚举的含义**：

| 枚举 | 值 | 含义 |
|---|---|---|
| `Writable` | `None` / `PermissionsOnly` / `SectionSubtree` | 零写入 / 只允许写 `.assistant/permissions.json` / 只允许写自己自述的首段子树 |
| `Persistence` | `None` / `ConversationBinding` / `ExtStore` | 不落盘 / 会话行 + 目录簿 / 应用级声明条目 |
| `Disposal` | `None` / `Unbind` / `EntryReclaim` | 从不处置 / 只解绑不删文件 / 条目级回收 |

### 2.3 编译期收益

| 收益 | 落点 |
|---|---|
| `scope()` 返回 `Option<RootScope>` | 工作区 / 不受管根拿不到 `scope`，`I93e X28` 从「文档禁令」变成「写不出来」 |
| `writable()` 是封闭枚举 | `I93c J2`（零写入）可下沉到签名：`Writable::None` 的实例传不进写函数 |
| `inventoried()` 显式返回 `false` | 取代「缺席」式约束——`scope_roots()` 的输入来自这里，而不是「碰巧没加进枚举」 |

### 2.4 与 `ManagedRoot` 的分工

| | `ManagedRoot`（I93a） | `RootProfile`（本文） |
|---|---|---|
| 描述对象 | 编译期固定的 14 条 core 条目 | 运行期任意一个外部目录实例 |
| 数量 | `const` 数组 | 运行期 N 个 |
| 身份 | `&'static str` | 用户选定路径 |
| 回答 | 「**这个固定路径**该怎么量」 | 「**这个运行期实例**允许我做什么」 |

两者**不是**同一层的两套表：`ManagedRoot` 是条目登记，`RootProfile` 是准入策略。硬把外部目录塞进 `ManagedRoot` 的 `const` 表，等于要求「数量在编译期固定」，与用户选择矛盾。

---

## 3 通用判据

| # | 判据 | 理由 |
|---|---|---|
| `J1` | 外部目录只能由用户在**当前会话**显式选择；不得从配置、推断或既有记录中自动产生 | 关系必须由用户当场授权 |
| `J2` | 校验链固定为：绝对路径 → `canonicalize` → `is_dir` → 非空；失败返回 §4.1 原因码 | 三形态共用同一原语；判据不一致会产生「工作区能选、自选根不能选」的分裂 |
| `J3` | 不自动探测、不预选、不猜测「哪块盘更合适」 | 猜盘会把用户数据写到意料之外的位置 |
| `J4` | **禁止**为标识「受管」而在用户目录内写标记 / 足迹文件 | 见 `I93e X26`：声明必须在根不可用时仍可读；选择动作不得写用户已有目录；目录内第二份路径即第二真源 |
| `J5` | 存储值一律是 `canonicalize` 的**原样快照**，不做大小写折叠、不做二次规范化 | 折叠会产生「同一目录两种写法」的分裂；去重只做字符串相等 |
| `J6` | 列举默认**不递归**、不跟随软链；需要递归必须是显式契约 | 耗时上界与目录逃逸 |
| `J7` | 解除关系只丢弃引用 / 只删行，**不删文件**；UI 文案必须写明 | 「我们从不碰你的目录」是外部目录能力的存在前提 |
| `J8` | 显示剥离（去 `\\?\` 前缀）只在前端一处实现（`stripVerbatimPrefix`）；Rust 侧不造第二个消费者 | 两侧各做一份必然漂移 |
| `J9` | 失效探测的归属由**生命周期档**决定：只有「跨会话持久列表」需要探测循环；会话内列表不存在「失效行」 | 见 §5 |

---

## 4 共享层（`external_dir`）

### 4.1 `validate_root`

```rust
pub fn validate_root(raw: &str) -> Result<PathBuf, RootReason>;
```

| 项 | 规则 |
|---|---|
| 终裁 | 必须调用 `tool_setup::validate_workspace_root`；`canonicalize` 全仓只有这一处（`INV31`） |
| 增量 | 只把「失败」细化为原因码（`notAbsolute` / `notDirectory` / `unreadable`），不改变判定结果 |
| 输入 | 原串（前端选择器给出的形态）；不做预处理 |
| 输出 | canonical `PathBuf`（调用方据此落存储值） |

### 4.2 `open_dir_guarded`

```rust
pub fn open_dir_guarded(path: &Path) -> Result<bool, io::Error>;
```

| 项 | 规则 |
|---|---|
| 先复检 | 打开前先 `is_dir()`；目标不是目录 → `Ok(false)`，不抛系统错误 |
| 后打开 | 复检通过才走 OS 打开（Windows `ShellExecute`） |
| 为什么提取 | 平台上**已有两处重复实现**（`cmd/storage/open_dir.rs::probe_openable` 与 `cmd/workspace.rs` 内联 `open_path`）；提取是消除既有重复，不是为新消费方造接口 |
| 接入 | `I93c C0b`：`open_workspace_dir` 改调本函数；`I93d` 的 `local_model_open_dir` 同 |

### 4.3 唯一实现三处

| 能力 | 唯一落点 | 禁止 |
|---|---|---|
| 路径校验 + `canonicalize` | `tool_setup::validate_workspace_root`（共享层包原因码） | 任何模块自己 `canonicalize` |
| 显示剥离 | 前端 `stripVerbatimPrefix` | Rust 侧 `strip_verbatim_prefix` 无生产消费者（`I93c N7`） |
| 开目录前复检 | `external_dir::open_dir_guarded` | 任何模块内联 `is_dir()` + 打开 |

### 4.4 不共享的能力

| 能力 | 归属 | 理由 |
|---|---|---|
| 失效探测循环 | 工作区私有 `probe_missing`（`PROBE_BUDGET = 500 ms`） | 只有「跨会话持久列表」需要；外部只读根无持久列表（`J9`） |
| 登记行 CRUD | 各消费方自己的落点（目录簿 / `ExtStore`） | 三种生命周期档的落点与失败面完全不同（§5） |
| 首层扫描 | 消费方（`*.gguf` 过滤与 `id` 规则是模型知识） | 过滤谓词含特性语义 |
| 独立共享 crate | **不做**（`X33`） | 须先下沉 `validate_workspace_root`，波及既有调用方；接口已是纯函数 |

---

## 5 生命周期档

| 档 | 落点 | 解除方式 | 失败面 |
|---|---|---|---|
| 会话内引用 | 前端 store（`openedRoots`），进程退出即空 | 从列表移除，不删文件 | 重启后列表为空（已知取舍） |
| 跨会话绑定 | `conversations.workspace_root` + 目录簿表 | 删行，不碰文件 | 目录被外部删除 → `missing` 标记 |
| 应用级声明 | `ExtStore` 已知单条目（`ext-app-root.json`） | 删条目 | 声明损坏 → 按未声明处理（不阻塞启动） |

三条规则：

| # | 规则 |
|---|---|
| `P4` | 生命周期档一旦确定，**不得**中途升级：会话内列表不得「顺手持久化」为第二真源（`I93c X5`） |
| `P5` | 应用级声明**只有 core 可删**；消费方切换自己的档位不得删除它（`I93e S10`） |
| `P6` | 持久档必须处理「损坏」：解析失败按未声明处理并 warn，不得让启动失败、不得覆盖用户文件 |

---

## 6 消费方接入契约

| 消费方 | 策略档 | 允许 | 禁止 | 细节 |
|---|---|---|---|---|
| 不受管根（I93c） | `UnmanagedRef` | 只读首层、就地使用 | 写入 / 声明条目 / 盘点 / 持久化 | `I93c §2 / §3` |
| 工作区（I38h，已归档） | `Workspace` | 工具在边界内读写；写 `.assistant/permissions.json` | 盘点 / 回收 / 处置 | 归档文档 |
| 自选根（I93e） | `ManagedBase(Custom)` | 声明条目、参与盘点、条目级回收 | core 条目 / `AppDirs` 字段 / 目录内标记 | `I93e §2 / §3` |
| 未来消费方 | 新增枚举值前必须回答 §2.2 七问 | — | 不得复用 `ManagedBase` 之外的值来获得 `scope` | 本文 §2.1 |

**接入步骤**（新消费方照此执行）：

1. 先判**权属**（受管 / 非受管），再判**空间**（基根内 / 外）——顺序不能反，否则会被「外部」这个词误导（`P1`）；
2. 选策略档；若现有三值都不匹配，新增枚举值并补齐七问，**不得**用 `Option` 字段打补丁；
3. 路径校验与开目录一律经共享层（§4）；
4. 生命周期档按 §5 三选一，并写明失败面。

---

## 7 代码改动清单

| # | 文件 | 改动 | 类型 |
|---|---|---|---|
| `C0` | `src-tauri/src/external_dir/mod.rs` + `lib.rs` | 新增 `validate_root`（返回原因码，终裁调 `validate_workspace_root`）、`open_dir_guarded`（先 `is_dir()` 复检再开）；**不含** `probe_missing` | 新模块（core） |
| `C1` | `src-tauri/src/cmd/workspace.rs` | `open_workspace_dir` 的开目录改调 `open_dir_guarded`；`probe_missing` 与 `PROBE_BUDGET` **原样保留、不搬移** | 接入 |

`C0` 与 `C1` 分两次提交：先搬移（行为零变化），再接入（工作区切换调用点）。这样「搬移是否改变工作区行为」可被单独回滚。

**策略档（§2）的实施时机**：`RootProfile` 建议与 `I93e C4`（`RootScope::Custom`）**同批**落地——`Custom` 一旦加入，三形态变四形态，此时不建档位，分类只能继续写在文档里。`RootProfile` 本身不改变任何现有行为（纯新增类型 + 调用点传常量），可独立提交。

**不得改动**（`git diff` 必须为空）：`app_dirs/registry.rs`（`CoreEntry` / `OPTIONAL_SEGMENTS`）、`app_dirs/form.rs`（`RootScope` / `path_for`）、`app_dirs/walk.rs` / `cache.rs` / `protocol/storage.rs`（盘点面）、`tool_setup.rs::validate_workspace_root` 签名与语义。

---

## 8 不变量

| # | 不变量 | 验证 |
|---|---|---|
| `INV30` | 外部目录不产生 `StorageEntry`、不进 `SectionRegistry` / `OPTIONAL_SEGMENTS` / `CoreEntry` | 上述文件 `git diff` 为空 |
| `INV31` | `canonicalize` 全仓只有 `validate_workspace_root` 一处 | 代码检索 |
| `INV32` | 开目录前必须 `is_dir()` 复检，且只经 `open_dir_guarded` 一处 | 单测 + 代码检索 |
| `INV33` | 共享层不含特性知识：无 `local-model` / `local-models` / `*.gguf` / `workspace` 字面量，不按特性名分支 | 字符串探针 |
| `INV34` | 只有 `ManagedBase(_)` 能取得 `RootScope`；`Workspace` / `UnmanagedRef` 无 `scope` | 编译期负例（`trybuild`） |
| `INV35` | 策略档不进 wire：DTO 无档位字段 | 契约快照 |

---

## 9 验收

### 9.1 单元

- `external_dir::validate_root`：三分支原因码（相对路径 → `notAbsolute`；文件 → `notDirectory`；不可读 → `unreadable`）；合法目录返回 canonical。
- `external_dir::open_dir_guarded`：消失路径返回 `Ok(false)` 而非抛系统错误；文件路径返回 `Ok(false)`；目录返回 `Ok(true)`。
- `RootProfile`：`Workspace` / `UnmanagedRef` 的 `scope()` 为 `None`（编译期与运行期各一条）；`inventoried()` 对两者恒 `false`。
- 工作区回归：`open_workspace_dir` 切换调用后，`probe_missing` 预算与语义不变。

### 9.2 手工

| 场景 | 期望 |
|---|---|
| 同一目录先作为工作区、后作为自选根 | 两种关系**不能同时成立**；切换时由用户显式解除前一关系 |
| 自选根目录被外部删除 | 声明仍在（`Missing`）；不自动回退、不自动重建目录 |
| 在外部目录内写「受管」标记 | 不存在此类代码路径；`git diff` 无痕迹（`J4`） |
| 关闭外部目录（任一形态） | 盘上文件不变（`J7`） |

---

## 10 不做（`X`）

| # | 不做 | 理由 |
|---|---|---|
| `X30` | 用「外部目录」作为权属断言 | 空间词与权属正交，混用会把自选根错划为非受管（`P1`） |
| `X31` | 为外部目录新增 `StorageInventoryClass` 成员 | 该枚举定义域是受管根内首层节点（`P6`） |
| `X32` | 把工作区 / 不受管根塞进 `RootScope` | 一 `scope` 一棵树 vs 一会话一个根；`totals` 口径污染（`I93e X28`） |
| `X33` | 把共享层独立成 crate | 须先下沉 `validate_workspace_root`，波及既有调用方；接口已是纯函数 |
| `X34` | 在用户目录内写标记文件以标识关系 | `J4` / `I93e X26` |
| `X35` | 用 `Option` 字段给策略档打补丁（如 `writable: Option<bool>`） | 三值以上用封闭枚举；`Option` 会让「未设置」与「不允许」混淆 |

---

## 11 待决（`OQ`）

| # | 待决 | 现状与默认 |
|---|---|---|
| `OQ4` | 是否需要「仅合计」观测档（计入 `totals`、不出现在存储页） | 默认**不需要**：现有观测面定义为三处呈现（`I93a T3`），新增第四通道须同时修订 I93a；且混入用户数据会让 `totals` 退化为不可行动的统计 |
| `OQ5` | 工作区与自选根的路径包含关系是否需要拒绝 | 落点在**工作区绑定侧**（此时自选根为 1 个确定值，校验完备）；需由承接该域的新规格引入（`I93e OQ3`） |

---

## 12 风险

| # | 风险 | 缓解 |
|---|---|---|
| `K1` | 读者把「外部目录」理解为「不受管」 | `T1` 的「禁止」列 + `P1` 显式写出权属 |
| `K2` | 策略档被当成第二张登记表 | `§2.4` 的分工表 + `X35` |
| `K3` | 新消费方跳过共享层自己实现校验 | `INV31` / `INV32` 代码检索门禁 |
| `K4` | 「仅合计」档被临时加入而不修订 I93a | `OQ4` 记录为待决，不默认实现 |

---

## 13 交叉引用

| 主题 | 文档 |
|---|---|
| 受管基根范式、`ManagedRoot`、观测面定义 | [I93a-app-dir-managed-base-pre-spec](./I93a-app-dir-managed-base-pre-spec.md) |
| 消费方：本地模型外部目录只读引用 | [I93c-unmanaged-root-pre-spec](./I93c-unmanaged-root-pre-spec.md) |
| 消费方：自选根（第五基根） | [I93e-custom-root-spec](./I93e-custom-root-spec.md) |
| 消费方：工作区根目录（会话绑定、边界语义、目录簿） | I38h-workspace-spec（已归档） |
| 本地模型存储（三档位置、目录布局、分区） | [I93d-local-model-storage-spec](./I93d-local-model-storage-spec.md) |
| 磁盘可用空间事实 | [I93b-disk-free-space-pre-spec](./I93b-disk-free-space-pre-spec.md) |
| 文档命名与编号 | [doc-naming-spec](./doc-naming-spec.md) |
| 拆分判据 | [CODE-SPLIT-PRINCIPLE](../principle/CODE-SPLIT-PRINCIPLE.md) |