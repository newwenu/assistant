#!/usr/bin/env node
// i18n 文案校验统一入口（I82 §4.1 / §7）：结构、双语对齐、引用完整性、Rust 侧对齐、
// 生成索引新鲜度五项按顺序执行，全部通过才退出 0。
//
// 用法:
//   node scripts/check-i18n.mjs                跑全部五项（npm run check 的「文案」项）
//   node scripts/check-i18n.mjs --only <name>  只跑单项（structure | parity | usage | rust | index）
//   node scripts/check-i18n.mjs --gen          生成 src/i18n/locales/index.generated.ts（npm run i18n:index）
//
// 目录布局与解析集中在 scripts/i18n/locale.mjs；新增检查在 scripts/i18n/ 加模块并登记到 CHECKS。

import * as indexFile from "./i18n/index-file.mjs";
import * as parity from "./i18n/parity.mjs";
import * as rustParity from "./i18n/rust-parity.mjs";
import * as structure from "./i18n/structure.mjs";
import * as usage from "./i18n/usage.mjs";

const CHECKS = [
  { id: "structure", label: "结构", run: structure.run },
  { id: "parity", label: "双语对齐", run: parity.run },
  { id: "usage", label: "引用完整性", run: usage.run },
  { id: "rust", label: "Rust 对齐", run: rustParity.run },
  { id: "index", label: "索引新鲜", run: indexFile.check },
];

function die(message) {
  console.error(`[check-i18n] ${message}`);
  process.exit(1);
}

function parseArgs(argv) {
  const options = { gen: false, only: null };
  for (let index = 0; index < argv.length; index += 1) {
    const arg = argv[index];
    if (arg === "--gen") {
      options.gen = true;
      continue;
    }
    if (arg === "--only") {
      const value = argv[index + 1];
      if (value === undefined || value.startsWith("--")) {
        die("--only 缺少取值");
      }
      options.only = value;
      index += 1;
      continue;
    }
    die(`未知参数 ${arg}`);
  }
  if (options.gen && options.only !== null) {
    die("--gen 与 --only 不能同时使用");
  }
  if (
    options.only !== null &&
    !CHECKS.some((item) => item.id === options.only)
  ) {
    die(
      `未知检查项 ${options.only}（可选：${CHECKS.map((item) => item.id).join(" / ")}）`,
    );
  }
  return options;
}

function report(id, { problems, summary }) {
  if (problems.length === 0) {
    console.log(`[i18n:${id}] 通过（${summary}）`);
    return true;
  }
  for (const line of problems) console.error(`[i18n:${id}] ${line}`);
  console.error(`[i18n:${id}] 发现 ${problems.length} 处问题`);
  return false;
}

const options = parseArgs(process.argv.slice(2));

if (options.gen) {
  if (!report("index", indexFile.generate())) process.exit(1);
  process.exit(0);
}

const selected =
  options.only === null
    ? CHECKS
    : CHECKS.filter((item) => item.id === options.only);

const failed = [];
for (const item of selected) {
  if (!report(item.id, item.run())) failed.push(item.label);
}

if (failed.length > 0) {
  console.error(`[check-i18n] ${failed.length} 项未通过：${failed.join("、")}`);
  process.exit(1);
}
console.log(`[check-i18n] 全部通过（${selected.length} 项）`);
