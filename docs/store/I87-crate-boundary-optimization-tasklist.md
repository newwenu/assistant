# I87 — crate 边界优化任务清单

| 项 | 值 |
|---|---|
| 日期 | 2026-11-28 |
| 类型 | 执行台账 |
| 口径 | [I87-crate-boundary-optimization-spec](./I87-crate-boundary-optimization-spec.md)（冲突时以规格为准） |
| 用法 | 每阶段结束勾选并把实测数据写回本清单；未勾选项不得视为已完成 |
| 状态 | 2026-11-29 复核：P1 整批（引入新的编译门控）、P2 下沉部分、P3 整批标【暂缓】，理由与恢复条件见文末「暂缓清单」；2026-11-30 收尾：P2 消环保留项已落地、P0 基线结论与 P4 文档/验证条目已勾选，暂缓 37 条维持冻结 |

阶段顺序、门禁编号、验收编号一律沿用规格的编号体系（`P` / `G` / `A` / `R`）。本清单只记录「改哪个文件、做什么动作、何时算完成」，不复述取值与判定理由。

状态标记：`- [ ]` 待做；`【暂缓】` = 2026-11-29 复核判定暂缓，条目不删除、不改写，仅冻结执行；`【保留·改目标】` / `【保留·改口径】` / `【部分暂缓】` = 条目保留但执行形态按复核结论调整。**二次复核（同日）：新增编译门控类改动（P1 的 `optional` / `#[cfg(feature)]` / 新门禁脚本）一并暂缓——默认态实测收益为 0（442 → 442 包），slim 态仅省 11 个小包，不足以支撑新增一套编译期门控与门禁脚本的长期维护成本。**

---

## P0 基线复测（规格 §2 / §12 P0，无门禁）

依赖：无。合入：不单独合入，结论随 P1 首批提交；产出只落 `temp-backup/` 与本清单末尾。

- [x] P0-1 复测 G1 基线：`assistant-crypto` 源码 6 文件（`lib.rs` / `error.rs` / `api_key.rs` / `vault_crypto/{mod,totp,types}.rs`）、直接依赖 16 个、`[features]` 仅 `slow-tests`（2026-11-30 复测，与 N2 一致）
- [x] P0-2 复测 G2 基线：声明消费者 3 个——主 app、`assistant-vault`、`assistant-security`（与 N4 一致）
- [x] P0-3 复核 `app_dirs` 引用面：复核记录 85 处 / 46 文件（生产 70 / 40、集成测试 15 / 6、注释 2）；2026-11-30 消环落地后按 grep 行计 96 行 / 49 文件（`src-tauri/src` 75 / 40、`src-tauri/tests` 19 / 7、`crates` 1 / 1、`Cargo.toml` 1），增量来自 5 个文件新增 `crate::app_dirs::registry::RiskTier` 引用；与规格 N10 的 87 / 48（2026-11-28 快照）不一致，已在规格 §13 六稿记录。**`dir_name` 专项：app 侧除 `app_dirs` 内部（`roots.rs` / `registry.rs`）外零引用**（`cmd/mascot_asset.rs` 的同名项是本地结构体字段，非 `app_dirs::dir_name`），M5 的「可见面不变」假设成立
- [x] P0-4 复核 `RiskTier` 引用面：9 文件 = 生产 7 文件 / 38 处 + 集成测试 2 文件 / 10 处，与 N9 的 9 文件逐条一致；消环后定义落点改为 `src-tauri/src/app_dirs/registry.rs`（P2-1 改目标）
- [ ] P0-5【暂缓】导出 `insert.rs` 错误构造逐站点对照表（原行号 + 现 `code` + 现文案键）到 `temp-backup/`，作为 K3 的机械改写依据（仅服务 P3，随 P3 一并冻结）
- [ ] P0-6【暂缓】实测 G3 可行性：在 slim 态下对 N3 的 vault-only 纯密码学包逐个跑 `cargo tree -p assistant-app --no-default-features -e normal -i`，记录是否受 N13 影响（**已实测完成，随 P1 暂缓归档**：默认态 442 → 442 包，收益 0；slim 态 395 → 384 包，消失 11 个 = `argon2` / `base64ct` / `blake2` / `chacha20poly1305` / `data-encoding` / `hkdf` / `hmac` / `password-hash` / `poly1305` / `sha1` / `zeroize_derive`；`subtle` / `zeroize` 因 `aes-gcm` / `cipher` / `rustls-pki-types` 仍可达而不消失，N3 的 vault-only 分类为声明级、非可达级）
- [x] P0-7 复核 N19：`assistant-config/tests/structure.rs` 仍以 `collect_rs_files(src/**)` 读整文件文本、对小写化特性 id 做子串匹配、**无豁免机制**；`config_crate_has_no_feature_schema_module` 仍按 `*_conf.rs` 文件名判定（`app_dirs/*` 不命中）→ 口径成立
- [x] P0-8 结论表已回写（见文末「附：P0 结论表」）；与规格 §2 的取证差异已记入规格 §13 六稿

