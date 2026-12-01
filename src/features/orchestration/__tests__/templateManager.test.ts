import { describe, expect, it } from "vitest";
import type { I18nPath } from "@/i18n";
import { enUS, zhCN } from "@/i18n/locales/index.generated";
import { readRepoFile } from "@/test-utils/paths";

const MODAL_FILE = "src/features/orchestration/TemplateManagerModal.tsx";
const TOOLBAR_FILE = "src/features/orchestration/OrchestrationToolbar.tsx";
const PAGE_FILE = "src/features/orchestration/OrchestrationPage.tsx";
const SESSION_FILE = "src/features/orchestration/useTemplateSession.ts";
const DRAFT_FILE = "src/features/orchestration/draft.ts";

const MANAGER_KEYS = [
  "orch.manager.entry",
  "orch.manager.title",
  "orch.manager.empty",
  "orch.manager.columnName",
  "orch.manager.columnVersion",
  "orch.manager.columnNodes",
  "orch.manager.columnEdges",
  "orch.manager.columnStatus",
  "orch.manager.columnActions",
  "orch.manager.unset",
  "orch.manager.compatible",
  "orch.manager.versionMismatch",
  "orch.manager.malformed",
  "orch.manager.open",
  "orch.manager.delete",
  "orch.manager.deleteConfirmTitle",
  "orch.manager.deleteConfirmBody",
  "orch.manager.deleteOk",
  "orch.manager.deleteCancel",
  "orch.manager.deleteFailed",
  "orch.page.noCompatible",
] as const satisfies readonly I18nPath[];

/** 取 `from` 起点到 `to` 标记之间的源码片段，用来把单个分支体单独拿出来断言。 */
function slice(text: string, from: string, to: string): string {
  const start = text.indexOf(from);
  expect(start, `缺少片段起点：${from}`).toBeGreaterThanOrEqual(0);
  const end = text.indexOf(to, start);
  expect(end, `缺少片段终点：${to}`).toBeGreaterThan(start);
  return text.slice(start, end);
}

function pick(root: unknown, keys: string[]): unknown {
  let node = root;
  for (const key of keys) {
    if (typeof node !== "object" || node === null) return undefined;
    node = (node as Record<string, unknown>)[key];
  }
  return node;
}

/**
 * 模板管理弹窗与首屏三态（I90 §14 A13 / A16）。
 *
 * 仓库测试环境是 node + 空 `window`，没有 jsdom 与 `@testing-library/react`
 * （`src/chat/tool/__tests__/panelStructure.test.ts` 已记录该约束），渲染层门禁
 * 落在「源码结构 + 文案键」上，不断言像素。
 */
describe("模板管理：弹窗操作列（A16）", () => {
  const modal = readRepoFile(MODAL_FILE);

  it("不兼容行只有「删除」，「打开」只在兼容行上出现", () => {
    const openBranch = slice(modal, "{row.compatible && (", "</Button>");
    expect(openBranch).toContain("orch.manager.open");
    // 「删除」按钮不落在兼容守卫内：不兼容行也必须有删除出口（§10 M10 / J17）。
    const deleteBranch = slice(modal, 'orch.manager.delete"', "</Button>");
    expect(deleteBranch).not.toContain("row.compatible");
    expect(modal).toContain("danger");
  });

  it("计数为 null 显示占位符，不用 0 冒充（§10 M3）", () => {
    expect(modal).toContain('value === null ? t("orch.manager.unset")');
    expect(modal).not.toContain("?? 0");
  });

  it("删除失败就地提示、弹窗不关闭（§10 M11）", () => {
    expect(modal).toContain("const error = await onDelete(row.id);");
    expect(modal).toContain("setDeleteError(error);");
    expect(modal).toContain("deleteError !== null");
    expect(modal).not.toContain("throw new Error");
  });

  it("删除确认含模板名、不可恢复与不提供备份三条信息（R7）", () => {
    const confirm = slice(modal, "modal.confirm({", "});");
    expect(confirm).toContain("deleteConfirmTitle");
    expect(confirm).toContain("name: nameTextOf(row.name)");
    expect(confirm).toContain("deleteConfirmBody");
    expect(confirm).toContain("okButtonProps: { danger: true }");
  });
});

describe("模板管理：首屏三态与入口（A13）", () => {
  const page = readRepoFile(PAGE_FILE);
  const toolbar = readRepoFile(TOOLBAR_FILE);
  const session = readRepoFile(SESSION_FILE);
  const draft = readRepoFile(DRAFT_FILE);

  it("全不兼容时进入「无可打开模板」态，给「新建」与「管理」两个出口", () => {
    const branch = slice(
      page,
      "draft === null && noCompatible",
      "if (draft === null || view === null)",
    );
    expect(branch).toContain("orch.page.noCompatible");
    expect(branch).toContain("createTemplate");
    expect(branch).toContain("setManagerOpen(true)");
    expect(branch).toContain("managerModal");
  });

  it("首屏优先打开第一张 compatible 模板，删除当前模板后回到选择态", () => {
    expect(session).toContain("templates.find((row) => row.compatible)");
    expect(session).toContain("state.draft?.id === id");
    expect(session).toContain('dispatch({ type: "unload" })');
    expect(draft).toContain('case "unload"');
    expect(draft).toContain("return EMPTY_DRAFT_STATE;");
  });

  it("下拉与发起表单只列兼容行，管理弹窗才展示全量", () => {
    expect(page).toContain("templates={compatibleTemplates}");
    expect(page).toContain("templates={templates}");
    expect(page).toContain("(templates ?? []).filter((row) => row.compatible)");
  });

  it("管理入口显示不兼容数量角标（§10 M8）", () => {
    expect(toolbar).toContain("count={incompatibleCount}");
    expect(toolbar).toContain("orch.manager.entry");
    expect(page).toContain("onOpenManager={() => setManagerOpen(true)}");
  });
});

describe("模板管理：双语键齐备（M13）", () => {
  const locales = [
    { id: "zh-CN", root: zhCN },
    { id: "en-US", root: enUS },
  ] as const;

  it("每个管理键在两种语言下都有非空文案", () => {
    for (const locale of locales) {
      for (const key of MANAGER_KEYS) {
        const value = pick(locale.root, key.split("."));
        expect(typeof value, `${locale.id} 缺少 ${key}`).toBe("string");
        expect(
          String(value).length,
          `${locale.id} 的 ${key} 为空`,
        ).toBeGreaterThan(0);
      }
    }
  });
});
