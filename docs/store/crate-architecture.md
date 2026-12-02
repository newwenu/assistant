# 后端 Crate 架构现状

| 项 | 值 |
|---|---|
| 更新日期 | 2026-11-29（crate 计数与规模按 `probe-structure.mjs` 当日复测刷新，补 `assistant-orchestrator`） |
| 数据来源 | 规模、文件数、模块清单、引用视图由 `scripts/probe-structure.mjs` 生成（依赖数与依赖边取自该脚本内嵌的 `cargo metadata` 结果）；编译耗时与依赖闭包取自 `docs/store/compile-time-attribution.md` |
| 关联文档 | `docs/store/compile-time-attribution.md`（编译耗时归属实测）、`docs/CODE-STRUCTURE.md`（前后端目录现状）、`docs/ARCHITECTURE.md`（组件职责） |
| 历史决策 | crate-architecture-analysis（已归档，施工记录，不再维护） |

本文只描述**当前事实**，不含目标架构与执行顺序。规划类内容写入 `docs/store/` 下的专项文档。

---

## 0. 数据口径

| 项 | 口径 |
|---|---|
| 行数 | **物理行**（等价 `wc -l`），由 `probe-structure.mjs` 输出；同表另列**非空行**（剔除纯空白行）。两者都含注释与内联测试，**不含** `tests/`、`target/` 产物 |
| 文件数 | `src/**/*.rs`（含 `lib.rs` / `mod.rs`），**不含** `tests/`；`build.rs` 由 `probe` 单列，**不计入**文件数与行数。主 app 取 `src-tauri/src/**/*.rs`（不含 `src-tauri/` 根的 `build.rs` 与 `examples/`） |
| 直接依赖数 | `cargo metadata` 中该 crate `kind = normal` 且**非 path**（第三方）的依赖条目数，**含 target 平台专属段**；不含 dev / build 依赖。workspace 内部 crate 依赖单列在「内部依赖」行 |
| 编译耗时 | 三次 `cargo clean + cargo build --timings` 的**中位数**，详见 `docs/store/compile-time-attribution.md` |
| 依赖边 | `Cargo.toml` 中显式声明的 workspace 内部 crate 依赖；不推断传递依赖 |

> 与 `docs/CODE-INDEX.md` 的差异（两处都不改口径，各自单源）：索引遍历 `src-tauri/` 下全部 `.rs`，把 4 个 `build.rs`（合计 127 行）与 `src-tauri/examples/analyze_dump.rs`（119 行）计入生产合计，并把测试替身（`assistant-agent` 的 `kernel/ports/test_doubles.rs` 894 行）单列、不计入生产合计；`probe` 只统计各 crate `src/**/*.rs`，`build.rs` 单列不入合计。两者行数计数函数一致（`wc -l` 语义），因此索引合计可精确由本文件推出：`115,808 − 894 + 127 + 119 = 115,160`，文件数同理 `625 − 1 + 4 + 1 = 629`。

---

## 1. 总览

### 1.1 规模

| 组成部分 | 文件数 | 行数 | 非空行 | 说明 |
|---|---|---|---|---|
| 主 app（`src-tauri/src`） | 182 | 28,943 | 26,201 | Tauri 命令层、`adapters` 端口实现、`app_dirs` 目录簿、`boot` 装配、`protocol` 垫片 |
| 17 个子 crate | 443 | 86,865 | 78,494 | 业务与基础设施（含 DTO 叶子 crate `assistant-protocol`；`assistant-agent` 的 894 行测试替身位于 `src/` 下，按路径口径计入） |
| **合计** | **625** | **115,808** | **104,695** | 与 `docs/CODE-INDEX.md` 的差额为 `build.rs` / `examples/` / 测试替身三类文件，见 §0 |

### 1.2 workspace 成员（17 个）

```
crates/assistant-config
crates/assistant-protocol
crates/assistant-orb
crates/assistant-providers
crates/assistant-agent
crates/assistant-storage
crates/assistant-i18n
crates/assistant-tools
crates/assistant-crypto
crates/assistant-security
crates/assistant-sync
crates/assistant-vault
crates/assistant-clock
crates/assistant-crash
crates/assistant-resource-probe
crates/assistant-serial
crates/assistant-orchestrator
```

主 app 自身为 workspace 根包 `assistant-app`。

### 1.3 依赖图

```
assistant-app  (根包, src/)
├── assistant-config        仅 ──→ assistant-protocol
├── assistant-i18n          无内部依赖
├── assistant-crypto        无内部依赖
├── assistant-orb           无内部依赖（唯一依赖 tauri 的子 crate）
├── assistant-crash         无内部依赖
├── assistant-tools         仅 ──→ assistant-protocol
├── assistant-storage       仅 ──→ assistant-protocol
├── assistant-providers     仅 ──→ assistant-protocol
├── assistant-clock         仅 ──→ assistant-protocol
├── assistant-serial        仅 ──→ assistant-protocol
├── assistant-resource-probe 仅 ──→ assistant-protocol
├── assistant-sync      ──→ （无内部依赖，被 vault 依赖）
├── assistant-security  ──→ assistant-crypto
├── assistant-agent     ──→ assistant-providers, assistant-storage, assistant-protocol
├── assistant-orchestrator ──→ assistant-storage
└── assistant-vault     ──→ assistant-crypto, assistant-sync, assistant-config
```

`assistant-protocol` 是**叶子 crate**（只依赖 `serde` / `serde_json` / `ts-rs`），被 app 与 8 个域 crate（agent / tools / storage / providers / config / clock / serial / resource-probe）依赖。

内部依赖边共 **15 条**（不含主 app）：

| 边 | 性质 |
|---|---|
| `assistant-security → assistant-crypto` | security 复用 crypto 的加密原语 |
| `assistant-vault → assistant-crypto` | vault 复用 crypto 的加密原语 |
| `assistant-vault → assistant-sync` | vault 用 sync 做 git 同步 |
| `assistant-vault → assistant-config` | vault 配置组复用 `ConfGroup` 机制层 |
| `assistant-agent → assistant-providers` | agent 调用 provider 发起请求 |
| `assistant-agent → assistant-storage` | agent 读写会话与工具历史 |
| `assistant-orchestrator → assistant-storage` | 编排引擎用 `StorageLedger` 落 run / 节点台账 |
| `assistant-agent → assistant-protocol` | agent 域类型 → wire DTO 桥接（`dto_bridge.rs`） |
| `assistant-tools → assistant-protocol` | 同上 |
| `assistant-storage → assistant-protocol` | 同上 |
| `assistant-providers → assistant-protocol` | 同上 |
| `assistant-config → assistant-protocol` | 同上 |
| `assistant-clock → assistant-protocol` | 时钟 DTO 走统一 wire 类型 |
| `assistant-serial → assistant-protocol` | 串口事件 DTO 走统一 wire 类型 |
| `assistant-resource-probe → assistant-protocol` | 采样结果 DTO 走统一 wire 类型 |

其余 crate（i18n / crypto / orb / crash / sync）为叶子节点；`protocol` 为纯叶子节点。**没有环，也没有跨层回指。**

#### 可选依赖与 feature 门控

主 app 对 17 个子 crate 全部声明，但其中 **5 个是 `optional = true`**，由三个 feature 激活：

```toml
[features]
default = ["vault", "timekeeper", "serial_debug"]
vault = ["dep:assistant-vault", "dep:assistant-sync", "dep:assistant-security"]
timekeeper = ["dep:assistant-clock"]
serial_debug = ["dep:assistant-serial"]
```

代码侧对应门控：`src/feature_plugins/vault_plugin.rs` / `serial_debug_plugin.rs` / `timekeeper_plugin.rs` 各带 `#[cfg(feature = "...")]` / `#[cfg(not(feature = "..."))]` 两个分支，`src/cmd/mod.rs` 的对应 `mod` 声明同样带 feature 门控。

因此 **vault / sync / security 与 clock / serial 各自构成可整体关闭的编译单元**：`--no-default-features` 一次移除五个，不需要额外处理声明与使用的分离问题。

#### 消费者分布（含主 app）

