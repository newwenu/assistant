# I98 — 协议 crate 分区隔离与中性格式规格

> 编号前缀约定：`X` 非目标、`N` 现状取证、`Z` 分区判据、`V` 可见性规则、`ZG` 闸门规则、`M` / `P` / `S` / `U` 格式条目、`D` 磁盘归属判据、`W` 直用白名单、`R` 风险。
> 上游约束（只引用不复述）：`docs/store/crate-architecture.md`（crate 依赖图）、`docs/principle/CODE-SPLIT-PRINCIPLE.md`（拆分原则）、项目规则「类型安全规范」（DTO 契约、`contract:gen` 流程）。
> 相邻文档：`docs/store/I92-frontend-layer-boundary-spec.md`（前端分层，与本规格无重叠）。
> 任务清单：[I98-protocol-zone-split-tasklist](./I98-protocol-zone-split-tasklist.md)。

---

## 1 目标与非目标

### 1.1 问题陈述

`assistant-protocol` 名义上是「前后端契约」，实际上已被 8 个域 crate 加主 app 共 9 个消费者依赖，同时承担三种互不兼容的职责：

1. **TS 契约源**：`#[derive(TS)]` 类型经 `npm run contract:gen` 产出 `src/types/protocol.contract.ts`。
2. **后端共享类型库**：`assistant-serial` / `assistant-clock` / `assistant-resource-probe` 直接把 wire DTO 当运行时类型与平台常量表用。
3. **磁盘 schema 候选**：`ConversationToolConfigDto` 直接是 `tool_config_json` 列的序列化类型，`ContentBlockDto` 与 providers 的 `ContentBlock` 是同形双定义。

三种职责共处一个平铺命名空间（24 个 `pub mod` + 24 条 `pub use *`），没有任何机制阻止任一侧的改动泄漏到另一侧。同时，agent 与 providers 之间缺少一份共同遵守的消息/流格式：该格式目前由 `assistant-providers::types` 私有拥有，导致「格式所有者」与「适配器实现者」耦合在同一个 crate。

### 1.2 一句话形态

把 `assistant-protocol` 拆成 `wire`（TS 契约区）与 `core`（后端中性区）两个物理隔离的子区，用四道可自动校验的闸门锁住边界；在 `core::llm` 定义 agent 与 providers 共同遵守的中性消息/流格式，现有链路经桥接逐步迁移。

### 1.3 非目标（X）

| 编号 | 非目标 | 理由 |
|---|---|---|
| X1 | 不新增 crate | 拆成两个 crate 会带来新的依赖声明与版本同步成本；物理子目录 + 闸门已能实现隔离 |
| X2 | 不改动 `protocol.contract.ts` 的任何一行 | 契约产物零 diff 是本规格的硬约束，任何迁移阶段都必须满足 |
| X3 | 不改动 `assistant-serial` / `assistant-clock` / `assistant-resource-probe` 的域类型 | 这三个 crate 的产出物就是 wire 载荷，为它们造第二套域类型收益低于成本（见 §6.2） |
| X4 | 不重构 providers 的适配器实现（`openai/*`、`anthropic/*`、`gemini/*` 等） | 适配器内部如何拼接请求不在本规格范围 |
| X5 | 不改变 `content` 列的磁盘形态 | `messages.content` 继续存「纯文本或块 JSON 串」，只收敛构造与解析的落点（见 §5.1 M4） |
| X6 | 不在本规格内落地 `core::llm` 的全链路切换 | 切换阶段单独立项，本规格只定义形状与桥接判据（见 §7.4） |
| X7 | 不引入运行时反射、宏代码生成或外部校验工具 | 四道闸门全部是源码文本扫描，零新依赖 |

---

## 2 现状取证（N）

### 2.1 依赖面（N1）

| 消费者 | 使用性质 | 落点 |
|---|---|---|
| `assistant-config` | 单向桥接 | `crates/assistant-config/src/dto_bridge.rs` |
| `assistant-providers` | 单向桥接 + 存储解析借用 wire 子结构 | `crates/assistant-providers/src/dto_bridge.rs`、`src/types/config.rs` |
| `assistant-agent` | 单向桥接 | `crates/assistant-agent/src/dto_bridge.rs` |
| `assistant-tools` | 双向桥接 + TS 导出测试 | `crates/assistant-tools/src/dto_bridge.rs`、`tests/tool_id_bindings.rs` |
| `assistant-storage` | 单向桥接 | `crates/assistant-storage/src/dto_bridge.rs` |
| `assistant-clock` | 运行时类型 | `crates/assistant-clock/src/lib.rs` |
| `assistant-serial` | 运行时类型（状态机语言） | `src/backend.rs`、`src/state.rs`、`src/session.rs`、`src/event.rs`、`src/reader.rs` |
| `assistant-resource-probe` | 运行时类型 + 平台常量表 | `src/classify.rs`、`src/lib.rs` |
| 主 app | wire 输出 + 磁盘 schema | `src/cmd/**`、`src/adapters/**`、`src/boot/**` |

