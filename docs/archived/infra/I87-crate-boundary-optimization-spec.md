# I87 — crate 边界优化规格

| 项 | 值 |
|---|---|
| 日期 | 2026-11-28 |
| 类型 | 设计规格（机制与契约） |
| 关联 | [CODE-SPLIT-PRINCIPLE](../../principle/CODE-SPLIT-PRINCIPLE.md)（拆分唯一判据）、[crate-architecture](../../store/crate-architecture.md)（§4.1 依赖面 / §5.2 下沉清单）、[compile-time-attribution](../../store/compile-time-attribution.md)（依赖面编译耗时实测）、[feature-gating-spec](../../store/feature-gating-spec.md)（特性门控与关闭态验证）、I82-slicability-optimization-spec（已归档，同系列格式范式与门禁范式）、[doc-naming-spec](../../store/doc-naming-spec.md) |
| 一句话 | 把 `crate-architecture.md` 提出的三项边界改进落成可断言的三条改动：`assistant-crypto` 依赖面按模块切开、`app_dirs` 消环后并入 `assistant-config`、`cmd/chat/insert.rs` 迁入 `assistant-agent` |

> **执行状态（2026-11-29 复核 / 2026-11-30 收尾）**：P1（§3.2 / §4.1 / §5.1 / §7 G1–G3）与 P3（§3.4 / §4.3 / §5.3 / §7 G5–G6）**整批暂缓**；P2 的「下沉」（§3.3 第 2 步 / §4.2 的 M3–M5 / M9 / §5.2 的 6 文件搬移）**暂缓**，仅保留「消环」且**已落地**——`RiskTier` 定义归位 `src-tauri/src/app_dirs/registry.rs`、引用改 `crate::app_dirs::registry::RiskTier`，因此 M1 / M2 的 config 侧路径 `crates/assistant-config/src/app_dirs/risk.rs` 不适用；A7 ① 的「已落地」状态改写随批次冻结，17 crate 基线订正已完成。暂缓理由与恢复条件见任务清单「暂缓清单」。以下正文保留原设计形态，不随暂缓改写。

编号前缀约定：`N` 现状取证、`J` 判定、`F` 依赖面契约（crypto）、`M` 归属契约（app_dirs）、`K` 迁移契约（insert）、`W` 外围改动、`G` 门禁、`I` 不变式、`A` 验收、`X` 不做、`R` 风险、`P` 阶段。前缀互不重叠，正文内引用不再歧义。`P` 序号仅用于本文档内部排序，不等同于全库实施阶段编号。

---

## 0 判定

本规格要拍板的内容。未列入此表的取舍由实施者按 [CODE-SPLIT-PRINCIPLE](../../principle/CODE-SPLIT-PRINCIPLE.md) §1 判据自行定档。

| 编号 | 判定 | 依据 |
|---|---|---|
| J1 | 三项的验收指标统一为三条：**依赖闭包可裁剪**（关闭某能力时其专属依赖从依赖图消失）、**依赖边单向**（消环后不得出现反向边）、**公开路径可解析**（消费者零改写）。行数与编译耗时都不作验收条件 | CODE-SPLIT-PRINCIPLE §1/§2；I82 J1 同口径 |
| J2 | `assistant-crypto` 的切分用**crate 内模块级 feature**，不占用 `config/features.json` 的清单特性，也不进入 `assembly_contract` 的 a2 / b3 / 关闭态探针口径 | 它是**依赖面 feature**而非**用户可开关的能力**：`api_key` / `vault_crypto` 两面在默认态下同时存在，用户侧不可见（N2） |
| J3 | `default = ["api_key"]`；`vault_crypto` 由 `assistant-vault` / `assistant-security` 在**各自** Cargo.toml 上开启，主 app 的 `[features]` 不写 `assistant-crypto/vault_crypto` | `assert-feature-shed.mjs` 的 `depCrateOf()` 把 `crate/feature` 记成「该 crate 由该特性激活」；若把 `assistant-crypto/vault_crypto` 写进 app 的 `vault` 特性，crypto 会被判为「关闭态专属 crate」而必然红（N12） |
| J4 | `assistant-crypto` 关闭态**不用** `cargo metadata` 全图可达性断言，改为「依赖面静态锁 + 声明图闭包」两条断言 | 实测：workspace 内任一成员开启某 feature，`cargo metadata` 对该包的统一解析即包含该 feature，全图可达性无法区分「谁开的」（N13） |
| J5 | `app_dirs` 先**消环**（`RiskTier` 语义归位）再下沉；承接方为 `assistant-config`，**不新建 crate** | `RiskTier` 是「删这个目录有多危险」的登记事实，语义属目录登记而非存储分析；`config` 的依赖面已完全覆盖 `app_dirs` 的外部依赖（`dirs` / `log`），新建 crate 会与 config 的「配置 / 路径机制层」职责重复（N7 / N8 / N16） |
| J6 | 主 app 保留 `src/app_dirs/mod.rs` 作为**纯转发垫片**（`pub use assistant_config::app_dirs::*;`），6 个实现文件全部删除 | 生产代码 70 处 / 40 文件的引用全部走 `assistant_app::app_dirs::*`，垫片使这批引用零改动；垫片是**唯一**允许的实现空洞文件（G4 断言其内容） |
| J7 | `insert.rs` 的落点是 `assistant-agent` 的新顶层模块 `chat_insert`，**不下沉** `assistant-storage` | 它是「读会话 + 写消息行 + 维护 turn 坐标」的会话语义，与 agent 的 turn 生命周期同域；下沉 storage 会让存储层承载 `turn_index` / `iteration` 的编排（N14） |
| J8 | `insert.rs` 的错误改造走 agent 既有范式：域侧封闭枚举 + 键名，app 侧映射 code + 文案；域侧不依赖 `assistant-i18n` | 与 `AgentError` / `command_error_from_agent` 完全同构（N17）；域侧若保留 `t()` 调用，`assistant-agent` 必须新增 i18n 依赖边 |
| J9 | `command_error_from_storage` / `translate_storage_error` **留主 app**，不下沉 `assistant-storage::dto_bridge` | 其实现依赖 `assistant_i18n::t`；下沉会给 storage 新增 i18n 依赖边（storage 当前零 i18n），且它唯一调用者迁走后由 app 侧新映射器复用即可（N17 / K4） |
| J10 | 三项互不阻塞：可各自独立合入、独立回滚；但同一项内的「纯搬移」与「行为等价改写」必须分提交 | CODE-SPLIT-PRINCIPLE §7；I82 I5 同口径 |
| J11 | 全部改动不得改变关闭态产物断言、slim 态 CI 流程、双语对齐门禁的判定口径；只允许**扩展**门禁扫描根 | [feature-gating-spec](../../store/feature-gating-spec.md) 是既有硬约束 |

---

## 1 定位与范围

### 1.1 本规格管什么

- `assistant-crypto` 的**依赖面切分**：按 `api_key` / `vault_crypto` 两个模块面把 16 个直接依赖分成三类，并用 feature 门控。
- `app_dirs` 的**消环**（`RiskTier` 归位）与**下沉**（并入 `assistant-config`），以及主 app 的转发垫片。
- `cmd/chat/insert.rs` 的**迁入 `assistant-agent`**，含三项前置条件（i18n 直调、错误类型、`crate::protocol` 垫片）的处置。
- 上述三项对应的门禁、验收、阶段顺序与文档同步（含 17 crate 基线的订正）。

### 1.2 本规格不管什么

