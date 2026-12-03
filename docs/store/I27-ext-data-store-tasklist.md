# I27 任务清单 — 扩展配置存储（A′ 一条目一文件）

- 状态：R0b–R2 已落地；R3 代码已落地，仅剩 V30–V35 人工核对；R3P 结构修正已落地并通过门禁
- 日期：2026-12-02
- 规格：[I27-ext-data-store-spec](./I27-ext-data-store-spec.md)
- 合入约束：R0b → R0c → R1 → R2 → R3 → R3P；R0b 与 R0c 可并行（不同 crate、无互相依赖），R1 起严格串行；R4 可选，归首个接入方自己的批次

> 执行前必须读批次标题所指规格章节与编号。条目只写落点与动作，判定、取值、流程与验收正文见规格。

---

## R0b 命名锁（§13.2、§15.2 V21 / V23）

依赖：无。合入：可与 R0c 同批。

- [x] `src-tauri/crates/assistant-config/src/conf_lock.rs`：抽出按键获取的入口，`lock_group` 改为其薄封装（§13.2）
- [x] 同上文件：补按键获取的单测，覆盖 V23 的两条判据（§15.2）

完成判据：`cargo test -p assistant-config` 通过，含 V21 既有用例与 V23 新增用例。

```gate-accept
wave: R0b
- name: 配置 crate 用例
  run: cargo test -p assistant-config
```

> gate-result: R0b | 2026-12-02 23:25 | 通过 8/8 项 | 12.2s | base=d38b92d4+dirty(45) | v=1 sig=57e20be6dbe92b5f · 自动生成行，请勿手动编辑；重复执行会原地替换本行

---

## R0c `ExtStore`（§4.1–§4.7、§15.2 V3–V13）

依赖：R0b。合入：可与 R0b 同批。

- [x] `src-tauri/crates/assistant-config/src/lib.rs`：挂载新模块（§4.2）
- [x] `src-tauri/crates/assistant-config/src/ext_conf.rs`：常量、文件名映射、标识符校验（§4.1、§4.5）
- [x] 同上文件：错误枚举与显示实现（§4.7）
- [x] 同上文件：`ExtStore::new` 与 `get`（§4.2 流程；读侧策略见 §4.4、§4.5；临时文件接管写回见 §4.2）
- [x] 同上文件：`set`（§4.2 流程；限额口径见 §4.5）
- [x] 同上文件：`delete`（§4.2 流程，含伴生临时文件）
- [x] 同上文件：临时目录单测，覆盖 V3–V13（§15.2）

完成判据：`cargo test -p assistant-config` 通过，V3–V13 用例全绿。

```gate-accept
wave: R0c
- name: 配置 crate 用例
  run: cargo test -p assistant-config
```

> gate-result: R0c | 2026-12-02 23:26 | 通过 8/8 项 | 10.7s | base=d38b92d4+dirty(45) | v=1 sig=acce0f94759b0667 · 自动生成行，请勿手动编辑；重复执行会原地替换本行

---

## R1 登记与观测（§5.1–§5.5、§15.1 V1、§15.3 V30–V34 的静态部分）

依赖：R0c。合入：单独一批。

- [x] `src-tauri/src/app_dirs/registry.rs`：枚举变体、`Owner` 项、计数常量与登记行（§5.1）
- [x] `src-tauri/src/app_dirs/fs_stats.rs`：新增单层统计入口（§5.5）
- [x] `src-tauri/src/cmd/storage/sample/rows.rs`：新增目录采样函数（§5.4）
- [x] `src-tauri/src/cmd/storage/sample/collect.rs`：采样分派新增独立分支（§5.4）
- [x] `src-tauri/src/cmd/storage/sample/cache.rs`：补算分派新增同形分支，与上一条逐条一致（§5.4）
- [x] `src-tauri/src/cmd/storage/entries/decl.rs`：静态声明新增独立分支（§5.4）
- [x] `src-tauri/src/cmd/storage/entries/eligibility.rs`：并入既有 or-pattern（§5.4）
- [x] `src-tauri/src/cmd/storage/reclaim/execute.rs`：两处并入既有 or-pattern（§5.4）
- [x] `src-tauri/src/cmd/storage/open_dir.rs`：单测条目调整（§5.4）
- [x] `src/settings/pages/storage/lexicon.ts`：词表补键（§5.4）
- [x] `src/i18n/locales/zh-CN/settings.json`、`src/i18n/locales/en-US/settings.json`：条目名文案（§5.4）
- [x] `npm run contract:gen`：重生成 `src/types/storage.contract.ts`（§5.4）

完成判据：`cargo test` 通过，含登记自检（V1）与装配契约（V2）；`npm run contract:gen` 与 `npm run typecheck` 全绿。

