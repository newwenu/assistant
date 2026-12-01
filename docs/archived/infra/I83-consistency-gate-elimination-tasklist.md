# I83 — 一致性门禁消除任务清单

| 项 | 值 |
|---|---|
| 日期 | 2026-11-28 |
| 类型 | 执行台账 |
| 口径 | [I83-consistency-gate-elimination-design](./I83-consistency-gate-elimination-design.md)（冲突时以设计文档为准） |
| 规范 | [tasklist-writing-spec](../../store/tasklist-writing-spec.md) |
| 用法 | 勾选表示该条目已在当前代码基线完成；批次门禁通过后该批次才算收口，门禁未过时不得把批次标记为完成，也不得以中间态描述条目 |
| 判定 | 2026-11-29 对 `M21`–`M38` 逐条定档（依据记入设计文档头部第六次核对与 §3 / §5 / §7）：`M21` 拆为两个 locale 根、`M22` 修正为「测试恒真」、`M23` / `M24` 各保留 2 条语义、`M32` 逐条定档（b7 删 / b1·b8·b10 改造 / b4·b6·b9·b12 保留）、`M33` 基线 15 处确认；`P3-3` / `P3-6` / `P3-7` / `P4-9` / `P4-11` / `P5-6` 已同步改写 |
| 判定 | 2026-11-30 `P4` 前置裁决（依据记入设计文档头部第八次核对，验收 `A14` / `A15`）：`M33` **不用 `ts-rs`**（`TS_RS_EXPORT_DIR` 被 `.cargo/config.toml` 全局设为 `src/vault/core/contract`，`export_to` 改不了目录），改由 Rust 集成测试从 `ToolId::ALL` 渲染 `src/types/tools.contract.ts`；`M35` / `M36` **做但限缩**（只生成 3 个特性 capability，`capabilities/default.json` 不生成，`windows` 常量登记为无门禁残留）；前端两个生成物**整文件拆分**（`registry.ts` 保留手写常驻段）；登记面按生成物类型分别为 `.ts` 6 处 / `.rs` 4 处，且 `CONTRACT_INPUTS` 必须补 `config/features.json`；`contract:verify` 改称仓库实际脚本 `contract:check`；全局 `TS_RS_EXPORT_DIR` 保留不动（唯一消费者是 vault 的 48 处导出，改它零收益且引入全 vault 回归面）。`P4-1` / `P4-2` / `P4-3` / `P4-4` / `P4-6` / `P4-9` / `P4-11` / `P4-12` / `P4-13` 已同步改写 |
| 判定 | 2026-11-30 `P5` 前置定档（依据记入设计文档头部第九次核对与 §S7 / §S8 / §8 X13–X14，验收 `A16`）：ESLint 侧**零新增依赖**（**7 个 zone**（含承接 `OC1` 双向断言的 ⑥ / ⑦）全用核心 `no-restricted-imports` / `no-restricted-syntax`，不引入 `eslint-plugin-boundaries` / `dependency-cruiser`）；`stylelint` 只覆盖原 OC14 的两个目录（`src/features/orchestration/**` + `src/features/canvas/**`，实测零字面量、零清理），全仓扩围按 `X14` 不做；`P5-3` 增量只有 `toolRowKind` 一个函数（其余分类 / 分组 / 计数已纯函数化并有 12 条测试）；`P5-5` 只删 **14 条**（`dependencyDirection` 5 / `orchestrationBoundary` 5 / `panelStructure` 4），`orchestrationBoundary` 的 I58 用例与 `panelStructure` 的非 JSX 断言原样保留；`P5-7` 反向验证须 `--no-cache` 且两种 import 写法各验一次。`P5-1`～`P5-8` / `Z-1` 已同步改写。附带发现 `--color-bg-container` 全仓未定义，登记残留风险、不借 `P5` 修复 |

批次、判定编号、方案编号、风险编号与验收编号一律沿用设计文档（`P0`–`P5` / `M1`–`M38` / `S1`–`S9` / `R1`–`R12` / `A1`–`A16`）。本清单只记录「改哪个文件、做什么动作、何时算完成」。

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

- [x] P0-1 `src-tauri/build.rs`：删除 `println!("cargo:rerun-if-changed=src")` 与常量 `SRC_DIR`——`build.rs` 的唯一 `read_to_string` 读取面是 `src/feature_plugins/**`，`capabilities/` 不在 `src/` 下，全目录声明与读取面不匹配
- [x] P0-2 `src-tauri/build.rs`：删除循环内逐文件 `rerun-if-changed={}/{}{}` ——与 `PLUGIN_DIR` 目录声明重复（Cargo 对目录声明递归扫描，新增 / 删除文件亦覆盖）
- [x] P0-3 `src-tauri/build.rs`：合并 `Box::leak` 三段式为解析时一次 leak（`plugin_commands()` 直接返回 `&'static [&'static str]`，`acl_plugin_name()` 直接返回 `&'static str`），`COMMAND_PREFIX_TEMPLATE.replace` 改 `format!`，顺带删除不再使用的 `use std::path::Path`

  > 回写 2026-11-28：112 行 → 95 行。`InlinedPlugin::new().commands()` 的入参类型是 `&'static [&'static str]`，leak 本身不可消除（`build.rs` 无运行时生命周期），只把「`Vec<String>` → 逐个 leak → 整片 leak」压成「解析时逐个 leak → 整片 leak」一层。去重改用 `commands.iter().any(...)`（`Vec<&'static str>` 无法直接 `contains(&name)`，避免先 leak 再比较导致重复条目也 leak）。

- [x] P0-4 反向验证并回写：改动前后 `src-tauri/gen/schemas/acl-manifests.json` 逐字节一致（证明 ACL 产物未变）；`touch src-tauri/src/feature_plugins/vault_plugin.rs` 后 `cargo check -p assistant-app`（cwd = `src-tauri`）仍重跑 build script（`target/debug/build/assistant-app-*/output` 时间戳前进，证明目录声明覆盖逐文件声明）

  > 回写 2026-11-28，两组实测：
  > ① ACL 产物：改动前 `gen/schemas/` 5 个文件 SHA256 = `acl-manifests 6D350BF0…3B471` / `capabilities A2525D39…74215` / `desktop-schema 1F6B558F…62EA4` / `linux-schema 48B0590D…0CD0C` / `windows-schema 1F6B558F…62EA4`；`cargo check -p assistant-app` 重建后逐个比对，**5 个文件哈希完全一致**，ACL 产物零变化。
  > ② 目录声明覆盖性：`(Get-Item vault_plugin.rs).LastWriteTime = Get-Date` 后 `cargo check -p assistant-app -v`，输出含 `Compiling assistant-app`（build script 重跑），证明删除逐文件 `rerun-if-changed` 后，仅靠 `PLUGIN_DIR` 目录声明仍能捕获插件文件内容变更。
  > 注：`target/debug/build/assistant-app/<hash>/` 下存在大量历史 hash 目录，按「最新 out 时间戳」判定不适用，改用 `cargo check -v` 的 `Compiling` 行作为判据。

- [x] P0-5 门禁：`cargo check -p assistant-app`（cwd = `src-tauri`）通过；`cargo test --test assembly_contract`（cwd = `src-tauri`）全绿；`cargo clippy -p assistant-app --all-targets` 中 **`build.rs` 零告警**（`A1`）

  > 回写 2026-11-28：`cargo check -p assistant-app` 通过（10.34s）；`cargo test --test assembly_contract` 23 passed / 0 failed（含 `a4` / `a5` / `a7` 等依赖 build.rs 派生结果的用例）；`cargo clippy -p assistant-app --all-targets` 对 `build.rs` 无告警，仅余 1 条**既有**告警 `assistant-orb/src/placement.rs:74 too_many_arguments (8/7)`，属依赖 crate 历史问题、不在本批次改动范围，故本条目口径按「`build.rs` 零告警」而非「全 crate 零告警」。
  > 批次结论：P0 属职责内精简，不涉及门禁增删，无真空期（`R4` 不适用）；ACL 产物逐字节一致，`assembly_contract.rs` 23 项门禁全部仍绿。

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

- [x] P1b-1 `src-tauri/tests/support/command_source.rs`（新增）：从 `assembly_contract.rs` 抽出注释剥离 + 括号深度配对 + 条目校验 + `#[command]` 声明扫描，供 `assembly_contract.rs` 与 `command_contract.rs` 共用（`§2.5`、`J13`、`§S2` 前置 2）

  > 回写 2026-11-28：导出 `plugin_files` / `plugin_features` / `registration_bodies` / `registration_entries` / `registered_names` / `declared_in_text` / `declared_commands` / `acl_plugin_name` / `command_to_permission` / `permission_to_command`；`tests/support/mod.rs` 追加 `pub mod command_source`。`assembly_contract.rs` 与 `command_contract.rs` 均只从此模块取解析原语，无本地重复实现。
- [x] P1b-2 `src-tauri/tests/command_contract.rs`（新增）：生成 `src/types/commands.contract.ts` 并导出分组——core 组解析 `ipc.rs`（全仓唯一命令源码解析器），插件组读 `src-tauri/gen/schemas/acl-manifests.json` 的 `allow-*` 键并复用现成的 `permission_to_command` / `acl_plugin_name`（`§S2` 前置 1、`R12`）

  > 回写 2026-11-28：4 条用例（`export_commands_contract` / `core_declared_commands_are_registered` / `plugin_declared_commands_are_registered` / `declared_scanner_handles_multiline_signatures`）。生成物为 `commandGroups` 常量 + 派生类型 `CommandGroup` / `CoreCommandName` / `PluginCommandOf<F>`，用 `as const satisfies Record<string, readonly string[]>` 保字面量窄化（若写成 `Record<string, string[]>` 会退化为宽类型，前端无法从真源派生闭集）。分组覆盖 core / serial_debug / timekeeper / vault。
- [x] P1b-3 `src-tauri/tests/assembly_contract.rs`：删除插件侧源码解析（`plugin_registry_names()` 对 `*_plugin.rs` 的 `registered_names` 扫描）；`a4` 整条删除（插件侧改读 ACL 后「已注册 ↔ 已授权」两侧同源、恒真），其跨特性重名检测移入 `command_contract.rs`；`a5` 改为「ACL 产物非空」；`a7` 收缩为命名往返向量 + `build.rs` 派生标记自检（删除注册表 ↔ ACL 对账与 `ACL_PARSER_FLOOR`）；`a6` **保留**（core `ipc.rs` ↔ 插件 ACL 不重名，其 `ipc.rs` 侧与 `command_contract.rs` 共用 `command_source.rs`）（`M3`、`M31`、`§S2` 前置 2）

  > 回写 2026-11-28：本地实现 `plugin_registry_files` / `plugin_registry_names` / `registration_bodies` / `is_valid_entry` / `registration_entries` / `acl_command_names` / `permission_to_command` 全部删除，改导入 `support::command_source`。`a4` 删除、`a5` 为 `a5_acl_manifest_non_empty`、`a6` 为 `a6_registration_partition`（读 ACL 产物而非插件注册表）、`a7` 为 `a7_naming_round_trip_and_build_markers`。`cargo test --test assembly_contract` 22 passed。
- [x] P1b-4 `src-tauri/crates/assistant-vault/tests/command_registry.rs`：`#[command]` 声明扫描并入 `command_source.rs` 并扩到 core + 每个插件组，随后删除该文件（`M31`）

  > 回写 2026-11-28：`#[command]` / `#[tauri::command]` + 8 行 lookahead 的规则收进 `command_source.rs::declared_in_text`，覆盖面由「vault 前缀」扩到 core（`cmd/` + `window/`）与每个插件组；该文件已删除，`cargo check -p assistant-vault --tests` 通过。
- [x] P1b-5 `src/test-utils/rustCommands.ts`：删除（`M31`）

  > 回写 2026-11-28：第 3 套解析器（含自写注释剥离与 `handlerBody()`）删除；前端命令清单改读生成物。
- [x] P1b-6 以下三个消费方改读生成物：`src/services/__tests__/commandNames.test.ts`、`src/settings/__tests__/confSlotContract.test.ts`、`src/features/__tests__/coreBoundary.test.ts`（`M1`）

  > 回写 2026-11-28：三处 import 改为 `@/types/commands.contract`，原 `commandGroups()` / `declaredGroups()` 调用改为直接读常量；三套用例 18 passed / 1 skipped。