---

## P1 crypto 依赖面切分（规格 §3.2 / §4.1 / §5.1 / §7 G1–G3）

**状态（2026-11-29 二次复核）：整批【暂缓】，P1-1 ~ P1-10 冻结执行。** 本批本质是「引入新的编译门控」（`optional = true` + `[features]` + `#[cfg(feature)]` + 新增 `assert-crypto-shed.mjs` 门禁），而实测收益不成立：默认态依赖包 442 → 442（收益 0，因 `vault` 在 default 特性内、vault / security 自身已直接声明 6 个同类依赖），slim 态仅 395 → 384（省 11 个纯 Rust 小包）。成本侧为 3 个 `Cargo.toml` + `lib.rs` 门控 + 3 个测试文件 `#![cfg]` + 新增门禁脚本与注册 + 全量回归，长期维护成本高于收益。

依赖（解冻后）：P0 完成。合入：P1 独立提交，不与 P2 / P3 同批；本批内纯配置改动与脚本改动可同一提交。

- [ ] P1-1【暂缓】`src-tauri/crates/assistant-crypto/Cargo.toml`：按 N3 的三分类给依赖加 `optional = true`（F2）
- [ ] P1-2【暂缓】同文件：重写 `[features]` 表（F1）
- [ ] P1-3【暂缓】`src-tauri/crates/assistant-crypto/src/lib.rs`：模块声明加 `#[cfg(feature = ...)]`（F3 / F4）
- [ ] P1-4【暂缓】`src-tauri/crates/assistant-crypto/tests/api_key.rs`、`tests/vault_crypto.rs`、`tests/totp.rs`：首行各加文件级 `#![cfg(feature = ...)]`（F7）
- [ ] P1-5【暂缓】`src-tauri/crates/assistant-vault/Cargo.toml`、`src-tauri/crates/assistant-security/Cargo.toml`：依赖声明加 `features`（F5）
- [ ] P1-6【暂缓】新增 `scripts/assert-crypto-shed.mjs`：实现 G1 的静态锁与 G2 的声明图闭包（F6 一并断言；**含 G2 ③**：主 app 的 `vault` 特性必须含 `dep:assistant-vault`）
- [ ] P1-7【暂缓】`scripts/gate-core.mjs`：`GATE_CATALOG` 注册 `assert-crypto-shed.mjs`
- [ ] P1-8【暂缓】跑 G1 / G2 至绿；据 P0-6 结论定档 G3（R1），定档结果回写规格 §7 与 §13
- [ ] P1-9【暂缓】默认态验证：`cargo test --workspace`（cwd `src-tauri`）全绿；`cargo test -p assistant-crypto --features vault_crypto` 全绿（R11）
- [ ] P1-10【暂缓】slim 态验证：`cargo check -p assistant-app --no-default-features` 通过；按 A1 口径记录依赖包集合变化与耗时（只记录，不作验收条件）

---

## P2 app_dirs 消环 + 下沉（规格 §3.3 / §4.2 / §5.2 / §6 W1–W2 / §7 G4 / G8）

**状态（2026-11-29 复核）：消环保留、下沉暂缓。** 本批拆两半——**消环**：P2-1、P2-6 ~ P2-9、P2-14（`RiskTier` 归位 app 内 `app_dirs::registry`，只改引用目标，不新建 config 侧模块、不搬文件、不搬测试）；**下沉**：P2-2 ~ P2-5、P2-10 ~ P2-13、P2-15 ~ P2-17（标【暂缓】，理由见文末「暂缓清单」）。

