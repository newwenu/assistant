# I90 编排节点配置任务清单

- 状态：待执行
- 日期：2026-11-29
- 规格：[I90-agent-orchestration-node-config-spec](./I90-agent-orchestration-node-config-spec.md)
- 适用：[tasklist-writing-spec](./tasklist-writing-spec.md)

批次依赖：R0 → R1 → R2 → R3 → R4 → R5，单向，不可同批合入。R0 必须先合入：R1 一改 `SCHEMA_VERSION`，存量 v1 模板即不可加载，而 R0 提供列表容错与删除（规格 J18），缺它则编排页整页不可用（规格 R1）。R3 与 R4 都改编排页，合入顺序固定为 R3 先、R4 后。本文不含任何导出 / 备份能力（规格 J17 / X13），R0 亦不得新增此类方法。代码结构约束见规格 §15：本波只拆「模板会话」与「工具栏渲染」两块，先纯搬移后加功能，不新建子目录（K2 / K3 / K7）。

---

## R0 模板管理出口（§10 M1–M14、§4 P11–P12、§14 A10–A15、§15 K1–K8）

分两次提交：R0a 纯搬移（不改行为），R0b 功能（规格 K3 / K8）。搬移提交须单独通过门禁再进 R0b。

### R0a 纯搬移（无行为差异）

- [ ] `src/features/orchestration/useTemplateSession.ts`（新建）：从 `OrchestrationPage.tsx` 原样搬出模板列表 / 加载 / 切换 / 新建与草稿状态（§15 K3–K4）。
- [ ] `src/features/orchestration/OrchestrationToolbar.tsx`（新建）：从 `OrchestrationPage.tsx` 原样搬出工具栏渲染，全 props 进出（§15 K3–K4）。
- [ ] `src/features/orchestration/OrchestrationPage.tsx`：改为调用上述两块，行为与 props 语义不变（§15 K3）。
  - 完成判据：`npm run test` / `npm run typecheck` 与搬移前一致，无快照变化。

### R0b 功能

- [ ] `src-tauri/crates/assistant-storage/src/orchestration.rs`：增删除语句与原始行读取（§10 M1、M5）。
- [ ] `src-tauri/crates/assistant-orchestrator/src/template_compat.rs`（新建）：版本比对与原始 JSON 计数的纯函数（§15 K6）。
- [ ] `src-tauri/crates/assistant-orchestrator/src/template_store.rs`：增不校验的行读取入口与逐行兼容判定（§10 M1–M2）。
- [ ] `src-tauri/crates/assistant-orchestrator/src/template_store.rs`：增删除（§10 M4–M5）。
- [ ] `src-tauri/crates/assistant-protocol/src/orchestration.rs`：摘要 DTO 增字段、新增不兼容枚举（§4 P11–P12、§10 M3）。
- [ ] `src-tauri/src/adapters/orchestration/template.rs`：摘要映射改为兼容标记与可空计数（§10 M3）。
- [ ] `src-tauri/src/cmd/orchestration/template.rs`：新增删除命令，不新增导出命令（§10 M4、M6、J17）。
- [ ] `src-tauri/src/ipc.rs`：注册删除命令（§10 M6）。
- [ ] `npm run contract:gen`（§4 P10）。
  - 完成判据：`npm run contract:check` 零 diff。
- [ ] `src/features/orchestration/orchestration.service.ts`：增 `deleteTemplate`（§10 M6）。
- [ ] `src/features/orchestration/TemplateManagerModal.tsx`（新建）：表格、兼容状态列、打开/删除、删除二次确认（§10 M9–M11）。
- [ ] `src/features/orchestration/OrchestrationToolbar.tsx`：加「管理」按钮与不兼容数量角标，下拉只列兼容行（§10 M7–M8）。
- [ ] `src/features/orchestration/OrchestrationPage.tsx`：只做接线——`managerOpen` 开关与 `onOpen` / `onDelete` 派发、首屏态（§10 M11–M12、§15 K5）。
- [ ] `src/features/orchestration/orchestration.module.css`：管理按钮与弹窗内样式（§8 U11 口径，窄窗口只显示图标）。
- [ ] `src/i18n/locales/zh-CN/orch.json`、`src/i18n/locales/en-US/orch.json`：补齐键（§10 M13）。
- [ ] `src-tauri/crates/assistant-orchestrator/src/template_store.rs`、`template_compat.rs`：补列表容错与删除用例（§14 A10–A11）。
- [ ] `src/features/orchestration/__tests__/`：补首屏不兼容态、下拉过滤与「无导出方法」断言（§14 A12–A13）。
- [ ] `npm run i18n:index`。
  - 完成判据：`npm run i18n:index:check` 通过。

```gate-accept
wave: R0
- name: 存储与模板用例
  run: cargo test -p assistant-orchestrator
  cwd: src-tauri
- name: 应用层编译
  run: cargo check -p assistant-app
  cwd: src-tauri
- name: 契约零 diff
  run: npm run contract:check
- name: 类型
  run: npm run typecheck
- name: 定向用例
  run: npx vitest run src/features/orchestration/__tests__/
- name: 双语索引
  run: npm run i18n:index:check
```

---

## R1 契约与内核（§4 P1–P7、P10、§9 V1–V4）

