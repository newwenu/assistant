# I93 — 本地嵌入模型规格

| 项 | 值 |
|---|---|
| 状态 | 设计规格（待实施）；决策输入见 [local-model-embedded-analysis](../analysis/local-model-embedded-analysis.md) |
| 日期 | 2026-12-04（本版新增 D21「推理方式由用户显式选择」：`accel` 四档 + `gpuLayers`，X4 收窄为「不做自动降层」） |
| 类型 | **可选特性**（`local_model` feature：前端 `src/features/local_model/` + 可选 crate `assistant-local-model` + 特性插件 + 受管分区 + 外部根（只读引用，不持久化）+ 设置页 + 工具页 + **聊天接入** + 验收） |
| 依据 | [local-model-embedded-analysis](../analysis/local-model-embedded-analysis.md)（拓扑、后端选型、排除项的核对结论）、[feature-gating-spec](./feature-gating-spec.md)（§7.1 新增特性 11 步、`R5` 用 `dep:`、`R6` cfg 只落两处、`R18` 只禁止**纯前端**工具占 feature）、[doc-naming-spec](./doc-naming-spec.md)、[dom-identifier-spec](./dom-identifier-spec.md)、[tasklist-writing-spec](./tasklist-writing-spec.md)、[CODE-SPLIT-PRINCIPLE](../principle/CODE-SPLIT-PRINCIPLE.md) |
| 关联 | [ARCHITECTURE](../ARCHITECTURE.md)、[crate-architecture](./crate-architecture.md)、[I88-notes-tool-spec](./I88-notes-tool-spec.md)（特性工具 + 特性 crate + 自述分区的结构范本）、I91-config-subdir-spec（已归档，配置组落点）、[I93a-app-dir-managed-base-pre-spec](./I93a-app-dir-managed-base-pre-spec.md)（前置：`<root>` 的第四基根只提供位置，不含准入与回退）、[I93b-disk-free-space-pre-spec](./I93b-disk-free-space-pre-spec.md)（前置：可用空间事实）、[I93c-unmanaged-root-pre-spec](./I93c-unmanaged-root-pre-spec.md)（前置：不受管根与只读引用）、[I93d-local-model-storage-spec](./I93d-local-model-storage-spec.md)（子规格：位置选择、目录布局、文件层、存储分区、存储类命令与 DTO）、KB-RAG-REFERENCE-ANALYSIS（已归档，向量检索被单进程约束排除的结论来源）、MODEL-LEVEL-ORCHESTRATION-ANALYSIS（已归档，伴生通道形态，本版不用）、`src/features/__tests__/coreBoundary.test.ts`（新增特性改动 core 文件数的机器化清单） |
| 一句话 | 本地模型是**可选特性**（`local_model` feature，`default: false`）：进程内静态链接 llama.cpp（CPU 地板 + macOS Metal / Windows·Linux Vulkan），模型有两类来源——**受管**（用户自备 GGUF 导入 `local-models/`）与**不受管**（用户在本次会话打开的外部目录，只读就地使用、**不持久化**）；设置页与工具页经**特性自有十三条命令 + 一条流式事件**使用，聊天则经**既有 `chat_*` 命令**（宿主注入适配器，`provider_id` 用保留字面量 `local-model`）；不注册 Provider、不写 `providers` 表、不起 sidecar、不发网络请求、不做向量检索；推理方式（纯 CPU / 全 GPU / 混合卸载层数）由用户在设置页显式选择（D21） |

本文只做三件事：把分析文档的判定**落到可执行的接口与文件落点**、把「隐私不出进程」拆成**可断言的不变量**、把装配与门禁**逐项对齐 feature-gating 的 11 步**。历史文档与参考项目只提供结论，不提供设计。

**拆分边界**：磁盘上的模型文件（位置选择、目录布局、文件层动作、存储分区、存储类命令与 DTO、conf 落点）全部在子规格 [I93d](./I93d-local-model-storage-spec.md) 定义，本文**只引用不复述**；本文负责引擎（`engine.rs`）、提示词与流式、错误码总表、命令装配与事件、前端页面、**聊天接入的装配路径与链路对齐（§2.1 / §2.2 / §8.8）**、装配与门禁、不变量全集与验收框架。

**存储模型只有一个设计来源**：后端存储模型（位置选择、来源分类、目录布局、文件层动作、存储分区、存储类命令与 DTO、conf 落点）由 [I93d](./I93d-local-model-storage-spec.md) 托管；外部目录的通用分类、策略档与共享层由 [I97](./I97-external-dir-spec.md) 托管。本文凡涉及存储处只给结论与边界，**不提供第二套判据、不重复字段表**——两处定义必然漂移。

**本规格相对分析文档的落地口径**：分析文档给的是「相容性结论 + 缺口清单」，本文给出「选哪条路径、改哪些文件、用什么命令、凭什么验收」。凡是分析文档标为**待验证**的，本文一律登记进 §11 `TBR`，**不以假设代替实测**。

---

## 0. 判定

| 编号 | 判定 | 依据 |
|---|---|---|
| D1 | 拓扑是**进程内推理**：模型权重与应用同进程，推理在应用自有的阻塞线程池里跑；**不做** sidecar、独立进程、独立服务端口、本地 HTTP 端点 | 单进程桌面应用是既有约束（分析文档 F2）；起 sidecar 会引入进程管理、端口分配、退出清理、防火墙四类新面，且与「不依赖外部网络 API」的初衷相反 |
| D2 | 引擎绑定用 **`llama-cpp-2`（llama.cpp 静态链接）**；加速面 = **CPU 地板 + 每平台恰好一个内置后端**（macOS → Metal，Windows/Linux → Vulkan）；这是**编译面**（每平台只编一个 GPU 后端），**运行面由谁在算**见 D21；**否决** `GGML_BACKEND_DL` 动态后端、CUDA/HIP/ROCm/SYCL/OpenCL/CANN | 静态链接保证「一个可执行文件即可跑」（分析文档 F5）；DL 后端要随包分发多个动态库、解析路径、签名，且让「关闭特性即真删除」失效；多厂商后端会让 CI 与分发矩阵不可收敛（N16 无 Windows CI） |
| D3 | **不注册为 Provider**：不新增 `ProviderKind` 变体、不改 `create_provider_adapter` 的既有分派、不改 `local` 格式与 Ollama/LM Studio 预设、**不写 `providers` 表**。**接入聊天走宿主侧注入**：特性在插件 `on_setup` 向 core 的**通用嵌入式来源注册表**登记一个来源（`provider_id = "local-model"`），宿主在 `adapters/input_source.rs` 解析适配器时先查注册表、未命中再走既有 `create_provider_adapter`；实现 `BaseProviderAdapter` 的 shim 落 `cmd/local_model/adapter.rs`（已在 `cmd/mod.rs` 的单个 `#[cfg]` 之下，**不新增 cfg 行**） | 新增 `ProviderKind` 变体在关闭态是死分支（违反真删除，`R6`）；Provider 语义是「外部端点 + 凭据」，进程内模型两者皆无；`providers` 表是**持久真源**，特性关闭后行仍在，选择器会出现指向不存在适配器的死条目（D15 的「不可达不是删除」只管磁盘文件，不管表行）；注册表是**特性无关**的通用装配点（与 `register_conf_applier` 同类），关闭态为空表、`create_provider_adapter` 行为逐字不变，不构成特性残留。详见 §2.1 |
| D3a | **身份用保留字面量，不用表行**：会话行 `provider_id = "local-model"`；`model_id` 是**复合身份**（受管 `managed:<id>`、外部 `external:<rootPath>\|<id>`），适配器从 `model_id` 反解 `LocalModelRefDto` | 会话行是模型身份唯一真源（I36b `V3`）；`id` 跨来源可重名（I93c J11），裸 `id` 无法区分「受管同名」与「外部同名」；复合串让「选中项 → 会话行 → 适配器」三者同源，不需要第二套映射 |
| D3b | **缓存能力改由适配器声明**：`BaseProviderAdapter` 新增默认方法 `cache_capability()`（默认委托 `self.kind().cache_capability()`，既有适配器行为零变化），内核的 `cache_capable_of` 改读适配器而非 `ProviderRow.type_`；本地适配器覆写为 `CacheCapability::None` | 合成行的 `type_` 只能落到 `ProviderKind::Custom`（`provider_kind_from_str` 的兜底），照旧从 row 反推会得到 `Read`——把「不上报缓存」编造成「能读缓存」，污染命中率分母（违反 D8 / INV5）。`ProviderKind::cache_capability` 的注释本就写着「由适配层声明，不由上报字段反推（M14）」，本次只是把「适配层」从枚举种类换成适配器实例 |
| D4 | 特性名 `local_model`，`config/features.json` 里 `default: **false**`；ACL 插件名 / 前端 namespace / 工具 id 是 `local-model`（下划线转连字符），配置组名是 `local_model` | `default: false` 的理由是**构建链代价**（C++ 工具链 + Vulkan SDK + 首次编译时长），不是功能取舍；`default: true` 会让默认构建也依赖原生工具链（违反「默认构建零额外前置」）。ACL 名转换由 `build.rs` 的 `acl_plugin_name()` 与 `gen-feature-assembly.mjs` 同规则派生 |
| D5 | 模型来源：**用户自备 GGUF**——受管通道经文件选择器导入受管分区；不受管通道由用户在本次会话打开外部目录、只读就地使用（**不持久化**，I93c J7）；v1 **不做**下载、不做格式转换、不做量化 | 下载要联网，直接推翻隐私前提；转换/量化要额外的 Python 或 C++ 工具链，与本特性的「只做推理」定位冲突 |
| D6 | **目录即登记表**：`<root>/local-models/models/*.gguf` 是受管模型的唯一真源，**不建索引文件、不建模型索引表、不写 `extensions.json`** | 索引文件 = 第二真源，必然出现「文件在、索引不在」或反之；模型 id 直接取文件名主干，元数据从 GGUF 头现读（§4.2）。**唯一例外**是外部目录引用——它记的是**用户输入的目录路径**（无法从目录反推），但该引用**不持久化**，只存在于当前会话（I93c J7）；模型本身仍以目录为真源（I93c J6） |
| D7 | **单实例**：同一时刻至多一个已加载模型、至多一个在飞推理；第二次 `load` / 第二次 `chat` 一律 `Busy` | 多实例要按模型分区显存/内存预算与并发调度，v1 的收益不抵复杂度；单实例让「加载即替换」语义与卸载时机确定 |
| D8 | **事实字段不编造**：`contextTrain` 缺失即 `null`（前端显示「未知」）；`backend` 无法观测即 `unknown`；不把常量当事实回填 | 与分析文档「能力事实三态 + 来源」一致；编造的事实会污染上层判断（I75 能力状态的同类教训） |
| D9 | **隐私承诺 = 进程边界**：引擎路径**没有任何 HTTP 客户端可用**（crate 的依赖图里不出现网络库），并以 `tests/privacy.rs` 机器断言（`cargo metadata` 依赖图，不扫字面量） | 口头承诺不可验；把「不发请求」降级为「依赖里没有能发请求的库」是可机器检查的强约束（INV3）。断言必须走依赖图：字面量扫描漏 `[dependencies.foo]` 表形式、漏 `package = "..."` 重命名、漏传递依赖（§9.3） |
| D10 | 崩溃面**不做子进程隔离**：Rust panic 用 `catch_unwind` 兜住并落 `LocalModelError`；段错误/`abort` 直接终止应用，复用既有崩溃落盘，登记为已知风险 | 隔离的唯一手段是独立进程，与 D1 冲突；llama.cpp 的段错误在本进程内无法恢复，只能让「上次异常退出」可观测（N14） |
| D11 | 契约走**测试侧渲染**：DTO 派生 `TS` 但**不带 `export` / `export_to`**，由 `assistant-local-model/tests/contract_bindings.rs` 用 `decl(&cfg)` 显式写到 `src/features/local_model/contract/local_model.contract.ts`；**不使用**全局 `TS_RS_EXPORT_DIR` | 全局导出目录是单值且当前指向 `src/vault/core/contract`（N11），复用会把本地模型类型写进 vault 目录；测试侧渲染是 `protocol_bindings.rs` 已验证的范式（N12） |
| D12 | 消费面三条：**设置页**（参数 + 模型管理）+ **特性工具页**（选模型、输入、流式输出）+ **聊天**（作为可选的模型来源，经宿主注入适配器，§2.1）；前两者共用特性 service 层，聊天走 core 的既有链路 | 配置组必须挂在设置页才有渲染位（conf 槽 `pageId` 指向页面）；工具页提供「不依赖聊天上下文」的裸推理面；聊天是最主要的真实使用面，不接入等于特性只有「能加载、能试一句」 |
| D13 | v1 明确**不做** embedding / 向量检索（模型只做生成） | 分析文档 F1：`sqlite-vec` 需 `rusqlite` 特性改造（当前是 bundled-sqlcipher，N15），`fastembed` 要 ONNX Runtime，`candle` 要第二套推理栈——三者都会把「一个引擎」变成「两个引擎」；生成式能力已覆盖隐私处理的 v1 需求 |
| D14 | 文案键前缀固定 `settings.local_model.` / `tools.local_model.`（**下划线**），与关闭态探针 `--prefix settings` 的针孔 `<prefix>.<feature>.` 对齐 | 探针按 `settings.local_model.` 字面量扫描 `dist`（§9.3）；工具 id 是 `local-model` 但文案键用特性名，与 `serial_debug` 的既有做法一致（N21） |
| D15 | 特性关闭是**不可达不是删除**：`local_model` 关闭后命令、引擎、UI 一并消失；`local-models/` 目录与已导入模型原样留在盘上，重新开启即恢复 | 与 vault 同一取舍；模型文件是用户花时间下载/搬运的大文件，不能因关开关而删 |
| D16 | **受管位置必须显式选择，无默认回退**：三档（`local` / `portable` / `custom`），未选择即不存在任何受管位置，受管命令返回 `locationUnavailable`；三档的声明形态（单字段 `ExtStore`，天然互斥、无优先级）、切换重启生效、不迁移，**判据与写入顺序全部在 [I93d §1 / §4](./I93d-local-model-storage-spec.md) 与 [I93e §1–§2](./I93e-custom-root-spec.md)**，本文只保留结论 | 存储模型只有一个设计来源（I93d）；本文复述会立刻与 I93d 漂移。结论本身源于「位置若做成配置组字段则循环」与「`SectionEntry.scope` 是 `&'static`」，推导见 I93d §1 / I93e §1 |
| D17 | **管理面只在设置页**：列表 / 导入 / 删除 / 加载 / 卸载 / 位置 / 参数全在设置页；工具页只做「选模型 + 推理」，**不重复**管理动作（§8.6） | 两处同源 UI 必然出现「一处删了另一处还显示」的状态分叉；I88 的工具页范式即「工具页只做使用面」 |
| D18 | **占用与余量的口径固定**：已占用 = 列表内 `sizeBytes` 之和（前端求和，**不**再走一次目录遍历）；余量 = `available_space()` 现取（I93b J4 不缓存） | 已占用再走 `fs_stats` 会与列表的扫描产生两套时刻，出现「列表 3 个文件、占用却按 4 个算」；余量必须现取，缓存会让「刚删完 10 GiB」的界面继续报旧值 |
| D19 | **两类来源**：受管（`<root>/local-models/models/`，读写删）+ 不受管（用户在本次会话打开的任意目录，**只读**、**不持久化**）；来源分类、权限矩阵与文件层动作全部在 [I93d §2 / §3](./I93d-local-model-storage-spec.md)，本地模型特化见 [I93c](./I93c-unmanaged-root-pre-spec.md)，本文只保留结论 | 只保留理由：用户已有的大模型目录复制一份等于空间翻倍，且用户不希望应用「拥有」那个目录 |
| D20 | **外部根不进存储页**：不声明条目、不盘点、不计入 `totals`；设置页单列「外部模型目录」块 | 存储页回答「我们管了多少」，不受管目录不是我们的账；判据在 [I93d §7](./I93d-local-model-storage-spec.md) / [I93c J4 / J5](./I93c-unmanaged-root-pre-spec.md)，本文不复述 |
| D21 | **推理方式由用户显式选择，意图与事实分离**：`accel` 四档 `auto` / `cpu` / `gpu` / `hybrid`；`hybrid` 的卸载层数由 `gpuLayers` 指定（`null` 按 `gpu` 处理，即全部层）。**意图**在 `LocalModelConf`（`accel` + `gpuLayers`），**事实**在 `LocalModelStatusDto`（`backend` + `gpuLayers`）；配置**只在 `load` 时读取**，已加载模型不因改配置而切换后端（卸载后重新加载才生效）。**不做自动降层**（X4 的收窄） | llama.cpp 的分层卸载是「每个张量选一个后端」：支持「前 N 层 GPU + 其余 CPU」（`n_gpu_layers`），但**同一层不能由 CPU 与 GPU 分摊**——不存在真正的并行分摊（分析文档 F5 的 `ggml_backend_sched` 语义）。没有显存事实（N24 / TBR11），替用户自动选层数会变成难复现的抖动（K5 的失败面）；显式档位把不确定性交还给用户，且 `auto` / `cpu` 的既有回退语义完全不变（D2 的承诺只在编译面，不在运行面）。KV cache 是否随层上 GPU 不单独暴露，跟随 llama.cpp 的 `offload_kqv` 默认行为（TBR12） |

