# 本地模型内嵌：技术路径相容性分析

> 日期：2026-12-01｜性质：**预先分析**（只核对「某种引入方式与现有机制是否相容」；**不含取舍决议**——采用哪种引入方式、何时做、分几批，属规格职责）
> 判据来源：[CODE-REVIEW-PRINCIPLE](../principle/CODE-REVIEW-PRINCIPLE.md)、[CODE-SPLIT-PRINCIPLE](../principle/CODE-SPLIT-PRINCIPLE.md)
> 事实快照：截至 2026-12-01 的仓库代码（**时点记录**，不随代码演进追改；需要最新事实时以代码为准）
> 需求来源：「在应用内嵌入本地模型，辅助处理隐私要求较高的内容，不依赖外部网络 API」
> 时效与终止：本文是**一次性决策输入**。规格定案后整体归档冻结、不再修改；有效内容由规格承接，事实条目作为历史快照保留。

---

## 0 命题核对

需求一句话里有三个**正交**自由度，混在一起谈必然误判：「推理在哪里跑」（进程拓扑）、「怎么装配进构建」（门控形态）、「模型文件从哪里来」（分发形态）。三者互不决定，必须拆开核对。

| # | 命题 | 判定 | 一句话依据 |
|---|---|---|---|
| **D1** | 「本地模型」以 **OpenAI 兼容本地端点**（Ollama / LM Studio）接入，复用既有 Provider 链路 | **成立** | 前端已有 `local` 格式（`needsApiKey:false`）与两个预设；`provider_kind_from_str` 对未知 type 落 `Custom`，`create_provider_adapter` 的 `_` 分支落 `OpenAIAdapter`（§2.1） |
| **D2** | 「应用内嵌入」= 推理引擎**编进本进程**（llama.cpp 系） | **部分成立** | 拓扑上不引入进程、可被 `dep:` 门控裁掉；但本仓当前无任何推理依赖、无 C++/CMake 构建链先例，且段错误会带走整个应用（§2.2、§5 `F2`/`F3`） |
| **D3** | 「应用内嵌入」= 随包附一个**推理 sidecar 进程** | **不成立** | `tauri.conf.json` 无 `externalBin` / `resources`；单进程桌面形态是既有硬约束；产物切换属 package 级能力，特性体系无法安全承载（§2.3） |
| **D4** | 本地模型作为**可选特性**（`local_model`）装配 | **成立** | 门控机制已闭环（11 步、后端 cfg 每特性 ≤3 行、关闭态镜像块、capability 最小权限、preset 同步、CI lane），新增特性成本为固定装配面（§2.4） |
| **D5** | 嵌入（embedding）复用同一适配器链路 | **不成立（当前）** | `BaseProviderAdapter` 只有 `chat_completion_stream` / `list_models` 两个方法，无 embeddings 方法（§2.5 `N1`） |
| **D6** | 本地向量检索用 `sqlite-vec` 与主库共存 | **未验证** | 主库 `rusqlite` 走 `bundled-sqlcipher`，`sqlite-vec` 与其静态链接共存性未做过 PoC（承 [KB-RAG-REFERENCE-ANALYSIS](./KB-RAG-REFERENCE-ANALYSIS.md) `F2`，§2.6） |
| **D7** | 硬件能力（显存 / 整机内存）可用于「能否跑这个模型」的判定 | **不成立（当前）** | `assistant-resource-probe` 的 `capabilities()` 只声明 Storage / ProcessTree 两个 tab，快照只有进程组内存，无 GPU / VRAM / 整机内存事实（§2.7 `N3`） |
| **D8** | 模型文件由应用管理（下载、校验、目录、卸载） | **不成立（当前）** | 全仓无下载函数；受管条目 `CoreEntry` 是 13 条封闭枚举，可选首段只有 `security`；无进度事件通道（§2.8 `N4`/`N5`） |
| **D9** | 本地模型的上下文窗口 / 视觉 / 工具能力可由现有能力事实体系表达 | **部分成立** | 三态模型（`Support` × `Provenance`）能表达「未知」，但本地模型 id 天然不在内置目录 `models-dev.json`，必落 `Unknown / Fallback`（§2.9 `N6`） |
| **D10** | 新特性的 DTO 可直接用 ts-rs 全局导出 | **不成立** | `.cargo/config.toml` 把 `TS_RS_EXPORT_DIR` 定为**单值** `src/vault/core/contract`；新特性必须走 `npm run contract:gen` 的测试侧渲染（§2.10 `N7`） |
| **D11** | 「隐私敏感内容不出本机」由本地端点即可满足 | **部分成立** | 本地端点是 loopback，「不出本机」成立；但「不出本进程」只有进程内推理成立——两者不是同一承诺（§2.11） |
| **D12** | 本地模型的调用可作为**伴生通道 / 后台作业**执行体接入 | **成立** | 适配器与 turn 无耦合（只有两个方法），[MODEL-LEVEL-ORCHESTRATION-ANALYSIS](./MODEL-LEVEL-ORCHESTRATION-ANALYSIS.md) 命题 3 已定（§2.12） |
| **D13** | 重依赖（推理引擎）可由特性门控**完全裁掉** | **部分成立** | `dep:` 语法保证关闭态不编译依赖；但「C++ 工具链只在开启时进入构建」「关闭态 CI lane 不出现空洞」需实测（§2.13 `N10`、§5 `F2`） |
| **D14** | 前端「接入本地模型」的 UI 已就绪 | **部分成立** | Provider 设置页已有 `local` 格式 + Ollama / LM Studio 预设；「应用内模型管理」（下载 / 加载 / 卸载 / 占用）无落点（§2.14） |

