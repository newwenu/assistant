# I89 — 画布停靠坞规格

| 项 | 值 |
|---|---|
| 状态 | 设计规格（P1 – P7 全部已实施） |
| 日期 | 2026-11-29 |
| 类型 | 前端布局原语 + 编排页布局改造 |
| 依据 | [CODE-SPLIT-PRINCIPLE](../../principle/CODE-SPLIT-PRINCIPLE.md)（组件归属与下沉判据）、[doc-naming-spec](../../store/doc-naming-spec.md)、[tasklist-writing-spec](../../store/tasklist-writing-spec.md)、[dom-identifier-spec](../../store/dom-identifier-spec.md)、[quicktask-orchestration-canvas-ux-spec](./quicktask-orchestration-canvas-ux-spec.md)（画布浮层分区表 D3） |
| 关联 | I69c-agent-orchestration-canvas-spec（已归档）（放置栏原定位与右栏滚动纪律）、I69d-canvas-card-spec（已归档）（画布设施闭合边界）、[ARCHITECTURE](../../ARCHITECTURE.md) |
| 一句话 | 把编排页改造成一个**区域化停靠坞**：画布四周有左侧栏、右侧栏、底部栏三个区域，面板在区域内停靠、可跨区域移动、可脱离为悬浮；区域可整体折叠成条带，面板自身可收起成标题条——两种收起各归其位 |

历史文档给的是「放置栏浮在画布左上、右栏是唯一滚动容器」的结论。本文把它改写为「三个区域 + 面板可在区域间移动」：区域是布局实体（有尺寸、可折叠、无面板时尺寸为零），面板是内容实体（有标题条、可拖动、可悬浮）。本文只定义原语契约、布局公式、层级刻度与取代关系；具体条目动作内联在本文各节（不再单列 tasklist），实施顺序见 §14。

编号前缀约定：`T` 术语与命名、`J` 判定、`N` 现状取证、`S` 状态模型、`L` 布局契约、`C` 组件契约、`Z` 层级刻度、`U` 交互与无障碍、`M` 文档取代、`G` 门禁、`A` 验收、`X` 不做、`R` 风险、`P` 阶段。前缀互不重叠，正文引用不再歧义。

---

## 0 术语与命名

| 编号 | 术语 | 含义 | 禁止 |
|---|---|---|---|
| T1 | **停靠坞（dock）** | 一套「区域 + 面板」系统：区域贴画布三条边（左 / 右 / 底），面板在区域内停靠、可移动到别的区域、可脱离区域成为悬浮 | 代码与文案一律用 `dock`；**禁止用 `docker`**——本仓库 `docker` 已专指沙箱后端（见 agent-sandbox-reference-analysis），混用会让搜索与评审歧义 |
| T2 | **区域（area）** | 停靠带的布局实体，取值 `left` / `right` / `bottom`；同一区域可承载多个面板，按固定顺序竖向（左 / 右）或横向（底）堆叠 | 不引入 `top` 区域（X3）；区域不是「槽位」的同义词——旧文档的 `slot` 一律改称 `area` |
| T3 | **区域形态（area state）** | `open`（展开，占栅格尺寸）/ `collapsed`（折叠成条带，只剩区域标题）/ `empty`（无面板，栅格尺寸为零，节点仍在） | 折叠是**区域**属性，不得写成面板形态（J20）；`empty` 不是 `collapsed`——前者没有内容可展开，后者有面板被收起 |
| T4 | **面板形态（panel mode）** | `docked`（在某个区域内）/ `floating`（脱离区域，浮在坞层） | 面板形态只有两值；旧设计里的 `collapsed` 从面板形态移除（J20） |
| T5 | **漫游容器（roaming host）** | 悬浮面板可活动的矩形，显式取 `.dockLayer` 的 `getBoundingClientRect()` | 禁止再用 `offsetParent` 隐式推导边界（现状 N6 的写法必须退役） |
| T6 | **条带（strip）** | 区域折叠后剩下的窄条（左 / 右为竖条、底为横条），宽度 / 高度为 `DOCK_STRIP`，点击即展开区域 | 条带不得再承载面板内容：它只是区域的展开开关与名称 |
| T7 | **回收区（trash zone）** | 放置栏的**内容区**（条目列表所在矩形）：画布卡片被拖到其矩形内松手即删除 | 回收区不得扩到整块面板：标题行是拖动柄，重叠会让「拖面板」与「删卡片」抢同一手势（U9 / A11） |
| T8 | **面板收起（panel minimized）** | 面板**自身**的能力：标题行右端的收起按钮把内容区隐藏，只剩标题条；**只有悬浮态提供收起按钮**，停靠态隐藏按钮并一律展开 | 收起是面板属性，不得表达成 `DockMode` 的第三值（J20）；也不得用区域折叠替代——区域折叠是整块区域让位，面板收起是单个面板让位，两者各归其位；停靠态已由区域排版让位，再收起会与区域滚动纪律冲突 |

中文文案用「停靠 / 悬浮 / 折叠」，`docker` 不出现在任何界面文案。

---

## 1 判定