| crate | 上游消费者 | 数量 |
|---|---|---|
| `assistant-protocol` | app / agent / tools / storage / providers / config / clock / serial / resource-probe | 9 |
| `assistant-crypto` | app / security / vault | 3 |
| `assistant-config` | app / vault | 2 |
| `assistant-providers` | app / agent | 2 |
| `assistant-storage` | app / agent | 2 |
| `assistant-sync` | app / vault | 2 |
| `assistant-agent` | app | 1 |
| `assistant-orchestrator` | app（`adapters/orchestration/*`、`cmd/orchestration/*`、`boot/build/orchestration.rs`、`boot/access.rs`、`cmd/agent/mod.rs`） | 1 |
| `assistant-security` | app（仅 `cmd/vault/*`） | 1 |
| `assistant-vault` | app（仅 `cmd/vault/*`） | 1 |
| `assistant-tools` / `orb` / `crash` / `i18n` / `clock` / `serial` / `resource-probe` | app | 1 |

### 1.4 分层视图

| 层 | crate | 特征 |
|---|---|---|
| 契约层 | protocol | 纯 wire 类型 + `ts-rs` 生成，零业务语义、零 tauri |
| 基础设施层 | config / i18n / crypto / storage / crash / tools | 无业务语义，可被任意上层复用 |
| 能力层 | providers / orb / sync / clock / serial / resource-probe | 单一外部能力封装 |
| 领域层 | agent / security / vault / orchestrator | 含业务规则，内部可再分模块 |
| 应用层 | assistant-app | 仅做 IPC、编排、状态装配 |

---

## 2. 逐 crate 现状

### 2.1 assistant-config

| 项 | 值 |
|---|---|
| 行数 / 文件 | 1,102 / 12 |
| 直接依赖 | 5（`serde` `serde_json` `serde_ignored` `log` `dirs`） |
| 内部依赖 | `assistant-protocol`（`dto_bridge`：配置组 DTO 桥接） |
| feature | `slow-tests`（仅测试用） |
| 模块 | `app_conf` `atomic_write` `ball_geometry` `conf_group` `constant` `json_config` `mascot_conf` `orb_conf` `shortcut` `window_spec` `dto_bridge` |

配置机制库：提供 `ConfGroup` 机制层（加载策略、原子写入、`apply_patch`）与三个核心配置组的 schema，纯 JSON 配置读写，不依赖 tauri，也不依赖任何业务 crate。只提供配置机制，vault 配置 schema 位于 `assistant-vault/src/conf.rs`，因此机制层与各特性仍是零耦合的。对 `assistant-protocol` 的唯一依赖是 `dto_bridge`（wire DTO 桥接按孤儿规则归 owner crate，见 §2.13）。

### 2.2 assistant-i18n

| 项 | 值 |
|---|---|
| 行数 / 文件 | 143 / 1（`src/lib.rs`；`build.rs` 另 16 行，见下行） |
| 直接依赖 | 1（`serde_json`） |
| 内部依赖 | 无 |
| build.rs | 有（16 行，生成语言目录 revision 常量） |
| 导出 | 无 `pub mod`，纯函数 + 常量（`DEFAULT_LOCALE`、`SHIPPED_LOCALES`、`text`、`t`、`t_with_args`、`format_text`、`set_locale`、`current_locale`、`locale_code`、`init_global`） |

单文件 crate（`lib.rs`）。`zh-CN.json` / `en-US.json` 通过 `include_str!` 在编译期嵌入，运行时零 IO。

### 2.3 assistant-crypto

| 项 | 值 |
|---|---|
| 行数 / 文件 | 1,224 / 6 |
| 直接依赖 | 16（`serde` `log` `thiserror` `aes-gcm` `chacha20poly1305` `argon2` `hkdf` `zeroize` `subtle` `base64` `data-encoding` `rand` `sha2` `machine-uid` `hmac` `sha1`） |
| 内部依赖 | 无 |
| feature | `slow-tests`（仅测试用）；**无依赖面 feature 切分** |
| 模块 | `api_key` `error` `vault_crypto`（含 `totp` `types`） |

**这是全库唯一被两个业务方向共用的加密 crate**，但两个模块的依赖需求并不相同：

| 模块 | 消费者 | 需要的依赖 |
|---|---|---|
| `api_key` | 主 app（provider / compaction / chat） | `aes-gcm` `base64` `rand` `sha2` `machine-uid` |
| `vault_crypto` | `assistant-vault` | `argon2` `hkdf` `chacha20poly1305` `subtle` `data-encoding` `hmac` `sha1` `zeroize` |

`assistant-crypto` 是主 app 的**非可选**依赖，而 crate 内没有按依赖面切分的 feature，因此即使 `--no-default-features`（vault 三件套全部关闭），主 app 仍会编译 `argon2` / `hkdf` / `chacha20poly1305` 等约 10s 的依赖。这是**当前唯一一处已识别的、可通过 crate 内 feature 切分解决的浪费**（详见 `docs/store/compile-time-attribution.md` §7）。

### 2.4 assistant-storage

| 项 | 值 |
|---|---|
| 行数 / 文件 | 6,070 / 26 |
| 直接依赖 | 11（含 `rusqlite`、`tokio`） |
| 内部依赖 | `assistant-protocol`（`dto_bridge`：wire DTO 桥接） |
| build.rs | 有（8 行，Windows 链接 crypt32/advapi32/ws2_32/user32） |
| feature | `slow-tests`（仅测试用） |
| 模块 | `agent_modes` `attachment_store` `content_codec` `db` `dto_bridge` `error` `migrations` `providers` `token_usage` `workspaces`；`conversations`（`branch` `compression` `crud` `msg_ops` `ops` `tree_ops`）；`ops`（`ledger` `permission`）；`tools`（私有聚合：`mcp_servers` `tool_favorites` `tool_history`） |

会话、附件、工具历史、agent 模式的 SQLite 持久化。`rusqlite` 走 `bundled-sqlcipher`（`workspace.dependencies` 中声明 `features = ["bundled-sqlcipher"]`）。`conversations/` 与 `tools/` 均为分组产物，`lib.rs` 以 `pub use` 保持原公开路径。

**重要事实**：主 app 自身也直接依赖 `rusqlite`。实测直接使用点为 `src/db_state.rs`（`DbState(pub std::sync::Mutex<rusqlite::Connection>)`）、`src/adapters/{input_source,message_store,permission_store}.rs`、`src/tool_setup.rs`、`src/cmd/{mod,chat/insert}.rs`、`src/cmd/conversation/{detail,detail_dto,export,to_dto}.rs`、`src/cmd/permission/{audit,grants}.rs`（共 13 文件）。因此 `rusqlite` + `libsqlite3-sys`（合计约 10.3s）是**主功能固定成本，排除 vault 也无法省掉**。

### 2.5 assistant-providers

| 项 | 值 |
|---|---|
| 行数 / 文件 | 10,453 / 49 |
| 直接依赖 | 12（`reqwest` `tokio` `tokio-util` `futures` `async-stream` `bytes` `urlencoding` `eventsource-stream` 等） |
| 内部依赖 | `assistant-protocol`（`dto_bridge`） |
| feature | `internal-tests`、`slow-tests`（仅测试用） |
| 模块 | `base` `capability` `dto_bridge` `diagnostics` `model_catalog` `sse_log` `trace` `vision`；`client`（`error` `quirks`）；`stream`（`inline_think` `stats` `timeout`）；`types`（`chat_delta` `config` `message` `tool` `unified`）；`openai`（`chat` `discovery` `message_converter` `responses_stream` `responses_types` `stream` `types`）；`anthropic`（`discovery` `request` `stream` `types` + `message_converter/{messages,tools}`）；`gemini`（`code_assist` `discovery` `request` `stream` `types` + `message_converter/{messages,schema,tools}`） |

行数第三、文件数第三的 crate（10.3k 行、48 文件）。承载三家 LLM 的请求构造、SSE 流解析、工具调用累积、视觉输入。业务依赖只有 `assistant-protocol` 的 wire DTO 桥接（`dto_bridge`），不依赖任何其他业务 crate，是纯能力层。

### 2.6 assistant-agent

| 项 | 值 |
|---|---|
| 行数 / 文件 | 10,193 / 47（含 `src/kernel/ports/test_doubles.rs` 894 行测试替身；扣除后为 9,299 / 46，与索引口径一致） |
| 直接依赖 | 14（含 `image`、`pdf-extract`） |
| 内部依赖 | `assistant-providers`、`assistant-storage`、`assistant-protocol`（`dto_bridge`） |
| feature | `slow-tests`、`test-doubles`（仅测试用） |
| 模块 | `chat_options` `compaction` `dto_bridge` `error` `multimodal`（含 `normalization` `pdf_text`）`prompt_builder` `provider_config` `request_projection` `token_estimate`；`agent`（`ladder` `middleware` `node_event` `round_executor` `stop` `tool_call` `tool_event` + `loop_executor/{budget,call,execute,persist,terminal}`）；`kernel`（`ids` `limits` `request` `tasks` + `ports/{test_doubles}` + `turn/{emit,outcome,persist,phase,runner,state,stream}`） |