- 新增业务功能；任何方向都不以「顺手重构」扩大范围（X 表逐项列明）。
- `assistant-agent` / `assistant-providers` 的 crate 结构（I82 X7 的结论不变）。
- `cmd/storage` 的业务逻辑下沉（I82 P4 / P4b 已有归属）。
- `insert.rs` 的错误**码口径**修正（`StorageError` 失败仍走 `Internal`，与现状逐字符一致，见 X6）。

### 1.3 与既有文档的关系

`crate-architecture.md` 是**现状快照**，`compile-time-attribution.md` 是**实测结论**，两者是本规格的设计输入；本规格落地后，前者的 §4.1 / §5.2.1 / §5.2 状态需改为「已落地」（A7）。拆分判据一律回指 CODE-SPLIT-PRINCIPLE，不复述条款。门禁一律沿用 I82 已确立的「源码 / 元数据扫描」范式（`scripts/*.mjs`），不引入运行时测试。

---

## 2 现状取证

本节是**落地前快照**：所有行号 / 计数均为 2026-11-28 实测值，仅供定位与核对，落地后**不回填、不追改**（A7 ③）。行号漂移以「文件 + 符号名」为准。

| 编号 | 事实 | 实测值 |
|---|---|---|
| N1 | crate 计数 | `src-tauri/Cargo.toml` 的 `members` 现列 **17** 个子 crate（比 `crate-architecture.md` §1.2 的 16 多出 `assistant-orchestrator`），加上 workspace 根包 `assistant-app` 共 18 个包 → A7 需同步 |
| N2 | `assistant-crypto` 规模与开关 | 源码 6 文件（`lib.rs` / `error.rs` / `api_key.rs` / `vault_crypto/{mod,totp,types}.rs`）；直接依赖 16 个；`[features]` 仅 `slow-tests`，无任何依赖面 gate |
| N3 | 逐模块 import 实测（切分的决定性数据） | **双面共用**：`aes-gcm`、`base64`、`log`、`rand`、`sha2`；**仅 `api_key`**：`machine-uid`（`api_key.rs:20`）；**仅 `vault_crypto`**：`argon2`、`chacha20poly1305`、`data-encoding`、`hkdf`、`hmac`、`sha1`、`subtle`、`zeroize`、`serde`（`vault_crypto/types.rs:6-7` 派生）、`thiserror`（`error.rs` 的 `VaultError`） |
| N4 | `assistant-crypto` 的 crate 级消费者 | 3 个：主 app、`assistant-vault`、`assistant-security`。app 侧 `api_key` 消费 4 文件（`mcp/config.rs` / `cmd/provider.rs` / `cmd/compaction.rs` / `adapters/input_source.rs`）**全在常驻模块**；app 侧 `vault_crypto` 消费 5 文件**全在 `cmd/vault/**`**（vault 特性门控）；vault / security 只用 `vault_crypto` 与 `error::VaultError` |
| N5 | 重复声明现状 | `assistant-vault` 的 Cargo.toml 已**直接**声明 `argon2` / `hkdf` / `hmac` / `data-encoding` / `zeroize` 5 个 vault-only 包，另声明 `serde`；`chacha20poly1305` / `sha1` / `subtle` / `thiserror` 仍只经 `assistant-crypto` 传递获取 → 本规格的 feature 切分**不引入新的重复声明**，只把 crypto 侧那份改为 `optional` |
| N6 | 编译耗时归属 | `compile-time-attribution.md` 实测：vault_crypto 专属依赖合计约 8–10 s；`serde` / `thiserror` 为全仓共用，切给 vault_crypto 只使归属准确、不产生净收益 |
| N7 | `app_dirs` 规模与依赖面 | 7 文件 / 1,616 行 / 1,484 非空行（[crate-architecture](../../store/crate-architecture.md) §5.2.1 实测）；**零 `tauri::` API 调用**；外部依赖仅 `dirs`（4 处调用）、`log`（4 处 `warn!`，全在 `webview_profile.rs`）、`assistant_config`（3 处 `use`） |
| N8 | 唯一环 | `app_dirs/registry.rs:14` → `crate::cmd::storage::section::RiskTier`，与 `cmd/storage` 的 `use crate::app_dirs::{registry, AppDirs, fs_stats}` 构成模块级双向引用 |
| N9 | `RiskTier` 定义位置与引用面 | `cmd/storage/section.rs:66-75`；注释明写「entry risk level, not entering wire」；引用共 **9 文件**（`app_dirs/registry.rs:14`、`cmd/storage/section.rs:87`、`inventory/classify.rs:63`、`entries/view.rs:7`、`entries/eligibility.rs:4`、`entries/assemble.rs:122`、`feature_plugins/vault_plugin.rs:104-109`、`tests/support/fake_section.rs:11`、`tests/storage_breakdown.rs:502`） |
| N10 | `app_dirs` 引用面 | 全仓 `app_dirs` 字面量 **87 处 / 48 文件**，分解：生产代码 `src-tauri/src` **70 处 / 40 文件**（其中 `app_dirs::` 路径引用 68 处）、集成测试 `src-tauri/tests` **15 处 / 6 文件**、`crates/assistant-tools/src/sandbox/mod.rs` 注释 1 处、`src-tauri/Cargo.toml` 注释 1 处 |
| N11 | 硬编码路径断言 | 2 处：`tests/storage_breakdown.rs:559` 的 `src/app_dirs/registry.rs`；`src/features/__tests__/coreBoundary.test.ts` 的 `FEATURE_FOOTPRINT_ALLOWLIST` 同路径（vault 豁免为行级 marker） |
| N12 | 既有门禁的耦合点 | `assert-feature-shed.mjs` 的 `depCrateOf()` 把 `crate/feature` 记成「该 crate 由该特性激活」→ 见 J3 |
| N13 | Cargo 元数据的实测行为 | 临时探针 workspace（`temp-backup/shed-probe`）实测：workspace 内任一成员开启某 feature，`cargo metadata` 对该包的统一解析即包含该 feature → 全图可达性断言不可用于本规格（见 J4） |
| N14 | `insert.rs` 现状 | 724 物理行 / 654 非空行；**零 tauri**（`#[command]` 与 `AppHandle` 都在 `chat/mod.rs`）；入参 `&rusqlite::Connection` + `AttachmentStore`；4 处 `assistant_i18n::t()`（行 74/85/94/110）；`CommandErrorDto` 贯穿全部错误路径（29 处 `new` / `internal` / 码变体引用）；1 处 `super::super::command_error_from_storage`（行 70）；1 处 `crate::protocol` 引用（行 10）；另有 2 个 `pub(crate)` 辅助项：`is_content_empty`（行 416，被 `cmd/agent/mod.rs:291` 调用）、`extract_attachment_ids`（行 420，仅本文件内用）；依赖 `assistant_providers::types::parse_content`（agent 已有该依赖）；内联测试 446–724 行，仅用 `tempfile` + `assistant_storage::db::init_db` |
| N15 | `assistant-agent` 依赖面 | 已齐 `assistant-storage` / `chrono` / `thiserror` 等；**缺 `rusqlite` / `uuid`**；dev-deps 已有 `tempfile` / `proptest` |
| N16 | `assistant-config` 依赖面 | 已声明 `dirs` / `log` / `serde` / `serde_json` / `assistant-protocol`；dev-deps 已有 `tempfile` / `proptest`，无 `assert_fs`（`app_dirs` 也不用）→ 下沉**零新增依赖** |
| N17 | app 侧错误映射现状 | `translate_storage_error` / `command_error_from_storage`（`cmd/mod.rs:98/162`）唯一调用者是 `insert.rs:70`；`translate_agent_error` / `command_error_from_agent`（`cmd/mod.rs:112/148`）唯一调用者是 `cmd/agent/mod.rs:302` |
| N18 | `app_dirs` 内 `tauri` 字样与反向断言位置 | `registry.rs:225` 有 owner 字面量 `"tauri-plugin-log"`（目录归属标签，非代码依赖）→ G4 只能断言 `tauri::` / `use tauri` 形态；反向断言 V22（`owner_labels_are_not_routing_tokens`）与 V24（`core_sources_have_no_optional_entry_knowledge`）在 `registry.rs` 的 `#[cfg(test)]` 段内（行 550–626），是 `vault` 字样在 config 侧的唯一来源（N9 的「零命中」只指生产代码） |
| N19 | `assistant-config/tests/structure.rs` 的扫描口径 | `config_crate_sources_do_not_mention_feature_ids` 用 `collect_rs_files(src/**)` 读**整文件文本**（不剥 `#[cfg(test)]` 段），对小写化的 `config/features.json` id 做子串匹配，**无任何豁免机制**；`config_crate_has_no_feature_schema_module` 按 `*_conf.rs` 文件名判定（`app_dirs/*` 不命中） |

