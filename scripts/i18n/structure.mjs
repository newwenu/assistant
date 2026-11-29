// 文案域结构门禁（I82 §4.1 S1–S5 / S8，§7 G1）。断言：
//   1. `locales/` 下的语言目录集合等于 `SUPPORTED_LOCALES`
//   2. 两语言的域文件集合相等，且文件名属于 13 个允许域名
//   3. 每个域文件根是对象（非数组 / 标量）
//   4. 文件内键名不含 `.`（禁止扁平化）
//   5. 同一语言跨域扁平键唯一
//   6. `i18next.d.ts` 从 `index.generated` 导入，且不再出现单文件字面路径
//   7. 生成索引不含 `Record<` / `as `（字面量类型未退化）

import fs from "node:fs";
import path from "node:path";
import {
  LOCALE_DIR,
  REL_LOCALE_DIR,
  ROOT,
  domainFiles,
  readJson,
} from "./locale.mjs";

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

function read(file) {
  return fs.readFileSync(file, "utf8");
}

/** 从 `src/i18n/index.ts` 读出 `SUPPORTED_LOCALES` 的字面量元素。 */
function supportedLocales(problems) {
  const source = read(I18N_ENTRY);
  const match = source.match(
    /export const SUPPORTED_LOCALES\s*=\s*\[([\s\S]*?)\]\s*as const/,
  );
  if (match === null) {
    problems.push(
      "src/i18n/index.ts 未找到 `SUPPORTED_LOCALES = [...] as const`",
    );
    return [];
  }
  return [...match[1].matchAll(/"([^"]+)"/g)].map((m) => m[1]);
}

/** 深度遍历，收集扁平键并检查键名不含 `.`。 */
function walkKeys(value, prefix, out, where, problems) {
  for (const [key, child] of Object.entries(value)) {
    if (key.includes(".")) problems.push(`${where} 键名含 \`.\`：${key}`);
    const full = prefix ? `${prefix}.${key}` : key;
    if (child !== null && typeof child === "object" && !Array.isArray(child)) {
      walkKeys(child, full, out, where, problems);
      continue;
    }
    if (Array.isArray(child)) problems.push(`${where} 叶子是数组：${full}`);
    out.add(full);
  }
}

/** 校验一个语言目录，返回其域名集合。 */
function checkLocale(dirName, problems) {
  const domains = domainFiles(dirName);
  if (domains === null) {
    problems.push(`语言目录不存在: ${REL_LOCALE_DIR}/${dirName}`);
    return [];
  }
  if (domains.length === 0) return domains;

  const flat = new Set();
  for (const domain of domains) {
    if (!ALLOWED_DOMAINS.has(domain)) {
      problems.push(`${dirName}/${domain}.json 不属于 13 个允许域名`);
    }
    const file = path.join(LOCALE_DIR, dirName, `${domain}.json`);
    const where = `${dirName}/${domain}.json`;
    let parsed;
    try {
      parsed = readJson(file);
    } catch (error) {
      problems.push(`${where} 不是合法 JSON：${error.message}`);
      continue;
    }
    if (
      parsed === null ||
      typeof parsed !== "object" ||
      Array.isArray(parsed)
    ) {
      problems.push(`${where} 根必须是对象`);
      continue;
    }
    const keys = new Set();
    walkKeys(parsed, domain, keys, where, problems);
    for (const key of keys) {
      if (flat.has(key)) problems.push(`${dirName} 跨域重复键：${key}`);
      flat.add(key);
    }
  }
  return domains;
}

function checkGeneratedIndex(problems) {
  if (!fs.existsSync(INDEX_FILE)) {
    problems.push(
      "src/i18n/locales/index.generated.ts 不存在，请执行 npm run i18n:index",
    );
    return;
  }
  const source = read(INDEX_FILE);
  if (source.includes("Record<")) {
    problems.push("index.generated.ts 含 `Record<`，字面量类型会退化");
  }
  if (/\bas\b/.test(source)) {
    problems.push("index.generated.ts 含 `as` 断言，字面量类型会退化");
  }
  if (source.includes("import.meta.glob")) {
    problems.push(
      "index.generated.ts 不得使用 import.meta.glob（键树会退化为 string）",
    );
  }
}

function checkDts(problems) {
  if (!fs.existsSync(DTS_FILE)) {
    problems.push("src/i18n/i18next.d.ts 不存在");
    return;
  }
  const source = read(DTS_FILE);
  if (!source.includes("./locales/index.generated")) {
    problems.push("i18next.d.ts 未从 `./locales/index.generated` 取类型（S8）");
  }
  for (const legacy of LEGACY_SINGLE_FILES) {
    if (source.includes(legacy)) {
      problems.push(`i18next.d.ts 仍引用已删除的单文件 ${legacy}（S8）`);
    }
  }
}

function checkLegacyAbsent(problems) {
  for (const legacy of LEGACY_SINGLE_FILES) {
    const file = path.join(ROOT, "src/i18n", legacy);
    if (fs.existsSync(file)) problems.push(`单文件仍存在：src/i18n/${legacy}`);
  }
}

export function run() {
  const problems = [];
  if (!fs.existsSync(LOCALE_DIR)) {
    return { problems: [`目录不存在: ${REL_LOCALE_DIR}`], summary: "" };
  }

  const declared = supportedLocales(problems);
  const dirs = fs
    .readdirSync(LOCALE_DIR, { withFileTypes: true })
    .filter((entry) => entry.isDirectory())
    .map((entry) => entry.name)
    .sort();

  for (const dir of dirs) {
    if (!declared.includes(dir)) {
      problems.push(`语言目录 ${dir} 不在 SUPPORTED_LOCALES 中（S1）`);
    }
  }
  for (const locale of declared) {
    if (!dirs.includes(locale)) {
      problems.push(`SUPPORTED_LOCALES 声明的 ${locale} 缺少目录（S1）`);
    }
  }

  const sets = new Map();
  for (const dir of dirs) sets.set(dir, checkLocale(dir, problems));

  const base = declared[0];
  if (base !== undefined && sets.has(base)) {
    const baseDomains = sets.get(base);
    for (const dir of dirs) {
      if (dir === base) continue;
      const domains = sets.get(dir);
      for (const domain of baseDomains) {
        if (!domains.includes(domain)) {
          problems.push(`${dir} 缺少域文件 ${domain}.json（S4）`);
        }
      }
      for (const domain of domains) {
        if (!baseDomains.includes(domain)) {
          problems.push(`${dir} 多出域文件 ${domain}.json（S4）`);
        }
      }
    }
  }

  checkGeneratedIndex(problems);
  checkDts(problems);
  checkLegacyAbsent(problems);

  if (problems.length > 0) return { problems, summary: "" };
  const domainCount = sets.get(base)?.length ?? 0;
  return { problems: [], summary: `${dirs.length} 语言 × ${domainCount} 域` };
}