| 编号 | 判定 | 依据 |
|---|---|---|
| J1 | 区域状态与面板形态都是**会话态**，只存于编排页 React state：不进配置、不进 `localStorage`、不触发 `contract:gen` | 与画布「只落会话状态、无本地持久化」的既有纪律一致（N11）；是否记忆用户偏好是独立决策（X4） |
| J2 | 抽**两层壳**：`DockArea`（区域：栅格成员、折叠条带、区域内堆叠与滚动）与 `DockPanel`（面板：标题条、拖动柄、形态菜单、夹取）；两者都**不认识内容**，内容各自独立成组件 | 现状 `CanvasPalette` 同时承担「壳 + 拖拽状态机 + 条目列表」三件事（N5/N6）；区域与面板是两级不同粒度的原语，合成一个组件会让折叠与拖动两种手势互相纠缠 |
| J3 | `DockArea` / `DockPanel` 落 `src/features/dock/`，**不落** `src/features/canvas/`、**不落** `src/features/orchestration/` | 它们的输入只有栅格位置、区域尺寸与漫游容器矩形，与画布世界坐标、卡片、连线零耦合；下沉到 canvas 会让「画布设施」概念继续膨胀（I69d 已闭合） |
| J4 | 放置栏拆成 `DockPanel` + `CanvasPaletteList`（内容）；条目拖出（写入类别、越阈值升级、面板矩形缓存）随内容组件迁移，视口不再读任何拖放 MIME | 拖出是「放置栏内容」的行为，不属于壳（J2）；迁移后视口只认「类别 + 落点 + 来源」这组输入（C5 / J19 / U11） |
| J5 | `ParamPanel` **内部零改动**，只在其外层套 `DockPanel` 并放进右区域 | 它已是纯展示组件（N9）；停靠 / 悬浮只改外壳，不改字段与回调 |
| J6 | `.body` 由两列改 **2 行 × 3 列**栅格：`grid-template-columns: auto minmax(0, 1fr) auto`、`grid-template-rows: minmax(0, 1fr) auto`；第 1 行为「左区域 / 画布 / 右区域」，第 2 行为横跨三列的底区域 | 现状右列宽度写在栅格里（N1）；有了底区域后必须是二维栅格，不能再用单行三列 |
| J7 | 每个栅格子项**显式**声明 `grid-column` / `grid-row`，**禁止**依赖 DOM 顺序自动排布；四个区域容器恒在（无面板时尺寸为零） | 缺省区域时若靠自动流排布，画布会掉进第一列、`1fr` 被右栏占走、宽度塌成 `0`——这是 P2 当前布局崩坏的直接成因（L1a） |
| J8 | 悬浮面板渲染在 `.dockLayer`（铺满 `.body` 的绝对层），其夹取边界 = 该层矩形，内边距 `DOCK_MARGIN` | 现状用 `offsetParent` + `transform` 偏移（N6），停靠后 `offsetParent` 会变成 `.body`，语义从「相对画布」漂移成「相对整页主体」；必须显式化（T5） |
| J9 | 层级刻度固定为：画布内浮层 `2`（现状不变）→ 悬浮坞 `3` → 正在被拖动的面板 `4` | 现状所有画布浮层同为 `2`（N12），面板悬浮后必须明确压在其上，否则与缩放条 / 汇总列表抢位；刻度写进 CSS 变量，禁止散落魔数 |
| J10 | 同一时刻**最多一个**面板处于悬浮态；把另一个切到悬浮时，先前那个自动回落到它上次所在的区域 | 多个浮窗自由堆叠会让画面退化成「互相遮挡」，也违背分区表（N13）的初衷 |
| J11 | 悬浮态按 `Esc` **回落上次区域**，不关闭面板 | 面板是常驻工具不是模态；关闭会让用户丢面板 |
| J12 | 选中清空时，悬浮中的 `ParamPanel` **回落右区域**，内容空态仍由 `ParamPanel` 自己渲染 | 现状 `selectedId` 卡片与边共用单选（N10）；若悬浮态随选中消失，用户会以为面板丢了 |
| J13 | 滚动纪律改写为「同一时刻只有一个**主导**滚动容器」：区域展开时由该区域主导（右区域沿用 `.side` 现状），悬浮态由面板自身主导（自带 `max-height` + 内部滚动） | 现状「`.side` 是唯一滚动容器」是为避免嵌套滚动条（N3）；悬浮面板无法在流内滚动，只能把纪律从「唯一」改成「主导唯一」 |
| J14 | 放置栏在 `locked`（运行只读视图）下整体不渲染，与现状一致；区域因此变为 `empty`（尺寸零） | 现状 `locked` 时不渲染放置栏（N7）；停靠态沿用同一门控 |
| J15 | 不引入第三方停靠库（`rc-dock` / `golden-layout` / `react-dock` 等） | 它们自带布局引擎、序列化与浮窗管理，与本仓库「布局自己写、配置走契约」路线冲突，所需能力不足其 20% |
| J16 | 分七个阶段：P1 抽面板壳 → P2 区域骨架与栅格 → P3 参数面板落右区域 → P4 汇总列表进底区域 → P5 回收区 → P6 模式过滤 → P7 跨区域拖拽吸附 | P1 是唯一可独立验证且不触碰布局的部分；P2 修掉当前崩坏；P3 / P4 各占一个区域；P5 / P6 与布局无耦合；P7 依赖 P2 的区域矩形缓存 |
| J17 | 本次改动不改任何 DTO、命令、事件、Rust 侧代码 | 纯前端布局；`contract:verify` 必须零 diff |
| J18 | 画布卡片拖回**回收区**（T7）松手即删除该卡片，删除走既有 `CanvasEditResult.removed.nodes` 链路（级联边由 `applyEditResult` 处理） | 删除已是既有能力（Delete 键与 `removeSelected` 同一条出口）；拖回只是第二个入口，走同一出口才不会出现两套删除语义，也不新增命令 / 事件 / 确认弹窗 |
| J19 | 放置栏条目拖出**走指针捕获**（`pointerdown` → 越阈值升级 → 窗口层面听 `pointermove` / `pointerup`），**不用** HTML5 `dragstart` / `dragover` / `drop` | Windows 上 Tauri v2 默认挂载内部拖放事件生成器接管 WebView2 拖放，标准 HTML5 拖放链路在真机上不生效（N8）；指针链路与画布卡片拖拽同一套手法，跨平台一致 |
| J20 | **折叠分两层，各归其位**：`DockMode` 只有 `docked` / `floating` 两值；① **区域折叠**是区域属性，由 `DockArea` 的 `collapsed` 持有，折叠时只留条带、面板不卸载；② **面板收起**是面板自身能力，由 `DockPanel` 的 `minimized` 布尔持有（T8），收起时只隐藏内容容器、内容不卸载；两者都不进形态枚举 | 旧设计把 `collapsed` 塞进面板形态，导致「收起后的面板」既不属于区域也不属于坞层，定位无处安放，最终退化成半浮层——这是「算不上 dock」的根因；反过来若把面板收起也交给区域，单个面板的让位就没法表达 |
| J20a | 面板的 `minimized` 状态由**面板壳内部**持有（会话态，`useState`），不上升为 `DockEntry` 字段、不跨面板共享；切形态（停靠 ↔ 悬浮）时保留，离开编排页重置 | 收起只影响该面板自身布局，与「在哪、什么形态」正交；放进编排页状态会让每个面板都多一条受控通道，且与 S5 的互斥无关 |
| J21 | 面板**跨区域移动**有两条通道：拖标题条（停靠态拖动即转悬浮并跟随指针，松手落在某区域矩形内则停靠该区域，否则留悬浮）与形态菜单（直接选目标区域）；两条通道写同一份区域状态 | 真正的 dock 必须允许「面板从右栏挪到底栏」；只做「悬浮 / 收起」等于把 dock 降级成显隐开关 |
| J22 | 区域内的面板排列由**编排页**决定：`DockArea` 只按传入顺序堆叠并给分隔线，不做标签页、不做比例协商 | 标签页与分割条会引入顺序与尺寸两套状态机（X1）；右区域只有「运行面板 + 参数面板」两个，竖向堆叠已足够 |
| J23 | 右区域的**运行面板是区域固定成员**，恒排在最前（顶部），可停靠面板一律排在它之后；运行面板不套 `DockPanel`、不可拖动、不可悬浮 | 发起表单是「启动这次运行」的常驻入口，位置被后入面板顶开会让用户在点「发起运行」时按钮突然位移；它没有「在哪 / 什么形态」的意图，套壳只会多一条无意义的状态通道。可停靠面板只影响运行面板下方的空间，超出由区域内容统一滚动（L6） |
| J24 | 工具栏提供**视图菜单**：①「记住视图」开关（默认关）②「恢复默认视图」。记忆范围是**三块面板的归属（mode + area）与三个区域的折叠**，落在 `localStorage`（键 `orchestration.dockView`），**不进** Rust 配置、不进 `prefs.json`、不需要 `contract:gen`；悬浮 `offset` 不进记忆，恢复时按区域默认贴角。恢复默认视图同时让画布回到 `initialViewport` 基线 | 归属是「用户把工具摆哪」的意图，值得跨会话记住；像素位移是测量，窗口尺寸一变就失效（恢复旧位移会落到可见区外）。放 `localStorage` 是因为它是纯前端视图偏好，进配置要动 Rust struct + DTO + `contract:gen`（J17），成本远大于收益（X4）。默认关，保证首次进入与「恢复默认」始终可预期 |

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
| N8 | 放置栏拖出此前依赖 HTML5 拖放：条目 `draggable` + `dataTransfer` 写入自定义 MIME，视口在 `onDragOver` / `onDrop` 读回；该链路在 Windows 真机上不生效（Tauri v2 内部拖放处理器接管，J19） | `src/features/canvas/CanvasPaletteList.tsx`、`src/features/canvas/CanvasViewport.tsx` |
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

