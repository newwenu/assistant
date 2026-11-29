# 编排画布浮层锚点、放置避让与条件标签收敛

> 性质：轻量任务（quicktask）。单议题：编排画布前端交互与信息层级（浮层锚点 / 放置避让 / 工具栏顺序 / 条件标签）；不动构建链、不放宽门禁；内联清单 13 项。
> 状态：已完成（2026-11-29；`lint` / `typecheck` / `test` 全绿，`src/features/canvas/**` 与 `src-tauri/**` 零 diff）。

## 0 依据与现状事实

### 0.1 边界：I69c / I69d 已闭合，本任务只动编排域前端

| 约束 | 本任务如何守住 |
|---|---|
| 零后端改动、零 wire、不新增 DTO / 命令 / 事件 | 只改 `src/features/orchestration/**` 的 CSS、纯函数与测试；`contract:verify` 无 diff |
| 画布设施 `src/features/canvas/**` 零改动（I69d 已闭合） | 不新增 `CanvasViewport` 属性、不改视口数学 / 手势 / 选中语义 / 画布样式 |
| 卡片放置避让保持纯函数 | 只改半径上限与穷尽后的返回值，签名 `(desired, taken)` 不变 |
| 不新增 i18n 键、不改文案 | 复用现有 `orch.*` 键 |
| 不引入第三方依赖、不动构建链 | 只用现有 antd 组件与既有 CSS 变量 |

### 0.2 现状事实（2026-11-29 复核）

| 现象 | 位置 | 事实 |
|---|---|---|
| 图例与汇总列表同锚点同层 | `canvas.module.css` `.legend` L940-944（`left:12px` / `bottom:12px` / `z-index:2`）＋`orchestration.module.css` `.issuePanel` L74-78（`bottom:12px` / `left:12px` / `z-index:2`） | 两者都贴画布左下、z 序相同：有 1 条待修项时汇总列表直接盖住图例。`.legend` 在 `canvas/**` 内，本任务不可动，只能挪列表 |
| 汇总列表只在有待修项时出现 | `IssueList.tsx` L19（`entries.length === 0` 返回 `null`） | 空态不占位，换锚点不影响其它状态 |
| 缩放条占画布右上 | `canvas.module.css` `.floatingControls` L46-56（`top:12px` / `right:12px`，含边框高约 34px） | 右上需从 `top ≥ 56px` 起才不与缩放条相交 |
| 放置避让无界 | `draftOps.ts` `freePositionOf` L116-141 | 半径上限是 `taken.length + 1`（L123），穷尽后兜底到「已占卡片最低边之下」（L133-140）：卡片可落到视口外，而画布不自动滚动、也没有「回到卡片」入口 |
| 工具栏顺序 | `OrchestrationPage.tsx` L812-864 | 顺序是「模板标签 + Select（L812-833）→ run 标签 + Select（L834-853）→ 名称 Input（L854-864）」；名称是当前模板的标题，却排在两个选择器之后 |
| 名称输入固定宽且不收缩 | `orchestration.module.css` `.templateName` L37-40（`width:200px` / `flex:none`）＋`.toolbar` L11-19（无 `flex-wrap`） | 窄窗口下工具栏单行溢出，没有换行兜底 |
| 条件标签压线 | `objects.ts` `orchEdgeLabelOf` L51-70 | 标签中心 = 两端中心连线的中点；水平路由时连线正好穿过文字（`.label` 无底色，`canvas.module.css` L908-916） |
| 卡片横向空隙只有 32px | `presets/metrics.ts` `CARD_METRICS` L10-15（`cellW 300` / `cellH 360` / `gap 32` / `loopGutter 0`） | 44×18 的标签放不进横向空隙带，只能「沿线段法向贴外侧、同时留在空隙带内」 |
| 已达标项 | `OrchestrationPage.tsx` L157（`App.useApp()`）；`RunPanel.tsx` 来源会话 Select（虚拟滚动 + 懒加载 + 首次展开触发加载） | 消息提示与来源会话下拉已符合要求，本任务不重复改 |

### 0.3 参考项目对照