```gate-accept
wave: R1
- name: Rust 全量用例
  run: cargo test
- name: 生成契约
  run: npm run contract:gen
- name: 类型检查
  run: npm run typecheck
```

> gate-result: R1 | 2026-12-02 23:26 | 通过 10/10 项 | 25.7s | base=d38b92d4+dirty(45) | v=1 sig=c4d4ec325e374757 · 自动生成行，请勿手动编辑；重复执行会原地替换本行

---

## R2 协议与命令（§6.1–§6.3、§4.7、§15.1 V2）

依赖：R1。合入：单独一批。

- [x] `src-tauri/crates/assistant-protocol/src/ext_conf.rs`：`ExtConfValueDto`（§6.2）
- [x] `src-tauri/crates/assistant-protocol/src/lib.rs`：挂载模块与 re-export（§6.2）
- [x] `src-tauri/crates/assistant-protocol/tests/protocol_bindings.rs`：`use` 与 `declarations` 各加 1 行（§6.2）
- [x] `src-tauri/src/cmd/ext_conf.rs`：三条命令（入参扁平，与 `patch_conf` 同形）、路径来源与错误前缀映射（§6.1、§4.7）
- [x] `src-tauri/src/cmd/mod.rs`：挂载模块，不注册 conf applier（§6.3）
- [x] `src-tauri/src/ipc.rs`：注册三条命令（§6.3）
- [x] 命令层测试：错误分类与非法入参不落盘（§4.7）

完成判据：`cargo test` 通过，V2 通过。

```gate-accept
wave: R2
- name: Rust 全量用例
  run: cargo test
- name: 生成契约
  run: npm run contract:gen
```

> gate-result: R2 | 2026-12-02 23:25 | 通过 9/9 项 | 16.6s | base=d38b92d4+dirty(45) | v=1 sig=74dee583d3bc0d52 · 自动生成行，请勿手动编辑；重复执行会原地替换本行

---

## R3 前端（§7.1–§7.2、§5.4 前端行、§15.3）

依赖：R2。合入：单独一批。

- [x] `src/services/extConfService.ts`：三条服务函数（§7.1）
- [x] `src/tools/framework/extConf.ts`：工具侧封装（§7.2）
- [x] `npm run contract:gen`：确认 `ExtConfValueDto` 已进 `src/types/protocol.contract.ts`（§6.2；`storage.contract.ts` 已在 R1 生效）
- [ ] 手工核对 V30–V35（§15.3）

完成判据：`npm run typecheck` 与 `npm run lint` 通过；手工项核对完毕。

```gate-accept
wave: R3
- name: 生成契约
  run: npm run contract:gen
- name: 类型检查
  run: npm run typecheck
- name: 代码检查
  run: npm run lint
- name: 存储页前端用例
  run: npx vitest run src/settings/pages/storage/
- name: 页面与对账人工核对
  manual: true
  note: §15.3 V30–V35
```

> gate-result: R3 | 2026-12-02 23:33 | 未通过 · 跳过 1 · 执行 11/12 项 | 18.2s | base=d38b92d4+dirty(49) | v=1 sig=ac51b4c147b70643 · 自动生成行，请勿手动编辑；重复执行会原地替换本行

---

## R3P I27 结构修正（§4.2 / §4.6 / §13.2、INV10）

依赖：R3。合入：单独一批。规格改动见 §18（2026-12-03 两行）。

- [x] `src-tauri/crates/assistant-config/src/ext_conf.rs`：`get` 慢路径的锁前移到 `recover_temp` 之前（§4.2、INV10）
- [x] 同上文件：`EXT_LOCK_KEY` 由 `pub` 改为模块私有（§4.1、§13.2）
- [x] 同上文件：新增 `ExtStore::for_default_dir()`（§4.2；I93e §1 约束 2 的依赖图封死点）
- [x] 同上文件：单测 `for_default_dir_is_the_config_root_extensions`、`get_without_temp_does_not_wait_for_write_lock`

完成判据：`cargo test -p assistant-config` 与命令层 `ext_conf` 用例全绿；`cargo fmt --check`、`cargo clippy -D warnings` 通过。

```gate-accept
wave: R3P
- name: 配置 crate 用例
  run: cargo test -p assistant-config
- name: 命令层扩展配置用例
  run: cargo test ext_conf
```

> gate-result: R3P | 2026-12-03 00:50 | 通过 7/7 项 | 6.5s | base=82ded387+dirty(47) | v=1 sig=87c37e1339a10aa6 · 自动生成行，请勿手动编辑；重复执行会原地替换本行

---

## R4 首个接入方（可选）（§7.3、§16 OQ5）

依赖：R3。合入：归该工具自身批次，不进本文验收。

- [ ] 首个接入方落地（OQ5 定案后补落点；迁移约束见 §7.3）