- [x] P1b-7 `package.json`：`contract:gen` 新增目标 `cargo test -p assistant-app --test command_contract`；`contract:verify` 的 diff 路径加入 `src/types/commands.contract.ts`（`§S2` 前置 3、`R11`）

  > 回写 2026-11-28：新增 `contract:gen:commands`，挂在 `contract:gen` 链尾；`contract:verify` 增加 `git ls-files --error-unmatch src/types/commands.contract.ts` 与对应 `git diff --exit-code` 路径。注：该文件入库前 `contract:verify` 会因未跟踪而失败，故本次等价校验用 `contract:check` 完成。
  > 口径校正 2026-11-30：仓库**不存在** `contract:verify` 脚本（`package.json` 只有 `contract:check`），上句的「`contract:verify` 路径」未实际落地；本生成物真实登记面为 5 处——`contract:gen:commands` 子命令、`contract:gen` 链、`contract-check.mjs` 的 `TARGETS`、`.prettierignore`、`eslint.config.ts`。P4 的装配面生成物因真源是 `config/features.json`（不在 `src-tauri/` 内）需额外登记 `CONTRACT_INPUTS`，共 6 处，见 `P4-1`。
- [x] P1b-8 `scripts/contract-check.mjs`：`TARGETS` 加入 `src/types/commands.contract.ts`（`R11`）

  > 回写 2026-11-28：`TARGETS` 追加后输出「5 个生成物与源码一致」。
- [x] P1b-9 `.prettierignore`、`eslint.config.ts`：登记 `src/types/commands.contract.ts`，凑满「每生成物 5 处」；`scripts/check.mjs` 的 `CONTRACT_INPUTS` 已含 `src-tauri/`，**不登记**（`R11`）

  > 回写 2026-11-28：两处 ignores 已登记，5 处齐（`package.json` 目标 + `contract:verify` 路径 + `contract-check.mjs` + `.prettierignore` + `eslint.config.ts`）。
- [x] P1b-10 替代门禁落点：2 条派生规则向量（`generate_handler!` 解析、`#[command]` 声明）随 `command_source.rs` 保留；命名往返 1 条留在 `a7`、跨特性重名 1 条留在 `command_contract.rs`（`M2` 残留、`M31` 残留、`J13`）

  > 回写 2026-11-28：`declared_scanner_handles_multiline_signatures` 用「文档注释 + 其它属性夹在多行签名前」的夹具守住 `#[command]` 漏判面；`generate_handler!` 解析向量由 `registration_bodies` 的括号深度配对承接；命名往返在 `a7`；跨组 / 组内重名在 `export_commands_contract`。
- [x] P1b-11 反向验证并回写：把 `ipc.rs` 一条命令改名、在插件文件重复注册同名命令，`command_contract.rs` 必须变红（`build.rs` 不参与内容对账，不得指望 `failed to run custom build command`）；恢复后通过（`A5`、`A8`）

  > 回写 2026-11-28，四组实测（`build.rs` 全程未参与内容对账）：
  > ① 在 `ipc.rs` 的 `generate_handler!` 重复登记 `cmd::app_quit` → `export_commands_contract` 报 `core: 同名命令会互相遮蔽: ["app_quit"]`。此步暴露一处实现缺陷：`core_command_names()` 原本 `sort()` 后 `dedup()`，把组内重名抹平（首次注入竟然全绿），已删掉 `dedup()` 并在分组循环内补 `assert_unique`。
  > ② 把 `cmd::app_quit` 改名为 `cmd::app_quit_renamed` → 编译期 `error[E0433]: cannot find __cmd__app_quit_renamed in cmd`（`generate_handler!` 宏级拦截，测试不必承担「注册了不存在的函数」这一面）。
  > ③ 从 `generate_handler!` 摘掉 `cmd::retry_capability`（声明仍在）→ `core_declared_commands_are_registered` 报 `#[command] 声明未进 generate_handler!: ["retry_capability"]`；这是编译期不报、只在运行期缺命令的真实漏面。
  > ④ 在 `command_groups()` 临时把 `app_quit` 注入插件组（模拟跨特性重名）→ `export_commands_contract` 报 `命令 app_quit 同时出现在 core 与 serial_debug 两组`。
  > 恢复后 `cargo test --test command_contract` 4 passed。
- [x] P1b-12 门禁：`npm run contract:gen` 后 `npm run contract:verify` 零 diff；手工删掉 `src/types/commands.contract.ts` 中一条命令后 `npm run contract:check` 必须失败，`npm run contract:gen` 恢复后通过（`A8`、`A11`）；`npm run typecheck`、`npm run test` 全绿；`cargo test --test assembly_contract --test command_contract`（cwd = `src-tauri`）全绿（`A1`）

  > 回写 2026-11-28：删掉生成物中 `"app_quit",` 一行 → `contract:check` 报「生成物与源码不同步：1 个文件在 contract:gen 后发生变化」（exit 1），`contract:gen` 后恢复「5 个生成物与源码一致」。
  > `npm run typecheck` 通过；`npm run test` 108 文件 / 1259 passed / 1 skipped；`cargo test`（cwd = `src-tauri`）全绿（`assembly_contract` 22、`command_contract` 4、`startup_contract` 10、`protocol_contract` 13、`protocol_dto_roundtrip` 31 等）；`cargo fmt --check` 零输出；`cargo clippy -p assistant-app --tests` 仅 `assistant-orb` 既有 `too_many_arguments` 1 条告警（非本批次改动）。
  > 文档同步：`docs/CODE-STRUCTURE.md` 的两处 `rustCommands.ts` 指向改为生成物 `src/types/commands.contract.ts`；`docs/CODE-INDEX.md` 已重生成（该文件不入库）。
  > 遗留：`docs/store/test-suite-remediation-tasklist.md:66` 仍写「`src/test-utils/rustCommands.ts`：不改」，该文件已删除，待收口 `Z-1` 一并改判。

---

## P2 闭集类型化

对应 §7 `P2`、§S1、`M20`、`M21`、`M22`、`A2`、`A5`、`A12`。**`M19` 已按设计文档 J15 改判保留，不在本批次**。

- [x] P2-1 `src-tauri/tests/storage_entry_bindings.rs`（新增）、`package.json`、`scripts/contract-check.mjs`、`.prettierignore`、`eslint.config.ts`：新增由 `MANAGED_ROOTS` 的 `key` 派生 `StorageEntryId` 的生成目标并凑满「每生成物 5 处」登记；`scripts/check.mjs` 的 `CONTRACT_INPUTS` 已含 `src-tauri/`，不登记（`§S2`、`R11`）
  > 回写 2026-11-29：生成器读 `MANAGED_ROOTS.key`（13 条 core 键）落 `src/types/storage.contract.ts`（`STORAGE_ENTRY_IDS` + `StorageEntryId`）；生成器只做派生，不重复 `validate_registry` / `registry_is_consistent` 已守的「覆盖 core 全集 / `key` 不重复 / `key == segments.join("/")`」，避免同一判据两份实现（`J5`）。5 处登记：`package.json`（`contract:gen:storage` + 链）、`scripts/contract-check.mjs` 的 `TARGETS`、`.prettierignore`、`eslint.config.ts`。
- [x] P2-2 `src/settings/pages/storage/lexicon.ts`：静态条目名映射改为闭集键类型，登记函数补键校验（`M20` 前置）
  > 回写 2026-11-29：`ENTRY_NAME_KEYS` 由 `as const` 改为 `Record<StorageEntryId, I18nPath>`，缺键 / 多键由 `tsc` 点名；4 条 `security/*`（`security.db` / `backups` / `vault` / `recovery`）迁到 `src/features/vault/module.ts` 的 `registerEntryNames` 自注册（特性条目本就不归核心持有，覆盖不缩窄）；`registerEntryNames` 追加 core 条目重复登记拦截；`src/features/__tests__/coreBoundary.test.ts` 删除随之失效的 `lexicon.ts` 豁免（死豁免会告警）。
- [x] P2-3 `src/settings/pages/storage/__tests__/lexicon.test.ts`：删除 `ENTRY_KEYS` 与对应用例（`M20`）
  > 回写 2026-11-29：删 `ENTRY_KEYS` 常量与「12 个核心条目 key 全部有本地化名称」用例（判据已被 `Record<StorageEntryId, I18nPath>` + `check-i18n.mjs --only parity` 完全包含，`J4`）；`entryNameText` 等行为用例保留。
- [x] P2-4 `src/chat/core/toolConfig.ts`、`src/chat/tool/ToolConfigPanel.tsx`、`src/settings/shared/sections/ToolAssemblySection.tsx`：四档选项收敛为一处闭集声明，渲染顺序由该声明派生（`M21`）
  > 2026-11-29 定档：文案分属**两个 locale 根**（`chat` 与 `settings` 各一套），不可合并成一个 `Record`；用 `Record<ApprovalLevelDto, { chat: {…}; settings: {…} }>` 或两张平行 `Record`，键集由 `ApprovalLevelDto` 守、path 存在由 `I18nPath` 守。消费方为 `ToolConfigPanel.tsx` 与 `ToolAssemblySection.tsx` 两处 `.map()`
  > 回写 2026-11-30：落地 `APPROVAL_OPTIONS: Record<ApprovalLevelDto, { chat: { label: I18nPath; hint: I18nPath }; settings: { label: I18nPath } }>`（`src/chat/core/toolConfig.ts`），`APPROVAL_LEVELS` 改为 `Object.keys(APPROVAL_OPTIONS) as ApprovalLevelDto[]`，手写四档数组删除；两处消费方改为读 `APPROVAL_OPTIONS[level].chat|.settings.label`，不再用模板字符串拼 locale 键。值形态取「双根平行」而非任务清单原写的 `{ label; desc }`：`chat.*` 有档位名 + 说明（`level` / `level_hint` 两个子根）、`settings.*` 只有档位名，两处措辞不同，合并会逼出冗余键或空串。路径修正：`ToolAssemblySection.tsx` 实际位于 `src/settings/shared/sections/`，不是 `src/chat/tool/`。
- [x] P2-5 `src/chat/tool/ApprovalCard.tsx`：`reasonText` 的 `default` 分支补 `never` 穷尽检查（`M22`；`tsconfig` 已开 `strict`，漏分支时 `TS2366` 已能捕获，`never` 只用于把报错定位到 switch 处）
  > 回写 2026-11-30：`default: { const exhaustive: never = reason; return exhaustive; }`。`tsconfig` 的 `strict` + `noFallthroughCasesInSwitch` 本就兜住漏分支，`never` 的作用是把报错点从「函数返回值不完整」移到 switch 末尾，反向验证时错误直接落在该行（见 `P2-8` ②）。
- [x] P2-6 `scripts/check-i18n.mjs` 的 `--only parity` 子项：**零改动**——键集、占位符对称、空文案全部保留（`M19` 改判保留，`J12` / `J15`）
  > 回写 2026-11-30：零改动确认。`P2-8` ④ 实测删掉 en-US 一个叶子键后该子项报 `en-US/ 缺少键 chat.tool.approval.level.none`（exit 1），说明键集对称仍在守。
- [x] P2-7 `src/chat/tool/__tests__/approvalRulesUi.test.ts`：删除两条——「审批四档 ↔ locale 键集」与「`reasonText` 源码 `case` 扫描」（后者属恒真）；保留 §5 的 `M21 残留`（文案值断言）与 `user_rule` 路径独立用例（`M21` 残留、`M22`、§1.4）
  > 回写 2026-11-30：删掉硬编码 `LEVELS` 常量、`reasonText` 源码 `case` 扫描用例、设置页/会话页审批档位键集齐备用例。保留文案值断言（`dangerous_only` 不再叫默认、`workspace_write` 说明含 `.env`/`.git`、`none` 保留「工具输出回读」例外、说明文案不出现工具 flag 措辞）与 `user_rule` 路径独立用例。残留的「四档逐条不含默认」循环改为遍历 `APPROVAL_LEVELS`，不再手写第二份键集。