---

## 3 模型

### 3.1 三项的边界性质

| 项 | 缺陷形态 | 目标形态 | 承接方 | 公开面变化 |
|---|---|---|---|---|
| crypto 依赖面 | 一个叶 crate 无条件携带另一模块面的重依赖 | 模块级 feature 门控，依赖按面三分 | 原地（`assistant-crypto`） | 路径不变，**可用性**随 feature 变化 |
| `app_dirs` | 模块环（`app_dirs ↔ cmd/storage`）+ 基础设施逻辑留在应用层 | 消环后并入基础设施 crate | `assistant-config` | 经垫片**零变化** |
| `insert.rs` | 会话写入逻辑留在命令层，且直接产出 wire DTO + 文案 | 迁入 agent，错误分两层 | `assistant-agent` | 新增 `chat_insert` 公开模块；app 侧调用点改写 1 处 |

三项的共同判据是 J1 的三条；差异只在于「谁持有定义」与「谁持有文案」。

### 3.2 crypto 依赖面模型

16 个直接依赖按**实际 import**（N3）三分：

| 类别 | 包 | Cargo 处置 |
|---|---|---|
| 双面共用 | `aes-gcm`、`base64`、`log`、`rand`、`sha2` | 保持无条件（不 gate：gate 共用依赖只会让两面互相牵制） |
| 仅 `api_key` | `machine-uid` | `optional`，由 `api_key` 的 `dep:` 开启 |
| 仅 `vault_crypto` | `argon2`、`chacha20poly1305`、`data-encoding`、`hkdf`、`hmac`、`sha1`、`subtle`、`zeroize`、`serde`、`thiserror` | `optional`，由 `vault_crypto` 的 `dep:` 开启 |

净效果分两档（N5 / N6）：

- **slim 态（vault 关闭）**：vault-only 的 8 个包（`argon2` / `chacha20poly1305` / `data-encoding` / `hkdf` / `hmac` / `sha1` / `subtle` / `zeroize`）从依赖闭包消失（≈8–10 s 编译）；`serde` / `thiserror` 因全仓它处仍使用而无净收益，归类只为归属准确。
- **default 态**：零变化——vault / security 都会开 `vault_crypto`，8 个包照旧进入闭包；其中 5 个本就在 `assistant-vault` 的 Cargo.toml 直接声明（N5），另外 3 个仍由 crypto 提供。

模块面 gate 只做**模块级**（`lib.rs` 3 行 `#[cfg]`），不做函数级：函数级 gate 会让同一文件的可见性随 feature 碎裂，违反「边界由编译器强制」的可读性（X2）。

**主 app 的 `cmd/vault/**` 依赖「特性统一」这条隐式前提**：app 侧 5 处 `assistant_crypto::vault_crypto::*`（`cmd/vault/{totp,reveal,hibp,entries,mod}.rs`）**不**由 app 的 `[features]` 声明 `vault_crypto`（F5 / F6 禁止），能编译只因为 app 的 `vault` 特性含 `dep:assistant-vault`，而 `assistant-vault` 声明了 `assistant-crypto/vault_crypto`——同一 workspace 解析下特性统一，`vault` 关闭时 `cmd/vault/**` 整体不编译（`#[cfg(feature = "vault")]`）。这条耦合必须由 G2 ③ 断言锁住，不得靠「碰巧能编」；若将来 `vault` 特性不再含 `dep:assistant-vault`，`cmd/vault/**` 会在 `vault` 开启态直接编译失败。

### 3.3 `app_dirs` 归属模型

两步，顺序不可颠倒（J5）：

1. **消环**：`RiskTier` 的定义从 `cmd/storage/section.rs` 迁到 `crates/assistant-config/src/app_dirs/risk.rs`。它是「受管目录的风险等级」，登记在 `registry.rs` 的 `ManagedRoot` 上（N9 注释已自证），语义属目录登记。归位后 `cmd/storage → app_dirs` 单向，`app_dirs` 不再引用 `cmd::storage`。
2. **下沉**：`dir_name` / `form` / `fs_stats` / `registry` / `roots` / `webview_profile` 6 个实现文件 + `mod.rs` 迁入 `assistant-config`。`dir_name` 保持 `pub(crate) mod`——垫片的 glob 转发**不会**带出 `pub(crate)` 项，app 侧可见面与今日一致。

垫片的边界：`src-tauri/src/app_dirs/mod.rs` 只允许一行 `pub use assistant_config::app_dirs::*;` 加文档注释，**不得**再放任何逻辑（G4 断言）。这样做的收益是生产代码 70 处 / 40 文件的引用全部零改动（N10 / W5）。

### 3.4 `insert.rs` 迁移模型

三层分离，与 `AgentError` 完全同构（J8 / N17）：

| 层 | 持有者 | 内容 |
|---|---|---|
| 域错误 | `assistant-agent::error::ChatInsertError` | 封闭枚举：`ConversationFull` / `ConversationNotFound` / `ProviderNotFound` / `BranchPointNotFound { message_id }` / `Storage(StorageError)` / `Internal(String)` |
| 码 + 文案 | 主 app `cmd/mod.rs::command_error_from_chat_insert` | `CommandErrorDto::new(code, t(key))`；`Storage` 分支复用 `command_error_from_storage` |
| wire | `assistant-protocol` | 形状不变 |

域侧只带**键名 / 参数 / 底层错误**，不带任何文案；`Display` 仅供日志（`#[error("chat.conversation_full")]` 这类键名字面量不参与 wire，与 `AgentError` 现状一致）。

---

## 4 契约

### 4.1 依赖面契约（crypto）

