# I88 — 便签工具任务清单

| 项 | 值 |
|---|---|
| 日期 | 2026-11-29 |
| 类型 | 执行台账 |
| 口径 | [I88-notes-tool-spec](./I88-notes-tool-spec.md)（冲突时以规格为准） |
| 用法 | 每批次结束勾选并把实测结果写回本清单；未勾选项不得视为已完成 |

批次、判定、不变式、排除项、验收一律沿用规格编号（`R0`–`R3` / `D` / `INV` / `X` / `V`）。本清单只记录「改哪个文件、做什么动作、何时算完成」，不复述取值与判定理由。

外部前置：`R1` 的偏好半边依赖 **I27 R0–R3** 合入（规格 `E12`）；条目半边不依赖 I27。I27 未落地时 `R0` 与 `R1` 的条目半边可推进，`R1` 整体验收与 `R2`–`R3` 不得开始，也不得用临时自建读写替代 I27 的偏好三命令（`D2`）。

---

## R0 特性装配与骨架（规格 §8 `E1`–`E11`、§7.1、§8.1；验收 `V1`、`V3`、`V24`、`V26`）

依赖：无。合入：`R0` 单独一次提交，可独立合入（合入后开启态工具箱出现空壳便签，关闭态无任何痕迹）。不得与 `R1`–`R3` 同批：`R0` 承载全局机器化门禁的同步改动（`coreBoundary` 要求每个已声明特性立刻具备完整装配点），先落才能让后续批次的每次检查可判读。完成判据：本批 `gate-accept` 全绿。

- [ ] R0-1 `config/features.json`：登记 `notes` 特性（`E11`）
- [ ] R0-2 `config/presets.json`：`full` 与新增的 `notes-only` 预置登记（`E11`）
- [ ] R0-3 新建 `src-tauri/crates/assistant-notes/Cargo.toml` 与 `src-tauri/crates/assistant-notes/src/lib.rs`：crate 骨架，仅导出面占位（`E10`）
- [ ] R0-4 `src-tauri/Cargo.toml`：workspace `members` 与 `[features]` 条目（`E11`）
- [ ] R0-5 新建 `src-tauri/src/feature_plugins/notes_plugin.rs`：插件骨架（`E11`）
- [ ] R0-6 `src-tauri/src/feature_plugins/mod.rs`：声明插件模块（`E11`）
- [ ] R0-7 `src-tauri/src/feature_mounts.rs`：`MOUNTS` 登记 `notes`（`E11`）
- [ ] R0-8 新建 `src-tauri/capabilities/notes.json`、`src-tauri/permissions/notes/default.toml`（`E11`）
- [ ] R0-9 `src-tauri/src/cmd/mod.rs`：新增特性声明行（`E11`、`INV16`）
- [ ] R0-10 新建 `src/features/notes/module.ts`（`E2`、`E11`）
- [ ] R0-11 `src/features/registry.ts`：条件动态导入（`E2`、`E11`）
- [ ] R0-12 `src/vite-env.d.ts`：特性全局声明（`E11`）
- [ ] R0-13 `src/features/__tests__/coreBoundary.test.ts`：三张手工表登记与足迹豁免（`E11`）
- [ ] R0-14 `.github/workflows/ci.yml`：特性 lane、关闭态探针与 slim 构建（`E11`）
- [ ] R0-15 新建 `src/features/notes/tool/meta.ts`：按 §7.1 建立 `defineTool` 入参
- [ ] R0-16 新建 `src/features/notes/tool/index.tsx`：空壳内容组件，只渲染占位文案，不含列表、编辑器与状态
- [ ] R0-17 新建 `src/features/notes/tool/notesStore.ts`：按 §6.1 声明状态类型并导出初始 store，不实现动作
- [ ] R0-18 `src/i18n/locales/zh-CN/tools.json`、`src/i18n/locales/en-US/tools.json`：补全 `tools.notes` 对象（`E4`）
- [ ] R0-19 跑 `npm run i18n:index`（`E4`）
- [ ] R0-20 `src/features/__tests__/toolRegistryOrder.test.ts`：同步两处顺序与数量（`E5`）
- [ ] R0-21 `src/tools/__tests__/categories.test.ts`：补分类断言（`E6`）
- [ ] R0-22 `src/tools/__tests__/miniNavigate.test.ts`：补特性工具用例（`E8`）
- [ ] R0-23 门禁：见下方 `gate-accept`

