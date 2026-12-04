# I95 — 模型格式互转工具（model_convert）规格

> 编号前缀约定：本文的 `N`（现状取证）、`J`（判据）、`R`（风险）、`A`（验收）、`X`（不做）、`OQ`（待定）、`TBR`（延后）、`P`（阶段）均为本文局部编号，不跨文档引用。
>
> 上游约束（只引用不复述）：`docs/store/feature-gating-spec.md`（新增特性 11 步装配与 R1–R20）、`docs/principle/CODE-SPLIT-PRINCIPLE.md`（拆分判据）、`docs/store/doc-naming-spec.md`（命名与后缀）、`docs/store/tasklist-writing-spec.md`（规格与清单分离）。
>
> 相邻特性：`docs/store/I93-local-model-embedded-spec.md`（本地模型推理，只消费 GGUF）；`docs/store/I93b-disk-free-space-pre-spec.md`（磁盘余量，已落地）。
>
> 任务清单：[I95-model-convert-tasklist](./I95-model-convert-tasklist.md)（批次落点与执行状态，本文不承载）。

---

## 1. 目标与非目标

### 1.1 定位

给工具箱增加一个**纯本地、纯 Rust、无外部工具链**的权重容器互转工具：在 GGUF、safetensors、PyTorch 旧式权重、HuggingFace 权重目录之间搬运张量与元数据，可顺带做浮点精度重编码（F32 / F16 / BF16）。它是「模型文件的搬运工」，不是「模型编译器」。

### 1.2 一句话形态

用户在工具页选一个模型（文件或目录）→ 看到只读体检报告（格式、张量数、dtype 分布、是否有 config / tokenizer / chat template）→ 选目标格式与输出位置 → 后台流式转换（逐张量拷贝、不整模型入内存）→ 进度与结果落在一张卡片上，失败给可执行的错误码而不是一句「转换失败」。

### 1.3 非目标（X）

| 编号 | 不做 | 理由 |
| --- | --- | --- |
| X1 | 计算图 / IR 格式互转（ONNX、TFLite、Paddle、CoreML） | 需图优化、算子融合、kernel 覆盖；本仓库没有推理后端（见 J1） |
| X2 | 量化与反量化（Q4_K、Q8_0、AWQ、GPTQ 等） | 需校准数据集与逐 kernel 精度保障；I93 已明确 v1 不做量化 |
| X3 | 引入 Python / C++ 外部工具链（llama.cpp 的 `convert_hf_to_gguf.py` 等） | 违背 I93 D5 的隐私与「只做推理」定位，也违背本特性的「无外部进程」取向 |
| X4 | `.pt` / `.pth`（zip 容器）与含 optimizer / scheduler 的训练检查点 | 需完整 torch 序列化语义，风险与收益不匹配 |
| X5 | 权重合并、切分、LoRA 融合、词表裁剪 | 属模型编辑，不是格式搬运 |
| X6 | 模型下载、模型搜索、模型市场 | 与 I93 的隐私前提冲突 |
| X7 | 推理、加载、试跑 | 属 I93 职责；本特性只产出文件 |
| X8 | 转换后自动登记到 I93 的模型列表 | 跨特性耦合；由用户在 I93 侧自行导入 |
| X9 | 远程 / 网络路径（`http`、SMB、云盘挂载） | 只接受本地文件系统路径 |
| X10 | 后台常驻、队列、多作业并发 | v1 单作业，同刻只跑一个（见 §6.6） |
| X11 | 转换预检磁盘余量 | 依赖 I93b；未落地前不做第二份实现（见 N13、OQ1） |
| X12 | 无特性态下的降级 UI | 特性关闭时工具条目整体消失，不做灰态占位 |

---

## 2. 现状取证（N）

