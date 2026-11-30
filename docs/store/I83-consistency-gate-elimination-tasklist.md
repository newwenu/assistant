# I83 — 一致性门禁消除任务清单

| 项 | 值 |
|---|---|
| 日期 | 2026-11-28 |
| 类型 | 执行台账 |
| 口径 | [I83-consistency-gate-elimination-design](./I83-consistency-gate-elimination-design.md)（冲突时以设计文档为准） |
| 规范 | [tasklist-writing-spec](./tasklist-writing-spec.md) |
| 用法 | 勾选表示该条目已在当前代码基线完成；批次门禁通过后该批次才算收口，门禁未过时不得把批次标记为完成，也不得以中间态描述条目 |
| 判定 | 2026-11-29 对 `M21`–`M38` 逐条定档（依据记入设计文档头部第六次核对与 §3 / §5 / §7）：`M21` 拆为两个 locale 根、`M22` 修正为「测试恒真」、`M23` / `M24` 各保留 2 条语义、`M32` 逐条定档（b7 删 / b1·b8·b10 改造 / b4·b6·b9·b12 保留）、`M33` 基线 15 处确认；`P3-3` / `P3-6` / `P3-7` / `P4-9` / `P4-11` / `P5-6` 已同步改写 |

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

对应 §7 `P3`、§S3、§S4、§S6、§S9、`M2` 残留、`M8`、`M11`、`M15`、`M30`、`A3`、`A5`、`A9`。

- [ ] P3-1 `src/features/types.ts`：新增 `defineFeatureModule()`，在返回前完成 6 类跨槽位引用校验（`navParent→sidebar`、`categoryId→categories`、`pageId→pages`、`field.group→confs`、`field.section→sections`、sidebar 孤儿键），非法即 throw（`§S4`、`A3`）
  > 2026-11-30 定档（偏离 `§S4` 的 brand 建议）：**不做 branded 类型**。brand 字段在对象字面量里无法直接提供，唯一实现要走 `as unknown as`（项目规则仅允许 2 处例外）或给每个模块对象注入 symbol 字段（污染对象并抬高全部 `FeatureModule` 引用成本）。改为用 ESLint 既有 `no-restricted-syntax`（**无新增依赖**，`@typescript-eslint/parser` 已在用）禁掉 `src/features/*/module.ts` 中以对象字面量直接标注 `: FeatureModule` 的写法；若该 selector 在 `@typescript-eslint` 下不稳定，降级为 `coreBoundary.test.ts` 一条「module.ts 必须走 builder」的形状断言。偏离理由与降级路径一并记入回写
- [ ] P3-2 以下模块改用 `defineFeatureModule()`：`src/features/vault/module.ts`、`src/features/timekeeper/module.ts`、`src/features/observation/module.ts`、`src/features/orchestration/module.ts`、`src/features/serial_debug/module.ts`（`§S4`）
  > 2026-11-30 定档（形态差异）：`timekeeper` / `serial_debug` 只有 `tools` + `ipc`，`observation` / `orchestration` 只有 `routes` + `sidebar`，builder 必须容忍空槽位（缺省集合为空、缺省引用不校验）；`vault` 的 `settings.fields[].group = "vault"` 必须能对上 `confs[].group = "vault"`
- [ ] P3-3 `src/features/__tests__/featureModuleRefs.test.ts`：收缩为构造函数的 3 条单测（`M8`）
  > 2026-11-29 定档：现状是「按模块 `it` 循环 + 2 条」逐条扫描跨槽位引用；构造函数在返回前完成校验（违反即 throw），循环用例被构造期覆盖，删；3 条单测分别对应「坏引用 throw」「孤儿 sidebar throw」「合法模块通过」，不再按模块重复。现状只覆盖 `vault` / `observation` 两个模块，改后 5 个模块全部经构造期校验（覆盖面净增）
- [ ] P3-4 `src-tauri/src/cmd/mod.rs`：`register_conf_applier` 改为泛型 `register_conf_applier::<T: ConfGroup>(applier: ConfApplier)`，`group` 取 `T::GROUP`；core 三处注册点改 `::<AppConf>` / `::<OrbConf>` / `::<MascotConf>`（`M11`）
  > 2026-11-30 定档（`M11` 的消除边界）：加 `T: ConfGroup` bound 后，「注册了不实现 `ConfGroup` 的类型」变成编译错误，`a8` 现状的 `unknown_group`（无对应结构体的分组）方向被类型系统消除，删；`group` 直接取 `T::GROUP`，「分组字面量 ↔ `GROUP` 逐字相等」由编译器承担，删。仅剩「结构体存在但没注册」与「同一分组重复注册」两个方向仍需门禁（见 `P3-7`）
- [ ] P3-5 `src-tauri/src/feature_plugins/vault_plugin.rs`：`init()` 内的注册调用点改 `::<VaultConf>`（`M11`）
  > 2026-11-30 定档（格式约束）：`a8` 的解析器依赖 `register_conf_applier::<XxxConf>` 这一书写形态，调用点上方补一行注释说明「该格式被 `a8` 解析，勿改写为其它形态」