---

## 1. 现状基线

实施前必须成立的事实，实施后除本规格列明的改动外不得变化。

| 编号 | 事实 | 位置 |
|---|---|---|
| N1 | 前端已有 `local` 格式与 Ollama / LM Studio 预设（`kind: "local"`，`baseUrl` 默认 `http://127.0.0.1:11434` / `:1234`），无需新增 UI 格式 | `src/settings/core/provider/providerDefinitions.ts` |
| N2 | 后端 provider 分派是 `provider_kind_from_str()` → `create_provider_adapter()`；`ProviderKind` 为封闭枚举，适配器统一实现 `BaseProviderAdapter` 的两个方法 | `src-tauri/crates/assistant-providers/src/base.rs` |
| N3 | Provider 配置落 `assistant.db` 的 `providers` 表，含 `apiKey` 掩码与 `baseUrl`；与「进程内模型」无交集 | `src-tauri/src/cmd/provider.rs`、`assistant-storage` |
| N4 | 可选特性清单当前三条：`vault` / `timekeeper` / `serial_debug`，全部 `default: true`；`presets.json` 有五条预置（`full` / `slim` / `vault-only` / `timekeeper-only` / `serial-debug-only`） | `config/features.json`、`config/presets.json` |
| N5 | `Cargo.toml` 的 `[features]`：`default = ["vault", "timekeeper", "serial_debug"]`，每条特性用 `dep:` 语法引可选 crate | `src-tauri/Cargo.toml`（`[features]` 段） |
| N6 | 特性挂载是**生成物**：`feature_mounts.rs` 的 `MOUNTS` 逐项登记 `id` / `plugin` / `on_setup` / `on_exit`，文件内**零 cfg**；`plugins.rs` 用 `for mount in mounts()` 无条件遍历 | `src-tauri/src/feature_mounts.rs`、`src-tauri/src/plugins.rs` |
| N7 | 插件边界范式：`<id>_plugin.rs` 内一对互斥 `#[cfg]` 块（真实现 + 同签名空实现），块外 `pub(crate) use mounted::{init, on_exit, on_setup};`；空实现块 `init()` 返回不带 `invoke_handler` 的 `Builder::new(<acl-name>).build()` | `src-tauri/src/feature_plugins/vault_plugin.rs`（真实现 `init` 与空实现 `init`） |
| N8 | 插件 ACL 由 `build.rs` **自动派生**：扫描 `src/feature_plugins/*_plugin.rs`，取 `plugin_commands()` 并 `default_permission(AllowAllCommands)`；仓库内**没有**手写 `permissions/<id>/default.toml` | `src-tauri/build.rs` |
| N9 | 特性 capability `capabilities/<id>.json` 是**生成物**：`gen-feature-assembly.mjs` 按最小面产出 `{"<acl>": "default"}`，acl 名为 id 的 `_`→`-` | `scripts/gen-feature-assembly.mjs`、`src-tauri/capabilities/vault.json` |
| N10 | 受管目录首段只有 `OPTIONAL_SEGMENTS = ["security"]`，核心条目封闭枚举 `CoreEntry` 共 13 条（`EXPECTED_ENTRY_COUNT = 13`） | `src-tauri/src/app_dirs/registry.rs` |
| N11 | 全局 ts-rs 导出目录是单值 `TS_RS_EXPORT_DIR = src/vault/core/contract`；vault 用 `#[ts(export, export_to = "vault.contract.ts")]` + `cargo test -p assistant-vault --lib export_bindings` 落盘 | `.cargo/config.toml`、`src-tauri/crates/assistant-vault/src/dto/conf.rs` |
| N12 | 契约的另一条范式是**测试侧渲染**：`protocol_bindings.rs` 用 `Config::from_env().with_large_int("number")` + `T::decl(&cfg)` 拼出文件，显式写路径，并用「源码派生类型集合 vs declarations 集合」双向差集断言防漏注册 | `src-tauri/crates/assistant-protocol/tests/protocol_bindings.rs` |
| N13 | 事件范式：`protocol::events::emit_broadcast(app, event, payload)` 接受任意 `&str` 事件名；事件名常量集中在 core 的 `event_name` 模块（kebab 或 `域:动作` 两种命名都在用） | `src-tauri/src/protocol/events.rs` |
| N14 | 崩溃落盘已存在（`assistant-crash` crate），日志与崩溃同根（`dirs.logs()`） | `src-tauri/Cargo.toml`、`src-tauri/src/plugins.rs` |
| N15 | `rusqlite` 当前是 `bundled-sqlcipher`；`sqlite-vec` 需要另加特性，属 F1 的改造点 | `src-tauri/Cargo.toml`、分析文档 F1 |
| N16 | CI 只有 `ubuntu` 与 `macos` 两条 lane，Windows 不进 CI；每条特性需三条 lane（`cargo check` / `assembly_contract` / `assert-feature-shed`）+ 关闭态字符串探针 + slim 构建 `__<ID>_ENABLED__=0`，`default: false` 的特性还需 full 构建 `__<ID>_ENABLED__=1` | `.github/workflows/ci.yml`、`src/features/__tests__/coreBoundary.test.ts` |
| N17 | 每特性后端 cfg 行数上限 `FEATURE_CFG_LIMIT = 3`（当前三条特性各 3 行：插件两行 + `cmd/mod.rs` 一行） | `src-tauri/tests/assembly_contract.rs` |
| N18 | 插件组命令进 `commands.contract.ts` 的来源是 `tauri-build` 产出的 `gen/schemas/acl-manifests.json`，core 组仍只来自 `ipc.rs` 的 `generate_handler!`；新增插件命令后必须重新生成 ACL 才能进契约 | `src-tauri/tests/command_contract.rs`、`src-tauri/gen/schemas/acl-manifests.json` |
| N19 | 特性 conf 槽范式：`ConfSlot { group, invoke, namespace, pageId }` + `declare module "@/settings/core/types/confRegistry"` 注册类型；后端只需一个 getter 命令，写入走 core 的 settings 保存链并经 `register_conf_applier::<T>(applier)` 落到 `apply_conf` | `src/features/vault/conf.ts`、`src-tauri/src/cmd/vault/conf.rs`、`src-tauri/src/feature_plugins/vault_plugin.rs` |
| N20 | 可选分区自述范式：`storage_section.rs` 只用 crate 自有普通类型声明 `VaultStorageEntry { entry, key, segments, scope, coverage, stats_mode, owner, inventory, decl }`，`decl` 含 `action` / `eligibility` / `reason` / `policy` / `auto_active` / `counts_self_logs` / `risk`；插件侧实现 `StorageSection` 适配并在 `on_setup` 里注册；`SEGMENT` 首段由注册处校验 | `src-tauri/crates/assistant-vault/src/storage_section.rs`、`src-tauri/src/feature_plugins/vault_plugin.rs`、`src-tauri/src/cmd/storage/section.rs` |
| N21 | 特性工具 id 可带连字符（`serial-debug`），但文案键用特性名（`tools.serial_debug.*`）；关闭态探针默认前缀 `settings`，工具型特性在 `FEATURE_PROBE_PREFIX` 里改 `tools` | `src/features/serial_debug/tool/meta.ts`、`src/i18n/locales/zh-CN/tools.json`、`src/features/__tests__/coreBoundary.test.ts` |
| N22 | `ConfGroup` 需要 `GROUP` / `LOG_TAG` / `FILE_NAME` / `LOAD_POLICY`，并可用 `get_conf_dir()` 把配置文件挪进自有分区（vault 即落在 `<data>/security/`） | `src-tauri/crates/assistant-config/src/conf_group.rs`、`src-tauri/crates/assistant-vault/src/conf.rs` |
| N23 | 设置项声明是 `settings.fields`（`key` 用 camelCase、`group` 用 conf 组名、`section` 引用本模块 `sections`、`type` 为 `number`/`boolean`/`select`/`string`）；特性页的 `categoryId` 必须引用**本模块** `categories` 里声明的分类 | `src/features/vault/module.ts`、`src/features/types.ts`（`collectRefProblems`） |
| N24 | 资源探测能力只有 Storage / ProcessTree 两类，**没有** GPU 枚举与显存事实 | `assistant-resource-probe`、分析文档 F3 |
| N25 | 命令名在前端必须用字面量，`commandNames.test.ts` 做双向差集；`crypto.randomUUID()` 在本 webview 可用（orchestration 已在用） | `src/services/__tests__/commandNames.test.ts`、`src/features/orchestration/RunPanel.tsx` |
| N26 | 目录引用范式：`path TEXT PRIMARY KEY` + `created_at` / `used_at`，`upsert` 幂等、`forget` 只删行不碰文件、`probe_missing` 标失效——本文**只复用**「路径校验 + 开目录前复检」两项通用能力，**不复用持久化**（I93c §1.3） | `src-tauri/crates/assistant-storage/src/workspaces.rs` |
| N27 | 模块自持 schema 范式：模块内 `const SCHEMA` + `ensure_schema(conn)`，由 `db.rs` 的迁移链末尾调一次；不改既有表 | `src-tauri/crates/assistant-storage/src/orchestration.rs`、`db.rs` |
| N28 | 路径形态规范化有两条既有入口：`tool_setup::validate_workspace_root`（绝对 + `canonicalize` + `is_dir`，返回绑定键）与 `app_dirs::strip_verbatim_prefix`（显示形态剥离 Windows verbatim 前缀）；**不另写第二套** | `src-tauri/src/tool_setup.rs`、`src-tauri/src/app_dirs/form.rs` |
| N29 | 聊天内核的缓存能力判定是 `cache_capable_of(&ProviderRow)`，按 `ProviderRow.type_` 经 `provider_kind_from_str` 反推 `ProviderKind::cache_capability()`；调用点在 `turn/persist.rs` 与 `turn/runner.rs` | `src-tauri/crates/assistant-agent/src/kernel/turn/persist.rs`、`runner.rs` |
| N30 | 会话创建、上下文窗口解析、适配器构造三处都**只认 `providers` 表行**：`create_conversation` 校验 `provider_id` 命中、`resolve_context_window_for_conversation` 读 `models_json`、`input_source` 用 `create_provider_adapter` | `src-tauri/src/cmd/conversation/list.rs`、`to_dto.rs`、`src-tauri/src/adapters/input_source.rs` |
| N31 | 前端 provider 目录是**单源直出**：`useProviderStore.providers` 被 `ConversationView.tsx` 直接消费，`chatStore.syncSelectionFromConversation` 也直接读 `useProviderStore.getState().providers`；`resolveProviderModel` / `resolveDefaultModel` 只做「按 id 查找 + 兜底」 | `src/chat/ConversationView.tsx`、`src/stores/chat/chatStore.ts`、`src/chat/core/providerModel.ts` |
| N32 | `BaseProviderAdapter` 只有 `kind` / `config` / `chat_completion_stream` / `list_models` 四个方法；`ProviderKind` 是封闭枚举，字符串解析走 `provider_kind_from_str` 且**兜底 `Custom`** | `src-tauri/crates/assistant-providers/src/base.rs` |

---

## 2. 与既有 Provider 的分工

本特性**不注册** Provider，但**接入**聊天链路。两条线的分工固定如下，实施时不得越界：

| 事项 | Provider 链路（既有） | 本地模型特性（本规格） |
|---|---|---|
| 语义 | 外部端点 + 凭据（含用户自备的 Ollama / LM Studio） | 进程内模型，无端点、无凭据 |
| 配置落点 | `assistant.db` 的 `providers` 表（N3） | `local-model-config.json`（conf 组，§6）；**不写** `providers` 表 |
| 模型来源 | 端点 `/models` 或用户手填 | 受管分区里的 GGUF（I93d §2）或用户本次会话打开的外部目录（只读、不持久化，I93d §2 两类来源） |
| 身份 | 表行 `id`（uuid）+ 端点侧 model id | 保留字面量 `provider_id = "local-model"` + 复合 `model_id`（D3a） |
| 适配器来源 | `create_provider_adapter`（按 `ProviderKind` 分派） | 宿主侧 shim，经**通用嵌入式来源注册表**在 `input_source.rs` 注入（§2.1） |
| 调用入口 | `BaseProviderAdapter` → agent 内核 / 聊天链路 | 同一条内核链路（经 shim 注入 `TurnInput`）+ 特性自有 `local_model_chat`（§5，与聊天共用同一引擎实例） |
| 特性关闭 | 不受影响 | 命令、引擎、UI、注册表条目一并消失；`create_provider_adapter` 行为**逐字不变** |

**「不注册 Provider」与「接入聊天」不矛盾**：注册 Provider 指的是**新增 `ProviderKind` 变体 + 持久化表行**，两者都会在关闭态留下残留（枚举变体是死分支、表行是死条目）；接入聊天只需要「适配器能进 `TurnInput`」，而 `TurnInput.adapter` 本来就是**由输入端口构造、内核只消费**（I36b `V3`），注入点天然在宿主侧。§2.1 给出这条路径。

### 2.1 接入聊天：装配路径

```
[特性 crate assistant-local-model]  ← 零新增依赖（不依赖 assistant-providers / assistant-agent）
        │  on_setup 时
        ▼
[feature_plugins/local_model_plugin.rs] ── register_embedded_provider(EmbeddedProvider { id, adapter_factory, row_factory })
        │
        ▼
[src/adapters/embedded_provider.rs]（core，特性无关的空表）
        ▲
        │ 查询（未命中则返回 None，走既有分派）
[src/adapters/input_source.rs] ── Some → 用注册表产出的适配器 + 合成 ProviderRow
                                └ None → 原样调 create_provider_adapter（逐字不变）
        │
        ▼
[TurnInput.adapter: Arc<dyn BaseProviderAdapter>] ── 内核只消费
```