| 编号 | 事实 | 出处 |
| --- | --- | --- |
| N1 | 新增可选特性只有一条 11 步序列，含「后端 cfg ≤3 行」「清单不承载 cargo 参数」「capabilities 由生成器产出」等硬约束 | `docs/store/feature-gating-spec.md` §7.1 与 R1–R20 |
| N2 | 现有特性 3 个（`vault` / `timekeeper` / `serial_debug`），全部在 `default` 集合；workspace 已有 17 个本地业务 crate | `src-tauri/Cargo.toml` 的 `[features]` 与 `[workspace.dependencies]` |
| N3 | ACL 命令白名单由构建脚本扫描插件文件的 `generate_handler![...]` 派生，不手写权限命令表 | `src-tauri/build.rs` |
| N4 | 装配面 5 件产物全部由生成器产出：`feature_mounts.rs`、`featureFlags.generated.d.ts`、`registry.features.generated.ts`、`features.contract.ts`、`capabilities/<id>.json` | `scripts/gen-feature-assembly.mjs` |
| N5 | 工具分类由 `keywords` 打分推断，`defineTool` 没有 `category` 字段；converter 分类的关键词含 `converter` / `transform` | `src/tools/framework/types.ts`、`src/tools/framework/categories.ts` |
| N6 | 特性工具顺序是硬编码快照（22 条核心工具 + 2 条特性工具 = 24），新增特性工具必须同步快照与计数 | `src/features/__tests__/toolRegistryOrder.test.ts` |
| N7 | 前端边界测试要求特性只读全仓唯一的 wire 契约，工具页 UI 由 `FEATURE_TOOL_UI_PATTERN` 例外放行；并维护 `FEATURE_PROBE_PREFIX` 探针前缀表 | `src/features/__tests__/coreBoundary.test.ts` |
| N8 | DTO 唯一真源是 `assistant-protocol`，每个 `#[ts(export)]` 类型必须在 `protocol_bindings.rs` 逐条登记 | `src-tauri/crates/assistant-protocol`、其 `tests/protocol_bindings.rs` |
| N9 | 命令与前端 `invoke` 的签名对齐由契约测试校验 | `src-tauri/tests/command_contract.rs` |
| N10 | 长任务范式是「命令启动 + 事件推送」，事件常量定义在特性自己的命令目录内 | `src-tauri/src/cmd/serial_debug/mod.rs` |
| N11 | 取文件**绝对路径**的唯一范式是订阅 `onDragDropEvent` 取 `paths`；`capabilities.fileDrop` 只给浏览器 `File`（无绝对路径） | `src/tools/fs-link/index.tsx`、`src/tools/ui/ToolCapabilityWrapper.tsx` |
| N12 | `default` capability 已含 `dialog:default`、`core:event:default`、`opener:default`，窗口为 `["main", "orb"]` | `src-tauri/capabilities/default.json` |
| N13 | 磁盘余量事实 `available_space()` 已落地（`assistant-resource-probe::disk`），`windows` crate 已作为 workspace 依赖存在（`Win32_Storage_FileSystem`） | `src-tauri/crates/assistant-resource-probe/src/disk.rs`、`src-tauri/Cargo.toml` |
| N14 | 契约类型只能由 `npm run contract:gen` 生成，禁止手改 | `.trae/rules/project_rules.md` 类型安全规范 |
| N15 | i18n 要求 `zh-CN` 与 `en-US` 的 `tools.json` 键对齐 | `scripts/check-i18n.mjs`、`src/i18n/locales/*/tools.json` |
| N16 | 预置清单约束：`full` 必须等于清单全集，且**每个特性必须有单特性预置** | `scripts/feature-manifest.mjs` 的 `presetProblems()` |
| N17 | CI 的特性 lane 是逐条手写步骤（编译 / 装配契约 / 依赖断开 + slim 态字符串探针），不是自动枚举 | `.github/workflows/ci.yml` |

---

## 3. 能力矩阵与格式分层

### 3.1 分层判据

模型文件分三类，能否在应用内用 Rust 实现，取决于「是否需要推理运行时」：

| 层 | 代表 | 应用内可行性 | 结论 |
| --- | --- | --- | --- |
| 权重容器 | safetensors、PyTorch 旧式 `.bin`、GGUF（未量化） | 只需字节布局 + 元数据，无算子语义 | **做** |
| 计算图 / IR | ONNX、TFLite、Paddle、CoreML | 需图优化与算子映射，转换等价于重写推理引擎 | 不做（X1） |
| 量化变体 | GGUF Q4_K/Q8_0、AWQ、GPTQ | 需校准与逐 kernel 精度保障 | 不做（X2） |

### 3.2 判据展开（J）

- **J1**：IR 层转换的本质是算子语义翻译，不是字节搬运。仓库没有推理后端，硬做只会产出一个「看起来能转、跑起来不对」的工具，违反 I93 对模型正确性的要求。
- **J2**：量化是**有损且需数据**的过程，无法用「读字节—写字节」实现；把它塞进搬运工具会让错误码无法区分「格式不支持」与「精度不达标」。
- **J3**：I93 D5/X10 排除格式转换的理由是「需要额外 Python / C++ 工具链」。I95 用纯 Rust 实现，该理由不成立，因此 I95 不推翻 I93 的判定——I93 仍不做转换，转换只在独立特性里发生，两者互不调用（X8）。
- **J4**：GGUF 未量化张量（F32 / F16 / BF16）与 safetensors 张量是同一抽象：名字 + dtype + 形状 + 字节，可无损搬运；这是本特性成立的技术前提。
- **J5**：`torch.save` 的旧式 `.bin`（pickle + 顺序 raw storage）在本仓库可实现（受限白名单解析），而 zip 容器（X4）需要完整 torch 语义，故只做前者。

### 3.3 能力矩阵

源 × 目标。`✅` 支持；`⚠️` 条件支持（缺伴随文件时给出精确错误码，见 §6.5）；`⏳` 延后到 P4；`—` 不支持。

| 源 \ 目标 | safetensors 单文件 | GGUF 单文件 | HuggingFace 目录 |
| --- | --- | --- | --- |
| safetensors 单文件 | ✅ 重写 / 精度重编码 | ⚠️ 需同目录 `config.json` + `tokenizer.json` | ⚠️ 同上 |
| PyTorch `.bin` 单文件 | ✅ | ⚠️ 需同目录 `config.json` + `tokenizer.json` | ⚠️ 同上 |
| GGUF 单文件 | ✅（警告：分词器不随行） | ✅ 重写 / 精度重编码 | ✅（合成 `config.json` + `tokenizer.json`） |
| HuggingFace 目录 | ✅（多分片合并为单文件） | ⚠️ 需 `config.json` + `tokenizer.json` | ✅ 重分片 + 重写 |

