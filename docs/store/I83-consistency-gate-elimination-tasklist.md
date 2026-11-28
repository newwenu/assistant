# I83 — 一致性门禁消除任务清单

| 项 | 值 |
|---|---|
| 日期 | 2026-11-28 |
| 类型 | 执行台账 |
| 口径 | [I83-consistency-gate-elimination-design](./I83-consistency-gate-elimination-design.md)（冲突时以设计文档为准） |
| 规范 | [tasklist-writing-spec](./tasklist-writing-spec.md) |
| 用法 | 勾选表示该条目已在当前代码基线完成；批次门禁通过后该批次才算收口，门禁未过时不得把批次标记为完成，也不得以中间态描述条目 |

批次、判定编号、方案编号、风险编号与验收编号一律沿用设计文档（`P0`–`P5` / `M1`–`M38` / `S1`–`S9` / `R1`–`R12` / `A1`–`A13`）。本清单只记录「改哪个文件、做什么动作、何时算完成」。

批次依赖与合入约束：

- `P0` 无依赖，可先行合入；不涉及门禁增删，只做 `build.rs` 职责内精简。
- `P1` 无依赖，可先行合入。
- `P1b` 必须先于 `P4` 合入（`P4` 依赖 `P1b` 的单源派生结果，否则会再写一套解析器）。
- `P2` 必须先于 `P4` 合入（`P4` 的条目 id 与条目名映射依赖 `P2` 的闭集化结果）；`P2` 内部先落 `StorageEntryId` 生成目标，再改条目名映射。
- `P3` 与 `P4` 可并行，但 `P4` 的 `FeatureId` 落地后才能删 `M5` 的对账用例。
- `P5` 与 `P1`–`P4` 无依赖，但每条「换工具」必须与「删旧测试」同批合入，不得跨批次并存。
- 每个批次的「删除」条目与「替代门禁」条目必须同批合入；不得先删后补（`R4`）。
- 各批次的反向验证输出（含替代门禁）同时回写本清单与提交说明（`A5`）。

---

## P0 build.rs 职责内精简

对应 §1.2 第三条、§7 `P0`、`A1`、`A5`。约束：**只减不增**——不改 ACL 产物（`src-tauri/gen/schemas/acl-manifests.json`）、不新增解析面或断言；`read_dir` 发现插件、`generate_handler!` 解析、`InlinedPlugin::commands()` + `try_build` 全部保留。

- [ ] P0-1 `src-tauri/build.rs`：删除 `println!("cargo:rerun-if-changed=src")` 与常量 `SRC_DIR`——`build.rs` 的唯一 `read_to_string` 读取面是 `src/feature_plugins/**`，`capabilities/` 不在 `src/` 下，全目录声明与读取面不匹配
- [ ] P0-2 `src-tauri/build.rs`：删除循环内逐文件 `rerun-if-changed={}/{}{}` ——与 `PLUGIN_DIR` 目录声明重复（Cargo 对目录声明递归扫描，新增 / 删除文件亦覆盖）
- [ ] P0-3 `src-tauri/build.rs`：合并 `Box::leak` 三段式为解析时一次 leak（`plugin_commands()` 直接返回 `&'static [&'static str]`，`acl_plugin_name()` 直接返回 `&'static str`），`COMMAND_PREFIX_TEMPLATE.replace` 改 `format!`，顺带删除不再使用的 `use std::path::Path`
- [ ] P0-4 反向验证并回写：改动前后 `src-tauri/gen/schemas/acl-manifests.json` 逐字节一致（证明 ACL 产物未变）；`touch src-tauri/src/feature_plugins/vault_plugin.rs` 后 `cargo check -p assistant-app`（cwd = `src-tauri`）仍重跑 build script（`target/debug/build/assistant-app-*/output` 时间戳前进，证明目录声明覆盖逐文件声明）
- [ ] P0-5 门禁：`cargo check -p assistant-app`（cwd = `src-tauri`）通过；`cargo test --test assembly_contract`（cwd = `src-tauri`）全绿；`cargo clippy -p assistant-app --all-targets` 零告警（`A1`）

---

## P1 删除恒真冗余

对应 §7 `P1`、`M16`、`M27`、`A1`、`A5`。

- [x] P1-1 `src/chat/core/__tests__/protocolContract.test.ts`：整文件删除（`M27`）

  > 回写 2026-11-28：全仓无引用（`grep protocolContract` 零命中）；删除前逐条核对断言对象均为本地构造字面量或 `JSON.parse(JSON.stringify(<本地字面量>))`，无第二真源。`npm run typecheck` 通过；`npm run test` 108 个文件 / 1259 用例通过（1 skipped）。