三条硬约束（缺一不可，违反即打回）：

| 编号 | 约束 | 理由 |
|---|---|---|
| C1 | `assistant-local-model` 的 `[dependencies]` **不新增**任何 crate（尤其不依赖 `assistant-providers`） | 进程内推理 crate 为了一个 trait 依赖「HTTP Provider 实现 crate」，会把 Vulkan/llama.cpp 编译面与 reqwest/tokio 绑在一起；且 `assert-feature-shed` 的关闭态可达集会被污染（§9.3） |
| C2 | `BaseProviderAdapter` 的实现（shim）落在 **app crate** 的 `src/cmd/local_model/adapter.rs`，**不落特性 crate** | 只有 app crate 同时看得见「特性 crate 的引擎句柄」与「`assistant-providers` 的 trait」；这也是 I36b `V3` 要求的构造点（`adapters/input_source.rs` 一侧） |
| C3 | 不新增 `#[cfg(feature = "local_model")]` 行 | shim 文件随 `cmd/mod.rs` 已有的那一行 cfg 整体进出，cfg 行数仍是 3（N17 的 `FEATURE_CFG_LIMIT`） |

**shim 的最小面**（`adapter.rs` 只做转发，不含业务）：

| trait 成员 | 本地适配器实现 |
|---|---|
| `kind()` | `&ProviderKind::Custom`（仅作占位；`ProviderKind` 不新增变体） |
| `config()` | 由合成 `ProviderConfig` 静态持有（`base_url` 空串、`api_key` 不参与） |
| `chat_completion_stream(api_key, messages, model, options, cancel)` | 忽略 `api_key`；`model` 按 D3a 反解为 `LocalModelRefDto`；把 `messages` 转成引擎提示词、把 `options` 的采样项映射到 `ChatOptions`；把引擎流式回调包成 `ChatStream`；`cancel` 直通引擎的取消位 |
| `list_models(api_key)` | 忽略 `api_key`；返回当前可枚举模型的 `ModelConfig` 列表（与 `local_model_list` 同源） |
| `cache_capability()` | `CacheCapability::None`（D3b） |

**合成行规则**（`row_factory` 按需产出，**不落库**）：

| 字段 | 值 | 说明 |
|---|---|---|
| `id` | `local-model` | 与 `provider_id` 同源；usage 记录据此落 `provider_id` |
| `type_` | `local_model` | `provider_kind_from_str` 会兜底成 `Custom`；**不要**依赖它判缓存能力（D3b） |
| `base_url` | `""` | 无端点语义；shim 不使用 |
| `api_key_encrypted` | `""` | 宿主**跳过解密**（内置来源没有凭据），`TurnInput.provider.api_key` 传空串 |
| `models_json` | 由注册表按需序列化 | `context_window` = GGUF `context_train`；`input_modalities = ["text"]`；`vision` / `pdf` / `attachment` = `unsupported` + `source: "catalog"`（引擎实现决定，非端点上报、非实测） |
| `effort_support` | 空 | 无推理档位，选择器据此不显示档位控件 |

**为什么不做「crate 内部接线」**（用户否决的路径）：在 `assistant-local-model` 里实现 `BaseProviderAdapter` 需要它依赖 `assistant-providers`，直接违反 C1；而 core 也**不允许**反向依赖特性 crate（特性关闭时 crate 不存在），所以「特性 crate 自己注册适配器」在依赖图上无解——**只有 app crate 的 shim 能同时看到两边**。

### 2.2 接入聊天：链路对齐清单

聊天链路的事实来源是**会话行 + `ProviderRow` + 模型目录**，接入内置模型必须逐项对齐，缺一项就会出现「选择器能选、跑起来对不上」：

| 链路点 | 既有行为 | 接入后 | 改动 |
|---|---|---|---|
| 会话创建校验 | `create_conversation` 要求 `provider_id` 命中表行 | 先查注册表，命中即放行 | `cmd/conversation/list.rs` +1 分支 |
| **发消息校验** | `chat_insert` 在写行前要求 `provider_id` 命中表行，否则 `ProviderNotFound` | 先查注册表，命中即放行（**不改** `ProviderNotFound` 对真不存在的 provider 的语义） | `cmd/chat/insert.rs` +1 分支 |
| 详情取适配器 | `input_source::turn_input` 读表行 → `create_provider_adapter`；`input_source::provider` 只读表行 + 解密 | 先查注册表，命中即用 shim + 合成行 | `adapters/input_source.rs`（两处） |
| 凭据 | 解密 `api_key_encrypted` | 内置来源直接给空串，**不解密** | 同上 |
| 上下文窗口 | `resolve_context_window_for_conversation` 只认表行 `models_json` | 合成行补上 `models_json` | `cmd/conversation/to_dto.rs` |
| 占用估算 | `conversation_detail` 取表行做分支出站投影估算，取不到即不估算 | 先查注册表，命中则用合成行估算 | `cmd/conversation/detail.rs` +1 分支 |
| 缓存能力 | `cache_capable_of(&ProviderRow)` 按 `type_` 反推；`TurnPersister::set_source` 内部自行判定 | 改由**适配器**声明：`set_source` 增参 `cache_capable: bool`（runner 用 `input.adapter.cache_capability().is_capable()` 求得）；既有适配器的默认实现走 `kind().cache_capability()`，行为不变 | `assistant-agent` 的 `persist.rs`（`set_source` + 删 `cache_capable_of`）、`runner.rs`（`set_source` 调用点 1 处 + usage 记录 1 处） |
| 附件投影 | 按模型 `input_modalities` 投影 | 合成模型只声明 `text` → 图片/PDF 转文本占位 | 无需改动 |
| usage 记录 | 按 `TurnInput.provider.row.id` | 落 `provider_id = local-model`、`cache_capable = false` | 无需改动 |
| 会话标题生成 | 前端 `turnOrchestrator` 用首条消息截断生成标题（`fallbackTitleFromUserMessage`），**不读表行、不调 LLM** | 行为不变 | 无需改动 |
| 自动压缩 | `TauriCompactionSink::load` 读表行，查不到即 warn 并跳过 | 查不到合成行 → 自动跳过（无用户可见错误） | 无需改动（§10 `X18`） |
| 手动压缩入口 | `ConversationView` 的压缩动作调 `chat_compact`，后端读表行 | 内置模型会话**隐藏入口**（按目录条目来源标记判定） | `src/chat/ConversationView.tsx`（与选择器改动同文件） |
| 前端选择器 | `useProviderStore.providers` 直出 | 加一层**目录合并**：DB provider + 内置来源 | `src/chat/core/providerCatalog.ts`（新增）+ `ConversationView.tsx` + `chatStore.ts` |

前端合并层**不改选择器与选中项逻辑**：`resolveProviderModel` / `syncSelectionFromConversation` 只认「provider 数组」，把内置来源合成进这个数组即可全链路识别；合并层必须是**通用注册表**（`registerExternalProviderSource`），不得写死 `local-model` 字面量。

---

## 3. 边界

### 3.1 与「隐私处理」需求的关系

本特性只保证三件事，且都写成可断言的不变量：

1. **不出进程**：引擎路径没有可用的 HTTP 客户端（INV3）；
2. **不出受管分区**：受管模型文件与配置只落在 `<root>/local-models/`（INV2）；外部目录只在其中**读**，一个字节也不写（INV16）；
3. **不改写用户输入**：超上下文报错而不是静默截断（INV6）。

「隐私处理」的具体业务动作（脱敏、摘要、分类）v1 由用户在工具页手工完成，**不做**自动化流水线——自动化需要编排接入，属 v2。

### 3.2 与相邻能力的分工

| 能力 | 负责 | 本特性不负责 |
|---|---|---|
| 聊天单轮链路 | 由宿主注入适配器后走既有内核（§2.1） | 不注册 Provider、不写表行、不改 `create_provider_adapter` |
| agent 编排 / 伴生通道 | 多步任务、工具调用、预算 | 不做模型级编排接入（分析文档的伴生通道形态 v1 不用）；**接入聊天不等于接入编排** |
| 存储盘点 | 分区条目体积、回收资格 | 模型文件**不可回收**（I93d §7 的 `action: None`），盘点是只读观测 |
| 资源探测 | 进程树 / 存储可用量 | 不做 GPU / 显存探测（N24 / TBR11），加速面只报 `backend` / `gpuLayers` 的实测值或 `unknown` / `null`（D8 / D21） |

### 3.3 明确不做

见 §10 `X`。

---

## 4. 引擎与模型文件

### 4.1 crate 结构

```
src-tauri/crates/assistant-local-model/
├── Cargo.toml
├── src/
│   ├── lib.rs              // 模块导出；不含任何 cfg
│   ├── conf.rs             // LocalModelConf（ConfGroup）
│   ├── error.rs            // LocalModelError（封闭枚举 + Display）
│   ├── gguf.rs             // GGUF 头解析（只读 KV，不读张量）
│   ├── root_policy.rs      // 位置选择策略：MARKER / location_state / available_root（I93d §1）
│   ├── paths.rs            // ManagedModelDir / ReadOnlyDir 两类路径（I93c §3.1）
│   ├── files.rs            // 扫描 / 导入 / 删除 / 文件名校验
│   ├── engine.rs           // 加载 / 卸载 / 生成循环 / 取消
│   ├── storage_section.rs  // 分区自述（LM1/LM2）
│   └── dto/
│       ├── mod.rs
│       ├── conf.rs         // LocalModelConfDto / LocalModelAccelDto
│       └── model.rs        // 信息 / 状态 / 入参 / 事件载荷 / 错误
└── tests/
    ├── contract_bindings.rs // 契约渲染（D11）
    └── privacy.rs           // 依赖表无网络库断言（INV3）
```

crate **不依赖** app crate、不依赖 `assistant-protocol`（与 vault 同构，N20）；依赖表最小集：`serde`、`serde_json`、`ts-rs`、`log`、`assistant-config`（仅 `ConfGroup`）、`llama-cpp-2`。

crate **也不依赖** `assistant-providers` / `assistant-agent`：聊天接入用的 `BaseProviderAdapter` 实现（shim）在 app crate 的 `src/cmd/local_model/adapter.rs`，crate 只暴露引擎句柄（§2.1 C1/C2，INV23）。

### 4.2 GGUF 头解析（`gguf.rs`）

只读文件头，**不读张量数据**，用于三个事实：

| 事实 | 来源 | 缺失时 |
|---|---|---|
| 是否 GGUF | magic `GGUF`（`u32` LE） | 导入直接拒绝（`InvalidModelFile`） |
| 架构 | KV `general.architecture` | 上下文事实为 `null` |
| 训练上下文 | KV `{arch}.context_length` | `contextTrain = null`（D8） |
| 显示名 | KV `general.name` | 回退文件名主干 |
| 聊天模板存在性 | KV `tokenizer.chat_template` | 走原文续写（§4.5） |

规则：

- 支持版本 2 / 3；版本号不认识 → `InvalidModelFile`（不猜测）。
- KV 值类型走通用跳读（标量按长度跳过、数组按元素类型与计数跳过）；**未知类型即失败**，不做越界读。
- 解析上限：只读到 KV 区结束（首个张量信息之前），KV 条数上限 `4096`，单字符串上限 `1 MiB`；超出即 `InvalidModelFile`。这让「恶意/损坏文件」不会把导入流程拖死。
- 解析全程不 `unwrap`，错误统一映射到 `LocalModelError::InvalidModelFile { detail }`。

### 4.3 模型文件层（`files.rs`）

**本节的细节全部在 [I93d](./I93d-local-model-storage-spec.md)**：目录布局与两类来源（I93d §2）、扫描 / 校验 / 导入 / 删除动作规则（I93d §3）、位置选择策略（I93d §1）、`ManagedModelDir` / `ReadOnlyDir` 的编译期零写入保证（I93d §3 末）。

本文只固定它在 crate 结构中的位置与职责边界：

| 项 | 值 |
|---|---|
| 文件 | `assistant-local-model/src/files.rs`（动作） + `paths.rs`（两类路径类型） |
| 依赖 | 只依赖 `paths.rs` 与 `gguf.rs`；**不依赖** `engine.rs`、不依赖 app crate、不依赖 `assistant-storage`（N20） |
| 职责 | 在给定 `ManagedModelDir` / `ReadOnlyDir` 上做扫描、导入、删除；**不决定**目录在哪（位置由 I93d §1 的 `root_policy` 给出）、**不决定**外部目录的打开与关闭（会话内引用在前端 store，I93d §5） |
| 错误 | 只产出 I93 §4.7 错误码集合中的存储类码；码的定义与 `detail` 口径在 §4.7 |

### 4.4 引擎（`engine.rs`）

状态机（单一实例，D7）：

```
Idle ──load(ref)──> Loading ──成功──> Ready ──unload()──> Idle
                      └──失败──> Error(带 LocalModelError)
Ready ──load(其它 ref)──> Loading（先卸载旧模型）
Ready ──chat──> Ready（推理不改变加载态）
```

| 项 | 规则 |
|---|---|
| 互斥 | 进程内一个 `Mutex<EngineState>`；`Loading` 期间再次 `load` → `Busy`；`Ready` 期间第二次 `chat` → `Busy` |
| 线程 | `load` / `chat` 都在 `tauri::async_runtime::spawn_blocking` 里跑，**不占 IPC 线程**；llama.cpp 自带线程池，`n_threads` 只作参数传入 |
| 推理方式 | `accel` / `gpuLayers` **只在 `load` 时读取**（D21）：`auto` → 不传 `n_gpu_layers`（后端默认，Metal 与 Vulkan 的默认层数见 TBR5 / TBR12）；`cpu` → `n_gpu_layers = 0`；`gpu` → 全部层；`hybrid` → `conf.gpu_layers`（`null` 按 `gpu` 处理）。运行中改 conf **不切换**已加载实例的后端，必须 `unload` → `load` 才生效；`load` 后把**实际**层数写入 `LocalModelStatusDto.gpuLayers`（不可观测即 `null`，INV5） |
| panic | 加载与生成各自包一层 `catch_unwind`，panic 转 `LocalModelError::EnginePanic`；锁用 `lock().unwrap_or_else(|e| e.into_inner())`，不因 poison 二次 panic |
| 锁粒度 | 引擎锁只在「状态读写」上短暂持有；生成循环期间**不持锁**，靠「单 run 槽位」保证互斥（否则 `cancel` 无法进入） |
| 输入路径 | 引擎只接受**已解析好的绝对文件路径**，不认 `id`、不认 `rootPath`；路径解析在命令层完成：`rootPath == null` → `<root>/local-models/models/<id>.gguf`（经 `ManagedModelDir`），否则 → `<rootPath>/<id>.gguf`（经 `ReadOnlyDir`）。解析失败即 `notFound`，不进引擎 |
| 上下文 | `n_ctx = conf.context_tokens ?? contextTrain ?? 4096`；4096 是**引擎参数兜底**，不是事实回填（D8 的边界在「上报字段」上） |
| KV cache | 每个 run 开始前清空，单序列；不做跨 run 复用（复用会让输出依赖上一次请求，难复现） |
| KV offload | **不单独暴露** `offload_kqv`：是否把 KV cache 随层放到 GPU 跟随 llama.cpp 默认行为（由 `n_gpu_layers` 的取值决定），不另设开关；实测结论记入 TBR12 |
| 采样 | `temperature` 取 conf；`top_p = 0.9`、`top_k = 40`、`repeat_penalty = 1.1` 固定（v1 不暴露） |
| 输出上限 | `maxOutputTokens = min(conf.max_output_tokens, n_ctx - prompt_tokens - 1)`；剩余为 0 → `ContextOverflow` |