- [x] P2-8 反向验证并回写：逐个闭集映射删掉一个键、`ApprovalCard.tsx` 删掉一个 `case`，`npm run typecheck` 均必须报错；`MANAGED_ROOTS` 临时加一条 core 条目后跑 `npm run contract:gen`，`lexicon.ts` 静态表缺键必须让 `npm run typecheck` 报错（`M20` 反向判据），恢复后 `contract:gen` 零 diff；`src/i18n/locales/en-US/` 删掉一个叶子键后 `node scripts/check-i18n.mjs --only parity` 必须失败并给出缺失路径、而 `npm run typecheck` 不报错；恢复后通过（`A2`、`A5`、`A12`）

  > 回写 2026-11-30，四组实测（每步改后即跑、跑完即恢复）：
  > ① `APPROVAL_OPTIONS` 删 `all_os_tools` → `src/chat/core/toolConfig.ts` `error TS2741: Property 'all_os_tools' is missing in type … but required in type 'Record<ApprovalLevelDto, …>'`。
  > ② `ApprovalCard.tsx` 删 `case "advisor"` → `error TS2322: Type '{ kind: "advisor"; rationale: string; }' is not assignable to type 'never'`，报错点落在 `never` 那行。
  > ③ en-US `chat.json` 删 `chat.tool.approval.level.none` → `[i18n:parity] en-US/ 缺少键 chat.tool.approval.level.none`（exit 1），`tsc` 仍 exit 0（`I18nPath` 只守 zh-CN，en-US 由 parity 守）。
  > ④ `MANAGED_ROOTS` 把 `logs` 一条改为 `key: "logs-probe"` / `segments: &["logs-probe"]` → `npm run contract:gen` 重写 `storage.contract.ts` 后 `src/settings/pages/storage/lexicon.ts` 报 `error TS2353: … 'logs' does not exist in type 'Record<StorageEntryId, …>'`（闭集键来自生成物，静态表缺键即红）。恢复源码后 `contract:gen` 把生成物写回原值、`contract:check` 报「7 个生成物与源码一致」。
  > 坑：用 `Copy-Item` 恢复 Rust 源文件会带回**原始 mtime**，cargo 判定「比指纹旧 → 未变更」而跳过重编译，测试二进制仍是变体版本，生成物写回变体值、`contract:check` 随即变红。恢复后必须 touch 一次（写当前时间）再跑 `contract:gen`，才能拿到零 diff 的结论；本次复跑已按此修正并全绿。
- [x] P2-9 门禁：`npm run contract:gen` 后 `npm run contract:check` 零 diff；`npm run typecheck` 全绿并回写耗时；`npm run i18n:index:check` 零 diff；`npm run test` 全绿（`A2`）
  > 回写 2026-11-30：`contract:gen` → `contract:check` 报「7 个生成物与源码一致（无需重新生成）」；`npm run typecheck` 全绿，热缓存 **2.4s**（`tsc -p tsconfig.json --noEmit` + `tsc -b tsconfig.node.json`）；`npm run i18n:index:check` 通过（13 域 × 2 语言）；`npm run test` 120 文件 / 1642 passed / 1 skipped；`npm run lint`（prettier + eslint `--max-warnings 0`）exit 0。脚本名修正：本仓库没有 `contract:verify`，对应命令是 `npm run contract:check`。

> **2026-11-29 裁决：`M20` 判消除，`P2-1`～`P2-3` 恢复执行**（裁决记入设计文档 §1.4 与头部第五次复核）。依据：实测 `I18nPath = DeepKeys<typeof zhCN>`（`src/i18n/index.ts:49`）已是 zh-CN 全键闭集，故 `Record<StorageEntryId, I18nPath>` 同时表达「13 条 core 键齐备」与「每个 path 在 zh-CN 存在」；en-US 存在性由保留的 `check-i18n.mjs --only parity` 键集对称覆盖（`M19`）。现状用例只遍历手写 13 项并断言 `entryNameText(key) !== key`，判据被上述两层完全包含，删除无净损失（`J4` 替代门禁完整）；4 条 `security/*` 由 `src/features/vault/module.ts:127` 运行时 `registerEntryNames` 登记、从未被该用例覆盖，闭集化不缩窄覆盖面。
>
> **撤回记录的处置**：2026-11-28 试做产物（`src-tauri/tests/storage_entry_bindings.rs`、`src/types/storage.contract.ts` 及 `package.json` / `scripts/contract-check.mjs` / `.prettierignore` / `eslint.config.ts` 四处登记）已在撤回时删除，`P2-1` 按原口径重新落地即可，**不恢复旧文件**。
>
> **措辞修正（沿用）**：`P2-1` 的派生源是 `MANAGED_ROOTS` 的 `key`（`attachments` / `tool-scratch` …，即 `StorageEntryDto.key` 的取值面），**不是** `CoreEntry::id()` 的 `E1`–`E19`——后者前端从不消费。
>
> **仍未守的面（两侧相同，非删除造成的损失）**：`key → path` 的**单射性**（两个 key 映射到同一 path）与「语义对应」（`attachments` 指向 `logs` 的 path）既不被现状用例守，也不被 `Record<StorageEntryId, I18nPath>` 守。若要守，由 `P2-2` 的登记校验顺带加一条「静态表值集合大小 == 键集合大小」的纯函数断言，本批不强制。
>
> **机制评估（撤回前已逐项核实，供复用）**：① 走既有 `protocol_bindings` 不可行——条目集合是开放集（core 13 + 特性自注册），wire 上 `key` 必须保持 `String`，且 `assistant-protocol` 零内部依赖（`M18`），不能依赖 `assistant-vault`；② 在 `assistant-protocol` 另立 core key 枚举 = 把 `MANAGED_ROOTS` 抄成第二份清单（违反 `J5`）；③ 前端手写联合类型 = 两份载体漂移，与 `M20` 现状等价；④ 保留原测试 = `M20` 未消除。故「测试侧由类型级常量派生 + 既有 `contract:gen` 链」是唯一不产生副本的机制（符合 `J6` / `R11`，且读的是编译期常量、不属于 `R12` 禁止的源码解析）。

---

## P3 构造期与编译期前移

对应 §7 `P3`、§S3、§S4、§S6、§S9、`M8`、`M11`、`M15`、`M30`、`A3`、`A5`、`A9`。

> 2026-11-30 定档（范围澄清）：§7 `P3` 行列举的「`M2` 的恒真部分（S6）」已由 `P1b-3` 整条删除 `a4` 时完成（ACL 自我印证部分随之消失），本批次在 `M2` 上无剩余动作，不重复建门禁。

- [x] P3-1 `src/features/types.ts`：新增 `defineFeatureModule()`，在返回前完成 **8 条**跨槽位引用校验，非法即 throw（`§S4`、`A3`）
  > 2026-11-30 完成：`collectRefProblems()` 实现 8 条（route/page 的 `navParent→sidebar`、`page.categoryId→categories`、`section.pageId→pages`、`field.group→confs`、`field.section→sections`、`conf.pageId→pages`、sidebar 孤儿键）；`defineFeatureModule()` 汇总问题后一次性 throw（错误消息逐条列出）。ESLint `no-restricted-syntax` 守卫落在 `eslint.config.ts` 的 `FEATURE_MODULE_GUARD`（`files: ["src/features/*/module.ts"]`，selector `TSTypeReference[typeName.name='FeatureModule']`）；反向验证：临时在 `timekeeper/module.ts` 加 `export const probeModule: FeatureModule = { id: "probe" }`，`npx eslint` 报 1 error（该消息），删除后全绿——selector 在 `@typescript-eslint` 下稳定，无需降级为形状断言
  > 2026-11-30 定档（校验项修正为 8 条，对齐现状 `checkModule()`）：① `route.navParent → sidebar`；② `page.categoryId → categories`；③ `page.navParent → sidebar`；④ `section.pageId → pages`；⑤ `field.group → confs`；⑥ `field.section → sections`；⑦ `conf.pageId → pages`；⑧ sidebar 无孤儿键（每个 key 至少被一条 route 或 page 的 `navParent` 引用）。上一轮草稿只写 6 类，漏了 ③ 与 ⑦；⑦ 在现状坏引用夹具中被实测报出（`conf group "orb" 的 pageId 指向未声明项 "ghost"`），漏实现即净损失覆盖面，违反 `J4`
  > 2026-11-30 定档（偏离 `§S4` 的 brand 建议）：**不做 branded 类型**。brand 字段在对象字面量里无法直接提供，唯一实现要走 `as unknown as`（项目规则仅允许 2 处例外）或给每个模块对象注入 symbol 字段（污染对象并抬高全部 `FeatureModule` 引用成本）。改为用 ESLint 既有 `no-restricted-syntax`（**无新增依赖**，`@typescript-eslint/parser` 已在用）禁掉 `src/features/*/module.ts` 中以对象字面量直接标注 `: FeatureModule` 的写法；若该 selector 在 `@typescript-eslint` 下不稳定，降级为 `coreBoundary.test.ts` 一条「module.ts 必须走 builder」的形状断言。偏离理由与降级路径一并记入回写
- [x] P3-2 以下模块改用 `defineFeatureModule()`：`src/features/vault/module.ts`、`src/features/timekeeper/module.ts`、`src/features/observation/module.ts`、`src/features/orchestration/module.ts`、`src/features/serial_debug/module.ts`（`§S4`）
  > 2026-11-30 完成：5 个模块全部改为 `defineFeatureModule({...})` 并去掉 `: FeatureModule` 注解；`vault` 的 `settings.fields[].group = "vault"` 与 `confs[].group = "vault"` 对账通过，`confs[].pageId` 命中 `settings.pages` 中的 vault 页；`timekeeper`/`serial_debug`（无 routes/sidebar/settings/confs）与 `observation`/`orchestration`（无 settings/confs）均按空槽位通过（`npm run test` 120 文件 1641 通过证明 import 期未抛错）
  > 2026-11-30 定档（形态差异）：`timekeeper` / `serial_debug` 只有 `tools` + `ipc`，`observation` / `orchestration` 只有 `routes` + `sidebar`，builder 必须容忍空槽位（缺省集合为空、缺省引用不校验）；`vault` 的 `settings.fields[].group = "vault"` 必须能对上 `confs[].group = "vault"`
- [x] P3-3 `src/features/__tests__/featureModuleRefs.test.ts`：收缩为构造函数的 3 条单测；`src/settings/__tests__/confSlotContract.test.ts` 删除两段被构造期覆盖的文本切片断言（`M8`、`M4` 的引用完整性部分）
  > 2026-11-30 完成：`featureModuleRefs.test.ts` 重写为 3 条（坏引用 throw 并逐条列出 6 条问题、孤儿 sidebar throw、八槽位齐备模块原样返回），不再按模块循环；`confSlotContract.test.ts` 删除「`confs:` 文本含槽位常量名」与「特性 `pageId` 在模块 `pages` 中」两段，连带删除仅它们使用的 `bracketBody` / `arrayBodyAfter` / `featureSlotExportName`；保留 `invoke ↔ commandGroups`、`group`/`namespace` 同名、内置槽位检查。验证：两文件 6 条用例通过，`npm run test` 120 文件 1641 通过 1 跳过，`npm run typecheck` 与 `npm run lint` 全绿
  > 2026-11-29 定档：现状是「按模块 `it` 循环 + 2 条」逐条扫描跨槽位引用；构造函数在返回前完成校验（违反即 throw），循环用例被构造期覆盖，删；3 条单测分别对应「坏引用 throw」「孤儿 sidebar throw」「合法模块通过」，不再按模块重复。现状只覆盖 `vault` / `observation` 两个模块，改后 5 个模块全部经构造期校验（覆盖面净增）
  > 2026-11-30 定档（`confSlotContract.test.ts` 的删除范围，对齐 `§S4` 的「M4 引用完整性部分」）：删①「`module.ts` 的 `confs:` 文本必须含槽位常量名」（`arrayBodyAfter(moduleText, "confs:")`，builder 后 `confs` 直接来自模块对象，文本切片成为第二份判据）；删②「特性 `pageId` 既非内置页面也未在模块 `pages` 中声明」（正则扫 `module.ts` 的 `pages:`，被 P3-1 规则 ⑦ 完全覆盖）。**保留**内置槽位的 `invoke`/`pageId` 检查（内置槽位不进 builder）、`group`/`namespace` 与特性同名（属 `M5`/`M7`，待 `P4` 的 `FeatureId` 类型化）、`invoke ↔ commandGroups`（`M4` 主项，已由 `P1b` 生成物承载）
