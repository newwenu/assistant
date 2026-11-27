import { describe, expect, it } from "vitest";
import zhCN from "@/i18n/locales/zh-CN.json";
import enUS from "@/i18n/locales/en-US.json";
import { readRepoFile } from "@/test-utils/paths";

const TABLE_FILE = "src/settings/pages/storage/EntryTable.tsx";
const DIALOG_FILE = "src/settings/pages/storage/EntryManageDialog.tsx";
const BLOCK_FILE = "src/settings/pages/storage/EntryBlock.tsx";
const CSS_FILE = "src/settings/pages/storage/storage.css";

function localeHas(locale: unknown, key: string): boolean {
  let node: unknown = locale;
  for (const segment of key.split(".")) {
    if (typeof node !== "object" || node === null) return false;
    node = (node as Record<string, unknown>)[segment];
  }
  return typeof node === "string" && node.length > 0;
}

/**
 * 存储条目管理弹窗（I85）。
 *
 * 渲染层门禁沿用「源码结构 + 文案键」测试（仓库无 jsdom，见
 * `src/chat/tool/__tests__/panelStructure.test.ts`），不断言像素。
 */
describe("存储条目：管理弹窗入口", () => {
  const table = readRepoFile(TABLE_FILE);
  const dialog = readRepoFile(DIALOG_FILE);
  const block = readRepoFile(BLOCK_FILE);
  const css = readRepoFile(CSS_FILE);

  it("操作列恒渲染唯一的管理按钮，旧动作组合分支已删除", () => {
    expect(table).toContain("settings.storage.entries.manage_button");
    expect(table).toContain("onManage(row.key)");

    for (const legacy of [
      "renderActions",
      "renderCleanup",
      "renderOpenDir",
      "storage-entry-dash",
      "storage-entry-actions",
    ]) {
      expect(table).not.toContain(legacy);
    }
    expect(css).not.toContain(".storage-entry-dash");
    expect(css).not.toContain(".storage-entry-actions");
  });

  it("表格行不再承载详情：无行内展开与对应 ARIA", () => {
    for (const legacy of [
      "aria-expanded",
      "aria-controls",
      "detailDomId",
      "expandedKey",
      "storage-entry-detail-wrap",
    ]) {
      expect(table).not.toContain(legacy);
    }
    expect(css).not.toContain(".storage-entry-detail-wrap");
  });

  it("弹窗组件不读原始 DTO 判据，只用弹窗视图", () => {
    expect(dialog).toContain("EntryManageView");
    expect(dialog).toContain("<EntryDetail");
    expect(dialog).not.toContain("entry.reclaim");
    expect(dialog).not.toContain("entry.canOpenDir");
    expect(dialog).not.toContain("StorageEntryDto");
  });

  it("弹窗内不可用原因走内联文字，不走 tooltip", () => {
    expect(dialog).toContain("storage-entry-manage-hint");
    expect(dialog).not.toContain("Tooltip");
  });

  it("弹窗做焦点回还：打开前记录、关闭后 focus()", () => {
    expect(dialog).toContain("triggerRef");
    expect(dialog).toContain("document.activeElement");
    expect(dialog).toContain("triggerRef.current?.focus()");
  });

  it("清理先关闭管理弹窗再走确认弹窗（不嵌套 Modal）", () => {
    const start = block.indexOf("const handleCleanup = useCallback(");
    expect(start).toBeGreaterThanOrEqual(0);
    const body = block.slice(
      start,
      block.indexOf("}, [manageEntry, cleanup]);"),
    );
    expect(body).toContain("setManageKey(null);");
    expect(body.indexOf("setManageKey(null);")).toBeLessThan(
      body.indexOf("requestCleanup("),
    );
  });

  it("manage_button 在 zh-CN 与 en-US 都存在", () => {
    expect(localeHas(zhCN, "settings.storage.entries.manage_button")).toBe(
      true,
    );
    expect(localeHas(enUS, "settings.storage.entries.manage_button")).toBe(
      true,
    );
  });
});