### 4.5 提示词与模板

| 情况 | 行为 |
|---|---|
| GGUF 有 `tokenizer.chat_template` | 用模型自带模板渲染 `[system?, user]` |
| 无模板 | **原文续写**：`prompt` 原样作为输入，不加任何猜测性包装；`system` 非空时在日志记一行「模型无模板，system 被忽略」 |
| 超上下文 | 在解码前用模型分词器计数，超限即 `ContextOverflow { promptTokens, nCtx }`，**不截断**（INV6） |

### 4.6 流式生成

- 单 run 一条 `LocalModelStreamDto` 序列：`Delta*` → `Done` 或 `Error`；
- `Delta` 合并：累计文本 ≥ 8 token 或距上次发送 ≥ 16ms 才 emit 一次，避免每 token 一次 IPC；
- 结束原因 `finishReason`：`stop`（EOS）、`length`（达 `maxOutputTokens`）、`cancelled`（取消）；
- 取消：`local_model_cancel(runId)` 置 `AtomicBool`；循环每 token 检查一次，置位即 `Done { cancelled }`；
- 取消后**不重试、不续写**，已输出文本保留在前端（用户可复制）。

### 4.7 错误映射

`LocalModelError`（crate 内部）→ `LocalModelErrorDto { code, detail: Option<String> }`：

| `code` | 触发 |
|---|---|
| `notFound` | `id` 无对应文件 |
| `alreadyExists` | 导入时同 `id` 已存在 |
| `invalidModelFile` | 非 GGUF / 版本不认识 / 超上限 / 头解析失败 |
| `busy` | 加载中再加载、推理中再推理、加载中删除 |
| `ioError` | 复制 / 删除 / 读文件失败 |
| `insufficientSpace` | 导入前 `available_space()` 预检不足（I93b；`detail` 含「需要 / 可用」两个字节数，不含路径） |
| `locationUnavailable` | 受管位置不可用；`detail` 为封闭原因码，取读侧 `location_state()` 的非 `ok` 值（`notSelected` / `platformUnsupported` / `exeDirUnresolved` / `markerMissing` / `customRootNotDeclared` / `customRootMissing`）或写侧独有值（`markerWriteFailed` / `customWriteFailed`），不含路径。读侧七值与写侧判据见 [I93d §1.2 / §1.4](./I93d-local-model-storage-spec.md)，本文只列码值 |
| `unmanagedRoot` | 对不受管模型执行删除（`rootPath != null`）；`detail` 固定文案「外部模型不由本应用删除」（I93c J2 / J8） |
| `invalidRoot` | 打开的外部目录不满足「绝对 + 目录 + 可读」；`detail` 为原因码 `notAbsolute` / `notDirectory` / `notUtf8` / `unreadable`，不含路径（共享层 [I97 §4.1](./I97-external-dir-spec.md)） |
| `loadFailed` | llama.cpp 加载失败（含内存不足） |
| `contextOverflow` | 提示词超 `n_ctx` |
| `generationFailed` | 解码失败 |
| `cancelled` | 取消（只出现在事件 `finishReason`，不进命令返回） |
| `enginePanic` | `catch_unwind` 捕获到 panic |

`detail` 只放**技术细节**（llama.cpp 的错误串、IO 错误串），不放绝对路径；前端只在折叠区展示。

---

## 5. 命令与事件

### 5.1 命令表（十三条，全部注册在插件 `invoke_handler`）

本文只列引擎与状态类 **6 条**；存储类 **7 条**（`list` / `import` / `remove` / `set_location` / `scan_dir` / `describe` / `open_dir`）的入参、失败分支与前置条件见 [I93d §5](./I93d-local-model-storage-spec.md)。十三条同属插件 `invoke_handler`，装配口径不变（§9.1）。

| 命令 | 入参 | 出参 | 前置 / 失败 |
|---|---|---|---|
| `local_model_get_conf` | — | `LocalModelConfDto` | 无前置；**未选择位置**时返回内存默认值（不报错）；读文件失败 → `ioError` |
| `local_model_status` | — | `LocalModelStatusDto` | 无前置；恒成功；`backend` / `gpuLayers` 是**实际**事实（不可观测即 `unknown` / `null`，INV5） |
| `local_model_load` | `LocalModelRefDto` | `LocalModelStatusDto` | 非 `Loading`；`notFound` / `busy` / `loadFailed`；**推理方式取当前 conf**（`accel` / `gpuLayers`），**不新增入参**（D21） |
| `local_model_unload` | — | `LocalModelStatusDto` | 无前置；`busy`（推理中） |
| `local_model_chat` | `LocalModelChatInputDto` | `()` | `state == Ready` 且无在飞 run；`busy` / `contextOverflow` / `notFound` |
| `local_model_cancel` | `runId: String` | `()` | `runId` 不匹配则静默返回（幂等） |

命令约定：

- 全部 `#[tauri::command]`，同步函数里只做状态读写与 `spawn_blocking` 派发；**阻塞工作不在命令体内做**；
- 入参 DTO 加 `#[serde(deny_unknown_fields)]` 且 `Option` 字段用 `#[ts(optional = nullable)]`；出参 DTO 的 `Option` **不加** `skip_serializing_if`（键恒在、值 `null`）；
- 前端调用一律**字面量**命令名（N25）；
- 命令名在 `commands.contract.ts` 的 `local-model` 组下出现，**不出现**在 core 组（N18）。

**聊天接入不新增任何命令与事件**：聊天走既有 `chat_*` 命令与既有流式事件，内置模型只是换了 `TurnInput` 里的适配器（§2.1）。因此 `command_contract` 的命令总数仍是 13 条，事件名仍是 1 个；任何「为聊天新增命令」的改动都属于越界。

### 5.2 事件

| 项 | 值 |
|---|---|
| 事件名 | `local-model:stream` |
| 常量位置 | `src-tauri/src/cmd/local_model/mod.rs` 的 `pub(crate) const STREAM_EVENT: &str`，**不进** core 的 `event_name` 模块 |
| 发送方式 | `crate::protocol::events::emit_broadcast(app, STREAM_EVENT, payload)`（N13） |
| 载荷 | `LocalModelStreamDto`（§5.3） |
| 时机 | 只在 `Delta` / `Done` / `Error` 三处发；**不做**状态变更广播（加载/卸载由命令返回值同步） |

### 5.3 wire DTO（全部落 `assistant-local-model/src/dto/`）

本文只列引擎与状态类 DTO；存储域 DTO（`LocalModelInfoDto` / `LocalModelRefDto` / `LocalModelLocationDto` / `LocalModelLocationStateDto` / `LocalModelCustomRootDto` / `LocalModelStorageDto` / `LocalModelScanDto` / `LocalModelListDto` / `LocalModelLocationInputDto` / `LocalModelOpenDirInputDto` / `LocalModelImportInputDto`）定义在 [I93d §5](./I93d-local-model-storage-spec.md)，本文只引用不复述。`LocalModelRefDto` 虽由 `load` / `remove` 共用，定义仍在 I93d §5（二元身份属于存储域）。

| DTO | 字段（camelCase wire） |
|---|---|
| `LocalModelAccelDto` | `auto` \| `cpu` \| `gpu` \| `hybrid`（意图档位，D21） |
| `LocalModelConfDto` | `threads: u16`、`accel: LocalModelAccelDto`、`gpuLayers: u32 \| null`（仅 `hybrid` 生效；`null` 按 `gpu` 处理）、`contextTokens: u32 \| null`、`maxOutputTokens: u32`、`temperature: f32` |
| `LocalModelStateDto` | `idle` \| `loading` \| `ready` \| `error` |
| `LocalModelBackendDto` | `cpu` \| `gpu` \| `unknown`（**不新增 `mixed`**：混合态由 `gpuLayers` 的数字事实表达，见下） |
| `LocalModelStatusDto` | `state: LocalModelStateDto`、`loaded: LocalModelRefDto \| null`（原 `loadedId` 改为二元引用）、`backend: LocalModelBackendDto`、`gpuLayers: u32 \| null`（**实际**卸载层数；不可观测即 `null`）、`error: LocalModelErrorDto \| null` |
| `LocalModelErrorDto` | `code: LocalModelErrorCodeDto`、`detail: String \| null` |
| `LocalModelErrorCodeDto` | 封闭枚举，取值见 §4.7 的 `code` 列（含 `insufficientSpace` / `locationUnavailable` / `unmanagedRoot` / `invalidRoot`） |
| `LocalModelChatInputDto` | `runId: String`、`system: String \| null`、`prompt: String` |
| `LocalModelStreamDto` | `runId: String`、`kind: delta \| done \| error`、`text: String \| null`、`finishReason: stop \| length \| cancelled \| null`、`error: LocalModelErrorDto \| null` |

`sizeBytes` 是 `u64`：契约渲染必须用 `Config::from_env().with_large_int("number")`（N12），与 protocol 口径一致。

**混合态的表达方式固定**（D21）：`backend` 只有 `cpu` / `gpu` / `unknown` 三值，**不新增 `mixed`**；「GPU 参与多少」由 `LocalModelStatusDto.gpuLayers` 这个**数字事实**承载（实际卸载层数，不可观测即 `null`）。前端派生只有一条：`gpuLayers !== null` 时显示「已卸载 N 层」，`null` 时只显示 `backend` 文案，**不推算、不比较总层数**。**不引入 `layerCount`**：模型总层数不是本特性的展示需求，新增字段会让 `LocalModelInfoDto`（I93d §5 单源）出现第二套层数口径（违反 D8 的「事实单源」）。

### 5.4 位置选择策略（本特性自有）

位置选择（单字段 `ExtStore` 声明 `{"location": ...}` 天然三档互斥、无默认回退、`portable` 档的单一标记、`location_state()` 七值、`available_root()` 的 `OnceLock` 缓存、切换重启生效、不做可写性探针）**全部定义在 [I93d §1 / §4](./I93d-local-model-storage-spec.md) 与 [I93e §1–§2](./I93e-custom-root-spec.md)**，本文不提供第二套判据。

本文只保留一条装配边界：`root_policy.rs` 属 `assistant-local-model`（crate 不依赖 app crate，N20），第三档的 `ExtStore` 点查由该 crate 自建（`get_conf_dir()` + `EXTS_DIR_NAME`），**不新增依赖边、不需要主 app 注入**。

### 5.5 位置事实的装配点（`cmd/local_model/storage.rs`）

位置事实的字段来源（`location` / `state` / `root` / `target` / `portableSelectable` / `custom` / `availableBytes`）与 `set_location` 的写入顺序全部在 [I93d §4](./I93d-local-model-storage-spec.md)（第三档见 [I93e §2.3](./I93e-custom-root-spec.md)）。本文只保留边界：crate 不依赖 app crate（N20），位置与余量在命令层组装，不另算第二套。

---

## 6. 配置组

`LocalModelConf`（`assistant-local-model/src/conf.rs`）实现 `ConfGroup`：

| 常量 | 值 |
|---|---|
| `GROUP` | `local_model` |
| `LOG_TAG` | `LocalModelConf` |
| `FILE_NAME` | `local-model-config.json` |
| `LOAD_POLICY` | `LenientWithMigrate`（新增字段靠 `#[serde(default)]` 兜底，不让旧文件读失败） |
| `get_conf_dir()` | 覆盖为 `<root>/local-models/`（与分区同目录，N22 的 vault 同款），`<root>` 取 `root_policy::available_root()` 的**同一结论**；未选择位置时返回 `Err`。落点规则、未选择位置时的读 / 写语义、外部目录为何不持久化，全部见 [I93d §6](./I93d-local-model-storage-spec.md) |

字段（Rust 侧全部 `#[serde(default)]`）：

| 字段 | 类型 | 默认 | 含义 |
|---|---|---|---|
| `local_model_threads` | `u16` | `0` | `0` = 自动（物理核数，上限 8）；其余按值传入引擎 |
| `local_model_accel` | `LocalModelAccel` | `Auto` | 四档（D21）：`Auto` = 用编译期内置后端（初始化失败自动回退 CPU）；`Cpu` = 强制不启用加速后端（`n_gpu_layers = 0`）；`Gpu` = 全部层卸载；`Hybrid` = 按 `local_model_gpu_layers` 卸载前 N 层 |
| `local_model_gpu_layers` | `Option<u32>` | `null` | **仅 `Hybrid` 读取**：卸载层数（正数）；`null` 按 `Gpu` 处理（全部层）。其余档位忽略此值；只在 `load` 时生效 |
| `local_model_context_tokens` | `Option<u32>` | `null` | `null` = 用 GGUF 训练上下文 |
| `local_model_max_output_tokens` | `u32` | `512` | 单次生成上限；引擎侧再按剩余上下文收紧 |
| `local_model_temperature` | `f32` | `0.3` | 采样温度 |

设置页字段声明（`settings.fields`，N23）：

| key | type | section | 备注 |
|---|---|---|---|
| `localModelThreads` | `number` | `local-model-engine` | `min: 0`、`max: 64` |
| `localModelAccel` | `select` | `local-model-engine` | 选项 `auto` / `cpu` / `gpu` / `hybrid`；改动**下次加载生效**（D21） |
| `localModelGpuLayers` | `number` | `local-model-engine` | `min: 0`、`max: 512`；`0` 视为 `null`（前端在 service 层归一）；仅 `accel === "hybrid"` 时读取 |
| `localModelContextTokens` | `number` | `local-model-engine` | `min: 0`、`max: 131072`；`0` 视为 `null`（前端在 service 层归一） |
| `localModelMaxOutputTokens` | `number` | `local-model-engine` | `min: 16`、`max: 8192` |
| `localModelTemperature` | `number` | `local-model-engine` | `min: 0`、`max: 2`、`step` 由控件默认 |

写入链与 vault 一致：前端只声明字段，保存走 core 的 settings 保存链 → `register_conf_applier::<LocalModelConf>(apply_conf)` → `LocalModelConf::save()`。插件里**只注册 applier**，不新增 `local_model_set_conf` 命令（N19）。

**未选择位置时的配置语义与外部目录引用的落点**见 [I93d §6](./I93d-local-model-storage-spec.md)，本文不复述（存储模型只有一个设计来源）。

---

## 7. 存储分区

分区（`local-models` 首段、`LM1` / `LM2` 条目与 `decl`、三套静态 `scope` 集、未选择位置时不注册）的完整定义在 [I93d §7](./I93d-local-model-storage-spec.md)，本文不提供第二套。

本文只保留 core 足迹边界：`OPTIONAL_SEGMENTS` 从 `["security"]` 变为 `["security", "local-models"]`（N10，core 只加这一处），条目细节全部在 `assistant-local-model/src/storage_section.rs` 自述（N20）；**外部根不产生条目**（I93c J4 / J5）。

---

## 8. 前端

### 8.1 文件布局

