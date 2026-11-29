# I69c — 编排画布界面段任务清单

| 项 | 值 |
|---|---|
| 状态 | 任务清单（**唯一任务级进度**；进度只在本文件勾选，规格不记进度） |
| 日期 | 2026-11-29 |
| 设计 | [I69c-agent-orchestration-canvas-spec.md](I69c-agent-orchestration-canvas-spec.md)（唯一设计来源；本文只列改动点与验收入口，不复述规则） |
| 判据 | 规格 §6：UI1–UI15 |
| 范围 | 前端：`src/features/orchestration/`（新增草稿 / 派生 / 面板 / 运行态叠加）、`src/i18n/locales/{zh-CN,en-US}/orch.json` |
| 边界 | 后端**零改动**；**零 wire 变更**（不新增 DTO / 命令 / 事件）；不改 `CanvasCardView` / `CanvasEdgeView` 既有字段语义；不改 `viewport.ts` 数学与手势；画布侧设施改动已由 [I69d 任务清单](I69d-agent-orchestration-card-tasklist.md) W2b（M1–M6）与 W3（INC1–INC3）闭合，本清单不再动 `src/features/canvas/` |

批次：W3a 草稿与派生（§2.2 / §2.4 / §3.4）→ W3b 编辑接缝与操作矩阵（§2.1 / §3.5）→ W3c 保存、校验反馈与模板生命周期（§3.2 / §3.6 / §3.7）→ W4a 叠加投影与事件纪律（§4.1 / §4.3 / §4.4）→ W4b run 面板（§4.5 / §4.6）→ W5 验收。

> 勾选表示**代码已改且对应验收已跑**。W3a 是 W3b / W3c 的前置（草稿与派生在 W3a）；W4a 依赖 W3a 的派生（叠加只改卡片 / 边的运行态字段）；W4b 依赖 W4a 的 run 选择。

> 验收写法：每批末尾一个 gate-accept 代码块（`- name:` 起条目，字段 `run` / `cwd` / `manual: true` / `note`），`node scripts/gate.mjs <本文> <批次>` 直接读块执行。

---

## W3a — 草稿状态机与派生（§2.2 / §2.4 / §3.4）

- [x] `src/features/orchestration/draft.ts`：草稿状态机纯 reducer（`loading` / `clean` / `dirty` / `saving` / `invalid`），动作 `loaded` / `edit` / `saveStart` / `saveOk` / `saveIssues` / `saveFail` / `discard`；`invalid → dirty` 清空旧 `issues`；`saving` 期间编辑被拒；无自动保存、无定时器
- [x] `src/features/orchestration/templateView.ts`：模板 → 视图派生（`WorkflowTemplateDto` → `CanvasCardView[]` / `CanvasEdgeView[]` / `CanvasLabelView[]`）；`kind` 闭集外的值走 `orchFallbackCardOf`，模板数据零改写
- [x] `templateView.ts` `resolvePositions`：`layout.positions` 缺项兜底（按 `nodes[]` 顺序取第一个不重叠网格位，确定性；结果写回草稿并置 `dirty`；叠加态只渲染不写回）
- [x] 单测 `__tests__/draft.test.ts`：五态迁移逐条（含 `saving → clean` / `saving → invalid` / `invalid → dirty` / 保存失败回 `dirty` 草稿不丢）；`saving` 期间编辑被拒
- [x] 单测 `__tests__/templateView.test.ts`：同输入同输出；缺坐标确定性落位；未知 `kind` 降级且不改写；边 / 条件标签 / 分组标签的派生与 `objects.ts` 一致

```gate-accept
wave: W3a
- name: 编排用例
  run: npx vitest run src/features/orchestration/
- name: 类型检查
  run: npm run typecheck
```

> gate-result: W3a | 2026-11-29 02:54 | 通过 22/22 项 | 36.2s | base=afb5001+dirty(94) · 自动生成行，请勿手动编辑；重复执行会原地替换本行

---

## W3b — 编辑接缝与操作矩阵（§2.1 / §3.5）

