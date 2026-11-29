import { describe, expect, it } from "vitest";
import { enUS, zhCN } from "@/i18n/locales/index.generated";
import { readRepoFile } from "@/test-utils/paths";

const PALETTE = readRepoFile("src/features/canvas/CanvasPalette.tsx");
const PALETTE_LIST = readRepoFile("src/features/canvas/CanvasPaletteList.tsx");
const DOCK = readRepoFile("src/features/dock/DockPanel.tsx");
const CANVAS_CSS = readRepoFile("src/features/canvas/canvas.module.css");

describe("放置栏收起", () => {
  it("标题行带收起开关，状态经 aria-expanded 表达", () => {
    expect(DOCK).toContain("aria-expanded={!collapsed}");
    expect(DOCK).toContain(
      'onClick={() => onMode(collapsed ? "floating" : "collapsed")}',
    );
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

  it("开关按下不冒泡到标题行拖动柄", () => {
    expect(DOCK).toContain(
      "onPointerDown={(event) => event.stopPropagation()}",
    );
  });

  it("收起 / 展开文案两种语言齐备", () => {
    for (const locale of [zhCN, enUS]) {
      for (const key of ["palette_collapse", "palette_expand"]) {
        expect(locale.canvas[key as keyof typeof locale.canvas]).toBeTruthy();
      }
    }
  });
});