- `DockArea` / `DockPanel` 两个原语的**形态枚举、props 契约、夹取算法、层级刻度**与目录归属。
- 编排页 `.body` 的 **2 行 × 3 列**布局改造、四个区域的尺寸常量与显式列位。
- 区域的**空 / 展开 / 折叠**三态、条带的展开手势、区域内堆叠顺序。
- `CanvasPalette` 的**拆分**（壳 / 内容）、`ParamPanel` 的**套壳落右区域**、汇总列表**进底区域**。
- 面板的**跨区域移动**（拖标题条吸附 + 菜单直选）与悬浮互斥、`Esc` 回落、选中清空回落三条交互规则。
- 放置栏内容区作为**回收区**的判定、高亮与删除出口（T7 / J18 / U7–U9）。
- 放置栏条目**拖出落卡**的指针链路（`PaletteDragOut` 会话、窗口层面监听、落点判定，U10 / J19）。
- 参数面板模式下拉的**数据源**限定（C9）。
- 对 I69c / I69d 两条历史结论的取代，以及分区表的扩展。

### 3.2 本规格不管什么

- 任何 Rust 侧、DTO、命令、事件改动（J17）。
- 卡片、连线、视口手势、选中语义的改造（I69c / I69d 已闭合）。
- 面板内部内容与字段（`ParamPanel` 零改动，J5）。
- 停靠偏好是否持久化（X4）。
- 区域尺寸的手工拖拽调节（分隔条拖拽）与区域内标签页 / 比例协商（X1 / X9）。
- 跨窗口浮窗（X2）。

### 3.3 与既有文档的关系

| 文档 | 关系 |
|---|---|
| I69c-agent-orchestration-canvas-spec（已归档） | 其「放置栏浮在画布左上角、不占栅格列」与「`.side` 是唯一滚动容器」两条由本文 §5 / J13 取代；归档件不修改 |
| I69d-canvas-card-spec（已归档） | 画布设施闭合结论不变；本文只把放置栏的**壳**搬出 `src/features/canvas/`，卡片与连线代码零改动 |
| quicktask-orchestration-canvas-ux-spec | 其 D3 分区表新增「停靠区域」一格，原「其它位置不新增浮层」收敛为「悬浮坞只在 `.dockLayer` 内」 |
| CODE-SPLIT-PRINCIPLE | `DockArea` / `DockPanel` 的归属判据（J3）与「壳不认识内容」的拆分方式（J2）均按 §1 判据定档 |

