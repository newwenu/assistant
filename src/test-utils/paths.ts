import fs from "node:fs";
import path from "node:path";
import { expect } from "vitest";

const ROOT = path.resolve(import.meta.dirname, "../..");

export function repoRoot(): string {
  return ROOT;
}

export function repoPath(relative: string): string {
  return path.join(ROOT, relative);
}

export function readRepoFile(relative: string): string {
  return fs.readFileSync(repoPath(relative), "utf8");
}

export function repoFileExists(relative: string): boolean {
  return fs.existsSync(repoPath(relative));
}

/**
 * 扫描型门禁的前置断言：扫描产物为空时，后续差集 / 相等断言会空跑通过。
 * `label` 指向被扫描的对象，失败时能直接看出是哪个目录或口径退化了。
 */
export function expectNonEmpty(value: readonly unknown[], label: string): void {
  expect(value.length, label).toBeGreaterThan(0);
}
