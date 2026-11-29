# I88 — 便签工具任务清单

| 项 | 值 |
|---|---|
| 日期 | 2026-11-29 |
| 类型 | 执行台账 |
| 口径 | [I88-notes-tool-spec](./I88-notes-tool-spec.md)（冲突时以规格为准） |
| 用法 | 每批次结束勾选并把实测结果写回本清单；未勾选项不得视为已完成 |

批次、判定、不变式、排除项、验收一律沿用规格编号（`R0`–`R3` / `D` / `INV` / `X` / `V`）。本清单只记录「改哪个文件、做什么动作、何时算完成」，不复述取值与判定理由。

外部前置：`R1` 依赖 **I27 R0 / R1 / R2** 合入（规格 `E4`）。I27 未落地时仅 `R0` 可推进；`R1`–`R3` 不得开始，也不得用临时自建读写替代 I27 的五个命令（`D2`）。

---

## R0 骨架与登记（规格 §8 `E1`–`E8`、§7.1、§8.1；验收 `V1`–`V3`、`V24`）

依赖：无。合入：`R0` 单独一次提交，可独立合入（合入后工具箱出现空壳便签）。不得与 `R1`–`R3` 同批：`R0` 承载全局门禁的同步改动，先落才能让后续批次的每次检查可判读。完成判据：本批 `gate-accept` 全绿。

- [ ] R0-1 新建 `src/tools/notes/meta.ts`：按 `N1` 建立 `defineTool` 入参
- [ ] R0-2 新建 `src/tools/notes/index.tsx`：空壳内容组件，只渲染占位文案，不含列表、编辑器与状态
- [ ] R0-3 新建 `src/tools/notes/notesStore.ts`：按 §6.1 声明状态类型并导出初始 store，不实现动作
- [ ] R0-4 `src/i18n/locales/zh-CN/tools.json`、`src/i18n/locales/en-US/tools.json`：补全 `tools.notes` 对象
- [ ] R0-5 跑 `npm run i18n:index`
- [ ] R0-6 `src/features/__tests__/toolRegistryOrder.test.ts`：同步 `CORE_ORDER` 插入位置与两处数量
- [ ] R0-7 `src/tools/__tests__/categories.test.ts`：补 `EXPECTED_CATEGORIES` 条目
- [ ] R0-8 `src/tools/__tests__/miniNavigate.test.ts`：补 `notes` 用例
- [ ] R0-9 门禁：见下方 `gate-accept`

```gate-accept
wave: R0
- name: 静态门禁
  run: npm run check
- name: 全量用例
  run: npm run test
- name: 改动面
  manual: true
  note: `git --no-pager diff --name-only` 结果不含 §8 `E7` 列出的文件（§13.1 `V3`）
- name: 工具箱与分类
  manual: true
  note: 打开工具箱确认便签出现且分类为 productivity；mini 启动器点便签窗口不展开、非 `miniFriendly` 页仍弹 `mini.page_unsupported`（§13.3 `V24`）
```

---

## R1 存储层（规格 §4.1–§4.4、§5.1、§5.6、§6.2；验收 `V4`–`V8`、`V22`）

依赖：`R0` 完成，且 I27 R0–R2 已合入。合入：`R1` 单独一次提交。完成判据：本批 `gate-accept` 全绿。

- [ ] R1-1 新建 `src/tools/notes/notesShard.ts`：实现分片文件名与序号的互转
- [ ] R1-2 同文件：实现分片分配
- [ ] R1-3 同文件：实现三条派生
- [ ] R1-4 同文件：按 §5.1 第 4 步实现分片解析与条目校验
- [ ] R1-5 新建 `src/tools/notes/notes.service.ts`：实现薄服务层入口
- [ ] R1-6 同文件：实现加载
- [ ] R1-7 同文件：接 `defineToolStorage` 读写 `prefs.json`
- [ ] R1-8 同文件：实现错误映射
- [ ] R1-9 新建 `src/tools/notes/__tests__/notesShard.test.ts`：按 §13.2 `V4`–`V6`、`V8` 建立用例
- [ ] R1-10 新建 `src/tools/notes/__tests__/notes.service.test.ts`：按 §13.2 `V7` 建立用例，mock `toolDataService`
- [ ] R1-11 门禁：见下方 `gate-accept`