---

## 4 状态模型

| 编号 | 约定 |
|---|---|
| S1 | 区域枚举 `DockArea = "left" \| "right" \| "bottom"`；区域的栅格位置由枚举静态决定，不进状态 |
| S2 | 面板形态 `DockMode = "docked" \| "floating"`，只有两值（J20） |
| S3 | 每个面板一条 `DockEntry = { mode: DockMode; area: DockArea; offset: { x: number; y: number } }`：`mode === "docked"` 时 `area` 生效、`offset` 不读；`mode === "floating"` 时 `offset` 生效、`area` 只作为「回落目标」保留 |
| S4 | 每个区域一条 `DockAreaState = { collapsed: boolean }`；`empty` 不存状态，由「该区域是否有面板」推导——无面板即尺寸为零，有面板且 `collapsed` 即条带，有面板且未折叠即展开 |
| S5 | 悬浮互斥由编排页的 setter 保证：写入某面板 `floating` 时，同批把其余面板的 `mode` 归一为 `docked`；不依赖组件内部自洽 |
| S6 | 状态生命周期与编排页一致：**「记住视图」关闭时**离开页面即丢弃，返回时放置栏回**默认悬浮**（画布左上 `DOCK_MARGIN`）、参数面板回右区域展开、底区域展开；**开启时**按视图记忆恢复归属与折叠（J24），悬浮位移仍回默认贴角 | 放置栏默认悬浮是产品口径：画布优先，放置栏是随手取用的工具；记忆是可选偏好，默认关，避免「默认视图」被上一次会话悄悄改写 |
| S7 | 面板收起 `minimized` 是**面板自身**的会话态，由 `DockPanel` 壳内部 `useState` 持有（J20a）；不写进 `DockEntry`，不参与悬浮互斥，切形态时保留 | 收起与「在哪、什么形态」正交（T8）；由编排页托管会让每块面板多一条受控属性 |

`DockEntry` 只描述「在哪、什么形态」，不含内容、不含尺寸、不含层级——尺寸由区域常量给（L2），层级由形态推导（Z2）。

---

## 5 布局契约

| 编号 | 契约 |
|---|---|
| L1 | `.body` 改二维栅格：`grid-template-columns: auto minmax(0, 1fr) auto`、`grid-template-rows: minmax(0, 1fr) auto`；第 1 行「左区域 / 画布 / 右区域」，第 2 行「底区域」横跨三列 |
| L1a | 四个栅格子项**显式**声明位置：左区域 `grid-column: 1; grid-row: 1`、画布 `grid-column: 2; grid-row: 1`、右区域 `grid-column: 3; grid-row: 1`、底区域 `grid-column: 1 / -1; grid-row: 2`；**禁止**依赖 DOM 顺序自动排布 | 缺省区域时若靠自动流，画布会掉进第一列、`1fr` 被右栏占走、宽度塌成 `0`——这是 P2 崩坏的直接成因（J7） |
| L1b | 四个区域容器**恒在**，尺寸为零时**不渲染**边框、背景、内边距与分隔线（用 `data-dock-area-empty` 关闭装饰），也不增删节点 | 尺寸为零的槽仍占 DOM 会让显式列位失效；靠增删节点又会把显式列位变成自动流 |
| L2 | 区域尺寸常量：`DOCK_LEFT_WIDTH = 200px`（沿用现放置栏宽度）、`DOCK_RIGHT_WIDTH = 300px`（现右列 `clamp` 中值）、`DOCK_BOTTOM_HEIGHT = 180px`（底区域展开上限，内容更少时按内容收缩）、`DOCK_STRIP = 28px`（折叠条带）、`DOCK_MARGIN = 12px`（悬浮夹取内边距） |
| L3 | `.dockLayer` 是 `.body` 内、四个区域之后的绝对层：`position: absolute; inset: 0; pointer-events: none; z-index: var(--dock-z)`，其子项 `pointer-events: auto`；停靠面板**不**渲染在该层 |
| L4 | 悬浮面板初始位置：左 / 底区域的面板贴 `DOCK_MARGIN` 左上、右区域的面板贴 `DOCK_MARGIN` 右上；`offset` 是相对 `.dockLayer` 左上角的位移，与区域滚动无关 |
| L5 | 夹取算法：`offset.x ∈ [-DOCK_MARGIN, hostW - panelW - DOCK_MARGIN]`、`offset.y` 同理；上限小于下限时取 `-DOCK_MARGIN`（面板比容器还大时的退化分支，与现放置栏同一处理） |
| L6 | 区域展开时，区域内是唯一滚动容器（右区域沿用 `.side` 的 `overflow-y: auto`）；悬浮面板 `max-height = 100% - 2×DOCK_MARGIN` 且内部 `overflow-y: auto` |
| L7 | 折叠条带：左 / 右区域折叠后宽度为 `DOCK_STRIP`、竖排区域名；底区域折叠后高度为 `DOCK_STRIP`、横排区域名；条带整条可点击展开，`aria-expanded="false"` |
| L8 | 底区域展开高度取内容高度，上限 `DOCK_BOTTOM_HEIGHT`，超出则区域内滚动；无面板时高度为零（`empty`） |

放置栏默认悬浮，左区域为 `empty`（尺寸零），画布宽度与改造前一致；只有用户显式选「停靠左侧」才占左区域。

画布可见宽度会随区域展开而变窄：这是**期望行为**，视口世界坐标不变（N11），用户用现成的「复位视图」按钮（`canvas.zoom_reset`）回到卡片区，不新增自动 fit。

---

## 6 组件契约

