# 编排画布落卡位置与「保存并启动」

> 性质：轻量任务（quicktask）。单议题三处收口：拖出落卡「落点即位置」（取消放置避让）、点击放置「与上一张阶梯错位」、run 面板发起按钮改为「保存并启动」；不动构建链、不放宽门禁；内联清单 5 项。
> 状态：已完成（2026-11-29；`lint` / `typecheck` / `test` 全绿，`contract:verify` 零 diff）。

## 0 依据与现状事实

### 0.1 边界

| 约束 | 本任务如何守住 |
|---|---|
| 零后端改动、零 wire、不新增 DTO / 命令 / 事件 | 只改 `src/features/orchestration/**` 的纯函数、页面回调与 `orch.*` 文案值；`contract:verify` 无 diff |
| 画布设施不改交互逻辑 | 落卡位置仍由 `placeNode` 决定；视口只多报一个 `PlaceSource`（`click` / `drag`），不新增任何放置计算 |
| 不改 `CARD_METRICS` | 卡片尺寸 / 间距是模板默认布局的输入，动它会连带既有模板坐标；错位步长是独立常量 `24`，不借卡片尺寸 |
| 不新增 i18n 键 | 「保存并启动」只改 `orch.runPanel.start` 的值，键集不变 |

### 0.2 现状事实（2026-11-29 复核）

| 现象 | 位置 | 事实 |
|---|---|---|
| 落卡会「跳」 | `src/features/orchestration/draftOps.ts` 的 `freePositionOf` | 落点被占时按环形网格由近到远找空位，最远 3 个网格步（步长 = 卡片尺寸 + 间距）；用户松手处与卡片出现处最多差约 996px / 1176px |
| 点击放置完全叠死 | `src/features/canvas/CanvasViewport.tsx` 的 `placeRequest` effect | 点击 / 回车的落点恒为「视口中心」，连点 N 次得到 N 张完全重合的卡片，只有最上面一张可见 |
| 新卡落位后即选中 | `src/features/orchestration/OrchestrationPage.tsx` 的 `handleDropCard` | 落卡后 `setSelectedId(新卡 id)`：即使叠放在一起，也看得出哪张是新的 |
| 发起按钮只发起 | `src/features/orchestration/RunPanel.tsx` 的 `submit` | 直接 `onStart`，不保存当前草稿；`state.status` 仍为 `dirty` 时发起的是**上一次落库**的内容 |
| 保存已是完整链路 | `src/features/orchestration/OrchestrationPage.tsx` 的 `saveDraft` | 校验 issue、版本冲突、命令失败都有既有分支；未保存内容有可见的 `status` 与待修列表 |

## 1 决策

| # | 决策 | 理由 |
|---|---|---|
| D1 | 拖出落卡（`source = "drag"`）落点即位置：删掉 `freePositionOf`、环形偏移与网格步长常量，位置 = 落点 − 卡片半尺寸；与已落位卡片重叠也照落 | 用户对「我松手在哪」的预期强于「别叠在一起」；叠放可以拖开，飞走只能靠寻找 |
| D1a | 点击放置（`source = "click"`）按「与落点相交的卡片数」沿右下阶梯错位 `24px` 的整数倍 | 点击落点由程序定为视口中心，用户没有「松手处」可言；完全叠死会让连点看起来像只加了一张。错位是固定小步长，最远只偏 `n × 24px`，不会飞出视口 |
| D2 | 发起按钮文案改为「保存并启动」（`orch.runPanel.start` = 保存并启动 / Save & Start） | 按钮行为已包含保存，文案必须说出来，否则用户以为未保存的改动也进了这次运行 |
| D3 | `startRun` 发起前先保存：仅当「运行目标 = 当前草稿模板」且 `status ∈ {dirty, invalid}` 时调用 `saveDraft()`；保存返回 `false`（有 issue 或命令失败）就中止发起 | 保存与发起是同一次用户动作；不保存就发起会跑一份「看不见」的旧内容。目标换成别的模板时没有草稿要存，直接发起 |
| D4 | `saveDraft` 改为返回 `Promise<boolean>`，工具栏保存按钮忽略返回值 | 一份实现两处用；返回值只表达「已落库且无 issue」，不引入第二套状态机 |
| D5 | 错位只做「固定阶梯」，不寻找空位、不判可放、不设半径上限 | 与 D1 同一立场：错位是「让叠放看得见」，避让是「替用户选位置」；前者可预测，后者会让卡片离开落点 |

## 2 影响面