- [x] P3-4 `src-tauri/src/cmd/mod.rs`：`register_conf_applier` 改为泛型 `register_conf_applier::<T: ConfGroup>(applier: ConfApplier)`，`group` 取 `T::GROUP`；core 三处注册点改 `::<AppConf>` / `::<OrbConf>` / `::<MascotConf>`（`M11`）
  > 2026-11-30 定档（`M11` 的消除边界）：加 `T: ConfGroup` bound 后，「注册了不实现 `ConfGroup` 的类型」变成编译错误，`a8` 现状的 `unknown_group`（无对应结构体的分组）方向被类型系统消除，删；`group` 直接取 `T::GROUP`，「分组字面量 ↔ `GROUP` 逐字相等」由编译器承担，删。仅剩「结构体存在但没注册」与「同一分组重复注册」两个方向仍需门禁（见 `P3-7`）
  > 2026-11-30 完成：签名改为 `pub(crate) fn register_conf_applier<T: ConfGroup>(applier: ConfApplier)`，函数体 `let group = T::GROUP;` 取代原 `group: &'static str` 入参；core 三处注册点改为 `::<AppConf>` / `::<OrbConf>` / `::<MascotConf>`，`use assistant_config::{AppConf, MascotConf, OrbConf, ConfGroup};` 补齐。`cargo check` 全绿，`cargo test` 全绿
- [x] P3-5 `src-tauri/src/feature_plugins/vault_plugin.rs`：`init()` 内的注册调用点改 `::<VaultConf>`（`M11`）
  > 2026-11-30 定档（格式约束）：`a8` 的解析器依赖 `register_conf_applier::<XxxConf>` 这一书写形态，调用点上方补一行注释说明「该格式被 `a8` 解析，勿改写为其它形态」
  > 2026-11-30 完成：改为 `register_conf_applier::<assistant_vault::conf::VaultConf>(crate::cmd::vault::apply_conf as crate::cmd::ConfApplier)`，注释已加。`P3-8` 的反向验证即在本文件关闭态 `on_setup` 上做
- [x] P3-6 `src-tauri/src/app_dirs/registry.rs`：`owner` 改为**无 `&'static str` 变体**的封闭枚举（**12 个变体**，非 13）并派生展示文本（`M15`）
  > 2026-11-30 定档（变体数修正）：`MANAGED_ROOTS` 是 13 条、但 `owner` 只有 12 个不同值——`AttachmentStore` 被 `Attachments` 与 `AttachmentsDerived` 共用。硬凑 13 变体等于把同一标签拆成两个语义相同的变体，无收益。12 变体：`AttachmentStore` / `FileToolResultStorage` / `SuperIndex` / `MascotAssets` / `DbState` / `LogPlugin` / `CrashPlugin` / `WebView2` / `AppConf` / `OrbConf` / `MascotConf` / `ToolScratchStore`；`label()` 必须与现字符串逐字一致（`LogPlugin` → `tauri-plugin-log`、`CrashPlugin` → `assistant-crash`）
  > 2026-11-30 定档（形态裁决）：**不保留 `External(&'static str)`**，也**不引入 `Feature(FeatureId)`**——后者依赖 `P4` 的 `FeatureId` 生成物，`P3` 阶段 core 里没有任何 feature owner，提前引入即空变体。`§S3` 的 `Core / Feature / External` 三形态与 2026-11-29 定档的 `P3-6` 冲突，按「更晚定档优先」取本项，冲突记入回写
  > 2026-11-30 定档（作用面）：枚举化只到 `ManagedRoot.owner`；`EntryView.owner` **保持 `&'static str`**（它同时承载分区条目，`SectionEntry.owner` 来自 `assistant-vault` crate、是开放集），`core_view` 内写 `root.owner.label()`
  > 2026-11-29 定档（已被 2026-11-30 的「无 `External` 变体」裁决取代，仅保留 V10 依据）：若保留 `Owner::External(&'static str)`，任意字符串仍可写入，`V22` 的「不得含 `assistant_vault`」「不得是 `Probe` / `Section` / `Vault` 形态」两条断言无法被类型消除，必须留 1 条。`V10` `config_entries_match_owner_conf_paths` 比对的是 `<AppConf as ConfGroup>::get_conf_path()` 独立 oracle，与 `owner` 标签无关，不受影响
  > 2026-11-30 完成：新增 `#[derive(Debug, Clone, Copy, PartialEq, Eq)] pub enum Owner` 12 变体 + `pub const fn label(self) -> &'static str`（逐变体返回原字面量，`LogPlugin` / `CrashPlugin` 保持 `tauri-plugin-log` / `assistant-crash`）；`ManagedRoot.owner` 类型改 `Owner`，13 条登记项全部替换；`cmd/storage/entries/view.rs` 的 `core_view` 改 `root.owner.label()`，wire `owner` 字段逐字不变。原为 V22 断言面准备的 `Owner::ALL` 随 `P3-7` 删除 V22 一并移除（无其它使用点）。`§S3` 的 `Core / Feature / External` 三形态冲突已按「更晚定档优先」取 12 变体封闭枚举，并已回写设计文档 `§S3` 与 `M15`
- [x] P3-7 `src-tauri/tests/assembly_contract.rs`：重写 `a8`（保留漏注册对账 + 重复注册）、删除 `b5`；`registry.rs` 内联单测 `V22` 整条删除（`M11`、`M30`、`M15`）
  > 2026-11-30 定档（`a8` 替代门禁机制，否决运行期方案）：`expected` 改为扫描 `assistant-config/src/**/*.rs` 与 `crates/*/src/**/*.rs` 中的 `impl ConfGroup for XxxConf` 提取结构体名（磁盘实测恰 4 处：`AppConf` / `OrbConf` / `MascotConf` / `VaultConf`），用既有 `collect_rs_files` 全量扫（比现状按 `*_conf.rs` 文件名过滤覆盖更全，不漏内联 impl）；`actual` 改为扫描 `cmd/mod.rs` + 各 `*_plugin.rs` 中的 `register_conf_applier::<XxxConf>`，取尖括号内最后一段标识符；断言改为「`expected ⊆ actual`（漏注册）+ `actual` 无重复」，**删掉 `unknown_group` 方向**（由 `P3-4` 的泛型 bound 消除）
  > 2026-11-30 定档（解析器收敛）：`config_conf_groups()`（读 `lib.rs` 的 `pub mod *_conf`）与 `feature_conf_groups()`（读 `crates/*/src/conf.rs`）合并进新的 `conf_structs()` 后删除——否则同一「配置组清单」存在两份解析实现（违反 `J5`）；`M12` 的 `config_conf_file_groups()`（`*_conf.rs` 模块名 ↔ `GROUP` 字面量）按「保留」原样不动
  > 2026-11-30 定档（否决运行期方案的依据）：① `conf_side_effects()` 与 `feature_mounts::mounts()` 均为 `pub(crate)`、`feature_mounts` 是私有模块，集成测试使用需扩大 crate 公开面；② 取全 `actual` 须遍历 `MOUNTS` 并调用各插件 `init()`（vault 注册在 `init()` 内），`serial_debug` / `timekeeper` 的 `init()` 副作用未验证，且注册表是 `static Mutex`、重复注册只 log 不 panic，属运行期兜底（`J2` 反模式）；③ 关闭态 lane 下 `vault` 不注册，`actual` 与 `expected` 天然不等，还须按 `cfg!(feature = …)` 过滤，复杂度显著更高
  > 2026-11-30 定档（残留风险，须写回写）：解析器依赖 `register_conf_applier::<XxxConf>` 书写格式（`rustfmt` 会规范为无空格形态，但仍需 `P3-5` 的注释约束）
  > `b5` / `V22` 删除依据：`b5`（关闭态同签名）的替代门禁是 `MOUNTS` 的 fn 指针类型（签名不符即赋值编译错误），由 `P3-8` 反向验证证明；`V22` 四条断言（不含 `::`、不含 `assistant_vault`、不含 `Probe/Section/Vault`、不等于 feature 名）在全封闭枚举下字符串无法被构造，整条删。注意 `storage_breakdown.rs` 中三条同名断言针对**分区条目**、不受影响，保留
  > 2026-11-30 完成：新增 `CONF_APPLIER_OPEN = "register_conf_applier::<"`、`CONF_GROUP_IMPL = "impl ConfGroup for "` 与 `conf_applier_types()` / `conf_structs()`；`a8` 改为「`conf_structs()` ⊆ `conf_applier_types()` + 重复注册」；删除 `config_conf_groups()` / `feature_conf_groups()` / `conf_applier_groups()`；删除 `b5_disabled_block_mirrors_enabled_signatures` 整条及其独用的 `fn_signature()` / `shorten_paths()`；删除 `registry.rs` 的 V22 整条。**连带改动**：`src/features/__tests__/coreBoundary.test.ts` 的 `FEATURE_FOOTPRINT_ALLOWLIST.vault` 中 `src-tauri/src/app_dirs/registry.rs` 一条（其 reason 为「V22 / V24 的反向断言」、markers 指向 V22 源码）随 V22 删除而失效——`registry.rs` 已无 feature 名字面量（豁免反而变成「该文件必须含 feature 名」的恒假断言），整条删除。反向验证：注释掉 `vault_plugin.rs` 的注册点 → `a8` 变红报 `存在 ConfGroup 实现但无对应 applier 注册: ["VaultConf"]`，恢复后 21 条全绿。**残留**：解析器依赖 `register_conf_applier::<XxxConf>` 书写形态（`P3-5` 注释约束承接）
- [x] P3-8 反向验证并回写：把关闭态某个 hook 的参数或返回类型改错，关闭态 lane 必须变红；恢复后全绿（`M30`、`A9`）
  > 2026-11-30 定档：须在删除 `b5` 之前完成本步（删除与替代门禁同批，`R4`）；改错的 hook 取 `on_setup`（参数含 `&StartupCtx<'_>`，改参数比改返回类型更能证明 fn 指针赋值的约束力）
  > 2026-11-30 完成：把 `vault_plugin.rs` 关闭态 `on_setup` 的参数由 `&crate::boot::StartupCtx<'_>` 改为 `&()`，`cargo check --no-default-features` 报 `mismatched types: expected fn pointer, found fn item`（`MOUNTS` 的 fn 指针赋值处），证明 `b5` 的替代门禁生效；恢复原签名后该 lane 全绿。反向验证先于 `b5` 删除完成
- [x] P3-9 门禁：`cargo test`（cwd = `src-tauri`）全绿；`cargo check --no-default-features` 与 `--no-default-features --features <id>`（`vault` / `timekeeper` / `serial_debug` 三条）全 lane 全绿（`A3`、`A9`）；`npm run test`、`npm run typecheck`、`npm run lint` 全绿
  > 2026-11-30 定档（`J9`）：不得以编译慢为由缩减 lane，三条 `--features <id>` 逐条跑
  > 2026-11-30 完成：`cargo test` 全绿（lib 240 条 + 各集成包 `assembly_contract` 21 条等全部通过）；`cargo check --no-default-features`、`--no-default-features --features vault` / `timekeeper` / `serial_debug` 四条 lane 全部 `Finished`；`npm run typecheck` / `npm run lint` / `npm run test`（120 文件 1641 通过 1 跳过）全绿。`P3` 批次全部完成

不做项（`§S6`，`src-tauri/build.rs` 零改动）：ACL 产物的「非空 / 不重名 / 每命令都有授权」断言一律不进 `build.rs`——ACL 是 build script 自身的产物，对它断言属自我印证；命名往返与跨特性重名已由 `P1b-10` 在测试侧承接。

---

## P4 装配面单源生成

对应 §7 `P4`、§S5、§S2、`M1`、`M3`、`M4`、`M5`、`M6`、`M7`、`M26` 的 `b1`、`M32`、`M33`、`M35`、`M36`、`A4`、`A5`、`A6`、`A14`、`A15`。

- [x] P4-1 `scripts/feature-manifest.mjs`：扩展为装配面生成器（复用其既有的 `features.json` 派生，不得另起解析），另加薄入口 `scripts/gen-feature-assembly.mjs` 供 `contract:gen:features` 调用。登记面**按生成物类型分别凑**（2026-11-30 实测，原文「5 处」不成立）：`.ts` 生成物 6 处——`package.json` 的 `contract:gen:features` 子命令、`package.json` 的 `contract:gen` 链、`scripts/contract-check.mjs` 的 `TARGETS`、`scripts/check.mjs` 的 `CONTRACT_INPUTS`、`.prettierignore`、`eslint.config.ts` 的 `ignores`；`.rs` 生成物 4 处（同上第 1–4 项，不参与 prettier / eslint）。**`CONTRACT_INPUTS` 必须补 `config/features.json`**——原判断「`src-tauri/` 已含即无需登记」只覆盖 `feature_mounts.rs` 一侧，改装配唯一真源不会触发契约 lane，生成物过期可静默通过。仓库**无** `contract:verify` 脚本，统一改称 `contract:check`（可选加 `package.json` 别名）（`§S5`、`R11`）
  > 2026-11-30 落地：入口只复用 `loadFeatureManifest()`（不另起解析）；`contract:gen:features` 已挂进 `contract:gen` 链；`.rs` 产物已登记 ①②③④（`.prettierignore` / `eslint.config.ts` 均整目录忽略 `src-tauri`，无需新增行）；`CONTRACT_INPUTS` 已补 `config/features.json`。`contract-check.mjs` 对缺失目标直接 `fail`，故 `.ts` / `.json` 产物（P4-3 / P4-4 / P4-6 / P4-7）的 ⑤⑥ 登记与文件本身同批提交，不提前写入 `TARGETS`
