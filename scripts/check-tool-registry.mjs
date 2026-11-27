#!/usr/bin/env node
// G5：工具注册表收集断言（纯文件扫描，不依赖构建产物）
//
// 两档严重度：
//   error —— 阻断：条目会消失、路由错位、关闭态边界违规、registry 退回手写
//   warn  —— 不阻断：只影响排序质量或分类精度，产物仍可用
//
// 口径：没有 meta.ts 的目录是「未接入的草稿」，glob 收集不到即不显示，属合法状态，
// 定级 warn（提示「有草稿未接入」），不判失败。

import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const REPO_ROOT = path.resolve(
  path.dirname(fileURLToPath(import.meta.url)),
  "..",
);

const TOOLS_ROOT = "src/tools";
const REGISTRY_FILE = "src/tools/framework/registry.ts";
const FEATURE_MANIFEST = "config/features.json";
const EXCLUDED_DIRS = new Set(["framework", "ui", "__tests__"]);

const ID_PATTERN = /\bid:\s*"([^"]+)"/;
const ORDER_PATTERN = /\border:\s*(\d+)/;
const DEFAULT_EXPORT_PATTERN = /export\s+default\s+defineTool\s*\(/;

const REQUIRED_FIELDS = ["name", "description", "icon", "component"];

export const SEVERITY = { error: "error", warn: "warn" };

function hasField(source, field) {
  return new RegExp(`\\b${field}\\s*:`).test(source);
}

export function scanToolEntries(toolsDir) {
  const entries = fs
    .readdirSync(toolsDir, { withFileTypes: true })
    .filter((entry) => entry.isDirectory())
    .map((entry) => entry.name)
    .filter((name) => !EXCLUDED_DIRS.has(name))
    .map((name) => {
      const metaPath = path.join(toolsDir, name, "meta.ts");
      const hasMeta = fs.existsSync(metaPath);
      const source = hasMeta ? fs.readFileSync(metaPath, "utf8") : "";
      const idMatch = source.match(ID_PATTERN);
      const orderMatch = source.match(ORDER_PATTERN);
      return {
        dir: name,
        hasMeta,
        source,
        id: idMatch ? idMatch[1] : null,
        order: orderMatch ? Number(orderMatch[1]) : null,
        hasDefaultExport: DEFAULT_EXPORT_PATTERN.test(source),
        fields: Object.fromEntries(
          REQUIRED_FIELDS.map((field) => [field, hasField(source, field)]),
        ),
        hasKeywords: hasField(source, "keywords"),
      };
    })
    .sort((a, b) => a.dir.localeCompare(b.dir));
  return entries;
}

export function validateToolRegistry({ entries, featureIds, registrySource }) {
  const issues = [];
  const fail = (message) => issues.push({ level: SEVERITY.error, message });
  const warn = (message) => issues.push({ level: SEVERITY.warn, message });

  const registered = entries.filter((entry) => entry.hasMeta);
  const drafts = entries.filter((entry) => !entry.hasMeta);

  for (const entry of drafts) {
    warn(
      `${TOOLS_ROOT}/${entry.dir}: 无 meta.ts，视为未接入草稿（不进工具列表）`,
    );
  }

  if (registered.length === 0) {
    fail(`${TOOLS_ROOT} 下没有任何已登记工具，断言失去基准`);
    return { issues, registered, drafts };
  }

  const idCounts = new Map();
  const orderCounts = new Map();

  for (const entry of registered) {
    const where = `${TOOLS_ROOT}/${entry.dir}/meta.ts`;

    if (!entry.hasDefaultExport) {
      fail(`${where} 未默认导出 defineTool(...)，glob 收集到的是 undefined`);
    }
    for (const field of REQUIRED_FIELDS) {
      if (!entry.fields[field]) fail(`${where} 缺少 ${field} 字段`);
    }

    if (entry.id === null) {
      fail(`${where} 缺少 id 字面量`);
    } else {
      idCounts.set(entry.id, (idCounts.get(entry.id) ?? 0) + 1);
      if (entry.id !== entry.dir) {
        fail(
          `id "${entry.id}" 与目录名 "${entry.dir}" 不一致（路由 / 收藏会错位）`,
        );
      }
    }

    if (entry.order === null) {
      warn(`${where} 未声明 order，将按 id 排到列表末尾`);
    } else {
      orderCounts.set(entry.order, (orderCounts.get(entry.order) ?? 0) + 1);
    }

    if (!entry.hasKeywords) {
      warn(`${where} 缺少 keywords，分类会退化到默认 dev`);
    }
  }

  for (const [id, count] of idCounts) {
    if (count > 1) fail(`工具 id "${id}" 重复 ${count} 次`);
  }
  for (const [order, count] of orderCounts) {
    if (count > 1) {
      warn(`工具 order ${order} 重复 ${count} 次，同序条目将按 id 决定先后`);
    }
  }

  // 目录名撞特性 id 属于归属错误，与是否接入无关：草稿也一样拦。
  const overlapping = entries
    .map((entry) => entry.dir)
    .filter((dir) => featureIds.has(dir));
  if (overlapping.length > 0) {
    fail(
      `核心工具目录与特性 id 相交（特性工具应放 src/features/<id>/tool/）：${overlapping.join(", ")}`,
    );
  }

  if (registrySource.includes("defineTool(")) {
    fail(`${REGISTRY_FILE} 仍含 defineTool( 字面量，应改为 glob 收集`);
  }
  if (!registrySource.includes("import.meta.glob")) {
    fail(`${REGISTRY_FILE} 未使用 import.meta.glob 收集工具条目`);
  }

  return { issues, registered, drafts };
}

function readFeatureIds(manifestPath) {
  const raw = JSON.parse(fs.readFileSync(manifestPath, "utf8"));
  return new Set(Object.keys(raw));
}

function main() {
  const toolsDir = path.join(REPO_ROOT, TOOLS_ROOT);
  if (!fs.existsSync(toolsDir)) {
    console.error(`[check-tool-registry] 目录不存在: ${TOOLS_ROOT}`);
    process.exit(1);
  }
  const entries = scanToolEntries(toolsDir);
  const featureIds = readFeatureIds(path.join(REPO_ROOT, FEATURE_MANIFEST));
  const registrySource = fs.readFileSync(
    path.join(REPO_ROOT, REGISTRY_FILE),
    "utf8",
  );
  const { issues, registered } = validateToolRegistry({
    entries,
    featureIds,
    registrySource,
  });

  const errors = issues.filter((issue) => issue.level === SEVERITY.error);
  const warnings = issues.filter((issue) => issue.level === SEVERITY.warn);

  for (const issue of warnings) {
    console.warn(`[check-tool-registry] warn: ${issue.message}`);
  }
  if (errors.length > 0) {
    console.error("[check-tool-registry] 失败:");
    for (const issue of errors) console.error(`  - ${issue.message}`);
    process.exit(1);
  }
  console.log(
    `[check-tool-registry] ${registered.length} 个已登记工具通过；warn ${warnings.length} 条`,
  );
}

// 入口判定只用文件名比较：Node 加载模块时默认解析符号链接/目录联接
// （preserveSymlinks = false），因此 `import.meta.url` 是 realpath，
// 而 `process.argv[1]` 保留调用方给的名字。当仓库经 Junction 访问时
// （如 assistant1 -> assistant），两者的完整路径字符串不相等，
// 用全路径比较会让 main() 静默不执行、门禁变成永远通过。
// 仓库既有约定同样是 basename 比较（见 assert-feature-shed.mjs）。
if (path.basename(process.argv[1] ?? "") === "check-tool-registry.mjs") {
  main();
}