- [ ] P3-6 `src-tauri/src/app_dirs/registry.rs`：`owner` 改为**无 `&'static str` 变体**的封闭枚举（**12 个变体**，非 13）并派生展示文本（`M15`）
  > 2026-11-30 定档（变体数修正）：`MANAGED_ROOTS` 是 13 条、但 `owner` 只有 12 个不同值——`AttachmentStore` 被 `Attachments` 与 `AttachmentsDerived` 共用。硬凑 13 变体等于把同一标签拆成两个语义相同的变体，无收益。12 变体：`AttachmentStore` / `FileToolResultStorage` / `SuperIndex` / `MascotAssets` / `DbState` / `LogPlugin` / `CrashPlugin` / `WebView2` / `AppConf` / `OrbConf` / `MascotConf` / `ToolScratchStore`；`label()` 必须与现字符串逐字一致（`LogPlugin` → `tauri-plugin-log`、`CrashPlugin` → `assistant-crash`）
  > 2026-11-30 定档（形态裁决）：**不保留 `External(&'static str)`**，也**不引入 `Feature(FeatureId)`**——后者依赖 `P4` 的 `FeatureId` 生成物，`P3` 阶段 core 里没有任何 feature owner，提前引入即空变体。`§S3` 的 `Core / Feature / External` 三形态与 2026-11-29 定档的 `P3-6` 冲突，按「更晚定档优先」取本项，冲突记入回写
  > 2026-11-30 定档（作用面）：枚举化只到 `ManagedRoot.owner`；`EntryView.owner` **保持 `&'static str`**（它同时承载分区条目，`SectionEntry.owner` 来自 `assistant-vault` crate、是开放集），`core_view` 内写 `root.owner.label()`
  > 2026-11-29 定档（已被 2026-11-30 的「无 `External` 变体」裁决取代，仅保留 V10 依据）：若保留 `Owner::External(&'static str)`，任意字符串仍可写入，`V22` 的「不得含 `assistant_vault`」「不得是 `Probe` / `Section` / `Vault` 形态」两条断言无法被类型消除，必须留 1 条。`V10` `config_entries_match_owner_conf_paths` 比对的是 `<AppConf as ConfGroup>::get_conf_path()` 独立 oracle，与 `owner` 标签无关，不受影响
- [ ] P3-7 `src-tauri/tests/assembly_contract.rs`：重写 `a8`（保留漏注册对账 + 重复注册）、删除 `b5`；`registry.rs` 内联单测 `V22` 整条删除（`M11`、`M30`、`M15`）
  > 2026-11-30 定档（`a8` 替代门禁机制，否决运行期方案）：`expected` 改为扫描 `assistant-config/src/**/*.rs` 与 `crates/*/src/**/*.rs` 中的 `impl ConfGroup for XxxConf` 提取结构体名（磁盘实测恰 4 处：`AppConf` / `OrbConf` / `MascotConf` / `VaultConf`），用既有 `collect_rs_files` 全量扫（比现状按 `*_conf.rs` 文件名过滤覆盖更全，不漏内联 impl）；`actual` 改为扫描 `cmd/mod.rs` + 各 `*_plugin.rs` 中的 `register_conf_applier::<XxxConf>`，取尖括号内最后一段标识符；断言改为「`expected ⊆ actual`（漏注册）+ `actual` 无重复」，**删掉 `unknown_group` 方向**（由 `P3-4` 的泛型 bound 消除）
  > 2026-11-30 定档（解析器收敛）：`config_conf_groups()`（读 `lib.rs` 的 `pub mod *_conf`）与 `feature_conf_groups()`（读 `crates/*/src/conf.rs`）合并进新的 `conf_structs()` 后删除——否则同一「配置组清单」存在两份解析实现（违反 `J5`）；`M12` 的 `config_conf_file_groups()`（`*_conf.rs` 模块名 ↔ `GROUP` 字面量）按「保留」原样不动
  > 2026-11-30 定档（否决运行期方案的依据）：① `conf_side_effects()` 与 `feature_mounts::mounts()` 均为 `pub(crate)`、`feature_mounts` 是私有模块，集成测试使用需扩大 crate 公开面；② 取全 `actual` 须遍历 `MOUNTS` 并调用各插件 `init()`（vault 注册在 `init()` 内），`serial_debug` / `timekeeper` 的 `init()` 副作用未验证，且注册表是 `static Mutex`、重复注册只 log 不 panic，属运行期兜底（`J2` 反模式）；③ 关闭态 lane 下 `vault` 不注册，`actual` 与 `expected` 天然不等，还须按 `cfg!(feature = …)` 过滤，复杂度显著更高
  > 2026-11-30 定档（残留风险，须写回写）：解析器依赖 `register_conf_applier::<XxxConf>` 书写格式（`rustfmt` 会规范为无空格形态，但仍需 `P3-5` 的注释约束）
  > `b5` / `V22` 删除依据：`b5`（关闭态同签名）的替代门禁是 `MOUNTS` 的 fn 指针类型（签名不符即赋值编译错误），由 `P3-8` 反向验证证明；`V22` 四条断言（不含 `::`、不含 `assistant_vault`、不含 `Probe/Section/Vault`、不等于 feature 名）在全封闭枚举下字符串无法被构造，整条删。注意 `storage_breakdown.rs` 中三条同名断言针对**分区条目**、不受影响，保留