- [ ] `src-tauri/crates/assistant-orchestrator/src/model.rs`：改版本常量（§4 P1）。
- [ ] `src-tauri/crates/assistant-protocol/src/orchestration.rs`：新增覆盖 DTO，参数 DTO 增字段（§4 P2–P5、P9）。
- [ ] `src-tauri/crates/assistant-orchestrator/src/compile.rs`：编译产物增字段并从 `params` 读取，按 §4 P7 调整 derive。
- [ ] `src-tauri/crates/assistant-orchestrator/src/port.rs`：启动规格增同名字段（§4 P7）。
- [ ] `src-tauri/src/adapters/orchestration/template.rs`：保存期覆盖校验，失败走 `issues`（§9 V1–V4）。
- [ ] `src-tauri/crates/assistant-orchestrator/src/compile.rs`：补版本门与覆盖透传用例（§14 A2）。
- [ ] `npm run contract:gen`（§4 P10）。
  - 完成判据：`npm run contract:check` 零 diff。
- [ ] `src/features/orchestration/draftOps.ts`、`src/features/orchestration/__tests__/draftOps.test.ts`、`draft.test.ts`、`cardKinds.test.ts`、`templateView.test.ts`：全量参数字面量补齐新键（§4 P4）。
  - 完成判据：`npm run typecheck` 通过。

```gate-accept
wave: R1
- name: 内核用例
  run: cargo test -p assistant-orchestrator
  cwd: src-tauri
- name: 应用层编译
  run: cargo check -p assistant-app
  cwd: src-tauri
- name: 契约零 diff
  run: npm run contract:check
- name: 类型
  run: npm run typecheck
```

---

## R2 装配收紧（§5 C1–C8、§6 S1–S7）

- [ ] `src-tauri/src/adapters/tool_assembly.rs`：新增收紧函数，装配入口增覆盖入参（§5、§6 S1–S3）。
- [ ] `src-tauri/src/adapters/orchestration/host.rs`：解码覆盖并传入装配（§6 S4、S6）。
- [ ] `src-tauri/src/adapters/tool_assembly.rs`：补收紧与无覆盖回归用例（§14 A3–A5）。

```gate-accept
wave: R2
- name: 装配用例
  run: cargo test -p assistant-app --lib tool_assembly
  cwd: src-tauri
- name: 编排用例
  run: cargo test -p assistant-orchestrator
  cwd: src-tauri
```

---

## R3 模板侧 UI（§8 U1–U5、U10–U11）

- [ ] `src/features/orchestration/NodeToolOverrideSection.tsx`（新建）：渲染覆盖区（§8 U1–U4）。
- [ ] `src/features/orchestration/ParamPanel.tsx`：装配新区块，按 §8 U1 只透传。
- [ ] `src/features/orchestration/draftOps.ts`：`setParams` 按 §8 U5 扩展合并。
- [ ] `src/features/orchestration/OrchestrationPage.tsx`：只做接线，注入覆盖区所需数据与参数回调，不新增职责（§8 U4、§15 K5）。
- [ ] `src/features/orchestration/orchestration.module.css`：新区块样式（§8 U11）。
- [ ] `src/i18n/locales/zh-CN/orch.json`、`src/i18n/locales/en-US/orch.json`：补齐键（§8 U10）。
- [ ] `src/features/orchestration/__tests__/draftOps.test.ts`：补覆盖合并用例（§14 A8）。
- [ ] `npm run i18n:index`。
  - 完成判据：`npm run i18n:index:check` 通过。

```gate-accept
wave: R3
- name: 定向用例
  run: npx vitest run src/features/orchestration/__tests__/
- name: 双语索引
  run: npm run i18n:index:check
- name: 类型
  run: npm run typecheck
- name: 视觉核对
  manual: true
  note: 覆盖区三态在编排页实际渲染
```

---

## R4 运行侧（§4 P8、§7 D1–D8、§8 U6–U9）

- [ ] `src-tauri/src/cmd/orchestration/origin.rs`：增工作区入参（§4 P8、§7 D6–D7）。
- [ ] `src/features/orchestration/orchestration.service.ts`：来源会话创建签名按 §8 U9 扩展。
- [ ] `src/features/orchestration/runForm.ts`：表单与下发值按 §8 U8、§7 D3 扩展。
- [ ] `src/features/orchestration/NodeSessionBindingSection.tsx`（新建）：节点会话区（§8 U6、§7 D5）。
- [ ] `src/features/orchestration/RunWorkspacePicker.tsx`（新建）：来源会话工作区（§8 U7、§7 D8）。
- [ ] `src/features/orchestration/RunPanel.tsx`：装配两个新区块（§8 U6–U7）。
- [ ] `src/features/orchestration/OrchestrationPage.tsx`：只做接线，注入绑定区所需数据并透传工作区，不新增职责（§8 U9、§7 D4、§15 K5）。
- [ ] `src/features/orchestration/__tests__/runPanel.test.ts`：补绑定与工作区映射用例（§14 A6、A8）。
- [ ] `src-tauri/src/cmd/orchestration/origin.rs`：补工作区合法 / 非法用例（§14 A7）。

```gate-accept
wave: R4
- name: 定向用例
  run: npx vitest run src/features/orchestration/__tests__/
- name: 来源会话用例
  run: cargo test -p assistant-app --lib origin
  cwd: src-tauri
- name: 类型
  run: npm run typecheck
- name: 视觉核对
  manual: true
  note: 重复绑定警告、目录回填、清除后回到未配置
```

---

## R5 门禁（§14 A9）

- [ ] 全量门禁通过（§14 A9）。
- [ ] `npm run docs:index -- --summary`：索引收录本文与规格。

```gate-accept
wave: R5
- name: 前端门禁
  run: npm run typecheck
- name: 格式与静态检查
  run: npm run lint
- name: 前端用例
  run: npm run test
- name: Rust 门禁
  run: npm run rust:gate
- name: 双语索引
  run: npm run i18n:index:check
- name: 契约零 diff
  run: npm run contract:check
```