`assistant-i18n` / `crypto` / `orb` / `crash` / `sync` / `vault` / `security` / `orchestrator` 不依赖本 crate。

### 2.2 使用形态（N2）

| 编号 | 形态 | 判据 | 现状结论 |
|---|---|---|---|
| N2-1 | 单向桥接 | crate 内有 `dto_bridge.rs`，只做「域类型 → DTO」 | 健康，占 5 个 crate |
| N2-2 | wire 直用 | crate 的公开函数签名直接返回 / 接受 wire DTO | 允许但需登记（§6.2） |
| N2-3 | wire 当磁盘格式 | wire DTO 是某列 JSON 的序列化类型 | 需按 §6.1 判据裁决 |

N2-3 的具体实例：

| 列 | 序列化类型 | 读写方向 | 处置 |
|---|---|---|---|
| `agent_modes.tool_config_json` | `ConversationToolConfigDto` | 后端写、后端读、前端读写 | 三向同形，按 D1 允许，补 round-trip 锁定测试 |
| `providers.models_json` | `providers::StoredModelEntry`（私有） | 前端写、后端只读 | 单向，按 D2 已正确 |

### 2.3 现有格式的缺陷（N3）

| 编号 | 缺陷 | 证据 |
|---|---|---|
| N3-1 | `content` 双轨 | `ChatMessage.content: String` 存块 JSON 串，`content_blocks: Option<Vec<ContentBlock>>` 是 `#[serde(skip)]` 内存缓存；`blocks_of` 优先缓存、`apply_blocks` 把块序列化写回 `content`。两个真相源靠约定维持一致 |
| N3-2 | 静默降级不可区分 | `parse_content` 返回 `Option`，失败与「本来就是纯文本」同形；`blocks_of` 在 5 处调用点各自兜底 |
| N3-3 | 顺序丢失 | `UnifiedResponse` 把 `text` / `reasoning_content` / `tool_call` 并列为兄弟字段，无先后信息；`unified_response_into_chat_deltas` 固定「先文本后工具」，provider 真实给出「文本 → 工具 → 文本」时第二段文本错序 |
| N3-4 | 三套用量命名 | `UnifiedTokenUsage`（`prompt_token_count`）、`TokenUsage`（`prompt_tokens`）、`TokenUsageDto`，转换点 `unified_usage_to_token_usage` |
| N3-5 | 控制面混入数据面 | `ChatDelta.delta_retry: Option<RetryNotification>` 与内容增量同层；`UnifiedResponse.provider_metadata` / `model_response_replay` 同理 |
| N3-6 | 方言标记泄漏 | `reasoning_content_kind`、`arguments_is_snapshot`、`tool_call_completion` 是 provider 方言，却挂在「统一」类型上 |
| N3-7 | 形状双定义 | `wire::ContentBlockDto`（`protocol.contract.ts` 已导出）与 `providers::types::message::ContentBlock` 同形，靠 `dto_bridge.rs` 手写 `From` 维持 |
| N3-8 | 格式所有权错位 | `ChatMessage` / `ContentBlock` / `ChatDelta` / `UnifiedResponse` 定义在 providers，agent 构造出站消息必须依赖适配器 crate 的格式类型 |

### 2.4 现有校验机制（N4）

`crates/assistant-protocol/tests/protocol_bindings.rs` 已实现双向差集：递归扫描 `src/` 收集 `#[derive(...TS...)]` 的类型名，与手写 `declarations` 列表做 `missing` / `stale` 断言，再拼成单一文件写入 `src/types/protocol.contract.ts`。

三条对迁移至关重要的事实：

1. **扫描函数已递归**（`collect_ts_derived_dto_names` 对子目录递归），搬移到 `src/wire/` 后无需改逻辑即可继续工作。
2. **产物路径是硬编码的单一文件**，与模块路径无关；`Type::decl(&cfg)` 只依赖类型本身，不编码模块路径。
3. 因此 **纯搬移不产生任何契约 diff**，这是 P0 阶段可行的核心论据。

现有机制的三处事实：

1. `tests/no_internal_deps.rs` 已实现 I62 §6 的三道闸：源码零 `assistant_*` 路径（依赖边断开）、依赖白名单 `serde` / `serde_json` / `ts-rs`、无 `#[ts(export)]`。这三道闸只管「crate 内外边界」，不管「crate 内部两区边界」。
2. `protocol_bindings.rs` 的扫描根是 `src/`，`core` 里误加 `#[derive(TS)]` 会被静默纳入契约产物。
3. 两区之间没有任何方向 / 归属校验：`wire` 引用 `core`、`core` 引用 `wire`、core 类型名混入 wire 命名空间，三者在现状下都不会被任何测试拦下。

---

## 3 分区设计

### 3.1 目录与 `lib.rs`

