// 文案对齐门禁（I82 §4.1 S1 / S2、§7 G3）：各 locale 的键集与插值占位符完全对称，
// 且不存在空文案。
//
// 为什么需要：`I18nPath` 由 zh-CN 编译期推导，英文缺键不会报类型错，
// 只会在运行时回退成 key 字面量，人工同步极易漏项。

import {
  BASE_LOCALE,
  localeDirs,
  loadLocale,
  placeholders,
} from "./locale.mjs";

function emptyKeys(locale) {
  return [...locale.entries()]
    .filter(([, value]) => value.trim().length === 0)
    .map(([key]) => key);
}

export function run() {
  const problems = [];
  const dirs = localeDirs();
  if (dirs === null) {
    return { problems: ["目录不存在: src/i18n/locales"], summary: "" };
  }
  if (!dirs.includes(BASE_LOCALE)) {
    return { problems: [`缺少基准语言目录: ${BASE_LOCALE}`], summary: "" };
  }

  const loaded = new Map();
  for (const dirName of dirs) {
    const { flat, files, problems: localProblems } = loadLocale(dirName);
    loaded.set(dirName, { flat, files });
    problems.push(...localProblems);
    if (files.length === 0) problems.push(`${dirName}/  没有任何域文件`);
    for (const key of emptyKeys(flat)) {
      problems.push(`${dirName}/  空文案 ${key}`);
    }
  }

  const base = loaded.get(BASE_LOCALE);
  for (const dirName of dirs) {
    if (dirName === BASE_LOCALE) continue;
    const other = loaded.get(dirName);

    const baseFiles = new Set(base.files);
    const otherFiles = new Set(other.files);
    for (const file of baseFiles) {
      if (!otherFiles.has(file))
        problems.push(`${dirName}/  缺少域文件 ${file}`);
    }
    for (const file of otherFiles) {
      if (!baseFiles.has(file))
        problems.push(`${dirName}/  多出域文件 ${file}`);
    }

    for (const key of base.flat.keys()) {
      if (!other.flat.has(key)) {
        problems.push(`${dirName}/  缺少键 ${key}`);
        continue;
      }
      const a = placeholders(base.flat.get(key));
      const b = placeholders(other.flat.get(key));
      const missing = [...a].filter((name) => !b.has(name));
      const extra = [...b].filter((name) => !a.has(name));
      if (missing.length > 0) {
        problems.push(
          `${dirName}/  ${key} 缺少占位符 ${missing.map((n) => `{{${n}}}`).join(" ")}`,
        );
      }
      if (extra.length > 0) {
        problems.push(
          `${dirName}/  ${key} 多出占位符 ${extra.map((n) => `{{${n}}}`).join(" ")}`,
        );
      }
    }
    for (const key of other.flat.keys()) {
      if (!base.flat.has(key)) problems.push(`${dirName}/  多出键 ${key}`);
    }
  }

  if (problems.length > 0) return { problems, summary: "" };
  return {
    problems: [],
    summary: `${dirs.length} 个语言目录，${base.files.length} 个域，${base.flat.size} 个键，基准 ${BASE_LOCALE}`,
  };
}
