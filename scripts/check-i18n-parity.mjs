#!/usr/bin/env node
// 文案门禁：校验各 locale 的键集与插值占位符完全对称，且不存在空文案。
// 用法: node scripts/check-i18n-parity.mjs
//
// 为什么需要：`I18nPath` 由 zh-CN 编译期推导，英文缺键不会报类型错，
// 只会在运行时回退成 key 字面量，人工同步极易漏项。
//
// 目录形态（I82 §4.1 S1 / S2）：`src/i18n/locales/<locale>/<domain>.json`，
// 文件根是该域对象本身；跨域扁平键必须唯一（S4）。

import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const LOCALE_DIR = path.join(ROOT, "src/i18n/locales");
const BASE_LOCALE = "zh-CN";

function flatten(value, prefix, out) {
  for (const [key, child] of Object.entries(value)) {
    const full = prefix ? `${prefix}.${key}` : key;
    if (child && typeof child === "object" && !Array.isArray(child)) {
      flatten(child, full, out);
      continue;
    }
    out.set(full, String(child));
  }
  return out;
}

function placeholders(text) {
  return new Set(
    [...text.matchAll(/\{\{\s*([A-Za-z0-9_]+)\s*\}\}/g)].map((m) => m[1]),
  );
}

function emptyKeys(locale) {
  return [...locale.entries()]
    .filter(([, value]) => value.trim().length === 0)
    .map(([key]) => key);
}

/** 目录集合：`locales/` 下的子目录即语言目录，子目录内的 `.json` 即域文件。 */
function localeDirs() {
  if (!fs.existsSync(LOCALE_DIR)) {
    console.error(`[check-i18n-parity] 目录不存在: ${LOCALE_DIR}`);
    process.exit(1);
  }
  return fs
    .readdirSync(LOCALE_DIR, { withFileTypes: true })
    .filter((entry) => entry.isDirectory())
    .map((entry) => entry.name);
}

/** 读一个语言目录下的全部域文件，合并为该语言的扁平键表。 */
function loadLocale(dirName) {
  const dir = path.join(LOCALE_DIR, dirName);
  const files = fs
    .readdirSync(dir)
    .filter((name) => name.endsWith(".json"))
    .sort();
  const flat = new Map();
  const problems = [];
  for (const file of files) {
    const domain = file.slice(0, -".json".length);
    const parsed = JSON.parse(fs.readFileSync(path.join(dir, file), "utf8"));
    if (!parsed || typeof parsed !== "object" || Array.isArray(parsed)) {
      problems.push(`${dirName}/${file}  根必须是对象`);
      continue;
    }
    const domainFlat = flatten(parsed, domain, new Map());
    for (const [key, value] of domainFlat) {
      if (flat.has(key)) problems.push(`${dirName}/${file}  跨域重复键 ${key}`);
      flat.set(key, value);
    }
  }
  return { flat, files, problems };
}

function main() {
  const dirs = localeDirs();
  if (!dirs.includes(BASE_LOCALE)) {
    console.error(`[check-i18n-parity] 缺少基准语言目录: ${BASE_LOCALE}`);
    process.exit(1);
  }

  const problems = [];
  const loaded = new Map();
  for (const dirName of dirs) {
    const { flat, files, problems: localProblems } = loadLocale(dirName);
    loaded.set(dirName, { flat, files });
    problems.push(...localProblems);
    if (files.length === 0) problems.push(`${dirName}/  没有任何域文件`);
    for (const key of emptyKeys(flat))
      problems.push(`${dirName}/  空文案 ${key}`);
  }

  const base = loaded.get(BASE_LOCALE);
  for (const dirName of dirs) {
    if (dirName === BASE_LOCALE) continue;
    const other = loaded.get(dirName);

    const baseFiles = new Set(base.files);
    const otherFiles = new Set(other.files);
    for (const file of baseFiles) {
      if (!otherFiles.has(file))
        problems.push(`${dirName}/  缺少域文件 ${file}`);
    }
    for (const file of otherFiles) {
      if (!baseFiles.has(file))
        problems.push(`${dirName}/  多出域文件 ${file}`);
    }

    for (const key of base.flat.keys()) {
      if (!other.flat.has(key)) {
        problems.push(`${dirName}/  缺少键 ${key}`);
        continue;
      }
      const a = placeholders(base.flat.get(key));
      const b = placeholders(other.flat.get(key));
      const missing = [...a].filter((name) => !b.has(name));
      const extra = [...b].filter((name) => !a.has(name));
      if (missing.length > 0) {
        problems.push(
          `${dirName}/  ${key} 缺少占位符 ${missing.map((n) => `{{${n}}}`).join(" ")}`,
        );
      }
      if (extra.length > 0) {
        problems.push(
          `${dirName}/  ${key} 多出占位符 ${extra.map((n) => `{{${n}}}`).join(" ")}`,
        );
      }
    }
    for (const key of other.flat.keys()) {
      if (!base.flat.has(key)) problems.push(`${dirName}/  多出键 ${key}`);
    }
  }

  if (problems.length > 0) {
    for (const line of problems) console.error(line);
    console.error(`[check-i18n-parity] 发现 ${problems.length} 处不一致`);
    process.exit(1);
  }
  console.log(
    `[check-i18n-parity] 通过（${dirs.length} 个语言目录，${base.files.length} 个域，${base.flat.size} 个键，基准 ${BASE_LOCALE}）`,
  );
}

main();