| 编号 | 契约 |
|---|---|
| F1 | `assistant-crypto/Cargo.toml` 的 `[features]` 恰为：`default = ["api_key"]`、`api_key = ["dep:machine-uid"]`、`vault_crypto = ["dep:argon2", "dep:chacha20poly1305", "dep:data-encoding", "dep:hkdf", "dep:hmac", "dep:sha1", "dep:subtle", "dep:zeroize", "dep:serde", "dep:thiserror"]`、`slow-tests = []` |
| F2 | 上述 11 个包在 `[dependencies]` 中 `optional = true`；双面共用的 5 个包**不得**带 `optional`（N3 的分类是唯一依据） |
| F3 | `lib.rs` 的模块声明为 `#[cfg(feature = "api_key")] pub mod api_key;`、`#[cfg(feature = "vault_crypto")] pub mod error;`、`#[cfg(feature = "vault_crypto")] pub mod vault_crypto;`。`error` 与 `vault_crypto` 同 gate：`VaultError` 只被 vault / security 使用（N4） |
| F4 | crate 内 `#[cfg(feature = ...)]` **只允许出现在 `lib.rs`，共 3 行**；`api_key.rs` / `error.rs` / `vault_crypto/**` 内零 feature gate（`#[cfg(test)]` 不计） |
| F5 | 消费者声明：`assistant-vault` / `assistant-security` 改为 `assistant-crypto = { workspace = true, features = ["vault_crypto"] }`；主 app 保持 `assistant-crypto = { workspace = true }`（走 `default`），**不得**写 `default-features = false` |
| F6 | 任何 crate 的 `[features]` 表都不得出现 `assistant-crypto/vault_crypto` 形式的转发（J3） |
| F7 | 集成测试同步 gate：`tests/vault_crypto.rs` / `tests/totp.rs` 首行加 `#![cfg(feature = "vault_crypto")]`；`tests/api_key.rs` 首行加 `#![cfg(feature = "api_key")]`。理由：三个集成测试各自 `use assistant_crypto::<被 gate 的模块>`，不加文件级 cfg 时 `--no-default-features` 会编译失败。用文件级 `#![cfg]` 而非 `[[test]] required-features`：前者零 Cargo 配置、测试体为空即通过，与 `#[cfg(test)]` 语义一致 |

### 4.2 归属契约（app_dirs）

| 编号 | 契约 |
|---|---|
| M1 | `RiskTier` 定义唯一落点 `crates/assistant-config/src/app_dirs/risk.rs`；原 `cmd/storage/section.rs:66-75` 的定义删除，**不留** `pub use` 别名（双路径会让类型看起来有两个） |
| M2 | 9 个文件的 `RiskTier` 引用改指新位置：`app_dirs/registry.rs`（用 `super::risk::RiskTier`）；`cmd/storage/section.rs` / `inventory/classify.rs` / `entries/{view,eligibility,assemble}`（用 `crate::app_dirs::risk::RiskTier`）；`feature_plugins/vault_plugin.rs` 的 5 处全限定路径同改；集成测试 `tests/support/fake_section.rs` / `tests/storage_breakdown.rs` 改 `assistant_config::app_dirs::risk` 或经 `assistant_app::app_dirs::risk` 垫片 |
| M3 | 6 个实现文件迁入 `crates/assistant-config/src/app_dirs/`；config 侧**新建** `app_dirs/mod.rs`（模块声明与可见面按 M5）；app 侧 `src-tauri/src/app_dirs/mod.rs` **原地改写**为垫片（M4），不搬走、不重建；`assistant-config/src/lib.rs` 新增 `pub mod app_dirs;` |
| M4 | `src-tauri/src/app_dirs/` 仅保留 `mod.rs`，内容为文档注释 + `pub use assistant_config::app_dirs::*;`；其余 6 个 `.rs` 删除。`src-tauri/src/lib.rs:5` 的 `pub mod app_dirs;` 保留 |
| M5 | 模块可见性：`pub mod risk;`（新增，app 侧经垫片取 `crate::app_dirs::risk::RiskTier`）；`pub(crate) mod dir_name;`（仅 crate 内用，垫片 glob 不带出）；`mod roots;` + `pub use roots::{AppDirs, DirError};`（与今日一致）；`form` / `fs_stats` / `registry` / `webview_profile` 保持 `pub mod`；`pub use form::strip_verbatim_prefix;` 保留。垫片 glob 只转发 pub 项，app 侧可见面与今日完全相同 |
| M6 | `assistant-config` 不新增任何依赖（N16）；`app_dirs` 迁入后不得出现 `tauri::` / `use tauri` / `assistant_storage` / `assistant_agent` **代码引用**（`registry.rs:225` 的 owner 字面量 `"tauri-plugin-log"` 是目录归属标签，保留） |
| M7 | 消环后全仓不得存在 `app_dirs` ↔ `cmd/storage` 的模块级双向引用（G4） |
| M8 | 迁入后 crate 内部路径改写：`roots.rs:4` 的 `assistant_config::constant::APP_IDENTIFIER` → `crate::constant::APP_IDENTIFIER`；`registry.rs:10-11` 的 `assistant_config::{conf_group::ConfGroup, app_conf::AppConf, mascot_conf::MascotConf, orb_conf::OrbConf}` → `crate::{...}`（共 3 处 `use` 行）。理由：文件从「外部消费者」变成「本 crate 成员」，保留 `assistant_config::` 会变成自引用路径 |
| M9 | **V22 / V24 两个反向断言测试搬出 `registry.rs`**：`owner_labels_are_not_routing_tokens`（V22）与 `core_sources_have_no_optional_entry_knowledge`（V24）迁到 `src-tauri/tests/app_dirs_contract.rs`，路径改两处：① `MANAGED_ROOTS` 经垫片取 `assistant_app::app_dirs::registry::MANAGED_ROOTS`；② 扫描根 `src/app_dirs/registry.rs` → `../crates/assistant-config/src/app_dirs/registry.rs`，`src/cmd/storage/{sample,entries,inventory,reclaim}` 保持（仍属主 app）。两条硬理由：**(a)** `assistant-config/tests/structure.rs` 的 `config_crate_sources_do_not_mention_feature_ids` 扫描 `src/**` 全文（含 `#[cfg(test)]` 段），会命中 `"vault"` / `"Vault"` / `"assistant_vault"` 字面量而判红，且该测试无豁免机制；**(b)** V24 用 `env!("CARGO_MANIFEST_DIR")` 拼 `src/cmd/storage/*`，文件迁到 config 后这些子目录不存在，`collect_rs_files` 对不存在的目录直接 `return`（静默跳过）→ 覆盖面丢失却**假绿**。搬到 app 的集成测试同时解决 (a)(b)，且语义上这两条本就跨两 crate，属 app 级不变量 |

### 4.3 迁移契约（insert）