`HuggingFace 目录` 指含 `config.json` 且带 `*.safetensors`（或 `*.bin`）+ 可选 `model.safetensors.index.json` 的目录。

---

## 4. 领域模型

### 4.1 格式枚举

- `ModelSourceKind`：`safetensors` | `torch_bin` | `gguf` | `hf_dir`
- `ModelTargetKind`：`safetensors` | `gguf` | `hf_dir`

检测顺序固定：**路径类型 → 后缀候选 → magic/opcode 校验**。后缀只是候选，magic 不符即 `UnsupportedFormat`（防改后缀误判）。

- `.safetensors`：文件头 8 字节小端 `u64` 头长度 + JSON 头。
- `.gguf`：首 4 字节 `GGUF`，随后 `u32` 版本（接受 2、3）。
- `.bin`：pickle 协议头（`\x80` + 协议号）；同时要求存在 `_rebuild_tensor_v2` 白名单符号（J5）。
- 目录：含 `config.json` 且含 `*.safetensors` 或 `*.bin`。

### 4.2 张量与 dtype

逻辑张量 = `name` + `dtype` + `shape` + `byte range`（源侧偏移）。dtype 封闭集合（v1）：

`F64` `F32` `F16` `BF16` `I64` `I32` `I16` `I8` `U8` `BOOL`

三方映射：safetensors 字符串（`F32` 等）↔ torch storage 类（`FloatStorage` 等）↔ GGML 类型号（`0` F32、`1` F16 等）。映射表放在 crate 内单一模块，三处共用，禁止各自维护。

**目标 dtype 规则**：`dtype` 选项只接受 `F32` / `F16` / `BF16`，且仅当源张量为浮点时生效；非浮点张量只允许同 dtype 直通。浮点互转以 `f32` 为中间值，`BF16` 舍入用 round-to-nearest-even。

### 4.3 目标产物形态

| 目标 | 产物 | 落盘规则 |
| --- | --- | --- |
| `safetensors` | 单文件 `*.safetensors` | 先算布局写头，再逐张量流式写数据区 |
| `gguf` | 单文件 `*.gguf` | 数据区按 `general.alignment`（默认 32 字节）对齐；布局预先算定 |
| `hf_dir` | 目录：`config.json` + 分片 `*.safetensors` + `model.safetensors.index.json` + 伴随文件 | 按 `maxShardBytes`（默认 5 GiB）重分片；伴随文件按白名单拷贝 |

`hf_dir` 伴随文件白名单：`tokenizer.json`、`tokenizer_config.json`、`special_tokens_map.json`、`generation_config.json`、`chat_template.jinja`。其它文件不拷贝（避免把训练残留带出去）。

### 4.4 覆盖与原子性

- 输出已存在且 `overwrite=false` → `OutputExists`，不静默覆盖。
- 输出路径规范化后等于输入路径（或其所在目录，`hf_dir` 源时）→ `InvalidInput`。
- 一律先写 `<output>.part`（目录型为 `<output>.part/`），成功后原子改名；失败或取消删除 `.part`。
- 新作业启动前先清理同名残留 `.part`（上次进程退出的遗留）。

---

## 5. 契约面

### 5.1 DTO（唯一真源 `assistant-protocol`）

输出 DTO 的 `Option` **不加** `skip_serializing_if`（键恒在、值 `null`，前端声明 `T | null`）；输入 DTO 的 `Option` 加 `#[ts(optional = nullable)]`，且结构体加 `deny_unknown_fields`。

字节与时间统一用 `u64` / `i64`：仓库现有 DTO 的 `u64` 在生成契约中落为 `number`（同 `src/types/protocol.contract.ts` 的既有口径），不需要逐字段加类型标注。生成产物落在 `src/types/protocol.contract.ts`，只由 `npm run contract:gen` 产出。

| DTO | 关键字段 |
| --- | --- |
| `ModelSourceKindDto` / `ModelTargetKindDto` | 封闭枚举，取值见 §4.1 |
| `ModelDtypeCountDto` | `dtype: String`、`tensorCount: u32`、`bytes: u64` |
| `ModelTensorInfoDto` | `name`、`dtype`、`shape: u64[]`、`bytes: u64`、`isQuantized: bool` |
| `ModelInspectDto` | `path`、`kind`、`fileSizeBytes`、`tensorCount`、`tensorBytes`、`dtypeBreakdown`、`isQuantized`、`quantScheme: String \| null`、`shardCount`、`hasConfig`、`hasTokenizer`、`hasChatTemplate`、`arch: String \| null`、`name: String \| null`、`tensors`、`tensorsTruncated`、`warnings: String[]` |
| `ModelConvertDirectionDto` | `source`、`target`、`status`（`supported` / `conditional` / `pending` / `unsupported`）、`requires: String[]`、`reason: String \| null` |
| `ModelConvertCapabilitiesDto` | `directions: ModelConvertDirectionDto[]`、`architectures: String[]`、`maxTensors: u32`、`shardBytesDefault: u64` |
| `ModelConvertOptionsDto`（输入） | `targetKind`、`outputPath`、`dtype: String \| null`、`overwrite: bool` |
| `ModelConvertRequestDto`（输入） | `inputPath`、`options` |
| `ModelConvertPhaseDto` | `preparing` / `reading` / `writing` / `finalizing` |
| `ModelConvertStateDto` | `idle` / `running` / `cancelling` / `succeeded` / `failed` / `cancelled` |
| `ModelConvertErrorCodeDto` | 见 §6.5（14 个封闭取值） |
| `ModelConvertErrorDto` | `code`、`message`、`detail: String \| null` |
| `ModelConvertJobDto` | `jobId`、`state`、`phase`、`bytesDone`、`bytesTotal`、`tensorDone`、`tensorTotal`、`currentTensor`、`sourceKind`、`targetKind`、`outputPath`、`error`、`startedAtMs`、`finishedAtMs` |
| `ModelConvertProgressDto` | `jobId`、`phase`、`bytesDone`、`bytesTotal`、`tensorDone`、`tensorTotal`、`currentTensor`、`bytesPerSec`、`etaMs` |

