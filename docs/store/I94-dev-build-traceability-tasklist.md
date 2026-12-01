# I94 任务清单 — 开发分支构建版本标记

- 状态：B1 已落地（余 1 项手工验收）；B2 已落地；B3 已落地；B4 已落地；B5 已落地（余手工验收）
- 日期：2026-12-01
- 规格：[I94-dev-build-traceability-spec](./I94-dev-build-traceability-spec.md)
- 批次关系：B1 与 B2 无文件重叠，可并行；B3 依赖 B2；B4 与 B5 依赖 B3 且互不重叠，可并行
- 顺序依据：规格 §11（阶段）
- 门禁块：围栏标记 `gate-accept`，入口 `scripts/gate.mjs`（用法 `node scripts/gate.mjs --help`），字段与校验规则以 `scripts/gate/core.mjs` 顶部注释为准

> 执行前必须读批次标题所指规格章节。条目只写落点与动作，判定与取值见规格。

---

## B1 版本单源收口（§5.1.1、J6、A6、A7）

依赖：无。

- [x] `src-tauri/tauri.conf.json`：删除 `version` 字段（J6）
- [x] `src-tauri/build.rs`：保持不含任何版本取值代码（J6 / X7）
- [x] `src-tauri/src/cmd/app.rs`：`get_app_version` 维持既有取值方式（J8）

完成判据：`tauri.conf.json` 无 `version` 键；`build.rs` 内无版本取值（A6）；产物版本跟随（A7）。

```gate-accept
wave: B1
- name: 配置合法
  run: npm run tauri -- info
- name: 版本跟随
  run: npm run tauri -- build
  manual: true
  note: A7：改 [package] version 后确认产物版本随之变化
```

> gate-result: B1 | 2026-12-01 20:17 | 未通过 · 跳过 1 · 执行 3/4 项 | 46.9s | base=996fb43b+dirty(14) · 自动生成行，请勿手动编辑；重复执行会原地替换本行

---

## B2 编译期 BUILD_TIME 注入（§5.1、I5、R1）

依赖：无（与 B1 无文件重叠）。

> 本批次已落地的 git 采集代码按 J5 / X5 删除，改为只保留 `BUILD_TIME`。

- [x] `src-tauri/build.rs`：删除 `BUILD_GIT_SHA` / `BUILD_GIT_BRANCH` / `BUILD_GIT_DIRTY` 注入与全部 `git` 调用（J5）
- [x] `src-tauri/build.rs`：删除 `.git` 监听与缺失 `.git` 的降级分支（J5）
- [x] `src-tauri/build.rs`：注入 `BUILD_TIME`（UTC ISO8601；同名环境变量优先）（§5.1）
- [x] `src-tauri/build.rs`：按 §5.1 重跑条件清单输出 3 项（含 `src` / `crates`）（§5.1 / R1）

完成判据：`build.rs` 内零 `git` 调用、零 git 注入常量；`cargo build -vv` 输出含 §5.1 的 3 条重跑条件；改 `src-tauri/src` 源后重编，`BUILD_TIME` 随之变化（I5）。

```gate-accept
wave: B2
- name: 编译
  run: cargo check
  cwd: src-tauri
- name: 重跑条件核对
  run: cargo build -vv
  cwd: src-tauri
  manual: true
  note: 核对输出中的重跑条件是否与 §5.1 清单一致
```

> gate-result: B2 | 2026-12-01 20:18 | 未通过 · 跳过 1 · 执行 3/4 项 | 11.1s | base=996fb43b+dirty(15) · 自动生成行，请勿手动编辑；重复执行会原地替换本行

---

## B3 契约、命令与派生纯函数（§3、§4、§5.2、J7、J8、G1–G3）

依赖：B2（需读取其注入常量）。

- [x] `src-tauri/crates/assistant-protocol/src/build_info.rs`：新建 `BuildInfoDto`，仅 `version` / `built_at` 两字段（§3.1）
- [x] `src-tauri/crates/assistant-protocol/src/lib.rs`：声明模块并加入 re-export（J7）
- [x] `src-tauri/crates/assistant-protocol/tests/protocol_bindings.rs`：`declarations` 数组登记、文件头 `use` 补入（J7）
- [x] `src-tauri/src/build_info.rs`：新建 `display_version` 纯函数与表驱动单测（§4.1 / G1）
- [x] `src-tauri/src/cmd/app.rs`：新增 `get_build_info` 命令，仅做组装（§5.2 / J8）
- [x] `src-tauri/src/ipc.rs`：`generate_handler!` 注册新命令（J7）

完成判据：`cargo test -p assistant-app build_info` 通过（A2）；契约生成物与源码同步（A3）；命令内无 `git` 调用与文件遍历（I3）；版本取值在 `assistant-app` 内完成（J8）。

```gate-accept
wave: B3
- name: 派生单测
  run: cargo test -p assistant-app build_info
  cwd: src-tauri
- name: 契约一致
  run: npm run contract:check
- name: 命令契约
  run: cargo test -p assistant-app --test command_contract
  cwd: src-tauri
```

> gate-result: B3 | 待执行 | 本行由 `npm run rust:gate` 执行后原地替换（通过与否都写）

---

## B4 前端呈现收口（§5.3、I4、A5、A6）

依赖：B3（需已生成的契约类型）。

- [x] `src/services/settingService.ts`：新增 `get_build_info` 调用封装（§5.3）
- [x] `src/settings/pages/AboutSettings.tsx`：改为消费单次命令结果，呈现版本与构建日期（本地时区、只到日）（§5.3）
- [x] `src/settings/core/field/fieldDefinitions.ts`：移除 `build_date` 定义，新增 `built_at` 字段定义（§5.3 / J4）
- [x] `src/i18n/locales/zh-CN/settings.json`：`about.field` 文案增删（§5.3）
- [x] `src/i18n/locales/en-US/settings.json`：`about.field` 文案增删，键集与 zh-CN 一致（§5.3）
- [x] `vite.config.ts`：删除 `__BUILD_DATE__` 的 `define` 项（J4）
- [x] `src/vite-env.d.ts`：删除 `__BUILD_DATE__` 声明（J4）
- [x] `src/settings/__tests__/fixtures/*.json`：快照 `build_date` → `built_at`（A5）
- [x] `scripts/gen-feature-assembly.mjs`、`docs/store/feature-gating-spec.md`：清除 `__BUILD_DATE__` 残留描述（A5）

完成判据：`wave` 内各命令通过；代码与活跃文档检索 `__BUILD_DATE__` 零命中（A5）；前端无 git 调用、无前缀拼接（I4）；About 页版本与 `Cargo.toml` 一致（A6）。

```gate-accept
wave: B4
- name: 类型检查
  run: npm run typecheck
- name: 门禁全链
  run: npm run check
```

> gate-result: B4 | 待执行 | 本行由 `npm run rust:gate` 执行后原地替换（通过与否都写）

---

## B5 启动日志与手工验收（§5.3、A4）

依赖：B3。

- [x] `src-tauri/src/boot/runner.rs`：启动首行打印 `Assistant <version> built at <built_at>`（§5.3）

完成判据：`wave` 内各命令通过；`dev` 下启动日志与 About 页版本一致且含 `-dev`；`tauri build` 产物版本无前缀（A4）。

```gate-accept
wave: B5
- name: 编译
  run: cargo check
  cwd: src-tauri
- name: 版本标记实测
  run: npm run tauri -- dev
  manual: true
  note: A4：dev 下显示 <version>-dev 与编译日期；release 产物无前缀
```

> gate-result: B5 | 待执行 | 本行由 `npm run rust:gate` 执行后原地替换（通过与否都写）