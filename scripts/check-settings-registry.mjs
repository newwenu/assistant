#!/usr/bin/env node
// G6：设置页注册表收集断言（纯文件扫描，不依赖构建产物）
//
// 两档严重度（与 check-tool-registry.mjs 同口径）：
//   error —— 阻断：页面会消失、路由错位、导航错乱、注册表退回手写
//   warn  —— 不阻断：只影响排序质量或命令面板检索精度，产物仍可用

import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const REPO_ROOT = path.resolve(
  path.dirname(fileURLToPath(import.meta.url)),
  "..",
);

const PAGES_ROOT = "src/settings/core/registry/pages";
const REGISTRY_FILE = "src/settings/core/registry/builtinRegistry.ts";
const DEFAULT_PAGE_CONST = "DEFAULT_SETTINGS_PAGE_ID";

const ID_LITERAL_PATTERN = /\bid:\s*"([^"]+)"/;
const ID_IDENT_PATTERN = /\bid:\s*([A-Za-z_$][\w$]*)/;
const ORDER_PATTERN = /\border:\s*(\d+)/;
const DEFAULT_EXPORT_PATTERN = /export\s+default\s+definePage\s*\(/;

const REQUIRED_FIELDS = ["categoryId", "label", "icon", "load"];

export const SEVERITY = { error: "error", warn: "warn" };

function hasField(source, field) {
  return new RegExp(`\\b${field}\\s*:`).test(source);
}

/**
 * `id` 既可以是字面量，也可以是本文件导出的常量（如 `DEFAULT_SETTINGS_PAGE_ID`）。
 * 常量形态在文件内解析，避免「常量放在注册表里」造成循环依赖。
 */
function resolveId(source) {
  const literal = source.match(ID_LITERAL_PATTERN);
  if (literal) return literal[1];
  const ident = source.match(ID_IDENT_PATTERN);
  if (!ident) return null;
  const declaration = new RegExp(
    `export\\s+const\\s+${ident[1]}\\b[^=]*=\\s*"([^"]+)"`,
  ).exec(source);
  return declaration ? declaration[1] : null;
}

export function scanPageEntries(pagesDir) {
  const files = fs
    .readdirSync(pagesDir, { withFileTypes: true })
    .filter((entry) => entry.isFile() && entry.name.endsWith(".ts"))
    .map((entry) => entry.name)
    .sort((a, b) => a.localeCompare(b));

  return files.map((file) => {
    const source = fs.readFileSync(path.join(pagesDir, file), "utf8");
    const orderMatch = source.match(ORDER_PATTERN);
    return {
      file,
      base: file.replace(/\.ts$/, ""),
      source,
      id: resolveId(source),
      order: orderMatch ? Number(orderMatch[1]) : null,
      hasDefaultExport: DEFAULT_EXPORT_PATTERN.test(source),
      fields: Object.fromEntries(
        REQUIRED_FIELDS.map((field) => [field, hasField(source, field)]),
      ),
      hasKeywords: hasField(source, "keywords"),
    };
  });
}

export function validateSettingsRegistry({ entries, registrySource }) {
  const issues = [];
  const fail = (message) => issues.push({ level: SEVERITY.error, message });
  const warn = (message) => issues.push({ level: SEVERITY.warn, message });

  if (entries.length === 0) {
    fail(`${PAGES_ROOT} 下没有任何页面文件，断言失去基准`);
    return { issues };
  }

  const idCounts = new Map();
  const orderCounts = new Map();

  for (const entry of entries) {
    const where = `${PAGES_ROOT}/${entry.file}`;

    if (!entry.hasDefaultExport) {
      fail(`${where} 未默认导出 definePage(...)，glob 收集到的是 undefined`);
    }
    for (const field of REQUIRED_FIELDS) {
      if (!entry.fields[field]) fail(`${where} 缺少 ${field} 字段`);
    }

    if (entry.id === null) {
      fail(`${where} 无法解析 id（字面量或本文件导出的常量）`);
    } else {
      idCounts.set(entry.id, (idCounts.get(entry.id) ?? 0) + 1);
      if (entry.id !== entry.base) {
        fail(
          `id "${entry.id}" 与文件名 "${entry.file}" 不一致（/settings/${entry.id} 会落到错误页面）`,
        );
      }
    }

    if (entry.order === null) {
      warn(`${where} 未声明 order，将按 id 排到导航末尾`);
    } else {
      orderCounts.set(entry.order, (orderCounts.get(entry.order) ?? 0) + 1);
    }

    if (!entry.hasKeywords) {
      warn(`${where} 缺少 keywords，命令面板检索会退化`);
    }
  }

  for (const [id, count] of idCounts) {
    if (count > 1) fail(`页面 id "${id}" 重复 ${count} 次`);
  }
  for (const [order, count] of orderCounts) {
    if (count > 1) {
      warn(`页面 order ${order} 重复 ${count} 次，同序条目将按 id 决定先后`);
    }
  }

  if (registrySource.includes("definePage(")) {
    fail(`${REGISTRY_FILE} 仍含 definePage( 字面量，应改为 glob 收集`);
  }
  if (!registrySource.includes("import.meta.glob")) {
    fail(`${REGISTRY_FILE} 未使用 import.meta.glob 收集页面条目`);
  }
  // 默认落地页只进 pageMap，不进分类导航与命令面板：收集后必须显式剔除。
  if (!new RegExp(`id\\s*!==\\s*${DEFAULT_PAGE_CONST}`).test(registrySource)) {
    fail(
      `${REGISTRY_FILE} 未把 ${DEFAULT_PAGE_CONST} 从 getBuiltinPages() 中剔除，默认页会出现在导航里`,
    );
  }

  return { issues };
}

function main() {
  const pagesDir = path.join(REPO_ROOT, PAGES_ROOT);
  if (!fs.existsSync(pagesDir)) {
    console.error(`[check-settings-registry] 目录不存在: ${PAGES_ROOT}`);
    process.exit(1);
  }
  const entries = scanPageEntries(pagesDir);
  const registrySource = fs.readFileSync(
    path.join(REPO_ROOT, REGISTRY_FILE),
    "utf8",
  );
  const { issues } = validateSettingsRegistry({ entries, registrySource });

  const errors = issues.filter((issue) => issue.level === SEVERITY.error);
  const warnings = issues.filter((issue) => issue.level === SEVERITY.warn);

  for (const issue of warnings) {
    console.warn(`[check-settings-registry] warn: ${issue.message}`);
  }
  if (errors.length > 0) {
    console.error("[check-settings-registry] 失败:");
    for (const issue of errors) console.error(`  - ${issue.message}`);
    process.exit(1);
  }
  console.log(
    `[check-settings-registry] ${entries.length} 个设置页通过；warn ${warnings.length} 条`,
  );
}

// 入口判定只用文件名比较：Node 加载模块时默认解析符号链接/目录联接
// （preserveSymlinks = false），因此 `import.meta.url` 是 realpath，
// 而 `process.argv[1]` 保留调用方给的名字。当仓库经 Junction 访问时
// （如 assistant1 -> assistant），两者的完整路径字符串不相等，
// 用全路径比较会让 main() 静默不执行、门禁变成永远通过。
// 仓库既有约定同样是 basename 比较（见 assert-feature-shed.mjs）。
if (path.basename(process.argv[1] ?? "") === "check-settings-registry.mjs") {
  main();
}