`warnings` 与 `requires` 是**开放字符串**（不窄化成枚举，前端兜底直显），错误码是**封闭枚举**（前端必须穷尽映射到文案键）。

`bytesPerSec` 与 `etaMs` 只在 `ModelConvertProgressDto` 上出现，类型 `u64 | null`：样本不足时为 `null`，前端隐藏该区域而非显示 `0`。口径见 §5.3。

### 5.2 命令

| 命令 | 签名 | 语义 |
| --- | --- | --- |
| `model_convert_capabilities` | `() -> ModelConvertCapabilitiesDto` | 方向矩阵 + 支持架构 + 默认分片阈值 |
| `model_convert_inspect` | `(path: String, tensorLimit: Option<u32>) -> ModelInspectDto` | 只读体检；`tensorLimit` 缺省 200，上限 5000 |
| `model_convert_start` | `(request: ModelConvertRequestDto) -> ModelConvertJobDto` | 校验 + 占用作业槽 + 起后台线程，立即返回 `running` |
| `model_convert_cancel` | `(jobId: String) -> ModelConvertJobDto` | 置取消标志，状态转 `cancelling` |
| `model_convert_status` | `(jobId: Option<String>) -> ModelConvertJobDto` | 缺省取当前作业；无作业返回 `idle` |

### 5.3 事件

- `model_convert:progress` → `ModelConvertProgressDto`
- `model_convert:state` → `ModelConvertJobDto`（`running` / `cancelling` / 终态）

事件常量定义在 `src-tauri/src/cmd/model_convert/mod.rs`（同 N10 范式），不放全局常量表。

**节流**：进度事件满足「距上次推送 ≥ 100 ms」**或**「累计张量 ≥ 64」任一条件即推送；**最后一个张量必须推送一次**，保证前端 100% 时不会卡在 99%。

**速率与剩余时间**：由后端计算并随进度下发，不由前端按事件间隔自行推导（单次间隔抖动会让数字来回跳，且每个消费方各算一套口径）。

- 窗口取最近 3 s 内的推送样本；窗口跨度不足 1 s 或窗口内 `bytesDone` 无增长 → 两者均为 `null`。
- 速率 = 窗口内字节增量 / 窗口跨度，取整到字节每秒；`etaMs` = (`bytesTotal` − `bytesDone`) / 速率，速率 ≤ 0 时为 `null`。
- `etaMs` 只在 `reading` / `writing` 阶段给出；`preparing` / `finalizing` 恒为 `null`（这两阶段没有稳定的字节推进速率）。

---

## 6. 后端实现

### 6.1 crate 结构与职责

新增独立业务 crate `src-tauri/crates/assistant-model-convert`，单向依赖 `assistant-protocol`（DTO 归属），不反向依赖主 app，也不依赖 I93 的任何 crate。

| 模块 | 职责 | 边界判据 |
| --- | --- | --- |
| `kind.rs` | 格式检测（后缀候选 + magic/opcode 校验） | 只回答「这是什么」，不读张量 |
| `tensor.rs` | 逻辑张量抽象、dtype 三方映射、dtype 转换 | 无 IO，纯函数，可单测 |
| `error.rs` | 错误码封闭集合与到 DTO 的映射 | 只定义失败分类，不做 IO、不持状态 |
| `read/safetensors.rs` | 头解析 + 张量定位 | 只产出 `TensorSource` 迭代器 |
| `read/gguf.rs` | 头解析、KV 元数据、对齐、张量表 | 同上 |
| `read/torch_bin.rs` | 受限 pickle 白名单解析 + storage 顺序 | 同上 |
| `read/hf_dir.rs` | 分片枚举、`index.json`、伴随文件探测 | 复用上面三个 reader |
| `inspect.rs` | 体检编排：按 `kind` 分派 reader，组装 `ModelInspectDto` | 只读不写，不碰目标格式 |
| `write/safetensors.rs` | 布局计算 + 流式写 + 原子改名 | 只接受 `TensorStream` |
| `write/gguf.rs` | KV 序列化 + 对齐布局 + 流式写 | 同上 |
| `write/hf_dir.rs` | 重分片 + `index.json` + 伴随文件拷贝 | 同上 |
| `meta/config.rs` | HF `config.json` ↔ GGUF KV 映射 | 纯数据映射，无 IO |
| `meta/tokenizer.rs` | HF `tokenizer.json` ↔ GGUF 词表/merges 映射 | 同上 |
| `job.rs` | 作业槽、进度统计、取消标志、节流 | 唯一持有跨线程状态的地方 |
| `convert.rs` | 转换管线编排：方向校验、布局规划、逐张量搬运、收尾 | 只调度 reader/writer，不解析字节布局 |