```gate-accept
wave: R0
- name: 静态门禁
  run: npm run check
- name: 全量用例
  run: npm run test
- name: 特性编译
  run: cargo check -p assistant-app --no-default-features --features notes
- name: 装配契约
  run: cargo test --test assembly_contract
- name: 改动面
  manual: true
  note: `git --no-pager diff --name-only` 结果不含 §8 `E7` 列出的文件（§13.1 `V3`）
- name: 工具箱与分类
  manual: true
  note: 开启态确认便签出现、分类与顺序符合 §13.3 `V24`
- name: slim 构建
  manual: true
  note: 按 §13.3 `V26` 走查 slim 产物
```

---

## R1 存储层（规格 §4.1–§4.4、§5.1、§5.6、§6.2；验收 `V4`–`V8`、`V25`、`V28`）

依赖：`R0` 完成；偏好半边另依赖 I27 R0–R3（`E12`）。合入：`R1` 单独一次提交。完成判据：本批 `gate-accept` 全绿。

- [ ] R1-1 新建 `src-tauri/crates/assistant-notes/src/notes.rs`：按 §4.2 建立 schema 与动作集
- [ ] R1-2 同文件：补内联单测
- [ ] R1-3 新建 `src-tauri/crates/assistant-notes/src/storage_section.rs`：按 §3.1 自述受管条目
- [ ] R1-4 新建 `src-tauri/crates/assistant-notes/src/db.rs`：按 §4.2 打开库文件
- [ ] R1-5 `src-tauri/crates/assistant-notes/src/lib.rs`：落地导出面（`E10`）
- [ ] R1-6 `src-tauri/src/feature_plugins/notes_plugin.rs`：按 §8 `E10` 实现 `on_setup`、状态托管、分区注册与命令挂载
- [ ] R1-7 新建 `src-tauri/src/cmd/notes/mod.rs` 及各命令：按 §8 `E10` 建立命令组
- [ ] R1-8 新建 `src-tauri/crates/assistant-protocol/src/notes.rs`：wire 类型（`E9`）
- [ ] R1-9 `src-tauri/crates/assistant-protocol/src/lib.rs`、`src-tauri/crates/assistant-protocol/tests/protocol_bindings.rs`：两处注册（`E9`）
- [ ] R1-10 跑 `npm run contract:gen`（`E9`）
- [ ] R1-11 新建 `src/features/notes/tool/notesDerive.ts`：按 §4.1 实现派生
- [ ] R1-12 新建 `src/features/notes/tool/notes.service.ts`：按 §6.2 建立服务层，偏好接 §4.4
- [ ] R1-13 新建 `src/features/notes/__tests__/notesDerive.test.ts`：按 §13.2 `V5`、`V6`、`V8` 建立用例
- [ ] R1-14 新建 `src/features/notes/__tests__/notes.service.test.ts`：按 §13.2 `V7` 建立用例，mock 命令层
- [ ] R1-15 门禁：见下方 `gate-accept`

```gate-accept
wave: R1
- name: crate 用例
  run: cargo test -p assistant-notes
- name: 装配契约
  run: cargo test --test assembly_contract
- name: 契约生成
  run: npm run contract:gen
- name: 生成物无 diff
  manual: true
  note: `git status` 无生成物 diff（§13.1 `V4`）
- name: 派生用例
  run: npx vitest run src/features/notes/__tests__/notesDerive.test.ts
- name: 服务用例
  run: npx vitest run src/features/notes/__tests__/notes.service.test.ts
- name: 静态门禁
  run: npm run check
```

---

## R2 状态与交互（规格 §5.1、§5.3–§5.6、§6.1、§6.3、§4.1 排序；验收 `V9`–`V13`）

依赖：`R1` 完成（含偏好半边）。合入：`R2` 单独一次提交，不得与 `R1` 同批（无落点可测时 `flush` 与列表操作的用例只能空转）。完成判据：本批 `gate-accept` 全绿。