| 编号 | 契约 |
|---|---|
| K1 | 落点 `crates/assistant-agent/src/chat_insert.rs`，`assistant-agent/src/lib.rs` 新增 `pub mod chat_insert;`；公开面为 `InsertedMessages` / `InsertChatInput` / `insert_chat_messages` / `is_content_empty`（`pub(crate)` 改 `pub`），`extract_attachment_ids` 保持私有（N14） |
| K2 | `insert_chat_messages` 的返回类型改为 `Result<InsertedMessages, ChatInsertError>`；`ChatInsertError` 定义在 `assistant-agent/src/error.rs`，变体见 §3.4；另加 `impl From<String> for ChatInsertError`（→ `Internal`），与 `From<String> for AgentError` 同构，让存储层 `Result<_, String>` 站点用裸 `?` 即可，diff 里只剩真正的语义改写 |
| K3 | 错误映射逐字符等价（app 侧新增 `command_error_from_chat_insert`）：`ConversationFull` → `Validation` + `t("chat.conversation_full")`；`ConversationNotFound` → `ConversationNotFound` + `t("error.conversation_not_found")`（两处站点合一）；`ProviderNotFound` → `ProviderNotFound` + `t("error.provider_not_found")`；`BranchPointNotFound{id}` → `ConversationNotFound` + `format!("Branch point message {} not found", id)`；`Storage(e)` → `command_error_from_storage(e)`；`Internal(m)` → `CommandErrorDto::internal(m)` |
| K4 | `command_error_from_storage` / `translate_storage_error` 留主 app（J9）。域侧按错误类型分流：**唯一** `StorageError` 站点是 `is_conversation_full`（行 70）→ `ChatInsertError::Storage(e)`；存储层其余函数返回 `Result<_, String>` → `ChatInsertError::Internal(e)`（字符串原样、不 `to_string()`）；`rusqlite` 直返（如 `unchecked_transaction`，行 102）→ `ChatInsertError::Internal(e.to_string())`。三路都**保持**现状的码口径（X6） |
| K5 | `chat_insert.rs` 零 `assistant_protocol` / `CommandErrorDto` / `CommandErrorCodeDto` / `assistant_i18n` 引用；`crate::protocol` 垫片问题随之消失 |
| K6 | `assistant-agent/Cargo.toml` 的 `[dependencies]` 仅新增 `rusqlite = { workspace = true }`、`uuid = { workspace = true }`（N15）；dev-deps 不变 |
| K7 | 调用点 2 处：① `cmd/agent/mod.rs:205-217` 的 `and_then` 闭包改为 `assistant_agent::chat_insert::{insert_chat_messages, InsertChatInput}` 并在闭包内补 `.map_err(command_error_from_chat_insert)`（外层 `Result` 的错误类型是 `CommandErrorDto`，`ChatInsertError` 不能直通）；② `cmd/agent/mod.rs:291` 的 `super::chat::insert::is_content_empty` 改 `assistant_agent::chat_insert::is_content_empty`。`cmd/chat/mod.rs` 删 `pub(crate) mod insert;`；`cmd/chat/` 目录保留（`#[command]` 与 `AppHandle` 仍在此） |
| K8 | 内联测试（446–724 行）整体随迁到 `chat_insert.rs` 的 `#[cfg(test)]`，`use super::*` 与断言不变（N14 / N15） |

---

## 5 改动面

### 5.1 crypto（P1）

| 文件 | 改动 |
|---|---|
| `crates/assistant-crypto/Cargo.toml` | `[features]` 重写（F1）；11 个依赖加 `optional = true`（F2） |
| `crates/assistant-crypto/src/lib.rs` | 3 行模块 gate（F3） |
| `crates/assistant-crypto/tests/{api_key,vault_crypto,totp}.rs` | 首行各加 1 行文件级 `#![cfg(feature = ...)]`（F7） |
| `crates/assistant-vault/Cargo.toml` | 加 `features = ["vault_crypto"]`（F5） |
| `crates/assistant-security/Cargo.toml` | 同上 |
| 其余源码 | **零改动**（模块内部不感知 feature） |

### 5.2 app_dirs（P2）

| 文件 | 改动 |
|---|---|
| `crates/assistant-config/src/app_dirs/{risk,dir_name,form,fs_stats,registry,roots,webview_profile}.rs` | 新增目录；后 6 个文件 `git mv` 进来，`risk.rs` 新建（承接 `RiskTier` 定义）；`roots.rs` / `registry.rs` 的 3 处 `assistant_config::` 路径改 `crate::`（M8） |
| `crates/assistant-config/src/app_dirs/registry.rs` | 删除 V22 / V24 两个测试（搬至 app 集成测试，M9） |
| `crates/assistant-config/src/lib.rs` | 加 `pub mod app_dirs;` |
| `src-tauri/src/app_dirs/mod.rs` | 改为垫片（M4）；其余 6 文件删除 |
| `src-tauri/src/cmd/storage/section.rs` | 删 `RiskTier` 定义，加 `use crate::app_dirs::risk::RiskTier;` |
| `src-tauri/src/cmd/storage/{inventory/classify.rs, entries/view.rs, entries/eligibility.rs, entries/assemble.rs}` | import 行改路径 |
| `src-tauri/src/feature_plugins/vault_plugin.rs` | 5 处全限定路径改 `crate::app_dirs::risk::RiskTier` |
| `src-tauri/tests/app_dirs_contract.rs` | 新增 V22 / V24 两个测试（M9），扫描根指向 `../crates/assistant-config/src/app_dirs/registry.rs` |
| `src-tauri/tests/support/fake_section.rs`、`src-tauri/tests/storage_breakdown.rs` | import / 全限定路径改指新位置 |

### 5.3 insert（P3）

| 文件 | 改动 |
|---|---|
| `src-tauri/crates/assistant-agent/src/chat_insert.rs` | 新建（`git mv` 自 `src/cmd/chat/insert.rs`） |
| `src-tauri/crates/assistant-agent/src/error.rs` | 新增 `ChatInsertError` |
| `src-tauri/crates/assistant-agent/src/lib.rs` | 加 `pub mod chat_insert;` |
| `src-tauri/crates/assistant-agent/Cargo.toml` | 加 `rusqlite` / `uuid`（K6） |
| `src-tauri/src/cmd/mod.rs` | 新增 `command_error_from_chat_insert` |
| `src-tauri/src/cmd/agent/mod.rs` | 调用点改写（K7） |
| `src-tauri/src/cmd/chat/mod.rs` | 删 `mod insert` |
| `src-tauri/src/cmd/chat/insert.rs` | 删除 |

---

## 6 外围改动

| 编号 | 改动 | 说明 |
|---|---|---|
| W1 | `src-tauri/tests/storage_breakdown.rs:559` | 路径常量改 `../crates/assistant-config/src/app_dirs/registry.rs`；G8「`E` 字面量只在 registry.rs」的语义不变 |
| W2 | `src/features/__tests__/coreBoundary.test.ts` | **只删 1 个条目，不改扫描根**：`FEATURE_FOOTPRINT_ALLOWLIST.vault` 中 `file: "src-tauri/src/app_dirs/registry.rs"` 那条（reason 以「V22 / V24 的反向断言」开头）整体删除。理由：两条反向断言已搬出 `registry.rs`（M9），该文件迁入 config 后不再含 `vault` 字面量 → 该条目成为**死豁免**（第 441-449 行的 dead-marker 断言会判红），必须删而非改路径。`CORE_SCAN_ROOTS` **不追加** `src-tauri/crates/assistant-config/src`：追加后 config 源码本已零命中（N9），且新增扫描面只会引入无谓维护成本 |
| W3 | 9 个文件的 `RiskTier` 引用 | 见 M2 |
| W4 | 前端业务代码 | **零改动**；`contract:verify` 无差异 |
| W5 | 其余集成测试（`app_dirs_contract` / `storage_reclaim` / `storage_inventory` / `startup_contract`） | 经垫片**零改动**；`startup_contract` 的 G3（`AppDirs::resolve()` 单点）不受影响。`fake_section.rs` 与 `storage_breakdown.rs` 不在此列（两者有 `RiskTier` 引用，见 W3） |
| W6 | `src-tauri/tests/app_dirs_contract.rs` | 承接 M9 的两个测试。该文件不在 `CORE_SCAN_ROOTS`（只有 `src/settings` / `src/features` / `src-tauri/src`）内，且 `isTestArtifact()` 对 `src-tauri/tests/` 恒真 → 含 `"vault"` 字面量不会判红 |

---

## 7 门禁

新增门禁一律为**源码 / 元数据扫描**（`scripts/*.mjs`），纯文件读取、无网络、无构建产物，与既有 `check-cmd-thin` / `assert-feature-absent` / `feature-bundle-guard` / `assembly_contract` 并列。