**核对结果**：与现有机制**直接相容**的是 **D1（兼容端点接入）、D4（可选特性）、D12（执行体接入）**；**需要新增基建**的是 D5–D8、D10；**拓扑上被排除**的是 D3；**承诺范围需重新界定**的是 D2、D11。

---

## 1 代码事实快照（2026-12-01）

### 1.1 Provider 层：本地端点已被既有链路覆盖

| 事实 | 证据 | 说明 |
|---|---|---|
| 前端已有 `local` 格式 | `src/settings/core/provider/providerDefinitions.ts` 第 44–51 行 | `needsApiKey: false`、`customType: "local"`、`color: var(--color-success)` |
| 已有两个本地预设 | 同文件第 131–142 行 | `ollama` → `http://localhost:11434/v1`；`lmstudio` → `http://localhost:1234/v1` |
| 未知 type 落 `Custom` | `src-tauri/crates/assistant-providers/src/base.rs` `provider_kind_from_str` | `"local"` 不匹配五个具名分支 → `ProviderKind::Custom { base_url }` |
| `Custom` 落 `OpenAIAdapter` | 同文件 `create_provider_adapter`（第 252–271 行） | `_ => Box::new(OpenAIAdapter::new(config))`，与 `OpenAI` / `OpenAIResponses` 同族 |
| 适配器最小面只有两个方法 | 同文件 `BaseProviderAdapter`（`list_models` 在第 237 行） | `chat_completion_stream` + `list_models`；无 embeddings / rerank / tokenize |
| base_url 归一化剥完整端点 | `src-tauri/crates/assistant-providers/src/client/url.rs` 第 2、9–21 行 | `OPENAI_ENDPOINT_SUFFIXES = ["/chat/completions","/responses","/models"]`；`resolve_api_base` 循环剥后缀 |
| 模型发现走 `{base}/models` | `src-tauri/crates/assistant-providers/src/openai/discovery.rs` 第 92 行起 | 恒带 `Authorization: Bearer {api_key}` |
| 适配器构造点唯一 | `src-tauri/src/adapters/input_source.rs` 第 87 行；`src-tauri/crates/assistant-agent/src/provider_config.rs` | `build_provider_config(&row)` → `create_provider_adapter`；`max_tokens: 4096` / `temperature: 0.7` 为固定值 |
| Provider 五命令 | `src-tauri/src/cmd/provider.rs` 第 40 / 74 / 140 / 199 / 238 行 | `list_providers` / `save_provider` / `delete_provider` / `list_models_cmd` / `preview_models_cmd` |
| 空 key 的加密分支 | 同文件第 90–96 行 | `api_key` 为空时不加密、写空串——本地 provider 不落任何凭证 |