依赖（下沉批次）：P0 完成；与 P1 无依赖，但**不得**与 P1 同批合入。合入：本批内部必须分 2 个提交——① 搬移与引用同步（`risk.rs` 归位、9 处引用、垫片、M9 测试搬迁、W1 / W2 同步，一次提交且测试全绿：M9 与 W2 若落后于搬移，`assistant-config/tests/structure.rs` 与 `coreBoundary.test.ts` 会立即判红）；② 门禁脚本（G4）落地（I5 / J10）。

- [x] P2-1【保留·改目标】`RiskTier` 定义自 `src-tauri/src/cmd/storage/section.rs` 原样迁入 `src-tauri/src/app_dirs/registry.rs`（不新建 `assistant-config/src/app_dirs/risk.rs`——该形态随下沉冻结）（M1）
- [ ] P2-2【暂缓】`src-tauri/crates/assistant-config/src/lib.rs`：加 `pub mod app_dirs;`
- [ ] P2-3【暂缓】`git mv` 6 个实现文件到 `src-tauri/crates/assistant-config/src/app_dirs/`（M3）；**`mod.rs` 不搬走**——config 侧新建 `app_dirs/mod.rs`（模块声明 / 可见面按 M5），app 侧 `src-tauri/src/app_dirs/mod.rs` 留待 P2-10 原地改垫片
- [ ] P2-4【暂缓】`crates/assistant-config/src/app_dirs/` 内 `use` 路径改写为 `crate::`（M8）
- [ ] P2-5【暂缓】`crates/assistant-config/src/app_dirs/mod.rs`：模块可见性按 M5 调整
- [x] P2-6【保留·改目标】`src-tauri/src/cmd/storage/section.rs`：删定义、加 `use crate::app_dirs::registry::RiskTier`（M1 / M2）
- [x] P2-7【保留·改目标】`src-tauri/src/cmd/storage/inventory/classify.rs`、`entries/view.rs`、`entries/eligibility.rs`、`entries/assemble.rs`：import 改指 `crate::app_dirs::registry::RiskTier`（M2）
- [x] P2-8【保留·改目标】`src-tauri/src/feature_plugins/vault_plugin.rs`：5 处全限定路径改指 `crate::app_dirs::registry::RiskTier`（M2）
- [x] P2-9【保留·改目标】`src-tauri/tests/support/fake_section.rs`、`src-tauri/tests/storage_breakdown.rs`：引用改路径；`storage_breakdown.rs` 的路径常量同步（W1）（消环不搬文件，`registry.rs` 路径常量无需变更，仅改 `RiskTier` 引用）
- [ ] P2-10【暂缓】`src-tauri/src/app_dirs/mod.rs`：**原地改写**为垫片（M4），不删文件、不重建；`src-tauri/src/lib.rs` 的 `pub mod app_dirs;` 保留（G4 第 5 项断言）
- [ ] P2-11【暂缓】`src-tauri/crates/assistant-config/src/app_dirs/registry.rs`：删除 V22 / V24 两个测试（M9）
- [ ] P2-12【暂缓】`src-tauri/tests/app_dirs_contract.rs`：迁入 V22 / V24 与 `collect_rs_files` 辅助函数，扫描根与取数路径按 M9 改写
- [ ] P2-13【暂缓】`src/features/__tests__/coreBoundary.test.ts`：删除 `FEATURE_FOOTPRINT_ALLOWLIST.vault` 中指向 `src-tauri/src/app_dirs/registry.rs` 的条目；`CORE_SCAN_ROOTS` 不改（W2）
- [x] P2-14【保留·改口径】提交①验证：`cargo test -p assistant-app --test storage_breakdown`、`--test startup_contract`、`--test app_dirs_contract` 全绿；`cargo test -p assistant-app` 的 storage 相关单测全绿。`assistant-config/tests/structure.rs` 与 `npm run test -- src/features/__tests__/coreBoundary.test.ts` 随下沉解冻后再纳入（2026-11-30 实测：storage_breakdown 14 / startup_contract 10 / app_dirs_contract 2 / storage_reclaim 19 / storage_inventory 14 全绿；lib `storage` 62 / `app_dirs` 34 全绿；`npm run check` 全绿；`src-tauri/src/app_dirs/` 内 `crate::cmd` 零命中，A3 环消失）
- [ ] P2-15【暂缓】新增 `scripts/assert-app-dirs-owner.mjs`：实现 G4 的全部断言（含 N18 的字面量豁免口径）
- [ ] P2-16【暂缓】`scripts/gate-core.mjs`：`GATE_CATALOG` 注册 `assert-app-dirs-owner.mjs`
- [ ] P2-17【暂缓】提交②验证：G4 绿、G7 的 slim 态三件全绿、G8 三条断言全绿（A3 / A4）

