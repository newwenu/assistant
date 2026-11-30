import { describe, expect, it } from "vitest";
import fs from "node:fs";
import { getBuiltinConfSlots } from "@/settings/core/registry/builtinRegistry";
import { readRepoFile, repoFileExists, repoPath } from "@/test-utils/paths";

function read(relative: string): string {
  return readRepoFile(relative);
}

function exists(relative: string): boolean {
  return repoFileExists(relative);
}

function featureSlotGroups(): { name: string; group: string }[] {
  const featuresDir = repoPath("src/features");
  return fs
    .readdirSync(featuresDir, { withFileTypes: true })
    .filter((entry) => entry.isDirectory())
    .map((entry) => entry.name)
    .filter((name) => exists(`src/features/${name}/conf.ts`))
    .map((name) => {
      const file = `src/features/${name}/conf.ts`;
      const match = read(file).match(/group:\s*"([^"]+)"/);
      expect(match, `${file} 未声明 group`).toBeTruthy();
      return { name, group: match?.[1] ?? "" };
    });
}

describe("配置槽位 group 在内置与特性之间全局唯一", () => {
  it("重复声明同一 group 即失败", () => {
    const problems: string[] = [];
    const seen = new Map<string, string>();

    for (const slot of getBuiltinConfSlots()) {
      seen.set(slot.group, "builtin");
    }
    for (const { name, group } of featureSlotGroups()) {
      const owner = seen.get(group);
      if (owner) {
        problems.push(`group ${group} 重复声明：${owner} 与 ${name}`);
      } else {
        seen.set(group, name);
      }
    }

    expect(problems).toEqual([]);
  });
});
