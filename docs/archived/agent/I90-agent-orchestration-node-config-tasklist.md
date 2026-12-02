# I90 编排节点配置任务清单

- 状态：已执行
- 日期：2026-11-30
- 规格：[I90-agent-orchestration-node-config-spec](./I90-agent-orchestration-node-config-spec.md)
- 适用：[tasklist-writing-spec](../../store/tasklist-writing-spec.md)

批次依赖：R0 → R1 → R2 → R3 → R4 → R5，单向，不可同批合入（规格 §16 O0–O4、§1 J18）。R0 内部先 R0a 后 R0b；R3 先于 R4（规格 §16 O4）。

---

## R0 模板管理出口与界面（§10 M1–M14、§4 P11–P12、§14 A10–A16、§15 K1–K8、§1 J17–J19）

### R0a 纯搬移（§15 K3–K4）

- [x] `src/features/orchestration/useTemplateSession.ts`（新建）：从 `OrchestrationPage.tsx` 搬出模板会话与草稿状态（§15 K4）。
- [x] `src/features/orchestration/OrchestrationToolbar.tsx`（新建）：从 `OrchestrationPage.tsx` 搬出工具栏渲染（§15 K4）。
- [x] `src/features/orchestration/OrchestrationPage.tsx`：改为调用上述两块（§15 K3）。
  - 检查点：`npm run typecheck`、`npm run test` 通过。

### R0b 功能（§10 M1–M14、§4 P11–P12、§14 A10–A15、§15 K5–K7、§8 U11）

- [x] `src-tauri/crates/assistant-storage/src/orchestration.rs`：增删除语句（§10 M5）。
- [x] `src-tauri/crates/assistant-orchestrator/src/template_compat.rs`（新建）：新增兼容判定模块（§15 K6）。
- [x] `src-tauri/crates/assistant-orchestrator/src/template_store.rs`：增列表容错入口（§10 M1）。
- [x] `src-tauri/crates/assistant-orchestrator/src/template_store.rs`：增删除（§10 M5）。
- [x] `src-tauri/crates/assistant-protocol/src/orchestration.rs`：模板摘要 DTO 增字段（§4 P11、§10 M3）。
- [x] `src-tauri/crates/assistant-protocol/src/orchestration.rs`：新增不兼容枚举（§4 P12、§10 M2）。
- [x] `src-tauri/src/adapters/orchestration/template.rs`：摘要映射随 DTO 变更（§10 M3）。
- [x] `src-tauri/src/cmd/orchestration/template.rs`：新增删除命令（§10 M4、M6）。
- [x] `src-tauri/src/ipc.rs`：注册删除命令（§10 M6）。
- [x] `src/types/protocol.contract.ts`、`src/types/commands.contract.ts`：经 `npm run contract:gen` 重新生成（§4 P10）。
- [x] `src/features/orchestration/orchestration.service.ts`：增 `deleteTemplate`（§10 M6）。
- [x] `src/features/orchestration/TemplateManagerModal.tsx`（新建）：模板管理弹窗（§10 M9–M11）。
- [x] `src/features/orchestration/OrchestrationToolbar.tsx`：增管理入口（§10 M7–M8）。
- [x] `src/features/orchestration/useTemplateSession.ts`：增首屏模板选择（§10 M12）。
- [x] `src/features/orchestration/OrchestrationPage.tsx`：接线模板管理（§10 M11–M12、§15 K5）。
- [x] `src/features/orchestration/orchestration.module.css`：管理按钮与弹窗样式（§8 U11）。
- [x] `src/i18n/locales/zh-CN/orch.json`、`src/i18n/locales/en-US/orch.json`：补齐键（§10 M13）。
- [x] `src/i18n/locales/index.generated.ts`：经 `npm run i18n:index` 重新生成（§10 M13）。
- [x] `src-tauri/crates/assistant-orchestrator/tests/template_store.rs`（新建）：补 §14 A10–A11 用例。
- [x] `src/features/orchestration/__tests__/templateManager.test.ts`（新建）：补 §14 A12–A13、A16 用例。
- [x] `src/services/__tests__/commandNames.test.ts`：补 §14 A12 用例。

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
  run: npx vitest run src/features/orchestration/__tests__/ src/services/__tests__/commandNames.test.ts
