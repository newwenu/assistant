# I27 任务清单 — 扩展配置存储（A′ 一条目一文件）

- 状态：未开工（R0b 起）
- 日期：2026-12-02
- 规格：[I27-ext-data-store-spec](./I27-ext-data-store-spec.md)
- 合入约束：R0b → R0c → R1 → R2 → R3；R0b 与 R0c 可并行（不同 crate、无互相依赖），R1 起严格串行；R4 可选，归首个接入方自己的批次

> 执行前必须读批次标题所指规格章节与编号。条目只写落点与动作，判定、取值、流程与验收正文见规格。

---

## R0b 命名锁（§13.2、§15.2 V21 / V23）

依赖：无。合入：可与 R0c 同批。

- [ ] `src-tauri/crates/assistant-config/src/conf_lock.rs`：抽出按键获取的入口，`lock_group` 改为其薄封装（§13.2）
- [ ] 同上文件：补按键获取的单测，覆盖 V23 的两条判据（§15.2）

完成判据：`cargo test -p assistant-config` 通过，含 V21 既有用例与 V23 新增用例。

```gate-accept
wave: R0b
- name: 配置 crate 用例
  run: cargo test -p assistant-config
```

---

## R0c `ExtStore`（§4.1–§4.7、§15.2 V3–V13）

依赖：R0b。合入：可与 R0b 同批。

- [ ] `src-tauri/crates/assistant-config/src/lib.rs`：挂载新模块（§4.2）
- [ ] `src-tauri/crates/assistant-config/src/ext_conf.rs`：常量、文件名映射、标识符校验（§4.1、§4.5）
- [ ] 同上文件：错误枚举与显示实现（§4.7）
- [ ] 同上文件：`ExtStore::new` 与 `get`（§4.2 流程；读侧策略见 §4.4、§4.5；临时文件接管写回见 §4.2）
- [ ] 同上文件：`set`（§4.2 流程；限额口径见 §4.5）
- [ ] 同上文件：`delete`（§4.2 流程，含伴生临时文件）
- [ ] 同上文件：临时目录单测，覆盖 V3–V13（§15.2）

完成判据：`cargo test -p assistant-config` 通过，V3–V13 用例全绿。

```gate-accept
wave: R0c
- name: 配置 crate 用例
  run: cargo test -p assistant-config
```

---

## R1 登记与观测（§5.1–§5.5、§15.1 V1、§15.3 V30–V34 的静态部分）

依赖：R0c。合入：单独一批。

- [ ] `src-tauri/src/app_dirs/registry.rs`：枚举变体、`Owner` 项、计数常量与登记行（§5.1）
- [ ] `src-tauri/src/app_dirs/fs_stats.rs`：新增单层统计入口（§5.5）
- [ ] `src-tauri/src/cmd/storage/sample/rows.rs`：新增目录采样函数（§5.4）
- [ ] `src-tauri/src/cmd/storage/sample/collect.rs`：采样分派新增独立分支（§5.4）
- [ ] `src-tauri/src/cmd/storage/sample/cache.rs`：补算分派新增同形分支，与上一条逐条一致（§5.4）
- [ ] `src-tauri/src/cmd/storage/entries/decl.rs`：静态声明新增独立分支（§5.4）
- [ ] `src-tauri/src/cmd/storage/entries/eligibility.rs`：并入既有 or-pattern（§5.4）
- [ ] `src-tauri/src/cmd/storage/reclaim/execute.rs`：两处并入既有 or-pattern（§5.4）
- [ ] `src-tauri/src/cmd/storage/open_dir.rs`：单测条目调整（§5.4）

完成判据：`cargo test` 通过，含登记自检（V1）与装配契约（V2）。

```gate-accept
wave: R1
- name: Rust 全量用例
  run: cargo test
```

---

## R2 协议与命令（§6.1–§6.3、§4.7、§15.1 V2）

依赖：R1。合入：单独一批。

- [ ] `src-tauri/src/cmd/ext_conf.rs`：三个输入 / 输出 DTO（§6.2）
- [ ] 同上文件：三条命令、路径来源与错误前缀映射（§6.1、§4.7）
- [ ] `src-tauri/src/cmd/mod.rs`：挂载模块，不注册 conf applier（§6.3）
- [ ] `src-tauri/src/ipc.rs`：注册三条命令（§6.3）
- [ ] 命令层测试：错误分类与非法入参不落盘（§4.7）

完成判据：`cargo test` 通过，V2 通过。

```gate-accept
wave: R2
- name: Rust 全量用例
  run: cargo test
```

---

## R3 前端（§7.1–§7.2、§5.4 前端行、§15.3）

依赖：R2。合入：单独一批。

- [ ] `src/types/storage.contract.ts` 与扩展配置契约：`npm run contract:gen` 重生成，禁止手改（§5.4）
- [ ] `src/services/extConfService.ts`：三条服务函数（§7.1）
- [ ] `src/tools/framework/extConf.ts`：工具侧封装（§7.2）
- [ ] `src/settings/pages/storage/lexicon.ts`：词表补键（§5.4）
- [ ] `src/i18n/locales/zh-CN/settings.json`、`src/i18n/locales/en-US/settings.json`：条目名文案（§5.4）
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

---

## R4 首个接入方（可选）（§7.3、§16 OQ5）

依赖：R3。合入：归该工具自身批次，不进本文验收。

- [ ] 首个接入方落地（OQ5 定案后补落点；迁移约束见 §7.3）