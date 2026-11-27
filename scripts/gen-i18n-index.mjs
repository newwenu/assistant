#!/usr/bin/env node
// 生成 i18n 域索引：显式 import + 以域名为键合并，保持 `typeof zhCN` 的字面量键树，
// 使 `I18nPath` 不退化为 string（I82 §4.1 S5 / J3）。
// 用法: node scripts/gen-i18n-index.mjs [--check]
// `--check` 只比对不写盘，供门禁使用（G2）。

import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const LOCALE_DIR = path.join(ROOT, "src/i18n/locales");
const OUTPUT = path.join(LOCALE_DIR, "index.generated.ts");

const LOCALES = [
  { dir: "zh-CN", ident: "zhCN" },
  { dir: "en-US", ident: "enUS" },
];

function fail(message) {
  console.error(`[gen-i18n-index] ${message}`);
  process.exit(1);
}

function domainFiles(locale) {
  const dir = path.join(LOCALE_DIR, locale.dir);
  if (!fs.existsSync(dir)) fail(`域目录不存在: ${path.relative(ROOT, dir)}`);
  return fs
    .readdirSync(dir)
    .filter((name) => name.endsWith(".json"))
    .map((name) => name.slice(0, -".json".length))
    .sort();
}

function pascal(text) {
  return text
    .split(/[-_]/)
    .filter(Boolean)
    .map((part) => part[0].toUpperCase() + part.slice(1))
    .join("");
}

function render(domains) {
  const lines = [
    "// 本文件由 scripts/gen-i18n-index.mjs 生成，请勿手改（I82 §4.1 S5 / J9）。",
    "",
  ];
  for (const locale of LOCALES) {
    for (const domain of domains) {
      lines.push(
        `import ${locale.ident}${pascal(domain)} from "./${locale.dir}/${domain}.json";`,
      );
    }
  }
  for (const locale of LOCALES) {
    lines.push("");
    lines.push(`export const ${locale.ident} = {`);
    for (const domain of domains) {
      lines.push(`  ${domain}: ${locale.ident}${pascal(domain)},`);
    }
    lines.push("};");
  }
  return `${lines.join("\n")}\n`;
}

const checkOnly = process.argv.includes("--check");
const sets = LOCALES.map((locale) => ({
  locale,
  domains: domainFiles(locale),
}));
const base = sets[0];
for (const { locale, domains } of sets.slice(1)) {
  const missing = base.domains.filter((name) => !domains.includes(name));
  const extra = domains.filter((name) => !base.domains.includes(name));
  if (missing.length > 0 || extra.length > 0) {
    fail(
      `${locale.dir} 与 ${base.locale.dir} 的域文件集合不一致` +
        `${missing.length > 0 ? `，缺少 ${missing.join(", ")}` : ""}` +
        `${extra.length > 0 ? `，多出 ${extra.join(", ")}` : ""}`,
    );
  }
}

const content = render(base.domains);
const current = fs.existsSync(OUTPUT) ? fs.readFileSync(OUTPUT, "utf8") : null;

if (checkOnly) {
  if (current !== content) {
    fail(`${path.relative(ROOT, OUTPUT)} 已过期，请执行 npm run i18n:index`);
  }
  console.log(
    `[gen-i18n-index] 索引新鲜（${base.domains.length} 域 × ${LOCALES.length} 语言）`,
  );
  process.exit(0);
}

if (current === content) {
  console.log("[gen-i18n-index] 无变化");
  process.exit(0);
}
fs.writeFileSync(OUTPUT, content, "utf8");
console.log(
  `[gen-i18n-index] 已生成 ${path.relative(ROOT, OUTPUT)}（${base.domains.length} 域 × ${LOCALES.length} 语言）`,
);
