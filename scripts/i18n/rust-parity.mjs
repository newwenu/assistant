// Rust 侧文案双语一致门禁（I82 §4.1 S7，§7 G9）。
//
// Rust 目录是独立小目录，与前端键集不要求相等；
// 只断言其内部 zh-CN / en-US 的扁平键集合与占位符完全一致。

import fs from "node:fs";
import path from "node:path";
import {
  BASE_LOCALE,
  RUST_LOCALE_DIR,
  flatten,
  placeholders,
  relPosix,
} from "./locale.mjs";

const LOCALES = ["zh-CN", "en-US"];

function load(locale, problems) {
  const file = path.join(RUST_LOCALE_DIR, `${locale}.json`);
  if (!fs.existsSync(file)) {
    problems.push(`Rust 文案文件不存在：${relPosix(file)}`);
    return null;
  }
  try {
    const parsed = JSON.parse(fs.readFileSync(file, "utf8"));
    if (
      parsed === null ||
      typeof parsed !== "object" ||
      Array.isArray(parsed)
    ) {
      problems.push(`${locale}.json 根必须是对象`);
      return null;
    }
    return flatten(parsed, "", new Map());
  } catch (error) {
    problems.push(`${locale}.json 不是合法 JSON：${error.message}`);
    return null;
  }
}

export function run() {
  const problems = [];
  if (!fs.existsSync(RUST_LOCALE_DIR)) {
    return {
      problems: [`目录不存在: ${relPosix(RUST_LOCALE_DIR)}`],
      summary: "",
    };
  }

  const loaded = new Map();
  for (const locale of LOCALES) loaded.set(locale, load(locale, problems));
  const base = loaded.get(BASE_LOCALE);
  if (base === null) return { problems, summary: "" };

  for (const locale of LOCALES) {
    if (locale === BASE_LOCALE) continue;
    const other = loaded.get(locale);
    if (other === null) continue;
    for (const [key, text] of base) {
      if (!other.has(key)) {
        problems.push(`${locale} 缺少键 ${key}`);
        continue;
      }
      const a = placeholders(text);
      const b = placeholders(other.get(key));
      const missing = [...a].filter((name) => !b.has(name));
      const extra = [...b].filter((name) => !a.has(name));
      if (missing.length > 0) {
        problems.push(
          `${locale} ${key} 缺少占位符 ${missing.map((n) => `{{${n}}}`).join(" ")}`,
        );
      }
      if (extra.length > 0) {
        problems.push(
          `${locale} ${key} 多出占位符 ${extra.map((n) => `{{${n}}}`).join(" ")}`,
        );
      }
    }
    for (const key of other.keys()) {
      if (!base.has(key)) problems.push(`${locale} 多出键 ${key}`);
    }
  }

  if (problems.length > 0) return { problems, summary: "" };
  return {
    problems: [],
    summary: `${LOCALES.length} 语言，${base.size} 键`,
  };
}