- [x] P1-2 `src-tauri/crates/assistant-vault/tests/conf_keys.rs`：整文件删除（`M16`）

  > 回写 2026-11-28：该文件 4 条用例，主体是源码文本扫描（按 `.vault_` / `pub vault_` 前缀切词）构造的「访问键 ⊆ 声明键」对账，另有 `declared.len() >= 12` 的数量魔法数断言（`R10`）。删除前确认：真源为 `assistant-vault/src/conf.rs` 的 12 个 `pub vault_*` 字段，访问方为 `src-tauri/src/cmd/vault/` 下 16 处字段访问，全部是编译期可判的静态成员访问，越界访问必被 `E0609` 拦截（见 P1-3 实测）。顺带清理 `src-tauri/src/cmd/vault/mod.rs` 中指向该测试文件的注释（改为说明目录名与配置键的区别）。`cargo check -p assistant-vault --all-targets` 通过。

- [x] P1-3 反向验证并回写（`A5`）

  > 回写 2026-11-28，两组实测：
  > ① 序列化侧：把 `assistant-protocol/src/chat/usage.rs` 的 `TokenUsageDto` 由 `rename_all = "camelCase"` 临时改为 `snake_case`，`cargo test --test protocol_contract` 立刻变红 —— `token_usage_dto_serde_default_fields` 报 `unknown field 'promptTokens'`，`chat_delta_payload_dto_round_trip` 连带失败（`ChatDeltaPayloadDto` 内嵌该 DTO），结果 11 passed / 2 failed。恢复后 13 passed / 0 failed。
  > ② 字段访问侧：`cargo check -p assistant-vault` 不适用 —— `conf_keys.rs` 守护的访问方在 `src-tauri/src/cmd/vault/`，属 `assistant-app`（`vault` 为默认特性）。故改为在 `cmd/vault/mod.rs` 把 `c.vault_cipher_algorithm` 临时写成 `c.vault_cipher_algorithms`，`cargo check -p assistant-app` 报 `error[E0609]: no field 'vault_cipher_algorithms' on type '&VaultConf'`（`src\cmd\vault\mod.rs:276:20`）。恢复后 `cargo test --test protocol_contract` 13 passed。
  > 结论：删除 `conf_keys.rs` 后的替代门禁（编译器静态成员检查）确实生效，非真空期。
- [x] P1-4 门禁（`A1`）

  > 回写 2026-11-28：`npm run typecheck` 通过；`npm run test` 108 文件全通过；`cargo test`（cwd = `src-tauri`）全绿（含 `protocol_contract` 13 passed）。`git status --porcelain` 中 `src-tauri/tests/protocol_contract.rs` 与 `src-tauri/tests/protocol_dto_roundtrip.rs` 均未出现，确认零改动。
  > 批次结论：P1 的 2 条删除（前端 1 文件 / Rust 1 文件）与 1 组替代门禁已同批合入，无真空期（`R4`）。

---

## P1b 命令真源单源化

对应 §7 `P1b`、§2.5、§S2 前置 1–3、`M1`、`M2` 残留、`M3`、`M31`、`R11`、`R12`、`A1`、`A8`、`A11`。

约束：**`src-tauri/build.rs` 零改动**（设计文档 §1.2：`build.rs` 只保留 tauri-build ACL 输入与链接 / 环境配置，纯校验与生成移出测试侧）。

