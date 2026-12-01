import "./test-runner-guard.mjs";
import { describe, expect, it } from "vitest";
import {
  scanToolEntries,
  validateToolRegistry,
  SEVERITY,
} from "./check-tool-registry.mjs";

const REGISTRY_OK = 'import.meta.glob("../*/meta.ts", { eager: true });';

function entry(dir, overrides = {}) {
  return {
    dir,
    hasMeta: true,
    source: "",
    id: dir,
    order: 10,
    hasDefaultExport: true,
    fields: { name: true, description: true, icon: true, component: true },
    hasKeywords: true,
    ...overrides,
  };
}

function draft(dir) {
  return {
    dir,
    hasMeta: false,
    source: "",
    id: null,
    order: null,
    hasDefaultExport: false,
    fields: { name: false, description: false, icon: false, component: false },
    hasKeywords: false,
  };
}

function errorsOf(issues) {
  return issues.filter((issue) => issue.level === SEVERITY.error);
}

function warnsOf(issues) {
  return issues.filter((issue) => issue.level === SEVERITY.warn);
}

describe("check-tool-registry", () => {
  it("真实仓库的已登记工具零 error", () => {
    const entries = scanToolEntries("src/tools");
    const { issues, registered } = validateToolRegistry({
      entries,
      featureIds: new Set(["vault", "timekeeper", "serial_debug"]),
      registrySource: REGISTRY_OK,
    });
    expect(errorsOf(issues)).toEqual([]);
    expect(registered.length).toBeGreaterThan(0);
  });

  it("没有已登记工具时 error（断言失去基准）", () => {
    const { issues } = validateToolRegistry({
      entries: [draft("wip-tool")],
      featureIds: new Set(),
      registrySource: REGISTRY_OK,
    });
    expect(errorsOf(issues)).toHaveLength(1);
  });

  it("缺 meta.ts 的目录是草稿：只 warn，不算 error，不计入已登记列表", () => {
    const { issues, registered, drafts } = validateToolRegistry({
      entries: [entry("hash-text"), draft("wip-tool")],
      featureIds: new Set(),
      registrySource: REGISTRY_OK,
    });
    expect(errorsOf(issues)).toEqual([]);
    expect(warnsOf(issues)).toHaveLength(1);
    expect(registered.map((e) => e.dir)).toEqual(["hash-text"]);
    expect(drafts.map((e) => e.dir)).toEqual(["wip-tool"]);
  });

  it("id 与目录名不一致、id 重复、目录与特性 id 相交均为 error", () => {
    const { issues } = validateToolRegistry({
      entries: [
        entry("hash-text"),
        entry("uuid-generator", { id: "hash-text" }),
        draft("timekeeper"),
        entry("calculator"),
      ],
      featureIds: new Set(["timekeeper"]),
      registrySource: REGISTRY_OK,
    });
    const errors = errorsOf(issues).map((issue) => issue.message);
    expect(errors.some((m) => m.includes("与目录名"))).toBe(true);
    expect(errors.some((m) => m.includes('工具 id "hash-text" 重复'))).toBe(
      true,
    );
    expect(errors.some((m) => m.includes("与特性 id 相交"))).toBe(true);
  });

  it("order 缺失 / order 重复 / 缺 keywords 降级为 warn", () => {
    const { issues } = validateToolRegistry({
      entries: [
        entry("hash-text", { order: null }),
        entry("uuid-generator", { order: 10 }),
        entry("calculator", { order: 10, hasKeywords: false }),
      ],
      featureIds: new Set(),
      registrySource: REGISTRY_OK,
    });
    expect(errorsOf(issues)).toEqual([]);
    const warns = warnsOf(issues).map((issue) => issue.message);
    expect(warns.some((m) => m.includes("未声明 order"))).toBe(true);
    expect(warns.some((m) => m.includes("order 10 重复"))).toBe(true);
    expect(warns.some((m) => m.includes("缺少 keywords"))).toBe(true);
  });

  it("meta 未默认导出 defineTool、缺必填字段为 error", () => {
    const { issues } = validateToolRegistry({
      entries: [
        entry("hash-text", { hasDefaultExport: false }),
        entry("uuid-generator", {
          fields: {
            name: false,
            description: true,
            icon: true,
            component: true,
          },
        }),
        entry("calculator", {
          fields: {
            name: true,
            description: true,
            icon: true,
            component: false,
          },
        }),
      ],
      featureIds: new Set(),
      registrySource: REGISTRY_OK,
    });
    const errors = errorsOf(issues).map((issue) => issue.message);
    expect(errors.some((m) => m.includes("未默认导出 defineTool"))).toBe(true);
    expect(errors.some((m) => m.includes("缺少 name 字段"))).toBe(true);
    expect(errors.some((m) => m.includes("缺少 component 字段"))).toBe(true);
  });

  it("registry.ts 残留 defineTool 或未用 glob 均为 error", () => {
    const base = {
      entries: [entry("hash-text")],
      featureIds: new Set(),
    };
    expect(
      errorsOf(
        validateToolRegistry({
          ...base,
          registrySource: 'const t = defineTool({ id: "hash-text" });',
        }).issues,
      ).some((issue) => issue.message.includes("defineTool")),
    ).toBe(true);
    expect(
      errorsOf(
        validateToolRegistry({
          ...base,
          registrySource: "export const x = [];",
        }).issues,
      ).some((issue) => issue.message.includes("import.meta.glob")),
    ).toBe(true);
  });
});