| 编号 | 契约 |
|---|---|
| C1 | `DockArea` props：`area`、`collapsed`、`classNames`（区域类名表：根 / 头 / 条带 / 内容 / 分隔线）、`labels`（区域名 + 展开 / 折叠文案）、`onCollapsed`、`children`；**不接收**业务回调、不读 store |
| C2 | `DockArea` 负责：栅格成员声明、空态尺寸为零、折叠条带、区域头、区域内堆叠与滚动；**不负责**面板形态、不渲染面板标题条 |
| C3 | `DockPanel` props：`mode`（`docked` / `floating`）、`area`、`offset`、`title`、`labels`（菜单名 + 悬浮 + 三个区域名 + 收起 / 展开）、`classNames`（根 / 头 / 拖动柄 / 标题 / 收起按钮 / 菜单按钮 / 内容容器）、`boundsRef`（漫游容器）、`dragging`（页面接管拖动时的层级抬升）、`onPickup`（标题行按下上报，两种形态都触发，U12）、`onDrop`（悬浮态拖动松手上报落点，U12）、`onMode`、`onArea`、`onOffset`、`children`；**不接收**任何业务回调 |
| C4 | `DockPanel` 负责：标题行、拖动柄（停靠态按下即上报拾起）、**面板收起按钮与 `minimized` 状态**（T8 / J20a）、形态菜单、夹取、拖动中层级抬升、内容容器；**不负责**内容渲染、不读写 store、不认识区域折叠、不缓存区域矩形（C10） |
| C5 | `CanvasPaletteList` 承接现放置栏的条目列表与拖出逻辑：条目 `pointerdown` 记录起点并捕获指针，位移越过 `DRAG_OUT_THRESHOLD` 升级为拖出会话（`PaletteDragOut`：`kind` / `pointerId` / 放置栏面板矩形），回调 `onDragOut` 交给编排页；拖出后松手补的 click 被吞掉，不重复落卡。落卡回调 `onDropCard` 携带来源（`click` / `drag`），由编排页按 U11 决定是否错位 | 拖出链路走指针（J19）；`CanvasViewport` 不再导入任何拖放 MIME（N8） |
| C6 | `DockPanel` 的 DOM 标识按 dom-identifier-spec：根节点 `data-dock-panel`、形态 `data-dock-mode`、所属区域 `data-dock-area`、拖动中 `data-dock-dragging`、面板收起 `data-dock-minimized`；`DockArea` 根节点 `data-dock-area-host`、区域 `data-dock-area`、折叠 `data-dock-area-collapsed`、空态 `data-dock-area-empty` |
| C7 | 壳内不自带 i18n：`labels` 由消费方传入已翻译文案。放置栏菜单文案目标键：`canvas.palette_menu` / `palette_floating` / `palette_dock_left` / `palette_dock_right` / `palette_dock_bottom` / `palette_minimize` / `palette_expand`；区域文案：`canvas.dock_area_left` / `dock_area_right` / `dock_area_bottom` / `dock_expand` / `dock_collapse`；参数面板落坞时新增自己的 `orch.*` 文案。`DockArea` / `DockPanel` 自己不引 `useTranslation` |
| C8 | 回收区契约：`CanvasPaletteList` 接收 `trashRef`（内容区根节点引用）与 `trashActive`，内容区根节点带 `data-canvas-trash`（标记）与 `data-trash-active={trashActive}`（状态）；高亮与「松手删除」提示文案都在内容组件内，壳不感知。标记 / 状态按 dom-identifier-spec §1.1 分类；`DockPanel` / `DockArea` 不认识内容，回收语义不能上浮到壳（C3 / C1） |
| C9 | 模式选项由编排页过滤：`modes.filter((mode) => mode.kind === "agent")` 后再映射成 `ParamOption`；草稿里已有的非 agent 模式不做额外兜底选项 | 与 J18 同源；`ParamPanel` 仍只收 `modeOptions`，不读 store（N9） |
| C10 | 区域矩形缓存归编排页：拖面板开始时读一次四个区域的 `getBoundingClientRect()`，拖动中只做坐标比较，松手按落点命中区域；**不用** `elementFromPoint` | 与 N11「手势内只读一次」同一纪律；`elementFromPoint` 会命中正在拖动的面板本身 |

`DockArea` / `DockPanel` 各自自带 `memo` 与 `useCallback`，拖动过程只改 `offset`，不重渲染内容子树（内容组件独立 memo，与现 `CanvasPalette` 同款）。

### 6.1 参考对照

| 参考 | 位置 | 可借用 |
|---|---|---|
| VS Code 工作台分区 | 编辑器壳的分区布局（左侧栏 / 编辑器 / 右侧栏 / 底部面板） | 底区域横跨全宽、侧栏只占主行；折叠后剩条带而非消失 |
| Dify 块选择器 | `references/9-workflow-orchestration/Dify/web/app/components/workflow/block-selector/index.tsx` | 面板浮在画布之上、不占栅格；「浮层 + 画布」是这类编辑器的通用形态，停靠只是把它变成可选项 |
| n8n 分层常量表 | `references/9-workflow-orchestration/n8n/packages/frontend/editor-ui/src/features/workflows/canvas/stores/canvasNodeGroups.constants.ts` | 浮层靠固定刻度定层级，不靠临时 `z-index` 抢位（Z 表同源） |

---

## 7 层级刻度

| 编号 | 层级 | 取值 | 内容 |
|---|---|---|---|
| Z1 | 画布内浮层 | `2`（现状不变） | 页头浮层、缩放条、图例（汇总列表已随 P4 移入底区域，不再占用此层） |
| Z2 | 悬浮坞 | `3` | `.dockLayer` 及其内的悬浮面板 |
| Z3 | 拖动中的面板 | `4` | 由 `data-dock-dragging` 抬升，指针释放后回落 `3` |
| Z4 | 端点手柄层等画布交互层 | 不参与 `z-index` 竞争 | 由 DOM 顺序决定，仍限制在 `.canvasHost` 内；悬浮坞作为兄弟节点恒在其上 |

