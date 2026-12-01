import "./test-runner-guard.mjs";
import { describe, expect, it } from "vitest";
import {
  scanPageEntries,
  validateSettingsRegistry,
  SEVERITY,
} from "./check-settings-registry.mjs";

const REGISTRY_OK = [
  'import.meta.glob("./pages/*.ts", { eager: true });',
  ".filter((page) => page.id !== DEFAULT_SETTINGS_PAGE_ID)",
].join("\n");

function page(base, overrides = {}) {
  return {
    file: `${base}.ts`,
    base,
    source: "",
    id: base,
    order: 10,
    hasDefaultExport: true,
    fields: {
      categoryId: true,
      label: true,
      icon: true,
      load: true,
    },
    hasKeywords: true,
    ...overrides,
  };
}

function errorsOf(issues) {
  return issues.filter((issue) => issue.level === SEVERITY.error);
}

function warnsOf(issues) {
  return issues.filter((issue) => issue.level === SEVERITY.warn);
}

describe("check-settings-registry", () => {
  it("真实仓库的页面文件零 error，且常量形态的 id 能解析", () => {
    const entries = scanPageEntries("src/settings/core/registry/pages");
    const { issues } = validateSettingsRegistry({
      entries,
      registrySource: REGISTRY_OK,
    });
    expect(errorsOf(issues)).toEqual([]);
    expect(entries).toHaveLength(9);
    expect(entries.map((entry) => entry.id)).toContain("overview");
    expect(entries.map((entry) => entry.id)).toContain("agents");
  });

  it("没有页面文件时 error（断言失去基准）", () => {
    const { issues } = validateSettingsRegistry({
      entries: [],
      registrySource: REGISTRY_OK,
    });
    expect(errorsOf(issues).length).toBe(1);
  });

  it("id 与文件名不一致为 error", () => {
    const { issues } = validateSettingsRegistry({
      entries: [page("general", { id: "appearance" })],
      registrySource: REGISTRY_OK,
    });
    expect(errorsOf(issues).map((issue) => issue.message)).toContain(
      'id "appearance" 与文件名 "general.ts" 不一致（/settings/appearance 会落到错误页面）',
    );
  });

  it("未默认导出 definePage 为 error", () => {
    const { issues } = validateSettingsRegistry({
      entries: [page("general", { hasDefaultExport: false })],
      registrySource: REGISTRY_OK,
    });
    expect(errorsOf(issues).length).toBe(1);
  });

  it("order 重复只 warn（排序可退化为按 id）", () => {
    const { issues } = validateSettingsRegistry({
      entries: [page("general", { order: 10 }), page("about", { order: 10 })],
      registrySource: REGISTRY_OK,
    });
    expect(errorsOf(issues)).toEqual([]);
    expect(warnsOf(issues).length).toBe(1);
  });

  it("注册表残留 definePage( 字面量为 error", () => {
    const { issues } = validateSettingsRegistry({
      entries: [page("general")],
      registrySource: "const overview = definePage({ id: 'overview' });",
    });
    expect(errorsOf(issues).map((issue) => issue.message)).toContain(
      "src/settings/core/registry/builtinRegistry.ts 仍含 definePage( 字面量，应改为 glob 收集",
    );
  });

  it("注册表未剔除默认落地页为 error", () => {
    const { issues } = validateSettingsRegistry({
      entries: [page("general")],
      registrySource: 'import.meta.glob("./pages/*.ts", { eager: true });',
    });
    expect(
      errorsOf(issues).some((issue) =>
        issue.message.includes("默认页会出现在导航里"),
      ),
    ).toBe(true);
  });
});