`read/*` 与 `write/*` 之间的唯一接口是「张量流」（逐张量产出 `(meta, bytes)`），禁止 reader 与 writer 互相直接引用——这是 `CODE-SPLIT-PRINCIPLE` 的职责边界，也让 N×M 方向组合不必写 N×M 条代码路径。

### 6.2 读取器不变量

**safetensors**
- 头长度 ≤ 100 MiB，否则 `CorruptFile`（防恶意文件把内存打爆）。
- 每个张量的 `data_offsets` 必须落在数据区内且不重叠；越界 → `CorruptFile`。

**GGUF**
- 版本只接受 2、3；KV 值类型只接受 0–12。
- 张量偏移必须单调不减，末张量末尾 ≤ 文件长度；否则 `CorruptFile`。
- 数据区起点按 `general.alignment` 对齐（缺省 32）。
- 任一 `ggml_type` 不属于未量化浮点集合 → `isQuantized=true`，矩阵按 §3.3 拦截。

**torch_bin**
- 只解析 pickle 的受限白名单（`_rebuild_tensor_v2`、storage 重建、基础容器与标量）；出现任何其它全局符号 → `UnsupportedFormat`，不做「尽力猜」。
- 数据区从 pickle 结束处按 storage key 顺序读取；storage 数量与长度必须自洽，否则 `CorruptFile`。

### 6.3 写入器不变量

- **两遍式**：第一遍只算布局（张量数、对齐、偏移、目标 dtype 字节数），写头；第二遍逐张量流式写数据。任何一遍都不整模型驻留内存。
- GGUF 必须写入最小元数据集合（见 §6.7），缺失项直接 `MissingConfig`，不写「半个 GGUF」。
- 头里出现的张量数、KV 数与实际写入必须一致；写完回填长度校验（读取自己刚写的头做一次自检，失败即 `Io` + 删除 `.part`）。

### 6.4 转换管线

```
detect → inspect（校验方向状态）→ 规划布局 → 逐张量 [读 | dtype 转换 | 写] → 收尾（回填 / 原子改名）→ 终态
```

- 进度字节口径：按**源侧**已完成张量的原始字节累计；`bytesTotal` 取 inspect 的 `tensorBytes`，使进度单调且分母稳定。
- 内存上界由单张量决定；对超大单张量（> 512 MiB）按 16 MiB 块切片读写，取消检查点随之落到块边界。

### 6.5 错误码（封闭集合）

| 码 | 触发 |
| --- | --- |
| `InvalidInput` | 路径非法、输出等于输入、参数组合矛盾 |
| `NotFound` | 输入路径不存在 |
| `UnsupportedFormat` | magic/opcode 不符或不在白名单 |
| `UnsupportedDirection` | 源×目标组合在矩阵中为 `—` |
| `UnsupportedArchitecture` | GGUF 目标的架构不在 `architectures` 列表 |
| `UnsupportedTokenizer` | GGUF 目标的分词器类型无法映射 |
| `MissingConfig` | 需要 `config.json` 但缺失/不可解析 |
| `MissingTokenizer` | 需要 `tokenizer.json` 但缺失/不可解析 |
| `CorruptFile` | 头/偏移/长度不自洽 |
| `OutputExists` | 输出已存在且 `overwrite=false` |
| `Busy` | 已有作业在跑 |
| `InsufficientSpace` | 预检发现余量不足（I93b 落地后启用，见 OQ1） |
| `Cancelled` | 用户取消 |
| `Io` | 其它 IO 失败（`detail` 带系统信息） |

前端必须对这 14 个取值穷尽映射；新增取值属契约变更，须同步 `contract:gen` 与两侧文案。

### 6.6 资源与取消

- 单作业槽：`Arc<ModelConvertRuntime>` 由特性 `on_setup` 注册，内含 `Mutex<Option<Job>>` + `Arc<AtomicBool>` 取消标志。
- 速率与剩余时间随进度统计一起在 `job.rs` 内计算（口径见 §5.3），采样窗口只保存在作业内，不引入全局状态。
- 后台执行用 `std::thread::spawn`（阻塞 IO + 纯计算，不占 async 执行器），通过 `AppHandle::emit` 推事件。
- 取消检查点：每张量边界 + 每 16 MiB 块边界；取消后删除 `.part` 并推 `cancelled`。
- `on_exit`：置取消标志并 join ≤ 1 s；超时放弃（进程退出，残留 `.part` 由 §4.4 的启动清理兜底）。