- [ ] P1b-1 `src-tauri/tests/support/command_source.rs`（新增）：从 `assembly_contract.rs` 抽出注释剥离 + 括号深度配对 + 条目校验 + `#[command]` 声明扫描，供 `assembly_contract.rs` 与 `command_contract.rs` 共用（`§2.5`、`J13`、`§S2` 前置 2）
- [ ] P1b-2 `src-tauri/tests/command_contract.rs`（新增）：生成 `src/types/commands.contract.ts` 并导出分组——core 组解析 `ipc.rs`（全仓唯一命令源码解析器），插件组读 `src-tauri/gen/schemas/acl-manifests.json` 的 `allow-*` 键并复用现成的 `permission_to_command` / `acl_plugin_name`（`§S2` 前置 1、`R12`）
- [ ] P1b-3 `src-tauri/tests/assembly_contract.rs`：删除插件侧源码解析（`plugin_registry_names()` 对 `*_plugin.rs` 的 `registered_names` 扫描）；`a4` 整条删除（插件侧改读 ACL 后「已注册 ↔ 已授权」两侧同源、恒真），其跨特性重名检测移入 `command_contract.rs`；`a5` 改为「ACL 产物非空」；`a7` 收缩为命名往返向量 + `build.rs` 派生标记自检（删除注册表 ↔ ACL 对账与 `ACL_PARSER_FLOOR`）；`a6` **保留**（core `ipc.rs` ↔ 插件 ACL 不重名，其 `ipc.rs` 侧与 `command_contract.rs` 共用 `command_source.rs`）（`M3`、`M31`、`§S2` 前置 2）
- [ ] P1b-4 `src-tauri/crates/assistant-vault/tests/command_registry.rs`：`#[command]` 声明扫描并入 `command_source.rs` 并扩到 core + 每个插件组，随后删除该文件（`M31`）
- [ ] P1b-5 `src/test-utils/rustCommands.ts`：删除（`M31`）
- [ ] P1b-6 以下三个消费方改读生成物：`src/services/__tests__/commandNames.test.ts`、`src/settings/__tests__/confSlotContract.test.ts`、`src/features/__tests__/coreBoundary.test.ts`（`M1`）
- [ ] P1b-7 `package.json`：`contract:gen` 新增目标 `cargo test -p assistant-app --test command_contract`；`contract:verify` 的 diff 路径加入 `src/types/commands.contract.ts`（`§S2` 前置 3、`R11`）
- [ ] P1b-8 `scripts/contract-check.mjs`：`TARGETS` 加入 `src/types/commands.contract.ts`（`R11`）
- [ ] P1b-9 `.prettierignore`、`eslint.config.ts`：登记 `src/types/commands.contract.ts`，凑满「每生成物 5 处」；`scripts/check.mjs` 的 `CONTRACT_INPUTS` 已含 `src-tauri/`，**不登记**（`R11`）
- [ ] P1b-10 替代门禁落点：2 条派生规则向量（`generate_handler!` 解析、`#[command]` 声明）随 `command_source.rs` 保留；命名往返 1 条留在 `a7`、跨特性重名 1 条留在 `command_contract.rs`（`M2` 残留、`M31` 残留、`J13`）
- [ ] P1b-11 反向验证并回写：把 `ipc.rs` 一条命令改名、在插件文件重复注册同名命令，`command_contract.rs` 必须变红（`build.rs` 不参与内容对账，不得指望 `failed to run custom build command`）；恢复后通过（`A5`、`A8`）
- [ ] P1b-12 门禁：`npm run contract:gen` 后 `npm run contract:verify` 零 diff；手工删掉 `src/types/commands.contract.ts` 中一条命令后 `npm run contract:check` 必须失败，`npm run contract:gen` 恢复后通过（`A8`、`A11`）；`npm run typecheck`、`npm run test` 全绿；`cargo test --test assembly_contract --test command_contract`（cwd = `src-tauri`）全绿（`A1`）

---

## P2 闭集类型化

对应 §7 `P2`、§S1、`M20`、`M21`、`M22`、`A2`、`A5`、`A12`。**`M19` 已按设计文档 J15 改判保留，不在本批次**。

- [ ] P2-1 `src-tauri/tests/storage_entry_bindings.rs`（新增）、`package.json`、`scripts/contract-check.mjs`、`.prettierignore`、`eslint.config.ts`：新增由 `CoreEntry` 派生 `StorageEntryId` 的生成目标并凑满「每生成物 5 处」登记；`scripts/check.mjs` 的 `CONTRACT_INPUTS` 已含 `src-tauri/`，不登记（`§S2`、`R11`）
- [ ] P2-2 `src/settings/pages/storage/lexicon.ts`：静态条目名映射改为闭集键类型，登记函数补键校验（`M20` 前置）
- [ ] P2-3 `src/settings/pages/storage/__tests__/lexicon.test.ts`：删除 `ENTRY_KEYS` 与对应用例（`M20`）
- [ ] P2-4 `src/chat/core/toolConfig.ts`、`src/chat/tool/ToolConfigPanel.tsx`：四档选项收敛为一处闭集声明，渲染顺序由该声明派生（`M21`）
- [ ] P2-5 `src/chat/tool/ApprovalCard.tsx`：`reasonText` 的 `default` 分支补穷尽检查（`M22`）
- [ ] P2-6 `scripts/check-i18n-parity.mjs`：**零改动**——键集、占位符对称、空文案全部保留（`M19` 改判保留，`J12` / `J15`）
- [ ] P2-7 `src/chat/tool/__tests__/approvalRulesUi.test.ts`：删除四档键集用例与源码扫描用例，其余用例按 §5 保留（`M21` 残留、`M22`、§1.4）
- [ ] P2-8 反向验证并回写：逐个闭集映射删掉一个键、`ApprovalCard.tsx` 删掉一个 `case`，`npm run typecheck` 均必须报错；`src/i18n/locales/en-US/` 删掉一个叶子键后 `check-i18n-parity.mjs` 必须失败并给出缺失路径、而 `npm run typecheck` 不报错；恢复后通过（`A2`、`A5`、`A12`）
- [ ] P2-9 门禁：`npm run contract:gen` 后 `npm run contract:verify` 零 diff；`npm run typecheck` 全绿并回写耗时；`npm run i18n:index:check` 零 diff；`npm run test` 全绿（`A2`）