| 参考 | 位置 | 可借用 |
|---|---|---|
| Dify 顶栏浮层分区 | `references/9-workflow-orchestration/Dify/web/app/components/workflow/header/index.tsx`（`absolute top-7 left-0 z-10`，标题在左、运行动作在右） | 标题在前、动作在后；浮层贴画布顶部，不占左下角 |
| Dify 校验清单 | 同目录 `header/checklist/index.tsx`（右上角按钮 + Popover，`handleItemClick` 定位后收起） | 待修清单靠右上；我们的清单常驻，只换锚点，不改交互 |
| Dify 标题与状态相邻 | 同目录 `header/editing-title.tsx`（标题行紧跟保存状态） | 名称与 `status` 相邻，回车只收焦点 |
| n8n 分层常量表 | `references/9-workflow-orchestration/n8n/packages/frontend/editor-ui/src/features/workflows/canvas/stores/canvasNodeGroups.constants.ts` L34-41（`FREE_STICKY_Z_INDEX_OFFSET -10000` / 展开组 `-5000` / 折叠组 `-1`） | 浮层位置靠「分区表」定，不靠临时 z 值抢位 |

## 1 决策

| # | 决策 | 理由 |
|---|---|---|
| D1 | 画布左下只留图例；汇总列表改贴右上（`top: 56px` / `right: 12px`），宽 `min(280px, calc(100% - 24px))`、`max-height: calc(100% - 80px)` | 两浮层同锚点同 z 必然重叠；`.legend` 属画布设施不可动，只能挪列表；`56px` 起避开缩放条（高约 34px） |
| D2 | 汇总列表仍常驻，不改 Popover / 可折叠 | 待修项可能多条，「一次标全」优于逐个展开；Dify 用 Popover 是为顶栏按钮腾位，我们的列表是独立浮层，没有这个压力 |
| D3 | 浮层分区固定为「左下：图例 / 右上：缩放条 → 汇总列表 / 其它位置：不新增浮层」 | 借鉴 n8n 的分层常量表：把编排页每个浮层落到表内一格且不重复，避免下次再撞 |
| D4 | ~~放置避让加半径上限常量 `MAX_PLACE_RADIUS = 3`，删掉「最低边之下」兜底，穷尽后返回落点~~ **已被 [quicktask-orchestration-drop-and-start-spec](./quicktask-orchestration-drop-and-start-spec.md) 的 D1 / D1a 取代**：拖出落卡落点即位置（取消放置避让）；点击放置按固定阶梯错位 | 限幅后的避让仍会把卡片推离松手区域（最多约 996px / 1176px），用户会以为「没落在想要的地方」；叠放可以拖开，飞走只能靠寻找 |
| D5 | ~~避让仍是纯函数 `(desired, taken) → position`，不读视口 / 不读 DOM~~ **随 D4 一并退役**：避让取消后 `placeNode` 不再有「位置选择」这一步，纯函数约束自然不再适用 | 原理由（读视口会破坏纯函数并侵入画布侧）在新方案下不再需要讨论 |
| D6 | 工具栏顺序改为「名称 → 模板 → run」 | 名称是当前模板的标题，先回答「我在编辑哪个」再回答「切到哪个」；与 Dify 顶栏「标题在左、动作在右」同构 |
| D7 | 名称输入改可收缩：`flex: 0 1 200px` / `min-width: 120px` / `max-width: 240px` | `.toolbar` 无 `flex-wrap`，`flex:none` 的 200px 在窄窗口挤爆单行；收缩比换行更省高度 |
| D8 | 名称回车只收焦点（`onPressEnter` → `blur()`） | 名称是受控输入、`edit` 已写草稿；回车触发保存会引入「隐形保存点」，与 `state.status` 的 dirty / saved 语义冲突 |
| D9 | 条件标签按 `routeOf` 定位，贴线段外侧且留在空隙带内 | 标签压线时线穿过文字；用与 `orchEdgeOf` 相同的 `route` 派生，标签与线不会各说各话 |

D9 的定位口径（`w` / `h` 取 `CONDITION_LABEL_SIZE`，`mid` 取两端中心的中点，`LABEL_GAP = 4`）：