**结论**：D1 所描述的能力**已经存在**，不是待建项。本地模型「能不能接进来」不需要新代码；需要的是「接入之后还缺什么」。

### 1.2 门控层：可选特性机制已闭环

| 事实 | 证据 | 数值 |
|---|---|---|
| 特性清单 3 条 | `config/features.json` | `vault` / `timekeeper` / `serial_debug`，均 `default: true`；无 `cargoFeature` / `env` 键（派生自动） |
| cargo 镜像 | `src-tauri/Cargo.toml` `[features]` 第 164–173 行 | `default = ["vault","timekeeper","serial_debug"]`；`vault = ["dep:assistant-vault","dep:assistant-sync","dep:assistant-security","dep:csv"]`；其余两个各一条 `dep:` |
| 挂载表是生成物 | `src-tauri/src/feature_mounts.rs` 第 1–4 行 | 「generated by `npm run contract:gen`」；单张 `MOUNTS` + 单入口 `mounts()`、文件内零 cfg |
| 表项四字段 | 同文件 `FeatureMount` | `id` / `plugin` / `on_setup` / `on_exit`，三个 fn 指针让关闭态签名不符成为编译错误 |
| 插件声明集中 | `src-tauri/src/feature_plugins/mod.rs` | 三行 `pub(crate) mod <id>_plugin;`，零 cfg |
| cfg 只落两处 | `src-tauri/src/cmd/mod.rs` 第 18 / 22 / 26 行（三行）；`feature_plugins/<id>_plugin.rs` | `cmd/mod.rs` 每特性一行 `#[cfg(feature = "<id>")] pub(crate) mod <id>;` |
| 互斥块 + 块外 use | `src-tauri/src/feature_plugins/vault_plugin.rs` 第 5 / 516 / 531 行 | `#[cfg(feature)] mod mounted` / `#[cfg(not(feature))] mod mounted` / `pub(crate) use mounted::{init, on_exit, on_setup}` |
| capability 按特性拆分 | `src-tauri/capabilities/` | `default.json` + 三个 `<id>.json`；`vault.json` 为 `permissions: ["vault:default"]`、`windows: ["main","orb"]` |
| 预置文件 | `config/presets.json` | `full` / `slim` / 三个 `<id>-only` |
| 装配与反向断言 | `src/features/__tests__/coreBoundary.test.ts`；`assembly_contract.rs` | 装配点齐备、足迹冻结、遍历文件不得出现特性名字面量 |

装配成本的口径见 [feature-gating-spec](../store/feature-gating-spec.md) §7.1（11 步）与 §6.3（反向断言清单）。**清单条数以现行脚本为准**，本文不复制数值。

### 1.3 资源与存储层

| 事实 | 证据 | 说明 |
|---|---|---|
| 受管条目 13 条封闭枚举 | `src-tauri/src/app_dirs/registry.rs` 第 65 行 `CoreEntry`、第 376 行 `EXPECTED_ENTRY_COUNT = 13` | 新增 core 条目会破坏计数断言 |
| 可选首段只有一个 | 同文件第 368 行 `OPTIONAL_SEGMENTS = &["security"]` | 特性自有分区**不自登记**进 `CoreEntry`，只占一个首段常量 |
| 自述分区范式 | `src-tauri/crates/assistant-vault/src/storage_section.rs`；`feature_plugins/vault_plugin.rs` 的 core 侧适配器 | 特性 crate 自述条目，core 只做类型映射与转发，不认识条目 `key` |
| 主库加密 | `src-tauri/Cargo.toml` 第 57 行 `rusqlite = { version = "0.31", features = ["bundled-sqlcipher"] }` | 与 `sqlite-vec` 的共存性即 `F2` 的核对面 |
| 硬件事实面 | `src-tauri/crates/assistant-resource-probe/src/lib.rs` 第 102 行 `capabilities()` | 只有 `Storage` / `ProcessTree` 两个 tab；`ProcessSnapshotDto` 只有进程组 `memory_bytes` |
| 下载能力 | 全仓无 `download` / `stream_to_file` 实现；`reqwest` 已启用 `stream` 特性，`sha2` / `hex` 在 workspace | 有原料、无实现 |