会话编排层：把用户输入 + 历史 + 工具结果组装成 provider 请求，并把结果落回 storage。`image`（9.8s）与 `moxcms` / `pfxm` / `png` / `tiff` 等图像栈由该 crate 的 `multimodal` 引入；`pdf-extract` 服务于 `multimodal/pdf_text`。图像归一化（原根模块 `normalization`）与 PDF 文本抽取（原根模块 `pdf_text`）均已归入 `multimodal/`，根模块不再直接持有。`kernel/turn/` 与 `agent/loop_executor/` 均为分组产物，`kernel/mod.rs` 以 `pub use turn::{...}` 保持原路径。

### 2.7 assistant-tools

| 项 | 值 |
|---|---|
| 行数 / 文件 | 31,464 / 130 |
| 直接依赖 | 22（`async-trait` `dashmap` `chardetng` `encoding_rs` `ignore` `globset` `grep-searcher` `grep-regex` `tempfile` `trash` `windows` `libc` `landlock` 等） |
| 内部依赖 | `assistant-protocol`（`dto_bridge`） |
| 模块 | `contract`（`args` `catalog` `context` `definition` `escalation` `footer` `output` `result` `sandbox` `scratch` `test_support` `trait` + `path/{args,membership,protected,resolve}` + `storage/{naming,retention,tree}`）、`runtime`（`exec` `pipeline` `policy` `question` `registry` + `compact/{access,anchor,envelope,error_kind,head,preview,text,truncation,types}` + `gateway/{approval_key,context,decision,stores,testing}` + `storage/{preview,receipt,sink}`）、`mcp`（`bridge/{call,defs,naming}` `manager/{lifecycle,types}` `stdio/{client,codec,stderr,transport}`）、`os`（`shared/{fs_util,process_output,scope,text_encoding,walk}` `tools/{agent_ask_user,agent_glob,agent_list,agent_mkdir,agent_move,agent_delete/{attrs,exec,scan,target,trash},agent_edit/{apply,locate,normalize,report,text},agent_grep/{outcome,probe,render,request,search,sink},agent_read/{window},agent_write/{atomic,encoding,lines,preview},fs_link/{check,create,validate}}`）、`sandbox`（`linux` `macos` + `windows/{acl}`）、`dto_bridge` |
| 平台依赖 | Windows：`windows`（声明于 `[target.'cfg(windows)'.dependencies]`） |

工具契约、执行运行时与平台适配（文件读写/编辑/搜索、链接、编码探测、MCP 桥接、沙箱）。全库最大 crate。`windows` crate 的实际使用点集中在 `sandbox/windows/`（`mod.rs` + `acl.rs`），feature 归属见 §3.4。

**模块边界（I82 P3a 消环后）**：`contract` 是 `runtime` 与 `os` 两侧的公共底座，自身不引用任何实现侧模块（`crate::(os|runtime|sandbox|mcp)::` 计数为 0）；`runtime/**` 与 `os/**` 之间双向引用计数亦为 0。`contract` 仍是 crate 内私有模块（`mod contract;`），既有公开短路径由 `lib.rs` 的 `pub use` 转发保持不变。

### 2.8 assistant-orb

| 项 | 值 |
|---|---|
| 行数 / 文件 | 444 / 4 |
| 直接依赖 | 2（`log` `tauri`） |
| 内部依赖 | 无 |
| 模块 | `geometry` `hover` `placement` |

**唯一直接依赖 `tauri` 的子 crate**。精确耦合点是 `src-tauri/crates/assistant-orb/src/placement.rs` 的 `get_available_screens(app: &AppHandle)`（取可用屏幕几何）；`geometry.rs`、`hover.rs` 均为纯 Rust，且已有 `tests/placement.rs`、`tests/hover.rs` 覆盖纯计算路径。因此"依赖 tauri 导致无法测试"不成立，要去掉 tauri 依赖只需把该函数上移到主 app 的 `cmd/orb.rs`。

### 2.9 assistant-crash

| 项 | 值 |
|---|---|
| 行数 / 文件 | 371 / 2 |
| 直接依赖 | 3（`crash-handler` `minidump-writer` `chrono`） |
| 内部依赖 | 无 |
| 模块 | 无 `pub mod`，私有 `mod crash_dump` + `pub use crash_dump::install` |

最小 crate（371 行）。`minidump-common`（7.6s）由 `minidump-writer` 引入。Windows 走 `dump_crash_context`，Linux 走 `new(pid, tid) + set_crash_context`，macOS 走 `with_crash_context`；`CrashContext` 字段三平台各异，日志字段随平台裁剪。

### 2.10 assistant-sync

| 项 | 值 |
|---|---|
| 行数 / 文件 | 1,738 / 17 |
| 直接依赖 | 3（`serde` `log` `thiserror`） |
| 内部依赖 | 无 |
| feature | `git-tests`（仅测试用） |
| 模块 | `redact` `types`；`git_sync`（`commit` `conflict` `helpers` `lifecycle` `remote` `state` `ssh`） |

vault 的 git 同步实现。**唯一 crate 级消费者是 `assistant-vault`**；主 app 对它的直接声明（optional，由 feature `vault` 激活）仅用于 `cmd/vault/*`，因此它与 vault 属同一排除单元。

### 2.11 assistant-security

| 项 | 值 |
|---|---|
| 行数 / 文件 | 3,118 / 26 |
| 直接依赖 | 10（`arboard` `hex` `log` `reqwest` `rsa` `serde` `sha1` `ssh-key` `windows` `zeroize`） |
| 内部依赖 | `assistant-crypto` |
| feature | `slow-tests`（仅测试用） |
| 模块 | `clipboard_guard` `reveal_guard`；`hibp`（`mod`）；`screen_lock`（`linux` `macos` `windows`）；`ssh_agent`（`unix` `validate` `windows`）；`unlock_dialog`（`linux` `macos` + `windows/{ffi,layout,localization,paint,state,subclass,text,theme,wm_handlers,wnd_proc}`） |
| 平台依赖 | Windows：`windows`（源码实际引用 `Win32::Foundation`、`Win32::System::Registry`） |

vault 的安全外围：剪贴板守卫、防截屏、锁屏/休眠监听、SSH agent 桥接、自绘解锁弹窗、HIBP 泄露检测。加密能力直接使用 `assistant-crypto` 的 `vault_crypto`，本 crate 不再保留再导出桩。

**关键事实**：`assistant-security` **不被 `assistant-vault` 依赖**，它与 vault 是主 app 的并列下游，二者耦合发生在代码层——`cmd/vault/{ssh,mod,lifecycle,audit}.rs` 调用 security 的模块。经 L1 解耦后，主功能（provider / chat / compaction）已完全改为直接使用 `assistant_crypto::api_key`，**不再有任何主功能代码引用 `assistant-security`**。它的可选依赖声明与 `cmd/vault` 同受 feature `vault` 门控，因此"排除 vault 却不排除 security"不会发生。

### 2.12 assistant-vault

| 项 | 值 |
|---|---|
| 行数 / 文件 | 11,620 / 63 |
| 直接依赖 | 27（全部为第三方，含平台专属 `core-foundation` `security-framework` `security-framework-sys` `libsecret` `windows` `windows-future` 与类型生成 `ts-rs`） |
| 内部依赖 | `assistant-crypto`、`assistant-sync`、`assistant-config` |
| build.rs | 有（9 行，Windows 链接 crypt32/advapi32/ws2_32/user32） |
| feature | `git-tests`、`slow-tests`（仅测试用） |
| 模块 | `audit`（`jsonl`）`biometric`（`linux` `macos` `windows`）`conf` `lifecycle` `password_strength` `plaintext_export` `types`；`dto`（`audit` `conf` `error` `hibp` `integrity` `lifecycle` `recovery` `ssh` `sync` `totp` + `convert/{entry,error,misc,sync}`）；`recovery_key`（`paper` `session`）；`security_db`（`anchor` `biometric_ops` `crypto_ops` `import_export` `meta` `rekey` `schema` `session` `state` + `entries/{deleted,field_crypto,import,query,snapshot,tx,write}`）；`shared`（`totp`）；`sync_engine`（`export` `history` `lifecycle` `preview` `pull_push` `remote_admin`）；`vault_file`（`entry` `meta` `types`） |
| 平台依赖 | Windows：`windows` + `windows-future`；macOS：`core-foundation` + `security-framework`；Linux：`libsecret` |