- [x] `src/features/orchestration/draftOps.ts`：`applyEditResult`（`moved` / `removed` / `addedEdges` / `rewired` 增量合并；删节点级联删边并移出分组，删边只删边；重复 id 以最后一次为准）；`placeNode`（前端生成全模板唯一 id，落点即 `layout.positions` 初值）；`setParams` / `setTitle` / `setCondition` / `setGroup`
- [x] `draftOps.ts`：条件默认值（`turn` 源 `always`、`hitl` 源 `onSuccess`）；条件下拉项按源节点类别收窄（`hitl` 源无 `always`）
- [x] `OrchestrationPage.tsx`：接入 `CanvasViewport`（受控 `selectedId` / `onSelect`、`onEditResult`、`onDropCard`、`placeRequest`、`gutter` 取 `CANVAS_METRICS.loopGutter` 而非 0）；丢弃草稿与切换模板**换 `key` 重挂载**
- [x] `ParamPanel.tsx`（侧栏参数面板）：选中 `turn` 卡显示控件闭集（`content` 多行必填、`modeId` / `providerId` / `modelId` 三个可留空下拉）；选中 `hitl` 卡只显示说明文案；无字段级连线 / 引用入口
- [x] `OrchestrationPage.tsx`：边选中时条件下拉（三值闭集）；标题内联输入（空标题按类别默认名渲染，不回写）
- [x] `src/i18n/locales/{zh-CN,en-US}/orch.json`：工具栏 / 参数面板 / 条件下拉 / 模板列表新键双语对齐
- [x] 单测 `__tests__/draftOps.test.ts`：操作矩阵逐行（放置 / 拖拽 / 删除节点级联 / 连线默认条件 / 改条件 / 重连 / 删边 / 改参数 / 改标题 / 分组归属）；平移缩放不改草稿

```gate-accept
wave: W3b
- name: 编排用例
  run: npx vitest run src/features/orchestration/
- name: 前端用例
  run: npx vitest run src/features/
- name: 类型检查
  run: npm run typecheck
```

> gate-result: W3b | 2026-11-29 12:53 | 通过 23/23 项 | 44.7s | base=afb5001+dirty(98) · 自动生成行，请勿手动编辑；重复执行会原地替换本行

---

## W3c — 保存、校验反馈与模板生命周期（§3.2 / §3.6 / §3.7）

- [x] `src/features/orchestration/issues.ts`：`issues` → 行内标注集合（节点 / 边 / 分组标题标签）+ 汇总列表项；分组类错误只标分组标签；`kind` → i18n key，`message` 只作补充
- [x] `OrchestrationPage.tsx`：保存动作（整模板替换、`saving` 禁用编辑控件、失败回 `dirty` 并提示）；一次标全、不做串行修错；顶部「N 项待修」只计数
- [x] `TemplateList.tsx`（或页内区块）：先 `list` 再进 `loading`；无模板时呈现「新建模板」入口（前端生成 `id` 调 `save` 的 upsert）；重命名改 `name` 后 `save`；**不提供删除**
- [x] `OrchestrationPage.tsx`：撤销改动（重新拉取）与切换模板均需确认未保存改动；`version` 不等按 D22 报错且不进入 `clean`
- [x] 单测 `__tests__/issues.test.ts`：十类 `WorkflowValidationIssueKindDto` 各一条定位断言；分组类不落到成员节点
- [x] 单测 `__tests__/draft.test.ts` 补：保存返回 `issues` 非空时草稿保留、`issues` 一次标全；`saveFail`（非校验类）回 `dirty`

```gate-accept
wave: W3c
- name: 编排用例
  run: npx vitest run src/features/orchestration/
- name: 前端用例
  run: npx vitest run src/features/
- name: 类型检查
  run: npm run typecheck
- name: 契约零 diff
  run: npm run contract:check
```

> gate-result: W3c | 2026-11-29 13:29 | 通过 23/23 项 | 26.3s | base=afb5001+dirty(104) · 自动生成行，请勿手动编辑；重复执行会原地替换本行

---

## W4a — 叠加投影与事件纪律（§4.1 / §4.3 / §4.4）