刻度以 CSS 变量表达（`--dock-z` / `--dock-z-drag`），禁止在组件里写裸数字；新浮层必须落进 Z1–Z3 之一，不允许临时值。

---

## 8 交互与无障碍

| 编号 | 规则 |
|---|---|
| U1 | 区域展开时在文档流内，Tab 顺序天然为「左区域 → 画布 → 右区域 → 底区域」；悬浮面板根节点 `role="region"` + `aria-label`，**不得**用 `role="dialog"`（非模态，抢焦点会破坏画布快捷键） |
| U2 | `Esc` 在悬浮面板内触发回落 `area`；停靠态 `Esc` 不响应 |
| U3 | 拖动中在面板根节点加 `data-dock-dragging`，释放 / 取消都必须清除；指针捕获用 `setPointerCapture`，与现放置栏同一手法 |
| U4 | 切到悬浮时若已有别的面板悬浮，先归一再设置，且**不**触发画布选中变化 |
| U5 | 选中清空（`selectedId === null`）时，若参数面板为悬浮态则回落右区域，不卸载 |
| U6 | 面板内交互不冒泡到画布：区域展开时天然隔离（不在 `.canvasHost` 内）；悬浮态在 `.dockLayer` 子项上拦截指针，画布手势只在 `surface` 上触发，互不抢占 |
| U7 | 画布卡片拖到回收区矩形内松手：删除该卡片（含其两端边），并抑制同一次手势合成的 click | 与 Delete 键同一出口（J18） |
| U8 | 拖动中指针进入 / 离开回收区：回收区高亮并显示「松手删除」提示；离开即恢复原状，松手按落点决定「移动」还是「删除」 | 误删代价高，必须在松手前给出可回退的视觉反馈 |
| U9 | 回收判定用**矩形包含**（`getBoundingClientRect()` + 客户端坐标），矩形在卡片拖拽开始时读一次并缓存，后续移动只做坐标比较；**不用** `elementFromPoint` | 被拖动的卡片恒在指针下方，`elementFromPoint` 会命中卡片本身；缓存矩形与 N11 的「手势内只读一次」同一纪律 |
| U10 | 放置栏条目拖出：`pointerdown` 记录起点并 `setPointerCapture`；位移超过 `DRAG_OUT_THRESHOLD`（3px，与视口拖拽阈值一致）才升级为拖出会话，未越过按 click 处理（视口中心落卡）。会话期间视口在**窗口**层面听 `pointermove` / `pointerup` / `pointercancel`（指针已被条目捕获，视口自身收不到）；落点满足「在画布矩形内且不在放置栏面板矩形内」才落卡，其余一律取消；松手后补的 click 被吞掉 | 规则 3 保证「拖出去又拖回来」等价于放弃；窗口层面监听是 `setPointerCapture` 的必然结果（U3 同款手法）；拖出链路的平台约束见 J19 |
| U11 | 落卡按来源分两种口径：拖出（`source = "drag"`）落点即位置，不做任何避让；点击 / 回车（`source = "click"`）落点恒为视口中心，按「与该落点矩形相交的卡片数」沿右下错开 `24px` 的整数倍（`0 / +24 / +48 / …`）。错位只做固定阶梯，不寻找空位、不判可放、不设半径上限 | 拖出有用户选定的松手点，偏移即违约；点击的落点由程序定，完全叠死会让连点看起来只加了一张。固定阶梯可预测，避让会替用户选位置 |
| U12 | 面板跨区域移动（拖标题条）：停靠态按下即转悬浮并跟随指针；松手时按落点命中区域矩形（C10 缓存）停靠该区域，未命中任何区域则留在悬浮（`area` 保留原值供 `Esc` 回落） | 拖标题条是 dock 的标准手势（J21）；转悬浮再吸附让「拖动中」始终只有一种渲染路径，不必写「区域内移动」分支 |
| U13 | 区域折叠条带整条可点击展开，`role="button"` + `aria-expanded`；折叠时面板内容不卸载，展开后滚动位置保留 | 折叠是区域属性（J20）；卸载内容会丢选中态与滚动位置 |
| U14 | 空区域不渲染条带、不可点击、不进 Tab 顺序 | 没有面板就没有可展开内容；渲染空条带会让用户以为区域坏了 |
| U15 | 面板收起按钮只在**悬浮态**出现在标题行右端（形态菜单左侧），停靠态不渲染该按钮且内容恒展开；`aria-label` 随状态切换「收起面板 / 展开面板」、`aria-expanded` 同步；收起只把内容容器 `display: none`，内容组件不卸载，切回停靠即自动展开、再切回悬浮保持收起 | 收起是面板自身能力（T8）；卸载内容会丢选中态与滚动位置（同 U13 纪律）；停靠态由区域负责让位，不需要面板再收起 |
| U16 | 形态菜单的展开态由 `DockPanel` 壳持有（受控 `open`），**面板一动即收**：标题行按下（拾起 / 拖动起点）、`mode` / `area` / `offset` 变化、页面接管拖动（`dragging`）都同批关闭；菜单按钮 `aria-expanded` 同步 | 弹层是 `body` 下的 portal，位置只在打开那一刻算定，面板移动时不跟 transform，会出现「面板走了菜单还停在原地」。标题行按下必须 `preventDefault`（U12），而取消 `pointerdown` 会连带取消兼容鼠标事件，antd 的「点外部关闭」也就永远收不到——只能由壳显式收 |

---

## 9 对既有文档的取代