全库第二大 crate（11.6k 行、63 文件，仅次于 `assistant-tools`）。重依赖集中地：`zxcvbn`（5.0s）、`argon2`（2.1s）、`keyring`（0.3s）、`rusqlite`（共享）、`ts-rs` + `ts-rs-macros`（6.1s，用于 DTO 类型生成）。

三个平台专属依赖段是 vault 独有的：主 app 不声明 `core-foundation` / `security-framework` / `libsecret`。

### 2.13 assistant-protocol

| 项 | 值 |
|---|---|
| 行数 / 文件 | 3,066 / 28（`lib.rs` + 21 个域 DTO 文件 + `chat/` 6 文件） |
| 直接依赖 | 3（`serde` `serde_json` `ts-rs`，白名单即全部） |
| 内部依赖 | 无（叶子节点，`cargo tree -p assistant-protocol` 不含任何 `assistant-*`） |
| 类型规模 | 198 个顶层 `pub struct` / `pub enum`（wire 契约全集） |
| 集成测试 | `protocol_bindings`（生成 `src/types/protocol.contract.ts`）、`no_internal_deps`（G1/G2/G4 门禁） |
| 模块 | `agent` `agent_mode` `branch` `clock` `config` `error` `mascot` `mcp` `orb` `orchestration` `os_tool` `provider` `resource` `screenshot` `serial_debug` `shortcut` `startup` `storage` `theme` `window` `workspace`；`chat`（`content` `conversation` `event` `message` `usage`） |

原 `src-tauri/src/protocol/dto/` 的 24 文件整体迁入（迁移前 2,969 非空行），**60 条 `impl From`（59 条来自 dto 目录 + 1 条原在 app `cmd/mcp.rs`）+ 1 个固有方法改造（`AgentModeDto::from_row` → `impl From<&AgentModeRow>`）按孤儿规则拆到各 owner crate 的 `dto_bridge.rs`**（agent 24 / tools 16 / storage 9 / providers 8 / config 4，其中 tools 含 2 条反向桥接 `Dto → 领域类型`），crate 内因此不再有任何跨 crate 引用。本 crate 只保留 DTO 固有方法（如 `MessageStatusDto::from_db`、`CommandErrorCodeDto::is_retryable`）与 2 条无内部依赖的 `From<&str>`。

主 app 的 `src/protocol/mod.rs` 仅剩垫片：`pub use assistant_protocol as dto;` + `pub use assistant_protocol::*;` + `events` 子模块，因此 app 侧 51 个引用文件零改动。

**判据命中**：① 多消费者——8 个域 crate + app 共 9 个消费者；② 可脱 tauri 独立测试——`cargo test -p assistant-protocol` 不起 tauri；③ 编译隔离——依赖闭包仅 `serde` / `serde_json` / `ts-rs` 及其 proc-macro；④ 独立领域且 >300 行——3,066 行纯 wire 契约。**四条全中**。

### 2.14 assistant-clock

| 项 | 值 |
|---|---|
| 行数 / 文件 | 287 / 1 |
| 直接依赖 | 1（`chrono`） |
| 内部依赖 | `assistant-protocol`（`ClockModeDto` / `ClockSnapshotDto` / `ClockStatusDto` / `Millis`） |
| 模块 | 无 `pub mod`，单文件 `lib.rs`；导出 `ClockMode` `ClockStatus` `ClockRuntime` 与三个时长常量 |
| 集成测试 | `tests/clock.rs`（不计入行数口径） |

timekeeper 特性的纯状态机：以**墙钟**重算剩余时间（不递减计数），因此可脱 tauri 独立测试。唯一消费者是主 app 的 `cmd/timekeeper/`，由 feature `timekeeper` 激活。

### 2.15 assistant-serial

| 项 | 值 |
|---|---|
| 行数 / 文件 | 902 / 7 |
| 直接依赖 | 4（`serialport` `thiserror` `log` `base64`） |
| 内部依赖 | `assistant-protocol` |
| 模块 | `backend` `error` `event` `session` `state`；私有 `reader` |
| 集成测试 | `tests/`（不计入行数口径） |

串口调试特性：`backend` 抽象 `PortBackend` / `PortHandle`（真机 `SerialPortBackend` + 测试替身），`reader` 读线程按「8ms 读超时 / 16ms 批间隔 / 4096 字节上限」三条件聚合批载荷并以 base64 出站。唯一消费者是主 app 的 `cmd/serial_debug/`，由 feature `serial_debug` 激活。

### 2.16 assistant-resource-probe

| 项 | 值 |
|---|---|
| 行数 / 文件 | 1,775 / 10 |
| 直接依赖 | 2（`sysinfo`，`default-features = false` 只带 `system` + `disk`；macOS 段 `libc`） |
| 内部依赖 | `assistant-protocol` |
| 模块 | `classify` `cpu` `disk` `mock` `source` `tree`；平台后端 `win` / `linux` / `macos` 按 `cfg(target_os)` 编译 |
| 平台依赖 | macOS：`libc`（补取 `phys_footprint`）；Windows：`windows` 仅 dev-dependencies（实机断言）；dev：`tempfile`（盘余量用例） |

进程资源采样（I76）：平台后端只做一轮全系统枚举产出 `RawSnapshot`，建树、角色判定、CPU 差分、合计全部是纯逻辑，任意平台可用 `MockSource` 假快照测试。唯一消费者是主 app 的 `cmd/resource.rs`。另有盘可用字节事实 `disk::available_space`（I93b）：按路径取所在盘的可用字节，不改进程采样面、不新增命令，当前无消费者。

### 2.17 assistant-orchestrator

| 项 | 值 |
|---|---|
| 行数 / 文件 | 2,958 / 15 |
| 直接依赖 | 6（`serde` `serde_json` `thiserror` `async-trait` `tokio` `log`） |
| 内部依赖 | `assistant-storage`（`StorageLedger` 落 run / 节点台账） |
| feature | 无（`[features]` 仅默认项，始终编译） |
| 模块 | `compile` `drive` `event` `ledger` `model` `orchestrator` `port` `reconcile` `run` `schedule` `tap` `template_store` `transition` `validate`；`lib.rs` 为纯门面（`mod` 声明 + `pub use` 重导出 + 跨模块共享常量） |
| 集成测试 | `tests/`（11 文件，不计入行数口径） |

工作流编排引擎（I69a）：模板编译与校验（`compile` / `validate` / `template_store`）、就绪集调度与条件边判定（`schedule`）、run / 节点状态机（`run` / `transition`）、运行驱动与预算（`drive` / `orchestrator`）、台账（`ledger`，内存实现 + `StorageLedger` 落库）、启动后对账（`reconcile`）、宿主端口抽象（`port`：`RunHost` / `TurnTap`）。端口由主 app 的 `src/adapters/orchestration/*` 实现（`host` / `run` / `node` / `template` / `input` / `event`），crate 本身零 tauri、零 OS 副作用，因此可独立测试。wire DTO 在 `assistant-protocol` 的 `orchestration` 模块，本 crate 不持有 DTO。

**判据命中**：① 多消费者——仅主 app（`adapters/orchestration/*`、`cmd/orchestration/*`、`boot/build/orchestration.rs`、`boot/access.rs`、`cmd/agent/mod.rs`）；② 可脱 tauri 独立测试——`cargo test -p assistant-orchestrator` 不起 tauri；③ 编译隔离——依赖闭包只有 6 个第三方 crate + `assistant-storage`；④ 独立领域且 >300 行——2,958 行。仅 ① 不满足「多消费者」，但作为**独立领域**（工作流模型 + 状态机 + 调度）已成立，故保持独立 crate。

---

## 3. 横向事实汇总

### 3.1 规模排序

| 排名 | crate | 行数 | 非空行 | 文件数 |
|---|---|---|---|---|
| 1 | assistant-tools | 31,458 | 28,385 | 130 |
| 2 | assistant-vault | 11,620 | 10,381 | 63 |
| 3 | assistant-providers | 10,347 | 9,433 | 48 |
| 4 | assistant-agent | 10,147 | 9,279 | 47 |
| 5 | assistant-storage | 5,532 | 5,077 | 25 |
| 6 | assistant-security | 3,118 | 2,777 | 26 |
| 7 | assistant-protocol | 2,787 | 2,565 | 27 |
| 8 | assistant-sync | 1,738 | 1,492 | 17 |
| 9 | assistant-resource-probe | 1,712 | 1,526 | 9 |
| 10 | assistant-crypto | 1,224 | 1,075 | 6 |
| 11 | assistant-config | 1,102 | 987 | 12 |
| 12 | assistant-serial | 902 | 797 | 7 |
| 13 | assistant-orb | 423 | 383 | 4 |
| 14 | assistant-crash | 371 | 332 | 2 |
| 15 | assistant-clock | 287 | 257 | 1 |
| 16 | assistant-i18n | 143 | 124 | 1 |

