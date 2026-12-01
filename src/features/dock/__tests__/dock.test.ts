import { describe, expect, it } from "vitest";
import { readRepoFile } from "@/test-utils/paths";

const DOCK = readRepoFile("src/features/dock/DockPanel.tsx");
const AREA = readRepoFile("src/features/dock/DockArea.tsx");
const PALETTE = readRepoFile("src/features/canvas/CanvasPalette.tsx");
const PALETTE_LIST = readRepoFile("src/features/canvas/CanvasPaletteList.tsx");
const PALETTE_CSS = readRepoFile("src/features/canvas/canvas.module.css");
const ORCH_CSS = readRepoFile(
  "src/features/orchestration/orchestration.module.css",
);
const ORCH_PAGE = readRepoFile(
  "src/features/orchestration/OrchestrationPage.tsx",
);
const ORCH_TOOLBAR = readRepoFile(
  "src/features/orchestration/OrchestrationToolbar.tsx",
);
const VIEW_PREFS = readRepoFile("src/features/dock/viewPrefs.ts");
const VIEWPORT = readRepoFile("src/features/canvas/CanvasViewport.tsx");
const ORCH_I18N = readRepoFile("src/i18n/locales/zh-CN/orch.json");

describe("停靠坞外壳", () => {
  it("形态 / 区域 / 拖动中只写在语义根上", () => {
    expect(DOCK).toMatch(/^\s*data-dock-panel$/m);
    expect(DOCK).toContain("data-dock-area={area}");
    expect(DOCK).toContain("data-dock-mode={mode}");
    expect(DOCK).toContain(
      'data-dock-dragging={dragging || draggingProp ? "true" : "false"}',
    );
  });

  it("区域三值、面板两形态：折叠不是面板形态", () => {
    expect(DOCK).toContain(
      'export type DockArea = "left" | "right" | "bottom";',
    );
    expect(DOCK).toContain('export type DockMode = "docked" | "floating";');
    expect(DOCK).not.toContain('"collapsed"');
  });

  it("夹取边界取自消费方给的漫游容器，不隐式推导", () => {
    expect(DOCK).toContain("boundsRef.current");
    expect(DOCK).not.toMatch(/\.offsetParent\b/);
    expect(DOCK).toContain("export const DOCK_MARGIN = 12;");
  });

  it("拖动两轴都夹取，上限不小于下限", () => {
    expect(DOCK).toMatch(/clamp\(\s*drag\.origin\.x/);
    expect(DOCK).toMatch(/clamp\(\s*drag\.origin\.y/);
    expect(DOCK).toMatch(/Math\.max\(max, min\)/);
  });

  it("壳不认识内容与文案：不自带 i18n、不读业务状态", () => {
    expect(DOCK).not.toContain("useTranslation");
    expect(DOCK).toContain("labels[key]");
    expect(DOCK).toContain("labels.menu");
  });

  it("非模态：不用 dialog 角色抢焦点", () => {
    expect(DOCK).not.toContain('role="dialog"');
  });

  it("收起是面板自身的能力：独立布尔，不进形态枚举", () => {
    expect(DOCK).toContain(
      'data-dock-minimized={collapsed ? "true" : "false"}',
    );
    expect(DOCK).toContain("const collapsed = floating && minimized;");
    expect(DOCK).toContain("setMinimized((value) => !value)");
    expect(DOCK).toContain("labels.minimize");
    expect(DOCK).toContain("labels.expand");
    expect(DOCK).toContain("aria-expanded={!minimized}");
  });

  it("收起按钮只在悬浮态渲染：停靠态隐藏按钮、内容恒展开", () => {
    expect(DOCK).toContain("{floating ? (\n          <Button");
    expect(DOCK).toContain(
      "onClick={() => setMinimized((value) => !value)}\n          />\n        ) : null}",
    );
  });

  it("收起只隐藏内容容器，不卸载内容", () => {
    expect(DOCK).toContain("<div className={classNames.body}>{children}</div>");
    expect(PALETTE_CSS).toContain(
      '.palette[data-dock-minimized="true"] .paletteBody {',
    );
    expect(PALETTE_CSS).toContain("display: none;");
  });

  it("悬浮态按 Esc 回落区域，且只认面板内的按键", () => {
    expect(DOCK).toContain('if (event.key !== "Escape") return;');
    expect(DOCK).toContain("panel.contains(event.target as Node | null)");
    expect(DOCK).toContain('onMode("docked")');
  });

  it("外壳与内容分离：放置栏只组装，列表自成文件", () => {
    expect(PALETTE).toContain("<DockPanel");
    expect(PALETTE).toContain("<CanvasPaletteList");
    expect(PALETTE_LIST).not.toContain("DockPanel");
    expect(PALETTE_LIST).toContain("onDragOut");
    expect(PALETTE_LIST).not.toContain("dataTransfer");
  });
});

describe("停靠区域", () => {
  it("区域根节点是裸标记，区域 / 折叠 / 空态才是状态", () => {
    expect(AREA).toMatch(/^\s*data-dock-area-host$/m);
    expect(AREA).toContain("data-dock-area={area}");
    expect(ORCH_PAGE).toContain("[data-dock-area-host]");
    expect(ORCH_PAGE).not.toContain('[data-dock-area-host="true"]');
  });

  it("折叠是区域属性：条带可展开、内容隐藏但不卸载", () => {
    expect(AREA).toContain(
      'data-dock-area-collapsed={collapsed ? "true" : "false"}',
    );
    expect(AREA).toContain(
      'data-dock-collapsed={collapsed ? "true" : "false"}',
    );
    expect(AREA).toContain("aria-expanded={false}");
  });

  it("空区域尺寸为零但节点恒在，装饰全部关闭", () => {
    expect(AREA).toContain('data-dock-area-empty={empty ? "true" : "false"}');
    expect(ORCH_CSS).toContain('.dockArea[data-dock-area-empty="true"] {');
  });

  it("栅格显式列位：画布不掉列，底区域横跨三列", () => {
    expect(ORCH_CSS).toContain(
      "grid-template-columns: auto minmax(0, 1fr) auto;",
    );
    expect(ORCH_CSS).toContain("grid-template-rows: minmax(0, 1fr) auto;");
    expect(ORCH_CSS).toContain("grid-column: 1;");
    expect(ORCH_CSS).toContain("grid-column: 2;");
    expect(ORCH_CSS).toContain("grid-column: 3;");
    expect(ORCH_CSS).toContain("grid-column: 1 / -1;");
  });

  it("悬浮坞层铺满主体，默认不吃指针", () => {
    expect(ORCH_CSS).toContain(".dockLayer {");
    expect(ORCH_CSS).toContain("pointer-events: none;");
    expect(ORCH_CSS).toContain(".dockLayer > * {");
  });
});

describe("面板落坞（P3）", () => {
  it("参数面板由同一壳组装，外观来自编排页 CSS", () => {
    expect(ORCH_PAGE).toContain("<DockPanel");
    expect(ORCH_PAGE).toContain("classNames={PARAM_CLASSES}");
    expect(ORCH_CSS).toContain('.dockPanel[data-dock-mode="docked"] {');
  });

  it("悬浮互斥：同一时刻最多一个面板悬浮", () => {
    expect(ORCH_PAGE).toContain('if (mode === "floating") {');
    expect(ORCH_PAGE).toContain(
      'prev.mode === "docked" ? prev : { ...prev, mode: "docked" }',
    );
  });

  it("选中清空时参数面板回落右区域", () => {
    expect(ORCH_PAGE).toContain('{ ...prev, mode: "docked", area: "right" }');
  });

  it("面板在三个区域与坞层都有挂点，实例唯一", () => {
    expect(ORCH_PAGE).toContain('paramDock.area === "left" ? paramNode : null');
    expect(ORCH_PAGE).toContain(
      'paramDock.area === "right" ? paramNode : null',
    );
    expect(ORCH_PAGE).toContain(
      'paramDock.area === "bottom" ? paramNode : null',
    );
    expect(ORCH_PAGE).toContain("{paramDocked ? null : paramNode}");
  });

  it("右区域的运行面板恒在顶部：新入面板排在它下面，不顶开表单", () => {
    const start = ORCH_PAGE.indexOf('area="right"');
    const end = ORCH_PAGE.indexOf("</DockArea>", start);
    expect(start).toBeGreaterThan(-1);
    expect(end).toBeGreaterThan(start);
    const block = ORCH_PAGE.slice(start, end);
    const run = block.indexOf("<RunPanel");
    expect(run).toBeGreaterThan(-1);
    for (const marker of [
      'paletteDock.area === "right"',
      'paramDock.area === "right"',
      'issueDock.area === "right"',
    ]) {
      expect(block.indexOf(marker)).toBeGreaterThan(run);
    }
  });

  it("停靠态内容交给区域统一滚动，不叠第二根滚动条", () => {
    expect(ORCH_CSS).toContain(
      '.dockPanel[data-dock-mode="docked"] .dockPanelBody {',
    );
    expect(ORCH_CSS).toContain("overflow: visible;");
  });
});

describe("汇总列表落底区域（P4）", () => {
  it("汇总列表由同一壳组装，外观来自编排页 CSS", () => {
    expect(ORCH_PAGE).toContain("classNames={ISSUE_CLASSES}");
    expect(ORCH_PAGE).toContain(
      "root: `${styles.dockPanel} ${styles.issuePanel}`",
    );
    expect(ORCH_CSS).toContain(".issuePanel {");
  });

  it("有待修项才渲染，清空即回到底区域空态", () => {
    expect(ORCH_PAGE).toContain("issueRows.length === 0 ? null :");
    expect(ORCH_PAGE).toContain(
      'issueDock.area === "bottom" ? issueNode : null',
    );
  });

  it("不再挂在画布右上角：画布宿主里没有汇总列表", () => {
    const hostStart = ORCH_PAGE.indexOf("styles.canvasHost");
    const hostEnd = ORCH_PAGE.indexOf("</div>", hostStart);
    expect(ORCH_PAGE.slice(hostStart, hostEnd)).not.toContain("<IssueList");
    expect(ORCH_CSS).not.toContain("top: 56px;");
    expect(ORCH_CSS).not.toContain("right: 12px;");
  });

  it("汇总面板也在三个区域与坞层有挂点，实例唯一", () => {
    expect(ORCH_PAGE).toContain('issueDock.area === "left" ? issueNode : null');
    expect(ORCH_PAGE).toContain(
      'issueDock.area === "right" ? issueNode : null',
    );
    expect(ORCH_PAGE).toContain(
      'issueDock.area === "bottom" ? issueNode : null',
    );
    expect(ORCH_PAGE).toContain("{issueDocked ? null : issueNode}");
  });
});

describe("跨区域拖拽吸附（P7）", () => {
  it("标题行按下两种形态都上报拾起，停靠态不在壳内自起拖动", () => {
    expect(DOCK).toContain("onPickup?.({\n        pointerId: event.pointerId,");
    expect(DOCK).toContain("if (!floating) return;");
  });

  it("形态菜单的弹层按下不触发拾起：只认标题行子树内的按下", () => {
    expect(DOCK).toContain(
      "if (!event.currentTarget.contains(event.target as Node)) return;",
    );
  });

  it("悬浮态拖动松手上报落点，落点判定归编排页", () => {
    expect(DOCK).toContain(
      "onDrop?.({ clientX: event.clientX, clientY: event.clientY });",
    );
    expect(DOCK).not.toContain("elementFromPoint");
  });

  it("区域矩形缓存：拾起时读一次，拖动中只做坐标比较", () => {
    expect(ORCH_PAGE).toContain("dragAreasRef.current = readAreaRects();");
    expect(ORCH_PAGE).toContain(
      "const areas = dragAreasRef.current ?? readAreaRects();",
    );
    expect(ORCH_PAGE).not.toContain("elementFromPoint");
  });

  it("落点命中按区域层序固定：底 > 右 > 左", () => {
    expect(ORCH_PAGE).toContain(
      'const DOCK_HIT_ORDER: readonly DockAreaName[] = ["bottom", "right", "left"];',
    );
  });

  it("拾起即转悬浮并保留上次区域供 Esc 回落", () => {
    expect(ORCH_PAGE).toContain('mode: "floating",\n        offset: origin,');
    expect(ORCH_PAGE).toContain(
      'setPanelDock(panel, (prev) => ({ ...prev, mode: "docked", area }));',
    );
  });

  it("拖动跟随挂在 window 上：面板重挂载不中断，松手 / 取消都收会话", () => {
    expect(ORCH_PAGE).toContain(
      'window.addEventListener("pointermove", handleMove);',
    );
    expect(ORCH_PAGE).toContain(
      'window.addEventListener("pointerup", handleUp);',
    );
    expect(ORCH_PAGE).toContain(
      'window.addEventListener("pointercancel", handleCancel);',
    );
  });

  it("拾起转悬浮后面板仍按拖动刻度抬升", () => {
    expect(DOCK).toContain("dragging?: boolean;");
    expect(ORCH_PAGE).toContain('dragging={dragPanel === "param"}');
    expect(ORCH_PAGE).toContain('dragging={dragPanel === "issue"}');
  });

  it("三块面板都接上拾起与落点回调", () => {
    expect(ORCH_PAGE).toContain("onPickup={handlePalettePickup}");
    expect(ORCH_PAGE).toContain("onDrop={handlePaletteDrop}");
    expect(ORCH_PAGE).toContain("onPickup={handleParamPickup}");
    expect(ORCH_PAGE).toContain("onDrop={handleParamDrop}");
    expect(ORCH_PAGE).toContain("onPickup={handleIssuePickup}");
    expect(ORCH_PAGE).toContain("onDrop={handleIssueDrop}");
  });

  it("停靠态标题行也是拖动柄，鼠标提示与手势一致", () => {
    expect(ORCH_CSS).toContain(
      '.dockPanel[data-dock-mode="docked"] .dockPanelHead {',
    );
    expect(ORCH_CSS).toContain("cursor: grab;");
  });

  it("拖动中锁住全局文本选择：拖过其它区域不连带选中", () => {
    expect(DOCK).toContain("event.preventDefault();");
    expect(DOCK).toContain('document.body.style.userSelect = "none";');
    expect(DOCK).toContain("document.body.style.userSelect = previous;");
    expect(DOCK).toContain("if (!dragging && !draggingProp) return;");
  });

  it("形态菜单受控：面板一动即收，弹层不停在原地（U16）", () => {
    expect(DOCK).toContain("const [menuOpen, setMenuOpen] = useState(false);");
    expect(DOCK).toContain("open={menuOpen}");
    expect(DOCK).toContain("onOpenChange={setMenuOpen}");
    expect(DOCK).toContain("aria-expanded={menuOpen}");
    /** 拾起 / 拖动起点：标题行按下同批收菜单。 */
    expect(DOCK).toMatch(
      /setMenuOpen\(false\);\s*\/\*\* 两种形态都在按下时上报/,
    );
    /** 外部搬动（换区域 / 转形态 / 页面接管拖动改位移）也要收。 */
    expect(DOCK).toContain(
      "}, [mode, area, offset.x, offset.y, dragging, draggingProp]);",
    );
  });
});

describe("视图菜单与视图记忆（P8）", () => {
  it("默认视图与编排页初始状态同源", () => {
    expect(VIEW_PREFS).toContain("export const DEFAULT_DOCK_VIEW");
    expect(VIEW_PREFS).toContain('palette: { mode: "floating", area: "left" }');
    expect(VIEW_PREFS).toContain('param: { mode: "docked", area: "right" }');
    expect(VIEW_PREFS).toContain('issue: { mode: "docked", area: "bottom" }');
  });

  it("记忆只含归属与折叠，不含悬浮位移", () => {
    expect(VIEW_PREFS).toContain("export interface DockPlacement");
    expect(VIEW_PREFS).not.toContain("offset");
  });

  it("关掉开关后旧记录不得生效", () => {
    expect(VIEW_PREFS).toContain("if (raw.remember !== true)");
    expect(VIEW_PREFS).toContain("return DEFAULT_DOCK_VIEW;");
  });

  it("非法字段逐项回落默认，存储不可用不抛错", () => {
    expect(VIEW_PREFS).toContain("function isMode(");
    expect(VIEW_PREFS).toContain("function isArea(");
    expect(VIEW_PREFS).toMatch(/catch \{\s*return \{\};/);
  });

  it("写回只跟随归属与折叠，拖动位移变化不落盘", () => {
    expect(ORCH_PAGE).toContain("saveDockView({");
    expect(ORCH_PAGE).toContain(
      "palette: { mode: paletteDock.mode, area: paletteDock.area },",
    );
    expect(ORCH_PAGE).not.toContain("offset: paletteDock.offset");
    expect(ORCH_PAGE).not.toContain("offset: paramDock.offset");
  });

  it("工具栏有视图菜单：记忆开关 + 恢复默认", () => {
    expect(ORCH_TOOLBAR).toContain("<Dropdown");
    expect(ORCH_PAGE).toContain(
      '{ key: "remember", label: t("orch.view.remember") }',
    );
    expect(ORCH_PAGE).toContain(
      '{ key: "reset", label: t("orch.view.reset") }',
    );
    expect(ORCH_PAGE).toContain("const restoreDefaultView = useCallback(");
  });

  it("恢复默认视图同时复位画布，不动记忆开关", () => {
    expect(ORCH_PAGE).toContain(
      "setViewReset((prev) => ({ token: (prev?.token ?? 0) + 1 }));",
    );
    expect(ORCH_PAGE).toContain("resetRequest={viewReset}");
    expect(VIEWPORT).toContain("resetRequest?: { token: number } | null;");
    expect(VIEWPORT).toContain("}, [resetRequest?.token]);");
    expect(ORCH_PAGE).not.toContain("setRememberView(false)");
  });

  it("文案中英齐备", () => {
    expect(ORCH_I18N).toContain('"remember": "记住视图"');
    expect(ORCH_I18N).toContain('"reset": "恢复默认视图"');
  });
});
