# I89 — 画布停靠坞规格

| 项 | 值 |
|---|---|
| 状态 | 设计规格（待实施） |
| 日期 | 2026-11-29 |
| 类型 | 前端布局原语 + 编排页布局改造 |
| 依据 | [CODE-SPLIT-PRINCIPLE](../principle/CODE-SPLIT-PRINCIPLE.md)（组件归属与下沉判据）、[doc-naming-spec](./doc-naming-spec.md)、[tasklist-writing-spec](./tasklist-writing-spec.md)、[dom-identifier-spec](./dom-identifier-spec.md)、[quicktask-orchestration-canvas-ux-spec](./quicktask-orchestration-canvas-ux-spec.md)（画布浮层分区表 D3） |
| 关联 | I69c-agent-orchestration-canvas-spec（已归档）（放置栏原定位与右栏滚动纪律）、I69d-canvas-card-spec（已归档）（画布设施闭合边界）、[ARCHITECTURE](../ARCHITECTURE.md) |
| 一句话 | 把「浮在画布上的面板」抽象成一个 `DockPanel` 原语：放置栏可停靠成画布左侧栏，右栏的参数面板可切换为悬浮态；两者共用同一套槽位、夹取边界与层级刻度 |

历史文档给的是「放置栏浮在画布左上、右栏是唯一滚动容器」的结论，本文把它改写为「面板有停靠 / 悬浮两态、槽位由编排页持有」。本文只定义原语契约、布局公式、层级刻度与取代关系；具体条目动作留给 `I89-canvas-dock-tasklist`。

编号前缀约定：`T` 术语与命名、`J` 判定、`N` 现状取证、`S` 状态模型、`L` 布局契约、`C` 组件契约、`Z` 层级刻度、`U` 交互与无障碍、`M` 文档取代、`G` 门禁、`A` 验收、`X` 不做、`R` 风险、`P` 阶段。前缀互不重叠，正文引用不再歧义。

---

## 0 术语与命名

| 编号 | 术语 | 含义 | 禁止 |
|---|---|---|---|
| T1 | **停靠坞（dock）** | 面板的容器抽象：一个面板在某一时刻处于「停靠」或「悬浮」两种形态之一，由编排页持有其槽位与形态 | 代码与文案一律用 `dock`；**禁止用 `docker`**——本仓库 `docker` 已专指沙箱后端（见 agent-sandbox-reference-analysis），混用会让搜索与评审歧义 |
| T2 | **槽位（slot）** | 停靠时的栅格归属，取值 `left` / `right`；同一槽位同一时刻只承载一个面板 | 不引入 `top` / `bottom` 槽位（X3） |
| T3 | **漫游容器（roaming host）** | 悬浮面板可活动的矩形，显式取 `.dockLayer` 的 `getBoundingClientRect()` | 禁止再用 `offsetParent` 隐式推导边界（现状 N6 的写法必须退役） |

中文文案用「停靠 / 悬浮 / 收起」，`docker` 不出现在任何界面文案。

---

## 1 判定