```
src-tauri/crates/assistant-protocol/src/
  lib.rs
  wire/
    mod.rs            # 仅 pub mod + pub use，不含类型定义
    agent.rs
    agent_mode.rs
    branch.rs
    build_info.rs
    chat/             # 目录模块整体搬迁
      mod.rs
      message.rs
      ...
    clock.rs
    config.rs
    error.rs
    ext_conf.rs
    mascot.rs
    mcp.rs
    orb.rs
    orchestration.rs
    os_tool.rs
    provider.rs
    resource.rs
    screenshot.rs
    serial_debug.rs
    shortcut.rs
    startup.rs
    storage.rs
    theme.rs
    window.rs
    workspace.rs
  core/
    mod.rs            # 仅 pub mod，无 pub use 到根
    llm/
      mod.rs
      message.rs
      part.rs
      stream.rs
      usage.rs
```

`lib.rs` 目标形态：

```
pub mod core;
pub mod wire;

pub use wire::*;

/// Unix **毫秒**时间戳。wire 上为 JSON number，最大可精确表示值为 2^53-1。
pub type Millis = i64;
```

`wire/mod.rs` 承接原 `lib.rs` 的全部 `pub mod` 与 `pub use` 条目。`pub use wire::*` 保证 9 个消费者现有的 `assistant_protocol::XxxDto` 路径全部不变，**零调用点改动**。

命名口径（O1 的结论）：子区名取 `core`，与 `wire` 构成对称对。候选逐一排除的理由 —— `internal` 语义不成立（该区类型跨 crate 公开使用，`pub` 与名字自相矛盾）；`shared` 只描述使用面、不描述职责；`model` 与本仓既有 LLM 词汇（`ModelConfigDto` / `model_catalog` / `StoredModelEntry`）冲突，且 `model::llm` 自相矛盾；`domain` 与本仓拆分原则中「domain = 业务逻辑层」的既有用法冲突；`types` 违反「不按文件类型分组」。`core` 与前端 `src/settings/core/` 同形（特性的非表层实现，内部按子域分组），本仓已有先例，且 `core` / `wire` 在协议语境下是成对术语。

已知代价：`core` 与 sysroot crate 同名。实测遮蔽只发生在 crate 根作用域 —— `lib.rs` 内写 `use core::mem;` 会解析到本子区并报 `E0432 unresolved import`，rustc 直接建议改写为 `::core::mem`，不会静默通过；子模块作用域不受影响（`src/core/llm/message.rs` 内的 `core::` 仍指向 sysroot）。本 crate 非 `no_std`、当前无任何 `core::` 写法，故实际代价限于 `lib.rs` 一处，且失败是响的（编译期报错，而非行为漂移）。若将来确需在根内引用 sysroot，写全 `::core::` 前缀即可。

区边界由**补集**判定：非契约区 = `src/` 下 `wire/` 之外的全部源码（含根 `lib.rs`）。`core/` 只是非契约区的约定落点（V2 要求全路径访问），闸门按补集扫描，因此新增顶层模块会自动落入非契约区，不会出现「既不在 `wire/` 也不在 `core/`」的漏扫空洞。命名是约定，闸门覆盖面不依赖命名 —— 这是本节把两件事分开的原因。

### 3.2 两区判据（Z）

| 编号 | 判据 | 适用区 |
|---|---|---|
| Z1 | 每个 `pub struct` / `pub enum` 的 derive 列表必须含 `TS` | wire |
| Z2 | 类型名必须以 `Dto` 结尾 | wire（`W1` 存量豁免） |
| Z3 | `rename_all` 只允许 `camelCase` 或用于单值枚举的 `snake_case` | wire |
| Z4 | 允许 `deny_unknown_fields`；输入 DTO 的 `Option` 字段必须带 `#[ts(optional = nullable)]` | wire |
| Z5 | 禁止出现 `ts_rs`、`TS`、`camelCase`、`deny_unknown_fields` | core |
| Z6 | 类型名禁止以 `Dto` 结尾 | core |
| Z7 | `core/llm/` 下禁止 `Serialize` / `Deserialize` derive | core/llm |
| Z8 | `wire` 与 `core` 的源码文件不得互相引用（唯一例外：根 `lib.rs` 的 `pub use wire::*`，它是导出而非使用） | 两区之间 |

Z7 的理由：`core::llm` 是纯运行时格式，不落盘、不上线。禁止 serde 让它天然不可能成为契约或磁盘格式，也让「运行时缓存槽」（如图片 `cached_data`）可以以普通字段存在而不需要 `#[serde(skip)]` 这类 wire 语义。持久化形状由 `wire` 与 providers 侧投影负责（§5.1 M4）。

### 3.3 可见性规则（V）

| 编号 | 规则 |
|---|---|
| V1 | `lib.rs` 只 `pub use wire::*`，不 re-export `core` 的任何条目 |
| V2 | 消费者访问 core 必须写全路径 `assistant_protocol::core::llm::X`；不提供根级别名 |
| V3 | `wire/mod.rs` 只做模块声明与 `pub use`，禁止在 `wire/mod.rs` 内定义类型 |
| V4 | `core/mod.rs` 只做模块声明，禁止 `pub use` 到 `core` 根（保持子模块路径显式）；`core/llm/mod.rs` 可用 `pub use` 聚合本区子模块（`pub use message::*;` 等），禁止 re-export `wire` 条目 |

