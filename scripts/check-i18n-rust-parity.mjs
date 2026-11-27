#!/usr/bin/env node
// Rust 侧文案双语一致门禁（I82 §4.1 S7，§7 G9）。
// 用法: node scripts/check-i18n-rust-parity.mjs
//
// Rust 目录是独立小目录（10 域 / 49 键），与前端键集不要求相等；
// 只断言其内部 zh-CN / en-US 的扁平键集合与占位符完全一致。

import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const RUST_LOCALE_DIR = path.join(
  ROOT,
  "src-tauri/crates/assistant-i18n/locales",
);
const BASE_LOCALE = "zh-CN";
const LOCALES = ["zh-CN", "en-US"];

const problems = [];
const fail = (message) => problems.push(message);

function flatten(value, prefix, out) {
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

function placeholders(text) {
  return new Set(
    [...text.matchAll(/\{\{\s*([A-Za-z0-9_]+)\s*\}\}/g)].map((m) => m[1]),
  );
}

function load(locale) {
  const file = path.join(RUST_LOCALE_DIR, `${locale}.json`);
  if (!fs.existsSync(file)) {
    fail(`Rust 文案文件不存在：${path.relative(ROOT, file)}`);
    return null;
  }
  try {
    const parsed = JSON.parse(fs.readFileSync(file, "utf8"));
    if (
      parsed === null ||
      typeof parsed !== "object" ||
      Array.isArray(parsed)
    ) {
      fail(`${locale}.json 根必须是对象`);
      return null;
    }
    return flatten(parsed, "", new Map());
  } catch (error) {
    fail(`${locale}.json 不是合法 JSON：${error.message}`);
    return null;
  }
}

function main() {
  if (!fs.existsSync(RUST_LOCALE_DIR)) {
    console.error(
      `[check-i18n-rust-parity] 目录不存在: ${path.relative(ROOT, RUST_LOCALE_DIR)}`,
    );
    process.exit(1);
  }

  const loaded = new Map();
  for (const locale of LOCALES) loaded.set(locale, load(locale));
  const base = loaded.get(BASE_LOCALE);
  if (base === null) {
    for (const line of problems) {
      console.error(`[check-i18n-rust-parity] ${line}`);
    }
    process.exit(1);
  }

  for (const locale of LOCALES) {
    if (locale === BASE_LOCALE) continue;
    const other = loaded.get(locale);
    if (other === null) continue;
    for (const [key, text] of base) {
      if (!other.has(key)) {
        fail(`${locale} 缺少键 ${key}`);
        continue;
      }
      const a = placeholders(text);
      const b = placeholders(other.get(key));
      const missing = [...a].filter((name) => !b.has(name));
      const extra = [...b].filter((name) => !a.has(name));
      if (missing.length > 0) {
        fail(
          `${locale} ${key} 缺少占位符 ${missing.map((n) => `{{${n}}}`).join(" ")}`,
        );
      }
      if (extra.length > 0) {
        fail(
          `${locale} ${key} 多出占位符 ${extra.map((n) => `{{${n}}}`).join(" ")}`,
        );
      }
    }
    for (const key of other.keys()) {
      if (!base.has(key)) fail(`${locale} 多出键 ${key}`);
    }
  }

  if (problems.length > 0) {
    for (const line of problems) {
      console.error(`[check-i18n-rust-parity] ${line}`);
    }
    console.error(`[check-i18n-rust-parity] 发现 ${problems.length} 处不一致`);
    process.exit(1);
  }
  console.log(
    `[check-i18n-rust-parity] 通过（${LOCALES.length} 语言，${base.size} 键）`,
  );
}

main();