---

## P3 insert 迁移（规格 §3.4 / §4.3 / §5.3 / §7 G5–G6）

**状态（2026-11-29 复核）：整批【暂缓】，P3-1 ~ P3-13 冻结执行。** 理由与恢复条件见文末「暂缓清单」。G5 的门禁收益不依赖本批：`scripts/check-cmd-thin.mjs` 的扫描根加 `src-tauri/crates/assistant-agent/src` 即可拿到（该 crate 现无 SQL / rusqlite 读写调用，加根即绿），属零成本替代项。

依赖：P0 完成（P0-5 的站点对照表是机械改写依据，已随本批冻结）；与 P1 / P2 无依赖。合入（解冻后）：本批内部必须分 3 个提交——① 原地行为等价改写（`ChatInsertError` + 映射器 + 调用点，仍在命令层，测试全绿）；② 纯搬移（`git mv` + 公开面 + `lib.rs` + Cargo + 调用点路径，零语义 diff）；③ 门禁扩展（I5 / J10）。顺序不可颠倒：先改语义再搬移，搬移提交才是纯机械 diff。

- [ ] P3-1【暂缓】`src-tauri/crates/assistant-agent/src/error.rs`：新增 `ChatInsertError` 与 `From<String>`（K2）
- [ ] P3-2【暂缓】`src-tauri/src/cmd/mod.rs`：新增 `command_error_from_chat_insert`（K3）
- [ ] P3-3【暂缓】`src-tauri/src/cmd/chat/insert.rs`：返回类型改 `ChatInsertError`，错误站点按 K3 / K4 分流（依据 P0-5 对照表）
- [ ] P3-4【暂缓】`src-tauri/src/cmd/agent/mod.rs`：`insert_chat_messages` 调用点补 `.map_err(command_error_from_chat_insert)`（K7）
- [ ] P3-5【暂缓】提交①验证：`cargo test -p assistant-app` 全绿；A5 的 code + 文案与 P0-5 表逐字符一致（I4）
- [ ] P3-6【暂缓】`git mv src-tauri/src/cmd/chat/insert.rs src-tauri/crates/assistant-agent/src/chat_insert.rs`；公开面按 K1 调整
- [ ] P3-7【暂缓】`src-tauri/crates/assistant-agent/src/lib.rs`：加 `pub mod chat_insert;`
- [ ] P3-8【暂缓】`src-tauri/crates/assistant-agent/Cargo.toml`：`[dependencies]` 按 K6 补齐
- [ ] P3-9【暂缓】`src-tauri/src/cmd/chat/mod.rs`：删 `mod insert` 声明（K7）
- [ ] P3-10【暂缓】`src-tauri/src/cmd/agent/mod.rs`：两处调用点路径按 K7 改写
- [ ] P3-11【暂缓】提交②验证：`cargo test -p assistant-agent` 全绿（含随迁的内联测试，K8）；`cargo check -p assistant-app` 通过
- [ ] P3-12【暂缓】`scripts/check-cmd-thin.mjs`：扫描根与域侧词表按 G5 扩展（解冻前的替代项：仅把 `assistant-agent/src` 加入扫描根）
- [ ] P3-13【暂缓】提交③验证：G5 / G6 绿；`cargo test -p assistant-app` 全绿

---

## P4 文档同步与总检（规格 §9 A7 / §7 G7 / G9）

依赖：P2 消环收口。P1 / P2 下沉 / P3 解冻后补做其对应文档状态。合入：可与其他批次同一提交，也可单独提交；本批不含源码改动。