| 编号 | 门禁 | 断言 | 现状基线 |
|---|---|---|---|
| G1 | crypto 依赖面锁（新 `assert-crypto-shed.mjs`） | 静态读 `assistant-crypto/Cargo.toml`：`default == ["api_key"]`；`api_key` 的 `dep:` 集合 == `{machine-uid}`；`vault_crypto` 的 `dep:` 集合 == LOCKED 10 项；`optional = true` 的包集合 == 两者并集；5 个共用包不带 `optional` | 现状**全不成立**（无任何依赖面 gate，N2） |
| G2 | 声明图闭包（同脚本） | 用 `cargo metadata --no-deps` 的**声明**边（成员 → 依赖成员的 `features` 列表）建图，断言三条：① **只有** `assistant-vault` / `assistant-security` 对 `assistant-crypto` 的声明含 `vault_crypto`，其余成员（含主 app 的 `[features]` 表）一律不含——主 app 的 `vault` 特性只列 `dep:assistant-vault` / `dep:assistant-sync` / `dep:assistant-security`，不写 `assistant-crypto/vault_crypto`；② 该两成员**必须**含（漏声明会让 default 态编译失败，提前拦截）；③ **主 app 的 `vault` 特性必须含 `dep:assistant-vault`**（`cmd/vault/**` 的 `assistant_crypto::vault_crypto` 引用靠这条特性统一才能编译，见 §3.2「隐式前提」；缺了会在 `vault` 开启态直接编译失败） | 现状① 成立（无人声明，feature 不存在）② 不适用（feature 未定义）③ 成立（`vault` 已含 `dep:assistant-vault`）→ P1 落地后①②才成立；脚本从元数据动态生成，不硬编码成员名 |
| G3 | 构建级旁证（**实测后定档**） | `cargo tree -p assistant-app --no-default-features -e normal -i <8 个 vault-only 包>` 应全部报「nothing depends on」 | 若 `cargo tree -p` 同样受 workspace 统一影响（N13），**删本条**、只留 G1 / G2，并在 §13 记录实测结论 |
| G4 | app_dirs 归属（新 `assert-app-dirs-owner.mjs`） | `src-tauri/src/app_dirs/` 只含 `mod.rs`，且其非注释行仅 1 行 `pub use assistant_config::app_dirs::*;`；`assistant-config/src/lib.rs` 含 `pub mod app_dirs;`；`src-tauri/src/lib.rs` 含 `pub mod app_dirs;`（垫片仍被主 app 挂载，删掉后本门禁其余断言仍绿但全仓引用断）；全仓 `pub enum RiskTier` **唯一**出现于 `crates/assistant-config/src/app_dirs/risk.rs`；`crates/assistant-config/src/**` 无 `crate::cmd` 路径、无 `tauri::` / `use tauri` **代码引用**（`"tauri-plugin-log"` 这类 owner 字面量不算，见 N18）、无 `assistant_storage` / `assistant_agent` 引用 | 现状 4 项全红（N8 / N9 / N7），第 5 项（`lib.rs` 挂载）成立 |
| G5 | 命令层薄（扩展既有 `check-cmd-thin.mjs`） | ① 扫描根 `MAIN_APP_SRC` 不变（`insert.rs` 迁出后主 app 自然无命中）；② 新增扫描根 `crates/assistant-agent/src`，把「SQL / `conn.prepare|query*|execute*` 只允许在 storage」的既有口径扩展到 agent 域侧；③ 新增域侧词表断言：`crates/assistant-agent/src/**` 无 `assistant_i18n`、无 `CommandErrorDto` / `CommandErrorCodeDto` | 已实测：`node scripts/check-cmd-thin.mjs` 现状绿（主 app 170 文件 / storage 26 文件），且 `insert.rs` 在现有扫描根内**零命中** → ②③ 扩展后直接绿；agent 源码对 SQL / rusqlite 亦零命中；`chat_insert` 只用到 `conn.unchecked_transaction()`（不在 `RUSQLITE_CALL` 词表内，属事务边界而非 DML，允许） |
| G6 | insert 归位（同脚本） | `src/cmd/chat/insert.rs` 不存在；`crates/assistant-agent/src/chat_insert.rs` 存在；`cmd/chat/mod.rs` 无 `mod insert`；`cmd/agent/mod.rs` 的调用点为 `assistant_agent::chat_insert::`（`insert_chat_messages` 与 `is_content_empty` 各 1 处） | 现状红（文件仍在命令层） |
| G7 | 关闭态不回退（沿用） | `feature-bundle-guard` + `assert-feature-absent` + `assembly_contract` 在 slim 态全绿；core 足迹冻结的扫描根**不变**（`src-tauri/src` 仍在表内），`crates/assistant-config/src` **不入表**（理由见 W2） | 现全绿，改造后必须仍全绿 |
| G8 | 路径断言同步 | `tests/storage_breakdown.rs` 的 registry 路径指向新位置后仍绿；`tests/app_dirs_contract.rs` 承接 V22 / V24 后仍绿；`startup_contract` 的 `AppDirs::resolve()` 单点断言仍绿 | 现绿，路径未同步会红（W1 / W6） |
| G9 | 契约与文档新鲜度 | `npm run contract:gen` 后 `contract:verify` 无差异；`npm run docs:index -- --summary` 快照更新 | 现状绿 |

---

## 8 不变式

| 编号 | 不变式 |
|---|---|
| I1 | 公开路径不变：`assistant_crypto::{api_key, vault_crypto, error}`（feature 开启时）、`assistant_app::app_dirs::*`、命令名 / 事件名 / DTO 形状 |
| I2 | 不引入新环：crate 依赖图、crate 内模块图都无环（消环后 `app_dirs` 不再引用 `cmd`） |
| I3 | 关闭态产物不新增任何特性字符串或 chunk；slim 态 CI 流程与判定口径不变（J11） |
| I4 | 错误码与文案逐字符等价：`insert.rs` 迁移前后，同一失败场景的 `code` 与 `message` 完全一致（K3 / X6 / X7） |
| I5 | 纯搬移与行为等价改写分开提交（J10 / CODE-SPLIT-PRINCIPLE §7）；搬移提交必须测试全绿 |
| I6 | 不新增 `as unknown as`，不引入 `Record<string, unknown>` 中转 |
| I7 | 不新增运行时机制：不引入 DI、服务定位器、运行时注册表反射 |
| I8 | 每阶段可独立回滚：任一阶段回滚不要求回滚其它阶段 |

---

## 9 验收

| 编号 | 验收项 | 判定 |
|---|---|---|
| A1 | crypto 依赖面可裁剪 | slim 态（`--no-default-features`，vault 关闭）下 8 个 vault-only 依赖（§3.2 列表）不在构建计划内；default 态全仓测试全绿 |
| A2 | crypto 消费者零改写 | app / vault / security 的 `assistant_crypto::*` 引用行零改动；仅 2 个 Cargo.toml 加 `features`（F5） |
| A3 | 环消失 | `app_dirs` ↔ `cmd/storage` 模块级双向引用计数 = 0；`app_dirs` 内无 `crate::cmd` |
| A4 | app_dirs 下沉完成 | 7 文件在 `assistant-config`；`src/app_dirs/` 仅剩垫片；生产代码 70 处 / 40 文件引用零改动；集成测试改动仅限 W1（1 处路径常量）、W3（`fake_section.rs` / `storage_breakdown.rs` 的 `RiskTier` 引用）、W6（`app_dirs_contract.rs` 新增 2 个测试）三处 |
| A5 | insert 归位 | `chat_insert` 在 agent；`cmd/chat/insert.rs` 删除；错误码 + 文案逐字符一致（I4）；内联测试随迁后全绿 |
| A6 | 门禁全绿 | G1–G9 在默认态与 slim 态下均通过 |
| A7 | 文档同步 | ① `crate-architecture.md`：§4.1 / §5.2 / §5.2.1 状态改「已落地」；**17 crate 基线订正**共 4 处（§1.1 第 35 行「16 个子 crate」、§1.2 标题与成员表、第 107 行「对 16 个子 crate 全部声明」、第 492 行「16 个子 crate 中只有 orb」），并补 `assistant-orchestrator` 条目（N1）；② `CODE-STRUCTURE.md`：3 处「16 个」改 17（§1 表格 / §2 图注 / §4.5 标题）、§4.5 依赖图补 `assistant-orchestrator` 边、`assistant-config` 职责行补「受管目录解析」、`assistant-agent` 职责行补「会话写入」；③ 本规格 §2 标注为快照、不追改 |
| A8 | 前端零改动 | `src/**` 除 `coreBoundary.test.ts` 删 1 条 allowlist 条目（W2）外无改动；`contract:verify` 无差异 |