| route | 空隙带内线段 | 标签 box |
|---|---|---|
| `horizontal`，两端中心同高 | 水平单段，`y = mid.y` | `x = mid.x - w/2`；`y = mid.y - h - LABEL_GAP` |
| `horizontal`，两端中心不同高 | 竖直中缝，`x = mid.x` | `x = mid.x - w/2`；`y = min(a.y, b.y) - h - LABEL_GAP`（贴中缝上端之上） |
| `vertical`，两端中心同列 | 竖直单段，`x = mid.x` | `x = mid.x + LABEL_GAP`；`y = mid.y - h/2` |
| `vertical`，两端中心不同列 | 水平中缝，`y = mid.y` | `x = mid.x - w/2`；`y = mid.y - h - 2`（上探 2px 进上方卡片下边框，与现状同级） |
| `outer-track` 上轨（目标在左） | 水平轨道，`y = min(from.y, to.y) - loopGutter` | `x = mid.x - w/2`；`y = trackY - h - LABEL_GAP`（轨道上方） |
| `outer-track` 左轨（目标在上） | 竖直轨道，`x = min(from.x, to.x) - loopGutter` | `x = trackX - w - LABEL_GAP`；`y = mid.y - h/2`（轨道左侧） |

`loopGutter` 取 `CANVAS_METRICS.loopGutter`（与 `OrchestrationPage` L916 传给 `CanvasViewport` 的 `gutter` 同源，当前值 `16`），与 `edgeGeometryOf` 画外轨用的 `gutter` 是同一个数，标签因此必然落在外轨外侧；外轨上方 / 左侧各留 4px 空隙。

## 2 影响面

| 层 | 文件 | 改动 |
|---|---|---|
| 浮层布局 | `src/features/orchestration/orchestration.module.css` | `.issuePanel` 改右上锚点与自适应宽高；`.templateName` 改可收缩 |
| 工具栏 | `src/features/orchestration/OrchestrationPage.tsx` | 名称 Input 提到两个 Select 之前；`onPressEnter` 只 `blur()` |
| 放置避让 | `src/features/orchestration/draftOps.ts` | 加半径上限常量；删「最低边之下」兜底 |
| 条件标签 | `src/features/orchestration/objects.ts` | 按 `routeOf` 分六种情形定位，引入 `LABEL_GAP` 与 `CANVAS_METRICS` |
| 测试 | `src/features/orchestration/__tests__/draftOps.test.ts`、`__tests__/cardKinds.test.ts` | 避让有界 / 穷尽 / 确定序；四种 route 的标签位置 |
| 画布设施 / 后端 / wire / DTO / 构建链 | 无 | 零改动 |

## 3 不做项

- 不改 `src/features/canvas/**`（含 `.legend`、`.floatingControls`、`.label` 样式与 `CanvasViewport` 属性表）。
- 不改 `CARD_METRICS`（`gap` / `loopGutter`）：属画布度量，调大会连带模板默认布局与既有模板坐标。
- 不给放置避让传视口尺寸、不加自动滚动、不加「回到新卡」按钮（属新波次）。
- 不改图例内容、位置与分组。
- 不把汇总列表改 Popover / 可折叠 / 可过滤，不加已修进度。
- 不加撤销 / 重做、多选、框选，不改选中与定位语义。
- 不改 i18n 键与文案（不新增 `orch.*`）。
- 不改校验规则、`issues.ts` 判定口径与 `kind` 闭集。
- 不改消息提示（`App.useApp` 已统一）与来源会话下拉（虚拟滚动 + 懒加载已达标）。
- 不新增第三方依赖、不动构建链与门禁。

## 4 清单