### 1.4 契约层

| 事实 | 证据 | 说明 |
|---|---|---|
| ts-rs 导出目录是**全局单值** | `.cargo/config.toml` `TS_RS_EXPORT_DIR = src/vault/core/contract` | 任何直接 `export()` 的 DTO 都会落到 vault 目录 |
| 契约生成另有入口 | `npm run contract:gen`（`feature_mounts.rs` 亦由其生成） | 特性 DTO 走测试侧渲染，不手改生成物 |
| 模型 DTO 已定型 | `src-tauri/crates/assistant-protocol/src/provider.rs` 第 46 行 `ModelConfigDto` | `id` / `name` / `owned_by` / `context_window` / `input_modalities` / `reasoning_levels` / `vision` / `pdf` |

### 1.5 前端设置与能力事实

| 事实 | 证据 | 说明 |
|---|---|---|
| 特性模块聚合 | `src/features/registry.ts` `loadFeatures()` | `setFeatureTools` / `registerConfSlot` / `bindExtensionInput` 三处回填；仅在 main 窗口调用（`src/main.tsx` 第 120 行） |
| 特性设置页落点 | `src/features/types.ts` `FeatureSettings { pages, sections, fields }` | 新设置页须声明 `pageId` / `sectionId` / `group` 三处引用，`collectRefProblems` 做静态校验 |
| 配置组槽位 | `src/features/vault/conf.ts` `vaultConfSlot` | `group` / `invoke` / `namespace` / `pageId` 四字段；`ConfTypeRegistry` 声明模块扩展 |
| 能力三态 | `src-tauri/crates/assistant-providers/src/capability.rs` 第 11 / 35 / 59 行 | `Support { ..., Unknown }` × `Provenance`；目录未收录 → `Unknown / Fallback` |
| 上下文窗口未知即 `None` | `model_catalog.rs` 第 189–204 行；`types/config.rs` 第 118–127 行 `resolve_context_window` | `fallback_context_window` 只认 `gpt-4-32k` / `gpt-3.5-turbo-16k`，其余返回 `None`；**不回退硬编码常量** |

---

## 2 逐命题核对

### 2.1 D1 兼容端点接入 —— 成立（已有能力）

链路已经完整：前端 `local` 格式 → 落库 `type = "local"` → `provider_kind_from_str` 落 `Custom { base_url }` → `create_provider_adapter` 落 `OpenAIAdapter` → `resolve_api_base` 剥掉用户可能写进 `base_url` 的完整端点后缀 → 拼 `/chat/completions` 与 `/models`。Ollama 与 LM Studio 的 OpenAI 兼容层正好在这两个路径上。

**相容性边界（不是缺陷，是既有语义）**：

| 项 | 事实 | 对本地模型的影响 |
|---|---|---|
| `Authorization: Bearer {api_key}` 恒发送 | `openai/discovery.rs`；`openai/chat.rs` 同族写法 | 本地端点通常忽略空 Bearer；需实测（§5 `F4`） |
| `max_tokens: 4096` / `temperature: 0.7` 固定 | `assistant-agent/src/provider_config.rs` | 小参数本地模型可能被 `max_tokens` 截断；不属本地模型专属问题 |
| `list_models` 用同步 `block_on` | `openai/discovery.rs` 第 96–99 行 | 端点不可达时会阻塞调用线程；本地端点未启动是常见态 |

**判定**：D1 不需要新增代码路径。任何「在应用内嵌入本地模型」的落地都必须先说明它与这条既有链路的关系——是复用（则不新增 Provider 代码），还是另起（则要回答「为什么不复用」）。

### 2.2 D2 进程内推理 —— 部分成立

**成立的部分**：

- 拓扑上不引入第二个进程，与「Tauri + Rust 单进程桌面应用」的既有约束一致（[ARCHITECTURE](../ARCHITECTURE.md) §2）。
- `Cargo.toml` 的 `[features]` 用 `dep:` 语法，推理依赖可做成 optional，关闭态不进依赖图。

**不成立 / 待验证的部分**：

