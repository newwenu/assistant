# I91 任务清单 — 配置子目录收拢 `config/`

- 状态：B1–B6 已完成，A1–A5 通过；A6 待手工核对
- 日期：2026-11-30
- 规格：[I91-config-subdir-spec](./I91-config-subdir-spec.md)
- 合入约束：B1 → B2 → {B3, B4, B5, B6} → B7；B3/B4/B5/B6 可同批合入，B7 最后

> 执行前必须读批次标题所指规格章节。条目只写落点与动作，判定与取值见规格。

---

## B1 常量与默认落点（§0、§4.1–4.2）

依赖：无。合入：单独一批。

- [x] `src-tauri/crates/assistant-config/src/constant.rs`：新增配置子目录名常量（§4.1）
- [x] `src-tauri/crates/assistant-config/src/json_config.rs`：`get_conf_dir()` 追加子目录（§4.2）
- [x] `src-tauri/crates/assistant-config/src/conf_group.rs`：核对默认实现随 `conf_dir_root()` 生效，必要时只补注释（§4.2）

完成判据：`cargo build -p assistant-config` 通过。

```
wave: B1
- name: 编译配置 crate
  run: cargo build -p assistant-config
```

---

## B2 受管登记表（§1 J5–J6、§4.3）

依赖：B1。合入：单独一批。

- [x] `src-tauri/src/app_dirs/registry.rs`：三条配置条目的 `key` 与 `segments` 调整（§4.3）
- [x] `src-tauri/src/app_dirs/registry.rs`：`OWNER_DECLARED_SEGMENTS` 收缩（§4.3）
- [x] `src-tauri/src/app_dirs/registry.rs`：`validate_registry` 文档注释同步（§4.3）

完成判据：`cargo test --lib app_dirs::registry` 通过（含 `registry_is_consistent` 自检）。

```
wave: B2
- name: 登记表自检
  run: cargo test --lib app_dirs::registry
```

---

## B3 注释与前端词表（§4.4、§4.6）

依赖：B2。合入：可与 B4/B5/B6 同批。

- [x] `src-tauri/src/cmd/storage/sample/rows.rs`：`sample_config_file` 文档注释同步（§4.4）
- [x] `src/settings/pages/storage/lexicon.ts`：`ENTRY_NAME_KEYS` 左键调整（§4.6）

完成判据：`npm run typecheck` 通过（类型在 B5 重生成后闭合）。

---

## B4 测试简化与补强（§5）

依赖：B2。合入：可与 B3/B5/B6 同批。

- [x] `src-tauri/src/app_dirs/roots.rs`：`with_bases_places_config_entries_on_data_base` 按 `§5.1 V1` 调整
- [x] `src-tauri/src/cmd/storage/open_dir.rs`：`openable_keys_resolve_to_segment_paths` 按 `§5.1 V2` 调整
- [x] `src-tauri/src/app_dirs/registry.rs`：`segments_first_matches_roots_getters` 补三条配置映射（`§5.2 V4`）
- [x] `src-tauri/tests/storage_inventory.rs`：`config_files_are_declared_and_reconciled` 按 `§5.2 V5` 重写
- [x] `src-tauri/src/cmd/storage/sample/rows.rs`：`config_sample_follows_config_base_not_data_base` 按 `§5.2 V6` 调整
- [x] `src-tauri/src/app_dirs/registry.rs`：`openable_set_is_locked` 按 `§5.2 V7` 调整
- [x] `src/settings/pages/storage/__tests__/entryBlocks.test.ts`、`entryOpenDir.test.ts`：`CORE_KEYS` 按 `§5.1 V3` 派生
- [x] `src-tauri/crates/assistant-config/tests/app_conf.rs`、`orb_conf.rs`：按 `§5.3` 收紧 `get_conf_dir` 断言

完成判据：`cargo test` 与 `npx vitest run src/settings/pages/storage/` 通过。

```
wave: B4
- name: Rust 全量用例
  run: cargo test
- name: 存储页前端用例
  run: npx vitest run src/settings/pages/storage/
```

---

## B5 契约重生成（§4.6 生成物）

依赖：B2。合入：可与 B3/B4/B6 同批。

- [x] `src/types/storage.contract.ts`：`npm run contract:gen` 重生成 `STORAGE_ENTRY_IDS`

完成判据：生成物含三条新 `key`，且无手改痕迹。

```
wave: B5
- name: 生成契约
  run: npm run contract:gen
```

---

## B6 文档同步（§6）

依赖：B2。合入：可与 B3/B4/B5 同批。

- [x] `docs/ARCHITECTURE.md` §5.2：目录树同步（`§6 D1`）
- [x] `docs/store/I27-tool-data-store-spec.md`：按 `§6 D2` 同步
- [x] `docs/CODE-INDEX.md`：`npm run docs:index -- --summary` 重生成（`§6 D3`）

完成判据：I27 中不再出现与 I91 冲突的旧结论（`§6` 末尾判据）。

---

## B7 门禁（§8）

依赖：B1–B6 全部完成。合入：最后一批。

- [x] 跑 `§8 A1–A5` 全部判据
- [ ] 执行 `§8 A6` 手工核对

```
wave: B7
- name: Rust 全量用例
  run: cargo test
- name: 类型检查
  run: npm run typecheck
- name: 存储页前端用例
  run: npx vitest run src/settings/pages/storage/
- name: 手工核对落点
  manual: true
  note: §8 A6
```