- [x] `src/features/orchestration/overlay.ts`：事件 / 台账快照 → `Map<nodeId, NodeRunOverlay>`（复用 `projection.ts` 的 `applyEvent` / `applySnapshot`，不另立第二投影）；`runId` 不等即丢弃；同键 `at` 乱序抑制；同 `state` + 同 `at` 幂等
- [x] `overlay.ts` `edgePhaseOf`：下游 `skipped` → 上游到它的边 `untaken`；`running` 节点出边 `active`；已走通 `passed`；无 run 全 `idle`（取值仍来自 `EdgePhase` 闭集）
- [x] `overlay.ts`：模板中不存在的 `nodeId` 忽略并计数告警，不补建节点、不改写模板
- [x] `OrchestrationPage.tsx`：`runId` 选择（候选经 `listWorkflowRuns`，不从前端记录反推）；重连先全量后增量（`reconnect.ts` 既有流程），漏事件由用户显式 `reconcile`
- [x] 单测 `__tests__/overlay.test.ts`：`(runId, nodeId)` 键控不串台；乱序 / 幂等 / 未知节点忽略；边 `phase` 派生四类
- [x] 单测：全仓 `listen("workflow-run-event")` 唯一入口（`events.ts`），画布侧无第二订阅

```gate-accept
wave: W4a
- name: 编排用例
  run: npx vitest run src/features/orchestration/
- name: 前端用例
  run: npx vitest run src/features/
- name: 类型检查
  run: npm run typecheck
```

> gate-result: W4a | 2026-11-29 13:52 | 通过 23/23 项 | 45.9s | base=afb5001+dirty(107) · 自动生成行，请勿手动编辑；重复执行会原地替换本行

---

## W4b — run 面板：发起表单、预算、取消与校正（§4.5 / §4.6）

- [x] `RunPanel.tsx`：发起表单（模板从当前打开带入可改选、来源会话必填、三项预算留空 = 未配置、`0` 为非法输入、`clientRunKey` 前端生成且重复提交复用）
- [x] `RunPanel.tsx`：run 概览（`runState` 徽标只由事件 / 台账的 `runState` 更新，不由 `state` 反推；预算未配置显示「未配置」不显示 `0`）
- [x] `RunPanel.tsx` 操作区：取消（二次确认、幂等、成功后整表重拉）；校正入口仅在 `isRunViewConsistent` 为 `drifted` 时出现，只由用户显式发起、调 `reconcile` 后整表重拉不合并本地增量
- [x] `RunPanel.tsx`：gate 决策表单只发 `resolve_workflow_gate`，不自动 resolve、不代填 `note`；卡内只读 `note`
- [x] `OrchestrationPage.tsx`：画布上无取消 / 校正 / 重试控件（§4.6 第 3 行）
- [x] `src/i18n/locales/{zh-CN,en-US}/orch.json`：发起表单 / 预算 / run 概览 / gate 表单 / 取消确认 / 校正提示新键双语对齐
- [x] 单测 `__tests__/runPanel.test.ts`：预算换算在派发点做一次（分钟 → `wallClockMs`）；留空 ≠ 0；`clientRunKey` 复用；取消 / 校正只走 `orchestrationService`
- [x] 单测：画布侧对 run 状态的写入点为零（源码正则：`features/orchestration/` 中 run 状态只经 `overlay.ts` 纯函数产出，组件不写 run 字段）

```gate-accept
wave: W4b
- name: 编排用例
  run: npx vitest run src/features/orchestration/
- name: 前端用例
  run: npx vitest run src/features/
- name: 类型检查
  run: npm run typecheck
```

> gate-result: W4b | 2026-11-29 14:17 | 通过 23/23 项 | 37.4s | base=afb5001+dirty(110) · 自动生成行，请勿手动编辑；重复执行会原地替换本行

---

## W5 — 验收收口

- [x] UI1–UI15 全绿（逐条对上规格 §6，无新增阶段级判据）
- [x] `npm run lint`、`npm run typecheck`、`npm run test` 全通过
- [x] **零 wire 变更**：`npm run contract:check` 生成幂等通过，界面段无新增 DTO / 命令 / 事件（UI11）
- [x] **标识收口**：新增 `data-*` 必须同批带消费者（dom-identifier-spec C10 / C21）；画布侧无新增死标识
- [x] 手工复核：编辑态无药丸 / 无色带；运行态色带与药丸同源同值；0.5 缩放下药丸仍可读；保存期 `issues` 一次标全且可点击定位；断线重连后与台账一致