- [x] P4-2 `src-tauri/src/feature_mounts.rs`：改由生成器产出并删除手写文件；生成物保留 P3-8 的显式 fn 指针类型（`PluginFactory` / `SetupHook` / `ExitHook`），签名不符仍为编译错误；登记 4 处（`M6`、`M26` 的 `b1`）
  > 2026-11-30 落地：表项按 id 字典序产出，`MOUNTS` 顺序因此由 `serial_debug, vault, timekeeper` 变为 `serial_debug, timekeeper, vault`（setup / exit 顺序随之变化，符合 R11「特性之间不得依赖彼此的初始化顺序」）；生成结果与 `cargo fmt` 幂等（`cargo fmt --check` 零 diff）；`assembly_contract` 的 b1 / b2 / b7 与 `startup_contract` 全绿。缺 `feature_plugins/<id>_plugin.rs` 时生成代码引用不存在的路径，编译即失败（`M6` 挂载表一侧的替代）
- [x] P4-3 `src/featureFlags.generated.d.ts`：新增生成物承接 `__*_ENABLED__` 声明；`src/vite-env.d.ts` 保留手写 `__BUILD_DATE__` 与 `Window` 声明，生成文件由 `tsconfig` 的 `include: ["src"]` 自动纳入（**整文件生成，不做标记区替换**）（`M7`）
  > 2026-11-30 落地：生成器复用 `featureEnv()`（定义名与 `featureDefines()` 同源），声明按 id 字典序；`vite-env.d.ts` 只剩 `__BUILD_DATE__` + `Window`，**不加** `/// <reference path>`：`tsconfig.json` 的 `include: ["src"]` 已把生成物纳入同一 program，而 ESLint 的 `@typescript-eslint/triple-slash-reference` 会直接判红。`coreBoundary.test.ts` 两处「`vite-env.d.ts` 是否声明 `__X__`」断言改为读生成物（否则 P4-3 后必然变红），这两条在 P4-10 收缩门禁时随 M7 一并复核；已登记 `.ts` 产物 ③⑤⑥（`TARGETS` / `.prettierignore` / `eslint` ignores）
- [x] P4-4 `src/features/registry.features.generated.ts`：新增生成物承接条件加载分支；`src/features/registry.ts` 保留手写常驻段（`observation` / `orchestration` 不在 `features.json`）并调用生成函数。生成器**必须**逐条产出 `if (__X__) { const { xModule } = await import("./x/module"); modules.push(xModule); }`，**不得**产出 loader map（对象恒构造 → `import()` 无法被 define 替换 DCE → 关闭态 `feature-bundle-guard` 变红）；同批把新文件加入 `coreBoundary.test.ts` 的 `ASSEMBLY_POINTS` 白名单（`M7`）
  > 2026-11-30 落地：生成函数 `loadFeatureModules()` 按**清单顺序**（`vault → timekeeper → serial_debug`，与原手写顺序逐字一致，因为 `aggregate()` 的 `confs` / `fields` / `sections` 按插入序保留，不能像挂载表那样排序）；绑定名 `camelCase(id) + "Module"` 与原手写一致。`coreBoundary.test.ts` 三条断言改指向生成物（装配点齐备的「未消费 `__X__`」、动态 import 白名单），`ASSEMBLY_POINTS` 加白名单，否则生成物内的特性名会被「core 足迹冻结」判红。`.ts` 产物 ③⑤⑥ 已登记。`npm run check` 全绿（格式 / 类型 / 规则 / 契约 11 个生成物一致）
- [x] P4-5 `src-tauri/tests/assembly_contract.rs` 的 `b2`：保留为唯一「`Cargo.toml [features]` 声明集 ↔ `features.json`」门禁（逐行扫描 `[features]` 段）；`build.rs` **不加**此类断言（`M6`、`§S5`、`A13`）
  > 2026-11-30 核对：无需改码，现状即目标态——`b2_feature_drift` 已做「清单 / 挂载表 / 磁盘插件」三方全等 + Cargo `[features]` 子集（缺项即红），`build.rs` 只从 `feature_plugins/` 派生 ACL 与 handler，不读 `features.json`、不读 `CARGO_FEATURE_*`
- [x] P4-6 `src-tauri/capabilities/` 下的 **3 个特性权限文件**（`vault.json` / `timekeeper.json` / `serial_debug.json`）：改由生成器按最小面产出并删除手写文件；`capabilities/default.json`（33 行 core 权限面）**不生成**。`windows: ["main","orb"]` 以生成器常量承接（`tauri.conf.json` 的 `app.windows` 为 `[]`，无法派生），**登记残留风险**：该常量与 `assistant_config::constant::{WINDOW_MAIN,WINDOW_ORB}` 之间无门禁，不匹配时表现为运行时 ACL 拒绝（非静默）；不加扫 Rust 常量的门禁（`R12`、`A15`）。生成**无条件覆盖全部特性**，不按运行时开关过滤（`M7`、`M35`、`M36`）
  > 2026-11-30 落地：`renderFeatureCapabilities()` 产出 `{ $schema, identifier, description, windows, permissions: ["<acl>:default"] }`，`<acl>` 由 `id.replace(/_/g,"-")` 派生（与 `build.rs` 的 `acl_plugin_name()` 同规则）。窗口作用域**不是**单一常量：`serial_debug` 现为 `["main"]`（工具页与 `rx` 事件只在主窗口），故用「默认 `["main","orb"]` + 逐特性覆盖表」承接，生成结果与手写文件逐字一致。`description` 归一为 `Capability for the optional <id> feature`（`serial_debug` 原为「serial debug」，纯人读文本，无断言依赖）。`b10` 已覆盖「标签 ⊆ `WINDOW_SPECS`」这一层，残留风险只剩「哪个特性需要哪些窗口」的语义层（不可静态判定）。`contract-check` 的 `TARGETS` 逐个登记 3 个文件（`src-tauri` 整目录已被 prettier / eslint 忽略，无其它登记）；`contract:check` 14 个生成物一致，`assembly_contract` 21 项全绿（含 `b8` / `b10`）
- [x] P4-7 特性 id 契约：按 `§S5` 生成器产出前端特性 id 闭集类型（条目 id 已由 `P2-1` 承接）（`M4`、`M5`）
  > 2026-11-30 落地：生成器新增 `renderFeatureIdContract()` 产出 `src/types/features.contract.ts`（`FEATURE_IDS` + `FeatureId`，整文件生成、按字典序）。**取值是 ACL 插件名**（`serial_debug` → `serial-debug`）而非清单 id：唯一消费方是 `plugin:<namespace>|<command>` 拼接，Tauri 插件标识不允许下划线，`build.rs` 的 `acl_plugin_name()` 与生成器同规则；清单 id 仍用于目录 / `__*_ENABLED__` / Cargo feature，两者不可互换。消费点已接线：`ConfSlot.namespace`、`FeatureIpc.namespace`、`pluginCommand()` 形参均改 `FeatureId`。登记 `.ts` 产物 ③⑤⑥（`TARGETS` / `.prettierignore` / `eslint` ignores）；`contract:check` 现为 15 个生成物
- [x] P4-8 `src/settings/__tests__/confSlotContract.test.ts`：删除 `invoke`、`group`、`namespace` 对账用例（`M4`、`M5`）
  > 2026-11-30 落地：替代门禁是类型层——`ConfSlot.invoke` 改 `CoreCommandName | PluginCommandOf<Exclude<CommandGroup, "core">>`（新增 `PluginCommandName` 别名），`namespace` 改 `FeatureId`，`pageId` 原本就是 `SettingsPageId`。反向验证：把 `vault/conf.ts` 的 `invoke` 改成 `vault_get_conf_typo` → `tsc` 报 `TS2820` 并提示原值（改回即恢复）。故删除「内置槽位 invoke ∈ core 注册表 + pageId ∈ 页面注册表」「特性槽位 group / namespace / invoke 三方对账」两条用例；**保留**「group 内置与特性之间全局唯一」——`ConfTypeRegistry` 接口合并允许同名同类型成员，唯一性仍无静态载体。连带修正 `snapshotInvariants.test.ts` 两处虚构命令名（`get_vault_conf` / `get_vault_conf_alt` → `vault_get_conf` / `vault_sync`），否则新类型必然报错
- [x] P4-9 工具 id：`src-tauri/crates/assistant-tools` 先收敛 15 处 `const TOOL_ID` 为 `ToolId` 枚举 + `ToolId::ALL`，各工具取 `ToolId::X.as_str()`；新增 `src-tauri/crates/assistant-tools/tests/tool_id_bindings.rs` 从 `ToolId::ALL` 渲染 `src/types/tools.contract.ts`（**不用 `ts-rs`**：`TS_RS_EXPORT_DIR` 被 `.cargo/config.toml` 全局设为 `src/vault/core/contract`，`export_to` 只决定该目录下文件名，照写会把工具契约落进 vault 目录；渲染式与 `storage_entry_bindings.rs` 同款，但**放在真源所在 crate 的 tests 下**：只为 15 条常量生成，不必拖上 `assistant-app` 的整条装配面）；随后 `src/chat/tool/__tests__/approvalPresentation.test.ts` 改读导出类型并删数量魔法数；**不为工具 id 另造源码解析器**（`M33`、`R12`）
  > 2026-11-29 核对基线：`assistant-tools/src` 共 15 个 `const TOOL_ID: &str`；`TOOL_PROFILES` 与 `TOOLBOX_ONLY_IDS` 取差集后 `agentTools.size === 14`。枚举落地后 `TOOL_PROFILES` 键类型改 `Record<ToolId, …>`，魔法数 14 删除，仅留 1 条差集语义断言
  > 2026-11-30 前置核对：`src-tauri/crates/assistant-tools/Cargo.toml` 无 `ts-rs` 依赖（引入它等于为 1 个生成物新增依赖），且全局导出目录指向 vault，故改用集成测试渲染；`ToolId::ALL` 是编译期真源，强于现有 A13b 的单行正则
  > 2026-11-30 连带判定：**`TS_RS_EXPORT_DIR` 保留不动**。它唯一服务 `assistant-vault` 的 48 处导出，其余 crate 全走测试侧渲染，`assistant-protocol` 还明令禁止 `#[ts(export)]`；改成 `src` 要同步改写 48 处 `export_to`（零收益、全 vault 回归），改写成 `../../../types/...` 则把全局目录换成每处手写 `..` 层数（落错位置无门禁可查）。故本切片不触碰 `.cargo/config.toml`
  > 回写 2026-11-30：`ToolId` 落在 `crates/assistant-tools/src/contract/tool_id.rs`（15 变体 + `ALL` + `as_str()` + `ordinal()`，`Display` 实现供 `to_string()` 使用）；15 个工具文件的 `const TOOL_ID` 全部删除，`Tool::id()` 改 `ToolId::X.as_str()`，另 3 处函数体内引用（`ask_user` 的 `tool_call_id` 兜底、`mkdir` 的 `verb_code`）改 `ToolId::X.to_string()`，全 crate 已无 `TOOL_ID` 残留。生成器按「真源同包」原则放 `crates/assistant-tools/tests/tool_id_bindings.rs`（生成物相对路径 `../../../src/types/tools.contract.ts`），不拖 `assistant-app` 装配面；`ALL` 完整性自检用 `ordinal()` 覆盖数组 + id 去重，`variant_index` 穷举 `match` 移进枚举本体（新增变体漏改即编译失败）。登记面：`package.json` 的 `contract:gen:rust` 把 `--test tool_id_bindings` 挂在 `-p assistant-tools` 下、另加 `contract:gen:tools`、`contract-check.mjs` 的 `TARGETS`、`.prettierignore`、`eslint.config.ts`。前端 `TOOL_PROFILES` 改 `Record<AgentToolId, …>`（`AgentToolId = Exclude<ToolId, "fs_link">`），`TOOLBOX_ONLY_IDS` 改 `ReadonlySet<ToolId>`；A13b 删 `rustToolIds()` 正则扫描与魔法数 14，改读生成物 `TOOL_IDS`。验证：`contract:check` 报「8 个生成物与源码一致」、`typecheck` / `lint` / `format:check` 全绿、`approvalPresentation.test.ts` 26 passed、`cargo test -p assistant-tools` 全绿、`cargo fmt --check` 通过