- [ ] R2-1 `src/features/notes/tool/notesStore.ts`：按 §6.1 实现状态动作与不变式
- [ ] R2-2 同文件：按 §5.5 实现防抖与全部 flush 触发点
- [ ] R2-3 同文件：按 §5.3 实现 `flush`
- [ ] R2-4 同文件：按 §5.4 实现列表操作
- [ ] R2-5 同文件：按 §5.1 实现加载
- [ ] R2-6 同文件：按 §5.6 实现错误映射
- [ ] R2-7 同文件：按 `D17` 维护 `scrollTops`
- [ ] R2-8 同文件：按 §4.1 派生生成可见列表
- [ ] R2-9 新建 `src/features/notes/tool/NotesList.tsx`：按 §6.2 实现列表区
- [ ] R2-10 同文件：按 §6.3 实现列表区交互规则
- [ ] R2-11 新建 `src/features/notes/tool/NotesEditor.tsx`：按 §6.2 实现编辑器
- [ ] R2-12 同文件：按 §6.3 实现编辑器头元信息、保存状态与错误条
- [ ] R2-13 `src/features/notes/tool/index.tsx`：按 §6.2 挂载加载并装配列表与编辑器；布局派生留给 `R3`
- [ ] R2-14 `src/features/notes/tool/NotesList.tsx`、`src/features/notes/tool/NotesEditor.tsx`：按 `D16` 落地 DOM 标识
- [ ] R2-15 新建 `src/features/notes/__tests__/notesStore.test.ts`：按 §13.2 `V9`–`V13` 建立用例，用假计时器
- [ ] R2-16 门禁：见下方 `gate-accept`

```gate-accept
wave: R2
- name: store 用例
  run: npx vitest run src/features/notes/__tests__/notesStore.test.ts
- name: 静态门禁
  run: npm run check
```

---

## R3 布局与视觉（规格 §7.2–§7.4、§6.3 滚动位置、§11 `TBR1`–`TBR6`；验收 `V14`–`V23`、`V27`–`V29`）

依赖：`R2` 完成。合入：`R3` 单独一次提交，不得与 `R2` 同批（先让行为可跑，再叠样式，才能把行为缺陷与视觉缺陷分开判读）。完成判据：本批 `gate-accept` 全绿。

- [ ] R3-1 新建 `src/features/notes/tool/notes.module.css`：按 §7.2 实现双栏尺寸与高度约束
- [ ] R3-2 同文件：按 §7.3 实现单栏与视图切换控件
- [ ] R3-3 同文件：按 §7.4 实现视觉表全部行项
- [ ] R3-4 `src/features/notes/tool/index.tsx`：按 `D10` 实现 `compact` 派生
- [ ] R3-5 `src/features/notes/tool/NotesEditor.tsx`：按 §6.3 实现滚动位置的记录与恢复
- [ ] R3-6 回填 `TBR1`–`TBR6`：逐项实测并改对应小节
  - 完成判据：§11 各行均有实测结论，且所指小节已同步
- [ ] R3-7 门禁：见下方 `gate-accept`

```gate-accept
wave: R3
- name: 静态门禁
  run: npm run check
- name: 全量用例
  run: npm run test
- name: 后端全量
  run: cargo test
- name: 改动面
  manual: true
  note: `git --no-pager diff --name-only` 结果不含 §8 `E7` 列出的文件（§13.1 `V3`）
- name: 手工验收
  manual: true
  note: 按 §13.3 `V14`–`V23`、`V27`–`V29` 逐条走查（`V24`、`V26` 已在 R0 走查）
```

---

## 验收对照

| 验收 | 条目 |
|---|---|
| `V1` | R0-23 |
| `V2` | R3-7 |
| `V3` | R0-23 / R3-7 |
| `V4` | R1-10 / R1-15 |
| `V5` / `V6` / `V8` | R1-13 |
| `V7` | R1-14 |
| `V9` / `V10` / `V11` / `V12` / `V13` | R2-15 |
| `V14`–`V23` / `V27`–`V29` | R3-7 |
| `V24` / `V26` | R0-23 |
| `V25` | R1-15 |