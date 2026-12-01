#!/usr/bin/env node
// 门禁：CSS 变量引用必须指向已声明变量，且一律不写回退值。
//
// 两条判定（缺一不可）：
//   1. var() 的名字只能是本仓 CSS 声明的自定义属性，或以 `--ant-` 开头的 antd 运行时注入属性；
//   2. var() 一律不写回退值——回退会把「变量名写错」变成「静默取默认值」，
//      这正是本门禁要消除的失效模式。
//
// 扫描范围：src/**/*.css（postcss 解析，声明与引用都走 AST）+ src/**/*.ts、*.tsx
// （内联 style / 模板字符串里的引用）。.ts/.tsx 只能用文本扫描，因此按文件内偏移换算行号。
//
// 非空自检：一个 CSS 文件都没读到、或一个自定义属性都没声明时直接失败。
// 扫描器自身失效（目录改名、解析器坏掉）不该表现为「门禁永远通过」。

import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import postcss from "postcss";

const REPO_ROOT = path.resolve(
  path.dirname(fileURLToPath(import.meta.url)),
  "..",
);
const SCAN_ROOT = path.join(REPO_ROOT, "src");
const CSS_SUFFIX = ".css";
const CODE_SUFFIXES = new Set([".ts", ".tsx"]);
const ANT_PREFIX = "--ant-";

function walkFiles(dir, out = []) {
  for (const entry of fs.readdirSync(dir, { withFileTypes: true })) {
    const full = path.join(dir, entry.name);
    if (entry.isDirectory()) walkFiles(full, out);
    else if (entry.isFile()) out.push(full);
  }
  return out;
}

function toRel(file) {
  return path.relative(REPO_ROOT, file).split(path.sep).join("/");
}

// 逐个扫描字符串里的 var()：先按括号配平取到配对右括号，再在顶层逗号处切出名字，
// 顶层逗号即「带回退值」的证据。
export function scanVarUsages(text, visit) {
  let from = 0;
  while (true) {
    const start = text.indexOf("var(", from);
    if (start === -1) return;
    let depth = 0;
    let end = start + 4;
    for (; end < text.length; end += 1) {
      const ch = text[end];
      if (ch === "(") depth += 1;
      else if (ch === ")") {
        if (depth === 0) break;
        depth -= 1;
      }
    }
    const inner = text.slice(start + 4, end);
    let nested = 0;
    let comma = -1;
    for (let i = 0; i < inner.length; i += 1) {
      const ch = inner[i];
      if (ch === "(") nested += 1;
      else if (ch === ")") nested -= 1;
      else if (ch === "," && nested === 0) {
        comma = i;
        break;
      }
    }
    visit({
      index: start,
      name: (comma === -1 ? inner : inner.slice(0, comma)).trim(),
      hasFallback: comma !== -1,
    });
    from = end + 1;
  }
}

export function collectDeclaredNames(cssFiles) {
  const names = new Set();
  for (const file of cssFiles) {
    const root = postcss.parse(fs.readFileSync(file, "utf8"), { from: file });
    root.walkDecls((decl) => {
      if (decl.prop.startsWith("--")) names.add(decl.prop);
    });
  }
  return names;
}

function problemsOf(usage, declared) {
  const problems = [];
  if (!usage.name.startsWith("--")) problems.push("首个参数不是自定义属性名");
  if (usage.hasFallback) problems.push("带回退值");
  if (!usage.name.startsWith(ANT_PREFIX) && !declared.has(usage.name)) {
    problems.push("未声明");
  }
  return problems;
}

function lineLookup(text) {
  const starts = [0];
  for (let i = 0; i < text.length; i += 1) {
    if (text[i] === "\n") starts.push(i + 1);
  }
  return (index) => {
    let low = 0;
    let high = starts.length - 1;
    while (low < high) {
      const mid = Math.ceil((low + high) / 2);
      if (starts[mid] <= index) low = mid;
      else high = mid - 1;
    }
    return low + 1;
  };
}

export function scanCssFile(file, declared) {
  const rel = toRel(file);
  const root = postcss.parse(fs.readFileSync(file, "utf8"), { from: file });
  const issues = [];
  let usages = 0;
  root.walkDecls((decl) => {
    scanVarUsages(decl.value, (usage) => {
      usages += 1;
      const problems = problemsOf(usage, declared);
      if (problems.length === 0) return;
      issues.push({
        where: `${rel}:${decl.source?.start?.line ?? 1}`,
        name: usage.name,
        problems,
      });
    });
  });
  return { usages, issues };
}

export function scanCodeFile(file, declared) {
  const rel = toRel(file);
  const text = fs.readFileSync(file, "utf8");
  const lineOf = lineLookup(text);
  const issues = [];
  let usages = 0;
  scanVarUsages(text, (usage) => {
    usages += 1;
    const problems = problemsOf(usage, declared);
    if (problems.length === 0) return;
    issues.push({
      where: `${rel}:${lineOf(usage.index)}`,
      name: usage.name,
      problems,
    });
  });
  return { usages, issues };
}

function fail(message) {
  console.error(`[check-css-vars] 失败：${message}`);
  process.exit(1);
}

function main() {
  if (!fs.existsSync(SCAN_ROOT)) fail(`扫描根目录不存在：${SCAN_ROOT}`);

  const files = walkFiles(SCAN_ROOT);
  const cssFiles = files.filter((file) => file.endsWith(CSS_SUFFIX));
  const codeFiles = files.filter((file) =>
    CODE_SUFFIXES.has(path.extname(file)),
  );

  if (cssFiles.length === 0) fail("一个 CSS 文件都没读到，扫描范围可能已失效");
  const declared = collectDeclaredNames(cssFiles);
  if (declared.size === 0) {
    fail("一个自定义属性都没读到，解析器可能已失效");
  }

  const issues = [];
  let usages = 0;
  for (const file of cssFiles) {
    const result = scanCssFile(file, declared);
    usages += result.usages;
    issues.push(...result.issues);
  }
  for (const file of codeFiles) {
    const result = scanCodeFile(file, declared);
    usages += result.usages;
    issues.push(...result.issues);
  }

  if (issues.length > 0) {
    console.error(`[check-css-vars] 失败：${issues.length} 处违规引用`);
    for (const issue of issues) {
      console.error(
        `  - ${issue.where} var(${issue.name}) ${issue.problems.join("、")}`,
      );
    }
    process.exit(1);
  }

  console.log(
    `[check-css-vars] ${cssFiles.length} 个 CSS 文件、${declared.size} 个声明、${usages} 处引用通过`,
  );
}

// 入口判定只用文件名比较：Node 加载模块时默认解析符号链接/目录联接
// （preserveSymlinks = false），因此 `import.meta.url` 是 realpath，
// 而 `process.argv[1]` 保留调用方给的名字。当仓库经 Junction 访问时，
// 两者的完整路径字符串不相等，用全路径比较会让 main() 静默不执行、门禁变成永远通过。
// 仓库既有约定同样是 basename 比较（见 check-tool-registry.mjs）。
if (path.basename(process.argv[1] ?? "") === "check-css-vars.mjs") {
  main();
}