- [x] P4-10 `src/features/__tests__/coreBoundary.test.ts`：收缩为 1 条门禁，并保留 `M34` 的调用方字面量扫描（`M7`、`M34`）
  > 2026-11-30 落地：9 条用例 → 5 条。**删**（随生成物失去载体）：清单 schema v2（`feature-manifest.mjs` 加载时即抛错）、装配点齐备（`contract:check` 快照比对）、装配点双向一致（同上）、足迹冻结与 `FEATURE_FOOTPRINT_ALLOWLIST` / `FEATURE_ALIASES` / `FEATURE_PROBE_PREFIX` 三张表闭包（core 已不再点名特性，豁免表整表删除）。**留**：①「每个清单特性都进入生成链」——`FEATURE_IDS` ↔ 清单派生全等 + registry 守卫 / 动态 import / `__X__` 声明 / `MOUNTS` id / capability 文件与 `<acl>:default` 五项逐特性覆盖（即 M7 收缩后的唯一装配一致性门禁，同时承接 `M26` b1 的「挂载表无 `cfg`」与 `M35` b8 的「文件存在 + 权限含自身默认段」）；② `M34` 调用方字面量；③ 特性契约不回流主契约；④ CI lane 覆盖（J9 硬约束）；⑤ 关闭态字符串探针。`FEATURE_PROBE_PREFIX` 保留（关闭态探针仍按工具型 `tools` 前缀分流），`aclPluginName()` 在测试内复刻以断言 capability 权限前缀
  > **残留风险（登记不造门禁）**：b8 原第三条「`capabilities/default.json` 不得授予特性权限」未迁移——按 §S5 判定属「生成器从不写 `default.json`，结构上不可能」，但该文件仍是手写、人工编辑可写入特性权限，届时无门禁捕获。若日后要守，只需在 ① 的循环内加一行反向断言（`default.json` 不含 `<acl>:default`），不新增载体
- [x] P4-11 `src-tauri/tests/assembly_contract.rs`：**逐条定档（2026-11-29）**——删除 `b7`（`MOUNTS` 出现次数属生成内容的数量魔法数，`R10`）；`b1`、`b8`、`b10` 收缩为 1 条生成器自检（`M26`、`M35`、`M36`；`b8` 原 9 条断言——3 特性 × 3 条——在 P4-6 限缩后收敛为 1 条）；`b4`（cfg 预算与一对互斥块）、`b6`（`cmd/mod.rs` 无 `cfg`）、`b9`（每插件单 handler 块）、`b12`（插件命令前缀）**保留**——四者读的是手写源文件（`crates/*_plugin.rs`、`cmd/mod.rs`），生成器不覆盖，删掉即失去判据（`b12` 属权限面边界，`M32`）
  > 2026-11-30 落地：21 条 → 18 条。`b1` / `b8` / `b10` 合并为 `b8_generated_assembly_is_minimal`（单循环、一次遍历全部特性），`b7` 整条删除，`MOUNT_TABLE_TYPE` / `MOUNT_ACCESSOR` 两个只服务 `b7` 的常量同步删除（`MOUNT_ID_MARKER` 仍被 `b2` 的挂载表解析使用，保留）。**删**：`b7` 的 `MOUNTS` 计数 2、`b8` 的 `identifier == 清单 id`（生成器由 id 直接写入、与文件名同源，属形状冗余）、`b10` 的「`default.json` 不得授予特性权限」（§S5 判定为「生成器从不写 `default.json`，结构上不可能」，已在 P4-10 登记为残留风险）。**留**：挂载表无 `cfg`、能力文件存在、权限含自身 `<acl>:default`、权限项 ⊆ 自身插件前缀、窗口标签 ⊆ `WINDOW_SPECS`（后者是唯一跨语言不可派生项，读 `assistant_config::window_spec::WINDOW_SPECS` 常量本体，非扫源码）
  > **保留依据（反直觉但成立）**：`contract:check` 是**快照**比对，只保证「产物 == 生成器输出」，不保证「生成器输出正确」——生成器自身回归时两侧会同步变化、检查照过。故语义断言（存在 / 默认段 / 前缀 / 窗口）必须留在测试侧；被删掉的只有形状与数量断言
  > 验证：`cargo test --test assembly_contract` 18 passed 0 failed、`cargo fmt --check` 零 diff、无 `dead_code` 告警
- [x] P4-12 反向验证并回写（四条，对应 `A14` / `A15`）：① 在 `config/features.json` 临时删一个特性 → 生成器必须直接报错（产物缺失 / 空集断言），不得静默产出残缺文件；② 在 `ToolId::ALL` 漏掉一个工具 → `tools.contract.ts` 少一条 → `Record<ToolId, …>` 的 `tsc` 报缺键；③ 把 `registry.features.generated.ts` 的生成模板临时改成 loader map → 关闭态 `npm run build` 的 `feature-bundle-guard` 变红；④ 把特性 capability 的 `permissions` 改成非自身插件前缀 → `cargo build` 失败（`tauri-build` ACL 校验）；另在 `Cargo.toml [features]` 删掉一个 id → `b2` 变红（`A5`、`A13`）；全部恢复后通过
  > 2026-11-30 实测（五条全部按预期变红，恢复后全绿）：
  > ① **生成器不报错**——`gen-feature-assembly.mjs` 只按清单遍历、不做「清单 ↔ 磁盘」对账，删掉 `timekeeper` 后静默产出 2 特性生成物并残留旧 `capabilities/timekeeper.json`。**兜住的是下游两道**：`b2_feature_drift` 立即报「`src/feature_plugins/*_plugin.rs` 的 id ≠ 清单」（磁盘插件仍在），`contract:check` 报「4 个文件在 `contract:gen` 后发生变化」。→ 本条**证伪了任务书的原假设**，实际口径改为「生成器静默，靠 `b2` + `contract:check` 兜住」；生成器内加清单/磁盘对账等于新建第二份真源校验，按 J1 不做
  > ② `ToolId::ALL` 删 `Write`（15 → 14）→ `tool_id_bindings` 自身完整性自检先红（「`ToolId::ALL` 漏登记变体」，`ordinal()` 覆盖数组兜住，生成物未被写坏）；改由「生成物多一条 `probe`」验证前端消费面：`tsc` 报 `TS2741 Property 'probe' is missing … required in type 'Record<AgentToolId, …>'`（`tables.ts:1914`）
  > ③ 模板改 loader map → 关闭态 `vite build` 失败，`feature-bundle-guard` 点名 26 处特性模块（vault 5 / timekeeper 11 / serial_debug 10），exit=1
  > ④ `capabilities/vault.json` 的 `permissions` 改 `vaultt:default` → `tauri-build` 报 `Permission vaultt:default not found (did you mean "vault:default"?)`，`cargo check -p assistant-app` exit=101
  > ⑤ `Cargo.toml [features]` 删 `timekeeper` → `b2_feature_drift` 报「`Cargo.toml [features]` 缺少清单声明的 timekeeper」，`b2_manifest_schema_and_implicit_features` 同红（2 failed / 16 passed）
  > **副作用已修**：实验用 `Edit` 工具回改 `Cargo.toml` 时文件尾换行被吞，`git diff` 显示 `\ No newline at end of file`；已补回，现 `Cargo.toml` 与 HEAD 零 diff。`contract:check` 在恢复后**首跑**报「1 个文件不同步」（即被实验改过的生成物被重新写回），二跑起稳定——属实验残留而非门禁抖动
- [x] P4-13 门禁：`npm run contract:gen` 后 `npm run contract:check` 零 diff；`npm run typecheck`、`npm run test` 全绿；`cargo test`（cwd = `src-tauri`）全绿；关闭态 lane 全绿（`A4`、`A6`）
  > 2026-11-30 落地：`npm run check` 8 项全 ok（格式 / 类型 / 规则 / 吞没 / 命令层薄 / 注册表 / 设置注册表 / 文案）+ 契约「15 个生成物与源码一致」；`npm run test` 120 文件 1632 passed / 1 skipped；`cargo test`（cwd = `src-tauri`）全绿（含 `assembly_contract` 18 passed）；关闭态 lane `VAULT_ENABLED=0 TIMEKEEPER_ENABLED=0 SERIAL_DEBUG_ENABLED=0 npm run build` exit=0、`feature-bundle-guard` 未触发，三个特性探针 `assert-feature-absent` 均「无泄漏」（vault 21 条 / timekeeper 18 条 / serial_debug 53 条，均以 `--prefix tools` 或默认 `settings` 命中非空探针集）

---

## P5 结构型门禁换 AST 工具与逻辑下沉

对应 §7 `P5`、§S7、§S8、`M17`、`M18`、`M23`、`M24`、`M25`、`A5`、`A6`、`A16`。

**2026-11-30 九次核对 / 十次复核定档**（逐条实测后写入各条目的 `>` 注）：ESLint 侧零新增依赖（不引入 boundaries / dependency-cruiser / import-x，§8 X13）；`stylelint` 只覆盖原 OC14 的两个目录（§8 X14）；`P5-3` 增量只有 `toolRowKind` 一个函数；`P5-5` 只删 **14 条**（`dependencyDirection` 5 / `orchestrationBoundary` 5 / `panelStructure` 4），`orchestrationBoundary` 的 I58 用例与 `panelStructure` 的非 JSX 断言原样保留。附带发现 `--color-bg-container` 全仓未定义（`ApprovalCard` 两处无回退值故实际透明）**登记残留风险、不借 P5 修复**。