| 编号 | 判定 | 依据 |
|---|---|---|
| J1 | 停靠 / 悬浮是**会话态**，只存于编排页 React state：不进配置、不进 `localStorage`、不触发 `contract:gen` | 与画布「只落会话状态、无本地持久化」的既有纪律一致（N11）；是否记忆用户偏好是独立决策（X4） |
| J2 | 抽通用壳 `DockPanel`：只认 `mode` / `offset` / `labels` / `children`，**不认识内容**；面板内容各自独立成组件 | 现状 `CanvasPalette` 同时承担「壳 + 拖拽状态机 + 条目列表」三件事（N5/N6），长上停靠语义会让通用画布件承载编排页语义，违反 CODE-SPLIT-PRINCIPLE §1 |
| J3 | `DockPanel` 落 `src/features/dock/`，**不落** `src/features/canvas/`、**不落** `src/features/orchestration/` | 它的输入只有漫游容器矩形与形态枚举，与画布世界坐标、卡片、连线零耦合；下沉到 canvas 会让「画布设施」概念继续膨胀（I69d 已闭合） |
| J4 | 放置栏拆成 `DockPanel` + `CanvasPaletteList`（内容）；`CARD_KIND_MIME` 的导出位置随内容组件迁移，视口侧导入路径同步改 | 该常量由放置栏条目写入、视口读取（N8）；它属于「放置栏内容」，不属于壳 |
| J5 | `ParamPanel` **内部零改动**，只在其外层套 `DockPanel` | 它已是纯展示组件（N9）；悬浮 / 停靠只改外壳，不改字段与回调 |
| J6 | `.body` 由两列改三列：`auto minmax(0, 1fr) auto`；停靠宽度由面板自身常量决定，不再用 `clamp()` 列宽 | 现状右列宽度写在栅格里（N1），面板一旦可停靠 / 收起，列宽必须由面板形态驱动而非写死 |
| J7 | 悬浮面板渲染在 `.dockLayer`（铺满 `.body` 的绝对层），其夹取边界 = 该层矩形，内边距 `DOCK_MARGIN` | 现状用 `offsetParent` + `transform` 偏移（N6），停靠后 `offsetParent` 会变成 `.body`，语义从「相对画布」漂移成「相对整页主体」；必须显式化（T3） |
| J8 | 层级刻度固定为：画布内浮层 `2`（现状不变）→ 悬浮坞 `3` → 正在被拖动的面板 `4` | 现状所有画布浮层同为 `2`（N12），面板悬浮后必须明确压在其上，否则与缩放条 / 汇总列表抢位；刻度写进 CSS 变量，禁止散落魔数 |
| J9 | 同一时刻**最多一个**面板处于悬浮态；把另一个切到悬浮时，先前那个自动回落停靠 | 四个浮窗自由堆叠会让画面退化成「互相遮挡」，也违背分区表（N13）的初衷 |
| J10 | 悬浮态按 `Esc` **回落停靠**，不关闭面板 | 面板是常驻工具不是模态；关闭会让用户丢面板，且与「停靠是默认形态」的心智冲突 |
| J11 | 选中清空时，悬浮中的 `ParamPanel` **回落停靠**，内容空态仍由 `ParamPanel` 自己渲染 | 现状 `selectedId` 卡片与边共用单选（N10）；若悬浮态随选中消失，用户会以为面板丢了 |
| J12 | 滚动纪律改写为「同一时刻只有一个**主导**滚动容器」：停靠态由 `.side` 主导（现状），悬浮态由面板自身主导（自带 `max-height` + 内部滚动） | 现状「`.side` 是唯一滚动容器」是为避免嵌套滚动条（N3）；悬浮面板无法在流内滚动，只能把纪律从「唯一」改成「主导唯一」 |
| J13 | 放置栏停靠时**不再浮在画布左上**，而是占左侧栅格列；`locked`（运行只读视图）下整体不渲染，与现状一致 | 现状 `locked` 时不渲染放置栏（N7）；停靠态沿用同一门控 |
| J14 | 不引入第三方停靠库（`rc-dock` / `golden-layout` / `react-dock` 等） | 它们自带布局引擎、序列化与浮窗管理，与本仓库「布局自己写、配置走契约」路线冲突，所需能力不足其 20% |
| J15 | 分四个阶段：P1 抽壳（行为零变化）→ P2 放置栏停靠 → P3 参数面板悬浮 → P4 汇总列表归坞 | P1 是唯一可独立验证且不触碰布局的部分，先合入可把重构风险与布局风险分开 |
| J16 | 本次改动不改任何 DTO、命令、事件、Rust 侧代码 | 纯前端布局；`contract:verify` 必须零 diff |

---

## 2 现状基线

实施前必须成立的事实；实施后除本文列明的改动外不得变化。

