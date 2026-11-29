import { describe, expect, it } from "vitest";
import { enUS, zhCN } from "@/i18n/locales/index.generated";
import { readRepoFile } from "@/test-utils/paths";

const PALETTE = readRepoFile("src/features/canvas/CanvasPalette.tsx");
const PALETTE_LIST = readRepoFile("src/features/canvas/CanvasPaletteList.tsx");
const DOCK = readRepoFile("src/features/dock/DockPanel.tsx");
const CANVAS_CSS = readRepoFile("src/features/canvas/canvas.module.css");

describe("放置栏顶部菜单", () => {
  it("标题行右端是形态菜单，不是单键开关", () => {
    expect(DOCK).toContain('aria-haspopup="menu"');
    expect(DOCK).toContain("menu={menuProps}");
    expect(DOCK).not.toContain("aria-expanded={!collapsed}");
  });

  it("菜单三项即三种形态，当前形态为选中项", () => {
    expect(DOCK).toContain(
      'const DOCK_MODES: readonly DockMode[] = ["docked", "floating", "collapsed"];',
    );
    expect(DOCK).toContain("selectable: true");
    expect(DOCK).toContain("selectedKeys: [mode]");
  });

  it("收起状态写在语义根上，样式按消费方类名限定", () => {
    expect(DOCK).toContain("data-dock-mode={mode}");
    expect(CANVAS_CSS).toContain('.palette[data-dock-mode="collapsed"] {');
    expect(CANVAS_CSS).toContain(
      '.palette[data-dock-mode="collapsed"] .paletteHead {',
    );
  });

  it("收起后不再渲染条目列表，只剩标题行", () => {
    expect(PALETTE).toContain('{mode === "collapsed" ? null : (');
    expect(PALETTE_LIST).toContain("<ul className={styles.paletteList}>");
  });

  it("菜单按钮按下不冒泡到标题行拖动柄", () => {
    expect(DOCK).toContain(
      "onPointerDown={(event) => event.stopPropagation()}",
    );
  });

  it("菜单与形态文案两种语言齐备", () => {
    for (const locale of [zhCN, enUS]) {
      for (const key of [
        "palette_menu",
        "palette_docked",
        "palette_floating",
        "palette_collapse",
      ]) {
        expect(locale.canvas[key as keyof typeof locale.canvas]).toBeTruthy();
      }
    }
  });
});