```
src/features/local_model/
├── module.ts                        // FeatureModule 装配
├── ipc.ts                           // { namespace: "local-model" }
├── conf.ts                          // localModelConfSlot + confRegistry 声明
├── contract/local_model.contract.ts  // 生成物（D11）
├── chatProvider.ts                  // 把可用模型合成 Provider，注册进 core 的 provider 目录（§8.8）
├── settings/
│   ├── LocalModelPage.tsx           // 状态卡 + 存储位置 + 模型列表 + 外部模型目录 + 导入
│   ├── ExternalRootsSection.tsx     // 本次已打开的外部目录（打开 / 刷新 / 关闭）
│   └── localModelSettings.ts        // SECTIONS + FIELDS 声明
├── tool/
│   ├── meta.ts                      // defineTool({ id: "local-model", ... })
│   ├── index.tsx                    // 工具页
│   ├── localModelService.ts         // 命令调用 + 事件订阅（唯一 IPC 出口）
│   ├── localModelStore.ts           // 模块级 store（不进 React 生命周期）
│   └── localModel.module.css
└── __tests__/
    ├── localModelService.test.ts
    └── localModelStore.test.ts
```

### 8.2 `module.ts`

```ts
{
  id: "local_model",
  categories: [{ id: "local_model", label: "common.navigation.category.local_model", order: 25 }],
  settings: {
    pages: [{ id: "local_model", categoryId: "local_model", label: "common.navigation.local_model_settings.title", icon: ..., order: 70, load: () => import("./settings/LocalModelPage") }],
    sections: LOCAL_MODEL_SECTIONS,
    fields: LOCAL_MODEL_FIELDS,
  },
  tools: [localModelTool],
  confs: [localModelConfSlot],
  ipc: { namespace: "local-model" },
}
```

约束：

- `categories` 必须**本模块自声明**（`collectRefProblems` 只认模块内的 `categoryId`，N23）；
- `pages[].id` 与 conf 槽 `pageId` 相同；
- 工具 id 是 `local-model`（连字符），文案键是 `tools.local_model.`（N21）；
- 模块装配时调一次 `registerLocalModelProvider()`（来自 `chatProvider.ts`），把当前模型列表注册进 core 的 provider 目录（§8.8）；模型列表变化时由 `chatProvider.ts` 内部订阅 `localModelStore` 重新注册，**不**在 `module.ts` 挂 effect。特性关闭时模块不加载，注册不发生。

### 8.3 service 层（唯一 IPC 出口）

`localModelService.ts` 暴露十三个函数与一条订阅：

| 函数 | 对应命令 |
|---|---|
| `getConf()` | `local_model_get_conf` |
| `getStatus()` | `local_model_status` |
| `listModels()` → `LocalModelListDto` | `local_model_list` |
| `importModel(sourcePath)` | `local_model_import` |
| `removeModel(ref: LocalModelRefDto)` | `local_model_remove` |
| `loadModel(ref: LocalModelRefDto)` / `unloadModel()` | `local_model_load` / `local_model_unload` |
| `setLocation(input: LocalModelLocationInputDto)` → `LocalModelStorageDto` | `local_model_set_location` |
| `scanDir(path)` → `LocalModelScanDto` / `describeModel(ref: LocalModelRefDto)` → `LocalModelInfoDto` | `local_model_scan_dir` / `local_model_describe` |
| `openDir(rootPath: string \| null)` | `local_model_open_dir` |
| `runChat({ ref, system, prompt })` | `local_model_chat` + `listen("local-model:stream")` |
| `cancelRun(runId)` | `local_model_cancel` |

规则：

- 前端所有针对单个模型的调用都传 `LocalModelRefDto`（`{ id, rootPath }`），**不再只传 `id`**——`id` 在跨来源时可能重名（I93c J11），只传 `id` 会让「删除外部模型」误命中同名的受管模型；
- `scanDir` 的 `path` 由 `plugin-dialog` 的 `open({ directory: true })` 给出；成功把返回的 `rootPath` 加入 store 的 `openedRoots` 并合并其条目（外部根不改变 `storage`）；
- `describeModel` 只在会话行模型不在 `models` 时调用，用于重建一条旧会话引用的外部模型（I93c J8）；命中失败必须报错，**不静默回退**到默认模型；
- 关闭外部目录（从 `openedRoots` 移除并剔除其条目）后的界面文案必须写明「只从列表移除，不删除文件」（I93c J9）；
- `runId` 由前端 `crypto.randomUUID()` 生成（N25），service 只在 `runId` 匹配时消费事件，其它 `runId` 的载荷直接丢弃（防多窗口/多次订阅串台）；
- 订阅句柄在 `runChat` 的 `done` / `error` 后立即 `unlisten`；组件卸载时兜底 `unlisten`；
- 导入的源路径来自 `@tauri-apps/plugin-dialog` 的 `open()`（dialog 插件已在 `plugins.rs` 注册）；
- service 内**不**做重试；错误统一抛 `LocalModelError` 结构（`code` + `detail`），由页面映射文案；
- `setLocation` 成功后 store 只替换 `storage`（`models` 不动），因为切换不改列表内容（D16 不迁移）；
- 聊天链路**不经过**本 service：聊天走 core 的 `chat_*` 命令与既有事件；本 service 只负责工具页与设置页。两者共用的是后端引擎实例，不是前端 service（§2.1 / §8.8）。

### 8.4 store 层

`localModelStore.ts` 是**模块级**单例（不进 React 生命周期），持有：

| 字段 | 说明 |
|---|---|
| `status` | `LocalModelStatusDto` |
| `storage` | `LocalModelStorageDto`（位置声明 + 状态 + 生效根 / 意图根 + 便携可选性 + 自选根 + 可用字节，D16 / D18） |
| `models` | `LocalModelInfoDto[]`（受管 + 外部，同一数组，按 `rootPath` 区分，D19） |
| `openedRoots` | `string[]`（**本次已打开**的外部目录原文；会话内，进程退出即清空，不持久化，I93c J7） |
| `conf` | `LocalModelConfDto` |
| `run` | `{ runId, output, running, finishReason, error }` |

规则：

- 组件重建（切页、进 mini、离开再回来）不丢运行中的输出——与 I88 的 store 外置理由同源；
- `run` 只保留**最近一次**输出，不做历史；工具页不持久化（`X9`）；
- store 变更通过 `useSyncExternalStore` 之外的项目既有订阅方式（与 `src/features/orchestration` 同款）广播；**不引入**新的状态库；
- `chatProvider.ts` 订阅本 store 的 `models`，变化即重新注册 provider 目录（§8.8）；这是**单向**依赖（特性 → core 的通用注册表），core 不反向认识本 store。

### 8.5 设置页 `LocalModelPage`

页面按「先看位置、再看模型、最后调参」的顺序排区块（D16 / D17）：

| 区块 | 内容 |
|---|---|
| 状态卡 | `state` 徽标、`loaded` 的 `displayName`（受管 / 外部用来源徽标区分）、`backend`（`unknown` 显示「未知」）、`gpuLayers`（非 `null` 时显示「已卸载 N 层」，`null` 不显示）、卸载按钮。这里的 `backend` / `gpuLayers` 是**实际**事实，与参数区的**意图**（`accel` / `gpuLayers`）分开显示（D21 / INV26） |
| 存储位置 | 三档单选 `local` / `portable` / `custom`；当前生效根 + 意图根；`state` 原因文案；`custom.path` 与 `custom.state` 提示；「打开目录」按钮；占用与余量 |
| 模型列表 | 每行 `displayName` / `id` / 大小 / 量化 / 上下文（`null` 显示「未知」）/ 来源徽标（受管 / 外部根名）/ 加载或删除（外部行**无删除**，只有「关闭目录」在外部根块） |
| 外部模型目录 | 本次已打开根列表（路径 / 条目数 / 只读徽标 / 「打开目录」/「刷新」/「关闭」）+「打开目录…」按钮（目录选择器） |
| 导入 | 「导入 GGUF」按钮 → 文件选择器（过滤 `gguf`）→ `importModel` |
| 参数 | 由 `settings.fields` 渲染（不在页面里手写输入框）；推理方式（`localModelAccel` / `localModelGpuLayers`）旁**固定一行提示**「修改后下次加载模型时生效」，不随 `state` 变化（D21） |

**存储位置块**的字段映射（数据全部来自 `LocalModelStorageDto`，I93d §5）：

| 显示项 | 取值 | 交互 |
|---|---|---|
| 单选组 | 选中项 = `target`（**意图**，不是 `root`）；`target` 为 `null` 时**无选中项**，显示「未选择存储位置」 | 点选 `local` 即 `setLocation({ location: "local" })`、点选 `portable` 即 `setLocation({ location: "portable" })`；点选 `custom` 时先弹目录选择器 → 调 core 的 `set_storage_custom_root(path)` → 再 `setLocation({ location: "custom" })`（取消即不提交）；成功后重新 `listModels()` 刷新 |
| 自选路径行 | `custom !== null` 时显示：`custom.state === "ok"` / `"missing"` 显示 `custom.path`；`custom.state === "notDeclared"` 显示「未声明自选目录」；`custom.state === "missing"` 追加「目录不可访问」提示与「重新选择」按钮（`custom === null` 仅在 `app-root` 条目不可读时出现） | 纯展示 + 目录选择器（与「添加目录」共用同一个选择器组件） |
| 生效标记 | `root !== target`（含 `root` 为 `null`、`target` 非 `null`）时显示「重启后生效」徽标；两者相等（含都 `null`）时不显示 | 纯派生，**不**额外请求后端（INV13） |
| 原因行 | `state === "notSelected"` 显示「未选择存储位置，请先选择」；`state === "customRootMissing"` 显示「自选目录不可访问，请重新选择或插回所在盘」；`state` 为 `platformUnsupported` / `exeDirUnresolved` / `markerMissing` / `customRootNotDeclared` 时显示各自文案（I93d §1.2 七值封闭，`ok` 不显示） | 可写性不进状态，写失败由 `setLocation` 的 `locationUnavailable` 就地提示 |
| 占用 | `Σ models[].sizeBytes`（前端求和，D18） | 只读 |
| 余量 | `storage.availableBytes`（`null` 显示「未知」） | 只读；进入页面时随 `listModels()` 取一次，点「刷新」再取 |
| 打开目录 | 按钮 → `openDir(null)`；`Ok(false)` 时按钮置灰并提示「目录尚未创建」 | 首次导入前目录不存在，这是正常态，不是错误 |

**外部模型目录块**的字段映射（数据来自 store 的 `openedRoots` + `models`，不来自后端列表）：

| 显示项 | 取值 | 交互 |
|---|---|---|
| 根行 | `openedRoots[]` 的路径（显示形态）+ 该根在 `models` 里的条目数 | 只读 |
| 只读徽标 | 固定「只读」，提示该目录不由本应用修改 | 只读 |
| 打开目录 | `openDir(rootPath)` | `Ok(false)` → 置灰 |
| 刷新 | 重新 `scanDir(rootPath)`，用返回值替换该根条目（目录可能被外部改动） | 失败（`invalidRoot`）时就地提示并从 `openedRoots` 移除 |
| 关闭 | 从 `openedRoots` 移除并剔除其条目 + 二次确认，弹窗正文写明「只从列表移除，不删除文件」 | 纯前端动作，**不调用后端命令**（I93c J7） |
| 打开目录… | 目录选择器 → `scanDir(path)` | `invalidRoot` 就地报错，不弹全局错误 |
| 导入到受管根 | 模型行（外部）提供「导入到受管根」→ 文件选择器（`defaultPath` 指向该根）→ `importModel(sourcePath)` | **复用既有 `local_model_import`**，不新增命令（I93c OQ3）；成功后列表多一条受管模型，外部那条仍在（二元身份，INV17） |

交互规则：

- 删除必须二次确认（不可撤销，I93d §3）；**外部模型不提供删除**，只提供「关闭目录」；
- 外部模型被加载中时，其所在根的「关闭」禁用（避免「引用丢了、模型还在被读」）；
- 加载中禁用列表操作、导入、位置切换，显示进度态（`state === "loading"`）；
- 推理中（`run.running`）禁用位置切换与删除，避免「切根时模型还在被读」；
- `state === "error"` 时状态卡展示 `code` 文案 + `detail` 折叠区；
- 位置切换**不做**「自动搬迁」提示，只说明「已导入的模型留在原位置，不会自动搬」（D16 / I93a J10）；
- `portableSelectable === false` 时 `portable` 选项置灰并显示原因（I93d §1：macOS 签名包内写 exe 目录会破坏签名完整性，故不写也不探）；
- 改推理方式（`accel` / `gpuLayers`）**不自动卸载、不自动重载**：只落盘 conf，状态卡继续显示旧的实际后端；下次 `load` 才生效（D21 / INV26）。不做「重启应用」提示——推理方式与存储位置的生效时机不同（后者是 `OnceLock` 重启生效）。

### 8.6 工具页

| 区 | 内容 |
|---|---|
| 顶栏 | 模型选择（来自 `models`，含受管与外部；选中即触发 `loadModel({ id, rootPath })`）、状态徽标 |
| 主体 | 输入 `textarea` + 输出区（只读，流式追加） |
| 底部 | 发送 / 停止 / 清空 / 复制输出 |

规则：

- 未加载模型时发送按钮禁用并提示「先加载模型」；
- 运行中「发送」变「停止」；停止后输出保留；
- 输入与输出都**不持久化**；
- 工具页不提供导入/删除（那些在设置页），避免两处同源 UI；
- 与聊天共用单实例引擎：聊天侧正在推理时发送会被 `Busy` 拒绝，文案说明「同一时刻只能有一个推理任务」（K12）；本页**不**排队、不抢占。

### 8.7 文案与 DOM 标识

文案键（双语对齐门禁要求 zh-CN 与 en-US 同键，N16/`check.mjs`）：

| 键族 | 内容 |
|---|---|
| `common.navigation.category.local_model` | 设置分类名 |
| `common.navigation.local_model_settings.title` | 设置页标题 |
| `settings.local_model.section.models` / `.engine` / `.storage` | 分区标题 |
| `settings.local_model.threads.*` / `.accel.*` / `.gpu_layers.*` / `.context_tokens.*` / `.max_output_tokens.*` / `.temperature.*` | 字段 label / description / 选项；`accel` 四选项 `auto` / `cpu` / `gpu` / `hybrid`；`gpu_layers` 含 `.unset`（「未指定，按全部层」）与 `.hint`（「仅 hybrid 档生效」） |
| `settings.local_model.accel_apply_hint` | 「修改后下次加载模型时生效」（D21） |
| `settings.local_model.status.idle` / `.loading` / `.ready` / `.error` / `.gpu_layers` | 状态文案；`.gpu_layers` 为「已卸载 {n} 层」（`gpuLayers` 为 `null` 时不渲染） |
| `settings.local_model.models.empty` / `.import` / `.remove` / `.remove_confirm` / `.load` / `.unload` / `.size` / `.context_unknown` / `.quant_unknown` | 列表与动作 |
| `settings.local_model.storage.root.local` / `.root.portable` / `.root.custom` | 三档选项名（`custom` 见 I93e §7） |
| `settings.local_model.storage.custom_path` / `.custom_choose` / `.custom_missing` / `.custom_choose_again` | 自选路径显示、选择按钮、不可访问提示、重新选择（I93e §7） |
| `settings.local_model.storage.current` / `.pending_restart` / `.no_migrate` / `.open_dir` / `.open_dir_absent` | 生效根、重启生效徽标、不迁移说明、打开目录 |
| `settings.local_model.storage.used` / `.free` / `.free_unknown` | 占用与余量 |
| `settings.local_model.storage.state.not_selected` / `.platform_unsupported` / `.exe_dir_unresolved` / `.marker_missing` / `.custom_root_not_declared` / `.custom_root_missing` | 位置状态文案：对应 `storage.state` 的非 `ok` 值（`state` 七值封闭，含 `ok`；`ok` 不出文案） |
| `settings.local_model.external.title` / `.empty` / `.add` / `.open` / `.forget` / `.forget_confirm` / `.missing` / `.count` / `.import_to_managed` | 外部模型目录块 |
| `settings.local_model.models.source.managed` / `.source.external` | 来源徽标 |
| `settings.local_model.error.<code>` | 十四个错误码各一条 |
| `tools.local_model.name` / `.description` | 工具元数据 |
| `tools.local_model.input_placeholder` / `.output_placeholder` / `.send` / `.stop` / `.clear` / `.copy` / `.no_model` | 工具页 |