```gate-accept
wave: W5
- name: 前端用例
  run: npx vitest run src/features/
- name: 代码风格
  run: npm run lint
- name: 类型检查
  run: npm run typecheck
- name: 全量用例
  run: npm run test
- name: 契约零 diff
  run: npm run contract:check
  note: 与 git 状态无关的生成幂等比对；提交后可在同一基线上补跑 `contract:verify`
- name: 0.5 缩放下药丸可读性
  manual: true
  note: 无命令可验；编辑态无色带 / 运行态色带同源同值 / 断线重连一致同批目视
```

> 回写（2026-11-29）：W5 五条判据全绿，本波收口。代码侧落点：唯一 invoke（`orchestration.service.ts`）/ 唯一 listen（`events.ts`）/ 零硬编码色值 / 零全局 keydown / 新增 `data-*` 均有消费者且画布侧无新增死标识；命令门禁（前端用例 / lint / typecheck / 全量用例 / `contract:check`）与人工复核（编辑态无色带、运行态色带与药丸同源同值、0.5 缩放药丸可读、保存期 `issues` 标全并可定位、重连与台账一致）均按执行结果确认。

### DU7 功能实现总结（DU7 / W3–W4）

1. **DU 编号与覆盖波次**：DU7 / W3a–W4b（W5 为验收收口，不新增波次）。
2. **能力一句话**：画布上可编辑编排模板（拖拽 / 连线 / 保存，非法图在保存期被拒并定位到节点 / 边 / 分组），同一画布只读叠加 run 与节点状态，断开重连后与台账一致。
   **演示方式**：`npx vitest run src/features/orchestration/`（`draft` / `draftOps` / `templateView` / `issues` / `overlay` / `runPanel` / `reconnect` / `projection` / `events` / `cardKinds`）；`npx vitest run src/features/canvas/`（`geometry` / `layout` / `viewport` / `preset` / `stagePhases`）；`src/features/__tests__/orchestrationBoundary.test.ts`（OC1 / OC10 / OC12 / OC14）。
3. **覆盖的 DoD**：DoD7（画布可编辑模板、只读叠加 run 与节点状态、断线重连与台账一致）。
   **未覆盖的 DoD**：DoD1 / DoD2 / DoD3 / DoD4 / DoD5 / DoD6（已由 DU3–DU6 覆盖，本 DU 零回归自证）。
4. **自证条件逐条结论**：
   1. 退出条件全绿 — 通过。W3a / W3b / W3c / W4a / W4b 五批 gate-result 全绿（22/22、23/23、23/23、23/23、23/23）；W5 五条判据（UI1–UI15、lint / typecheck / test、`contract:check` 零 wire 变更、`data-*` 收口、手工复核）全绿。
   2. 共性门禁 — 通过。lint / typecheck / test / `contract:check` 全绿、无新增警告；验证资产随交付同波完成（每批单测 + `src/features/__tests__/` 边界测试 + `src/features/canvas/__tests__/`）。
   3. 契约纪律 — 通过。界面段零 wire 变更：只消费 R4 冻结的 10 条命令与 `WorkflowRunEventDto`，无新增 DTO / 命令 / 事件，`contract:check` 生成幂等。
   4. 唯一执行路径 — 通过。前端只经 `orchestration.service.ts` 调命令、只经 `events.ts` 订阅 `workflow-run-event`（无 `emit`），不拼 turn 请求、不调会话发送命令；run 级控制只暴露 gate 解决与用户显式发起的取消 / 校正。
   5. 零回归（DoD6） — 通过。R0–R5 退出条件在本 DU 交付后仍全绿；画布设施改造（边几何 / 锚点 / 命中 / 边渲染 / 连线提交）后观测侧用例（`canvas` 的 `geometry` / `layout` / `viewport` / `preset` / `stagePhases`）照旧通过；`ORCH_CARD_KINDS` 边界测试（OC1 / OC10 / OC12 / OC14）照旧通过。
   6. 可回退 — 通过。删除 `src/features/orchestration/` 的编辑与叠加模块（`draft` / `draftOps` / `templateView` / `issues` / `overlay` / `runPanel` 及其单测）即回退到 R5 接缝 + 画布占位状态；后端零改动。
5. **回退点与已落库数据处置**：回退点见上条。模板与 run 台账由后端继续持有，前端回退后数据仍可读；无新表、无迁移、无不可逆动作。

> UI1–UI15 全绿即视为 DU7 的界面段自证条件成立；DU7 是否交付按 I69 §1.4.6 台账判定，本清单不自行登记。