> 主 app 不在上表（167 文件 / 27,126 行），但单 crate 规模仍居第一，高于 `assistant-tools`。

### 3.2 编译耗时（快照）

> 下表取自 `docs/store/compile-time-attribution.md` 的三次 `cargo build --timings` 中位数。**该快照测量于 crate 内部分组调整之前**，分组会改变单 crate 自身耗时（代码总量不变），因此逐 crate 数值只作量级参考，不用于比较或验收；需要最新值请按 §6 重测。

| crate | 自身耗时 | 占 Σ 1088.3s |
|---|---|---|
| assistant-app | 20.7s | 1.9% |
| assistant-providers | 12.0s | 1.1% |
| assistant-storage | 7.8s | 0.7% |
| assistant-crypto | 6.3s | 0.6% |
| assistant-vault | 6.1s | 0.6% |
| assistant-config | 3.6s | 0.3% |
| assistant-i18n | 3.4s | 0.3% |
| assistant-sync | 3.3s | 0.3% |
| assistant-agent | 2.9s | 0.3% |
| assistant-crash | 2.0s | 0.2% |
| assistant-security | 1.2s | 0.1% |
| assistant-orb | 1.1s | 0.1% |
| assistant-tools | 0.8s | 0.1% |
| **合计** | **71.2s** | **6.5%** |

**workspace 自身只占约 6.5%，93% 以上的编译成本来自第三方依赖。** 这是判断"拆 crate / 排除 crate"是否值得的核心前提：动 crate 结构本身收益很小，收益必须来自依赖面的增减。

### 3.3 build.rs 分布（4 个）

| 位置 | 行数 | 作用 |
|---|---|---|
| `build.rs`（app） | 94 | 扫描 `src/feature_plugins/*_plugin.rs` 派生命令清单并注册内联插件，再调 `tauri_build::try_build` |
| `crates/assistant-i18n/build.rs` | 16 | 生成语言目录 revision |
| `crates/assistant-storage/build.rs` | 8 | Windows 链接 `crypt32` `advapi32` `ws2_32` `user32` |
| `crates/assistant-vault/build.rs` | 9 | 同上 |

storage 与 vault 的 build.rs 内容一致，都服务于 `rusqlite`（SQLCipher）在 Windows 上的链接需求。**规则：谁依赖 `rusqlite`（SQLCipher），谁必须自带这份 `rustc-link-lib` 声明**——因为 `rustc-link-lib` 只沿依赖链单向传播，不能指望兄弟 crate 代为链接。

排除 vault 时，`crates/assistant-vault/build.rs` 随之消失；`crates/assistant-storage/build.rs` 必须保留（storage 仍在）。

### 3.4 平台专属依赖归属

| 平台 | 依赖 | 声明与消费 |
|---|---|---|
| Windows | `windows` | 声明于 `[workspace.dependencies]`；由 app、`assistant-tools`、`assistant-security`、`assistant-vault` 四处以 `workspace = true` 消费 |
| Windows | `windows-future` | 仅 `assistant-vault` |
| macOS | `core-foundation`、`security-framework` | 仅 `assistant-vault` |
| Linux | `libsecret` | 仅 `assistant-vault` |
| Linux | `landlock`、`libc` | 仅 `assistant-tools` |

`windows` 在 workspace 段共声明 **22 个 feature**。按源码实际引用归口：

| 服务对象 | feature 数 | feature 列表 |
|---|---|---|
| 主功能：app `orb_overlay.rs` | 3 | `Win32_Foundation`、`Win32_Graphics_Dwm`、`Win32_UI_WindowsAndMessaging` |
| 主功能：tools `sandbox/windows/` | 6 | `Win32_Foundation`（共用）、`Win32_Security`、`Win32_Security_Authorization`、`Win32_System_JobObjects`、`Win32_System_Pipes`、`Win32_System_Threading` |
| vault：`biometric/windows.rs` | 4 | `Security_Credentials`、`Security_Cryptography`、`Storage_Streams`、`Win32_System_WinRT` |
| security：`unlock_dialog/windows/` | 1 | `Win32_System_Registry` |
| 源码中无引用 | 9 | `Foundation`、`Win32_Storage_FileSystem`、`Win32_System_LibraryLoader`、`Win32_System_RemoteDesktop`、`Win32_System_Power`、`Win32_Graphics_Gdi`、`Win32_UI_Input_KeyboardAndMouse`、`Win32_UI_Controls`、`Win32_UI_HiDpi` |

去重后：**13 个 feature 有实际引用**（主功能 8、vault 4、security 1），**9 个无源码引用**。主功能所需的 8 个中，`Win32_Foundation` 与 `Win32_UI_WindowsAndMessaging` 同时被 vault 使用。

机制上，`features` 写在 `[workspace.dependencies]` 里，成员只能用 `workspace = true` 取**并集**，无法从成员侧削减。因此 `assistant-tools` 被迫接受 vault / security 的全部 feature。可选的整理方式是把 feature 从 workspace 段移除、由各成员自行声明（已论证：该改动只对单 crate 构建有效，完整构建因 feature 统一取并集而零提速）。

但 `windows` crate 本身无法从依赖图中移除——Tauri 运行时栈（`tauri-runtime-wry` / `wry` / `webview2-com-sys` / `tao` / `muda` / `tray-icon`）独立声明了自己的 windows feature 集合，仍需完整编译。排除 vault 能减少的是**本次构建启用的 feature 面**，不是整个 `windows` 包。

### 3.5 依赖闭包与可省范围

| 集合 | 包数 | 说明 |
|---|---|---|
| `assistant-vault` 依赖闭包 | 126 | 含 crypto、sync 及共享依赖 |
| `vault + sync + security` 联合闭包 | 246 | 潜在排除集合 |
| 其中主功能同样需要（共享） | 198 | 无法省 |
| 真正可省（专属） | **48** | 串行 78.2s，占 Σ 的 **7.2%** |

结论：**vault 闭包看着大（126 包），实际可省的只有 48 包**。因为 `windows`（54.3s）、`tauri-utils`（50.9s）、`windows-sys`（37.7s）、`tokio`（15.5s）、`rusqlite`+`libsqlite3-sys`（10.3s）这些大头同时被主功能需要。完整清单与重测方法见 `docs/store/compile-time-attribution.md` §6.3。

---

## 4. 当前架构的已知问题

按影响排序，均为**事实描述**，不含解决方案。

### 4.1 `assistant-crypto` 两个方向的依赖混装

`api_key`（主功能）与 `vault_crypto`（vault）共用同一套依赖，crate 内没有依赖面 feature 切分（仅有 `slow-tests` 测试 feature）。`assistant-crypto` 是主 app 的非可选依赖，因此**即使关闭 feature `vault`**，主功能仍被迫编译 `argon2` / `hkdf` / `chacha20poly1305` / `data-encoding` 等约 10s 的依赖。这是当前唯一可通过 crate 内 feature 切分直接消解的浪费。

### 4.2 `assistant-vault` 与 `assistant-security` 是代码层耦合而非 crate 依赖

二者的调用关系只存在于 `cmd/vault/{ssh,mod,lifecycle,audit}.rs`，crate 依赖图上 security 是主 app 的并列下游。这意味着：

- 依赖图无法反映真实耦合强度；
- 排除决策必须同时参考**代码层引用**（`cargo tree` 不够）；
- 该耦合已由 feature `vault` 统一封装（三者同为 optional），因此不会出现"只排 vault 不排 security"的错误组合。

### 4.3 `assistant-sync` 的消费者单一

`assistant-sync` 仅被 `assistant-vault` 依赖，主 app 对它的直接声明也只服务于 `cmd/vault/*`。它本质上属于 vault 的组成部分，当前作为独立 crate 存在只是因为历史上先拆出来了。

### 4.4 主 app 直接持有 `rusqlite`

`src/db_state.rs` 的 `DbState` 与 `src/adapters/*`、`src/tool_setup.rs`、`src/cmd/{mod,chat,conversation,permission,storage}/*` 中的 13 个文件直接使用 `rusqlite`，而 `assistant-storage` 也依赖 `rusqlite`。这意味着 SQLCipher 的链接成本（`rusqlite` 3.4s + `libsqlite3-sys` 6.9s + 两份 build.rs）由两个位置共同承担，且无法通过排除任一业务 crate 消除。