- [ ] P4-1【暂缓】`docs/store/crate-architecture.md`：§4.1（P1）/ §5.2 / §5.2.1（P2 下沉）状态改「已落地」——三处均随各自批次冻结，保留原文
- [x] P4-2 同文件：按 A7 ① 的 4 处订正 crate 计数并补 `assistant-orchestrator` 条目（§2.17 已存在；§4.5 残留 16 → 17 已订正）
- [x] P4-3 `docs/CODE-STRUCTURE.md`：按 A7 ② 订正 crate 计数、补依赖图边、补两条职责行（计数与 `assistant-orchestrator` 依赖边 / 职责行已补；`assistant-config`「受管目录解析」与 `assistant-agent`「会话写入」两条随 P2 下沉 / P3 解冻后再补）
- [x] P4-4 `npm run contract:gen` 后 `npm run contract:verify` 无差异（G9）——2026-11-30 已验证
- [x] P4-5 `npm run docs:index -- --summary` 快照更新（G9）——2026-11-30 已验证
- [x] P4-6【保留·改口径】总检：默认态 `npm run check` + `cargo test --workspace` 全绿；slim 态 G7 三件随 P1 / P2 下沉暂缓（解冻后再纳入，A6）——2026-11-30 已验证
- [x] P4-7 本规格 §2 标注为快照、不追改；本清单勾选状态与实测记录回写完成

---

## 暂缓清单（2026-11-29 复核）

复核口径：按仓库实测逐条核验（不沿用规格 §2 取证表）。标【暂缓】的条目冻结执行，不删除、不改写；解冻须先满足「恢复条件」。

| 范围 | 条目 | 暂缓理由 | 恢复条件（须先满足） |
|---|---|---|---|
| P0 | P0-5、P0-6（2 条） | P0-5 仅服务 P3 的机械改写依据；P0-6 仅服务 P1 的 G3 定档 | P3 / P1 解冻 |
| P1 | P1-1 ~ P1-10（10 条） | 引入新的编译门控（`optional` + `[features]` + `#[cfg(feature)]` + 新门禁脚本），而实测收益不成立：默认态依赖包 442 → 442（**收益 0**，`vault` 在 default 特性内，且 `assistant-vault` / `assistant-security` 自身已直接声明 `argon2` / `hkdf` / `hmac` / `data-encoding` / `zeroize` / `sha1`，crypto 切不切这 6 个包都在树里）；slim 态仅 395 → 384（省 11 个纯 Rust 小包：`argon2` / `base64ct` / `blake2` / `chacha20poly1305` / `data-encoding` / `hkdf` / `hmac` / `password-hash` / `poly1305` / `sha1` / `zeroize_derive`）；N3 把 `subtle` / `zeroize` 归为 vault-only 是声明级分类，实际二者因 `aes-gcm` / `cipher` / `rustls-pki-types` 仍可达而不消失。成本侧为 3 个 `Cargo.toml` + `lib.rs` 门控 + 3 个测试文件 `#![cfg]` + 新增门禁脚本与注册 + 全量回归 | 默认态或 slim 态任一出现可量化收益（编译耗时 / 包数）超过新增门控的维护成本；或该门控被纳入既有门禁体系而非新增独立脚本 |
| P2 下沉 | P2-2 ~ P2-5、P2-10 ~ P2-13、P2-15 ~ P2-17（11 条） | ①不消依赖边、不减编译单元、不新增可测性：app 早已依赖 `assistant-config`，`app_dirs` 已有 42 个内联测试且 `tests/app_dirs_contract.rs` 已在 app 集成测试内跑；②语义归属冲突：`assistant-config` 是「特性无关叶子 crate」（`tests/structure.rs` 递归扫描特性 id、无豁免），而 `app_dirs/registry.rs` 是 app 资源登记表（13 条 owner 全为 app 侧资源）；③`RiskTier` 消费者只有存储回收域（`cmd/storage` 与 `feature_plugins/vault_plugin`）；④成本侧需新写 G4 脚本、搬迁 V22 / V24 两个测试、删前端 `coreBoundary` allowlist 条目 | 承接方语义归属重新论证（含非 config 承接方）；给出可量化收益（编译耗时 / 依赖边 / 可测性任一） |
| P3 | P3-1 ~ P3-13（13 条） | ①G5 收益与搬移无因果：`insert.rs` 生产代码零 SQL（全走 storage repo，唯一连接操作是 `unchecked_transaction` / `commit`，不在门禁模式表内），现状即绿；②搬移使 agent 公开面从「知道 storage 行类型」升级为「知道 `rusqlite::Connection`」；③真实 turn 语义仅约 20 行（`turn_index` / `iteration` 计算），其余为 repo 编排与错误构造 | 先在 `assistant-storage` 引入事务句柄 newtype，agent 只认句柄不认 rusqlite，再评估搬移 |
| P4 | P4-1（1 条） | 该条是把 §4.1（P1）/ §5.2 / §5.2.1（P2 下沉）改「已落地」，三处均随各自批次冻结，无批次可落地 | P1 或 P2 下沉解冻 |

