import { describe, expect, it } from "vitest";
import { enUS, zhCN } from "@/i18n/locales/index.generated";
import { readRepoFile } from "@/test-utils/paths";

const PALETTE = readRepoFile("src/features/canvas/CanvasPalette.tsx");
const CANVAS_CSS = readRepoFile("src/features/canvas/canvas.module.css");

describe("放置栏收起", () => {
  it("标题行带收起开关，状态经 aria-expanded 表达", () => {
    expect(PALETTE).toContain("aria-expanded={!collapsed}");
    expect(PALETTE).toContain("onClick={() => setCollapsed(");
  });

  it("收起状态写在语义根，且样式以模块类名限定消费", () => {
    expect(PALETTE).toContain('data-collapsed={collapsed ? "true" : "false"}');
    expect(CANVAS_CSS).toContain('.palette[data-collapsed="true"] {');
    expect(CANVAS_CSS).toContain(
      '.palette[data-collapsed="true"] .paletteHead {',
    );
  });

  it("收起后不再渲染条目列表，只剩标题行", () => {
    expect(PALETTE).toContain("{collapsed ? null : (");
    expect(PALETTE).toContain("<ul className={styles.paletteList}>");
  });

  it("开关按下不冒泡到标题行拖动柄", () => {
    expect(PALETTE).toContain(
      "onPointerDown={(event) => event.stopPropagation()}",
    );
  });

  it("收起 / 展开文案两种语言齐备", () => {
    expect(zhCN.canvas.palette_collapse.length).toBeGreaterThan(0);
    expect(zhCN.canvas.palette_expand.length).toBeGreaterThan(0);
    expect(enUS.canvas.palette_collapse.length).toBeGreaterThan(0);
    expect(enUS.canvas.palette_expand.length).toBeGreaterThan(0);
  });
});