### 4.5 `assistant-orb` 依赖 `tauri`

17 个子 crate 中只有 orb 直接依赖 `tauri`，但耦合面仅 `placement.rs` 的一个取屏幕函数；纯计算部分已有测试覆盖，因此"可脱 tauri 测试"这一判据实际是**满足**的，不属于阻塞项。

### 4.6 `windows` feature 面存在 9 个无引用项

workspace 段声明 22 个 `windows` feature，其中 9 个在四个消费方的源码中均无引用（清单见 §3.4）。由于成员只能取并集，这 9 个 feature 对所有消费方都是纯增量编译面。

---

## 5. 判据：何时该拆出新 crate

> 文件 / 模块尺度的拆分判据见 `docs/principle/CODE-SPLIT-PRINCIPLE.md`（§1 职责边界、§4 目录模式、§6 依赖方向）。**crate 尺度**的判据不在该文件内，记于本节；两者同源于「一个单元只对应一个变化原因」，crate 只是把边界落到 `Cargo.toml`、由编译器强制。

**命中任一即值得独立成 crate；全部不命中则留在主 app**（示例按 2026-11-28 实测）：

| # | 条件 | 判据 | 收益性质 |
|---|---|---|---|
| ① | 多消费者 | 被 ≥2 个上游 crate 引用 | 结构 |
| ② | 可脱 tauri 独立测试 | 核心逻辑不依赖 `AppHandle` / 窗口系统，且可测逻辑 >100 行 | 可测性 |
| ③ | 编译隔离 | 拉入重依赖（单项编译 >3s），需 feature gate 让开发时跳过 | **唯一与编译耗时挂钩** |
| ④ | 独立领域 + 体量 | 自有类型体系与错误处理，且 >300 行 | 结构 |
| ⑤ | 以上均不命中 | 留在主 app：tauri 胶水 / 单消费者 / 轻依赖 / 体量小 | — |

②④ 只给结构 / 可测性收益，③ 是唯一能缩短编译的条件。**「命中检查表」不等于「有编译收益」**：workspace 自身编译耗时仅占全量约 6.5%（§3.2），若拆出后依赖面不变，净效果只是 crate 数 +1。

**不拆的情形（命中任一即否，优先于上表）**：

| 负向条件 | 说明 |
|---|---|
| 双向引用 | `A → B` 与 `B → A` 并存时，拆 crate 只是把模块环升级为 crate 环；先按原则 §6 消环再谈拆 |
| 本质是 tauri 框架胶水 | 主 app 就是正确归属；独立只会把 tauri 重依赖搬进新叶节点 |
| 专属依赖在目标产物中本就必选 | 无依赖裁剪收益，只增 crate 数 |
| 拆出后依赖边不变 | 收益必须来自依赖面的增减，不是 crate 数 |
| 拆出后引入新反向边 | 拆出方被原宿主反向依赖时，叶节点变中间层，边界反而更差 |
| 契约 crate 变垃圾桶 | 契约只收被 ≥2 个使用者共享的 trait 与类型；带实现且单侧使用的留在实现侧 |

**crate 内再拆的计数口径**：① 按**拆出后**计数——只有「拆出后会被 ≥2 个 crate 引用」才算命中，同 crate 内的模块引用不计；若拆出后新增的唯一消费者是由原宿主的 DTO 桥接文件反向引用**制造**出来的，按「拆出后引入新反向边」否决。

**关键区分**：「不能放进某个 crate」≠「必须新建 crate」。判定前先问：该模块是否本质上是 tauri 框架胶水？若是，主 app 就是它的正确归属。

### 5.1 本仓实测命中情况

| crate | 命中 | 实测依据 |
|---|---|---|
| `assistant-protocol` | ①②③④ | 9 个消费者；纯 `serde` / `ts-rs`，可脱 tauri 独立测试；2,787 行且自有类型体系 |
| `assistant-crypto` | ①④ | 3 个消费者（app / security / vault）；1,224 行，自有错误与算法分层 |
| `assistant-config` | ①②④ | 2 个消费者（app / vault）；纯 JSON 机制层，可脱 tauri；1,102 行 |
| `assistant-storage` | ①④ | 2 个消费者（app / agent）；5,532 行，表结构自有 |
| `assistant-providers` | ①④ | 2 个消费者（app / agent）；10,347 行，各家协议自有类型体系 |
| `assistant-sync` | ①④ | 2 个消费者（app / vault）；1,738 行 |
| `assistant-resource-probe` | ②④ | 纯 `sysinfo` 采样，可脱 tauri 独立测试；1,712 行且自有分类 / 采样类型体系 |
| `assistant-crash` | ②③④ | 纯文件 IO；`minidump-common` 重依赖；371 行 |
| `assistant-vault` | ①②③④ | 2 个消费者；`zxcvbn` / `ts-rs` 重依赖且可 feature 关闭；11,620 行 |
| `assistant-agent` | ①③④ | 2 个消费者；`image` / `pdf-extract` 重依赖；9,255 行（另有 892 行测试替身） |
| `assistant-tools` | ③④ | `windows` / `landlock` 重依赖（但在目标产物中必选，见 §3.4）；31,458 行 |
| `assistant-orb` / `assistant-i18n` / `assistant-clock` / `assistant-serial` / `assistant-security` | ②④ | 单消费者，靠可脱框架 + 体量 / 独立能力成立；`orb` 是唯一依赖 tauri 的子 crate |
| 主 app `cmd/mascot_asset.rs` | ①不命中 → 留主 app | 393 非空行（437 物理行）、4 个 `#[command]` 均为薄入口（**无 `AppHandle`**），核心是可测的 MIME 校验 / 原子写入纯逻辑；但 crate 级消费者只有 app 内部 3 处（`ipc.rs` 注册、`cmd/storage/sample` 的 `asset_stats`、`cmd/attachment.rs`），且路径经 `app_dirs`——拆出只新增一个没有第二个消费者的 crate |

**未拆的候选（I82 P3b / P3c 复审结论）**：`assistant-tools` 内的 `contract/` 与 `mcp/` 两个候选均不满足 crate 内再拆口径——

| 候选 | ① 多消费者（拆出后） | ③ 编译隔离 | 结论 |
|---|---|---|---|
| `assistant-tool-contract` | 仅 tools 一个消费者（app 侧经 tools 转发） | 所需 `serde` / `serde_json` / `async-trait` / `tokio-util` 本就在 tools 依赖内，拆出不减包 | 不拆；`contract` 保持 crate 内私有模块，消环收益已由 P3a 取得 |
| `assistant-mcp` | 拆后唯一新增消费者是 `tools` 的 `dto_bridge` 反向引用（被负向条件否决） | `sha2` / `hex` 为小包，`tokio-util` 已被 `contract` 占用 | 不拆；留 crate 内用模块边界隔离 |

### 5.2 主 app 职责下沉：旧结论与当前状态

旧文档 §3 给出的下沉清单，按当前代码逐项核对（**非空行**实测，文件级规模另注物理行）；本轮同时补齐主 app 内全部接近阈值的候选（§5.2.1–§5.2.5）：