- [x] P5-1 `eslint.config.ts`：新增 **7 个**依赖方向 zone 与禁 import / 禁调用规则；**ESLint 侧零新增依赖**（只用核心 `no-restricted-imports` / `no-restricted-syntax`，不引入 `eslint-plugin-boundaries` / `dependency-cruiser`，见设计 §S7「M23 的工具选型」与 §8 X13）（`M23`、`M24`）
  > 2026-11-30 定档（十次核对）：7 个 zone 一律用单条配置对象的 `files` + `ignores` + `patterns(regex)` 表达。`patterns` 用 **`regex` 段边界写法**（`(^|/)<dir>(/|$)`），一条模式同时覆盖别名与任意深度相对写法；不用 `group`（gitignore 整串锚定、需逐层枚举）。每个 zone 的对象级 `ignores` 都要带 `"**/__tests__/**"`（对象内 `ignores` 只过滤该对象、不影响其它配置块；旧测试 `sourceFilesOf` 本就跳过 `__tests__`，口径不变），① 另带组合层例外——
  > ① 控制路径禁 import 观测：`files: ["src/services/stream/**", "src/services/chat/chatStreamEvents.ts", "src/stores/chat/**"]`，`ignores: ["**/__tests__/**", "src/stores/chat/chatStorePorts.ts"]`，`regex: "(^|/)agent/observation(/|$)"`（旧测试只列 11 个文件，改后按目录收口、新增文件自动纳入；实测 `src/stores/chat/` 其余文件零观测 import、`src/services/chat/chatLifecycleEvents.ts` 只 import `chatStore`，故不会误报）；
  > ② 观测禁 import 控制 / React / 渲染 / i18n：`files: ["src/stores/agent/observation/**"]`，`ignores: ["**/__tests__/**"]`，`regex: "(^|/)(stores/chat|services/stream|services/chat|features)(/|$)"`、`regex: "^(react|react-dom|antd)(/|$)"`、`regex: "(^|/)i18n(/|$)"`（`reducer.ts` 的 `@/services/system/logger` 不在禁列，实测零命中；`^(react|…)(/|$)` 不误伤 `react-i18next`，比旧测试 `includes("react")` 更准）；
  > ③ 组合层禁 import 投影 / 调度：`files: ["src/stores/chat/chatStorePorts.ts"]`，`regex: "(^|/)observation/(projections|schedule)(/|$)"`（`../agent/observation/store` 的接线保留，见 P5-6）；
  > ④ 观测页面禁直连传输层：`files: ["src/features/observation/**"]`，`ignores: ["**/__tests__/**"]`，`regex: "^@tauri-apps/api/(event|core)(/|$)"`、`regex: "(^|/)services/stream/transport(/|$)"`（页面 import `@/stores/chat/chatStore` 属合法，不在禁列）；
  > ⑤ 投影禁读 store / schedule：`files: ["src/stores/agent/observation/projections/**"]`，`regex: "(^|/)(store|schedule)(/|$)"`（`stores` / `chatStore` 段名不同，不误伤；实测投影只 import `../types` / `../reducer` / `../template` 与 `types/protocol.contract`，零误报）；
  > ⑥ 编排禁 import 观测内容层与画布示例表（承接原 `OC1` 正向）：`files: ["src/features/orchestration/**"]`，`ignores: ["**/__tests__/**"]`，`regex: "(^|/)features/observation(/|$)"`、`regex: "(^|/)presets/(cardKinds|builtinAgentPreset|phaseAggregate|stagePhases)"`（实测编排只 import `../canvas/presets/metrics` 与 `./cardKinds`，均不被命中）；
  > ⑦ 画布禁 import 编排（承接原 `OC1` 反向 / example table）：`files: ["src/features/canvas/**"]`，`ignores: ["**/__tests__/**"]`，`regex: "(^|/)features/orchestration(/|$)"`。
  > 旧测试的缺口（替换后只会变强、不会丢覆盖）：`importsOf` 只认 `/from\s+["']…["']/`，`export … from`、副作用 `import "…"`、`import("…")` 都不扫；`includes` 子串对相对写法是否命中取决于深度（`../../chat/chatStore` 不含 `stores/chat` 故漏判）。核心规则监听 `ImportDeclaration` / `ExportNamedDeclaration` / `ExportAllDeclaration`，`export … from` 与副作用 `import "…"` 由替换自动补齐；具体 regex 在实现时按「新增规则后 `npm run lint` 零告警」校准（当前 zone 内代码应零命中）。
  > `no-restricted-syntax` 仅作「禁调用」双保险（相关调用都已被 import 禁令蕴含），不另立语义。
  > **2026-11-30 落地（补做）**：7 个 zone 全部写入 `eslint.config.ts`，用工厂函数 `dependencyDirectionZone(files, ignores, patterns, message, callBans?)` 统一产出，`patterns` 为纯 regex 字符串数组、每个 zone 只带一句说明（初版按「一条规则一个对象 + 一句完整说明」写，文件 162 → 304 行、+91%，过重；改为紧凑式后 162 → 261 行、+99，见下）。抽 `TESTS = ["**/__tests__/**"]` / `CONTROL_PATH_FILES` / `OBSERVATION_PATTERNS` 三个常量复用。按条目 `>` 注的 regex 逐条校准，`eslint . --no-cache --max-warnings 0` 与 `tsc --noEmit` 均 exit 0（zone 内既有代码零命中，与定档预期一致）。
  > **实测修复一处覆盖漏洞（定档未预见）**：ESLint 对**同名规则**是「后者整体替换前者」而非合并，`src/stores/agent/observation/projections/**` 同时命中 zone ② 与 zone ⑤，若 zone ⑤ 只写自己的 `(^|/)(store|schedule)(/|$)`，会把 zone ② 的 `features` / `react` / `i18n` 三条禁令**整段顶掉**（探针实测：`projections/` 内 `import "react"` 在初版配置下**不报错**）。已改为 zone ⑤ 的 patterns 写成 `[...OBSERVATION_PATTERNS, "(^|/)(store|schedule)(/|$)"]`，即显式叠加 ② 的全部模式；修复后同一探针正确报 `no-restricted-imports`。
  > **P5-7 第 ③ 项补验（两种写法各一次）**：临时探针共 7 条 import 全部命中 —— `observation/probe-temp.ts` 的 `../../chat/chatStore`（相对）与 `@/stores/chat/chatStore`（别名）、`react`；`observation/projections/probe-temp.ts` 的 `../store`、`react`；`canvas/probe-temp.ts` 的 `@/features/orchestration/...`、`@/features/observation/...`。删除探针后全仓 `eslint . --no-cache` 复检 exit 0，无残留。
  > **残留风险（登记）**：① 别名 / 目录改名后 regex 不自动跟随（`@/` 是仓库唯一别名，见 `tsconfig.json` 的 `paths` 与 `vite.config.ts` 的 `alias`；新增第二个别名时须成对维护）；② `import("…")` 核心规则不监听，与旧测试同为漏、口径不变；③ 两条禁调用（`useObservationStore`、`invoke|listen`）按**函数名**匹配，理论上会误伤同名局部函数，当前零命中；语义上已被 import 禁令蕴含，若日后出现误报，删这两条即可、不影响门禁有效性。
- [x] P5-2 `stylelint.config.mjs`（新增）+ `package.json` + `scripts/check.mjs`：CSS 颜色字面量规则，**只覆盖原门禁的两个目录** `src/features/orchestration/**` + `src/features/canvas/**`（`M24`）
  > 2026-11-30 落地：`stylelint.config.mjs` 根 `rules: {}` + `overrides` 限定两个目录与 `color-no-hex` / `function-disallowed-list`；`package.json` 增 `stylelint` / `stylelint:fix` 脚本、`format` / `format:check` 的 files 加 `stylelint.config.mjs`；`scripts/check.mjs` PHASE1 在格式之后插入「样式」步（检查 + `--fix`）。反向验证：`src/features/orchestration/probe-temp.css` 写 `#ff0000` / `rgba(...)` 报 2 条、删除后零告警。**未加 `ignoreProperties: ["/^--/"]`**——两个目录零颜色字面量，无需豁免，先保持规则面最小；若日后出现 token 定义再补。
  > 附：`eslint .` 会把根目录 `stylelint.config.mjs` 当项目文件报「not found by the project service」，已在 `eslint.config.ts` 的 `ignores` 加入该文件名（格式化仍由 prettier 负责），避免 lint 与样式配置互相干扰。
  > 2026-11-30 定档（九次核对）：规则 `color-no-hex` + `function-disallowed-list: ["rgb","rgba","hsl","hsla"]`，`ignoreProperties: ["/^--/"]`（自定义属性即 token 定义，不属字面量）。实测这两个目录**零颜色字面量**，故零清理、**不设豁免名单**；扩到全 `src/**/*.css` 会命中 162 处（73 处 token 定义、21 处 `var(--x, #fallback)` 回退值、15 处裸值），属 CSS 重构而非门禁消除，按 §8 X14 不做。
  > 接入面三处，缺一即「`npm run check` 全绿」不含 stylelint：① `package.json` 新增 `stylelint` devDep 与脚本；② `scripts/check.mjs` 的 PHASE1 增一步（含 `--fix`）；③ prettier 的 files 列表加入 `stylelint.config.mjs`。**只新增 `stylelint` 一个 devDep**（不装 `stylelint-config-standard`，避免引入未审查的规则集）
- [x] P5-3 `src/chat/tool/panelStructure.ts`（新增）：面板语义判定下沉为纯函数（`M25`、`M24`）
  > 2026-11-30 落地：新增 `panelStructure.ts`，导出 `toolRowOf(tool)` → `{ kind: "companion", baseId } | { kind: "meta" } | { kind: "tool" }` 与便捷谓词 `toolRowKind(tool)`；`ToolConfigPanel.tsx` / `ToolAssemblySection.tsx` 的分支条件改为 `row.kind === "companion"` / `row.kind === "meta"`，不再各自 `import isMetaTool`，两个面板判定口径由同一函数承担。`tsc` 与 `npm run lint` 全绿。
  > 2026-11-30 定档（九次核对）：M25 的增量实为 **1 个函数**——`isCompanionTool` / `isMetaTool` / `isSelectableTool` / `groupToolUnits` / `countEnabledSelectableTools` / `stripCompanionIds` 已在 `src/chat/core/toolConfig.ts` 纯函数化，`toolConfig.test.ts` 已有 12 条纯函数测试；故只新增 `toolRowKind(tool): "companion" | "meta" | "tool"`（+ 需要时 `toolRowControls(tool)` 返回控件清单），`ToolConfigPanel.tsx` 与 `ToolAssemblySection.tsx` 改为消费该函数、只做映射。
  > **不转纯函数**：`OC10`（编排卡片「`<button>` 恰好 1 个」）属 I58 门禁、对象是 `src/features/orchestration` 的卡片而非工具面板，转纯函数需另抽 `cardControls`（超出本切片、收益为负），按 J12 保留原样。
- [x] P5-4 `src-tauri/crates/assistant-protocol/tests/no_internal_deps.rs`：`g2` 依赖白名单改读 `cargo metadata --no-deps -p assistant-protocol` 的 `dependencies[]`（`name` / `rename` / `kind`），删除手写 `Cargo.toml` 段落解析（现实现漏 `[dependencies.foo]` 表形式与重命名依赖）；`g1`（零内部 crate 路径）/ `g4`（不导出 TS）保留。**`deny.toml` 不引入**（`cargo-deny` 的 `bans` 无 per-package 作用域，见设计 §S7 / §8 X12）；`structure.rs`（M17）不动（无工具可替代，留 1 条）（`M17`、`M18`）
  > 2026-11-30 落地：`g2` 改为 `cargo metadata --no-deps --format-version 1`（`cargo metadata` 无 `-p` 参数，实测报 `unexpected argument '-p'`，故去掉；`--no-deps` 只列 workspace 成员、不拉依赖图，再按 `packages[].name == "assistant-protocol"` 取本 crate），按 `dependencies[].name` 比白名单、`rename` 显示调用方写法、`kind` 标注 normal/dev/build；保留非空自检。反向验证（表形式 + 重命名）：临时加 `[dependencies.renamed_i18n]` + `package = "assistant-i18n"`，`g2` 报 `[normal] renamed_i18n (package = assistant-i18n)`；恢复后 3 条全绿、`Cargo.lock` 已还原。
  > 附带修正 `g1` 的既有假阳性：旧实现按子串找 `assistant_` 会把字段名 `assistant_message_id`（`src/orchestration.rs` 2 处）误判成 crate 路径。改为「命中项须紧跟 `::`，或该行是 `use` / `pub use` / `extern crate` 语句」，并对标识符做左右边界校验；`assistant_protocol` 自身仍豁免。修正后 `g1` 通过且对真实路径（`use assistant_x::...`、`assistant_x::foo()`）零漏报。
  > 2026-11-30 定档（九次核对）：cwd 取 `env!("CARGO_MANIFEST_DIR")`、cargo 二进制取 `std::env::var("CARGO")`（遵守「不用 `--manifest-path`」规则）；`serde_json` 已是 `assistant-protocol` 的**普通依赖**，测试内可直接用，零新增依赖。白名单按 `dependencies[].name`（真实包名）比对，`rename` 仅用于报错时显示调用方写法；`kind` 口径与现状对齐（`null`(normal) / `dev` / `build` 全部纳入检查）。`g2` 保留「非空自检」（`dependencies[]` 为空即 panic，防解析口径漂移，`R6`）
