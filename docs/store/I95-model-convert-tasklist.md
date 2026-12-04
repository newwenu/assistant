# I95 任务清单 — 模型格式互转工具（model_convert）

| 项 | 值 |
|---|---|
| 日期 | 2026-12-01 |
| 类型 | 执行台账 |
| 口径 | [I95-model-convert-spec](./I95-model-convert-spec.md)（冲突时以规格为准） |
| 用法 | 每批次结束勾选并把实测结果写回本清单；未勾选项不得视为已完成 |
| 门禁块 | 围栏标记 `gate-accept`，入口 `scripts/gate.mjs`，块写法以 `node scripts/gate.mjs --help` 的「参考」段落为准 |

批次、判定、不变式、排除项、验收一律沿用规格编号（`N` / `X` / `A` / `OQ` / `TBR` / `P`）。本清单只记录「改哪个文件、做什么动作、何时算完成」，不复述取值与判定理由。

阶段映射：B1–B3 = `P1`，B4 = `P2`，B5 = `P3`，B6 = `P4`。

---

## B1 契约与 crate 骨架（规格 §4.1、§4.2、§5.1、§6.1、§6.5；验收 `A4`）

依赖：无。

- [x] B1-1 新建 `src-tauri/crates/assistant-model-convert/Cargo.toml`：crate 清单，依赖面按 §6.1 的边界
- [x] B1-2 新建 `src-tauri/crates/assistant-model-convert/src/lib.rs`：按 §6.1 声明模块与导出面
- [x] B1-3 `src-tauri/Cargo.toml`：`[workspace]` 的 `members` 与 `[workspace.dependencies]` 登记（§8 步 3）
- [x] B1-4 新建 `src-tauri/crates/assistant-protocol/src/wire/model_convert.rs`：§5.1 的 DTO 与 §4.1 的格式枚举
- [x] B1-5 `src-tauri/crates/assistant-protocol/src/wire/mod.rs`：模块声明与 re-export
- [x] B1-6 `src-tauri/crates/assistant-protocol/tests/protocol_bindings.rs`：登记该模块全部 `#[ts(export)]` 类型（`A4`）
- [x] B1-7 新建 `src-tauri/crates/assistant-model-convert/src/kind.rs`：按 §4.1 的检测顺序实现
- [x] B1-8 新建 `src-tauri/crates/assistant-model-convert/src/tensor.rs`：按 §4.2 实现三方映射与目标 dtype 规则
- [x] B1-9 新建 `src-tauri/crates/assistant-model-convert/src/error.rs`：按 §6.5 建立错误码集合与到 DTO 的映射
- [x] B1-10 `src-tauri/crates/assistant-model-convert/src/`：按 §4.1、§4.2、§6.5 补内联单测

完成判据：`A4` 通过；crate 用例通过。

```gate-accept
wave: B1
- name: 协议绑定
  run: cargo test -p assistant-protocol --test protocol_bindings
- name: crate 用例
  run: cargo test -p assistant-model-convert
```

> gate-result: B1 | 通过（`protocol_bindings` 4 项全绿；crate 内联单测 16 项全绿）

---

## B2 读取器与体检（规格 §6.2、§4.1、§5.2 `inspect`、§6.1；验收 `A11`）

依赖：B1。

- [x] B2-1 新建 `src-tauri/crates/assistant-model-convert/src/read/safetensors.rs`：按 §6.2 实现头解析与张量定位
- [x] B2-2 新建 `src-tauri/crates/assistant-model-convert/src/read/gguf.rs`：按 §6.2 实现头、KV 与张量表解析
- [x] B2-3 新建 `src-tauri/crates/assistant-model-convert/src/read/torch_bin.rs`：按 §6.2 实现受限 pickle 解析
- [x] B2-4 新建 `src-tauri/crates/assistant-model-convert/src/read/hf_dir.rs`：按 §6.1、§6.2 实现分片枚举与伴随文件探测
- [x] B2-5 新建 `src-tauri/crates/assistant-model-convert/src/inspect.rs`：按 §5.1 的 `ModelInspectDto` 组装体检结果
- [x] B2-6 `src-tauri/crates/assistant-model-convert/src/lib.rs`：声明本节新增模块
- [x] B2-7 新建 `src-tauri/crates/assistant-model-convert/tests/`：`A11` 的四类源 fixture 用例与 §6.2 的负向用例
- [x] B2-8 新建 `src-tauri/crates/assistant-model-convert/tests/fixtures/`：最小样本文件（生成脚本或提交的二进制均可，需写明来源）

完成判据：`A11` 通过；§6.2 的负向用例在列且通过。

```gate-accept
wave: B2
- name: crate 用例
  run: cargo test -p assistant-model-convert
```