| 障碍 | 事实 | 后果 |
|---|---|---|
| 无推理依赖与构建链先例 | `src-tauri/crates/assistant-providers/Cargo.toml` 无 `llama` / `ort` / `candle`；`src-tauri/Cargo.toml` `[build-dependencies]` 只有 `tauri-build`，无 `cc` / `cmake` | llama.cpp 系需要 C++ 工具链与 CMake，是本仓**首次**引入非 Rust 构建链；`F2` |
| 崩溃隔离为零 | 进程内 ggml 段错误 = 整个应用退出 | 与「隐私敏感内容处理」的可用性承诺冲突；`F3` |
| 模型常驻内存与 WebView 同进程 | 无独立内存域 | 加载 4B 量化模型（GB 级）会与 UI / 图像解码争内存 |
| 无运行时状态事实源 | 无「已加载 / 加载中 / 显存占用 / 卸载」状态 | `N9` |

**判定**：D2 **不是**「能不能做」的问题，而是「做进去之后要额外承担什么」的问题。分析层面的结论只有一句：进程内推理在拓扑上相容、在工程代价上无先例。

### 2.3 D3 sidecar 独立进程 —— 不成立

三条独立证据同时成立，任一即足以否决：

1. `src-tauri/tauri.conf.json` 的 `bundle` 段只有 `active` / `targets` / `category` / `copyright` / `icon`，**无 `externalBin`、无 `resources`**——sidecar 从未被使用过。
2. 「不引入外部服务」是既有约束：[ARCHITECTURE](../ARCHITECTURE.md) §2 的技术栈表与 [KB-RAG-REFERENCE-ANALYSIS](./KB-RAG-REFERENCE-ANALYSIS.md) §1 已把「独立向量库进程」「外挂向量服务」列为与单进程形态冲突。
3. 产物切换属 package 级能力：[FEATURE-OPTIONAL-BINARY-ANALYSIS](./FEATURE-OPTIONAL-BINARY-ANALYSIS.md) `D3` / `D3'` 已判定「特性 id 无法安全切换可执行文件产物」，多产物只能升级为独立 package。

**判定**：D3 与特性体系**直接冲突**，不是「多一个开关」。

### 2.4 D4 可选特性装配 —— 成立

门控机制是**单源 + 镜像 + 断言**结构：清单加一段、cargo 加一行、其余装配点由遍历与生成覆盖。新增 `local_model` 的固定成本是 11 步装配面（[feature-gating-spec](../store/feature-gating-spec.md) §7.1），后端 cfg 上限每特性 3 行，关闭态要求镜像签名块。

**与既有三个特性的差异点**（这是本节唯一需要指出的实质差异）：现有三特性依赖的都是**本仓 crate + 轻量第三方**（`csv` / `keyring` / `windows` 等）。本地模型若走进程内推理，会成为**第一个带原生构建链的可选依赖**；`N10` 记录这个空白，`F2` 是其验证项。

**判定**：D4 成立，且是唯一能把「本地模型整套能力（UI、命令、目录、依赖）」随一个开关整体进退的机制。

### 2.5 D5 嵌入能力 —— 不成立（当前）

`BaseProviderAdapter` 只有两个方法（`base.rs` 第 237 行附近）。[MODEL-LEVEL-ORCHESTRATION-ANALYSIS](./MODEL-LEVEL-ORCHESTRATION-ANALYSIS.md) 命题 3 的原文结论是「模型调用已有独立的最小面，可被非 turn 执行体直接调用」——它论证的是**调用点解耦**，不是**方法齐全**。嵌入需要 `/embeddings` 或本地引擎的 embed API，当前无任何承载点。

**判定**：嵌入属**新增适配器方法**或**独立执行体通道**，两者都要动 `BaseProviderAdapter` 的签名面（`N1`）。这与「只接聊天」是两条不同工作量的路径。

### 2.6 D6 本地向量检索 —— 未验证

[KB-RAG-REFERENCE-ANALYSIS](./KB-RAG-REFERENCE-ANALYSIS.md) `F2` 原文：「`sqlite-vec` 与 `bundled-sqlcipher` 能否静态链接共存」未做过最小 PoC，并指出「混淆档下此项不成立即意味着向量只能明文落盘」。本次核对更新了时点事实：主库仍是 `bundled-sqlcipher`（`src-tauri/Cargo.toml` 第 57 行），全仓仍无 `sqlite-vec` / `tantivy` / `fastembed` 提及（`N8`）。

