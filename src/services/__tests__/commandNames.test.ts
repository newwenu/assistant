import { describe, expect, it } from "vitest";
import fs from "node:fs";
import path from "node:path";
import { commandGroups } from "@/types/commands.contract";

const SRC_ROOT = path.resolve(import.meta.dirname, "../..");
const INVOKE_LITERAL =
  /(?:^|[^A-Za-z0-9_$])(?:invoke|tauriInvoke)(?:<[^>]*>)?\(\s*"([^"]+)"/g;
const INVOKE_SLOT = /(?:^|[^A-Za-z0-9_$])invoke:\s*"([^"]+)"/g;
const INVOKE_PATTERNS = [INVOKE_LITERAL, INVOKE_SLOT];

function collectSourceFiles(dir: string, out: string[] = []): string[] {
  for (const entry of fs.readdirSync(dir, { withFileTypes: true })) {
    const full = path.join(dir, entry.name);
    if (entry.isDirectory()) {
      collectSourceFiles(full, out);
    } else if (
      /\.(ts|tsx)$/.test(entry.name) &&
      !/\.test\.(ts|tsx)$/.test(entry.name)
    ) {
      out.push(full);
    }
  }
  return out;
}

function literalInvokes(files: string[]): Map<string, string[]> {
  const found = new Map<string, string[]>();
  for (const file of files) {
    const text = fs.readFileSync(file, "utf8");
    const relative = path.relative(SRC_ROOT, file).replace(/\\/g, "/");
    for (const pattern of INVOKE_PATTERNS) {
      for (const match of text.matchAll(pattern)) {
        const name = match[1];
        const hits = found.get(name) ?? [];
        hits.push(relative);
        found.set(name, hits);
      }
    }
  }
  return found;
}

function sortedUnique(values: readonly string[]): string[] {
  return Array.from(new Set(values)).sort();
}

function difference(a: readonly string[], b: readonly string[]): string[] {
  const known = new Set(b);
  return sortedUnique(a.filter((name) => !known.has(name)));
}

describe("前后端命令名双向差集", () => {
  const files = collectSourceFiles(SRC_ROOT);
  const invokes = literalInvokes(files);
  const groups = commandGroups;
  const declared = sortedUnique(Object.values(groups).flat());

  it("扫描口径未退化：两侧结果均非空", () => {
    expect(files.length).toBeGreaterThan(0);
    expect(invokes.size).toBeGreaterThan(0);
    expect(Object.keys(groups).length).toBeGreaterThan(0);
    expect(declared.length).toBeGreaterThan(0);
  });

  it("前端字面量命令全部在声明清单内", () => {
    const stray = difference(Array.from(invokes.keys()), declared);
    expect(stray, `前端调用了未声明的命令: ${stray.join(", ")}`).toEqual([]);
  });

  it("vault 前端命令与 vault 声明清单双向一致", () => {
    const frontVault = Array.from(invokes.keys()).filter((name) =>
      name.startsWith("vault_"),
    );
    const declaredVault = groups.vault;
    expect(
      difference(frontVault, declaredVault),
      "vault 前端调用了未声明的命令",
    ).toEqual([]);
    expect(
      difference(declaredVault, frontVault),
      "vault 声明了前端未调用的命令",
    ).toEqual([]);
  });

  it("声明清单内命令不重复", () => {
    const all = Object.values(groups).flat();
    expect(sortedUnique(all).length).toBe(all.length);
  });
});

describe("模板管理不提供导出 / 备份出口（I90 §14 A12 / J17）", () => {
  const declared = sortedUnique(Object.values(commandGroups).flat());
  const SERVICE_FILE = path.join(
    SRC_ROOT,
    "features/orchestration/orchestration.service.ts",
  );

  it("命令面没有模板导出 / 备份命令", () => {
    const stray = declared.filter(
      (name) =>
        /(export|backup)/i.test(name) && /workflow|template/i.test(name),
    );
    expect(stray, `不应存在的导出 / 备份命令: ${stray.join(", ")}`).toEqual([]);
  });

  it("orchestrationService 没有导出 / 备份方法", () => {
    const text = fs.readFileSync(SERVICE_FILE, "utf8");
    expect(text).not.toMatch(/\b(export|backup)[A-Za-z]*\s*:\s*(\(|async)/);
  });
});