| 项 | 旧结论 | 当前状态 |
|---|---|---|
| 崩溃转储 `crash_dump.rs` | 下放为 `assistant-crash` | ✅ 已落地，见 §2.9 |
| 存储分析逻辑 `cmd/storage.rs`（191） | → `assistant-storage` | ⬜ 未做，**形态已变**：单文件扩为 **29 文件 / 6,619 行（非空 6,115）**。依赖面已横跨三个 crate——`assistant_storage` 13 处（`attachment_store` / `ops::ledger`）、`assistant_tools` 10 处 / 8 文件、`app_dirs` 40 处；0 处 `assistant_config` / `assistant_i18n`。剩余 tauri 阻塞是 **24 处 `tauri::` 引用分布在 8 个文件**（`sample/cache.rs` 7、`reclaim/executors.rs` 6、`mod.rs` 3、`inventory/cache.rs` 3、`open_dir.rs` 2、`reclaim/plan.rs` / `sample/collect.rs` / `sample/timeout.rs` 各 1）。整体下沉已被三条边否决，见 §5.2.5 |
| 会话工具函数 `cmd/conversation_utils.rs`（196） | → `assistant-storage` | 🔁 **已重定向**：已拆入 `cmd/conversation/to_dto.rs`（196 非空行），仍留主 app。它是跨域投影——storage 行 + `assistant_providers` 上下文窗口 + `assistant_tools::compact` 压缩 + `protocol` DTO；下沉会给 storage 新增对 providers / tools 的两条依赖边，违背「storage 是低层基础设施」的分层 |
| Chat 消息插入 `cmd/chat/insert.rs`（569） | → `assistant-agent` | ⬜ 未做，现为 654 非空行（724 物理行），**已无 tauri 引用**（`#[command]` 与 `AppHandle` 都在 `chat/mod.rs`，本文件是纯插入逻辑，入参为 `&rusqlite::Connection` + `AttachmentStore`）。前置条件 3 项：**4 处 `assistant_i18n::t()`**（行 74/85/94/110）需先改为结构化错误；1 处 app 侧 `super::super::command_error_from_storage`（`StorageError → CommandErrorDto` 纯映射）需随迁或下沉到 storage 的 `dto_bridge`；`crate::protocol` 垫片改为直接 `assistant_protocol` |
| DTO / 协议类型 `protocol/dto/`（迁移前 24 文件 2,969 非空行、165 DTO） | 抽 `assistant-protocol` | ✅ **已抽**（I62）：现为叶子 crate `crates/assistant-protocol`，2,787 行 / 2,565 非空行 / 27 文件，依赖白名单 `serde` / `serde_json` / `ts-rs`。四条判据迁移后全中（① 9 个消费者、② 可脱 tauri 独立测试、③ 编译隔离、④ 独立领域 >300 行），见 §2.13 |
| API Key 掩码 `cmd/provider.rs`（246） | ❌ 留主 app | ❌ 结论不变（246 非空行 / 264 物理行）：它是 provider 域的编排层（`assistant_agent::provider_config` + `assistant_providers` + `assistant_storage::providers` + `assistant_crypto::api_key`），掩码只是其中一段；下沉到 `assistant-crypto` 会给该叶节点新增 agent / providers / storage 三条依赖边 |
| Vault 编排辅助 `cmd/vault/mod.rs`（410） | ❌ 不搬运 | ❌ 结论不变（424 非空行）：`AppConf` 读取 + `SshAgentState` 状态 + 领域调用的编排胶水，搬入会让 security 反向依赖 config 与 tauri |
| `mascot_asset`（182） | ❌ 不抽 crate（①不命中） | ❌ 结论不变（393 非空行 / 437 物理行、4 个 `#[command]`、**无 `AppHandle`**）：MIME 校验与原子写入是可测纯逻辑，但消费者只有 app 内部 3 处，且路径经 `app_dirs` |

#### 5.2.1 新增候选：`app_dirs`（受管目录权威）

| 项 | 实测 |
|---|---|
| 规模 | 7 文件 / 1,616 行 / 1,484 非空行（`registry.rs` 单体最大） |
| tauri 引用 | **0 处 `tauri::` API 调用**（无 `AppHandle`、无窗口系统）；另有 7 行字样仅出现在注释与配置字符串（`Tauri` ×3、`tauri.conf.json` ×2、`src-tauri/tests` 路径、`owner: "tauri-plugin-log"`） |
| crate 依赖 | 仅 `assistant_config`（`constant::APP_IDENTIFIER`、`conf_group::ConfGroup`、`AppConf` / `MascotConf` / `OrbConf`）。`probe --refs` 会额外把 `registry.rs` 的 owner 字符串 `"assistant_vault"` 记成一处对 vault 的引用——字符串噪声，非编译依赖 |
| 外部消费者 | **36 文件 / 62 处**（`probe --refs` 内部引用视图）；其中 `cmd/storage` 系 5 个目录合计 40 处（`sample` 12、根 9、`inventory` 8、`entries` 6、`reclaim` 5） |
| 唯一环（本模块参与的） | `app_dirs/registry.rs` → `crate::cmd::storage::section::RiskTier`，与 `cmd/storage` 的 `use crate::app_dirs::{registry, AppDirs, fs_stats}` 构成模块级双向引用（`probe --refs` 记为 `app_dirs <-> cmd/storage`） |

判据：②（可脱 tauri 独立测试，1,484 行纯路径 / 统计逻辑，已有内联测试）与 ④（>300 行、自有 `AppDirs` / `DirError` / `ManagedRoot` / `RootScope` / `CoreEntry` 类型体系）明确命中；①（拆出后消费者仍只有 app 一个）与 ③（无重依赖，依赖面不变）不命中。

结论：**满足下沉条件，但必须先消环**。`RiskTier` 是「删这个目录有多危险」的登记事实，语义属于目录登记而非存储分析，应归位到 `app_dirs/registry`（或独立的登记类型模块）；消环后 `storage → app_dirs` 变成单向，下沉才成立。承接方首选 **`assistant-config`**：同为基础设施层（§1.4），且依赖面已被完全覆盖——`app_dirs` 的全部外部依赖只有 `dirs`（4 处代码调用：`data_dir` / `data_local_dir` / `config_dir`）、`log`（4 处 `warn!`，均在 `webview_profile.rs`）与 `assistant_config` 自身（3 处 `use`），而 `dirs` / `log` 均已在 config 的 `Cargo.toml` 声明；并入后 config 约 2.7k 行（1,102 + 1,616 = 2,718）。不建议新建 crate——那会与「config 已是配置 / 路径机制层」职责重复。

#### 5.2.2 新增候选：`mcp/`（MCP 宿主配置层）

| 项 | 实测 |
|---|---|
| 规模 | 3 文件 / 385 行 / 344 非空行（`config.rs` 253、`transport.rs` 125、`mod.rs` 7） |
| tauri 引用 | 仅 `config.rs`（`use tauri::{AppHandle, Manager}`、`start_enabled_servers(app: &AppHandle)`、`tauri::async_runtime::spawn`）；`transport.rs` 与 `mod.rs` 零 tauri |
| crate 依赖 | `assistant_crypto::api_key`、`assistant_storage::mcp_servers`、`assistant_tools::mcp` |

结论：**留主 app**。它是 storage + crypto + tools 的装配层（「明文只在这一层出现，加解密在宿主侧完成」是该模块的显式约束），下沉到 `assistant-tools` 会让 tools 新增对 storage / crypto 的两条依赖边，下沉到 storage 会让存储层接触加密与 MCP 运行时；`start_enabled_servers(app)` 是唯一的 tauri 胶水点，命中「本质是 tauri 框架胶水」负向条件。

`transport.rs` 单独看是例外：它零 tauri、零 storage / crypto 依赖，只有 `assistant_tools::mcp` + `tokio::process`，技术上搬进 `assistant-tools` 是**零新增依赖边**（该 crate 的 `tokio` 为 `features = ["full"]`，已含 `process`）。但设计上不应搬：`assistant-tools/src/mcp/stdio/mod.rs` 的模块文档明确「本模块只负责协议与请求分发，**不管理进程**」，且 `McpServerManager` 靠注入 `Arc<dyn McpTransport>` 保持可测（其单测用 `FakeTransport` 替代子进程）。把子进程装配塞进协议 crate 等于让纯协议层携带 OS 副作用，破坏既有的可测性边界。故 `transport.rs` 维持「进程装配留在宿主侧」的既定分层。

#### 5.2.3 其余大目录：端口实现与框架胶水

| 目录 | 规模（行 / 非空行） | `tauri::` 引用 | 归属 |
|---|---|---|---|
| `adapters/` | 17 文件 / 3,145 / 2,885 | 28 处 / 8 文件 | 端口实现（`message_store` / `input_source` / `permission_store` 等实现 agent / storage 的 trait），留主 app；`permission_policy.rs`（238 行、0 tauri）是单文件薄封装，未达 ④ 体量阈值 |
| `screenshot/` | 18 文件 / 2,163 / 1,893 | 13 处 / 12 文件 | 屏幕采集与裁剪，依赖窗口系统与平台 API，留主 app |
| `boot/` | 18 文件 / 1,533 / 1,361 | 9 处 / 9 文件 | 启动装配（`access` / `conf` / `ctx` / `registry` / `resources` / `runner`），留主 app |
| `window/` | 7 文件 / 833 / 732 | 42 处 / 5 文件 | 窗口创建与几何，tauri 胶水，留主 app |

**`adapters/` 两个零 tauri 文件的复核记录（2026-11-29，结论均为不搬）**：目录内 28 处 `tauri::` 集中在 8 个文件，其余 9 个文件零 tauri。其中两个文件曾被列为下沉候选，按 §5 判据复核后**均否决**，记录于此避免重复讨论：