---

## P3 构造期与编译期前移

对应 §7 `P3`、§S3、§S4、§S6、§S9、`M2` 残留、`M8`、`M11`、`M15`、`M30`、`A3`、`A5`、`A9`。

- [ ] P3-1 `src/features/types.ts`：新增模块构造函数，在返回前完成内部引用校验（`§S4`）
- [ ] P3-2 以下模块改用构造函数：`src/features/vault/module.ts`、`src/features/timekeeper/module.ts`、`src/features/observation/module.ts`、`src/features/orchestration/module.ts`、`src/features/serial_debug/module.ts`（`§S4`）
- [ ] P3-3 `src/features/__tests__/featureModuleRefs.test.ts`：收缩为构造函数的 3 条单测（`M8`）
- [ ] P3-4 `src-tauri/src/cmd/mod.rs`：conf applier 注册改为泛型分组（`M11`）
- [ ] P3-5 `src-tauri/src/feature_plugins/vault_plugin.rs`：注册调用点同步改（`M11`）
- [ ] P3-6 `src-tauri/src/app_dirs/registry.rs`：`owner` 标签改为枚举并派生展示文本（`M15`）
- [ ] P3-7 `src-tauri/tests/assembly_contract.rs`：删除 `a8` 的分组字面量对账部分（保留漏注册对账）、删除 `b5`、删除 `registry.rs` 内联单测 `V22`（`M11`、`M30`、`M15`）
- [ ] P3-8 反向验证并回写：把关闭态某个 hook 的参数或返回类型改错，关闭态 lane 必须变红；恢复后全绿（`M30`、`A9`）
- [ ] P3-9 门禁：`cargo test`（cwd = `src-tauri`）全绿；`cargo check --no-default-features` 与 `--no-default-features --features <id>` 全 lane 全绿（`A3`、`A9`）；`npm run test` 全绿

不做项（`§S6`，`src-tauri/build.rs` 零改动）：ACL 产物的「非空 / 不重名 / 每命令都有授权」断言一律不进 `build.rs`——ACL 是 build script 自身的产物，对它断言属自我印证；命名往返与跨特性重名已由 `P1b-10` 在测试侧承接。

---

## P4 装配面单源生成

对应 §7 `P4`、§S5、§S2、`M1`、`M3`、`M4`、`M5`、`M6`、`M7`、`M26` 的 `b1`、`M32`、`M33`、`M35`、`M36`、`A4`、`A5`、`A6`。