### 6.7 架构与分词器映射（GGUF 目标）

必需 KV（缺则 `MissingConfig` / `MissingTokenizer`）：

- `general.architecture`、`general.name`、`general.file_type`
- `<arch>.context_length`、`.embedding_length`、`.block_count`、`.feed_forward_length`、`.attention.head_count`、`.attention.head_count_kv`、`.attention.layer_norm_rms_epsilon`、`.rope.freq_base`、`.rope.dimension_count`
- `tokenizer.ggml.model`、`.tokens`、`.token_types`、`.merges`、`.bos_token_id`、`.eos_token_id`、`.padding_token_id`、`.add_bos_token`、`.add_eos_token`、`.chat_template`（有则写）

HF `config.json` → KV 映射：`hidden_size`→`embedding_length`、`num_hidden_layers`→`block_count`、`num_attention_heads`→`head_count`、`num_key_value_heads`→`head_count_kv`、`intermediate_size`→`feed_forward_length`、`max_position_embeddings`→`context_length`、`rms_norm_eps`→`layer_norm_rms_epsilon`、`rope_theta`→`rope.freq_base`、`head_dim`→`rope.dimension_count`（缺省 `hidden_size / head_count`）。

v1 架构白名单：`llama`、`qwen2`、`qwen3`、`mistral`、`gemma3`、`phi3`、`deepseek2`（HF `deepseek_v2` 经显式别名映射到 `deepseek2`）。白名单外 → `UnsupportedArchitecture`，不做「猜架构」（猜错等于产出不可用文件）。

---

## 7. 前端实现

### 7.1 文件落点

| 文件 | 职责 |
| --- | --- |
| `src/features/model_convert/module.ts` | `defineFeatureModule`，挂 `tools` 与 `ipc` |
| `src/features/model_convert/ipc.ts` | `namespace: "model-convert"`，只放类型与命名空间 |
| `src/features/model_convert/tool/meta.ts` | `defineTool({ id: "model-convert", order: 250, widthMode: "full" })`，`keywords` 含 `converter` / `transform` 以确保落入 converter 分类 |
| `src/features/model_convert/tool/index.tsx` | 页面编排（选源 → 体检 → 选目标 → 进度 → 结果） |
| `src/features/model_convert/tool/modelConvert.service.ts` | `invoke` 封装 + 事件订阅 + 状态归一 |
| `src/features/model_convert/tool/SourcePanel.tsx` | 路径选择、拖拽落点、体检报告卡片 |
| `src/features/model_convert/tool/TargetPanel.tsx` | 目标格式、输出路径、dtype、覆盖开关 |
| `src/features/model_convert/tool/JobCard.tsx` | 进度条、阶段、当前张量、取消、结果与错误码文案 |
| `src/features/model_convert/tool/modelConvert.test.ts` | 错误码→文案键穷尽映射、方向状态渲染、进度归零 |

布局优先用 antd 组件与既有 design token；确需容器布局再新增 `model-convert.module.css`（`stylelint` 不覆盖该目录，格式由 prettier 负责）。

### 7.2 交互状态机

`empty` → `inspected`（体检成功）→ `ready`（方向 `supported` 或 `conditional` 且输出路径已定）→ `running` → `cancelling` → `done` | `failed` | `cancelled`。

- 方向状态为 `unsupported` 时禁用开始按钮并直显 `reason`；`conditional` 时把 `requires` 逐条列出（「还需同目录 `config.json`」这类可执行提示）。
- 进度条两态：`preparing` / `finalizing` 用不确定态（不显示百分比、速率与剩余时间）；`reading` / `writing` 用确定态，`bytesDone / bytesTotal` 驱动百分比。
- 速率与剩余时间为 `null` 时整块隐藏，不渲染 `0` 占位；剩余时间的单位分档由 §7.4 的文案键决定，组件内不拼字符串。
- 体检失败不弹全局 toast，就地展示错误码文案 + `detail`（长文本折叠）。
- 页面卸载时保留**最后一份结果**（含输出路径与「打开所在目录」按钮），避免用户跑完切走再切回看不到结果。

### 7.3 文件选择与拖拽

- 选择：`@tauri-apps/plugin-dialog` 的 `open`（文件）/ `open({ directory: true })`（目录），已在 `default` capability 覆盖（N12），无需新增权限。
- 拖拽：**不使用** `capabilities.fileDrop`（只给浏览器 `File`，拿不到绝对路径，也无法承载多 GiB），改为页面内订阅 `onDragDropEvent` 取 `paths`，卸载时 `unlisten`（N11 范式）。
- 拖入多个路径时只取第一个，并提示「一次只能转一个模型」。

### 7.4 i18n

新增键：`tools.model_convert.name`、`tools.model_convert.description`，以及 `tools.model_convert.*` 下的阶段名、方向状态、14 个错误码、按钮与提示。`zh-CN` 与 `en-US` 的 `tools.json` 必须同时补齐（N15）。

速率与剩余时间另有四个键：`tools.model_convert.job.speed`、`tools.model_convert.job.eta.seconds`、`tools.model_convert.job.eta.minutes`、`tools.model_convert.job.eta.hours`；前端按 `etaMs` 落在哪一档选键，档位边界由前端常量给出，不在组件内拼接单位。

