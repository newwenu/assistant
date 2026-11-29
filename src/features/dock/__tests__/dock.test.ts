import { describe, expect, it } from "vitest";
import { readRepoFile } from "@/test-utils/paths";

const DOCK = readRepoFile("src/features/dock/DockPanel.tsx");
const PALETTE = readRepoFile("src/features/canvas/CanvasPalette.tsx");
const PALETTE_LIST = readRepoFile("src/features/canvas/CanvasPaletteList.tsx");

describe("停靠坞外壳", () => {
  it("形态 / 槽位 / 拖动中只写在语义根上", () => {
    expect(DOCK).toContain('data-dock-panel="true"');
    expect(DOCK).toContain("data-dock-slot={slot}");
    expect(DOCK).toContain("data-dock-mode={mode}");
    expect(DOCK).toContain('data-dock-dragging={dragging ? "true" : "false"}');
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
    expect(DOCK).toContain("labels.collapse");
    expect(DOCK).toContain("labels.expand");
  });

  it("非模态：不用 dialog 角色抢焦点", () => {
    expect(DOCK).not.toContain('role="dialog"');
  });

  it("外壳与内容分离：放置栏只组装，列表自成文件", () => {
    expect(PALETTE).toContain("<DockPanel");
    expect(PALETTE).toContain("<CanvasPaletteList");
    expect(PALETTE_LIST).not.toContain("DockPanel");
    expect(PALETTE_LIST).toContain("export const CARD_KIND_MIME");
  });
});