> gate-result: B2 | 通过（crate 用例 27 项全绿：内联 16 + `readers.rs` 11；`A11` 四类源与 §6.2 负向用例在列且通过）

---

## B3 装配、命令与工具页（规格 §8、§5.2、§5.3、§7.1、§7.4、§9 `P1`；验收 `A1`、`A2`、`A3`、`A5`、`A6`、`A8`、`A9`、`A10`）

依赖：B2（`inspect` 已可调用）。

- [x] B3-1 `config/features.json`：§8 步 1
- [x] B3-2 `config/presets.json`：§8 步 2
- [x] B3-3 `src-tauri/Cargo.toml`：§8 步 4
- [x] B3-4 新建 `src-tauri/src/feature_plugins/model_convert_plugin.rs`：§8 步 5
- [x] B3-5 `src-tauri/src/feature_plugins/mod.rs`：§8 步 6
- [x] B3-6 `src-tauri/src/cmd/mod.rs`：§8 步 7 的模块声明
- [x] B3-7 新建 `src-tauri/src/cmd/model_convert/mod.rs`：§5.3 的事件常量
- [x] B3-8 新建 `src-tauri/src/cmd/model_convert/inspect.rs`：§5.2 `model_convert_inspect` 的参数解包与 DTO 组装
- [x] B3-9 新建 `src-tauri/src/cmd/model_convert/convert.rs`：§5.2 其余命令的参数解包与 DTO 组装，`start` 按 §9 `P1` 对未实现方向返回 `UnsupportedDirection`
- [x] B3-10 新建 `src-tauri/crates/assistant-model-convert/src/convert.rs`：§5.2 `start` 的方向校验与 §9 `P1` 的未实现分支
- [x] B3-11 执行 `npm run contract:gen`（§8 步 10，`A2`）
- [x] B3-12 新建 `src/features/model_convert/module.ts`、`src/features/model_convert/ipc.ts`：§7.1
- [x] B3-13 新建 `src/features/model_convert/tool/meta.ts`：§7.1 的工具定义（`A10`）
- [x] B3-14 新建 `src/features/model_convert/tool/modelConvert.service.ts`：§7.1 的 `invoke` 封装与事件订阅，本批只接通体检与状态命令
- [x] B3-15 新建 `src/features/model_convert/tool/index.tsx`：§7.2 的 `empty` → `inspected` 段编排
- [x] B3-16 新建 `src/features/model_convert/tool/SourcePanel.tsx`：§7.1 的路径选择、拖拽落点与体检报告卡片
- [x] B3-17 新建 `src/features/model_convert/tool/TargetPanel.tsx`：§7.1 的目标格式、输出路径与选项
- [x] B3-18 `src/features/model_convert/tool/`：§7.3 的选择与拖拽通路
- [x] B3-19 `src/i18n/locales/zh-CN/tools.json`、`src/i18n/locales/en-US/tools.json`：§7.4 的名称、描述、阶段、方向状态与按钮提示键
- [x] B3-20 执行 `npm run i18n:index`
- [x] B3-21 `src/features/__tests__/coreBoundary.test.ts`：§8 步 9
- [x] B3-22 `src/features/__tests__/toolRegistryOrder.test.ts`：§8 步 11 的顺序快照与计数
- [x] B3-23 `src/tools/__tests__/categories.test.ts`：补分类断言（`A10`）
- [x] B3-24 `.github/workflows/ci.yml`：§8 步 11 的单特性 lane 与 slim 态探针（`N17`）

完成判据：`A1`、`A2`、`A3`、`A5`、`A6`、`A8`、`A9`、`A10` 通过。

```gate-accept
wave: B3
- name: 静态门禁
  run: npm run check
- name: 单特性编译
  run: cargo check -p assistant-app --no-default-features --features model_convert
- name: 装配契约
  run: cargo test -p assistant-app --no-default-features --features model_convert --test assembly_contract
- name: 命令契约
  run: cargo test --test command_contract
- name: 关闭态依赖断开
  run: node scripts/assert-feature-shed.mjs --features model_convert
- name: 特性目录用例
  run: npx vitest run src/features
- name: 分类用例
  run: npx vitest run src/tools/__tests__/categories.test.ts
- name: 契约生成
  run: npm run contract:gen
- name: 生成物无 diff
  manual: true
  note: `git status` 无生成物 diff（`A2`）
- name: 11 步落点核对
  manual: true
  note: 逐条核对 §8 的落点与后端 cfg 行数（`A1`）
```