| 编号 | 事实 | 位置 |
|---|---|---|
| N1 | `.body` 是两列栅格 `minmax(0,1fr) clamp(240px,24%,340px)`，`overflow: hidden` | `src/features/orchestration/orchestration.module.css` `.body` |
| N2 | `.canvasHost` 为 `position: relative` + `overflow: hidden`，画布与全部画布浮层都在其内 | 同文件 `.canvasHost` |
| N3 | `.side` 为 flex 列、`overflow-y: auto`，注释明确「唯一滚动容器」，两个面板都不各自滚动 | 同文件 `.side` |
| N4 | `.panel` 为 `flex: 1 0 auto`，`.runPanel` 为 `flex: none` + 底部分隔线 | 同文件 `.panel` / `.runPanel` |
| N5 | `.palette` 为 `position: absolute; top/left: 12px; width: 200px; z-index: 2`，`.paletteHead` 为拖动柄（`cursor: grab`、`touch-action: none`） | `src/features/canvas/canvas.module.css` `.palette` / `.paletteHead` |
| N6 | 放置栏拖拽以 `event.currentTarget.parentElement?.offsetParent` 为边界，位移存成 `transform: translate()`，夹取用 `PALETTE_MARGIN = 12` | `src/features/canvas/CanvasPalette.tsx` |
| N7 | `CanvasPalette` 唯一消费者是编排页，且在 `locked` 时不渲染 | `src/features/orchestration/OrchestrationPage.tsx` |
| N8 | `CARD_KIND_MIME` 由 `CanvasPalette` 导出，`CanvasViewport` 导入用于识别落卡 | `src/features/canvas/CanvasPalette.tsx`、`src/features/canvas/CanvasViewport.tsx` |
| N9 | `ParamPanel` 全 props 进出、不读任何 store；内部布局与字段渲染自成一体 | `src/features/orchestration/ParamPanel.tsx` |
| N10 | `selectedId` 是卡片与连线共用的单选 id，参数面板据此决定渲染节点还是边 | `src/features/orchestration/OrchestrationPage.tsx` |
| N11 | 视口矩形只在手势里读一次，`edgeLayerFrame` 只由卡片盒推导；世界坐标与容器宽度解耦 | `src/features/canvas/CanvasViewport.tsx` |
| N12 | 画布内浮层 `z-index` 均为 `2`：页头浮层、缩放条、图例 | `src/features/canvas/canvas.module.css` |
| N13 | 汇总列表贴右上（`top: 56px` / `right: 12px` / `z-index: 2`），注释写明分区表「左下留给图例、右上缩放条之下给列表」 | `src/features/orchestration/orchestration.module.css` `.issuePanel` |
| N14 | 放置栏测试五条断言全为**源码正则 / 文案键存在性**，无 DOM 渲染断言 | `src/features/canvas/__tests__/palette.test.ts` |
| N15 | 边界门禁扫描源码，禁止硬编码颜色、禁止依赖观测侧 | `src/features/__tests__/orchestrationBoundary.test.ts` |
| N16 | 放置栏文案键在 `canvas` 命名空间（`palette_menu` / `palette_docked` / `palette_floating` / `palette_collapse`），标题由编排页传入 `orch.palette.title` | `src/i18n/locales/*/canvas.json`、`orch.json` |

---

## 3 边界

### 3.1 本规格管什么

- `DockPanel` 原语的**形态枚举、props 契约、夹取算法、层级刻度**与目录归属。
- 编排页 `.body` 的**三列布局改造**，以及停靠宽度、收合宽度的取值。
- `CanvasPalette` 的**拆分**（壳 / 内容）与 `ParamPanel` 的**套壳**。
- 悬浮互斥、`Esc` 回落、选中清空回落三条交互规则。
- 对 I69c / I69d 两条历史结论的取代，以及分区表的扩展一格。

### 3.2 本规格不管什么

- 任何 Rust 侧、DTO、命令、事件改动（J16）。
- 卡片、连线、视口手势、选中语义的改造（I69c / I69d 已闭合）。
- 面板内部内容与字段（`ParamPanel` 零改动，J5）。
- 停靠偏好是否持久化（X4）。
- 面板互换槽位、多面板共槽、跨窗口浮窗（X1 / X2）。

### 3.3 与既有文档的关系

| 文档 | 关系 |
|---|---|
| I69c-agent-orchestration-canvas-spec（已归档） | 其「放置栏浮在画布左上角、不占栅格列」与「`.side` 是唯一滚动容器」两条由本文 §5 / J12 取代；归档件不修改 |
| I69d-canvas-card-spec（已归档） | 画布设施闭合结论不变；本文只把放置栏的**壳**搬出 `src/features/canvas/`，卡片与连线代码零改动 |
| quicktask-orchestration-canvas-ux-spec | 其 D3 分区表新增一格「停靠槽位」，原「其它位置不新增浮层」收敛为「悬浮坞只在 `.dockLayer` 内」 |
| CODE-SPLIT-PRINCIPLE | `DockPanel` 的归属判据（J3）与「壳不认识内容」的拆分方式（J2）均按 §1 判据定档 |

---

## 4 状态模型

