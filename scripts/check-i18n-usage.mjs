#!/usr/bin/env node
// 文案引用完整性门禁（I82 §4.1 S9 / §7 G11）。
// 用法: node scripts/check-i18n-usage.mjs
//
// 只做源码扫描，无网络、无构建产物依赖。断言：
//   1. `src/**` 中 `translateKey("…")` / `t("…")` 的**字面量**键必须存在于 zh-CN 键表
//   2. 动态键（模板串 / 变量 / 间接引用）不在扫描范围，靠 `I18nPath` 与跨语言门禁兜底
//   3. 豁免必须显式登记在 `EXEMPT_LITERALS` 内并写明理由（键 + 文件后缀匹配）
//
// 说明：`translateKey` 的入参保持 `string`（I1 公开 API 不变），因此字面量键的
// 存在性无法由类型系统兜底，只能由本脚本扫描；组件内 `useTranslation()` 的 `t`
// 已由 i18next 的 `CustomTypeOptions.resources = typeof zhCN` 在编译期约束。

import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const SRC_DIR = path.join(ROOT, "src");
const ZH_DIR = path.join(SRC_DIR, "i18n/locales/zh-CN");

const SCANNED_EXT = new Set([".ts", ".tsx"]);
const SKIPPED_DIRS = new Set(["node_modules", "dist"]);

/**
 * 豁免清单：字面量键在源码里出现但**不属于**文案键（例如某个非 i18n 的 `t`）。
 * 每项必须给出理由；新增豁免请在 PR 里说明为什么不能改成 `I18nPath` 常量。
 * 当前为空：1451 处字面量键全部命中 zh-CN 键表，无需豁免。
 */
const EXEMPT_LITERALS = [];

const problems = [];
const fail = (message) => problems.push(message);

/** 收集 zh-CN 的扁平键表（域名为前缀）。 */
function zhKeys() {
  const keys = new Set();
  const walk = (value, prefix) => {
    for (const [key, child] of Object.entries(value)) {
      const full = prefix ? `${prefix}.${key}` : key;
      if (
        child !== null &&
        typeof child === "object" &&
        !Array.isArray(child)
      ) {
        walk(child, full);
        continue;
      }
      keys.add(full);
    }
  };
  for (const name of fs.readdirSync(ZH_DIR)) {
    if (!name.endsWith(".json")) continue;
    const domain = name.slice(0, -".json".length);
    walk(JSON.parse(fs.readFileSync(path.join(ZH_DIR, name), "utf8")), domain);
  }
  return keys;
}

function collectSources(dir, out) {
  for (const entry of fs.readdirSync(dir, { withFileTypes: true })) {
    if (entry.isDirectory()) {
      if (SKIPPED_DIRS.has(entry.name)) continue;
      collectSources(path.join(dir, entry.name), out);
      continue;
    }
    if (SCANNED_EXT.has(path.extname(entry.name))) {
      out.push(path.join(dir, entry.name));
    }
  }
}

/** 从 `start`（指向引号）读出一个字符串字面量，返回内容与结束位置。 */
function readLiteral(source, start) {
  const quote = source[start];
  let index = start + 1;
  let text = "";
  while (index < source.length) {
    const char = source[index];
    if (char === "\\") {
      text += source[index + 1] ?? "";
      index += 2;
      continue;
    }
    if (char === quote) return { text, end: index + 1 };
    if (quote === "`" && char === "$" && source[index + 1] === "{") {
      return { text: null, end: index };
    }
    text += char;
    index += 1;
  }
  return { text: null, end: index };
}

/** 只认裸标识符调用（排除 `it(` / `createElement(` 这类同形后缀）。 */
const CALL = /(?<![A-Za-z0-9_$])(translateKey|t)\(\s*/g;

/** 扫描单个文件，收集字面量键调用。 */
function scanFile(file) {
  const source = fs.readFileSync(file, "utf8");
  const relative = path.relative(SRC_DIR, file).split(path.sep).join("/");
  const hits = [];
  for (const match of source.matchAll(CALL)) {
    const start = match.index + match[0].length;
    const quote = source[start];
    if (quote !== '"' && quote !== "'" && quote !== "`") continue;
    const literal = readLiteral(source, start);
    if (literal.text === null) continue;
    if (literal.text === "") continue;
    const callee = match[1];
    hits.push({ key: literal.text, callee, relative });
  }
  return hits;
}

function isExempt(hit) {
  return EXEMPT_LITERALS.some(
    (item) =>
      item.key === hit.key &&
      item.files.some((suffix) => hit.relative.startsWith(suffix)),
  );
}

function main() {
  if (!fs.existsSync(ZH_DIR)) {
    console.error(`[check-i18n-usage] 目录不存在: ${ZH_DIR}`);
    process.exit(1);
  }
  const keys = zhKeys();
  const files = [];
  collectSources(SRC_DIR, files);

  let literalCount = 0;
  for (const file of files) {
    for (const hit of scanFile(file)) {
      literalCount += 1;
      if (keys.has(hit.key)) continue;
      if (isExempt(hit)) continue;
      fail(`${hit.relative} ${hit.callee}("${hit.key}") 不在 zh-CN 键表中`);
    }
  }

  if (problems.length > 0) {
    for (const line of problems) console.error(`[check-i18n-usage] ${line}`);
    console.error(
      `[check-i18n-usage] 发现 ${problems.length} 处引用问题（扫描 ${literalCount} 处字面量键）`,
    );
    process.exit(1);
  }
  console.log(
    `[check-i18n-usage] 通过（${keys.size} 键 / ${literalCount} 处字面量键引用）`,
  );
}

main();