**判定**：D6 是**未验证前提**，不是不相容。它的结论直接决定「向量能否与主库同事务域」。

### 2.7 D7 硬件事实 —— 不成立（当前）

`capabilities()` 只声明 `Storage` / `ProcessTree`；`ProcessSnapshotDto` 只有进程组 `memory_bytes`（且「取不到为 `null`，禁止填 `0`」）。**没有** GPU 型号、VRAM、整机物理内存、可用磁盘的采样面。

**判定**：任何「按机器能力推荐 / 拒绝加载某个模型」的交互，当前都缺事实源（`N3`）。这属新增采样面，与既有「未实现平台返回 `NotImplemented` + 原因」的口径相容，但不在现有 tab 集合内。

### 2.8 D8 模型文件管理 —— 不成立（当前）

三处缺口互相独立：

| 缺口 | 事实 | 后果 |
|---|---|---|
| 无下载实现 | 全仓无 `download` / `stream_to_file`；`reqwest` 有 `stream` 特性、`sha2` / `hex` 在 workspace | 有原料无实现；断点续传 / 校验 / 进度均需自建 |
| 无目录首段 | `OPTIONAL_SEGMENTS = &["security"]`（`app_dirs/registry.rs` 第 368 行） | 新增首段要改 core 文件，须按足迹冻结规则登记 |
| 无进度事件通道 | 现有事件面为观测模板与任务台账；无「文件级进度」 | 下载中的可见性要么复用既有台账语义，要么新开通道 |

**判定**：D8 是三个独立子缺口（`N4` / `N5`），任一项都不是「加个按钮」。

### 2.9 D9 能力事实三态 —— 部分成立

三态体系本身够用：`Support::Unknown` 与 `Unsupported` 在类型层可分（`capability.rs` 第 7 行注释），目录未收录 → `Unknown / Fallback`（第 130 行注释）。上下文窗口未知时 `resolve_context_window` 返回 `None`，**明确不回退硬编码常量**（`model_catalog.rs` 第 200 行注释）。

**问题在于数据源**：`models-dev.json` 由 `include_str!` 内置（`model_catalog.rs` 第 3 行），本地量化模型 id（如 `qwen3-4b-instruct-q4_k_m`）几乎不可能出现在该目录。结果是**每一个本地模型都落 `Unknown / Fallback`**，包括上下文窗口。

**判定**：三态能表达「不知道」，但本地模型需要一条**显式声明**通道（用户填、模型元数据文件读、端点上报）才能从 `Unknown` 变成 `Supported`（`N6`）。这条通道不在现有 `ModelConfigDto` 的写入路径里。

### 2.10 D10 契约导出 —— 不成立

`TS_RS_EXPORT_DIR` 是全局单值且指向 `src/vault/core/contract`。ts-rs 的 `export()` 落点由该环境变量决定，没有按 crate 覆盖的机制。新特性 DTO 若直接 `export()`，会污染 vault 的契约目录。

**判定**：本地模型的 wire 类型必须走 `npm run contract:gen` 的测试侧渲染路径（既有范式），不能依赖全局导出（`N7`）。

### 2.11 D11 隐私闭环 —— 部分成立（承诺范围需界定）

「本地模型」在**两种拓扑**下给出**两种不同承诺**：

| 拓扑 | 数据边界 | 隐私承诺 |
|---|---|---|
| 外部兼容端点（Ollama / LM Studio，本机 loopback） | 内容离开本进程、进入另一个进程的 HTTP 服务 | 「**不出本机**」成立；「不出本进程」「不经磁盘」不成立（对方进程有自己的日志与缓存策略） |
| 进程内推理 | 内容不离开本进程 | 「不出本机」「不出本进程」同时成立；但模型文件与 KV cache 仍落盘 |

**另外两条与隐私相关的事实**：本地 provider 的 `api_key` 为空时 `save_provider` 走空串分支（不加密、不落凭证）；`base_url` 明文入库（`ProviderRow.base_url`）。两者对本地模型都是无害的，但说明「本地 provider 的落库形态」与云 provider 共用一套表。