- [ ] P3-8 反向验证并回写：把关闭态某个 hook 的参数或返回类型改错，关闭态 lane 必须变红；恢复后全绿（`M30`、`A9`）
  > 2026-11-30 定档：须在删除 `b5` 之前完成本步（删除与替代门禁同批，`R4`）；改错的 hook 取 `on_setup`（参数含 `&StartupCtx<'_>`，改参数比改返回类型更能证明 fn 指针赋值的约束力）
- [ ] P3-9 门禁：`cargo test`（cwd = `src-tauri`）全绿；`cargo check --no-default-features` 与 `--no-default-features --features <id>`（`vault` / `timekeeper` / `serial_debug` 三条）全 lane 全绿（`A3`、`A9`）；`npm run test`、`npm run typecheck`、`npm run lint` 全绿
  > 2026-11-30 定档（`J9`）：不得以编译慢为由缩减 lane，三条 `--features <id>` 逐条跑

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
  > 2026-11-29 核对基线：`assistant-tools/src` 共 15 个 `const TOOL_ID: &str`；`TOOL_PROFILES` 与 `TOOLBOX_ONLY_IDS` 取差集后 `agentTools.size === 14`。枚举落地后 `TOOL_PROFILES` 键类型改 `Record<ToolId, …>`，魔法数 14 删除，仅留 1 条差集语义断言
- [ ] P4-10 `src/features/__tests__/coreBoundary.test.ts`：收缩为 1 条门禁，并保留 `M34` 的调用方字面量扫描（`M7`、`M34`）
- [ ] P4-11 `src-tauri/tests/assembly_contract.rs`：**逐条定档（2026-11-29）**——删除 `b7`（`MOUNTS` 出现次数属生成内容的数量魔法数，`R10`）；`b1`、`b8`、`b10` 收缩为 1 条生成器自检（`M26`、`M35`、`M36`）；`b4`（cfg 预算与一对互斥块）、`b6`（`cmd/mod.rs` 无 `cfg`）、`b9`（每插件单 handler 块）、`b12`（插件命令前缀）**保留**——四者读的是手写源文件（`crates/*_plugin.rs`、`cmd/mod.rs`），生成器不覆盖，删掉即失去判据（`b12` 属权限面边界，`M32`）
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
- [ ] P5-6 `src/stores/agent/observation/__tests__/dependencyDirection.test.ts`、`src/features/__tests__/orchestrationBoundary.test.ts`、`src-tauri/crates/assistant-config/tests/structure.rs`：保留 lint 不可表达的语义用例（§S7）。**2026-11-29 定档**——`dependencyDirection` 留 2 条：组合层「**必须** import observation / store」的正向接线（`no-restricted-imports` 只能表达「禁」）、三投影互不引用（同目录互斥）；「编排骨架只声明结构型端口」是类型声明存在性断言、非一致性门禁，随删除；`orchestrationBoundary` 留 2 条：`OBSERVATION_CONTENT` 不含 `"detail"` / `"frame"`（语义）、渲染带仅在状态守卫后出现（JSX 结构）；`structure.rs` 留 1 条（`assistant-config` 无特性 schema 的实际分叉面）
- [ ] P5-7 反向验证并回写：在 `src/stores/agent/observation/` 临时加一条反向 import、在 `src/chat/tool/` 临时写一处颜色字面量，对应 lint 必须报错；恢复后通过（`A5`）
- [ ] P5-8 门禁：`npm run lint` 零告警；`npm run test` 全绿；`cargo deny check bans`（cwd = `src-tauri`）通过（`A6`）

---

## 收口

对应 §9 `A5`、`A6`、`A7`、`A10`；在 `P1`–`P5` 全部合入后执行。

- [ ] Z-1 `docs/store/test-suite-remediation-tasklist.md`：`M27` / `M21` 的处置与 §1.4 一致，无相反口径（`A10`）
- [ ] Z-2 全仓复核：§5 判保留的条目仍以测试或纯函数校验存在；本次改动未新增 `macro_rules!` / proc-macro 与 build-dependency（`A7`）
- [ ] Z-3 关闭态产物门禁与双语对齐脚本的判定口径未放宽（`A6`）
- [ ] Z-4 各批次反向验证输出已回写本清单与提交说明（`A5`）