> gate-result: B3 | 通过（`npm run check` 十项全绿；单特性编译零错误；`command_contract` 4/4；`assert-feature-shed --features model_convert` 通过；`vitest src/features` 27 文件 388 通过 / 1 跳过；分类用例 2/2；crate 用例 21 + 11 全绿；`i18n:index` 无变化；生成物仅本批预期改动）
> 备注：`assembly_contract` 17/18 —— `g5_domain_placement_relocations` 断言 `assistant-protocol/src/window.rs` 存在，而 I98（`b6a8096e`）已把全部 wire 模块收进 `wire/`（现为 `wire/window.rs`）。该失败在 HEAD 上即存在，属他域陈旧断言，与 B3 落点无关。B4 期间已把该断言路径改为 `wire/window.rs`（保留护栏意图，仅修路径），`assembly_contract` 转 18/18。另：`cargo check --features model_convert` 仅剩 `assistant-providers` 的 `normalize_chat_message` 既有 `dead_code` 警告。

---

## B4 写入器、管线与作业（规格 §4.3、§4.4、§6.3、§6.4、§6.6、§5.3、§7.2；验收 `A12`–`A18`、`A22`）

依赖：B3。

- [x] B4-1 新建 `src-tauri/crates/assistant-model-convert/src/write/safetensors.rs`：按 §6.3 的两遍式写入与 §4.3 的落盘规则
- [x] B4-2 新建 `src-tauri/crates/assistant-model-convert/src/write/gguf.rs`：按 §6.3、§4.3 实现 KV 序列化与对齐布局
- [x] B4-3 新建 `src-tauri/crates/assistant-model-convert/src/meta/config.rs`：按 §6.7 实现 `config.json` ↔ KV 映射
- [x] B4-4 新建 `src-tauri/crates/assistant-model-convert/src/meta/tokenizer.rs`：按 §6.7 实现词表与 merges 映射
- [x] B4-5 新建 `src-tauri/crates/assistant-model-convert/src/job.rs`：按 §6.6 实现作业槽、取消、节流与 §5.3 的速率口径
- [x] B4-6 `src-tauri/crates/assistant-model-convert/src/convert.rs`：按 §6.4 实现管线编排与 §4.4 的原子性
- [x] B4-7 `src-tauri/crates/assistant-model-convert/src/lib.rs`：声明本节新增模块
- [x] B4-8 `src-tauri/src/cmd/model_convert/convert.rs`：接通 `start` / `cancel` / `status` 与 §5.3 的事件推送
- [x] B4-9 新建 `src/features/model_convert/tool/JobCard.tsx`：§7.1 的进度、阶段、当前张量、取消与结果呈现，两态进度条按 §7.2
- [x] B4-10 `src/features/model_convert/tool/index.tsx`：§7.2 的 `ready` → `running` → 终态段
- [x] B4-11 `src/features/model_convert/tool/modelConvert.service.ts`：§5.3 事件订阅与状态归一
- [x] B4-12 `src/i18n/locales/zh-CN/tools.json`、`src/i18n/locales/en-US/tools.json`：§6.5 的错误码文案键与 §7.4 的速率、剩余时间键（`A17`）
- [x] B4-13 新建 `src/features/model_convert/tool/modelConvert.test.ts`：`A17`、`A22` 与 §7.2 的状态机用例
- [x] B4-14 新建 `src-tauri/crates/assistant-model-convert/tests/`：`A12`–`A16`、`A18` 用例
- [x] B4-15 执行 `npm run contract:gen`（§5.3 新增字段后，`A2`）

完成判据：`A12`–`A18`、`A22` 通过。

```gate-accept
wave: B4
- name: crate 用例
  run: cargo test -p assistant-model-convert
- name: 工具页用例
  run: npx vitest run src/features/model_convert/tool/modelConvert.test.ts
- name: 静态门禁
  run: npm run check
```

> gate-result: B4 | 通过（crate 用例 51 项全绿：内联 29 + `pipeline.rs` 11 + `readers.rs` 11；`A12`–`A16`、`A18` 往返与负向用例在列且通过；工具页用例 16/16；`npm run check` 十项全绿，`契约` 门禁哈希比对无 diff（`A2`））
> 备注：`A12` 双向无损、`A13` RNE 1 ULP、`A14` 损坏输入负向、`A15` 取消 200ms 无残留、`A16` 进度节流、`A18` overwrite=false 不覆盖均在 `pipeline.rs` 覆盖；`A17`、`A22` 在 `modelConvert.test.ts` 覆盖；修复 `JobCard.tsx` 的 antd v6 `split`→`separator` 弃用告警。

---

## B5 目录目标与重分片（规格 §4.3、§6.1、§6.3、§3.3；验收 `A19`）

依赖：B4。