**判定**：D11 的关键不是「能不能离线」，而是**承诺写到哪一层**。分析层面只能给出：两种拓扑对应两种承诺，混写会变成虚假承诺。

### 2.12 D12 执行体接入 —— 成立

适配器与 turn 无耦合，`MODEL-LEVEL-ORCHESTRATION-ANALYSIS` 已把「伴生通道」「后台作业」定义为 turn 之外的执行体，并把「嵌入索引」列为伴生通道的典型用途（该文 §1.3 表格）。本地模型作为「模型」而非「节点」被编排，与该文定义域一致。

**边界**：伴生通道的键必须独立于 `conversation_id`（该文命题 10 明确「复用会话并发键」不成立）。本地推理是长耗时操作，这条约束对它是实质性的。

### 2.13 D13 重依赖裁剪 —— 部分成立

- **成立**：`dep:` 语法让 optional 依赖在关闭态完全不进依赖图；`assembly_contract.rs` 的关闭态断言与 `assert-feature-shed` 提供机器化证据。
- **待验证**：原生构建链（C++ / CMake）只在开启态生效这件事没有先例；关闭态 lane 是否仍会因 `build.rs` 或链接器配置而受影响，需实测（`F2`）。

**判定**：机制相容，证据链需新增一条实测。

### 2.14 D14 前端落点 —— 部分成立

- **已就绪**：Provider 设置页的 `local` 格式与两个预设，足以完成「把本地端点接进来」。
- **缺落点**：「应用内模型管理」（列表、下载、加载、卸载、占用、显存）没有任何页面、命令或数据模型。`FeatureSettings` 的 `pages / sections / fields` 三件套可以承载设置项，但承载不了「带进度的长任务」与「运行时状态」。

**判定**：D14 的「接入」半边成立，「管理」半边是空白。

---

## 3 与既有分析的交叉

本文不重复既有分析的结论，只说明引用关系与本次更新的时点差异。

| 既有文档 | 本文如何引用 | 本次更新的时点差异 |
|---|---|---|
| [KB-RAG-REFERENCE-ANALYSIS](./KB-RAG-REFERENCE-ANALYSIS.md) | 引用 `F2`（`sqlite-vec` + `bundled-sqlcipher`）、`R4`（外挂向量服务冲突）、`N8`（检索基建空白） | `N8` 仍成立：全仓仍无 `sqlite-vec` / `tantivy` / `fastembed`；主库仍是 `bundled-sqlcipher` |
| [MODEL-LEVEL-ORCHESTRATION-ANALYSIS](./MODEL-LEVEL-ORCHESTRATION-ANALYSIS.md) | 引用命题 3（适配器最小面可被非 turn 执行体调用）、命题 10（伴生键必须独立） | 无变化；本文补充「最小面不含 embeddings」这一事实（`N1`） |
| [FEATURE-OPTIONAL-BINARY-ANALYSIS](./FEATURE-OPTIONAL-BINARY-ANALYSIS.md) | 引用 `D3` / `D3'`（产物切换只能靠独立 package） | 门控机制本身已由 [feature-gating-spec](../store/feature-gating-spec.md) 定型；本文只引用规格，不引用该文的旧数值 |

---

## 4 缺口清单（`N`）

| 编号 | 缺口 | 现状证据 | 性质 |
|---|---|---|---|
| N1 | `BaseProviderAdapter` 无 embeddings / rerank 方法 | `base.rs` 只有两个方法 | 签名面扩展 |
| N2 | 无进程内推理依赖与原生构建链 | `assistant-providers/Cargo.toml` 无推理依赖；`[build-dependencies]` 只有 `tauri-build` | 首次引入非 Rust 构建链 |
| N3 | 无 GPU / VRAM / 整机内存事实 | `resource-probe` 只有两个 tab | 新增采样面 |
| N4 | 无模型文件下载 / 校验 / 断点续传 / 进度 | 全仓无下载实现；`reqwest` 有 `stream`、`sha2` / `hex` 在 workspace | 新增能力 |
| N5 | 可选分区首段只有 `security` | `app_dirs/registry.rs` 第 368 行 | core 足迹 + 自述分区 |
| N6 | 本地模型能力必落 `Unknown` | `models-dev.json` 内置；`fallback_context_window` 只认两个 GPT id | 需显式声明通道 |
| N7 | ts-rs 导出目录是全局单值 | `.cargo/config.toml` | 契约生成路径约束 |
| N8 | 全仓无向量 / 嵌入基建 | `KB-RAG` `N8`；本次复核仍成立 | 空白 |
| N9 | 无模型运行时状态（加载中 / 已加载 / 占用 / 卸载） | 无对应 DTO 与命令 | 新增事实源 |
| N10 | 关闭态无重依赖先例 | 现有三特性依赖均为本仓 crate + 轻量第三方 | 关闭态证据需实测 |

