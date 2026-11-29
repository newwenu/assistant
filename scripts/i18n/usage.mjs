// 文案引用完整性门禁（I82 §4.1 S9 / §7 G11）。
//
// 只做源码扫描，无网络、无构建产物依赖。断言：
//   1. `src/**` 中 `translateKey("…")` 的**字面量**键必须存在于 zh-CN 键表
//   2. 动态键（模板串 / 变量 / 间接引用）不在扫描范围，靠 `I18nPath` 与跨语言门禁兜底
//   3. 豁免必须显式登记在 `EXEMPT_LITERALS` 内并写明理由（键 + 文件后缀匹配）
//
// 范围只到 `translateKey`，不扫 `t("…")`：`translateKey` 的入参是 `string`
// （I1 公开 API 不变），字面量键的存在性没有类型兜底，只有本脚本能查；
// 而 `t("…")`（`useTranslation()` 与 `TFunction`）已被
// `CustomTypeOptions.resources = typeof zhCN` 在 `tsc` 阶段拦下（i18next v26
// 报 TS2345），再扫一遍纯属重复，还会把非 i18n 的同名 `t` 变成假阳性。

import fs from "node:fs";
import path from "node:path";
import { ROOT, domainFiles, flatten, readJson } from "./locale.mjs";

const SRC_DIR = path.join(ROOT, "src");
const ZH_DIR = path.join(SRC_DIR, "i18n/locales/zh-CN");

const SCANNED_EXT = new Set([".ts", ".tsx"]);
const SKIPPED_DIRS = new Set(["node_modules", "dist"]);

/**
 * 豁免清单：`translateKey` 收到的字面量**不属于**文案键（例如故意透传外部字符串）。
 * 每项必须给出理由；新增豁免请在 PR 里说明为什么不能改成 `I18nPath` 常量。
 * 当前为空：全部字面量键命中 zh-CN 键表，无需豁免。
 */
const EXEMPT_LITERALS = [];

/** 收集 zh-CN 的扁平键表（域名为前缀）。 */
function zhKeys() {
  const keys = new Set();
  for (const domain of domainFiles("zh-CN") ?? []) {
    const parsed = readJson(path.join(ZH_DIR, `${domain}.json`));
    for (const key of flatten(parsed, domain, new Map()).keys()) keys.add(key);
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

/** 只认裸标识符调用（排除 `retranslateKey(` 这类同形后缀）。 */
const CALL = /(?<![A-Za-z0-9_$])translateKey\(\s*/g;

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
    hits.push({ key: literal.text, relative });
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

export function run() {
  if (!fs.existsSync(ZH_DIR)) {
    return { problems: ["目录不存在: src/i18n/locales/zh-CN"], summary: "" };
  }

  const keys = zhKeys();
  const files = [];
  collectSources(SRC_DIR, files);

  const problems = [];
  let literalCount = 0;
  for (const file of files) {
    for (const hit of scanFile(file)) {
      literalCount += 1;
      if (keys.has(hit.key)) continue;
      if (isExempt(hit)) continue;
      problems.push(
        `${hit.relative} translateKey("${hit.key}") 不在 zh-CN 键表中`,
      );
    }
  }

  if (problems.length > 0) return { problems, summary: "" };
  return {
    problems: [],
    summary: `${keys.size} 键 / ${literalCount} 处字面量键引用`,
  };
}