**验收不以编译耗时作为通过条件**（J1）：P1 的收益以「slim 态依赖包集合变化」为准，实测耗时只记录进任务清单，不回头改设计。

---

## 10 明确不做

| 编号 | 不做 | 理由 |
|---|---|---|
| X1 | 不把 `api_key` / `vault_crypto` 提升为 `config/features.json` 的清单特性 | 它们是依赖面划分，不是用户可开关的能力；进清单会牵动关闭态探针与前端特性清单（J2） |
| X2 | 不做函数级 feature gate | 同一文件可见性随 feature 碎裂，可读性与可测性双降；模块级 3 行足够（F4） |
| X3 | 不新建 crate（不为 `app_dirs` 建 `assistant-dirs`、不为 `insert` 建 `assistant-chat`） | `app_dirs` 的外部依赖面已被 config 完全覆盖；`insert` 与 agent 的 turn 语义同域（J5 / J7） |
| X4 | 不把 `app_dirs` 拆成 config 内的二级模块组 | 7 文件同构搬移即可，二级切分只增文件数，收益不确定（J5） |
| X5 | 不在主 app 保留 `app_dirs` 的实现副本 | 两份实现必然漂移；垫片只允许 1 行转发（G4） |
| X6 | 不在迁移时顺手改 `StorageError` 失败的码口径 | 现状一律 `Internal`；改成 `command_error_from_storage` 的分码属于 wire 行为变更，需另立规格（K4） |
| X7 | 不修 `BranchPointNotFound` 的英文硬编码文案 | 现状 `format!("Branch point message {} not found", id)` 无 i18n 键；修它要新增键 + 双语对齐，属独立缺陷（I4 只要求等价） |
| X8 | 不改 `command_error_from_agent` / `translate_agent_error` | 与本规格三项无关，已有唯一调用者（N17） |
| X9 | 不按行数设目标，不做「凑行数」的机械切分 | 行数不是判据（J1） |
| X10 | 不调整 `assistant-storage::dto_bridge` | 本规格不下沉任何 DTO 映射（J9） |

### 10.1 不做项的重开条件

X 表多数是原则性拒绝（X1–X3、X5、X9、X10）——判据不成立，不需要触发条件。三项带时间性的「暂不」必须给触发条件：

| 编号 | 重开触发条件 | 承接 |
|---|---|---|
| X4 | `assistant-config` 的 `app_dirs` 出现 ≥2 个独立变化方向（如「目录登记」与「统计采集」由不同批次改动） | 本规格后续批次或另立规格 |
| X6 | 前端出现按 `code` 分支的错误展示需求（而非按 `message` 渲染） | 另立规格（I62 错误码契约域） |
| X7 | `assistant-i18n` 的 `t()` 支持参数插值（`t(key, args)`）落地 | 本规格后续批次 |

---

## 11 风险

| 编号 | 风险 | 应对 |
|---|---|---|
| R1 | N13 的元数据行为让「依赖图裁剪」无法用 `cargo metadata` 断言 | G1 静态锁 + G2 声明图闭包双保险；G3 构建级旁证**实测后定档**，不可行则删条并记录 |
| R2 | G2 若硬编码「3 个消费者」，未来新增 crypto 消费者会漏检 | 脚本从 `cargo metadata --no-deps` 动态生成声明图，不写成员名常量 |
| R3 | 垫片可能演变为「垃圾桶」（有人往里加逻辑） | G4 断言 `src/app_dirs/mod.rs` 非注释行恰 1 行 |
| R4 | `RiskTier` 归位后语义漂移（storage 侧仍按风险排序 / 确认级别分档） | 定义原样搬移，不改 derive / 变体；9 处引用只改路径（M2）；A3 以「定义唯一 + 引用全解析」判定 |
| R5 | `insert.rs` 的 29 处错误构造机械改写易漏 | 逐站点对照表（K3 的 6 行映射）写入任务清单，每处标注原行号；A5 以 code + 文案逐字符断言 |
| R6 | 内联测试随迁后依赖 app 私有 helper | N14 / N15 实测：测试只用 `tempfile` + `assistant_storage::db::init_db`；若仍有遗漏，替换为 storage 造库并在任务清单记录 |
| R7 | 纯搬移 diff 巨大，掩盖语义漂移 | 分提交（纯搬移 / 行为等价改写 / 门禁），每步测试全绿（I5） |
| R8 | `storage_breakdown.rs` 的 G8 在新路径下扫不到 `E` 字面量而**假绿** | 同批改路径常量并跑一次全量；断言「文件存在且命中 ≥1 处」而非仅「无违规」 |
| R9 | `registry.rs` 迁入 config 后触发 `assistant-config/tests/structure.rs` 的**硬断言**判红（`config_crate_sources_do_not_mention_feature_ids` 扫 `src/**` 全文，含 `#[cfg(test)]` 段，命中 `"vault"` / `"Vault"` / `"assistant_vault"`；该测试**无** allowlist 机制） | 采用 M9：把 V22 / V24 两个反向断言测试搬到 `src-tauri/tests/app_dirs_contract.rs`。**不**改 `structure.rs` 判定口径（它是「config 是特性无关叶子 crate」的核心不变量），也**不**给 config 侧加豁免机制 |
| R10 | `app_dirs` 迁入 config 后 config 的职责被稀释（配置 + 路径机制） | 两者同属「基础设施层」（crate-architecture §1.4）；若 config 后续再收第三类职责，按 X4 重开条件评估 |
| R11 | 单独跑 `cargo test -p assistant-crypto` 时默认态不编译 `vault_crypto` 与其测试，覆盖率下降且易误判为「测试变少」 | 在任务清单与 CI 说明里写明：`-p assistant-crypto` 需 `--features vault_crypto` 才是全量；workspace 级单次调用内特性统一，`cargo test --workspace` 仍覆盖全量（resolver = "2"） |

---

## 12 实施阶段

阶段顺序按 ROI 与风险递增排列。每阶段独立可回滚（I8），每阶段结束必须 G 全绿 + 既有测试全绿再进下一阶段。

