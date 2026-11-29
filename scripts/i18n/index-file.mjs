// 生成 / 校验 i18n 域索引：显式 import + 以域名为键合并，
// 保持 `typeof zhCN` 的字面量键树，使 `I18nPath` 不退化为 string（I82 §4.1 S5 / J3）。
// 生成物禁止 `Record<` / `import.meta.glob` / `as` 断言（结构检查会再兜一层）。

import fs from "node:fs";
import path from "node:path";
import { LOCALE_DIR, REL_LOCALE_DIR, domainFiles } from "./locale.mjs";

const OUTPUT = path.join(LOCALE_DIR, "index.generated.ts");
const REL_OUTPUT = `${REL_LOCALE_DIR}/index.generated.ts`;

const LOCALES = [
  { dir: "zh-CN", ident: "zhCN" },
  { dir: "en-US", ident: "enUS" },
];

function pascal(text) {
  return text
    .split(/[-_]/)
    .filter(Boolean)
    .map((part) => part[0].toUpperCase() + part.slice(1))
    .join("");
}

function render(domains) {
  const lines = [
    "// 本文件由 npm run i18n:index 生成，请勿手改（I82 §4.1 S5 / J9）。",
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

/** 各语言域名集合必须一致；返回基准语言的域名与问题清单。 */
function collectDomains() {
  const problems = [];
  const sets = LOCALES.map((locale) => {
    const domains = domainFiles(locale.dir);
    if (domains === null) {
      problems.push(`域目录不存在: ${REL_LOCALE_DIR}/${locale.dir}`);
      return { locale, domains: [] };
    }
    return { locale, domains };
  });

  const base = sets[0];
  for (const { locale, domains } of sets.slice(1)) {
    const missing = base.domains.filter((name) => !domains.includes(name));
    const extra = domains.filter((name) => !base.domains.includes(name));
    if (missing.length > 0 || extra.length > 0) {
      problems.push(
        `${locale.dir} 与 ${base.locale.dir} 的域文件集合不一致` +
          `${missing.length > 0 ? `，缺少 ${missing.join(", ")}` : ""}` +
          `${extra.length > 0 ? `，多出 ${extra.join(", ")}` : ""}`,
      );
    }
  }
  return { base, problems };
}

/** 写入索引文件（内容未变化时不动盘）。 */
export function generate() {
  const { base, problems } = collectDomains();
  if (problems.length > 0) return { problems, summary: "" };

  const content = render(base.domains);
  const current = fs.existsSync(OUTPUT)
    ? fs.readFileSync(OUTPUT, "utf8")
    : null;
  const size = `${base.domains.length} 域 × ${LOCALES.length} 语言`;
  if (current === content)
    return { problems: [], summary: `无变化（${size}）` };

  fs.writeFileSync(OUTPUT, content, "utf8");
  return { problems: [], summary: `已生成 ${REL_OUTPUT}（${size}）` };
}

/** 只比对不写盘：索引与当前域文件不一致即失败。 */
export function check() {
  const { base, problems } = collectDomains();
  if (problems.length > 0) return { problems, summary: "" };

  const content = render(base.domains);
  const current = fs.existsSync(OUTPUT)
    ? fs.readFileSync(OUTPUT, "utf8")
    : null;
  if (current !== content) {
    return {
      problems: [`${REL_OUTPUT} 已过期，请执行 npm run i18n:index`],
      summary: "",
    };
  }
  return {
    problems: [],
    summary: `索引新鲜（${base.domains.length} 域 × ${LOCALES.length} 语言）`,
  };
}
