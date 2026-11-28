#!/usr/bin/env node
// 命令层薄门禁（G8）：主 app 的生产代码不得持有 SQL 与 rusqlite 读写 API；
// 权限表（`permission_grants` / `permission_audit`）的 SQL 只允许落在存储 crate 的
// `ops/permission.rs`（DML）与 `db.rs`（DDL / 迁移）。
// 用法: node scripts/check-cmd-thin.mjs
//
// 只做检测，不做自动修复：SQL 下沉涉及事务边界与领域结构，必须人工判断。

import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");

const MAIN_APP_SRC = path.join(ROOT, "src-tauri", "src");
const STORAGE_SRC = path.join(
  ROOT,
  "src-tauri",
  "crates",
  "assistant-storage",
  "src",
);

// SQL 关键字字面量：只认语句开头，避免把 `select` 之类的普通标识符算进来。
const SQL_PATTERNS = [
  {
    re: /\bINSERT\s+(?:OR\s+(?:REPLACE|IGNORE|ABORT|FAIL|ROLLBACK)\s+)?INTO\b/gi,
    label: "INSERT",
    ddl: false,
  },
  { re: /\bDELETE\s+FROM\b/gi, label: "DELETE", ddl: false },
  { re: /\bUPDATE\s+\w+\s+SET\b/gi, label: "UPDATE", ddl: false },
  { re: /\bSELECT\b[^\n]*\bFROM\b/gi, label: "SELECT", ddl: false },
  {
    re: /\bCREATE\s+(?:UNIQUE\s+)?(?:TABLE|INDEX|TRIGGER|VIEW)\b/gi,
    label: "CREATE",
    ddl: true,
  },
  { re: /\bALTER\s+TABLE\b/gi, label: "ALTER", ddl: true },
  { re: /\bDROP\s+(?:TABLE|INDEX|TRIGGER|VIEW)\b/gi, label: "DROP", ddl: true },
  { re: /\bPRAGMA\s+[a-z_]/gi, label: "PRAGMA", ddl: true },
];

// rusqlite 读写 API：锚定连接类接收者，避免把 `engine.prepare()` / `pipeline.execute()` 误判。
const RUSQLITE_CALL =
  /\b(?:conn|tx|txn|transaction|stmt|statement)\s*\.\s*(?:prepare|query_row|query_map|query|execute|execute_batch|last_insert_rowid)\s*\(/;

const PERMISSION_TABLES = ["permission_grants", "permission_audit"];
const PERMISSION_DML_OWNER =
  "src-tauri/crates/assistant-storage/src/ops/permission.rs";
const PERMISSION_DDL_OWNER = "src-tauri/crates/assistant-storage/src/db.rs";

const SKIP_DIRS = new Set(["target", "node_modules", "tests"]);

function rel(abs) {
  return path.relative(ROOT, abs).split(path.sep).join("/");
}

function walk(dir, out) {
  if (!fs.existsSync(dir)) return;
  for (const entry of fs.readdirSync(dir, { withFileTypes: true })) {
    if (entry.isDirectory()) {
      if (SKIP_DIRS.has(entry.name)) continue;
      walk(path.join(dir, entry.name), out);
      continue;
    }
    if (entry.isFile() && entry.name.endsWith(".rs")) {
      out.push(path.join(dir, entry.name));
    }
  }
}

// 生产代码判定：文件末尾的 `#[cfg(test)]` 段（内联测试）不计入。
// 约定与仓库现状一致：测试模块写在文件尾部，模块声明单独一行。
function productionLines(lines) {
  const testStart = lines.findIndex((line) =>
    /^\s*#\[cfg\(test\)\]/.test(line),
  );
  return testStart === -1 ? lines : lines.slice(0, testStart);
}

function scanSql(file, lines, hits) {
  const text = productionLines(lines).join("\n");
  for (const pattern of SQL_PATTERNS) {
    pattern.re.lastIndex = 0;
    let match;
    while ((match = pattern.re.exec(text)) !== null) {
      const lineNo = text.slice(0, match.index).split("\n").length;
      const snippet = lines.slice(lineNo - 1, lineNo + 3).join(" ");
      hits.push({
        file,
        line: lineNo,
        snippet: match[0],
        label: `SQL ${pattern.label}`,
        ddl: pattern.ddl,
        sqlText: snippet,
      });
    }
  }
}

function scanRusqlite(file, lines, hits) {
  productionLines(lines).forEach((line, index) => {
    if (!RUSQLITE_CALL.test(line)) return;
    hits.push({
      file,
      line: index + 1,
      snippet: line.trim(),
      label: "rusqlite 读写 API",
    });
  });
}

function main() {
  const mainFiles = [];
  walk(MAIN_APP_SRC, mainFiles);
  const storageFiles = [];
  walk(STORAGE_SRC, storageFiles);

  const hits = [];

  for (const abs of mainFiles) {
    const file = rel(abs);
    const lines = fs.readFileSync(abs, "utf8").split(/\r?\n/);
    scanSql(file, lines, hits);
    scanRusqlite(file, lines, hits);
  }

  // 权限表归口：SQL 只允许在 ops/permission.rs（DML）与 db.rs（DDL / 迁移）。
  for (const abs of storageFiles) {
    const file = rel(abs);
    const lines = fs.readFileSync(abs, "utf8").split(/\r?\n/);
    const storageHits = [];
    scanSql(file, lines, storageHits);
    for (const hit of storageHits) {
      if (!PERMISSION_TABLES.some((table) => hit.sqlText.includes(table)))
        continue;
      // `db.rs` 拥有表结构：DDL / 迁移，以及迁移用的 `pragma_table_info` 列探测。
      const schemaProbe = hit.sqlText.includes("pragma_table_info");
      const owner =
        hit.ddl || schemaProbe ? PERMISSION_DDL_OWNER : PERMISSION_DML_OWNER;
      if (file === owner) continue;
      hits.push({
        file: hit.file,
        line: hit.line,
        snippet: hit.snippet,
        label: `权限表 SQL 越界（应在 ${owner}）`,
      });
    }
  }

  for (const hit of hits) {
    console.error(`${hit.file}:${hit.line}  ${hit.snippet}  [${hit.label}]`);
  }
  if (hits.length > 0) {
    console.error(`[check-cmd-thin] 发现 ${hits.length} 处越界`);
    process.exit(1);
  }
  console.log(
    `[check-cmd-thin] 通过（主 app ${mainFiles.length} 个文件，存储 crate ${storageFiles.length} 个文件）`,
  );
}

main();