- [ ] P4-1 `scripts/feature-manifest.mjs`：扩展为装配面生成器（复用其既有的 `features.json` 派生，不得另起解析），并凑满「每生成物 5 处」登记：`package.json` 的 `contract:gen` / `contract:verify`、`scripts/contract-check.mjs` 的 `TARGETS`、`.prettierignore`、`eslint.config.ts`；`scripts/check.mjs` 的 `CONTRACT_INPUTS` 已含 `src-tauri/`，不登记（`§S5`、`R11`）
- [ ] P4-2 `src-tauri/src/feature_mounts.rs`：改由生成器产出（`M6`、`M26` 的 `b1`）
- [ ] P4-3 `src/vite-env.d.ts`：特性开关声明改由生成器产出（`M7`）
- [ ] P4-4 `src/features/registry.ts`：条件加载分支改由生成器产出（`M7`）
- [ ] P4-5 `src-tauri/tests/assembly_contract.rs` 的 `b2`：保留为唯一「`Cargo.toml [features]` 声明集 ↔ `features.json`」门禁（逐行扫描 `[features]` 段）；`build.rs` **不加**此类断言（`M6`、`§S5`、`A13`）
- [ ] P4-6 `src-tauri/capabilities/` 下各特性权限文件：改由生成器按最小面产出（`M7`、`M35`、`M36`）
- [ ] P4-7 特性 id 契约：按 `§S5` 生成器产出前端特性 id 闭集类型（条目 id 已由 `P2-1` 承接）（`M4`、`M5`）
- [ ] P4-8 `src/settings/__tests__/confSlotContract.test.ts`：删除 `invoke`、`group`、`namespace` 对账用例（`M4`、`M5`）
- [ ] P4-9 工具 id：`src-tauri/crates/assistant-tools` 先收敛 15 处 `const TOOL_ID` 为 `ToolId` 枚举并经 `ts-rs` 导出前端类型（与 `assistant-vault --lib export_bindings` 同款模式），随后 `src/chat/tool/__tests__/approvalPresentation.test.ts` 改读导出类型并删数量魔法数；**不为工具 id 另造源码解析器**（`M33`、`R12`）
- [ ] P4-10 `src/features/__tests__/coreBoundary.test.ts`：收缩为 1 条门禁，并保留 `M34` 的调用方字面量扫描（`M7`、`M34`）
- [ ] P4-11 `src-tauri/tests/assembly_contract.rs`：删除 `b1`、`b4`、`b6`、`b7`、`b8`、`b9`、`b10`、`b12`，各留 1 条生成器自检（`M6`、`M26`、`M32`、`M35`、`M36`）
- [ ] P4-12 反向验证并回写：在 `config/features.json` 临时删一个特性，生成器必须直接报错（产物缺失 / 空集断言）；在 `Cargo.toml [features]` 删掉一个 id，`assembly_contract.rs` 的 `b2` 必须变红（`A5`、`A13`）；恢复后通过
- [ ] P4-13 门禁：`npm run contract:gen` 后 `npm run contract:verify` 零 diff；`npm run typecheck`、`npm run test` 全绿；`cargo test`（cwd = `src-tauri`）全绿；关闭态 lane 全绿（`A4`、`A6`）

---

## P5 结构型门禁换 AST 工具与逻辑下沉

对应 §7 `P5`、§S7、§S8、`M17`、`M18`、`M23`、`M24`、`M25`、`A5`、`A6`。

- [ ] P5-1 `eslint.config.ts`、`package.json`：新增依赖方向与禁 import / 禁调用规则及对应 lint 依赖（`M23`、`M24`）
- [ ] P5-2 `stylelint` 配置（新增）：CSS 颜色字面量规则（`M24`）
- [ ] P5-3 `src/chat/tool/panelStructure.ts`（新增）：面板语义判定下沉为纯函数（`M25`、`M24`）
- [ ] P5-4 `deny.toml`（新增）：依赖白名单与无特性 schema 规则（`M17`、`M18`）
- [ ] P5-5 `src/stores/agent/observation/__tests__/dependencyDirection.test.ts`、`src/features/__tests__/orchestrationBoundary.test.ts`、`src/chat/tool/__tests__/panelStructure.test.ts`、`src-tauri/crates/assistant-protocol/tests/no_internal_deps.rs`、`src-tauri/crates/assistant-config/tests/structure.rs`：删除被 lint / `cargo deny` 规则取代的用例（`M17`、`M18`、`M23`、`M24`、`M25`）
- [ ] P5-6 `src/stores/agent/observation/__tests__/dependencyDirection.test.ts`、`src-tauri/crates/assistant-config/tests/structure.rs`：各保留 1 条语义用例（§S7）
- [ ] P5-7 反向验证并回写：在 `src/stores/agent/observation/` 临时加一条反向 import、在 `src/chat/tool/` 临时写一处颜色字面量，对应 lint 必须报错；恢复后通过（`A5`）
- [ ] P5-8 门禁：`npm run lint` 零告警；`npm run test` 全绿；`cargo deny check bans`（cwd = `src-tauri`）通过（`A6`）

---

## 收口

对应 §9 `A5`、`A6`、`A7`、`A10`；在 `P1`–`P5` 全部合入后执行。

- [ ] Z-1 `docs/store/test-suite-remediation-tasklist.md`：`M27` / `M21` 的处置与 §1.4 一致，无相反口径（`A10`）
- [ ] Z-2 全仓复核：§5 判保留的条目仍以测试或纯函数校验存在；本次改动未新增 `macro_rules!` / proc-macro 与 build-dependency（`A7`）
- [ ] Z-3 关闭态产物门禁与双语对齐脚本的判定口径未放宽（`A6`）
- [ ] Z-4 各批次反向验证输出已回写本清单与提交说明（`A5`）