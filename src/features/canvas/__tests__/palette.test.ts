import { describe, expect, it } from "vitest";
import { enUS, zhCN } from "@/i18n/locales/index.generated";
import { readRepoFile } from "@/test-utils/paths";

const PALETTE = readRepoFile("src/features/canvas/CanvasPalette.tsx");
const PALETTE_LIST = readRepoFile("src/features/canvas/CanvasPaletteList.tsx");
const VIEWPORT = readRepoFile("src/features/canvas/CanvasViewport.tsx");
const DOCK = readRepoFile("src/features/dock/DockPanel.tsx");
const CANVAS_CSS = readRepoFile("src/features/canvas/canvas.module.css");

describe("放置栏顶部菜单", () => {
  it("标题行右端是形态菜单，不是单键开关", () => {
    expect(DOCK).toContain('aria-haspopup="menu"');
    expect(DOCK).toContain("menu={menuProps}");
    expect(DOCK).not.toContain("aria-expanded={!collapsed}");
  });

  it("菜单四项即三个区域 + 悬浮，选中项由形态与区域共同决定", () => {
    expect(DOCK).toContain(
      'const DOCK_MENU_KEYS: readonly (DockArea | "floating")[] = [',
    );
    expect(DOCK).toContain("selectable: true");
    expect(DOCK).toContain("selectedKeys: [selectedKey]");
    expect(DOCK).toContain('const selectedKey = floating ? "floating" : area;');
  });

  it("形态只有停靠与悬浮：折叠归区域，不归面板", () => {
    expect(DOCK).toContain('export type DockMode = "docked" | "floating";');
    expect(DOCK).not.toContain('"collapsed"');
  });

  it("停靠态由区域排版：满宽、去浮层装饰、标题行不再可拖", () => {
    expect(DOCK).toContain("data-dock-mode={mode}");
    expect(CANVAS_CSS).toContain('.palette[data-dock-mode="docked"] {');
    expect(CANVAS_CSS).toContain(
      '.palette[data-dock-mode="docked"] .paletteHead {',
    );
  });

  it("菜单按钮按下不冒泡到标题行拖动柄", () => {
    expect(DOCK).toContain(
      "onPointerDown={(event) => event.stopPropagation()}",
    );
  });

  it("菜单、区域与折叠文案两种语言齐备", () => {
    for (const locale of [zhCN, enUS]) {
      for (const key of [
        "palette_menu",
        "palette_floating",
        "palette_dock_left",
        "palette_dock_right",
        "palette_dock_bottom",
        "palette_minimize",
        "palette_expand",
        "palette_trash_hint",
        "dock_area_left",
        "dock_area_right",
        "dock_area_bottom",
        "dock_expand",
        "dock_collapse",
      ]) {
        expect(locale.canvas[key as keyof typeof locale.canvas]).toBeTruthy();
      }
    }
  });
});

describe("放置栏拖出", () => {
  it("拖出走指针捕获，不依赖 HTML5 拖放（Windows 上被 Tauri 接管）", () => {
    expect(PALETTE_LIST).toContain("setPointerCapture(event.pointerId)");
    expect(PALETTE_LIST).toContain("DRAG_OUT_THRESHOLD");
    expect(PALETTE_LIST).not.toContain("draggable");
    expect(VIEWPORT).not.toContain("onDragOver");
    expect(VIEWPORT).not.toContain("dataTransfer");
  });

  it("越过阈值才升级为拖出，面板矩形只读一次", () => {
    expect(PALETTE_LIST).toContain("drag.active = true");
    expect(PALETTE_LIST).toContain('closest("[data-dock-panel]")');
    expect(PALETTE_LIST).toContain("onDragOut?.");
  });

  it("拖出后松手补的 click 被吞掉，不会在视口中心再落一张", () => {
    expect(PALETTE_LIST).toContain("swallowClickRef.current = true");
    expect(PALETTE_LIST).toContain("if (swallowClickRef.current) {");
  });

  it("视口在窗口层面听指针：画布内且不在放置栏内才落卡", () => {
    expect(VIEWPORT).toContain('window.addEventListener("pointermove"');
    expect(VIEWPORT).toContain('window.addEventListener("pointerup"');
    expect(VIEWPORT).toContain('window.addEventListener("pointercancel"');
    expect(VIEWPORT).toContain("!isPointInRect(paletteDrag.source");
    expect(VIEWPORT).toContain("onPaletteDragDoneRef.current?.()");
  });
});

describe("放置栏回收区", () => {
  it("内容区是回收区：标记与高亮状态都写在内容根上", () => {
    expect(PALETTE_LIST).toContain("data-canvas-trash");
    expect(PALETTE_LIST).toContain("data-trash-active={trashActive === true}");
    expect(PALETTE_LIST).toContain("trashRef");
  });

  it("回收语义不上浮到壳：壳只透传，不认回收区", () => {
    expect(PALETTE).toContain("trashRef={trashRef}");
    expect(PALETTE).toContain("trashActive={trashActive}");
    expect(DOCK).not.toContain("trash");
  });

  it("高亮与提示只用既有变量，不写硬编码颜色", () => {
    expect(CANVAS_CSS).toContain('.paletteDrop[data-trash-active="true"] {');
    expect(CANVAS_CSS).toContain("var(--ant-color-error-bg)");
    expect(CANVAS_CSS).toContain("var(--ant-color-error)");
  });
});
