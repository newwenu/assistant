import path from "node:path";
import { describe, expect, it } from "vitest";
import { readRepoFile } from "@/test-utils/paths";

/**
 * 依赖方向的语义断言（I55 §6.5 / G7）。
 *
 * 静态的「禁止 import」口径已由 `eslint.config.ts` 的依赖方向 zone
 * （`no-restricted-imports`）承担；这里只保留 lint 表达不了的两条：
 * ① 组合层**必须**完成接线——正向要求，lint 只能表达「禁」；
 * ② 三投影互不引用——兄弟引用写作 `./timeline`，不含 `projections/` 段，
 *    zone 无法区分「自己 / 兄弟」，按 J12 保留断言更省。
 */

function importsOf(source: string): string[] {
  return [...source.matchAll(/from\s+["']([^"']+)["']/g)].map((m) => m[1]);
}

describe("依赖方向 — 组合层接线（G7）", () => {
  it("组合层必须 import 观测 store，作为控制与观测的唯一接线点", () => {
    const imports = importsOf(
      readRepoFile("src/stores/chat/chatStorePorts.ts"),
    );
    expect(imports.some((t) => t.includes("agent/observation/store"))).toBe(
      true,
    );
  });
});

describe("依赖方向 — 投影纯度（O6）", () => {
  it("三投影互不引用", () => {
    const projections = [
      "src/stores/agent/observation/projections/graph.ts",
      "src/stores/agent/observation/projections/timeline.ts",
      "src/stores/agent/observation/projections/summary.ts",
    ];
    for (const file of projections) {
      const imports = importsOf(readRepoFile(file));
      const siblings = projections.filter(
        (other) =>
          other !== file && imports.includes(`./${path.basename(other)}`),
      );
      expect(siblings).toEqual([]);
    }
  });
});