DOM 标识（`dom-identifier-spec`）：

| 属性 | 值 | 用途 |
|---|---|---|
| `data-local-model-page` | 设置页根标记（裸属性） | 标记 |
| `data-local-model-status` | 状态值 `idle` / `loading` / `ready` / `error` | 状态 |
| `data-local-model-storage` | 存储位置块容器（裸属性） | 标记 |
| `data-local-model-root` | 当前生效根 `local` / `portable` / `none`（`null` 投影为 `none`） | 状态 |
| `data-local-model-target` | 意图根 `local` / `portable` / `none`（`null` 投影为 `none`） | 状态 |
| `data-local-model-portable-state` | `available` / `platformUnsupported` / `exeDirUnresolved` | 状态 |
| `data-local-model-restart-pending` | `true` / `false`（`root !== target` 的投影） | 状态 |
| `data-local-model-list` | 模型列表容器 | 标记 |
| `data-local-model-id` | 行身份（模型 `id`；跨根同名时与 `-source` 合看） | 身份 |
| `data-local-model-source` | 行来源 `managed` / `external`（**不**放路径） | 状态 |
| `data-local-model-external-roots` | 外部根块容器 | 标记 |
| `data-local-model-selected` | 工具页选中的模型 `id` | 身份 |
| `data-local-model-input` / `data-local-model-output` | 工具页输入/输出 | 标记 |
| `data-local-model-running` | 工具页运行态 `true` / `false` | 状态 |

`data-local-model-root` / `-target` / `-portable-state` / `-restart-pending` / `-source` 都是**封闭枚举或布尔**，不承载路径、不承载任意字符串（`dom-identifier-spec` C13：`data-*` 不放业务数据与敏感信息）。

**外部根行不设 DOM 身份**：唯一稳定键是本地绝对路径，而 C13 禁止路径进 `data-*`；渲染序号被 C19 禁止、时间戳被 C8 禁止；该块也没有程序化查找的消费者（G7 / X7 要求标识必须有消费者）。因此外部根块只保留容器标记 `data-local-model-external-roots`，逐根状态（条目数、只读）由界面文案承载，定位走 store（C3：DOM 是投影，真相在 store）。**跨根同名模型**时 `data-local-model-id` 会重复，需与 `-source` 合看；程序化定位一律取 store 的 `{ id, rootPath }` 引用，不靠 DOM 反查。

### 8.8 聊天接入（provider 目录合并）

聊天侧**不改选择器**，只在「provider 数组」这一层加一次**目录合并**（§2.2 最后一行）：

| 项 | 内容 |
|---|---|
| 新增 core 文件 | `src/chat/core/providerCatalog.ts`：`registerExternalProviderSource(source)` / `getProviderCatalog()` / `useProviderCatalog()`（`useSyncExternalStore` 订阅「`useProviderStore.providers` 变化 + 来源变化」） |
| 特性侧文件 | `src/features/local_model/chatProvider.ts`：把 `localModelStore.models` 合成一个 `Provider` 交给 `registerExternalProviderSource`；`module.ts` 装配时调用一次 |
| 消费点 | `ConversationView.tsx` 的 provider 列表改读 `useProviderCatalog()`；`chatStore.syncSelectionFromConversation` 改读 `getProviderCatalog()` |
| 选中项校正 | `providerCatalog` 变化即触发 `syncSelectionFromConversation`，避免「模型卸载/删除后选中项悬空」 |

合成 `Provider` 字段（`ProviderListDto` 形状，**只在内存**、不落库、不参与设置页）：

| 字段 | 值 | 说明 |
|---|---|---|
| `id` | `"local-model"` | 与后端 `provider_id` 同源，字面量由特性定义，core 只做通用合并 |
| `name` | `t("tools.local_model.name")` | 复用工具显示名，**不新增键族**：探针按 `settings.local_model.` / `tools.local_model.` 两类前缀扫描（`assert-feature-absent.mjs`），新增 `chat.local_model.*` 会落在探针之外 |
| `type` | `"local_model"` | 仅来源标识；聊天 UI 不消费 `type`（`src/chat` 内无 `getApiFormatByType` 调用），设置页 `ProviderManager` 只读 `providerStore`、看不到该条目 |
| `baseUrl` / `apiKeyMasked` | `""` | 无端点、无凭据 |
| `models` | 逐条合成：`id` = 复合身份（D3a）、`name` = `displayName`、`ownedBy` = `"local"`、`contextWindow` = `contextTrain`、`inputModalities` = `["text"]`、`reasoningLevels` = `null`、`vision` / `pdf` / `attachment` = `{ support: "unsupported", source: "catalog" }` | 与合成 `models_json` **同一口径**（§2.1），避免前后端对同一模型给出不同事实 |
| `defaultModel` | 首条模型 `id` 或 `""` | 与 `resolveDefaultModel` 的既有语义一致 |
| `updatedAt` | `0` | 合成值，不承载时间语义 |
| `effortSupport` | `[]` | 无推理档位，选择器不显示档位控件 |
| `externalSource` | 来源名（`"local-model"`） | **本地扩展字段**（交叉类型，不进 wire、不落库）；`providerCatalog` 用它标记「非 DB 来源」，聊天侧据此隐藏压缩入口（§2.2 第 9 行）。字段名由 core 定义、值由特性给，core 不比较具体值 |

规则：

- 合并层**只加不减**：DB provider 顺序不变，内置来源排在末尾；
- 特性关闭 → 模块不加载 → 不注册来源 → `dist` 不含该条目相关字面量（§9.3 探针）；
- 聊天侧**按需加载**：选中内置模型发消息时，shim 若发现目标模型未加载则先加载（单实例语义下会替换既有已加载模型，D7），加载失败按 `ProviderError` 回传，由既有错误展示承接；
- 内置模型与工具页共用同一引擎实例：聊天与工具页**不能同时推理**，后发起方得到 `Busy`（K12）；
- 压缩入口隐藏的判据是**条目是否带 `externalSource`**（通用），不是 `provider.id === "local-model"`（core 不得出现特性字面量，§9.3 `embedded_provider` 断言）。

---

## 9. 装配与登记

### 9.1 十一项装配（逐项对齐 feature-gating-spec §7.1）

| # | 落点 | 内容 |
|---|---|---|
| 1 | `config/features.json` | 新增 `"local_model": { "default": false }` |
| 2 | `config/presets.json` | 新增 `"local-model-only": { "features": ["local_model"] }`；`full` 追加 `"local_model"` |
| 3 | `src-tauri/Cargo.toml` | `[workspace] members` 加 crate；`[dependencies]` 加 `assistant-local-model = { path = "crates/assistant-local-model", optional = true }`；`[features]` 加 `local_model = ["dep:assistant-local-model"]`，**不进 `default`** |
| 4 | `src-tauri/src/feature_plugins/local_model_plugin.rs` | 一对互斥 `#[cfg]` 块 + 块外 `pub(crate) use mounted::{init, on_exit, on_setup};`；真实现块 `Builder::new("local-model")` + 十三条命令 `generate_handler!` + `register_conf_applier` + `on_setup` 注册分区 **+ `on_setup` 注册嵌入式来源（`register_embedded_provider`，§2.1）**；空实现块返回不带 `invoke_handler` 的 `Builder::new("local-model").build()`（**不注册来源**） |
| 5 | `src-tauri/src/cmd/mod.rs` | 一行 `#[cfg(feature = "local_model")] pub(crate) mod local_model;` |
| 6 | `src-tauri/src/cmd/local_model/` | `mod.rs`（`STREAM_EVENT` 常量 + `apply_conf`）、`conf.rs`（getter）、`models.rs`（列表/导入/删除）、`engine.rs`（状态/加载/卸载/推理/取消）、`storage.rs`（位置事实装配 + `set_location` / `open_dir`，I93d §4）、`roots.rs`（外部目录扫描 / `describe` / 开目录装配，I93d §4 / §5）、**`adapter.rs`（`BaseProviderAdapter` shim，§2.1）** |
| 7 | `src-tauri/src/feature_mounts.rs` | **生成物**，跑 `npm run contract:gen:features` 后自动出现 `local_model` 挂载项，不手改 |
| 8 | `src-tauri/capabilities/local_model.json` | **生成物**（N9），内容为 `{"local-model": "default"}` 最小面，不手改 |
| 9 | ACL / 命令契约 | 跑一次 `tauri dev`（或 `tauri build`）重新生成 `gen/schemas/acl-manifests.json`，再跑 `npm run contract:gen`，`src/types/commands.contract.ts` 出现 `local-model` 组（N18） |
| 10 | `src/features/local_model/` | 按 §8 落文件（含 `chatProvider.ts`）；`registry.ts` 只允许 `await import("./local_model/module")` 的动态导入形态 |
| 11 | `src/vite-env.d.ts` + `.github/workflows/ci.yml` | `__LOCAL_MODEL_ENABLED__` 声明；CI 补三条 lane + 关闭态探针 + slim `LOCAL_MODEL_ENABLED=0` + full `LOCAL_MODEL_ENABLED=1`（`default: false` 的强制项，N16） |

**没有**第 12 项：`permissions/<id>/default.toml` 在仓库内不存在，插件 ACL 由 `build.rs` 的 `all_commands` 规则派生（N8）。I88 的十一项清单里那一条按当前基线作废。

### 9.2 core 足迹（必须为最小集）

| 文件 | 改动 | 性质 |
|---|---|---|
| `config/features.json` | 加一条 | 清单 |
| `config/presets.json` | 加一条 + 改 `full` | 清单 |
| `src-tauri/Cargo.toml` | `[features]` 一条 + 可选依赖一条 + workspace 成员一条 | 装配 |
| `src-tauri/src/cmd/mod.rs` | 一行 `#[cfg]` 声明 | 装配（唯一允许的 core cfg） |
| `src-tauri/src/app_dirs/registry.rs` | `OPTIONAL_SEGMENTS` 加 `"local-models"`（`CoreEntry` **不加条目**） |
| `src-tauri/src/external_dir/mod.rs` + `src-tauri/src/lib.rs` | 外部根与工作区共用的**共享层**（校验 / 开目录前复检，**无探测循环、无登记表**）+ 一行 `pub mod`；定义、理由与单测见 [I93c §3.6 / §4](./I93c-unmanaged-root-pre-spec.md)，此处只登记足迹 |
| `src-tauri/crates/assistant-local-model/tests/contract_bindings.rs` 的输出路径 | 不涉及 core | — |
| `package.json` | `contract:gen:rust` 链追加 `-p assistant-local-model --test contract_bindings` | 契约链 |
| `src-tauri/src/adapters/embedded_provider.rs` | **新文件**：通用嵌入式来源注册表（`EmbeddedProvider { id, adapter_factory, row_factory }` + `register` + `resolve`），关闭态为空表、**无任何特性名** | 聊天接入（§2.1） |
| `src-tauri/src/adapters/mod.rs` | 一行 `pub(crate) mod embedded_provider;` | 聊天接入 |
| `src-tauri/src/adapters/input_source.rs` | 两处解析前插一次 `resolve`（`turn_input` 与端口 `provider`），未命中走原逻辑 | 聊天接入 |
| `src-tauri/src/cmd/chat/insert.rs` | 写行前的 provider 存在性校验前查一次注册表 | 聊天接入 |
| `src-tauri/src/cmd/conversation/list.rs` | 创建会话校验前查一次注册表 | 聊天接入 |
| `src-tauri/src/cmd/conversation/to_dto.rs` | 上下文窗口解析补注册表分支（读合成行 `models_json`） | 聊天接入 |
| `src-tauri/src/cmd/conversation/detail.rs` | 占用估算的 provider 行解析前查一次注册表 | 聊天接入 |
| `src-tauri/crates/assistant-providers/src/base.rs` | `BaseProviderAdapter` 加**默认方法** `cache_capability()`（默认委托 `kind().cache_capability()`） | 聊天接入（D3b） |
| `src-tauri/crates/assistant-agent/src/kernel/turn/persist.rs` | `cache_capable_of(&ProviderRow)` 删除，`TurnPersister::set_source` 增参 `cache_capable: bool` | 聊天接入（D3b） |
| `src-tauri/crates/assistant-agent/src/kernel/turn/runner.rs` | `set_source` 调用点传 `input.adapter.cache_capability().is_capable()`；usage 记录同源（共 2 处） | 聊天接入（D3b） |
| `src/chat/core/providerCatalog.ts` | **新文件**：通用 provider 目录合并层（`registerExternalProviderSource` / `getProviderCatalog` / `useProviderCatalog`） | 聊天接入（§8.8） |
| `src/chat/ConversationView.tsx` | provider 列表改读 `useProviderCatalog()`；压缩入口按条目 `externalSource` 隐藏 | 聊天接入 |
| `src/stores/chat/chatStore.ts` | `syncSelectionFromConversation` 改读 `getProviderCatalog()` + 订阅目录变化 | 聊天接入 |
| `src/settings/__tests__/snapshotInvariants.test.ts` | conf 槽清单追加 `{ group: "local_model", invoke: "local_model_get_conf" }` | 快照 |
| `.github/workflows/ci.yml` | 三条 lane + 两条探针/构建项 | 门禁 |
| `src/vite-env.d.ts` | 一个全局声明 | 门禁 |

**不得**改动：`src-tauri/src/protocol/events.rs`（事件名不进 core 常量表）、`ProviderKind` 枚举与 `create_provider_adapter` 的分派体（C1/C3）、`src/settings/core/provider/*`、`src/chat/selectors/*`（选择器不感知内置来源）。

**聊天接入的 core 足迹全部是「特性无关的通用装配点」**：注册表文件 `embedded_provider.rs` 里**不出现任何特性名**，关闭态是空表；`input_source.rs` / `chat/insert.rs` / `conversation/list.rs` / `to_dto.rs` / `detail.rs` 只是「先查表、未命中走原逻辑」，关闭态行为逐字不变；`cache_capability()` 的默认实现让既有适配器行为逐字不变；前端 `providerCatalog.ts` 只是「DB provider + 已注册来源」的合并层，未注册时等于原数组。因此这些改动**不构成特性残留**，但必须逐个登记进 `coreBoundary` 白名单（后端 6 个装配点 + 3 个 crate 内改动 + 前端 3 个改动点），否则门禁会判为越界。