V1 + V2 的组合效果：`wire` 类型是「默认可见」的公共 API，`core` 类型是「必须显式路径」的内部协议。误用 core 类型到 wire 输出时，代码会显得异常（`pub use wire::*` 下突然出现 `core::` 全路径），在 review 阶段即可见。

### 3.4 存量豁免（W1）

Z2 的存量豁免清单，冻结不扩：

| 类型 | 原因 |
|---|---|
| `AttachmentSummary` | 存量无 `Dto` 后缀，改名会波及前端类型名 |
| `ConversationAttachmentSummary` | 同上 |
| `Millis` | 根级纯别名，无序列化属性，两区共用，不参与闸门 |

豁免以常量数组形式内联在闸门测试中（§4.6），不引入外部配置文件。新增类型一律不得进入豁免清单。

---

## 4 防腐化闸门

### 4.1 闸门总表（ZG）

全部实现在现有 `crates/assistant-protocol/tests/no_internal_deps.rs`，**扩展该文件**而非新建：它已实现 I62 §6 的 G1（源码零 `assistant_*` 路径）/ G2（依赖白名单）/ G4（无 `#[ts(export)]`），并已具备递归收集 `src` 下 `.rs` 的 `collect_rs_files`、`src_root`、`relative`、`is_comment_line` 工具函数。新增闸门复用这些工具，避免第二套扫描器与第二套路径约定。

编号取 `ZG`（Zone Guard）前缀，与文件内既有 I62 闸门 `g1` / `g2` / `g4` 区分，防止两个来源的闸门编号混读。

| 编号 | 名称 | 断言 | 失败含义 |
|---|---|---|---|
| ZG1 | 归属闸 | `wire/**/*.rs` 中每个 `pub struct` / `pub enum` 的 derive 含 `TS`；非契约区（`src/` 下 `wire/` 之外的 `.rs`）不含 `ts_rs` / `TS` / `camelCase` / `deny_unknown_fields` / `Dto` 后缀类型名 | 类型被放错区 |
| ZG2 | 登记闭环 | `protocol_bindings.rs` 的扫描根收窄为 `src/wire`；新增断言「非契约区 TS derive 数为 0」 | 非契约区类型被偷渡进契约 |
| ZG3 | 方向闸 | 非契约区（`src/` 去 `wire/`）不含 `crate::wire` / `super::wire` / `use crate::*` / `use super::*`；`wire/**/*.rs` 不含 `crate::core` / `super::core`（新增非契约顶层模块时须同步加入禁用片段常量，未登记的模块名由 ZG4 名字扫描兜底） | 两区反向耦合 |
| ZG4 | 外溢闸 | 收集非契约区全部 `pub struct` / `pub enum` 名，断言 `wire/**/*.rs` 文本中不出现这些名字；且 `wire/mod.rs` 的 `pub use` 行不得指向 `wire` 之外的模块 | core 类型经 re-export 混入 wire 命名空间 |

该 crate 当前无 `[dev-dependencies]`，闸门只使用 `std::fs` 与 `str` 方法，**零新增依赖**。

### 4.2 ZG1 归属闸细则

扫描以「文件」为单位，逐行状态机：

1. 遇 `#[derive(` 起始行，累积到匹配的 `)]`，记为当前 derive 列表。
2. 遇 `pub struct X` / `pub enum X`，取紧随其前的 derive 列表判定。
3. `wire` 区：derive 列表必须含独立 token `TS`。允许 `TS` 位于多行 derive 中。
4. 非契约区（`src/` 去 `wire/`）：文件全文不得出现 `ts_rs`；derive 列表不得含 `TS`；不得出现字符串 `camelCase`；不得出现 `deny_unknown_fields`。
5. 非契约区：所有 `pub struct X` / `pub enum X` 的 `X` 不得以 `Dto` 结尾（类型别名如 `Millis` 不在此列）。

状态机的边界条件：derive 属性与类型定义之间允许存在 doc 注释、`#[serde(...)]`、`#[ts(...)]`、`#[cfg_attr(...)]` 等其它属性行，扫描时跳过属性行继续累积。

### 4.3 ZG2 登记闭环细则

现有 `protocol_bindings.rs` 只改一处：`ts_derived_dto_names()` 的扫描根从 `src` 改为 `src/wire`。新增一条独立断言：

```
assert_eq!(ts_derived_dto_names_excluding(Path::new("src"), "src/wire").len(), 0);
```

扫描函数增加一个「排除前缀」参数：扫 `src` 但跳过 `src/wire`，结果必须为空集。两条断言合起来把「`src/` 下任何位置出现 TS derive 都会被发现」补齐为「`src/wire` 全覆盖 + 非契约区零容忍」。用排除式而非 `src/core` 定点式，是为了让将来新增的顶层模块自动进入非契约区扫描，避免漏扫空洞。

### 4.4 ZG3 方向闸细则

对非契约区（`src/` 去 `wire/`）与 `wire/**/*.rs` 分别扫描禁用片段：