**P2 消环保留路径（不含下沉）**：`RiskTier` 定义迁入 `src-tauri/src/app_dirs/registry.rs`；改 `src-tauri/src/cmd/storage/section.rs`、`cmd/storage/inventory/classify.rs`、`cmd/storage/entries/view.rs`、`entries/eligibility.rs`、`entries/assemble.rs`、`feature_plugins/vault_plugin.rs`（4 处全限定路径）、`tests/support/fake_section.rs`、`tests/storage_breakdown.rs` 的引用目标。约 10 文件、纯机械改动、无门禁冲突、无测试搬迁。

### 复核补充：文件级候选复核（结论均不搬，2026-11-29）

规格按「目录」判定（`app_dirs` / `crypto` / `insert.rs`），未逐文件扫 `adapters/` 与 `mcp/`；而 `adapters/question/` 目录内 `registry.rs`（纯逻辑）与 `prompter.rs`（含 `TauriQuestionPrompter`）性质不同。逐文件复核后确认**两个零 tauri 文件都应按 `crate-architecture.md` §5 判据否决**，记录在此避免重复讨论；**不新增任务条目**：

| 文件 | 实测 | 否决依据（§5） | 状态 |
|---|---|---|---|
| `src-tauri/src/adapters/question/registry.rs`（481 行 / 0 tauri） | `PendingQuestionRegistry` 纯内存登记表；依赖 `assistant_protocol` 4 个 DTO + `assistant_tools::QuestionAnswerItem`；内联测试段约 270 行同样零 tauri | ① 拆出后消费者仍只有 app；② 现状已满足（已 0 tauri、测试已在 app 内跑，搬迁不新增可测性）；③ 无重依赖；④ 并入已有 crate 不构成独立领域；**命中负向条件「拆出后依赖边不变」**。另属 IPC 交互语义（卡片 DTO 供前端补拉重放、`timeoutMs` 改写剩余时长、跨会话校验），与 `crate-architecture.md` §1.4「基础设施层无业务语义」冲突 | **不搬·记录** |
| `src-tauri/src/adapters/permission_policy.rs`（239 行 / 0 tauri） | 6 个公开函数中 5 个是「DTO → `assistant_tools` 策略核心」映射；`validate_approval_rules` 依赖 `assistant_i18n` 产文案 | ④ 不达（239 行 < 300，原文判词即「未达 ④ 体量阈值」）；`load/save_project_permissions` 与 `project_permission_status` 属应用层文件 IO / 设置页 IPC 语义 | **不搬·记录**（函数级切分归 `CODE-SPLIT-PRINCIPLE.md`，不在本规格范围） |

**明确不做（记录理由，避免重复讨论）**：

| 文件 | 不做理由 |
|---|---|
| `src-tauri/src/mcp/transport.rs`（126 行 / 0 tauri） | 技术可行（零新增依赖边，`tokio` 在 tools 已含 `process`），但 `assistant-tools/src/mcp/stdio` 的既定边界是「协议分发不管理进程」，且 `McpServerManager` 靠注入 `Arc<dyn McpTransport>` 保持可测；搬入等于让纯协议层携带 OS 副作用 |
| `src-tauri/src/adapters/tool_exec.rs`（552 行）、`adapters/tool_escalation.rs`（172 行） | 是 agent 端口与 tools 策略之间的桥，且依赖 app 侧 `ApprovalWaitRegistry`；任一方向下沉都新增反向依赖边 |
| `src-tauri/src/adapters/orchestration/template.rs`（250 行） | 需 `assistant-orchestrator` 新增 `assistant-protocol` 依赖（该 crate 现仅依赖 storage） |
| `src-tauri/src/screenshot/crop.rs`（223 行）、`tool_setup.rs`（274 行） | 前者依赖 `image` + config 常量（tools 无 `image`）；后者是 `AppConf` + 会话表的跨域读取侧（见 crate-architecture §5.2.4） |

