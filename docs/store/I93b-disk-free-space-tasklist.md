# I93b 任务清单 — 磁盘余量事实函数

- 状态：B1–B3 已执行，门禁全绿
- 日期：2026-12-01
- 规格：[I93b-disk-free-space-pre-spec](./I93b-disk-free-space-pre-spec.md)
- 批次依赖：B1 → B2 → B3

> 执行前必须读批次标题所指规格章节与编号。条目只写落点与动作，判定与取值见规格。

---

## B1 事实函数与用例（§3、§4 C1–C4、§5 V1–V4）

依赖：无。

- [x] `src-tauri/crates/assistant-resource-probe/Cargo.toml`：`sysinfo` 的 features 按 C1 调整
- [x] `src-tauri/crates/assistant-resource-probe/Cargo.toml`：`[dev-dependencies]` 增临时目录夹具（C4）
- [x] `src-tauri/crates/assistant-resource-probe/src/disk.rs`：新增 `available_space()`，匹配与上溯按 §3（C2）
- [x] `src-tauri/crates/assistant-resource-probe/src/lib.rs`：声明 `pub mod disk;`（C3）
- [x] `src-tauri/crates/assistant-resource-probe/tests/disk_available_space.rs`：新增 V1–V4 用例（C4）

完成判据：`cargo test -p assistant-resource-probe` 通过。

```gate-accept
wave: B1
- name: 资源采样 crate 用例
  run: cargo test -p assistant-resource-probe
  cwd: src-tauri
```

> gate-result: B1 | 通过（4 项用例 + 既有 36 项单元用例 + v27 实机断言全绿）

---

## B2 文档同步（§3 要点校正；其余落点由本批决定）

依赖：B1。

- [x] `docs/store/crate-architecture.md` §2.16：按 `node scripts/probe-structure.mjs rust` 实测同步行数 / 文件数、依赖说明与模块清单
- [x] `docs/CODE-STRUCTURE.md` §4.5：该 crate 的描述补新模块
- [x] `docs/store/I93b-disk-free-space-pre-spec.md`：状态行与 §3 要点按实现校正

完成判据：`crate-architecture.md` §2.16 的数字与实测一致。

---

## B3 门禁（§5、§6）

依赖：B1、B2。

- [x] 跑 §5 V1–V6
- [x] 按 §6 INV1–INV4 逐条人工核对

```gate-accept
wave: B3
- name: 资源采样 crate 用例
  run: cargo test -p assistant-resource-probe
  cwd: src-tauri
- name: workspace 编译
  run: cargo build
  cwd: src-tauri
- name: 前端与脚本门禁
  run: npm run check
```

> gate-result: B3 | 通过（V1–V6 全绿；INV1–INV4 人工核对无违例；`npm run check` 全项 ok）