---

## 5 待验证项（`F`）

| 编号 | 待验证 | 判定意义 | 最小验证方式 |
|---|---|---|---|
| F1 | `sqlite-vec` 与 `bundled-sqlcipher` 静态链接共存 | 决定向量能否与主库同事务域（承 `KB-RAG` `F2`） | 同连接内建虚表 + `PRAGMA key` 的最小 PoC |
| F2 | 进程内推理在 Windows 的构建链 | 决定 D2 / D13 是否真的成立 | 单特性 lane 开启态与关闭态各跑一次 `check` + `assembly_contract`，记录构建时长与产物体积 |
| F3 | 进程内推理的崩溃影响面 | 决定「单进程」是否变成可用性风险 | 故意触发引擎侧异常，观察应用是否整体退出 |
| F4 | 空 `Authorization: Bearer` 对 Ollama / LM Studio 的影响 | 决定是否需要为本地端点特判 | 两端点各跑一次 `list_models` 与一次流式对话 |
| F5 | 模型文件体积与首启 / 加载时延 | 决定分发形态与是否需要「按需下载」 | 记录 2B / 4B / 7B 量化档的下载体积、加载耗时、常驻内存 |
| F6 | 未知模型的上下文窗口呈现 | 决定 `N6` 的声明通道形态 | 造一个不在目录的模型 id，走 `resolve_context_window` 全链路，确认前端如何呈现 `None` |
| F7 | 长耗时推理期间的线程模型 | 决定是否需要独立执行体与取消通道 | 在 UI 交互同时跑一次长推理，记录阻塞点 |

F1–F7 回填后须同步改本文对应小节，不得只改代码。

---

## 6 判定汇总

| 相容度 | 命题 |
|---|---|
| **直接相容（已有机制覆盖，无需新增代码路径）** | D1 兼容端点接入、D4 可选特性装配、D12 执行体接入 |
| **部分相容（机制在、能力缺）** | D2 进程内推理、D9 能力事实、D11 隐私承诺范围、D13 重依赖裁剪、D14 前端落点 |
| **不相容（与既有约束冲突）** | D3 sidecar 独立进程、D10 ts-rs 全局导出 |
| **当前不成立（需新增基建）** | D5 嵌入方法、D7 硬件事实、D8 模型文件管理 |
| **未验证（需 PoC 定论）** | D6 本地向量检索 |

**一句话结论**：本地模型「接进来」这件事已经具备全部既有机制；真正待建的是「嵌入方法、硬件事实、文件管理、能力声明、运行时状态」五块基建，以及「进程内推理」这一拓扑带来的构建链与崩溃隔离两个新风险。**哪一种拓扑、做哪几块、什么顺序，属规格职责，本文不作决议。**

---

## 7 边界声明

本文**只**核对相容性。以下内容**不在**本文范围，交付规格：

| 不在范围 | 归属 |
|---|---|
| 选哪种拓扑（兼容端点 / 进程内推理）、用哪个引擎 | 规格的判定章节 |
| 特性 id 命名、`default` 取值、预置组合 | 规格的装配章节 |
| 代码修改点清单（文件 / 函数 / 命令名） | 规格的实施落点 |
| 阶段划分与批次顺序 | 规格的实施批次 |
| 验收断言（静态 / 单元 / 手工） | 规格的验收章节 |
| 前端交互与视觉 | 规格的界面章节 |