---

## 8. 特性装配（11 步落点）

严格按 `feature-gating-spec.md` §7.1 的顺序执行，落点如下：

| 步 | 动作 | 落点 |
| --- | --- | --- |
| 1 | 清单登记 | `config/features.json` 增 `"model_convert": { "default": true }` |
| 2 | 预置同步 | `config/presets.json` 的 `full` 加入 `model_convert`，并新增 `model-convert-only`（N16 强制要求单特性预置） |
| 3 | crate 落地 | `src-tauri/crates/assistant-model-convert/{Cargo.toml,src/lib.rs}` + workspace `members` 与 `[workspace.dependencies]` 登记 |
| 4 | 主 app 依赖与特性 | `src-tauri/Cargo.toml`：`[dependencies]` 增 `assistant-model-convert = { workspace = true, optional = true }`（`dep:` 语法要求依赖本身先以 `optional` 声明），`[features]` 增 `model_convert = ["dep:assistant-model-convert"]`，`default` 加入 `model_convert` |
| 5 | 插件文件 | `src-tauri/src/feature_plugins/model_convert_plugin.rs`（双互斥 `#[cfg]` 块 + 块外 `pub(crate) use mounted::{init, on_exit, on_setup}`），`generate_handler![...]` 列出 5 条命令（ACL 由此派生，N3） |
| 6 | 插件模块登记 | `src-tauri/src/feature_plugins/mod.rs` 增 `pub mod model_convert_plugin;`（1 行，无 cfg） |
| 7 | 命令目录 | `src-tauri/src/cmd/model_convert/{mod.rs,inspect.rs,convert.rs}` + `src-tauri/src/cmd/mod.rs` 增 1 行 `#[cfg(feature = "model_convert")] pub(crate) mod model_convert;`（**该特性后端 cfg 行数 = 1**，满足 ≤3 约束） |
| 8 | 前端特性目录 | `src/features/model_convert/{module.ts,ipc.ts,tool/*}`（§7.1） |
| 9 | 探针前缀登记 | `src/features/__tests__/coreBoundary.test.ts` 的 `FEATURE_PROBE_PREFIX` 增 `model_convert: "tools"` |
| 10 | 生成器执行 | `npm run contract:gen`（产出 5 件装配面 + DTO 类型），生成物不手改 |
| 11 | 门禁与快照 | `src/features/__tests__/toolRegistryOrder.test.ts` 更新顺序快照（`model-convert` 追加末尾）与计数（24 → 25）；`.github/workflows/ci.yml` 增 `model_convert` 单特性 lane 三步（编译 / `assembly_contract` / `assert-feature-shed`）、slim 构建命令追加 `MODEL_CONVERT_ENABLED=0`（`coreBoundary.test.ts` 对每个清单特性断言该 env 出现），以及 slim 态字符串探针 `--feature model_convert --prefix tools`（N17） |

**命令层薄**：`src-tauri/src/cmd/model_convert/*.rs` 只做参数解包、DTO 组装与错误映射，业务全部在 crate 内（`CODE-SPLIT-PRINCIPLE`）。

---

## 9. 阶段计划

| 阶段 | 内容 | 出口 |
| --- | --- | --- |
| P1 骨架与契约 | crate 骨架、DTO、5 条命令（`start` 对未实现方向返回 `UnsupportedDirection`）、插件、11 步装配、工具页只读体检 + 拖拽/选择、事件通路空转、单测与门禁 | 单特性 lane 全绿；体检对 4 类源正确 |
| P2 单文件主干 | safetensors ↔ GGUF（F32/F16/BF16、BPE 词表迁移、对齐与回填自检） | 双向真机转换成功，GGUF 可被 I93 加载 |
| P3 目录与旧式权重 | `hf_dir` 源（分片 + `index.json`）、`torch_bin` 源、`hf_dir` 目标（重分片 + 伴随文件） | 矩阵中除 `⏳` 外全部落地 |
| P4 收尾 | GGUF → `hf_dir`（合成 `tokenizer.json`）、架构白名单扩展、体验打磨 | 矩阵无 `⏳` |

---

## 10. 验收