| 层 | 文件 | 改动 |
|---|---|---|
| 落卡位置 | `src/features/orchestration/draftOps.ts` | 删 `freePositionOf` / `ringOffsets` / `freeOf` / `takenRectsOf` / 网格步长与半径常量；`placeNode` 拖出直接用落点，点击按 `stackCountOf` 错位 |
| 落卡来源 | `src/features/canvas/types.ts`、`src/features/canvas/CanvasViewport.tsx` | 新增 `PlaceSource`；`onDropCard` 多报一个来源（点击请求 `click`、拖出会话 `drag`），不改任何视口数学 |
| 页面回调 | `src/features/orchestration/OrchestrationPage.tsx` | `handleDropCard` 接收来源并透传给 `placeNode`；`saveDraft` 返回布尔；`startRun` 移到 `saveDraft` 之后并前置保存 |
| 文案 | `src/i18n/locales/zh-CN/orch.json`、`src/i18n/locales/en-US/orch.json` | `runPanel.start` 改值 |
| 测试 | `src/features/orchestration/__tests__/draftOps.test.ts` | 删 `freePositionOf` 用例；新增「点击阶梯错位」「空白落点不错位」；拖出「同落点叠放」保持 |
| 后端 / wire / DTO / 构建链 | 无 | 零改动 |

## 3 不做项

- 不给拖出落卡加任何补偿：不自动滚动、不加「回到新卡」按钮、不加重叠提示。
- 错位不做「找空位」：不判目标位是否可放、不设半径上限、不做网格搜索；只按固定步长阶梯偏移。
- 不改 `CARD_METRICS`（`cellW` / `cellH` / `gap`）；错位步长是独立常量 `24`。
- 不改 `RunPanel` 表单字段、预算校验与 `clientRunKey` 语义。
- 不改保存的校验口径、`issues.ts` 与 `state.status` 状态机。
- 不把「保存并启动」拆成两个按钮，不加「仅保存后启动」选项。
- 不改视口缩放 / 平移 / 落点换算，不改后端与 wire。

## 4 清单

- [x] **A1 拖出落点即位置**：`draftOps.ts` 删掉避让函数与常量，`source = "drag"` 时直接写入 `{ x: point.x - cellW/2, y: point.y - cellH/2 }`。验收：同一落点连放两张卡（拖出），两张坐标完全相同。
- [x] **A2 避让函数退役**：`freePositionOf` 不再导出，全仓无引用。验收：`grep freePositionOf src` 无结果。
- [x] **A3 点击错位**：`PlaceSource` 贯穿「视口 → 页面 → `placeNode`」；`source = "click"` 时位置 = 落点 + `stackCountOf(落点) × 24`（右下同偏移）。验收：连点 3 次得 `0 / +24 / +48` 三层阶梯；换到无卡落点时不偏移。
- [x] **A4 发起前保存**：`saveDraft` 返回 `Promise<boolean>`；`startRun` 在 `draft.id === input.templateId` 且 `status ∈ {dirty, invalid}` 时先保存，`false` 则中止。验收：改一张卡后直接点「保存并启动」，先落库再发起；校验不通过时只停在 `invalid` 并发起数为 0。
- [x] **A5 文案与门禁**：`runPanel.start` 中英双语改值；`npm run lint`、`npm run typecheck`、`npm run test` 全绿，`npm run contract:verify` 零 diff。

## 5 验收口径

| 场景 | 期望 |
|---|---|
| 把卡片拖到空白处松手 | 卡片中心落在松手点，不偏移 |
| 把卡片拖到已有卡片上松手 | 新卡按松手点落下并与旧卡重叠；新卡为选中态，可拖开 |
| 连点放置栏 6 次（落点恒为视口中心） | 六张沿右下阶梯错开，坐标依次为 `+0 / +24 / +48 / …`，每张都露边、都能点中 |
| 平移视口后点击放置到空白处 | 落点无相交卡片，不错位，直接落在视口中心 |
| 草稿 `dirty` 时点「保存并启动」 | 先保存成功再发起；运行用的是刚保存的内容 |
| 草稿 `invalid`（有 issue）时点「保存并启动」 | 保存被拒、待修列表出现，不发起运行 |
| 运行目标切到别的模板 | 不保存当前草稿，直接发起该模板的运行 |
| `git diff` 范围 | 仅 `src/features/orchestration/**`、`src/features/canvas/types.ts` 与 `CanvasViewport.tsx` 的签名、两份 `orch.json` 与本文件 |