**共享层由前置 I93c 的 `C0` 提供，是一个新模块 + 两行接线**：`external_dir/mod.rs` 承载 `validate_root`（终裁仍调 `tool_setup::validate_workspace_root`，`canonicalize` 仍只有一处）与 `probe_openable_dir`（消除 `cmd/storage/open_dir.rs::probe_openable` 与 `cmd/workspace.rs` 内联 `open_path` 的既有重复，副作用仍留命令体），`lib.rs` 加一行 `pub mod`，`cmd/workspace.rs` 的开目录改调 `probe_openable_dir`（`probe_missing` / `PROBE_BUDGET` 原样保留）。**不碰 `assistant-storage`**：没有表、没有迁移、`assistant-storage/src/lib.rs` 与 `db.rs` 零改动，因此特性关闭后数据库文件里没有任何残留（I93c §3.6 / §4 `C0`）。

**前置基线不计入本特性足迹**：`RootScope::Portable`、`AppDirs.portable`、盘点第三棵树、`StorageLayerDto::Portable` 与 `totals.portable` 全部由 [I93a](./I93a-app-dir-managed-base-pre-spec.md) 引入，是**特性无关**的基座扩展，必须先合入并独立验收；`available_space()` 由 [I93b](./I93b-disk-free-space-pre-spec.md) 引入。本特性只**消费**这两份前置，不改动它们的接口，因此 `coreBoundary` 的 core 足迹白名单不因它们而扩。

### 9.3 门禁清单

| 门禁 | 覆盖内容 |
|---|---|
| `assembly_contract` | 插件互斥块成对、`generate_handler!` 非空、`FEATURE_CFG_LIMIT = 3`（本特性恰好 3 行：插件 2 + `cmd/mod.rs` 1，**不得再加第 4 处**） |
| `assert-feature-shed` | 关闭 `local_model` 时 `cargo check` 通过，且 `assistant-local-model` / `llama-cpp-2` 从**依赖图**消失 |
| `assert-feature-absent --prefix settings` | 关闭态 `dist` 不含 `settings.local_model.` 字面量 |
| `assert-feature-absent --prefix tools` | 关闭态 `dist` 不含 `tools.local_model.` 字面量（§8.8 复用了 `tools.local_model.name` 作 provider 显示名，两个前缀都要跑） |
| `coreBoundary` | 清单、presets、`[features]`、插件对、`cmd/mod.rs`、`feature_mounts`、capability、`registry.ts` 动态导入、`vite-env.d.ts`、CI 四件套逐项对齐；core 足迹文件数在白名单内（**含 §9.2 的 5 个后端文件 + 3 个前端改动点 + I93c 的共享层 2 个文件**） |
| `embedded_provider` 通用性断言 | `src-tauri/src/adapters/embedded_provider.rs` 内**不出现** `local-model` / `local_model` / `assistant_local_model` 任何字面量；`input_source.rs` / `list.rs` / `to_dto.rs` 的新增分支在注册表为空时返回 `None` 且走原逻辑（关闭态行为不变） |
| `providerCatalog.test.ts`（新增） | 未注册来源时 `getProviderCatalog()` 与 `useProviderStore.providers` **逐项相等**；注册一个来源后只追加、不改既有顺序；来源移除后回到原数组 |
| `command_contract` | 插件组十三条命令全部出现在 `local-model` 组，且不与 core 组重名 |
| `contract_bindings`（本 crate） | `dto/` 里所有派生 `TS` 的类型都被声明，无漏注册/多注册（N12 双向差集） |
| `privacy`（本 crate） | **依赖图断言**：用 `cargo metadata` 解析本 crate 的 normal-edge 传递可达集，断言不含 `reqwest` / `hyper` / `ureq` / `isahc` / `curl` / `tauri-plugin-http`（INV3）。**不扫 `Cargo.toml` 字面量**——字面量扫描漏 `[dependencies.foo]` 表形式、漏 `package = "..."` 重命名、漏传递依赖；实现直接复用 `scripts/assert-feature-shed.mjs` 的解析逻辑（同源函数，不另写第二套） |
| `commandNames.test.ts` | 前端字面量命令名与契约双向差集 |
| i18n 五道 | `settings.local_model.*` / `tools.local_model.*` / `common.navigation.*` 三族双语对齐、无孤儿键 |
| `contract:check` | 三份生成物（`commands.contract.ts`、`local_model.contract.ts`、`feature_mounts.rs` + capability）与快照一致 |

---

## 10. 不做（`X`）

| 编号 | 不做 | 理由 |
|---|---|---|
| X1 | 模型下载 / 更新 / 版本管理 | 要联网，推翻隐私前提（D5） |
| X2 | embedding / 向量检索 / RAG | 会把「一个引擎」变成「两个引擎」（D13） |
| X3 | 多模型并发、多实例、按需并行加载 | 单实例是 v1 的确定语义（D7） |
| X4 | GPU 枚举、显存探测、**按显存自动降层**（含自动选择卸载层数） | 资源探测没有这类事实（N24 / TBR11）；猜测式降层会变成难复现的抖动。**用户显式指定卸载层数不在本条禁止范围**（D21 / §4.4），但层数超显存的后果由用户承担（K4 / K15） |
| X5 | 接入 **agent 编排 / 伴生通道 / 工具调用** | 编排接入要动内核装配面与预算模型，且与「单轮处理」的 v1 定位冲突；**聊天单轮接入不在本条禁止范围**（§2.1 / §2.2 已定义） |
| X6 | sidecar / 独立进程 / 本地 HTTP 端点 | 与 D1 冲突 |
| X7 | CUDA / HIP / ROCm / SYCL / OpenCL / CANN 后端 | 分发矩阵不可收敛（D2） |
| X8 | `GGML_BACKEND_DL` 动态后端 | 需随包分发动态库、解析路径、签名，且让关闭态真删除失效（D2） |
| X9 | **工具页**的对话历史、会话持久化、多轮上下文复用 | 工具页只做单次处理；聊天侧的会话持久化由既有聊天链路负责（§2.2），本特性不另建会话存储 |
| X10 | 模型格式转换 / 量化 / 合并 | 需额外工具链（D5） |
| X11 | 空闲自动卸载、定时卸载 | 计时器要额外任务与「何时算空闲」的定义；手动卸载已够 |
| X12 | 上下文静默截断 / 自动分段 | 改写用户输入不可接受（INV6） |
| X13 | Windows CI lane | 沿用 N16；Windows 的 Vulkan 证据记为缺口（TBR10） |
| X14 | 改既有 `local` provider 语义、预设；新增 `ProviderKind` 变体；改 `create_provider_adapter` 分派 | D3 / C1 / C3 |
| X15 | 模型文件 sha256 校验、签名验证 | 单文件 8 GiB 的全量哈希让导入耗时不可接受；v1 只校验 GGUF magic 与头结构 |
| X16 | **无声明通道**的模型根「用户自选任意绝对路径」作为**受管基根** | 受管模型要求「固定基根 + 声明式首段」；没有声明位时外部路径既不能声明也不能被盘点扫到（I93a §1.2 / X2）。**有声明通道后本项由 [I93e](./I93e-custom-root-spec.md) 采纳**：`custom` 档的声明落在固定落点的 I27 `ExtStore` 单条目上（不在被选根下，故无循环），根路径由分区自述，`RootScope::Custom` 为第五基根。因此受管位置是**三档**（`portable` / `local` / `custom`，D16 / I93d §1），且**必须显式选择、无默认回退**。任意路径的需求**另有一条**只读通道（D19 的外部根，I93c）——两者的差别是「应用是否拥有它」，不是「用户能否用它」 |
| X17 | 不受管根参与写入、盘点、条目声明、自动复制、自动清理 | 一旦应用在外部目录里写过一次，「我们不清除你的数据」这句承诺就无法成立；盘点与条目声明会让存储页把别人的目录算成自己的账（I93c J2 / J4 / J5 / J12） |
| X18 | 内置模型会话的**上下文压缩**（自动与手动两路） | 压缩走「读表行 + `create_provider_adapter` + 解密凭据」的既有链路（`adapters/compaction_sink.rs`、`cmd/compaction.rs`），接入要再改两处 core 装配面并为内置来源补一套凭据语义；而内置模型上下文窗口小，压缩本身还要再跑一次本地推理，收益不抵改动。v1 跳过：**自动压缩**在宿主侧因查不到表行而静默跳过（`TauriCompactionSink::load` 返回 `None` → warn，无用户可见错误），**手动压缩入口**在内置模型会话隐藏（§2.2 第 9 行）；长会话到上下文上限报 `contextOverflow`（K13）。**标题生成不受影响**：标题本就是前端首条消息截断（`turnOrchestrator` 的 `fallbackTitleFromUserMessage`），无 LLM 参与、不读表行 |
| X19 | 写 `providers` 表；给内置模型配 `api_key` / `base_url` | D3 / D3a：表行是**持久真源**，关闭态会留死条目；进程内模型没有端点与凭据语义 |

---

## 11. 待实测回填（TBR）

| 编号 | 待验证 | 影响 | 回填方式 |
|---|---|---|---|
| TBR1 | `llama-cpp-2` 的版本与加速 feature 名（`metal` / `vulkan`）是否与 §4.1 一致 | 构建链能否按平台只开一个后端 | 落地时以 crate 文档与实际编译结果为准，回填本表 |
| TBR2 | 聊天模板 API 形态（取模板、渲染 `[system, user]`） | §4.5 的两条路径能否都成立 | 用带模板与不带模板的两个 GGUF 各跑一次 |
| TBR3 | 实际后端能否被观测（`backend` 报 `cpu` / `gpu` 还是只能 `unknown`） | `LocalModelBackendDto` 的取值面（D8） | 若不可观测，`backend` 恒 `unknown`，并在设置页文案改为「未知」 |
| TBR4 | 静态链接 CPU + 单加速后端后的二进制体积增量 | 分发体积可接受性 | 记录 release 构建的产物大小差 |
| TBR5 | Vulkan 运行库缺失时的行为（静默回退 CPU 还是初始化失败）；`auto` 档在 Metal / Vulkan 上的**默认卸载层数**（Metal 是否默认全卸载、Vulkan 是否默认 0 层） | `accel: auto` 的语义是否成立；D21 的档位映射是否与实际一致 | 在无 Vulkan 驱动的机器上跑一次并记日志；两平台各记一次实际 `n_gpu_layers` 与 tok/s |
| TBR6 | 首次加载耗时（冷 / 热），以及 8 GiB 上限下内存峰值 | 加载上限与 UI 进度态设计 | 记 1B/7B 两档实测值 |
| TBR7 | CPU 地板下的生成速度（tok/s） | `maxOutputTokens` 默认值与工具页可用性 | 记 1B/7B 两档实测值 |
| TBR8 | GGUF 头解析对 v2/v3 与全部 KV 值类型的兼容性 | 导入拒绝率 | 用至少 5 个不同来源的 GGUF 验一遍 |
| TBR9 | `n_threads = 0` 与显式值的实际线程数 | §6 的「自动」语义 | 记实际线程数与吞吐差 |
| TBR10 | Windows Vulkan 与 macOS Metal 的证据缺口 | 发布前验证清单 | Windows 由开发者本机手工验证并记录；macOS 由 CI lane 覆盖编译，运行证据手工补 |
| TBR11 | **显存 / 整机内存事实缺口**：既有资源探测（N24）不含 VRAM 与可用内存采样 | 「按显存自动降层」永远无法成立（X4 的收窄依据）；`hybrid` 的推荐层数无据可依，只能由用户自填（K15） | v1 只登记缺口、不实现采样；若将来要做自动档，必须先引入显存事实，再复议 X4 |
| TBR12 | `n_gpu_layers` 的取值语义：超量层数（`> 模型层数` 或 `-1`）是否等价「全部层」；`hybrid` 是否真按层分派；`offload_kqv` 是否随层自动启用；实际层数能否被观测 | §4.4 的档位映射、`status.gpuLayers` 的可填充性（INV5） | 同一模型跑 `0` / 中值 `N` / 全部 三档，记日志与观测值；不可观测时 `gpuLayers` 恒 `null`，文案退化为只显示 `backend` |

---

## 12. 实施批次

| 批次 | 范围 | 完成判据 |
|---|---|---|
| `R1` | crate 骨架：`conf.rs` / `error.rs` / `gguf.rs` + `tests/privacy.rs`；`root_policy.rs` 的判据见 I93d §9 / §10 | `cargo test -p assistant-local-model` 通过；GGUF 解析对 5 个样本文件返回预期事实（TBR8）；位置选择判据（`location_state()` 七值、`portable` 单标记、无默认回退）按 I93d §10.1 通过；`LocalModelConf` 的四档 `accel` 与 `gpuLayers` 反序列化正确（旧文件缺字段落 `Auto` / `null`，D21） |
| `R2` | `files.rs`（扫描 / 导入 / 删除 / 校验；`ManagedModelDir` / `ReadOnlyDir` 两类路径）+ `storage_section.rs`（范围与判据见 I93d §9 / §10） | 导入-列表-删除闭环的单测通过；`LM1`/`LM2` 自述与适配器映射一致；外部只读目录全流程无写调用（I93c INV1） |
| `R3` | `engine.rs` + `dto/` + `tests/contract_bindings.rs` | 加载/生成/取消/卸载闭环在真机上跑通（受管与外部各一个文件）；`local_model.contract.ts` 由测试产出且 `contract:check` 通过；四档 `accel` → `n_gpu_layers` 映射单测通过（`hybrid` 的 `null` 按 `gpu` 处理）；改 conf 不改变已加载实例（D21 / INV26） |
| `R4` | 命令层 `cmd/local_model/`（含 `roots.rs` / `storage.rs`，存储类七条命令的判据见 I93d §5）+ 插件 `local_model_plugin.rs` + §9.1 的 1–9 项 | `assembly_contract` / `command_contract` / `assert-feature-shed` 全绿；关闭态 `cargo check` 无 `llama-cpp-2` |
| `R5` | 前端 `module.ts` / `ipc.ts` / `conf.ts` / 设置页（含「外部模型目录」块）+ `module.ts` 字段声明 | 设置页可列模型、导入、加载、改参数并落盘；外部根可打开/关闭并即时反映；推理方式四档可选、`gpuLayers` 可填（`0` 归一为 `null`）、「下次加载生效」提示固定显示；状态卡展示实际 `gpuLayers`（D21）；`snapshotInvariants` / `coreBoundary` 通过 |
| `R6` | 工具页 + store + service + `__tests__` | 选模型 → 输入 → 流式输出 → 停止 → 复制闭环可用；组件重建不丢输出 |
| `R7` | 聊天接入：`src/adapters/embedded_provider.rs`（core 注册表）+ `cmd/local_model/adapter.rs`（shim）+ `input_source.rs` / `list.rs` / `to_dto.rs` 三处接线 + `cache_capability()`（适配器声明 + 内核两处改读）+ 前端 `providerCatalog.ts` 与两个消费点 | 选择器能选内置模型并发消息，走既有内核流式输出；会话行 `provider_id = local-model` + 复合 `model_id` 可往返；usage 落 `cache_capable = false`；注册表为空时关闭态行为与改动前**逐字一致**（§9.3 通用性断言 + `providerCatalog.test.ts`）；聊天与工具页并发时后发起方得 `Busy`（K12） |
| `R8` | CI 四件套 + 文案双语 + 文档索引 | `npm run check` 全绿；`npm run docs:index -- --summary` 更新；关闭态探针通过（`--prefix settings` 与 `--prefix tools` 各一次） |