| 编号 | 断言 | 判定方式 |
| --- | --- | --- |
| A1 | 11 步落点齐全，后端 cfg 行数 = 1（≤3） | 人工核对 §8 + `assembly_contract` |
| A2 | `npm run contract:gen` 后工作区无未提交生成物差异 | 生成后 `git status` 干净 |
| A3 | 5 条命令全部在前端契约侧出现且签名一致 | `cargo test --test command_contract`（cwd = `src-tauri`） |
| A4 | 每个 `#[ts(export)]` DTO 已登记 | `cargo test -p assistant-protocol --test protocol_bindings` |
| A5 | 单特性编译与装配契约通过 | `cargo check -p assistant-app --no-default-features --features model_convert` + `cargo test -p assistant-app --no-default-features --features model_convert --test assembly_contract` |
| A6 | 关闭态依赖断开（其它特性 crate 不出现） | `node scripts/assert-feature-shed.mjs --features model_convert` |
| A7 | 无特性态产物既无代码也无文案 | `node scripts/assert-feature-absent.mjs --feature model_convert --prefix tools --dist dist` |
| A8 | 工具顺序快照与计数更新 | `npm run test -- src/features/__tests__/toolRegistryOrder.test.ts` |
| A9 | 边界测试含新探针前缀 | `npm run test -- src/features/__tests__/coreBoundary.test.ts` |
| A10 | 工具落入 converter 分类 | `npm run test -- src/tools/__tests__/categories.test.ts` |
| A11 | 4 类源的 `inspect` 结果正确（张量数、dtype 分布、伴随文件布尔） | `cargo test -p assistant-model-convert`（fixture 用例） |
| A12 | safetensors ↔ GGUF 双向转换后张量名、形状、dtype、字节逐一相等（F32 无损路径） | crate 内往返用例（`tempfile` 落盘） |
| A13 | F16 / BF16 重编码为 RNE，误差在 1 ULP 内 | crate 内精度用例 |
| A14 | 损坏输入全部落到 `CorruptFile` / `UnsupportedFormat`，不 panic | 负向用例（截断头、越界偏移、未知 opcode） |
| A15 | 取消在 200 ms 内进入 `cancelled` 且不留 `.part` | 用例 + 人工观察 |
| A16 | 进度事件节流生效，末张量必发一次，前端不卡 99% | 用例（计数器断言） |
| A17 | 14 个错误码在前端全部有文案键，两侧语言齐全 | `npm run test -- src/features/model_convert/tool/modelConvert.test.ts` + `npm run check` |
| A18 | 输出已存在时 `overwrite=false` 返回 `OutputExists`，不覆盖原文件 | 用例 |
| A19 | `hf_dir` 重分片后 `index.json` 与分片内容一致 | 往返用例 |
| A20 | 全量门禁通过 | `npm run check` + `npm run typecheck` + `npm run test` + `cargo test`（cwd = `src-tauri`） |
| A21 | 速率与剩余时间按 §5.3 口径计算；样本不足时为 `null`；抖动样本不引起数字来回跳 | crate 内用例（构造样本序列断言输出） |
| A22 | `preparing` / `finalizing` 阶段进度条为不确定态；`null` 的速率与剩余时间整块隐藏 | `npm run test -- src/features/model_convert/tool/modelConvert.test.ts` |

---

## 11. 风险

| 编号 | 风险 | 处置 |
| --- | --- | --- |
| R1 | 分词器映射（BPE merges / byte fallback）差异导致 GGUF 产出「能加载但分词不对」 | 只做 `gpt2`/`llama` 两类 `tokenizer.ggml.model`；其余 `UnsupportedTokenizer`，宁拒不猜 |
| R2 | 单张量超大导致内存峰值 | 16 MiB 块切片 + 单张量内存上界断言 |
| R3 | 磁盘写满在收尾阶段才暴露 | 依赖 I93b 预检（OQ1）；未落地前把 `Io` 的 `detail` 做成可读提示 |
| R4 | 转换中断留下半个文件被误用 | `.part` + 原子改名（§4.4） |
| R5 | 恶意/损坏文件触发解析器越界 | 所有长度先校验后分配；负向用例入库（A14） |
| R6 | 架构白名单外模型被静默放过 | 封闭白名单 + `UnsupportedArchitecture` |
| R7 | 多分片合并成单文件超出用户预期体积 | 体检页显示预估输出字节，`hf_dir` 目标默认重分片 |
| R8 | 特性工具顺序快照与计数漏改导致 CI 红 | §8 步 11 列为必做项 |
| R9 | `on_exit` 阻塞拖慢退出 | join ≤ 1 s，超时放弃 |
| R10 | 错误码新增破坏前端穷尽映射 | 契约变更必须同步 `contract:gen` + 两侧文案（A17） |

---

## 12. 待定与延后

| 编号 | 类型 | 内容 |
| --- | --- | --- |
| OQ1 | 待定 | 是否在 I93b 落地后启用 `InsufficientSpace` 预检；未落地前该码保留但不触发 |
| OQ2 | 待定 | `hf_dir` 默认分片阈值 5 GiB 是否与 I93 的受管分区策略对齐 |
| OQ3 | 待定 | 是否暴露「只体检不转换」的批量模式（v1 按单文件不做） |
| OQ4 | 待定 | `tensorLimit` 上限 5000 是否够用（超大 MoE 模型张量数可达数千） |
| OQ5 | 待定 | 慢盘（网络盘、外接 USB）下 `etaMs` 可能给出十分钟以上甚至数小时的数值，是否改为「不显示」而非给数；v1 先按 §5.3 如实给数 |
| TBR1 | 已完成 P4 | GGUF → `hf_dir`：由 GGUF 词表合成 `tokenizer.json`（`gpt2`→BPE、`llama`→Unigram，其余拒绝） |
| TBR2 | 已完成 P4 | 架构白名单扩展至 `phi3`、`deepseek2`（HF `deepseek_v2` 别名） |
| TBR3 | 延后 | 转换历史记录（最近 N 次作业与输出路径） |
| TBR4 | 延后 | 输出后自动用系统默认程序打开所在目录（`opener:default` 已就绪） |