| 目录 | 禁止片段 |
|---|---|
| 非契约区 | `crate::wire`、`super::wire`、`use crate::*`、`use super::*` |
| `wire/` | `crate::core`、`super::core` |

`use super::*` 在非契约区禁止，是因为根 `lib.rs` 已 `pub use wire::*`：顶层文件写 `use super::*` 即可直接拿到 wire 符号，属于绕过 `crate::wire` 扫描的绕行路径；同时 `core/mod.rs` 不得 `pub use` 到根（V4），`super::*` 在 `core` 内也无法解析到兄弟模块之外的东西。

### 4.5 ZG4 外溢闸细则

1. 先扫非契约区（`src/` 去 `wire/`），用 ZG1 同款状态机收集全部 `pub struct` / `pub enum` 名，得到集合 `NON_WIRE_NAMES`。
2. 再扫 `wire/**/*.rs`，逐行检查是否出现 `NON_WIRE_NAMES` 中任一名（按「标识符边界」匹配，避免 `ToolCallDto` 命中 `ToolCall`）。
3. 单独检查 `wire/mod.rs`：所有以 `pub use` 开头的行，其路径不得指向 `wire` 之外的模块。

标识符边界匹配的最小实现：命中位置的前后字符不得是 `[A-Za-z0-9_]`。

### 4.6 豁免的机器可读形式

豁免清单以常量内联在 `no_internal_deps.rs`：

```
const NON_DTO_SUFFIX_ALLOWED: &[&str] = &["AttachmentSummary", "ConversationAttachmentSummary"];
```

`Millis` 位于 `lib.rs` 根，落在非契约区的扫描范围内，但它是类型别名而非 `pub struct` / `pub enum`，不触发 ZG1 的类型名规则，因此无需豁免项。

### 4.7 闸门必须可证伪

闸门自身要有表驱动单测：对扫描函数输入构造的源码文本片段，断言判定结果。至少覆盖：

| 用例 | 输入 | 期望 |
|---|---|---|
| 非契约区加 `#[derive(TS)]` | 非契约区片段含 `TS` | 判定为违规 |
| wire 缺 `TS` | `wire` 片段 `pub struct X { }` 无 derive | 判定为违规 |
| 非契约区字段名 `camelCase` | `#[serde(rename_all = "camelCase")]` | 判定为违规 |
| 非契约区类型名带 `Dto` | `pub struct FooDto;` | 判定为违规 |
| 两区互引 | 非契约区片段含 `crate::wire::X` | 判定为违规 |
| wire 引用 core 类型名 | `wire` 片段 `pub struct A { pub x: Message }` 且 `Message ∈ NON_WIRE_NAMES` | 判定为违规 |
| 合法 wire | 含 `TS` 的 `FooDto` | 通过 |
| 合法 core | 无 serde、名 `Message` | 通过 |

单测通过即证明闸门「能红」，避免出现永远为绿的空闸门。

---

## 5 中性格式设计（core::llm）

### 5.1 消息模型

| 编号 | 条目 |
|---|---|
| M1 | `Message { role: Role, parts: Vec<Part>, tool_call_id: Option<String>, name: Option<String>, is_error: bool, signature: Option<String> }` |
| M2 | `Role { System, User, Assistant, Tool }`，封闭枚举 |
| M3 | `parts` 是消息内容的**唯一**真相源，顺序即语义顺序；不提供「合并相邻同类块」的 API |
| M4 | 不设 `content: String` 字段。纯文本消息即 `parts = [Part::Text(TextPart { text })]`。磁盘 `content` 列的「纯文本或块 JSON 串」形态由 `Message::from_stored_content` 与 `Message::to_stored_content` 一对函数承担：前者显式决定「解析成 parts」还是「整体作为单个 Text」，后者反向拼接。降级决策收敛到这两个函数，不再散落在调用点（消除 N3-2） |

`signature` 保留在 `Message` 层而非 `ReasoningPart` 层，因为 providers 的 `thinking_signature` 目前挂在消息上（`ChatMessage.thinking_signature`），迁移期需与现有形状一一对应；P3 阶段再评估是否下沉到 `ReasoningPart`。

### 5.2 部件模型

| 编号 | 条目 |
|---|---|
| P1 | `Part { Text(TextPart), Reasoning(ReasoningPart), Image(ImagePart), File(FilePart), ToolCall(ToolCallPart), ToolResult(ToolResultPart) }` |
| P2 | `TextPart { text: String }`；`ReasoningPart { text: String, signature: Option<String> }` |
| P3 | `ToolCallPart { id: String, name: String, arguments: Arguments }`，其中 `Arguments { Parsed(serde_json::Value), Raw(String) }`。用枚举强制调用方区分「已解析的完整参数」与「流式拼接中的原始文本」，替代现状 `ToolUse.input: String` 的单一形态（消除 N3-2 在工具侧的同构问题） |
| P4 | `ToolResultPart { call_id: String, output: String, is_error: bool }` |
| P5 | `ImagePart { attachment: AttachmentRef, cached_data: Option<String>, file_path: Option<String> }`；`FilePart { attachment: AttachmentRef, cached_data: Option<String>, file_path: Option<String> }` |
| P6 | `AttachmentRef { id: String, media_type: Option<String>, bytes: Option<u64>, width: Option<u32>, height: Option<u32>, name: Option<String> }` |