| 编号 | 约定 |
|---|---|
| S1 | 形态枚举 `DockMode = "docked" \| "floating" \| "collapsed"`：`collapsed` 是停靠态下的收合（放置栏只剩标题行、右栏面板整列收起），**不是**第三种定位 |
| S2 | 槽位枚举 `DockSlot = "left" \| "right"`；槽位是面板的静态属性（放置栏恒 `left`、参数面板恒 `right`），不进状态 |
| S3 | 每个面板一条 `DockEntry = { mode: DockMode; offset: { x: number; y: number } }`；`offset` 只在 `floating` 时参与布局，其余形态保留但不读 |
| S4 | 悬浮互斥由编排页的 setter 保证：写入某面板 `floating` 时，同批把其余面板的 `mode` 归一为 `docked`；不依赖组件内部自洽 |
| S5 | 状态生命周期与编排页一致：离开页面即丢弃，返回时全部为 `docked`（放置栏 `docked`、参数面板 `docked`） |

`DockEntry` 只描述「在哪、什么形态」，不含内容、不含宽度、不含层级——宽度由面板 CSS 常量给（L2），层级由形态推导（Z2）。

---

## 5 布局契约

| 编号 | 契约 |
|---|---|
| L1 | `.body` 改 `grid-template-columns: auto minmax(0, 1fr) auto`；中间列恒为画布，两侧列宽由停靠面板的实际宽度决定，停靠列不写 `clamp()` |
| L2 | 停靠宽度常量为 `DOCK_LEFT_WIDTH = 200px`（沿用现放置栏宽度）、`DOCK_RIGHT_WIDTH = 300px`（现右列 `clamp` 的中值）；`collapsed` 时左列宽为 `0`，右列只剩 `RunPanel` 的实际高度、宽度为 `0` |
| L3 | `.dockLayer` 是 `.body` 内、`.canvasHost` 之后的绝对层：`position: absolute; inset: 0; pointer-events: none; z-index: <悬浮坞刻度>`，其子项 `pointer-events: auto`；停靠面板**不**渲染在该层 |
| L4 | 悬浮面板初始位置：左槽贴 `DOCK_MARGIN` 左上、右槽贴 `DOCK_MARGIN` 右上；`offset` 是相对 `.dockLayer` 左上角的位移，与容器滚动无关 |
| L5 | 夹取算法：`offset.x ∈ [-DOCK_MARGIN, hostW - panelW - DOCK_MARGIN]`、`offset.y` 同理；上限小于下限时取 `-DOCK_MARGIN`（面板比容器还大时的退化分支，与现放置栏同一处理） |
| L6 | 停靠态面板的 `max-height` 为 `100%` 且**不滚动**；悬浮态面板 `max-height = 100% - 2×DOCK_MARGIN` 且内部 `overflow-y: auto` |

`DOCK_MARGIN = 12` 沿用现放置栏的夹取内边距，不新增第二套数值。

`.body` 三列后，画布可见宽度会随停靠面板出现而变窄：这是**期望行为**，视口世界坐标不变（N11），用户用现成的「复位视图」按钮（`canvas.zoom_reset`）回到卡片区，不新增自动 fit。

---

## 6 组件契约

| 编号 | 契约 |
|---|---|
| C1 | `DockPanel` props：`mode`、`slot`、`offset`、`title`、`labels`（顶部菜单名 + 三种形态各一枚文案）、`classNames`（消费方给的外观类名表）、`boundsRef`（漫游容器）、`onMode`、`onOffset`、`children`；**不接收**任何业务回调 |
| C2 | `DockPanel` 负责：标题行、拖动柄、顶部形态菜单、夹取、层级抬升（拖动中）；**不负责**内容渲染、不读写 store |
| C3 | 标题行右端放**顶部小菜单**（`MenuOutlined` + antd `Dropdown`），菜单三项即三种形态，`selectedKeys` 标当前形态；菜单按钮 `pointerdown` 必须 `stopPropagation`，避免触发拖动柄；按钮用 `aria-haspopup="menu"` + `aria-label`，不再用 `aria-expanded` |
| C4 | `CanvasPaletteList` 承接现放置栏的条目列表与拖出逻辑，导出 `CARD_KIND_MIME`；`CanvasViewport` 的导入路径随之改，行为不变 |
| C5 | `DockPanel` 的 DOM 标识按 dom-identifier-spec：根节点 `data-dock-panel`、形态 `data-dock-mode`、槽位 `data-dock-slot`、拖动中 `data-dock-dragging` |
| C6 | 壳内不自带 i18n：`labels` 由消费方传入已翻译文案；放置栏当前用 `canvas.palette_menu` / `palette_docked` / `palette_floating` / `palette_collapse`，参数面板落坞时新增自己的 `orch.*` 文案，`DockPanel` 自己不引 `useTranslation` |

