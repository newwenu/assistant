#!/usr/bin/env node
// 文案域结构门禁（I82 §4.1 S1–S5 / S8，§7 G1）。
// 用法: node scripts/check-i18n-structure.mjs
//
// 只做源码 / 文件扫描，无网络、无构建产物依赖。断言：
//   1. `locales/` 下的语言目录集合等于 `SUPPORTED_LOCALES`
//   2. 两语言的域文件集合相等，且文件名属于 13 个允许域名
//   3. 每个域文件根是对象（非数组 / 标量）
//   4. 文件内键名不含 `.`（禁止扁平化）
//   5. 同一语言跨域扁平键唯一
//   6. `i18next.d.ts` 从 `index.generated` 导入，且不再出现单文件字面路径
//   7. 生成索引不含 `Record<` / `as `（字面量类型未退化）

import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const LOCALE_DIR = path.join(ROOT, "src/i18n/locales");
const INDEX_FILE = path.join(LOCALE_DIR, "index.generated.ts");
const DTS_FILE = path.join(ROOT, "src/i18n/i18next.d.ts");
const I18N_ENTRY = path.join(ROOT, "src/i18n/index.ts");

const ALLOWED_DOMAINS = new Set([
  "common",
  "settings",
  "chat",
  "history",
  "command",
  "workspace",
  "tools",
  "mini",
  "screenshot",
  "vault",
  "observation",
  "canvas",
  "orch",
]);

const LEGACY_SINGLE_FILES = ["locales/zh-CN.json", "locales/en-US.json"];

const problems = [];
const fail = (message) => problems.push(message);

function read(file) {
  return fs.readFileSync(file, "utf8");
}

/** 从 `src/i18n/index.ts` 读出 `SUPPORTED_LOCALES` 的字面量元素。 */
function supportedLocales() {
  const source = read(I18N_ENTRY);
  const match = source.match(
    /export const SUPPORTED_LOCALES\s*=\s*\[([\s\S]*?)\]\s*as const/,
  );
  if (match === null) {
    fail("src/i18n/index.ts 未找到 `SUPPORTED_LOCALES = [...] as const`");
    return [];
  }
  return [...match[1].matchAll(/"([^"]+)"/g)].map((m) => m[1]);
}

/** 收集目录内的域文件名（去 `.json`）。 */
function domainFiles(dirName) {
  const dir = path.join(LOCALE_DIR, dirName);
  if (!fs.existsSync(dir)) {
    fail(`语言目录不存在: src/i18n/locales/${dirName}`);
    return [];
  }
  return fs
    .readdirSync(dir)
    .filter((name) => name.endsWith(".json"))
    .map((name) => name.slice(0, -".json".length))
    .sort();
}

/** 深度遍历，收集扁平键并检查键名不含 `.`。 */
function walkKeys(value, prefix, out, where) {
  for (const [key, child] of Object.entries(value)) {
    if (key.includes(".")) fail(`${where} 键名含 \`.\`：${key}`);
    const full = prefix ? `${prefix}.${key}` : key;
    if (child !== null && typeof child === "object" && !Array.isArray(child)) {
      walkKeys(child, full, out, where);
      continue;
    }
    if (Array.isArray(child)) fail(`${where} 叶子是数组：${full}`);
    out.add(full);
  }
}

function checkLocale(dirName) {
  const domains = domainFiles(dirName);
  if (domains.length === 0) return domains;
  const flat = new Set();
  for (const domain of domains) {
    if (!ALLOWED_DOMAINS.has(domain)) {
      fail(`${dirName}/${domain}.json 不属于 13 个允许域名`);
    }
    const file = path.join(LOCALE_DIR, dirName, `${domain}.json`);
    const where = `${dirName}/${domain}.json`;
    let parsed;
    try {
      parsed = JSON.parse(read(file));
    } catch (error) {
      fail(`${where} 不是合法 JSON：${error.message}`);
      continue;
    }
    if (
      parsed === null ||
      typeof parsed !== "object" ||
      Array.isArray(parsed)
    ) {
      fail(`${where} 根必须是对象`);
      continue;
    }
    const keys = new Set();
    walkKeys(parsed, domain, keys, where);
    for (const key of keys) {
      if (flat.has(key)) fail(`${dirName} 跨域重复键：${key}`);
      flat.add(key);
    }
  }
  return domains;
}