| 编号 | 被取代的表述 | 本文口径 |
|---|---|---|
| M1 | 「放置栏浮在画布左上角、不占栅格列」（I69c，已归档） | 默认悬浮在画布左上；显式停靠时占左区域（L1 / L4） |
| M2 | 「`.side` 是唯一滚动容器」（I69c，已归档） | 改为「同一时刻只有一个主导滚动容器」（J13） |
| M3 | 分区表「其它位置不新增浮层」（quicktask D3） | 扩展「停靠区域」一格（左 / 右 / 底）；悬浮坞只能出现在 `.dockLayer` 内，仍受分区表约束 |
| M4 | 本文旧版「槽位 `left` / `right`、`collapsed` 是面板第三种形态」 | 槽位改称区域并扩到三值；区域折叠是区域属性、面板收起是面板自身布尔，二者都不进形态枚举（T2 / T3 / T4 / T8 / J20） |

归档件按项目规则冻结，**不修改**；活跃文档不得再用路径指向归档目录，故以上取代只在本文件声明，并在引用处用「文档名 +（已归档）」的形式。

---

## 10 门禁

| 编号 | 门禁 |
|---|---|
| G1 | `npm run typecheck`、`npm run lint` 通过 |
| G2 | `npm run test` 全绿，含 `palette.test.ts` 按新文件名重写后的断言、`dock.test.ts` 覆盖 `DockArea` / `DockPanel` 契约 |
| G3 | `npm run contract:verify` 零 diff（J17） |
| G4 | `src/features/__tests__/orchestrationBoundary.test.ts` 通过：新 CSS 只用 `--ant-*` / 既有变量，无硬编码颜色 |
| G5 | 布局回归：`OrchestrationPage.tsx` 中四个区域子项都有显式 `grid-column` / `grid-row` 类名，源码断言覆盖（L1a） |

---

## 11 验收

| 编号 | 可观察结果 |
|---|---|
| A1 | 放置栏停靠 / 悬浮切换后，画布的缩放与平移**保持不变**（世界坐标未被重置） |
| A2 | 悬浮面板拖到四角均不越出 `.dockLayer`，越界时贴边夹取 |
| A3 | 参数面板切悬浮时，若放置栏正在悬浮，放置栏自动回左区域 |
| A4 | 悬浮面板内按 `Esc` 回到上次所在区域，面板仍在 |
| A5 | 清空画布选中后，悬浮的参数面板回右区域并显示空态，不消失 |
| A6 | 从放置栏拖条目进画布能落卡：拖出会话生效、画布内松手按落点落卡、拖回放置栏或拖出画布松手则取消（U10 / J19） |
| A7 | `locked` 下放置栏不渲染，参数面板不可编辑（与现状一致） |
| A8 | 拖动中面板层级高于其它浮层，释放后回落，不残留 `data-dock-dragging` |
| A9 | 画布卡片拖到放置栏内容区松手后卡片消失，其两端边与所在分组同步移除 |
| A10 | 拖动中指针进入回收区时内容区高亮并显示「松手删除」提示，离开后提示消失且卡片不删除 |
| A11 | 悬浮面板只剩标题条时（无条目区）不构成回收区：拖到标题条上松手只按落点移动卡片，不删除 |
| A12 | 参数面板模式下拉只出现 agent 系列模式；草稿里已有的非 agent 模式不再出现在选项里 |
| A13 | 点击放置栏条目（落点为视口中心）：第一张落在中心，后续每张沿右下错开 24px（`+0 / +24 / +48 / …`）；平移视口后点空白处不错位（U11） |
| A14 | 首次进入编排页：放置栏浮在画布左上（距边缘 `DOCK_MARGIN`），左区域尺寸为零、画布宽度与改造前一致；右区域与底区域正常占位，画布**不塌陷**（L1a） |
| A15 | 折叠右区域后剩 28px 竖条，点击竖条恢复原宽度，参数面板的选中态与滚动位置不变；折叠底区域同理剩横条 |
| A16 | 把参数面板拖到画布任意位置松手：若落在底区域矩形内则停靠底区域、落在右区域则停靠右区域、都不在则保持悬浮；从悬浮拖回左区域后放置栏回到左区域（U12） |
| A17 | 悬浮态点放置栏标题行的收起按钮：面板只剩一条标题行（条目区隐藏），再点一次恢复原状且条目滚动位置不变；停靠态看不到该按钮、内容恒展开，收起后仍可拖标题行（U15 / T8） |
| A18 | 放置栏或汇总面板停靠右区域时，运行面板仍在顶部，发起表单与「发起运行」按钮的位置不变；新增面板只占用其下方空间，超出时由区域内容滚动（J23） |
| A19 | 工具栏「视图」菜单里勾选「记住视图」后把参数面板停靠底区域并折叠右区域，离开编排页再进入，两处都按记忆恢复；取消勾选后同样操作再进入，回默认视图（放置栏悬浮左上、参数面板右区域、区域全展开） |
| A20 | 视图菜单点「恢复默认视图」：三块面板归位、区域全展开、画布缩放与平移回到基线；「记住视图」的勾选状态不变，草稿与选中不受影响 |
| A21 | 打开某面板的形态菜单后，按住它的标题行拖到别处（或拖回某区域）：菜单在按下瞬间收起，不会出现「面板走了、菜单还停在原位置」 |

---

## 12 不做