- [x] B5-1 新建 `src-tauri/crates/assistant-model-convert/src/write/hf_dir.rs`：按 §4.3 实现重分片、`index.json` 与伴随文件白名单拷贝
- [x] B5-2 `src-tauri/crates/assistant-model-convert/src/convert.rs`：接入 §3.3 的 `hf_dir` 目标分支
- [x] B5-3 `src-tauri/crates/assistant-model-convert/src/lib.rs`：声明本节新增模块
- [x] B5-4 新建 `src-tauri/crates/assistant-model-convert/tests/`：`A19` 的往返用例
- [x] B5-5 `src-tauri/crates/assistant-model-convert/src/convert.rs`：按 §3.3 补齐 `torch_bin` 源与 `hf_dir` 源的可用方向

完成判据：`A19` 通过；§3.3 矩阵中除 `⏳` 外的方向在 crate 内可用。

```gate-accept
wave: B5
- name: crate 用例
  run: cargo test -p assistant-model-convert
- name: 装配契约
  run: cargo test --test assembly_contract
```

> gate-result: B5 | 2026-12-04 20:08 | 通过 20/20 项 | 55.8s | base=f0c93641+dirty(98) | v=1 sig=485a79dafba882f7 · 自动生成行，请勿手动编辑；重复执行会原地替换本行
> 备注：B5-3 的模块声明落在 `src/write/mod.rs`（`pub mod hf_dir;`），`lib.rs` 的 `pub mod write;` 已在 B1 就位无需再改；B5-2 顺带补上 `Gguf→Gguf` 复用源 KV 的缺口（源为 GGUF 时不再要求同目录 `config.json` / `tokenizer.json`，并按实际 dtype 回填 `general.file_type`）；`A19` 判据由 `pipeline.rs` 的 `assert_index_matches_shards` 统一校验（`weight_map` 覆盖全部张量、引用分片数与目录分片数一致、`metadata.total_size` 等于数据区字节），另有 `hf_dir` 源合并、`torch_bin` 双目标、`Gguf→HfDir` 仍拒四条配套用例。

---

## B6 收尾与全量门禁（规格 §9 `P4`、§12 `TBR1`、`TBR2`；验收 `A7`、`A20`）

依赖：B5。

- [x] B6-1 `src-tauri/crates/assistant-model-convert/src/meta/tokenizer.rs`：`TBR1`
- [x] B6-2 `src-tauri/crates/assistant-model-convert/src/meta/config.rs`：`TBR2`
- [x] B6-3 逐条复核 `A1`–`A22`

完成判据：`A1`–`A22` 全部通过。

```gate-accept
wave: B6
- name: 前端与脚本门禁
  run: npm run check
- name: 类型检查
  run: npm run typecheck
- name: 前端用例
  run: npm run test
- name: Rust 全量用例
  run: cargo test
- name: 关闭态依赖断开
  run: node scripts/assert-feature-shed.mjs --features model_convert
- name: 无特性态产物探针
  run: node scripts/assert-feature-absent.mjs --feature model_convert --prefix tools --dist dist
  note: 需先产出 `dist` 再执行（`A7`）
```

> gate-result: B6 | 2026-12-04 20:37 | 通过 27/27 项 | 73.2s | base=f0c93641+dirty(99) | v=1 sig=223715a858c0d031 · 自动生成行，请勿手动编辑；重复执行会原地替换本行
> 备注：B6-1 在 `meta/tokenizer.rs` 落 `hf_tokenizer`（`gpt2`→BPE、`llama`→Unigram，Unigram 分数按 TBR1 近似统一填 0.0）与 `chat_template_from_kv`；B6-2 在 `meta/config.rs` 落 `HF_TO_GGUF_ARCH` 别名表（`deepseek_v2`→`deepseek2`）与 `hf_config`，白名单扩至 7 项，`convert.rs` 的 `ARCHITECTURES`、能力矩阵与 `IMPLEMENTED` 同步把 `Gguf→HfDir` 从 `Pending` 改为 `Supported`（矩阵已无 `⏳`）；`write/hf_dir.rs` 的伴随文件来源改为 `Assets` 枚举（`Copy` / `Generate`），GGUF 源走合成不再要求源目录伴随文件。用例：`pipeline.rs` 新增 HF→GGUF→hf_dir 往返（校验 `index.json` 与分片一致、合成 `config.json` / `tokenizer.json` 字段，覆盖 `A19`）与分词器负向（白名单外直接 `UnsupportedTokenizer`），`meta` 两模块补内联单测（架构别名双向、白名单外 `UnsupportedArchitecture`、BPE/Unigram 合成）。`A1`–`A22` 逐条复核：`A2` 由 `contract:gen` 后 `git status` 无生成物差异确认，`A5`/`A6` 由关闭态探针与 `assembly_contract` 覆盖，其余由 B1–B5 既有用例承接。门禁另修 `src-tauri/tests/storage_breakdown.rs` 的陈旧路径（I98 已把 `assistant-protocol/src/storage.rs` 收进 `wire/`，该用例未同步，`cargo test` 在 HEAD 即红），只改路径、不改断言。