```gate-accept
wave: R1
- name: 分片用例
  run: npx vitest run src/tools/notes/__tests__/notesShard.test.ts
- name: 服务用例
  run: npx vitest run src/tools/notes/__tests__/notes.service.test.ts
- name: 静态门禁
  run: npm run check
- name: 明文落盘
  manual: true
  note: 存储页「打开目录」后可见分片明文（§13.3 `V22`，需 I27 `E20` 已落地）
```

---

## R2 状态与交互（规格 §4.1 排序、§6.1、§6.3、§5.3–§5.5、§8.2；验收 `V9`–`V13`）

依赖：`R1` 完成。合入：`R2` 单独一次提交，不得与 `R1` 同批（无落点可测时 `flush` 与列表操作的用例只能空转）。完成判据：本批 `gate-accept` 全绿。

- [ ] R2-1 `src/tools/notes/notesStore.ts`：实现状态动作与不变式
- [ ] R2-2 同文件：实现防抖与全部 flush 触发点
- [ ] R2-3 同文件：实现 `flush`
- [ ] R2-4 同文件：实现列表操作
- [ ] R2-5 同文件：用 `notesShard.ts` 的派生排序生成可见列表
- [ ] R2-6 同文件：按 `D17` 维护 `scrollTops`
- [ ] R2-7 新建 `src/tools/notes/NotesList.tsx`：按 §6.2 实现列表区
- [ ] R2-8 同文件：实现列表区交互规则
- [ ] R2-9 同文件：实现工具内快捷键
- [ ] R2-10 同文件：实现行内命中高亮
- [ ] R2-11 新建 `src/tools/notes/NotesEditor.tsx`：按 §6.2 实现编辑器
- [ ] R2-12 同文件：实现编辑器头元信息、保存状态与错误条
- [ ] R2-13 `src/tools/notes/index.tsx`：按 §6.2 挂载 `ensureLoaded` 并装配列表与编辑器；布局派生留给 `R3`
- [ ] R2-14 `src/tools/notes/NotesList.tsx`、`src/tools/notes/NotesEditor.tsx`：落地 DOM 标识
- [ ] R2-15 新建 `src/tools/notes/__tests__/notesStore.test.ts`：按 §13.2 `V9`–`V13` 建立用例，用假计时器
- [ ] R2-16 门禁：见下方 `gate-accept`

```gate-accept
wave: R2
- name: store 用例
  run: npx vitest run src/tools/notes/__tests__/notesStore.test.ts
- name: 静态门禁
  run: npm run check
```

---

## R3 布局与视觉（规格 §7.2–§7.4、§6.3 滚动位置、§11 `TBR1`–`TBR6`；验收 `V14`–`V23`、`V25`–`V28`）

依赖：`R2` 完成。合入：`R3` 单独一次提交，不得与 `R2` 同批（先让行为可跑，再叠样式，才能把行为缺陷与视觉缺陷分开判读）。完成判据：本批 `gate-accept` 全绿。

- [ ] R3-1 新建 `src/tools/notes/notes.module.css`：实现双栏尺寸与高度约束
- [ ] R3-2 同文件：实现单栏与视图切换控件
- [ ] R3-3 同文件：实现视觉表全部行项
- [ ] R3-4 `src/tools/notes/index.tsx`：按 §6.2 实现 `ResizeObserver` 驱动的 `compact` 派生
- [ ] R3-5 `src/tools/notes/NotesEditor.tsx`：实现滚动位置的记录与恢复
- [ ] R3-6 回填 `TBR1`–`TBR6`：逐项实测并改对应小节
  - 完成判据：§11 各行均有实测结论，且所指小节已同步
- [ ] R3-7 门禁：见下方 `gate-accept`

```gate-accept
wave: R3
- name: 静态门禁
  run: npm run check
- name: 全量用例
  run: npm run test
- name: 改动面
  manual: true
  note: `git --no-pager diff --name-only` 结果不含 §8 `E7` 列出的文件（§13.1 `V3`）
- name: 手工验收
  manual: true
  note: 按 §13.3 `V14`–`V23`、`V25`–`V28` 逐条走查（`V22` 需 I27 的 `E20` 已落地；`V24` 已在 R0 走查）
```

---

## 验收对照

| 验收 | 条目 |
|---|---|
| `V1` | R0-9 |
| `V2` | R3-7 |
| `V3` | R0-9 / R3-7 |
| `V4` / `V5` / `V6` / `V8` | R1-9 |
| `V7` | R1-10 |
| `V9` / `V10` / `V11` / `V12` / `V13` | R2-15 |
| `V14`–`V23` / `V25`–`V28` | R3-7 |
| `V24` | R0-9 |