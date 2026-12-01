import "./test-runner-guard.mjs";
import { describe, expect, it } from "vitest";
import path from "node:path";
import { fileURLToPath } from "node:url";
import {
  featurePresetProblems,
  loadFeatureManifest,
  presetProblems,
} from "./feature-manifest.mjs";

const repoRoot = path.resolve(
  path.dirname(fileURLToPath(import.meta.url)),
  "..",
);
const manifestPath = path.join(repoRoot, "config/features.json");
const entries = loadFeatureManifest(manifestPath);

function fullTable(extra = {}) {
  const full = entries.map(({ id }) => id);
  const single = Object.fromEntries(
    entries.map(({ id }) => [`${id}-only`, { features: [id] }]),
  );
  return {
    full: { features: full },
    slim: { features: [] },
    ...single,
    ...extra,
  };
}

describe("feature-manifest 预置一致性", () => {
  it("清单解析非空（解析地板）", () => {
    expect(entries.length).toBeGreaterThan(0);
  });

  it("config/presets.json 与清单一致", () => {
    const problems = featurePresetProblems(
      entries,
      path.join(repoRoot, "config/presets.json"),
    );
    expect(problems).toEqual([]);
  });

  it("合法预置表无问题（正向自测）", () => {
    expect(presetProblems(entries, fullTable())).toEqual([]);
  });

  it("空预置表即失败，不因零项而全绿", () => {
    expect(presetProblems(entries, {})).toEqual([
      "预置表为空（空表等于断言失效）",
    ]);
  });

  it("full 漏一条特性时报告全集不一致", () => {
    const full = entries.map(({ id }) => id).slice(0, -1);
    const problems = presetProblems(
      entries,
      fullTable({ full: { features: full } }),
    );
    expect(problems).toContain(
      `预置 full 必须等于清单全集 [${entries
        .map(({ id }) => id)
        .sort()
        .join(",")}]`,
    );
  });

  it("slim 非空时报告", () => {
    const problems = presetProblems(
      entries,
      fullTable({ slim: { features: [entries[0].id] } }),
    );
    expect(problems).toContain("预置 slim 必须为空集合");
  });

  it("缺单特性预置时逐特性报告", () => {
    const table = fullTable();
    delete table[`${entries[0].id}-only`];
    const problems = presetProblems(entries, table);
    expect(problems).toContain(
      `特性 '${entries[0].id}' 没有单特性预置（features 恰为该 id 的一条），变体无法逐个枚举`,
    );
  });

  it("未知特性、重复特性、未知键、非数组同时报出", () => {
    const table = fullTable({
      broken: { features: [entries[0].id, entries[0].id] },
      unknown: { features: ["nope"] },
      extraKey: { features: [entries[0].id], note: "x" },
      notArray: { features: entries[0].id },
    });
    const problems = presetProblems(entries, table);
    expect(problems).toContain(`预置 'broken' 含重复特性`);
    expect(problems).toContain(
      `预置 'unknown' 含未知特性 'nope'，可用值：${entries.map(({ id }) => id).join(", ")}`,
    );
    expect(problems).toContain(
      "预置 'extraKey' 含未知键 'note'，只允许 features",
    );
    expect(problems).toContain("预置 'notArray' 的 features 必须是字符串数组");
  });
});