**计数**：本清单共 55 条——暂缓 37 条（P0 2、P1 10、P2 下沉 11、P3 13、P4 1），保留 18 条（P0 6、P2 消环 6、P4 6）。暂缓后规格的「下沉」与「依赖面切分」两个目标均无待办条目；保留部分仅为「P2 消环 + 基线复测 + 文档订正」，即**唯一待执行的源码改动是 `RiskTier` 归位消环（约 10 文件纯机械）**。另复核了 `adapters/` 与 `mcp/` 的 7 个零 tauri 文件，**全部不搬**（2 个按 §5 判据否决、5 个明确不做），不新增条目。

**规格回写（2026-11-30 已完成）**：按 P0-8 已记入规格 §13 六稿——①`app_dirs` 合计 85 处 / 46 文件（规格 87 / 48 为 2026-11-28 快照，不追改）；②`RiskTier` 生产 7 文件 / 38 处 + 测试 2 文件 / 10 处；③`insert.rs` 错误站点 34 处；④关联行指向 `docs/archived/` 的 I82 已改为「I82（已归档）」纯文字引用；⑤**决策修订：§3.2 / §4.1 / §5.1 / §7 G1–G3（P1 编译门控）标暂缓，§3.4 / §4.3 / §5.3 / §7 G5–G6（P3 迁移）标暂缓，§5.2 / §5.2.1 的「下沉」标暂缓、仅保留「消环」**；⑥实测数据回填：默认态 442 → 442 包、slim 态 395 → 384 包、消失 11 包清单；⑦补记「规格按目录判定、未逐文件扫 `adapters/` 与 `mcp/`」——复核 7 个零 tauri 文件后**全部不搬**，其中 `adapters/question/registry.rs` 与 `adapters/permission_policy.rs` 按 `crate-architecture.md` §5 判据否决、5 个明确不做（见上「复核补充」）；并订正 `crate-architecture.md` §5.2.3 把 `question/registry.rs` 误归为「端口实现」的描述错误。

---

## 附：P0 结论表（执行期回写）

| 项 | 实测值 | 与规格 §2 是否一致 |
|---|---|---|
| P0-1 | `assistant-crypto` 源码 6 文件、直接依赖 16 个、`[features]` 仅 `slow-tests` | 一致（N2） |
| P0-2 | 声明消费者 3 个：主 app、`assistant-vault`、`assistant-security` | 一致（N4） |
| P0-3 | 复核 85 处 / 46 文件（生产 70 / 40、集成测试 15 / 6、注释 2）；消环后 grep 行计 96 行 / 49 文件（`src-tauri/src` 75 / 40、`src-tauri/tests` 19 / 7、`crates` 1 / 1、`Cargo.toml` 1）；`dir_name` 在 `app_dirs` 外部零引用 | 部分不一致（N10 为 87 / 48；已记 §13 六稿） |
| P0-4 | 9 文件 = 生产 7 / 38 处 + 集成测试 2 / 10 处；消环后定义落点 `src-tauri/src/app_dirs/registry.rs` | 一致（N9）；落点随 P2-1 改目标 |
| P0-5 | 【暂缓】未产出（随 P3 冻结） | 不适用 |
| P0-6 | 【暂缓】已实测：默认态 442 → 442 包（收益 0）；slim 态 395 → 384 包（消失 11 个）；`subtle` / `zeroize` 仍可达 | 补充实测，N3 为声明级分类 |
| P0-7 | `assistant-config/tests/structure.rs` 扫描口径与无豁免机制均成立；`*_conf.rs` 文件名判定不命中 `app_dirs/*` | 一致（N19） |
| P0-8 | 本表即产出；差异已记 §13 六稿 | — |