P5 的 `cached_data` / `file_path` 是 providers 的运行时缓存（现状为 `#[serde(skip_serializing)]`）。core 允许它们以普通字段存在，正是因为 Z7 禁止了 serde derive——没有 serde 就没有「跳过序列化」这个语义需求，字段是否为缓存槽不再影响任何外部形状。

### 5.3 流事件模型

| 编号 | 条目 |
|---|---|
| S1 | `StreamEvent { PartStart { index: PartIndex, kind: PartKind }, PartDelta { index: PartIndex, delta: PartDelta }, PartEnd { index: PartIndex }, MessageEnd { finish: FinishReason, usage: Option<Usage> }, Retry(RetryNotice), Failed(LlmFailure) }` |
| S2 | `PartIndex = usize`，由 provider 适配器分配，单调递增；同一 `index` 的 `PartDelta` 按到达顺序拼接 |
| S3 | `PartDelta { Text(String), Reasoning(String), ArgumentsChunk(String), ArgumentsSnapshot(String) }`。`ArgumentsSnapshot` 显式表达 Gemini 的「整段快照」语义，取代现状 `delta_tool_call_arguments_is_snapshot: bool` 布尔（消除 N3-6） |
| S4 | `FinishReason { Stop, Length, ToolUse, ContentFiltered, Failed, Other(String) }`；`Other` 承载 provider 自定义值，调用方不得窄化 |
| S5 | 控制面事件（`Retry` / `Failed`）与数据面事件同层但为独立变体，消费方必须显式 `match`（消除 N3-5 的「字段非空即重试」隐式约定） |
| S6 | `core::llm` 只定义事件形状；「如何把事件序列折叠成 `Message`」由 `StreamAccumulator` 实现，其归属为消费方 crate（agent），不进入 core |

S1 的核心收益是 N3-3：`PartStart` / `PartEnd` 划定边界，文本与工具调用的交错顺序由 `index` 保序，`UnifiedResponse` 的「三字段并列」丢失顺序的问题从形状上不可能再发生。

### 5.4 用量与错误

| 编号 | 条目 |
|---|---|
| U1 | `Usage { input_tokens: u32, output_tokens: u32, total_tokens: u32, cache_read_tokens: Option<u32>, cache_write_tokens: Option<u32>, reasoning_tokens: Option<u32>, context_window_tokens: Option<u32> }`。命名用 `input` / `output` 而非 `prompt` / `completion`：后者是 OpenAI 方言，前者与 Anthropic 的 `input_tokens`、Gemini 的 `promptTokenCount`→输入语义一致，作为中性命名更稳 |
| U2 | `Usage` 是唯一的用量中间形态。`UnifiedTokenUsage → Usage` 在 providers 桥接内完成，`Usage → TokenUsageDto` 在出口投影完成；禁止新增第三种命名（消除 N3-4） |
| U3 | `core::llm` 不定义错误类型。失败事件 `LlmFailure { code: String, message: String, retryable: bool, status: Option<u16> }` 只做事件载荷；权威错误类型仍是 `assistant_providers::base::ProviderError`。理由：错误是适配器产物，不是 agent 与 provider 之间的共同语言，且不需要 wire 投影 |

### 5.5 映射矩阵

P2 阶段新增 `crates/assistant-providers/src/core_bridge.rs`（providers 侧，符合孤儿规则），在 `lib.rs` 中声明为私有 `mod core_bridge;`（与现有 `mod dto_bridge;` 同形，不对外暴露），实现：

| 方向 | 源 | 目标 | 备注 |
|---|---|---|---|
| 上行 | `types::ChatMessage` | `core::llm::Message` | `content` 串按 M4 解析；`content_blocks` 优先 |
| 下行 | `core::llm::Message` | `types::ChatMessage` | `to_stored_content` 产出块 JSON 串；`cached_data` / `file_path` 直通 |
| 上行 | `types::ContentBlock` | `core::llm::Part` | `ToolUse.input` → `Arguments::Raw` |
| 下行 | `core::llm::Part` | `types::ContentBlock` | `Arguments::Parsed` 需 `to_string`；`Raw` 直通 |
| 上行 | `types::unified::UnifiedResponse` | `Vec<core::llm::StreamEvent>` | 顺序按 S1；`tool_call_completion` 折算进 `MessageEnd` / `Failed` |
| 上行 | `types::unified::UnifiedTokenUsage` | `core::llm::Usage` | U1 |
| 上行 | `types::ChatDelta` | `core::llm::StreamEvent` | `delta_retry` → `Retry`；`delta_tool_call_*` 合并为 `PartDelta::ArgumentsChunk` |
| 出口 | `core::llm::Usage` | `wire::TokenUsageDto` | U2 |