| 文件 | 实测 | 按 §5 的否决依据 |
|---|---|---|
| `question/registry.rs`（481 行 / 0 tauri） | `PendingQuestionRegistry` 是纯内存登记表（`HashMap` + `oneshot` + 超时快照），依赖 `assistant_protocol` 的 4 个 DTO 与 `assistant_tools::QuestionAnswerItem`；内联测试段约 270 行同样零 tauri | ① 按拆出后计数，消费者仍只有 app 一个，不命中；② 现状已满足（现在就是 0 tauri、测试已在 app 内跑，搬迁不新增可测性）；③ 无重依赖、不涉 feature gate，不命中；④ 并入已有 crate 不构成「独立领域」；且命中负向条件「拆出后依赖边不变」（收益必须来自依赖面增减，不是 crate 数）。另：它是 IPC 交互语义（卡片 DTO 固化供前端补拉重放、`timeoutMs` 按 `started_at` 改写剩余时长、跨会话校验），与 §1.4「基础设施层无业务语义」冲突 |
| `permission_policy.rs`（239 行 / 0 tauri） | 6 个公开函数中 5 个是「`assistant_protocol` DTO → `assistant_tools` 策略核心」的映射，零 tauri；`validate_approval_rules` 依赖 `assistant_i18n` 产文案 | ④ 不达（239 行 < 300，判词见上表）；且 `load/save_project_permissions`（读写 workspace 下 `.assistant/permissions.json`）与 `project_permission_status`（设置页只读视图）是应用层文件 IO / IPC 语义，非「无业务语义」的基础设施职责 |

**描述订正**：上表把 `question/registry.rs` 归入「端口实现……实现 agent / storage 的 trait」，这一归类不准确——它不实现任何 trait，是纯状态容器。结论（留主 app）不变，但理由应为上表的 §5 判据否决，而非「端口实现」。

若将来要重新讨论 `permission_policy.rs` 的**函数级切分**，它不在 §5（crate 尺度）管辖范围，应按 `docs/principle/CODE-SPLIT-PRINCIPLE.md` 的 §1 职责边界与 §6 依赖方向评估；本文件不重复该判据。

其余零 tauri 文件不推荐下沉：`tool_exec.rs`（552 行）与 `tool_escalation.rs`（172 行）是 `assistant-agent` 端口与 `assistant-tools` 策略之间的桥，且依赖 app 侧 `ApprovalWaitRegistry`，任一方向下沉都会新增反向依赖边；`orchestration/template.rs`（250 行）需 `assistant-orchestrator` 新增 `assistant-protocol` 依赖（该 crate 现仅依赖 storage）。

> **DTO 补充（旧文此处已过期）**：`ts-rs` 已从主 app `Cargo.toml` 移除，提升为 workspace 依赖并被 `assistant-protocol` 独占声明；`src/types/protocol.contract.ts` 由该 crate 的集成测试 `tests/protocol_bindings.rs` 生成，一致性门禁同在该 crate。vault 侧仍是独立 `dto/` 体系（`ts-rs` 在 vault 自身声明）。契约生成入口为 `npm run contract:gen`（= `contract:gen:vault` + `contract:gen:rust` + `contract:gen:features`）：Rust 侧 6 个契约测试由 `contract:gen:rust` 一次跑完（含 `protocol_bindings`），vault 与特性装配面各有一条。单项测试目标只保留 `contract:gen:commands`（gate 探针在用），其余不再设单测别名。

#### 5.2.4 零 tauri 但仍留主 app：跨域读取侧 `tool_setup.rs`

`tool_setup.rs` 是主 app 里唯一一个「零 tauri + 被多处引用 + 体量接近阈值」的顶层文件，单独核对：

| 项 | 实测 |
|---|---|
| 规模 | 1 文件 / 273 行 / 247 非空行 |
| tauri 引用 | **0 处**（无 `AppHandle`、无 `#[command]`） |
| crate 依赖 | `assistant_config`（`AppConf`）+ `assistant_storage`（会话表） |
| 消费者 | 8 文件 / 12 处代码引用（`boot/build/tools.rs` 4、`cmd/workspace.rs` 2、`cmd/agent` / `cmd/conversation/{detail, mutate}` / `cmd/permission/project_rules` / `adapters/{orchestration, input_source}` 各 1） |

结论：**留主 app**。它是「执行期与展示期同源」的桥接读取侧——工作区解析要 `AppConf` + storage 会话行，保留策略与审批 / 提问超时要 `AppConf`；下沉到 `assistant-storage` 会给存储层新增 `assistant_config` 依赖边，下沉到 `assistant-config` 则要让配置层接触会话表。它承载的是**三个互不相关的读取判据**（保留策略、超时、工作区），不构成单一领域，④ 也不命中（247 非空行 < 300）。

同理，`adapters/tool_exec.rs`（507 非空行、0 tauri）虽体量达标，但它是 `ToolExecutionPort` 的**端口实现**，依赖 app 侧 `ApprovalWaitRegistry` / 升级端口与工作区来源闭包，属于「端口实现在宿主侧」的既定分层（§5.2.3），不单独拆。

#### 5.2.5 `cmd/storage` 整体下沉不可行：横跨 storage + tools + app_dirs 三条边

| 项 | 实测 |
|---|---|
| 规模 | 29 文件 / 6,619 行 / 6,115 非空行 |
| `assistant_storage` | 13 处 / 9 文件（`attachment_store::{AttachmentEntry, AttachmentStore, AttachmentError, DerivedEntry, OrphanPurgeReport}`、`ops::ledger::load_attachment_refs`） |
| `assistant_tools` | 10 处 / 8 文件（`ToolResultStorage`、`ToolScratchStore`、`os::index_stats`、`os::purge_index_files`、`DirStats`、`DeleteReport`、`ExpiredCandidate`） |
| `app_dirs` | 40 处（`sample` 12、根 9、`inventory` 8、`entries` 6、`reclaim` 5），见 §5.2.1 |
| tauri / config / i18n | 24 处 / 8 文件；0 / 0 |

三条否决边：

1. 承接方 `assistant-storage` 的内部依赖只有 `assistant-protocol`（其自身 `tools` 模块只是 MCP 服务器 / 工具收藏 / 历史的表访问器，与 `assistant-tools` crate 无关），**不含** `assistant-tools`；整体并入会让低层存储 crate 依赖 31,458 行 / 28,385 非空行、且 `windows` / `landlock` 在目标产物中必选的重依赖 tools（§3.4），依赖面净增。
2. 反向承接 `assistant-tools` 同样会让 tools 新增对 `assistant-storage` 的依赖（当前也不存在），把能力层压到存储层之上。
3. 无论走哪边都要连带 `app_dirs`，而 `app_dirs` 与 `cmd/storage` 本就互为模块环（§5.2.1）。

拆两半的量化：0 tauri 的一侧为 20 文件 / 3,495 非空行，但其中 3,282 行仍用到 `assistant_tools` 或 `app_dirs`；**与三者都无关的只有 5 文件 / 482 非空行**（`ledger.rs` 225、`reclaim/store.rs` 110、`reclaim/report.rs` 70、`sample/sections.rs` 66、`sample/policy.rs` 11），不足以覆盖新增 crate 边界的成本。

结论：**维持现状（留主 app）**。`cmd/storage` 是「存储附件 / 结果存储布局 / 受管目录登记」三者的分析装配层，不属于其中任何一方；待 `app_dirs` 归属（§5.2.1）与结果存储契约有定论后，按「纯算法 vs 装配」再评估，而非整体搬运。

---

## 6. 复现命令

规模、文件数、模块、依赖数 / 依赖边、深度、扁平度与引用视图的数字一律由 `probe-structure.mjs` 生成（脚本内嵌 `cargo metadata`），不在文档内维护独立统计逻辑：

```powershell
# 全量（Rust workspace + 前端），输出 temp-backup/structure-probe.md
node scripts/probe-structure.mjs

# 仅 Rust workspace
node scripts/probe-structure.mjs rust

# 仅引用视图（外部 crate 消费者 / 内部模块引用 / 双向边），不写文件、不跑 cargo metadata
node scripts/probe-structure.mjs --refs

# 只看主 app 的某个域（如 cmd / app_dirs / adapters）
node scripts/probe-structure.mjs --refs --domain cmd
```

编译耗时与依赖闭包不在本文件生成，按 `docs/store/compile-time-attribution.md` §6 复现（`cargo clean; cargo build --timings`、`cargo tree`）。

feature 门控验证：

```powershell
# 关闭 vault 三件套后的依赖面
cargo tree --no-default-features -e normal --prefix none
```