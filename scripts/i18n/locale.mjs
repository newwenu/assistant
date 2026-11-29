// i18n 文案目录的共享读取：路径常量、域文件枚举、扁平键与占位符解析。
//
// `locales/<locale>/<domain>.json` 这条目录约定只在这里定义一次；
// 各项检查与生成器都从这里取，新增语言 / 域名只改这里。

import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

export const ROOT = path.resolve(
  path.dirname(fileURLToPath(import.meta.url)),
  "../..",
);

export const LOCALE_DIR = path.join(ROOT, "src/i18n/locales");
export const RUST_LOCALE_DIR = path.join(
  ROOT,
  "src-tauri/crates/assistant-i18n/locales",
);
export const BASE_LOCALE = "zh-CN";
export const REL_LOCALE_DIR = "src/i18n/locales";

/** 仓库相对路径，统一用 `/` 分隔。 */
export function relPosix(file) {
  return path.relative(ROOT, file).split(path.sep).join("/");
}

export function readJson(file) {
  return JSON.parse(fs.readFileSync(file, "utf8"));
}

/** 语言目录名（`locales/` 下的子目录）；目录缺失返回 null。 */
export function localeDirs() {
  if (!fs.existsSync(LOCALE_DIR)) return null;
  return fs
    .readdirSync(LOCALE_DIR, { withFileTypes: true })
    .filter((entry) => entry.isDirectory())
    .map((entry) => entry.name)
    .sort();
}

/** 某语言目录下的域名（去 `.json`）；目录缺失返回 null。 */
export function domainFiles(dirName) {
  const dir = path.join(LOCALE_DIR, dirName);
  if (!fs.existsSync(dir)) return null;
  return fs
    .readdirSync(dir)
    .filter((name) => name.endsWith(".json"))
    .map((name) => name.slice(0, -".json".length))
    .sort();
}

/** 深度展开为「点分键 → 文本」的扁平表，`prefix` 为域名。 */
export function flatten(value, prefix, out) {
  for (const [key, child] of Object.entries(value)) {
    const full = prefix ? `${prefix}.${key}` : key;
    if (child !== null && typeof child === "object" && !Array.isArray(child)) {
      flatten(child, full, out);
      continue;
    }
    out.set(full, String(child));
  }
  return out;
}

/** 提取 `{{ name }}` 形式的插值占位符名。 */
export function placeholders(text) {
  return new Set(
    [...text.matchAll(/\{\{\s*([A-Za-z0-9_]+)\s*\}\}/g)].map((m) => m[1]),
  );
}

/** 读一个语言目录的全部域文件，合并为该语言的扁平键表。 */
export function loadLocale(dirName) {
  const domains = domainFiles(dirName) ?? [];
  const files = domains.map((domain) => `${domain}.json`);
  const flat = new Map();
  const problems = [];
  for (const domain of domains) {
    const file = `${domain}.json`;
    const parsed = readJson(path.join(LOCALE_DIR, dirName, file));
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