批次间依赖：`R1 → R2 → R3 → R4 → R5 → R6 → R7`，`R8` 依赖 `R4`（CI lane 需要插件与特性已装配）、`R5`/`R6`/`R7`（文案与接入点齐全）。**外部目录能力由前置 [I93c](./I93c-unmanaged-root-pre-spec.md) 的 `R0`/`R1` 提供**（共享层 `external_dir` + 无状态 `local_model_scan_dir` / `local_model_describe`），本特性 `R4` 只装配命令，不重复实现。

---

## 13. 验收

### 13.1 静态

- `npm run check`（registry / i18n 五道 / contract / lint / typecheck）全绿；
- `cargo test -p assistant-app --test assembly_contract` 全绿，`local_model` cfg 行数 = 3；
- `npm run contract:gen` 后 `git diff` 只含预期生成物（`commands.contract.ts` 多 `local-model` 组、`local_model.contract.ts` 新增、`feature_mounts.rs` 多一项、`capabilities/local_model.json` 新增）；
- 聊天接入相关门禁：`embedded_provider` 通用性断言、`providerCatalog.test.ts`、`privacy.rs` 依赖图断言、INV22 的 `providers` 表无写入断言，全部通过。

### 13.2 单元

| 对象 | 断言 |
|---|---|
| `gguf.rs` | 非 GGUF → `InvalidModelFile`；v3 正常；未知 KV 类型 → 失败；超 KV 上限 → 失败 |
| 存储域（`files.rs` / `roots.rs` / `storage.rs` / 存储 DTO） | 全部判据见 [I93d §10.1](./I93d-local-model-storage-spec.md)，本文不重复 |
| `engine.rs` | 状态机四态迁移；`Loading` 再 `load` → `Busy`；`Ready` 再 `chat` → `Busy`；取消后 `finishReason = cancelled`；超上下文 → `contextOverflow` 且输入未被改写；四档 `accel` → `n_gpu_layers` 映射（`auto` 不传、`cpu` = 0、`gpu` = 全部、`hybrid` = `gpuLayers`，`null` 按全部）；改 conf 后已加载实例的后端与层数不变（D21 / INV26） |
| `dto` 契约 | 出参 `Option` 键恒在（`null` 而非缺键）；入参 `deny_unknown_fields` 拒绝多余键；`gpuLayers` 在 `LocalModelConfDto` 与 `LocalModelStatusDto` 两处均键恒在 |
| `privacy.rs` | 依赖表不含网络库（INV3）；实现为 `cargo metadata` 依赖图断言（§9.3），覆盖表形式与重命名依赖 |
| `embedded_provider.rs` | 空表时 `resolve` 返回 `None`；注册后可查；同 id 重复注册按「后写覆盖」且不 panic；文件内无任何特性名字面量（INV19） |
| `cmd/local_model/adapter.rs` | `cache_capability()` = `None`；`model` 复合身份反解往返（`managed:` / `external:` 两类）；`list_models` 与 `local_model_list` 同源（INV20） |
| `providerCatalog`（前端） | 未注册来源时等于 `providerStore.providers`；注册后只追加不改序；移除后回原数组（§9.3） |
| 前端 service | `runId` 不匹配的事件被丢弃；`done` 后自动 `unlisten` |
| 前端 store | 组件重建后 `run.output` 仍在（模块级单例） |

### 13.3 手工

| 场景 | 期望 |
|---|---|
| 导入 7B GGUF → 加载 → 生成 | 设置页显示 `ready` 与上下文事实；工具页流式输出可读 |
| 生成中停止 | 输出保留，状态回 `ready`，再次发送可用 |
| **推理方式四档**（同一模型） | `cpu` / `gpu` / `hybrid`（填 N 层）各加载一次：状态卡 `backend` 与实际 `gpuLayers` 与档位一致（层数不可观测时 `gpuLayers` 为空，只显示 `backend`）；改档后**未卸载**时状态卡仍显示旧后端，`unload` → `load` 后才切换（D21 / INV26） |
| 加载中删除 | 拒绝并提示「正在加载」 |
| 关闭 `local_model` 构建 | 设置分类与工具页消失，无残留入口；已导入模型仍在盘上 |
| 重新开启特性 | 模型列表原样恢复，无需重新导入（D15） |
| 断网环境 | 导入、加载、生成全部可用（D9） |
| **聊天选内置模型**（有 DB provider 与无 DB provider 两种情形） | 选择器出现「本地模型」条目且排在既有 provider 之后；发消息后走既有聊天链路流式输出；会话头显示所选模型名；usage 记录的 `provider_id` = `local-model`、`cache_capable` = `false` |
| **聊天 + 工具页并发** | 先发起方正常，后发起方得 `Busy` 并显示既有错误提示；先发起方结束后可重试 |
| **内置模型会话超长** | 不触发标题生成与压缩（`X18`），到上下文上限报 `contextOverflow` 且输入未被改写 |
| 存储域（位置选择 / 切换 / 导入删除 / 外部根） | 全部场景见 [I93d §10.2](./I93d-local-model-storage-spec.md)，本文不重复 |

---

## 14. 不变量（`INV`）

| 编号 | 不变量 | 检查方式 |
|---|---|---|
| INV1 | 关闭 `local_model` 时前端模块、十三条命令、引擎 crate、**聊天选择器里的内置条目**全部消失；`dist` 不含 `settings.local_model.` / `tools.local_model.` 字面量；`create_provider_adapter` 与既有适配器行为逐字不变 | `assert-feature-absent`（两个前缀）、`assert-feature-shed`、`coreBoundary`、`embedded_provider` 通用性断言 |
| INV2 · INV7 · INV13–INV18 · INV27–INV32 | **存储域不变量**（受管落点唯一、导入原子、位置事实单次解析七项、三档切换、单字段声明单一性、外部根零写入、外部引用不持久化、外部根不盘点且标记落点不制造噪音、声明单源、写入单次原子、自选根受管且与不受管根互斥、路径缺失不伪造、声明读取不经过 `ConfGroup` 落点、自述范围封闭）定义在 [I93d §8](./I93d-local-model-storage-spec.md) 与 [I93e §9](./I93e-custom-root-spec.md)，编号沿用本文的 INV 序列，本文不重复 | 判据与检查方式见 I93d §8 / §10 与 I93e §9 / §10 |
| INV3 | 引擎路径无网络能力：crate 的**依赖图**（normal-edge 传递可达集）不含 `reqwest` / `hyper` / `ureq` / `isahc` / `curl` / `tauri-plugin-http` | `tests/privacy.rs`（`cargo metadata` 依赖图断言，不扫 `Cargo.toml` 字面量） |
| INV4 | 单实例：至多一个已加载模型、至多一个在飞 run | `engine.rs` 单测（`Busy` 分支） |
| INV5 | 事实字段不编造：`contextTrain` 缺失即 `null`；`backend` 不可观测即 `unknown`；`quantization` 缺失即 `null`；`gpuLayers` 不可观测即 `null`（不按 conf 的意图值回填） | DTO 单测 + 契约快照 |
| INV6 | 不静默截断：超上下文即 `contextOverflow`，输入原文不改写 | `engine.rs` 单测 |
| INV8 | 命令名只经 `commands.contract.ts` 的 `local-model` 组；前端一律字面量 | `command_contract`、`commandNames.test.ts` |
| INV9 | DTO 只经 `contract_bindings.rs` 生成，不手改生成物 | `contract:check` |
| INV10 | 后端 cfg 行数 = 3（插件 2 + `cmd/mod.rs` 1），不得新增第 4 处 | `assembly_contract`（`FEATURE_CFG_LIMIT`） |
| INV11 | 出参 `Option` 键恒在（值 `null`）；入参 `deny_unknown_fields` | DTO 单测 |
| INV12 | `LocalModelConf` 只经 `register_conf_applier` 落盘，不新增 setter 命令 | 插件代码审查 + `snapshotInvariants` |
| INV19 | **注册表是通用装配点**：`src/adapters/embedded_provider.rs` 不含任何特性名（`local-model` / `local_model` / `assistant_local_model`）；关闭态空表，`input_source.rs` / `list.rs` / `to_dto.rs` 的既有路径行为逐字不变 | §9.3 通用性断言 + `embedded_provider.rs` 单测 |
| INV20 | **身份唯一真源**：会话行 `provider_id` + `model_id` 决定一切；适配器只从 `model_id` 反解模型引用，不读 conf、不读 UI 状态；`list_models` 与 `local_model_list` 同源同口径 | `adapter.rs` 单测 + 手工往返 |
| INV21 | **不编造能力事实**：内置模型 `cache_capability` = `None`、`effort_support` 为空、`vision`/`pdf`/`attachment` 为 `unsupported` 且 `source: "catalog"`；不得出现 `supported` 或 `Read` 缓存 | DTO 单测 + `adapter.rs` 单测 + usage 记录核对 |
| INV22 | **不写 `providers` 表**：全仓不存在对 `providers` 表的内置模型写入路径；合成行只在内存 | `grep` 断言 + 数据库核对（关闭/开启特性各查一次表行数） |
| INV23 | **特性 crate 零新增依赖**：`assistant-local-model` 的 `[dependencies]` 不含 `assistant-providers` / `assistant-agent` / `assistant-app`（C1） | 依赖图断言（同 `assert-feature-shed` 的解析逻辑） |
| INV26 | **推理方式意图与事实分离**：`accel` / `gpuLayers`（conf）是**意图**，`backend` / `gpuLayers`（status）是**实际**；改 conf 不改变已加载实例，事实只由 `load` 后的观测填充；`backend` 不新增 `mixed`，混合由 `gpuLayers` 的数字表达（D21） | `engine.rs` 单测（改 conf 后状态与层数不变）+ DTO 契约快照（`backend` 三值封闭）+ 设置页手工（四档切换） |

---

## 15. 风险与缓解

| 编号 | 风险 | 缓解 |
|---|---|---|
| K1 | 原生构建链代价：C++ 工具链 + Vulkan SDK + 首次编译时长 | `default: false`（D4）；CI 只跑 `ubuntu`/`macos`（N16）；Windows 本地手工验证（TBR10） |
| K2 | 段错误 / `abort` 直接终止应用 | `catch_unwind` 兜 panic（D10）；崩溃落盘既有（N14）；`load`/`chat` 前先落一行「即将进入引擎」日志，便于定位 |
| K3 | 静态链接后二进制体积显著增大 | 只在开启特性时增大（D4）；体积增量记入 TBR4，超阈值再议「可选后端裁剪」 |
| K4 | 模型内存占用超预期导致系统换页 | 导入上限 8 GiB + `n_ctx` 可调；`maxOutputTokens` 上限 8192；加载失败报 `loadFailed` 而非 OOM 崩溃（llama.cpp 侧分配失败可返回错误） |
| K5 | Vulkan 驱动缺失/异常导致加载失败 | `accel: cpu` 兜底路径；TBR5 明确 `auto` 的真实语义，必要时把默认改为 `cpu`；`gpu` / `hybrid` 档在无可用后端时同样失败或回退，结果由 `backend` / `gpuLayers` 事实反映，**不静默**（INV5） |
| K6 | GGUF 解析兼容性不足导致导入被拒 | TBR8 的 5 样本覆盖；解析只读 KV 区、失败即拒绝而非猜测 |
| K7 | 关闭态探针误报（文案键被 core 的 `common.*` 引用） | 文案键一律 `settings.local_model.` / `tools.local_model.` 前缀，**不复用** `common.*`（D14） |
| K8 | 模型目录被用户外部增删导致列表与磁盘不一致 | 目录即真源（D6），列表每次现扫；`notFound` 时前端提示并刷新列表 |
| K9 | 长 prompt 逐 token 编码耗时 | 解码前一次性分词计数（§4.5），超限立即返回，不进生成循环 |
| K10 | 外部目录在用户侧被移动 / 删除 / 权限变化，会话内引用变悬空 | 开目录前 `is_dir()` 复检（`external_dir::probe_openable_dir`）；`scan_dir` / `describe` 失败即 `invalidRoot`，前端就地提示并从 `openedRoots` 剔除该根，不影响其它根与受管模型（I93c §3.3） |
| K11 | 用户误以为「关闭目录」会删文件 | 按钮文案 + 二次确认正文写明「不删除文件」（I93c K1）；外部模型行根本不提供删除按钮 |
| K12 | 聊天与工具页共用单实例引擎，后发起方被 `Busy` 拒绝 | 错误码走既有 `ProviderError` 展示，文案说明「同一时刻只能有一个推理任务」；不排队、不抢占（D7）；如需并行，用户先停止当前任务 |
| K13 | 内置模型会话没有自动压缩，长会话直接撞上下文上限 | `contextOverflow` 是可恢复错误（输入不改写，INV6）；会话内提示「新建会话或减少上下文」；若实测高频撞墙，再把压缩接入登记为 `X18` 的复议触发条件 |
| K14 | 内置模型被删除/卸载后，历史会话仍指向它 | 会话行保留原 `provider_id`/`model_id`（身份真源不变）；选择器校正层（§8.8）把选中项回退到可用模型；历史消息照常显示，重发时由宿主报「模型不存在」的既有错误 |
| K15 | `hybrid` 的卸载层数由用户自填，层数超显存会触发系统换页或加载失败（无 VRAM 事实，N24 / TBR11） | 字段文案写明「层数过大可能触发系统换页或加载失败」；失败走 `loadFailed` 而非崩溃（K4）；**不做自动校正**（X4 的收窄）；层数语义的实测记 TBR12 |

---

## 16. 交叉引用

| 主题 | 文档 |
|---|---|
| 特性门控装配与关闭态断言 | [feature-gating-spec](./feature-gating-spec.md) |
| crate 分层与依赖方向 | [crate-architecture](./crate-architecture.md) |
| 聊天内核端口与适配器注入（`TurnInput.adapter` 由宿主构造、内核只消费） | [I36b-agent-kernel-conformance-spec](./I36b-agent-kernel-conformance-spec.md) |
| 特性工具 + 特性 crate + 自述分区的完整范本 | [I88-notes-tool-spec](./I88-notes-tool-spec.md) |
| 配置组落点与子目录 | I91-config-subdir-spec（已归档） |
| `<root>` 的第四基根（便携根）：只给位置，不含准入与回退 | [I93a-app-dir-managed-base-pre-spec](./I93a-app-dir-managed-base-pre-spec.md) |
| 磁盘可用空间事实 | [I93b-disk-free-space-pre-spec](./I93b-disk-free-space-pre-spec.md) |
| 不受管根与只读引用 | [I93c-unmanaged-root-pre-spec](./I93c-unmanaged-root-pre-spec.md) |
| **模型文件存储**（位置选择、目录布局、文件层、存储分区、存储类命令与 DTO） | [I93d-local-model-storage-spec](./I93d-local-model-storage-spec.md) |
| 文档命名与编号 | [doc-naming-spec](./doc-naming-spec.md) |
| DOM 标识 | [dom-identifier-spec](./dom-identifier-spec.md) |
| 任务清单写法 | [tasklist-writing-spec](./tasklist-writing-spec.md) |
| 拆分原则 | [CODE-SPLIT-PRINCIPLE](../principle/CODE-SPLIT-PRINCIPLE.md) |
| 分析结论（拓扑、后端选型、排除项） | [local-model-embedded-analysis](../analysis/local-model-embedded-analysis.md) |
| 向量检索方案与其单进程约束 | KB-RAG-REFERENCE-ANALYSIS（已归档） |
| 模型级编排与伴生通道（本版不用） | MODEL-LEVEL-ORCHESTRATION-ANALYSIS（已归档） |