`DockPanel` 自带 `memo` 与 `useCallback`，拖动过程只改 `offset`，不重渲染内容子树（内容组件独立 memo，与现 `CanvasPalette` 同款）。

### 6.1 参考对照

| 参考 | 位置 | 可借用 |
|---|---|---|
| Dify 块选择器 | `references/9-workflow-orchestration/Dify/web/app/components/workflow/block-selector/index.tsx` | 面板浮在画布之上、不占栅格；「浮层 + 画布」是这类编辑器的通用形态，停靠只是把它变成可选项 |
| n8n 分层常量表 | `references/9-workflow-orchestration/n8n/packages/frontend/editor-ui/src/features/workflows/canvas/stores/canvasNodeGroups.constants.ts` | 浮层靠固定刻度定层级，不靠临时 `z-index` 抢位（Z 表同源） |

---

## 7 层级刻度

| 编号 | 层级 | 取值 | 内容 |
|---|---|---|---|
| Z1 | 画布内浮层 | `2`（现状不变） | 页头浮层、缩放条、图例、汇总列表 |
| Z2 | 悬浮坞 | `3` | `.dockLayer` 及其内的悬浮面板 |
| Z3 | 拖动中的面板 | `4` | 由 `data-dock-dragging` 抬升，指针释放后回落 `3` |
| Z4 | 端点手柄层等画布交互层 | 不参与 `z-index` 竞争 | 由 DOM 顺序决定，仍限制在 `.canvasHost` 内；悬浮坞作为兄弟节点恒在其上 |

刻度以 CSS 变量表达（`--dock-z` / `--dock-z-drag`），禁止在组件里写裸数字；新浮层必须落进 Z1–Z3 之一，不允许临时值。

---

## 8 交互与无障碍

| 编号 | 规则 |
|---|---|
| U1 | 停靠态在文档流内，Tab 顺序天然为「左槽 → 画布 → 右槽」；悬浮态根节点 `role="region"` + `aria-label`，**不得**用 `role="dialog"`（非模态，抢焦点会破坏画布快捷键） |
| U2 | `Esc` 在悬浮面板内触发回落停靠；停靠态 `Esc` 不响应 |
| U3 | 拖动中在面板根节点加 `data-dock-dragging`，释放 / 取消都必须清除；指针捕获用 `setPointerCapture`，与现放置栏同一手法 |
| U4 | 切到悬浮时若已有别的面板悬浮，先归一再设置，且**不**触发画布选中变化 |
| U5 | 选中清空（`selectedId === null`）时，若参数面板为悬浮态则回落停靠，不卸载 |
| U6 | 面板内交互不冒泡到画布：停靠态天然隔离（不在 `.canvasHost` 内）；悬浮态在 `.dockLayer` 子项上拦截指针，画布手势只在 `surface` 上触发，互不抢占 |

---

## 9 对既有文档的取代

| 编号 | 被取代的表述 | 本文口径 |
|---|---|---|
| M1 | 「放置栏浮在画布左上角、不占栅格列」（I69c，已归档） | 默认停靠为左槽、占栅格列；悬浮态可回到画布之上（L1 / L4） |
| M2 | 「`.side` 是唯一滚动容器」（I69c，已归档） | 改为「同一时刻只有一个主导滚动容器」（J12） |
| M3 | 分区表「其它位置不新增浮层」（quicktask D3） | 扩展一格「停靠槽位」；悬浮坞只能出现在 `.dockLayer` 内，仍受分区表约束 |

归档件按项目规则冻结，**不修改**；活跃文档不得再用路径指向归档目录，故以上取代只在本文件声明，并在引用处用「文档名 +（已归档）」的形式。

---

## 10 门禁

| 编号 | 门禁 |
|---|---|
| G1 | `npm run typecheck`、`npm run lint` 通过 |
| G2 | `npm run test` 全绿，含 `palette.test.ts` 按新文件名重写后的断言、新增 `dock.test.ts` |
| G3 | `npm run contract:verify` 零 diff（J16） |
| G4 | `src/features/__tests__/orchestrationBoundary.test.ts` 通过：新 CSS 只用 `--ant-*` / 既有变量，无硬编码颜色 |