- [x] P5-5 删除被 lint / `cargo metadata` 规则取代的用例：`src/stores/agent/observation/__tests__/dependencyDirection.test.ts` 删 5、`src/features/__tests__/orchestrationBoundary.test.ts` 删 5、`src/chat/tool/__tests__/panelStructure.test.ts` 删 4；`no_internal_deps.rs` 的 `g2` 手写解析随 P5-4 删除；`structure.rs` **不动**（`M17`、`M18`、`M23`、`M24`、`M25`）
  > 2026-11-30 落地：三个文件 `it` 数 7 → 2、20 → 15、12 → 8，合计删 14、与定档一致；`npm run test` 从 1632 passed 降到 1618 passed（-14，无其它波动）。同时清掉随删除失效的辅助常量与函数（`orchestrationBoundary` 的 `FORBIDDEN_IMPORTS` / `FORBIDDEN_CALLS` / `COLOR_LITERAL` / `importsOf` / `ORCH_CSS`），`panelStructure` 的 `slice` 仍被设置页元工具用例使用故保留。
  > 附：`panelStructure` 保留的设置页元工具用例原锚点 `if (isMetaTool(tool)) {` 因 P5-3 改写为 `if (row.kind === "meta") {`，已同步把切片起点改成新写法（断言内容不变），否则会因「缺少片段起点」失败。
  > 2026-11-30 定档（九次核对，共 **14 条**，逐条映射；各文件 `it` 基数为 7 / 20 / 12）：
  > `dependencyDirection` 删 5——① 控制路径不 import 观测（交 lint ①）、② 编排骨架只声明结构型端口（含「不 import 观测实现」半边，交 lint ①；类型声明存在性断言按 P5-6 口径随删）、③ 观测扫描非空自检（随扫描消失）、④ 观测不 import 控制 / React / 渲染（交 lint ②）、⑤ 页面不直连传输层（交 lint ④）。**保留 2 条**：⑥ 组合层正向接线（改写为只断言「**必须** import observation / store」，禁 projections / schedule 半边交 lint ③）、⑦ 三投影互不引用（改写为只断言同目录互斥，读 store / schedule 半边交 lint ⑤）。
  > `orchestrationBoundary` 删 5——OC1 的 4 条（#69 扫描非空、#76 import、#87 调用、#95 example table；#76 / #87 交 lint ⑥、#95 交 lint ⑦、#69 随扫描消失）+ OC14 的 1 条（#223 CSS 颜色字面量，交 stylelint）。**其余 15 条原样保留**（= M24 留 2 + I58 留 13）：OC12 的 5 条中 #106 / #112 是 M24 载体（`detail` / `frame` 语义、JSX 守卫，按 P5-6 留），#121 / #127 / #131 属 I58（run 带几何、dashed frame 条件、三处增量样式存在）；OC10 的 1 条（卡片零控件）、UI8 的 4 条（run 命令字面量；其中「画布零编排 import」一条的 import 半边与 lint ⑦ 重叠，但 run 命令字面量断言 lint 不可表达，整条保留）、UI10 的 4 条（事件名清单与唯一订阅入口）、OC14 的 #228（`tone` 传 token，TSX，stylelint 管不到）属 I58，删掉即纯损失；**禁止整文件删除**（20 条 → 15 条）。
  > `panelStructure` 删 4 条 JSX 切片——#54 折单元（`groupToolUnits` 已纯函数化并有用例）、#60 聊天页伴随行无 `Checkbox`、#74 聊天页元工具可勾选、#115 设置页伴随行无勾选框（后 3 条交 `toolRowKind`）；**保留 8 条**——#86 / #150 计数口径、#97 / #132 CSS 布局断言、#137 设置页元工具（额外断言 `meta_hint` 文案键）、#167 i18n 占位符、#188 / #192 A33 断言（12 条 → 8 条）。
- [x] P5-6 保留 lint 不可表达（或表达成本高于断言本身）的语义用例：`dependencyDirection` 留 2（组合层「**必须** import observation / store」的正向接线、三投影互不引用）；`orchestrationBoundary` 留 M24 的 2 条（`OBSERVATION_CONTENT` 不含 `"detail"` / `frame`、渲染带仅在状态守卫后出现）；`structure.rs` 留 1（`assistant-config` 无特性 schema 的实际分叉面）（`M23`、`M24`、`M17`）
  > 2026-11-30 落地：`dependencyDirection` 收敛为 2 条（组合层正向接线、三投影互不引用），文件头注释改写为「静态禁 import 由 eslint 依赖方向 zone 承担，此处只留 lint 表达不了的两类」；`orchestrationBoundary` 的 M24 两条（`OC12` 前两条）原样在；`structure.rs` 未改动（3 个 `#[test]` 全在）。
  > 2026-11-30 定档（措辞修正）：原写「`orchestrationBoundary` 留 2 条」只枚举了 M24 的两项，未说明同文件另有 I58 的 15 条不受 P5 影响；照字面执行会把 OC10 / OC12 / UI8 / UI10 一并删掉。口径改为「**M24 留 2 条；同文件 I58 用例原样保留**」，保留数量不扩大。
  > 2026-11-30 十一次核对（保留理由按三类收敛，条目与计数不变）：① **一般性但不可机检**——`structure.rs` 的 B1 / B2（「特性 schema 归各特性 crate、机制层不按特性分叉」对每个特性 crate 都成立，但 `cargo metadata` 只给依赖图、不读 `src/**` 文本，无替代工具）；② **模块特殊性（语义 / JSX 形状 / 字面量）**——`OBSERVATION_CONTENT` 不含 `"detail"` / `frame`（指名字面量，`no-restricted-syntax` 只能禁语法模式、不能断言「源码不含某字符串」）、渲染带仅在 `card.status` 守卫后出现（指名 JSX 顺序与字段，属 OC9「开关只由 `status` 判据承担」），以及组合层正向接线的**存在性半边**（I55 §6.5 / G7 只规定禁止方向，无「必须接线」条文；`chatStorePorts` 的 port 接线是 orb 侧唯一覆盖点，`turnOrchestrator.test.ts` 用 mock port 测不到，删断言即丢保护，按 J3 保留）；③ **一般性且可机检，但配置成本高于断言**——三投影互不引用（可写成 zone，但相对兄弟 import `./timeline` 不含 `projections/` 段，一条 zone 分不清「自己 / 兄弟」，需 3 条 per-file 配置，按 J12 留 3 行断言更省）。
  > `dependencyDirection` 另 1 条「编排骨架只声明结构型端口」是类型声明存在性断言、非一致性门禁，随删除（2026-11-29 定档）。
  > 落地附注：`structure.rs` 的「留 1」指 M17 这 1 个**门禁条目**，文件内 3 个 `#[test]`（B1 两条 + B2 一条）与 `feature_ids()` 非空自检全部保留；文件头注释指向的 `docs/store/feature-config-ownership-spec.md` 已归档，改为「feature-config-ownership-spec（已归档）§6.2 B1 / B2」。
- [x] P5-7 反向验证并回写：在 `src/stores/agent/observation/` 临时加一条反向 import、在 `src/features/orchestration/` 的 CSS 临时写一处颜色字面量、给 `assistant-protocol` 临时加一条内部依赖（`[dependencies.foo]` 表形式 + `foo = { package = "assistant-config" }` 重命名各一次），对应门禁必须报错；恢复后通过（`A5`、`A16`）
  > 2026-11-30 落地：① stylelint —— `src/features/orchestration/probe-temp.css` 写 `#ff0000` + `rgba(...)`，报 `color-no-hex` / `function-disallowed-list` 两条，删除后零告警；② cargo —— `[dependencies.renamed_i18n]` + `package = "assistant-i18n"`（表形式 + 重命名一次到位），`g2` 报 `[normal] renamed_i18n (package = assistant-i18n)`，恢复后 `cargo test -p assistant-protocol` 3/3 绿、`Cargo.lock` 用 `git checkout` 还原（`assistant-config` 因反向依赖成环，cargo 直接报 cyclic 而非 g2，故改用无环的 `assistant-i18n` 才能真正验到白名单断言）；③ **反向 import 已于 2026-11-30 补验**（P5-1 落地后）：两种写法各一次 —— 相对 `../../chat/chatStore` 与别名 `@/stores/chat/chatStore` 均报 `no-restricted-imports`，证明比旧测试的 `includes` 子串匹配更严（旧写法对 `../../chat/chatStore` 因不含 `stores/chat` 会漏判）。另加 5 条同批探针（`react` ×2、`../store`、`@/features/orchestration/...`、`@/features/observation/...`）合计 7 条全命中；探针删除后全仓 `eslint . --no-cache` exit 0。
  > 2026-11-30 定档：lint 必须用 `--no-cache`（现有 `--cache` 在「改回原样」时会命中缓存而漏报）；反向 import 要**两种写法各验一次**（相对 `../../chat/chatStore` 与别名 `@/stores/chat/...`），证明比旧测试的子串匹配更严。**必须与 P5-5 删旧同批提交**（R3 / R4）。
- [x] P5-8 门禁：`npm run lint` 零告警；`npm run test` 全绿；`cargo test -p assistant-protocol`（cwd = `src-tauri`）全绿（`A6`）。**2026-11-30 修正**：原写 `cargo deny check bans`，因 `cargo-deny` 无 per-package 作用域而不引入（§8 X12），改由 `cargo metadata --no-deps` 版 `g2` 在普通测试内执行，无需额外子命令与 CI 步骤
  > 2026-11-30 落地：`npm run lint` 零告警（exit 0）；`npm run test` 120 文件 1618 passed / 1 skipped；`cargo test -p assistant-protocol`（cwd = `src-tauri`）全绿（lib 0 + `no_internal_deps` 3 + `protocol_bindings` 4）；`npm run check` 8 项全 ok + 契约一致（格式首轮 FAIL 由 `--fix` 自动修复后复检 ok）。

---

## 收口

对应 §9 `A6`、`A7`、`A10`；在 `P1`–`P5` 全部合入后执行。`A5`（反向验证回写）由各批次的「反向验证并回写」条目承担，不另设收口项。

- [x] Z-1 `docs/store/test-suite-remediation-tasklist.md`：`M27` / `M21` 的处置与 §1.4 一致，无相反口径（`A10`）
  > 2026-11-30 预检（P5 合入后须同批修订两处过时点）：① 该清单仍写「`src/test-utils/rustCommands.ts`：不改」，该文件已在 `P1b-5` 删除；② 该清单把 `dependencyDirection` / `panelStructure` 列为「不动作」，P5 后失效，需改判为「`dependencyDirection` 5 条交 lint、`orchestrationBoundary` 5 条交 lint / stylelint、`panelStructure` 4 条 JSX 切片交纯函数，其余保留」。`M27` / `M21` 的处置已与 §1.4 一致，无需改。
  > **2026-11-30 落地**：三处改判（比预检多一处，逐条核对后发现）——① §5 R2 的动机段与 `rustCommands.ts` 条目：改为「后端清单由生成物 `src/types/commands.contract.ts` 的 `commandGroups` 提供、显式失败由 `contract:gen` 承担」，条目勾选并注明随 `P1b-5` 删除；② §6 R3 的「其余门禁不动作」：4 个文件缩为 2 个（`startupBoundary` / `approvalRulesUi`），`dependencyDirection` 7→2、`panelStructure` 12→8、`orchestrationBoundary` 20→15 的改判以 `>` 注写明；③ §8 的「扫描型门禁接入 `expectNonEmpty()`」补注：`dependencyDirection` 的扫描用例已随 P5-5 删除、不再调用该函数。`M27` / `M21` 本体未动。
- [x] Z-2 全仓复核：§5 判保留的条目仍以测试或纯函数校验存在；本次改动未新增 `macro_rules!` / proc-macro 与 build-dependency（`A7`）
  > 2026-11-30 复核：① `git diff --stat` 显示本批改动只落在 `eslint.config.ts`、`package.json` / `package-lock.json`、`scripts/check.mjs`、`scripts/gate-core*.mjs`、`assistant-protocol/tests/no_internal_deps.rs`、`ToolConfigPanel.tsx`、`ToolAssemblySection.tsx`、三个测试文件与两个文档，**§5 保留项（M9 / M10 / M12 / M13 / M14 / M19 / M2 残留 / M21 残留 / M26 残留 / M28 / M29 / M31 残留 / M34 / M37 / M38 / M32 残留）的载体文件无一被删改**；M23 / M24 残留按 P5-6 原样保留（`dependencyDirection` 2 条、`orchestrationBoundary` 的 M24 两条）。② `git diff -- src-tauri | grep "^\+.*(build-dependencies|macro_rules!|proc_macro)"` 零命中；全仓现存 3 处 `macro_rules!`（`cmd/storage/sample/stats.rs`、`assistant-crypto/vault_crypto/types.rs`、`assistant-config/conf_group.rs`）均为既有代码，非本批新增。
- [x] Z-3 关闭态产物门禁与双语对齐脚本的判定口径未放宽（`A6`）
  > 2026-11-30 复核：`scripts/feature-bundle-guard.mjs`、`assert-feature-shed.mjs`、`assert-feature-absent.mjs`（关闭态产物）与 `scripts/check-i18n.mjs`、`scripts/i18n/rust-parity.mjs`（双语对齐）**均不在本批 diff 内**，判定口径未动。本批唯一涉及脚本的改动是 `scripts/check.mjs` 新增「样式」步（stylelint），属**收紧**而非放宽；`scripts/gate-core.mjs` 的改动是取消「清单写 `npm run lint` 即自动转 `lint:fix`」的规范化，改为按字面执行 `npm run lint`（只校验、不自动修），同样属收紧。