| 编号 | 不做 | 理由 |
|---|---|---|
| X1 | 区域内标签页、区域分割比例协商、面板互换顺序 | 右区域只有两个面板，固定竖向堆叠足够；标签页与分割条会各引入一套状态机（J22） |
| X2 | 跨窗口浮窗、多窗口同步 | I88 与既有结论已否决：跨进程写冲突是硬问题 |
| X3 | `top` 区域 | 画布上方已有工具栏与页头浮层，再开区域会直接撞分区表 |
| X4 | 停靠偏好进 Rust 配置（配置项 / `prefs.json`） | 进配置要动 Rust 侧与 `contract:gen`（违反 J17）；视图记忆由 J24 以 `localStorage` 承担，不需要配置通道 |
| X5 | 自动 fit 视口到卡片区 | 视口数学属 I69d 已闭合范围；现成「复位视图」按钮已覆盖该需求 |
| X6 | 引入第三方停靠库 | J15 |
| X7 | 拖回删除的确认弹窗与撤销 / 重做 | 拖回是显式手势，加确认会把「拖一下就删」变成两次操作；撤销属独立波次 |
| X8 | 把回收区做成「拖回 = 复制 / 收藏」 | 回收区只承载删除；同一区域兼作来源与去处会让放置栏心智冲突 |
| X9 | 区域尺寸的手工拖拽调节（分隔条 resize） | 需要额外的尺寸状态、最小 / 最大夹取与指针链路；本阶段区域尺寸为常量，先解决「区域是否存在」，resize 另立议题 |

---

## 13 风险

| 编号 | 风险 | 处置 |
|---|---|---|
| R1 | 区域展开后画布变窄，卡片落到视口外 | 明确为期望行为（§5 末）；用户用「复位视图」回到卡片区；不新增自动 fit（X5） |
| R2 | 栅格自动流导致画布塌成 0 宽（P2 已实际发生） | L1a 显式列位 + L1b 区域容器恒在 + G5 源码断言，三处同时约束（J7） |
| R3 | 区域滚动与面板滚动叠加出双滚动条 | J13 的「主导唯一」规则 + L6：同一时刻只有一个容器可滚 |
| R4 | 悬浮面板互相遮挡 | J10 互斥 + L5 夹取 + U2 `Esc` 回落 |
| R5 | 选中清空后悬浮面板空白 | U5 回落右区域，内容空态由 `ParamPanel` 自渲染 |
| R6 | 拆壳导致 `palette.test.ts` 五条源码正则失效 | 按新文件名**重写**断言而非删除（G2）；同时扩充 `dock.test.ts` 覆盖区域契约 |
| R7 | 悬浮坞层级与画布端点手柄层冲突 | Z4 明确二者不在同一竞争面；手柄层仍在 `.canvasHost` 内，坞为兄弟节点恒在上 |
| R8 | 拖动边界依赖 `offsetParent` 的隐式语义残留 | T5 + L3/L5：边界只从 `.dockLayer` 矩形取，壳内不出现 `offsetParent` |
| R9 | 拖回删除误删卡片 | U8 高亮 + 提示，U9 矩形判定严格；删除走既有 `removed` 链路，保存模板前仍可用「放弃修改」整份回退 |
| R10 | 跨区域拖动落点命中错误区域（区域矩形未随折叠更新） | C10 每次拖面板开始时重读四个区域矩形，折叠后条带矩形也计入命中；命中优先级按区域层序固定（底 > 右 > 左） |

---

## 14 阶段

| 阶段 | 范围 | 依赖 | 出口 |
|---|---|---|---|
| P1 | 抽 `DockPanel` 壳；`CanvasPalette` 拆为壳 + `CanvasPaletteList`；标题行右端改顶部小菜单；**面板自身收起（T8 / U15）**；仍浮在画布左上角，布局与画布行为零变化 | 无 | G1 / G2（`palette.test.ts` 重写 + `dock.test.ts` 新增）——**已实施**（面板收起为补充项，见 A17） |
| P2 | 抽 `DockArea` 壳；`.body` 改 2 行 × 3 列并显式列位；四个区域容器恒在；左 / 右 / 底区域尺寸常量与空态；折叠条带；放置栏默认悬浮、可停靠左区域 | P1 | A14 / A15 / L1a；G5——**已实施** |
| P3 | `ParamPanel` 套壳进右区域 + 悬浮态；层级刻度与互斥落地；运行面板与参数面板在右区域内竖向堆叠 | P2 | A1 / A3 / A4 / A5 / A8——**已实施**（`Esc` 回落落在壳内，互斥与 U5 回落落在编排页） |
| P4 | 汇总列表进底区域，退役 `.issuePanel` 的绝对定位；底区域折叠 / 展开 | P3 | A15（底区域半边）；N13 分区表升级为「区域分区」——**已实施** |
| P5 | 回收区：卡片拖回放置栏内容区松手即删除（含高亮与提示、矩形缓存） | P1 | A9 / A10 / A11；G1 / G2——**已实施** |
| P6 | 参数面板模式下拉限定 agent 系列（`kind === "agent"` 过滤） | 无 | A12——**已实施** |
| P7 | 面板跨区域移动：拖标题条吸附 + 菜单直选目标区域；区域矩形缓存（C10） | P2 / P3 | A16——**已实施** |
| P8 | 视图菜单：记住视图（`localStorage` 记忆归属与折叠）+ 恢复默认视图（面板归位、区域展开、画布回基线） | P2 / P3 | A19 / A20——**已实施** |

P1 – P8 全部实施：显式列位与区域容器恒在、参数面板在右区域、汇总列表进底区域、回收区、模式过滤、跨区域拖拽吸附、视图菜单与视图记忆均已落地。P7 的拾起手势在 `DockPanel` 内上报（`onPickup` / `onDrop`），区域矩形缓存与落点命中归编排页（C10），跟随监听挂在 window 上以跨面板重挂载存活；停靠态标题行按下即转悬浮并跟随，松手命中区域即停靠、未命中留在悬浮，悬浮态单击（位移小于阈值）不吸附。P8 的记忆模块在 `src/features/dock/viewPrefs.ts`，写回只跟随「归属」与折叠，拖动中的位移变化不落盘。