---

## 11 验收

| 编号 | 可观察结果 |
|---|---|
| A1 | 放置栏停靠 / 悬浮 / 收起三态切换后，画布的缩放与平移**保持不变**（世界坐标未被重置） |
| A2 | 悬浮面板拖到四角均不越出 `.dockLayer`，越界时贴边夹取 |
| A3 | 参数面板切悬浮时，若放置栏正在悬浮，放置栏自动回停靠 |
| A4 | 悬浮面板内按 `Esc` 回到停靠位，面板仍在 |
| A5 | 清空画布选中后，悬浮的参数面板回停靠并显示空态，不消失 |
| A6 | 从停靠的放置栏拖条目进画布仍能落卡（`CARD_KIND_MIME` 链路未断） |
| A7 | `locked` 下放置栏不渲染，参数面板不可编辑（与现状一致） |
| A8 | 拖动中面板层级高于其它浮层，释放后回落，不残留 `data-dock-dragging` |

---

## 12 不做

| 编号 | 不做 | 理由 |
|---|---|---|
| X1 | 面板互换槽位 / 多面板共槽 | 单槽单面板足够；交换会引入顺序与尺寸协商，状态机复杂度抬一个量级 |
| X2 | 跨窗口浮窗、多窗口同步 | I88 与既有结论已否决：跨进程写冲突是硬问题 |
| X3 | `top` / `bottom` 槽位 | 画布上下已有页头浮层与图例，再开槽会直接撞分区表 |
| X4 | 停靠偏好持久化（配置项 / `localStorage`） | 进配置要动 Rust 侧与 `contract:gen`（违反 J16）；是否记忆是独立决策，另立议题 |
| X5 | 自动 fit 视口到卡片区 | 视口数学属 I69d 已闭合范围；现成「复位视图」按钮已覆盖该需求 |
| X6 | 引入第三方停靠库 | J14 |

---

## 13 风险

| 编号 | 风险 | 处置 |
|---|---|---|
| R1 | 停靠后画布变窄，卡片落到视口外 | 明确为期望行为（§5 末）；用户用「复位视图」回到卡片区；不新增自动 fit（X5） |
| R2 | `.side` 滚动纪律被打破后出现双滚动条 | J12 的「主导唯一」规则 + L6 的互斥 `max-height`：同一时刻只有一个容器可滚 |
| R3 | 悬浮面板互相遮挡 | J9 互斥 + L5 夹取 + U2 `Esc` 回落 |
| R4 | 选中清空后悬浮面板空白 | U5 回落停靠，内容空态由 `ParamPanel` 自渲染 |
| R5 | 拆壳导致 `palette.test.ts` 五条源码正则失效 | 按新文件名**重写**断言而非删除（G2）；同时新增 `dock.test.ts` 覆盖壳的契约 |
| R6 | 悬浮坞层级与画布端点手柄层冲突 | Z4 明确二者不在同一竞争面；手柄层仍在 `.canvasHost` 内，坞为兄弟节点恒在上 |
| R7 | 拖动边界依赖 `offsetParent` 的隐式语义残留 | T3 + L3/L5：边界只从 `.dockLayer` 矩形取，壳内不出现 `offsetParent` |

---

## 14 阶段

| 阶段 | 范围 | 依赖 | 出口 |
|---|---|---|---|
| P1 | 抽 `DockPanel` 壳；`CanvasPalette` 拆为壳 + `CanvasPaletteList`；标题行右端改为顶部小菜单（停靠 / 悬浮 / 收起）；仍浮在画布左上角，布局与画布行为零变化 | 无 | G1 / G2（`palette.test.ts` 重写 + `dock.test.ts` 新增）；界面上只多出形态菜单 |
| P2 | `.body` 三列；放置栏进左槽；停靠 / 悬浮 / 收起三态可用 | P1 | A1 / A2 / A6 |
| P3 | `ParamPanel` 套壳进右槽 + 悬浮态；层级刻度与互斥落地 | P2 | A3 / A4 / A5 / A8 |
| P4 | 汇总列表归坞（左槽底部或右槽），退役 `.issuePanel` 的绝对定位 | P3 | N13 分区表由「浮层分区」升级为「槽位分区」 |

P1–P3 是主干，核心新增代码集中在 `src/features/dock/` 与编排页的 `.body` 改造；P4 可独立合入或单独搁置。