- [x] **A1 汇总列表改右上锚点**：`orchestration.module.css` 的 `.issuePanel`（L74-78）把 `bottom` / `left` 换成 `top: 56px` / `right: 12px`；`width: 280px` 改 `width: min(280px, calc(100% - 24px))`；`max-height: 45%` 改 `max-height: calc(100% - 80px)`。验收：有 1 条待修项时列表与 `.legend`（`canvas.module.css` L940-944）矩形不相交；1440×900 与 1100×720 两档手工复核；`canvas.module.css` 零 diff。
- [x] **A2 浮层分区落表**：编排页浮层逐个对上 §1 D3 分区表；`grep "position: absolute" src/features/orchestration/*.css` 只命中 `.issuePanel` 一处且落在「右上」格。验收：除 `.issuePanel` 外编排 CSS 不含 `position: absolute`，且未新增 `z-index` 抢位。
- [x] **A3 放置避让加半径上限**：`draftOps.ts` 加 `const MAX_PLACE_RADIUS = 3;`，`freePositionOf` 的 `limit` 由 `taken.length + 1`（L123）改为 `MAX_PLACE_RADIUS`。验收：最远候选离落点 = 3 × `PLACE_STEP_X/Y`；`ringOffsets` 仍由近到远。
- [x] **A4 删兜底、穷尽返回落点**：`draftOps.ts` L133-140 删掉「已占卡片最低边之下」的 `bottom` 兜底，改为 `return desired;`；上方文档注释同步改为「穷尽后停在落点，允许与已占卡片重叠」。验收：新增用例——`taken` 铺满 7×7 候选时返回 `desired` 本身。
- [x] **A5 避让契约锁定**：签名保持 `(desired: WorkflowPositionDto, taken: readonly CardRect[]) => WorkflowPositionDto`；函数体内不引用 `window` / `document` / `Date` / `Math.random`。验收：新增「同输入两次调用结果相等」用例；现有「连续落位互不重叠」用例仍绿。
- [x] **A6 工具栏顺序：名称在前**：`OrchestrationPage.tsx` 把 `<Input className={styles.templateName} …>` 整块（L854-864）移到模板标签（L812-813）之前，`aria-label={t("orch.toolbar.name")}` 与 `placeholder` 不变。验收：DOM 顺序为 `orch.toolbar.name` → `orch.toolbar.templates` → `orch.toolbar.runs`。
- [x] **A7 名称输入可收缩**：`orchestration.module.css` 的 `.templateName`（L37-40）由 `width: 200px` / `flex: none` 改为 `flex: 0 1 200px` / `min-width: 120px` / `max-width: 240px`。验收：1100px 与 1440px 窗口下工具栏单行不溢出（`.toolbar` 保持无 `flex-wrap`）。
- [x] **A8 名称回车只收焦点**：`OrchestrationPage.tsx` 的名称 `<Input>` 加 `onPressEnter={(event) => event.currentTarget.blur()}`，不调用保存、不新增 `dispatch` 动作。验收：回车后无 `save_workflow_template` 调用，`state.status` 仍为 `dirty`。
- [x] **A9 条件标签按 route 定位**：`objects.ts` 的 `orchEdgeLabelOf`（L51-70）保留 `centerOf` 取中点，按 §1 D9 表分六种情形给出 `box`；新增 `const LABEL_GAP = 4;`；外轨取 `CANVAS_METRICS.loopGutter`。验收：新增单测覆盖六种情形，且标签矩形与对应线段相交为空（水平同高：标签底边 = `mid.y - LABEL_GAP`；竖直同列：标签左边 = `mid.x + LABEL_GAP`）。
- [x] **A10 标签语义不变**：id 仍为 `cond-${edge.id}`、`tone` 仍 `muted`、`always` 仍返回 `null`、`w` / `h` 仍取 `CONDITION_LABEL_SIZE`。验收：`cardKinds.test.ts` L380-388 现有断言不改即通过。
- [x] **A11 零设施改动**：`src/features/canvas/**` 零 diff；`OrchestrationPage` 传给 `CanvasViewport` 的属性集合不变（`gutter` / `dropPreviewSize` 仍读同一常量）。验收：`git --no-pager diff --stat -- src/features/canvas` 为空。
- [x] **A12 零后端 / 零 wire**：`src-tauri/**` 零 diff；`npm run contract:verify` 无 diff。验收：两处均无变更。
- [x] **A13 门禁**：根目录执行 `npm run lint`、`npm run typecheck`、`npm run test`。验收：全绿；完成后本文件状态改为「已完成」。

## 5 验收口径

| 场景 | 期望 |
|---|---|
| 有 1 条待修项 | 汇总列表贴画布右上（缩放条下方 10px），左下只剩图例，两者不重叠 |
| 无待修项 | 汇总列表整块不渲染（`IssueList` 返回 `null`），右上只剩缩放条 |
| 窗口 1100×720 | 工具栏单行：名称（≥120px）→ 模板 → run，不溢出 |
| 改名称后按回车 | 输入框失焦、无保存请求、`status` 仍 `dirty`；再点保存才落库 |
| 连点同一落点放 6 张卡 | 已由 [quicktask-orchestration-drop-and-start-spec](./quicktask-orchestration-drop-and-start-spec.md) §5 改写：六张完全叠放、同坐标 |
| 已占卡片铺满 7×7 候选 | 同上：避让取消后不再有「候选位」概念，落点即位置 |
| 水平相连的两卡 | 条件标签在连线上方 4px，文字不被线穿过 |
| 竖直相连的两卡 | 条件标签在连线右侧 4px，文字不被线穿过 |
| 目标在前驱左侧 / 上方 | 标签贴外轨外侧（上轨上方 / 左轨左侧），不压线 |
| `git diff` 范围 | 仅 `src/features/orchestration/**` 与其测试 |