function checkGeneratedIndex() {
  if (!fs.existsSync(INDEX_FILE)) {
    fail(
      "src/i18n/locales/index.generated.ts 不存在，请执行 npm run i18n:index",
    );
    return;
  }
  const source = read(INDEX_FILE);
  if (source.includes("Record<")) {
    fail("index.generated.ts 含 `Record<`，字面量类型会退化");
  }
  if (/\bas\b/.test(source)) {
    fail("index.generated.ts 含 `as` 断言，字面量类型会退化");
  }
  if (source.includes("import.meta.glob")) {
    fail("index.generated.ts 不得使用 import.meta.glob（键树会退化为 string）");
  }
}

function checkDts() {
  if (!fs.existsSync(DTS_FILE)) {
    fail("src/i18n/i18next.d.ts 不存在");
    return;
  }
  const source = read(DTS_FILE);
  if (!source.includes("./locales/index.generated")) {
    fail("i18next.d.ts 未从 `./locales/index.generated` 取类型（S8）");
  }
  for (const legacy of LEGACY_SINGLE_FILES) {
    if (source.includes(legacy)) {
      fail(`i18next.d.ts 仍引用已删除的单文件 ${legacy}（S8）`);
    }
  }
}

function checkLegacyAbsent() {
  for (const legacy of LEGACY_SINGLE_FILES) {
    const file = path.join(ROOT, "src/i18n", legacy);
    if (fs.existsSync(file)) fail(`单文件仍存在：src/i18n/${legacy}`);
  }
}

function main() {
  if (!fs.existsSync(LOCALE_DIR)) {
    console.error(`[check-i18n-structure] 目录不存在: ${LOCALE_DIR}`);
    process.exit(1);
  }

  const declared = supportedLocales();
  const dirs = fs
    .readdirSync(LOCALE_DIR, { withFileTypes: true })
    .filter((entry) => entry.isDirectory())
    .map((entry) => entry.name)
    .sort();

  for (const dir of dirs) {
    if (!declared.includes(dir)) {
      fail(`语言目录 ${dir} 不在 SUPPORTED_LOCALES 中（S1）`);
    }
  }
  for (const locale of declared) {
    if (!dirs.includes(locale)) {
      fail(`SUPPORTED_LOCALES 声明的 ${locale} 缺少目录（S1）`);
    }
  }

  const sets = new Map();
  for (const dir of dirs) sets.set(dir, checkLocale(dir));

  const base = declared[0];
  if (base !== undefined && sets.has(base)) {
    const baseDomains = sets.get(base);
    for (const dir of dirs) {
      if (dir === base) continue;
      const domains = sets.get(dir);
      for (const domain of baseDomains) {
        if (!domains.includes(domain)) {
          fail(`${dir} 缺少域文件 ${domain}.json（S4）`);
        }
      }
      for (const domain of domains) {
        if (!baseDomains.includes(domain)) {
          fail(`${dir} 多出域文件 ${domain}.json（S4）`);
        }
      }
    }
  }

  checkGeneratedIndex();
  checkDts();
  checkLegacyAbsent();

  if (problems.length > 0) {
    for (const line of problems)
      console.error(`[check-i18n-structure] ${line}`);
    console.error(`[check-i18n-structure] 发现 ${problems.length} 处结构问题`);
    process.exit(1);
  }
  const domainCount = sets.get(base)?.length ?? 0;
  console.log(
    `[check-i18n-structure] 通过（${dirs.length} 语言 × ${domainCount} 域）`,
  );
}

main();