P2 阶段上述桥接**只新增、不替换任何现有调用**，因此零行为变更。往返测试判据：对存量纯文本消息与含块消息，`ChatMessage → Message → ChatMessage` 的 `content` 与 `content_blocks` 语义等价（字符串字节级相等不作要求，块序列相等即可）。

---

## 6 边界裁决

### 6.1 磁盘格式归属（D）

| 编号 | 判据 |
|---|---|
| D1 | **三向同形**（前端读写 + 后端读写同一份 JSON）→ wire DTO 可直接作为磁盘格式，但必须补一条 round-trip 锁定测试 |
| D2 | **单向**（前端写后端只读，或后端写前端只读）→ 使用私有解析结构（crate 私有或 core），wire 只做出口投影 |
| D3 | 判据只决定「谁拥有形状」，不决定「谁序列化」。D1 下的 wire DTO 仍由 wire 区的 serde 属性控制，不得在 wire 区之外另建同形结构 |

D1 的落地实例：`ConversationToolConfigDto` 继续作为 `tool_config_json` 的序列化类型，但必须新增测试断言「该 DTO 的 `serde_json` round-trip 覆盖全部字段，且缺省字段（`approvalRules`）在旧 JSON 上可解析」。理由：用户在前端工具面板改的配置与后端装配用的配置是同一份数据，拆成两套形状只会产生同步负担，而 round-trip 测试足以锁定兼容性。该锁定测试与迁移无依赖，归 P1 批次落地。

D2 的落地实例：`providers::types::config::StoredModelEntry` 保持私有，其内嵌的 `ReasoningLevelsDto` 登记为 `W4`（§6.2）。

### 6.2 wire 直用白名单（W）

| 编号 | crate | 直用内容 | 裁决 |
|---|---|---|---|
| W1 | `assistant-serial` | `Serial*Dto` 作为状态机语言与事件载荷 | 允许。该 crate 的存在意义就是产出串口 wire 载荷，域类型与 DTO 同构是合理简化 |
| W2 | `assistant-clock` | `ClockModeDto` / `ClockStatusDto` / `ClockSnapshotDto` | 允许。枚举双向转换已存在，输出即载荷 |
| W3 | `assistant-resource-probe` | `MemoryBasisDto` / `ProcessRoleDto` 作为平台口径常量表 | 允许。常量表是「口径定义」，不是业务域类型；改成私有镜像会让常量表与契约枚举出现两份取值 |
| W4 | `assistant-providers` | `StoredModelEntry` 内嵌 `ReasoningLevelsDto` | 允许但标记待观察。`models_json` 属 D2 单向，本应全私有；因 `reasoningLevels` 段与 `ModelConfigDto` 完全同形而保留复用。若该段结构将来偏离 wire 契约，必须改为私有镜像 |

白名单的效力边界：它只约束「允许哪些 crate 直用 wire 类型」，不约束 protocol 内部结构。协议内部仍由 ZG1–ZG4 全量约束，白名单不构成闸门豁免。

### 6.3 迁移路径

| 阶段 | 内容 | 行为变更 | 契约 diff |
|---|---|---|---|
| P0 | 24 个模块搬入 `wire/`，`lib.rs` 改为三段结构 | 无 | 零 |
| P1 | 新增空 `core/`，扩展 `no_internal_deps.rs` 落地 ZG1–ZG4，收窄 `protocol_bindings` 扫描根 | 无 | 零 |
| P2 | 落地 `core/llm` 骨架与 `providers/core_bridge.rs` 双向桥接 | 无 | 零 |
| P3 | 切换下行链路到 `StreamEvent`，修复 N3-3 保序 | 有 | 零 |

P3 不在本规格内落地，见 §10。

---

## 7 阶段计划

### 7.1 P0 纯搬移

目标：目录结构就位，9 个消费者零改动，契约产物零 diff。

可行性论据已在 N4 给出：产物路径硬编码为单一文件，`decl()` 不编码模块路径，扫描函数已递归。

完成判据：

1. `cargo test -p assistant-protocol` 通过。
2. `npm run contract:gen` 后 `git diff src/types/protocol.contract.ts` 为空。
3. `npm run contract:check` 通过。
4. 9 个消费者 `cargo check` 通过，源码零改动。

搬移注意点：`src/chat/` 是目录模块（`chat/message.rs` 内有 `use super::super::agent::ToolResultCompactDto`），需整体移动并保持 `super::super` 的相对层级成立——即 `chat/` 与 `agent.rs` 在 `wire/` 下保持同级。

### 7.2 P1 装闸

目标：四道闸门可运行、可证伪。

完成判据：

1. `no_internal_deps.rs` 的 ZG1–ZG4 全部通过。
2. §4.7 的 8 个表驱动用例全部通过（含 6 个「应判违规」用例，证明闸门能红）。
3. `protocol_bindings.rs` 扫描根已收窄，且新增的「非契约区零 TS」断言通过。

### 7.3 P2 骨架与桥接

目标：`core/llm` 形状落地，双向桥接可用，现有链路完全不动。

完成判据：