| 阶段 | 内容 | 主要门禁 | 风险等级 |
|---|---|---|---|
| P0 | 基线复测：G1 / G2 / G4 的现状计数、87 处 / 48 文件 `app_dirs` 引用清单（其中生产代码 70 处 / 40 文件）、9 处 `RiskTier` 引用清单、29 处 `insert` 错误构造清单、G3 的 `cargo tree -p` 可行性实测 | 无（产出记录进任务清单） | 低 |
| P1 | crypto 依赖面切分：Cargo.toml 三分类 + `lib.rs` 3 行 gate + 两个消费者加 `features`；G1 / G2 落地，G3 定档 | G1 G2 (G3) | 低 |
| P2 | `app_dirs` 消环 + 下沉：`risk.rs` 新建、9 处引用改路径、6 文件搬移、垫片、M9 测试搬迁、W1 / W2 同步；G4 落地 | G4 G7 G8 | 中 |
| P3 | `insert` 迁移：`git mv` + `ChatInsertError` + `command_error_from_chat_insert` + 调用点改写 + 测试随迁；G5 / G6 落地 | G5 G6 | 中 |
| P4 | 文档同步与总检：A7 的两份文档订正（含 17 crate 基线）、G9 新鲜度、默认态 + slim 态全量 | G7 G9 | 低 |

阶段内的具体任务、勾选状态与实测记录见 [I87-crate-boundary-optimization-tasklist](./I87-crate-boundary-optimization-tasklist.md)。该清单是执行台账，本规格是口径；两者冲突以本规格为准。

---

## 13 修订记录

| 日期 | 修订 | 依据 |
|---|---|---|
| 2026-11-28 | 初版：三项边界改进的契约、门禁、验收与阶段 | `crate-architecture.md` §4.1 / §5.2 / §5.2.1；`compile-time-attribution.md` 依赖面实测；P0 基线复测 |
| 2026-11-28 | 二稿（发布前复核）：① N10 计数改为可复算的三段分解（87 / 48 = 生产 70 / 40 + 集成测试 15 / 6 + 2 处注释），并据此订正 J6 / §3.3 / A4 / §12 P0；② 修正 N2 源码文件数（4 → 6）；③ W5 与 A4 的「集成测试零改动」范围收窄（`fake_section.rs` / `storage_breakdown.rs` 因 `RiskTier` 必须改，`app_dirs_contract.rs` 因 M9 必须新增）；④ W6 的豁免依据改为「不在 `CORE_SCAN_ROOTS` 内」，而非「`isTestArtifact()` 生效」 | 逐文件 grep 复测（`app_dirs` 87 处 / 48 文件、`RiskTier` 9 文件、`assistant-crypto` 6 文件 / 16 依赖）；`coreBoundary.test.ts:41` 的 `CORE_SCAN_ROOTS` 实测 |
| 2026-11-28 | 三稿（实施前复核）：① §3.2 补记「主 app 的 `cmd/vault/**` 依赖特性统一」这条隐式前提，G2 增第 ③ 条断言（主 app `vault` 特性必须含 `dep:assistant-vault`）；② M3 措辞改为「6 个实现文件迁入 + config 侧新建 `mod.rs` + app 侧 `mod.rs` 原地改垫片」，消除与 M4 的「仅保留 `mod.rs`」表述冲突；③ G4 增第 5 项断言（`src-tauri/src/lib.rs` 仍含 `pub mod app_dirs;`）；④ P0-3 增 `dir_name` 专项核查（`pub(crate) mod` 不被垫片 glob 带出，属未验证假设） | `src-tauri/src/cmd/vault/{totp,reveal,hibp,entries,mod}.rs` 的 `assistant_crypto::vault_crypto` 实测 5 处；`src-tauri/Cargo.toml` 的 `vault` 特性实测含 `dep:assistant-vault` |
| 2026-11-29 | 四稿（暂缓决策）：§3.2 / §4.1 / §5.1 / §7 G1–G3（P1 编译门控）**标暂缓**——默认态依赖包实测 442 → 442（收益 0，`vault` 在 default 特性内且 vault / security 自身已直接声明 6 个同类依赖），slim 态仅 395 → 384（省 11 个纯 Rust 小包）；§3.4 / §4.3 / §5.3 / §7 G5–G6（P3 迁移）**标暂缓**（G5 现状即绿，搬移反而使 agent 公开面接触 `rusqlite::Connection`）；§5.2 / §5.2.1 的「下沉」**标暂缓**、仅保留「消环」（承接方 `assistant-config` 与 `app_dirs` 语义归属冲突）。执行状态见任务清单 | `cargo tree` 三态实测（442 / 442、395 / 384）；`assistant-vault` / `assistant-security` 的 `Cargo.toml` 直接依赖；`scripts/check-cmd-thin.mjs` 对 `insert.rs` 零命中 |
| 2026-11-29 | 五稿（范围补记）：本规格的候选筛选按「目录 / 三项」进行，**未逐文件扫 `adapters/` 与 `mcp/`**。逐文件复核了 7 个零 tauri 文件，**结论全部不搬**：`adapters/question/registry.rs`（① 拆出后消费者仍只有 app；② 现状已满足；③ 无重依赖；④ 并入已有 crate 不构成独立领域；命中负向条件「拆出后依赖边不变」；且属 IPC 交互语义）与 `adapters/permission_policy.rs`（④ 未达 300 行；`load/save_project_permissions` 属应用层文件 IO）按 `crate-architecture.md` §5 判据否决；`mcp/transport.rs`、`adapters/tool_exec.rs`、`tool_escalation.rs`、`orchestration/template.rs`、`screenshot/crop.rs` / `tool_setup.rs` 明确不做。另订正 `crate-architecture.md` §5.2.3 把 `question/registry.rs` 误归为「端口实现（实现 agent / storage 的 trait）」的描述错误（结论不变）。明细见该文件 §5.2.3 与任务清单「复核补充」 | 主 app 全部 182 个 `.rs` 的 `tauri::` 计数与 `use` 面逐文件核对；`crate-architecture.md` §1.4 分层视图与 §5 判据表（含负向条件）；`assistant-tools` / `assistant-orchestrator` / `assistant-protocol` 的 `Cargo.toml` 依赖面 |
| 2026-11-30 | 六稿（执行收尾回写）：① P0 基线复核——`assistant-crypto` 6 文件 / 16 依赖 / 仅 `slow-tests`（与 N2 一致）、3 个消费者（与 N4 一致）、`RiskTier` 9 文件（生产 7 / 38 处 + 测试 2 / 10 处，与 N9 的 9 文件一致）、`app_dirs` 复核 85 处 / 46 文件（2026-11-30 消环后按 grep 行计 96 行 / 49 文件；与 N10 的 87 / 48 快照不一致，§2 不追改）、`insert.rs` 错误站点 34 处；② **P2 消环已落地**，执行形态改为 `RiskTier` 归位 `src-tauri/src/app_dirs/registry.rs`（不新建 config 侧 `app_dirs/risk.rs`，M1 / M2 的 `crate::app_dirs::risk::RiskTier` 路径不适用），A3 环已消失（`src-tauri/src/app_dirs/` 内 `crate::cmd` 零命中）；③ A7 ① 的 17 crate 基线订正收口（`crate-architecture.md` §4.5 残留 1 处 16 → 17）；④ A7 ② 的 `CODE-STRUCTURE.md` 计数 / 依赖图 / `assistant-orchestrator` 条目已订正，两条职责行（`assistant-config` 补「受管目录解析」、`assistant-agent` 补「会话写入」）随 P2 下沉 / P3 解冻后再补；⑤ 关联的 I82 文档改为「（已归档）」纯文字引用 | 2026-11-30 复测：`app_dirs` 引用 `src-tauri/src` 40 文件 / `src-tauri/tests` 7 文件 / `crates/assistant-tools/src/sandbox/mod.rs` 1 处；`storage_breakdown` 14 / `startup_contract` 10 / `app_dirs_contract` 2 / `storage_reclaim` 19 / `storage_inventory` 14 全绿；`npm run check` 全绿 |