- name: 双语索引
  run: npm run i18n:index:check
```

---

## R1 契约与内核（§4 P1–P7、P10、§9 V1–V4）

- [x] `src-tauri/crates/assistant-orchestrator/src/model.rs`：改版本常量与加载门（§4 P1）。
- [x] `src-tauri/crates/assistant-protocol/src/orchestration.rs`：新增覆盖 DTO（§4 P2–P3、P9）。
- [x] `src-tauri/crates/assistant-protocol/src/orchestration.rs`：参数 DTO 增字段（§4 P4）。
- [x] `src-tauri/crates/assistant-orchestrator/src/compile.rs`：编译产物增覆盖字段（§4 P7）。
- [x] `src-tauri/crates/assistant-orchestrator/src/port.rs`：启动规格增同名字段（§4 P7）。
- [x] `src-tauri/src/adapters/orchestration/template.rs`：保存期校验覆盖（§9 V1–V4）。
- [x] `src-tauri/crates/assistant-orchestrator/tests/compile.rs`：补 §14 A2 用例。
- [x] `src/types/protocol.contract.ts`、`src/types/commands.contract.ts`：经 `npm run contract:gen` 重新生成（§4 P10）。
- [x] `src/features/orchestration/draftOps.ts`、`src/features/orchestration/__tests__/draftOps.test.ts`、`src/features/orchestration/__tests__/draft.test.ts`、`src/features/orchestration/__tests__/cardKinds.test.ts`、`src/features/orchestration/__tests__/templateView.test.ts`：参数字面量补齐新键（§4 P4）。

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

- [x] `src-tauri/src/adapters/tool_assembly.rs`：新增收紧函数（§5 C1–C8）。
- [x] `src-tauri/src/adapters/tool_assembly.rs`：装配入口增覆盖入参（§6 S1）。
- [x] `src-tauri/src/adapters/orchestration/host.rs`：解码覆盖并传入装配（§6 S4–S6）。
- [x] `src-tauri/src/adapters/tool_assembly.rs`：补 §14 A3–A5 用例。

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

- [x] `src/features/orchestration/NodeToolOverrideSection.tsx`（新建）：渲染覆盖区（§8 U1–U4）。
- [x] `src/features/orchestration/ParamPanel.tsx`：装配覆盖区（§8 U1）。
- [x] `src/features/orchestration/draftOps.ts`：`setParams` 扩展与覆盖值构造纯函数（§8 U2–U3、U5）。
- [x] `src/features/orchestration/OrchestrationPage.tsx`：接线覆盖区（§8 U4、§15 K5）。
- [x] `src/features/orchestration/orchestration.module.css`：新区块样式（§8 U11）。
- [x] `src/i18n/locales/zh-CN/orch.json`、`src/i18n/locales/en-US/orch.json`：补齐键（§8 U10）。
- [x] `src/i18n/locales/index.generated.ts`：经 `npm run i18n:index` 重新生成（§8 U10）。
- [x] `src/features/orchestration/__tests__/draftOps.test.ts`：补 §14 A8 用例。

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

- [x] `src-tauri/src/cmd/orchestration/origin.rs`：增工作区入参（§4 P8、§7 D6–D7）。
- [x] `src/features/orchestration/orchestration.service.ts`：来源会话创建签名扩展（§8 U9）。
- [x] `src/features/orchestration/runForm.ts`：表单与下发值扩展（§8 U8、§7 D3）。
- [x] `src/features/orchestration/NodeSessionBindingSection.tsx`（新建）：节点会话绑定区（§8 U6、§7 D5）。
- [x] `src/features/orchestration/RunWorkspacePicker.tsx`（新建）：来源会话工作区（§8 U7、§7 D8）。
- [x] `src/features/orchestration/RunPanel.tsx`：装配两个新区块（§8 U6–U7）。
- [x] `src/features/orchestration/OrchestrationPage.tsx`：接线绑定区与工作区（§8 U9、§7 D4、§15 K5）。
- [x] `src/features/orchestration/__tests__/runPanel.test.ts`：补 §14 A6、A8 用例。
- [x] `src-tauri/src/cmd/orchestration/origin.rs`：补 §14 A7 用例。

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