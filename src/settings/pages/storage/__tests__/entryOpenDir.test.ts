import { describe, expect, it } from "vitest";
import zhCN from "@/i18n/locales/zh-CN.json";
import enUS from "@/i18n/locales/en-US.json";
import { readRepoFile } from "@/test-utils/paths";

const ENTRY_TABLE_FILE = "src/settings/pages/storage/EntryTable.tsx";
const DIALOG_FILE = "src/settings/pages/storage/EntryManageDialog.tsx";

const OPEN_DIR_KEYS = [
  "settings.storage.entries.open_dir_button",
  "settings.storage.entries.open_dir_unavailable",
  "settings.storage.entries.open_dir_failed",
  "settings.storage.entries.open_dir_failed_generic",
];

const CORE_KEYS = [
  "attachments",
  "attachments/derived",
  "tool-results",
  "tool-index",
  "mascot-assets",
  "assistant.db",
  "logs",
  "crashes",
  "EBWebView",
  "config.json",
  "orb-config.json",
  "mascot-config.json",
];

function localeHas(locale: unknown, key: string): boolean {
  let node: unknown = locale;
  for (const segment of key.split(".")) {
    if (typeof node !== "object" || node === null) return false;
    node = (node as Record<string, unknown>)[segment];
  }
  return typeof node === "string" && node.length > 0;
}

/** 取 `from` 起点到 `to` 标记之间的源码片段，用来把单个分支体单独拿出来断言。 */
function slice(text: string, from: string, to: string): string {
  const start = text.indexOf(from);
  expect(start, `缺少片段起点：${from}`).toBeGreaterThanOrEqual(0);
  const end = text.indexOf(to, start);
  expect(end, `缺少片段终点：${to}`).toBeGreaterThan(start);
  return text.slice(start, end);
}

/**
 * 存储条目「打开目录」按钮（I81 §6.2 / §6.7；渲染落点按 I85 R3 迁入管理弹窗）。
 *
 * 仓库无 jsdom 与 `@testing-library/react`（`src/chat/tool/__tests__/panelStructure.test.ts`
 * 已记录该约束），渲染层门禁沿用「源码结构 + 文案键」测试，不断言像素（V15）。
 */
describe("存储条目：打开目录按钮", () => {
  const source = readRepoFile(DIALOG_FILE);

  it("4 个文案键在 zh-CN 与 en-US 都存在", () => {
    const missing: string[] = [];
    for (const key of OPEN_DIR_KEYS) {
      if (!localeHas(zhCN, key)) missing.push(`zh-CN:${key}`);
      if (!localeHas(enUS, key)) missing.push(`en-US:${key}`);
    }
    expect(missing).toEqual([]);
  });

  it("打开按钮渲染以弹窗视图 canOpenDir 为条件，且不存在 disabled 兜底分支", () => {
    expect(source).toContain("{view.canOpenDir && (");
    expect(source).not.toContain("disabled={!view.canOpenDir}");
    expect(source).not.toContain("disabled={!canOpenDir}");
    expect(source).not.toContain("entry.canOpenDir");
  });

  it("打开按钮只在 opening 为真时 loading（防连点）", () => {
    const branch = slice(source, "{view.canOpenDir && (", "</Button>");
    expect(branch).toContain("loading={opening}");
    expect(branch).toContain("onClick={onOpenDir}");
    expect(branch).toContain("open_dir_button");
  });

  it("前端无 core 条目 key 白名单（INV11），打开与否只由 DTO 透传", () => {
    const combined = `${readRepoFile(ENTRY_TABLE_FILE)}\n${source}`;
    const hits = CORE_KEYS.filter((key) => combined.includes(`"${key}"`));
    expect(hits).toEqual([]);
  });
});