1. §5.5 的 8 条桥接全部实现。
2. 往返测试：存量纯文本消息、含 image / file / tool_use / tool_result / thinking 块的消息，`ChatMessage → Message → ChatMessage` 块序列相等。
3. `cargo test -p assistant-providers` 通过；`cargo test -p assistant-agent` 通过（未改动其调用路径）。
4. 闸门仍全绿（`core/llm` 无 serde、无 TS）。

### 7.4 P3 切换（本规格不落地）

触发条件（任一满足才启动）：

| 条件 | 说明 |
|---|---|
| C1 | 出现真实的「文本 → 工具 → 文本」顺序丢失 bug |
| C2 | 新增 provider 方言无法用现有 `ChatDelta` 字段组合表达 |
| C3 | `ChatDelta` 的 `Option` 字段组合需要超过 3 个分支才能判断语义 |

P3 的落地顺序（供将来立项参考，不构成承诺）：先切 `UnifiedResponse → StreamEvent`（下行），再切 `ChatDelta → StreamEvent`（事件层），最后切出站投影。每步单独可回退。

---

## 8 验收

| 编号 | 判据 | 验证命令 |
|---|---|---|
| A1 | 协议 crate 全部测试通过 | `cargo test -p assistant-protocol`（cwd = `src-tauri`） |
| A2 | 契约产物零 diff | `npm run contract:gen` 后 `git --no-pager diff --stat src/types/protocol.contract.ts` 为空 |
| A3 | 契约同步校验通过 | `npm run contract:check` |
| A4 | 9 个消费者编译通过 | `cargo check`（cwd = `src-tauri`） |
| A5 | 非契约区无 TS / serde 违规 | `cargo test -p assistant-protocol --test no_internal_deps` |
| A6 | 闸门可证伪 | `no_internal_deps` 内 8 个表驱动用例全绿 |
| A7 | 桥接往返无损 | `cargo test -p assistant-providers`（含 core_bridge 往返测试） |
| A8 | 无新增第三方依赖 | `git --no-pager diff src-tauri/crates/assistant-protocol/Cargo.toml` 为空 |

A8 的硬约束：闸门实现只允许 `std` 与已在 `[dependencies]` 中的 `serde_json`，不得为扫描引入 `regex` / `syn` / `proc-macro2`，也不得改动 `Cargo.toml`。

---

## 9 风险

| 编号 | 风险 | 处置 |
|---|---|---|
| R1 | 搬移导致契约产物路径变化 | 已由 N4 排除：产物路径硬编码、`decl()` 不编码模块路径。P0 完成判据 2 即验证 |
| R2 | 搬移破坏 `super::super` 相对路径 | `chat/` 与 `agent.rs` 在 `wire/` 下保持同级；P0 编译即验证 |
| R3 | 闸门误报（合法代码被判违规） | 豁免清单 `W1` 冻结存量；`wire` 与 `core` 都是本 crate 内部结构，根级 `Millis` 是类型别名不受类型名规则约束 |
| R4 | 闸门漏报（违规代码通过） | §4.7 表驱动用例覆盖 6 类违规，单测即证伪机制 |
| R5 | `core::llm` 与 providers 类型漂移 | P2 只新增桥接，不改现有类型；往返测试锁定语义等价。漂移只可能发生在 P3 之后，届时由 `StreamAccumulator` 单测兜底 |
| R6 | 下游把 `core` 类型用于 wire 输出 | ZG4 外溢闸扫描 `wire` 文本中的 core 类型名；V1 禁止根级 re-export 使误用在 review 期可见 |
| R7 | 白名单 `W1`–`W3` 被当作「可以随意直用」的许可 | §6.2 明确白名单只约束「哪些 crate 允许直用」，不构成协议内部闸门豁免；新增直用须单独登记 |
| R8 | `ConversationToolConfigDto` 加字段时破坏存量解析 | 按 D1 补 round-trip 锁定测试；新增字段必须 `#[serde(default)]` 且前端声明为可选 |

---

## 10 待定与延后

| 编号 | 事项 | 状态 |
|---|---|---|
| O1 | 子区命名 | 已定 `core`。候选排除理由与已知代价见 §3.1「命名口径」；区边界改由补集判定，命名不再影响闸门覆盖面 |
| O2 | `core::llm` 之外是否还需要 `core::persist`（磁盘格式子区） | 延后。当前 D1 判据已能处理磁盘格式归属，若将来出现第二个 D2 单向格式需要跨 crate 共享，再增设 |
| O3 | `Message.signature` 是否下沉到 `ReasoningPart` | 延后至 P3 |
| O4 | `StreamAccumulator` 的归属（agent 还是 core） | 延后至 P3；当前判据是「折叠逻辑需要访问 provider 方言事实」，若成立则归 agent |
| O5 | P3 全链路切换 | 延后，触发条件见 §7.4 |
| O6 | `assistant-serial` / `clock` / `resource-probe` 是否补私有域类型 | 不做（X3）。若将来这三个 crate 需要同时服务 wire 之外的第二消费者，再单独立项 |