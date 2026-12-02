// 阶段验收门禁的判定核心：外部命令解析、diff 信号分类、成本估算、预算选择。
// 只做纯计算（不读文件、不起进程），由 cli.mjs 组装，由 core.test.mjs 直接验证。

import { createHash } from "node:crypto";
import path from "node:path";

export const CMD_PREFIX = /^(?:cargo|npm|npx|node|git|rustup|eslint)\s/;
export const PLACEHOLDER = /<[^>]+>|{{|\$\{/;
// 划分依据是「命令所属工具是否要求工作区干净才肯动手」，与命令里写没写 --fix 无关：
// cargo fix / cargo clippy --fix 默认拒绝在脏工作区运行（要 --allow-dirty 才肯动），
// 这种自带「先给我干净基线、我要重写源码」声明的工具一律拒绝——gate 恒在有未提交改动时
// 运行，而 --allow-dirty 正是绕开这层保护、直接改写正在验收的源码的开关。
// cargo fmt / eslint --fix / npm run lint:fix / prettier --write 不要求干净基线，
// 属于验收里「先修再验」的正当动作，照常执行。
const REQUIRES_CLEAN_TREE = /\bcargo\s+fix\b/;
const CLIPPY_FIX = /\bcargo\s+clippy\b/;
// 与干净基线无关，但会直接丢弃工作区里已有的内容
const DESTRUCTIVE = /\bgit\s+(?:checkout|reset|clean)\b|\bcargo\s+clean\b/;

export function mutationReason(cmd) {
  const text = String(cmd ?? "").trim();
  if (REQUIRES_CLEAN_TREE.test(text)) return "要求干净工作区（会重写源码）";
  if (CLIPPY_FIX.test(text) && /\s--fix\b/.test(text)) {
    return "要求干净工作区（会重写源码）";
  }
  if (DESTRUCTIVE.test(text)) return "会破坏工作区";
  return null;
}

export function isMutating(cmd) {
  return mutationReason(cmd) !== null;
}

const WAVE_HEADING = /^##\s+(.+?)\s*$/;
// 旧版验收声明行 `> 验收：...`（全角/半角冒号都认）。解析已移除：它靠分号切段、
// 反引号取词、剥中文括号，少写一个反引号就静默少跑一项，无法当作验收依据。
const LEGACY_ACCEPTANCE_LINE = /^>\s*验收\s*[:：]/;
export const LEGACY_HINT =
  "旧版 `> 验收：` 写法已不再支持，请改写为 ```gate-accept 块（`- run: <命令>`，可加 name / cwd / manual: true / note）";

// ---- 清单文件 → 阶段分段 ----
// 清单里除执行块还有大量散落命令（历史记录、范围说明、后续波次），
// 逐行扫全文会把它们一并当成候选；这里按 `## ` 标题切段，块归属到所在段。

export function waveSections(text) {
  const sections = [];
  let current = null;
  for (const rawLine of String(text ?? "").split(/\r?\n/)) {
    const heading = WAVE_HEADING.exec(rawLine);
    if (heading) {
      current = { title: heading[1], body: [] };
      sections.push(current);
      continue;
    }
    if (current) current.body.push(rawLine);
  }
  return sections;
}

// 标题按非字母数字切成词再比对：`R2` 命中 `## R2 — ...（I69 §4.3 / DU3）`，
// `DU3` 同样命中同一段；纯数字 `2` 只认 `R2` 这一词（标题里的 `§4.2`
// 也会切出裸数字，不能让它把 R1 段也算成命中）。
function waveTokenMatches(title, token) {
  const raw = String(token ?? "")
    .trim()
    .toUpperCase();
  if (!raw) return false;
  const tokens = String(title)
    .toUpperCase()
    .split(/[^A-Z0-9]+/)
    .filter(Boolean);
  if (/^\d+$/.test(raw)) return tokens.includes(`R${Number(raw)}`);
  return tokens.includes(raw);
}

// 扫描残留的旧版声明行，用于给出改写提示（不再解析其中的命令）。
// 返回行号与所在标题，方便按阶段过滤，别的阶段的旧写法不拖累本阶段。
export function findLegacyAcceptance(text) {
  const found = [];
  let section = null;
  for (const [index, rawLine] of String(text ?? "")
    .split(/\r?\n/)
    .entries()) {
    const heading = WAVE_HEADING.exec(rawLine);
    if (heading) section = heading[1];
    if (LEGACY_ACCEPTANCE_LINE.test(rawLine.trim())) {
      found.push({ line: index + 1, section, text: rawLine.trim() });
    }
  }
  return found;
}

// ---- 结构化执行块：```gate-accept 围栏 ----
// 旧版 `> 验收：` 靠正则猜哪一段是命令（按分号切段、取反引号词、剥中文括号），
// 少写一个反引号就静默少跑一项。这里改成固定格式的条目块：命令只取 run 字段
// 的原值，围栏、字段名、闭合都按确定规则校验，写错带行号报错，不做任何猜测。
// 块写法、字段与护栏的对外说明放在门面 `node scripts/gate.mjs --help` 的「参考」
// 段落（唯一参考）；本文件只负责解析、校验与执行判定，不重复维护那份文案。
// manual 只留给「没有命令能验」的条目（视觉、交互、文案）；能写成 run 的
// 一律写 run，否则等于把可自动化的检查降级成人工确认。
const ACCEPT_FENCE_OPEN = /^```+\s*gate-accept\s*$/i;
const ACCEPT_FENCE_CLOSE = /^```+\s*$/;
const ACCEPT_ITEM_FIELDS = new Set(["name", "run", "cwd", "manual", "note"]);
const EXECUTOR_HINT = "cargo / npm / npx / node / git / rustup / eslint";

// 字段行必须是 `key: value`，key 只认单词或带连字符的标识符
function acceptField(line) {
  const index = line.indexOf(":");
  if (index <= 0) return null;
  const key = line.slice(0, index).trim().toLowerCase();
  const value = line.slice(index + 1).trim();
  if (!/^[a-z][\w-]*$/.test(key)) return null;
  return { key, value };
}

function applyAcceptField(record, pair, lineNo, fail) {
  if (!pair) return fail(lineNo, "条目字段必须写成 `key: value`");
  if (!ACCEPT_ITEM_FIELDS.has(pair.key)) {
    return fail(
      lineNo,
      `未知字段 ${pair.key}（可用：${[...ACCEPT_ITEM_FIELDS].join("、")}）`,
    );
  }
  if (record.fields.has(pair.key)) {
    return fail(lineNo, `字段 ${pair.key} 重复`);
  }
  if (pair.key === "manual") {
    if (!/^(?:true|yes|是|1)$/i.test(pair.value)) {
      return fail(
        lineNo,
        `manual 只接受 true / yes / 是 / 1，收到「${pair.value}」`,
      );
    }
    record.fields.set(pair.key, true);
    return;
  }
  // run 允许整体包一层反引号，但只在首尾成对时剥离：不做内联搜索，规则确定
  const value =
    pair.key === "run" && /^`[^`]+`$/.test(pair.value)
      ? pair.value.slice(1, -1).trim()
      : pair.value;
  record.fields.set(pair.key, value);
}

// 条目 → 执行项：命令原样进 cmd，缺 run 就报错，不再退回整行猜测
function buildAcceptItem(record, fail) {
  const fields = record.fields;
  const name = fields.get("name") ?? null;
  const manual = fields.get("manual") === true;
  if (manual) {
    return {
      id: "accept",
      source: "external",
      from: "block",
      name,
      cmd: fields.get("note") ?? name ?? "人工确认",
      cwd: fields.get("cwd") ?? ".",
      asserts: [],
      manual: true,
      runnable: false,
      reason: "需人工",
    };
  }
  const cmd = fields.get("run");
  if (!cmd) {
    fail(record.line, "条目缺少 run（或改用 manual: true）");
    return null;
  }
  if (!CMD_PREFIX.test(cmd)) {
    return {
      id: "accept",
      source: "external",
      from: "block",
      name,
      cmd,
      cwd: fields.get("cwd") ?? ".",
      asserts: [],
      manual: false,
      runnable: false,
      reason: `不支持的执行器（可用 ${EXECUTOR_HINT}）`,
    };
  }
  return {
    id: "accept",
    source: "external",
    from: "block",
    name,
    cmd,
    cwd: fields.get("cwd") ?? (cmd.startsWith("cargo") ? "src-tauri" : "."),
    asserts: [],
    manual: false,
    runnable: !PLACEHOLDER.test(cmd),
    reason: PLACEHOLDER.test(cmd) ? "占位参数" : null,
  };
}

export function parseAcceptBlocks(text) {
  const lines = String(text ?? "").split(/\r?\n/);
  const blocks = [];
  const errors = [];
  let section = null;
  let block = null;
  let record = null;

  lines.forEach((rawLine, index) => {
    const lineNo = index + 1;
    const line = rawLine.trim();
    if (!block) {
      const heading = WAVE_HEADING.exec(rawLine);
      if (heading) section = heading[1];
      if (ACCEPT_FENCE_OPEN.test(line)) {
        block = { section, wave: null, line: lineNo, items: [], errors: [] };
        record = null;
      }
      return;
    }
    if (ACCEPT_FENCE_CLOSE.test(line)) {
      if (record) {
        const built = buildAcceptItem(record, (at, message) =>
          block.errors.push({ line: at, message }),
        );
        if (built) block.items.push(built);
      }
      blocks.push(block);
      block = null;
      record = null;
      return;
    }
    if (!line || line.startsWith("#")) return;
    const fail = (at, message) => {
      block.errors.push({ line: at, message });
    };
    if (line.startsWith("-")) {
      if (record) {
        const built = buildAcceptItem(record, fail);
        if (built) block.items.push(built);
      }
      record = { line: lineNo, fields: new Map() };
      const rest = line.slice(1).trim();
      if (rest) applyAcceptField(record, acceptField(rest), lineNo, fail);
      return;
    }
    const pair = acceptField(line);
    if (!pair) return fail(lineNo, `无法解析的行「${line}」`);
    if (pair.key === "wave") {
      if (record) return fail(lineNo, "wave 只能写在块首（第一个 - 之前）");
      block.wave = pair.value || null;
      return;
    }
    if (!record)
      return fail(lineNo, `字段 ${pair.key} 没有所属条目（先写 "- "）`);
    applyAcceptField(record, pair, lineNo, fail);
  });

  // 收尾：块未闭合是结构性错误（会把后续正文全吞掉），单独上报
  if (block) {
    errors.push({
      line: block.line,
      message: "gate-accept 块未闭合（缺少结尾 ```）",
    });
    blocks.push(block);
  }
  if (record && block) {
    const built = buildAcceptItem(record, (at, message) =>
      block.errors.push({ line: at, message }),
    );
    if (built) block.items.push(built);
  }
  return { blocks, errors };
}

// 选块：--wave 命中块级 wave 或所在 `## ` 标题。
// 旧版 `> 验收：` 已不再解析：命中即报错并给出改写提示，不做任何命令猜测；
// 没有块的阶段照常返回空条目（diff 侧仍可验收），不会静默退回全文扫命令。
export function selectAcceptItems(text, options = {}) {
  const source = String(text ?? "");
  const wave = options.wave ? String(options.wave).trim() : null;
  const parsed = parseAcceptBlocks(source);
  const titles = waveSections(source).map((section) => section.title);

  const matched = wave
    ? parsed.blocks.filter((block) =>
        waveTokenMatches(block.wave ?? block.section ?? "", wave),
      )
    : parsed.blocks;
  const knownSection =
    !wave ||
    waveSections(source).some((section) =>
      waveTokenMatches(section.title, wave),
    );

  const legacyLines = findLegacyAcceptance(source).filter(
    (entry) => !wave || waveTokenMatches(entry.section ?? "", wave),
  );
  const errors = [
    ...parsed.errors,
    ...matched.flatMap((block) => block.errors),
    ...legacyLines.map((entry) => ({ line: entry.line, message: LEGACY_HINT })),
  ];

  if (!knownSection) {
    return { wave, found: false, titles, source: "none", items: [], errors };
  }
  return {
    wave,
    found: true,
    title: matched[0]?.section ?? null,
    titles,
    source: matched.length > 0 ? "block" : "none",
    items: matched.flatMap((block) => block.items),
    blocks: matched,
    errors,
  };
}

// ---- 执行结果回写：清单里的单行结果区 ----
// 清单预置一行 `> gate-result: <批次号> …` 作为可替换结果区。执行结束（通过或
// 未通过）都只做整行替换：找不到该批次的结果行就什么都不写（不插入、不追加），
// 因此除这一行外清单内容逐字节不变；重复执行也只留一行（旧值由 git 记录）。
export const GATE_RESULT_PREFIX = "> gate-result:";
export const GATE_RESULT_NOTE =
  "自动生成行，请勿手动编辑；重复执行会原地替换本行";
// 结果行格式版本：签名输入带版本号，格式改版后旧行的摘要自然对不上。
export const GATE_RESULT_VERSION = 1;
const GATE_RESULT_LINE = /^>\s*gate-result\s*[:：]\s*([^\s|]+)/i;

// 对去掉说明文案后的整行正文做 SHA-256，取前 16 位十六进制。
// 只用于辨识「这行是脚本按固定格式写的」：字段被手改后重算对不上。
// 没有仓库外密钥，不承诺防伪造——有写权限的人仍可重算摘要。
export function resultSignature(body) {
  return createHash("sha256")
    .update(`${GATE_RESULT_VERSION}\n${body}`, "utf8")
    .digest("hex")
    .slice(0, 16);
}

// 结果行里的批次号取清单自己的写法（`wave: R2` 或标题里的 `R2`），
// 免得 `--wave 2` 写成 `2` 之后下次比对不上。
export function resultWave(block, wave) {
  if (block?.wave) return block.wave;
  const tokens = String(block?.section ?? "")
    .split(/[^A-Za-z0-9]+/)
    .filter(Boolean);
  return (
    tokens.find((token) => waveTokenMatches(token, wave)) ??
    String(wave ?? "").toUpperCase()
  );
}

export function formatGateResult({
  wave,
  at,
  ran,
  total,
  ms,
  base,
  dirty,
  failed = 0,
  skipped = 0,
}) {
  const seconds = (Number(ms ?? 0) / 1000).toFixed(1);
  const dirtyTag = Number(dirty ?? 0) > 0 ? `+dirty(${dirty})` : "";
  // 通过时只写项数与耗时；未通过必须写清失败 / 跳过各几项，
  // 否则「执行了 3 项」看不出是跑完还是中途被挡下
  const parts = [
    Number(failed) > 0 ? `失败 ${failed}` : "",
    Number(skipped) > 0 ? `跳过 ${skipped}` : "",
  ].filter(Boolean);
  const status =
    parts.length === 0
      ? `通过 ${ran}/${total} 项`
      : `未通过 · ${parts.join(" · ")} · 执行 ${ran}/${total} 项`;
  const body =
    `${GATE_RESULT_PREFIX} ${wave} | ${at} | ${status} | ` +
    `${seconds}s | base=${base}${dirtyTag}`;
  return (
    `${body} | v=${GATE_RESULT_VERSION} sig=${resultSignature(body)}` +
    ` · ${GATE_RESULT_NOTE}`
  );
}

export function replaceGateResult(text, { wave, line }) {
  const source = String(text ?? "");
  const eol = source.includes("\r\n") ? "\r\n" : "\n";
  const lines = source.split(/\r?\n/);
  const hit = lines.findIndex((raw) => {
    const matched = GATE_RESULT_LINE.exec(raw.trim());
    return Boolean(matched && waveTokenMatches(matched[1], wave));
  });
  if (hit < 0) return { text: source, replaced: false, line: null };
  lines[hit] = line;
  return { text: lines.join(eol), replaced: true, line: hit + 1 };
}

// ---- 规范化：等价写法收敛、拒绝会改工作区的命令 ----

export function canonicalize(item, ctx = {}) {
  if (item.manual || item.runnable === false) return [item];
  const cmd = item.cmd.trim();
  const out = [];
  if (/^cargo fmt(?:\s+--all)?$/.test(cmd)) {
    // 与 npm run lint 同一口径：清单里写 fmt 表示「先修再验」，直接格式化；
    // 显式写 --check 的条目仍按只读校验执行。
    out.push({ ...item, cmd: "cargo fmt --all" });
  } else if (/^cargo test\s+--test\s+\w+$/.test(cmd)) {
    out.push({
      ...item,
      cmd: cmd.replace(/^cargo test/, "cargo test -p assistant-app"),
    });
  } else if (cmd === "npm test" || cmd === "npm run test") {
    out.push({ ...item, cmd: "vitest run" });
  } else {
    out.push({ ...item, cmd });
  }

  const packages = ctx.packages;
  return out.map((entry) => {
    const shaped = entry.kind
      ? entry
      : { ...entry, kind: inferKind(entry.cmd) };
    const mutation = mutationReason(shaped.cmd);
    if (mutation) {
      return { ...shaped, runnable: false, reason: mutation };
    }
    if (!packages) return shaped;
    for (const name of referencedPackages(shaped.cmd)) {
      if (packages.has(name)) continue;
      const guess = nearestName(name, [...packages]);
      return {
        ...shaped,
        runnable: false,
        reason: `未知包 ${name}${guess ? `（是否指 ${guess}）` : ""}`,
      };
    }
    return shaped;
  });
}

export function inferKind(cmd) {
  if (/^cargo fmt\b/.test(cmd)) return "cargo-fmt";
  if (/^cargo clippy\b/.test(cmd)) return "cargo-clippy";
  if (/^cargo test\b/.test(cmd)) return "cargo-test";
  if (/^cargo build\b/.test(cmd)) return "cargo-build";
  if (/^cargo check\b/.test(cmd)) return "cargo-check";
  // `npx vitest` 是清单里手写测试的常见写法，kind 认成 node 会让摘要与合并都失效
  if (/^(?:npx )?vitest\b|^npm (?:run )?test\b/.test(cmd)) return "vitest";
  if (/^npm run format:check\b|^prettier\b/.test(cmd)) return "format";
  if (/^eslint\b|^npm run lint\b/.test(cmd)) return "eslint";
  if (/^tsc\b|^npm run typecheck\b/.test(cmd)) return "typecheck";
  return "node";
}

export function referencedPackages(cmd) {
  const out = [];
  const pattern = /(?:-p|--package)\s+([\w-]+)/g;
  for (const match of cmd.matchAll(pattern)) out.push(match[1]);
  return out;
}

function nearestName(name, candidates) {
  let best = null;
  let bestScore = Infinity;
  for (const candidate of candidates) {
    const score = editDistance(name, candidate);
    if (score < bestScore) {
      best = candidate;
      bestScore = score;
    }
  }
  return bestScore <= Math.max(2, Math.floor(name.length / 4)) ? best : null;
}

function editDistance(a, b) {
  const rows = a.length + 1;
  const cols = b.length + 1;
  const table = Array.from({ length: rows }, (_, i) =>
    Array.from({ length: cols }, (_, j) => (i === 0 ? j : j === 0 ? i : 0)),
  );
  for (let i = 1; i < rows; i += 1) {
    for (let j = 1; j < cols; j += 1) {
      const cost = a[i - 1] === b[j - 1] ? 0 : 1;
      table[i][j] = Math.min(
        table[i - 1][j] + 1,
        table[i][j - 1] + 1,
        table[i - 1][j - 1] + cost,
      );
    }
  }
  return table[rows - 1][cols - 1];
}

// ---- 执行前护栏：spawn 之前最后一次确定性校验 ----
// 结构化块意味着写进清单的命令会被原样执行，所以不能只靠「写得像命令」放行。
// 这里只做固定规则的拒绝，不做意图猜测：命中即拒绝并给出原因，命令不会被执行。
// 门面 scripts/gate.mjs 与实现 scripts/gate/cli.mjs、scripts/gate/core.mjs
// 都算 gate 自身；只匹配门面会漏掉直接调实现的写法。
export const SELF_REFERENCE =
  /\bgate(?:-core)?\.mjs\b|\bscripts[/\\]gate[/\\](?:cli|core)\.mjs\b/;
const GUARD_RULES = [
  [/\brm\s+-[a-z]*[rf]|\brmdir\s+\/s|\bdel\s+\/|Remove-Item\b/i, "删除文件"],
  [
    /\bgit\s+(?:add|commit|push|merge|rebase|tag|stash|switch|reset|clean)\b/,
    "改动版本库状态",
  ],
  [/\b(?:npm|pnpm|yarn)\s+publish\b|\bcargo\s+publish\b/, "发布产物"],
  [/\b(?:npm|pnpm|yarn)\s+(?:install|i|ci|add|remove|uninstall)\b/, "改动依赖"],
  [
    /\bcargo\s+install\b|\brustup\s+(?:install|update|uninstall)\b/,
    "改动工具链",
  ],
  [/(?:^|\s)[0-9]?>>?(?!&)\s*\S/, "写文件（重定向）"],
  [/\b(?:chmod|chown|icacls|attrib)\b/i, "改动权限"],
];

// 命令只能在仓库内、且目录真实存在处执行；越界视为配置错误
function guardCwd(item, root) {
  const cwd = path.resolve(root, item.cwd ?? ".");
  if (cwd !== root && !cwd.startsWith(root + path.sep)) {
    return `cwd 越出仓库：${item.cwd}`;
  }
  return null;
}

export function guardCommand(item, ctx = {}) {
  const cmd = String(item.cmd ?? "").trim();
  if (!cmd) return { ok: false, reason: "命令为空" };
  // 自指涉：执行项里再调 gate 会把同一批条目重新跑一遍（含自己），直接拒绝
  if (SELF_REFERENCE.test(cmd)) {
    return {
      ok: false,
      reason: "自指涉：验收项不能再调用 gate 自身（会递归执行）",
    };
  }
  if (PLACEHOLDER.test(cmd)) return { ok: false, reason: "含未填占位参数" };
  // 引号不配对会让 shell 把后半截当成新参数，执行结果与清单写的意思不一致
  if ((cmd.match(/"/g) ?? []).length % 2 === 1) {
    return { ok: false, reason: "双引号不配对" };
  }
  for (const [pattern, reason] of GUARD_RULES) {
    if (pattern.test(cmd)) return { ok: false, reason };
  }
  if (ctx.root) {
    const cwdReason = guardCwd(item, ctx.root);
    if (cwdReason) return { ok: false, reason: cwdReason };
  }
  return { ok: true, reason: null };
}

// ---- 去冗余：同一件事不跑两遍，被删项必须显式回报 ----

// `cargo test -p <pkg>` 的包名单独取出来比对：用字符串前缀判断「同一个包」
// 会把 `assistant-app-extra` 的定向测试误判成 `assistant-app` 的子集而删掉。
function cargoTestPackage(cmd) {
  const match = /\bcargo test -p\s+(\S+)/.exec(String(cmd ?? "").trim());
  return match ? match[1] : null;
}

export function dedupe(items) {
  const drop = [];
  const kept = [];
  const hasContractCheck = items.some((item) =>
    /contract:(?:check|verify)/.test(item.cmd),
  );
  const hasClippy = items.some((item) => /\bcargo clippy\b/.test(item.cmd));
  // 只有真正的整包测试才覆盖更窄的 target 测试；--lib 不覆盖 integration test
  const wholeTests = items.filter(
    (item) =>
      /cargo test -p\s+/.test(item.cmd) && !/--test\s|--lib\b/.test(item.cmd),
  );
  const hasWholeVitest = items.some((item) => /^vitest run$/.test(item.cmd));

  for (const item of items) {
    if (hasContractCheck && /contract:gen/.test(item.cmd)) {
      drop.push({ ...item, dropped: "contract:check 内部已跑 gen" });
      continue;
    }
    if (
      hasClippy &&
      /\bcargo check\b/.test(item.cmd) &&
      !/--no-default-features|--features/.test(item.cmd)
    ) {
      drop.push({ ...item, dropped: "被 clippy 覆盖" });
      continue;
    }
    // 整包覆盖更窄的定向测试：包名必须完全相等（不能是前缀），cwd 也要一致，
    // 否则会把别的包 / 别的目录下的 `--test` 项一并删掉。
    const narrower = wholeTests.some(
      (whole) =>
        whole !== item &&
        /--test\s/.test(item.cmd) &&
        (item.cwd ?? ".") === (whole.cwd ?? ".") &&
        cargoTestPackage(item.cmd) === cargoTestPackage(whole.cmd),
    );
    if (narrower) {
      drop.push({ ...item, dropped: "被整包测试覆盖" });
      continue;
    }
    if (hasWholeVitest && /^vitest run\s+\S/.test(item.cmd)) {
      drop.push({ ...item, dropped: "被全量 vitest 覆盖" });
      continue;
    }
    if (
      kept.some((other) => other.cmd === item.cmd && other.cwd === item.cwd)
    ) {
      drop.push({ ...item, dropped: "重复命令" });
      continue;
    }
    kept.push(item);
  }
  return { kept, drop };
}

// ---- 合并执行：一条 cargo 调用带多个 --test ----
// 每次 cargo 启动有约 0.35s 固定开销（解析 workspace manifest、算 fingerprint、
// 抢 target 目录锁），而定向测试本体常在 0.00–0.30s。同包、同参数形态的 target
// 并进一条命令，省下的是 (n-1) 次启动开销；跨 target 的测试执行本身仍串行。
// 只认 `cargo test -p <pkg>` 后跟 `--lib` / `--test <name>` 的写法，其它开关
// （--features、--no-default-features、`--` 尾部参数）会改变整条命令语义，不合并。

export function parseCargoTestCmd(cmd) {
  const tokens = String(cmd ?? "")
    .trim()
    .split(/\s+/);
  if (tokens[0] !== "cargo" || tokens[1] !== "test") return null;
  if (tokens[2] !== "-p" || !tokens[3]) return null;
  const pkg = tokens[3];
  const targets = [];
  for (let index = 4; index < tokens.length; index += 1) {
    if (tokens[index] === "--lib") {
      targets.push("lib");
    } else if (tokens[index] === "--test" && tokens[index + 1]) {
      targets.push(tokens[index + 1]);
      index += 1;
    } else {
      return null;
    }
  }
  if (targets.length === 0) return null;
  return { pkg, targets };
}

function cargoMergeKey(item, parsed) {
  return `${item.cwd ?? ""}\u0000${parsed.pkg}`;
}

// 返回「执行单元」：单项就是一条命令；合并后一条命令带多个成员。
// 合并后的单元保留在原位置（首个成员的位置），成员顺序与清单/计划顺序一致。
export function mergeCargoTestRuns(items) {
  const groups = new Map();
  for (const item of items) {
    const parsed =
      item.kind === "cargo-test" && !item.manual && item.runnable !== false
        ? parseCargoTestCmd(item.cmd)
        : null;
    if (!parsed) continue;
    const key = cargoMergeKey(item, parsed);
    const group = groups.get(key) ?? {
      pkg: parsed.pkg,
      cwd: item.cwd,
      members: [],
      targets: [],
    };
    group.members.push(item);
    for (const target of parsed.targets) {
      if (!group.targets.includes(target)) group.targets.push(target);
    }
    groups.set(key, group);
  }

  const emitted = new Set();
  const units = [];
  for (const item of items) {
    const parsed =
      item.kind === "cargo-test" && !item.manual && item.runnable !== false
        ? parseCargoTestCmd(item.cmd)
        : null;
    if (!parsed) {
      units.push({
        cmd: item.cmd,
        cwd: item.cwd,
        kind: item.kind,
        members: [item],
        merged: false,
      });
      continue;
    }
    const key = cargoMergeKey(item, parsed);
    if (emitted.has(key)) continue;
    emitted.add(key);
    const group = groups.get(key);
    if (group.members.length === 1) {
      units.push({
        cmd: item.cmd,
        cwd: item.cwd,
        kind: item.kind,
        members: group.members,
        merged: false,
      });
      continue;
    }
    const cmd =
      `cargo test -p ${group.pkg}` +
      group.targets
        .map((target) => (target === "lib" ? " --lib" : ` --test ${target}`))
        .join("") +
      // 默认 fail-fast 会让后面的 target 直接跳过，合并时必须全跑才能逐项归因
      " --no-fail-fast";
    units.push({
      cmd,
      cwd: group.cwd,
      kind: "cargo-test",
      members: group.members,
      merged: true,
    });
  }
  return units;
}

// ---- 合并执行：一条 vitest 调用带多个文件 ----
// 每次 vitest 启动要加载 node、解析 vite 配置、建模块图，约 0.3–1s 固定开销；
// 文件之间本来就由 vitest 自己并行调度，并成一条不改变判据。
// 只认 `vitest run <文件...>` / `npx vitest run <文件...>`：裸 `vitest run` 是
// 整包（由 dedupe 覆盖更窄项），带开关的（`-t`、`--reporter`）会改变语义，不合并。

export function parseVitestCmd(cmd) {
  const tokens = String(cmd ?? "")
    .trim()
    .split(/\s+/);
  const offset = tokens[0] === "npx" ? 1 : 0;
  if (tokens[offset] !== "vitest" || tokens[offset + 1] !== "run") return null;
  const files = tokens.slice(offset + 2);
  if (files.length === 0) return null;
  if (files.some((file) => file.startsWith("-"))) return null;
  return { prefix: offset === 1 ? "npx vitest" : "vitest", files };
}

// 入参是 cargo 合并后的执行单元：只把「单成员、kind=vitest」的单元再并一次，
// 与 cargo 合并互不干扰，两者串起来就是最终的执行单元列表。
export function mergeVitestUnits(units) {
  const mergeable = (unit) => {
    const item = unit.members?.[0];
    if (unit.merged || !item || unit.members.length !== 1) return null;
    if (item.kind !== "vitest" || item.manual || item.runnable === false) {
      return null;
    }
    return parseVitestCmd(item.cmd);
  };

  const groups = new Map();
  for (const unit of units) {
    const parsed = mergeable(unit);
    if (!parsed) continue;
    const item = unit.members[0];
    const key = unit.cwd ?? item.cwd ?? "";
    const group = groups.get(key) ?? {
      cwd: unit.cwd ?? item.cwd,
      prefix: parsed.prefix,
      units: [],
      files: [],
    };
    group.units.push(unit);
    for (const file of parsed.files) {
      if (!group.files.includes(file)) group.files.push(file);
    }
    groups.set(key, group);
  }

  const emitted = new Set();
  const out = [];
  for (const unit of units) {
    const parsed = mergeable(unit);
    if (!parsed) {
      out.push(unit);
      continue;
    }
    const item = unit.members[0];
    const key = unit.cwd ?? item.cwd ?? "";
    if (emitted.has(key)) continue;
    emitted.add(key);
    const group = groups.get(key);
    if (group.units.length === 1) {
      out.push(unit);
      continue;
    }
    out.push({
      cmd: `${group.prefix} run ${group.files.join(" ")}`,
      cwd: group.cwd,
      kind: "vitest",
      members: group.units.flatMap((entry) => entry.members),
      merged: true,
    });
  }
  return out;
}

// ---- 车道划分：cargo 独占一条链，其余与之并发 ----
// cargo 的测试二进制严格串行，两个 cargo 进程还会抢 target 目录锁
// （实测 1.84s → 1.74s，几乎零重叠），所以 cargo 调用必须排在同一条链上；
// vitest / node / eslint 不碰 target 目录，可以和这条链同时跑。
// 间接 cargo（npm script 里套 cargo）也归 cargo 车道，否则两个进程抢锁更慢。
const NPM_RUN = /^npm (?:run(?:-script)? )([\w:.-]+)/;

export function npmScriptName(cmd) {
  const match = NPM_RUN.exec(String(cmd ?? "").trim());
  return match ? match[1] : null;
}

// npm script 可以套 npm script（contract:gen → contract:gen:vault → cargo test），
// 所以顺着 script 表递归查；深度与环都设上限，异常数据不会把这里拖死。
export function scriptReachesCargo(name, scripts, depth = 0, seen = new Set()) {
  if (!name || depth > 4 || seen.has(name)) return false;
  const body = scripts?.[name];
  if (typeof body !== "string") return false;
  if (/\bcargo\b/.test(body)) return true;
  seen.add(name);
  for (const match of body.matchAll(/npm (?:run(?:-script)? )?([\w:.-]+)/g)) {
    if (scriptReachesCargo(match[1], scripts, depth + 1, seen)) return true;
  }
  return false;
}

export function unitLane(unit, scripts = {}) {
  if (String(unit.kind ?? "").startsWith("cargo-")) return "cargo";
  if (/\bcargo\b/.test(String(unit.cmd ?? ""))) return "cargo";
  return scriptReachesCargo(npmScriptName(unit.cmd), scripts)
    ? "cargo"
    : "other";
}

// ---- 会改写源码的项：必须独占执行，不能和编译 / 用例并发 ----
// 修复类命令（eslint --fix / prettier --write / cargo fmt）是写文件而不是只读校验。
// 若与 cargo / vitest 并发，对方可能读到写了一半的文件，门禁结果就会偶发飘。
// 这里只认确定会写源码的写法，`--check` 一律不算。
function writesSourceCmd(cmd) {
  const text = String(cmd ?? "").trim();
  if (/\beslint\b/.test(text) && /\s--fix\b/.test(text)) return true;
  if (/\bprettier\b/.test(text) && /\s--write\b/.test(text)) return true;
  if (/^cargo fmt\b/.test(text) && !/\s--check\b/.test(text)) return true;
  return false;
}

// 直接命令或一层 npm script 体都要看：`npm run lint:fix` 自身不写，脚本体才写。
export function writesSource(item, scripts = {}) {
  const cmd = String(item?.cmd ?? "").trim();
  if (writesSourceCmd(cmd)) return true;
  const body = scripts?.[npmScriptName(cmd)];
  return typeof body === "string" && writesSourceCmd(body);
}

// 车道内保持计划顺序：并发只改变「两条链之间的相对时序」，链内仍是一条一条跑，
// 失败归因、耗时学习都不受影响。
export function splitLanes(units, scripts = {}) {
  const cargo = [];
  const other = [];
  for (const unit of units) {
    (unitLane(unit, scripts) === "cargo" ? cargo : other).push(unit);
  }
  return { cargo, other };
}

// ---- 合并执行的结果归因：按 `Running ...` 分段拆回每个成员 ----
// cargo 跨 target 从不并行，输出也严格是「Running → 用例 → test result」交替，
// 所以按段切分就能还原每项通过与否；整段失败（编译错误）时没有 Running 行，
// 此时全部成员按失败上报，避免把编译失败误判成「没跑」。

// `Running ...` 与 `Doc-tests ...` 都是测试段的分界：文档测试不属于任何成员，
// 但它自己也有 test result 行，混进上一段会把该成员的耗时算多。
const CARGO_RUNNING = /^\s*(?:Running|Doc-tests) (.*)$/;

function cargoSectionTarget(desc, line) {
  if (/^\s*Doc-tests\s/.test(line)) return null;
  const text = desc.trim();
  // `unittests src\lib.rs (target\debug\deps\...)` 就是 --lib 那个 target
  if (/^unittests\s/i.test(text)) return "lib";
  const match = /^tests[\\/]([^\s\\/]+)\.rs\b/.exec(text);
  return match ? match[1] : null;
}

// 括号里的可执行文件名就是 target 名 + `-<hash>`，target 被 [[test]] 改名时
// 文件名不变，所以按它兜底匹配比只认路径更稳。
function cargoSectionBin(desc) {
  const match = /\(([^)]+)\)\s*$/.exec(desc.trim());
  if (!match) return null;
  const file = match[1].split(/[\\/]/).pop() ?? "";
  return file.replace(/\.exe$/i, "").replace(/-[0-9a-f]{8,16}$/i, "") || null;
}

export function parseCargoTestSections(text) {
  const sections = [];
  let current = null;
  for (const line of stripAnsi(text).split(/\r?\n/)) {
    const running = CARGO_RUNNING.exec(line);
    if (running) {
      current = {
        target: cargoSectionTarget(running[1], line),
        bin: cargoSectionBin(running[1]),
        lines: [],
      };
      sections.push(current);
      continue;
    }
    if (current) current.lines.push(line);
  }
  return sections.map((section) => ({
    target: section.target,
    bin: section.bin,
    text: section.lines.join("\n"),
  }));
}

function memberTargets(item) {
  return parseCargoTestCmd(item?.cmd)?.targets ?? [];
}

function finishedMs(text) {
  let total = 0;
  for (const match of text.matchAll(/finished in (\d+\.\d+)s/g)) {
    total += Number(match[1]) * 1000;
  }
  return total;
}

// 把一次合并执行的结果拆成「每个成员一条结果」，形状与单项执行完全一致：
// 下游的失败计数、错误落盘、耗时学习都不必感知合并。
// 耗时按「自身 test result 的 finished in + 启动开销均摊」估算，
// 让耗时清单里的每项之和仍与合并后的墙钟时间同量级。
function splitMergedCargoRun(unit, run) {
  const members = unit.members ?? [];
  if (members.length <= 1) {
    return [
      {
        item: members[0],
        ok: run.ok,
        code: run.code,
        out: run.out,
        ms: run.ms,
      },
    ];
  }
  const sections = parseCargoTestSections(run.out);
  const findSection = (target) =>
    sections.find((section) => section.target === target) ??
    sections.find(
      (section) =>
        section.bin === target || section.bin?.startsWith(`${target}-`),
    ) ??
    null;
  const own = members.map((item) => {
    const targets = memberTargets(item);
    const found = targets.map(findSection).filter(Boolean);
    return targets.length > 0 && found.length === targets.length
      ? found.reduce((sum, section) => sum + finishedMs(section.text), 0)
      : null;
  });
  const measured = own.filter((ms) => ms !== null);
  const overhead = Math.max(
    0,
    run.ms - measured.reduce((sum, ms) => sum + ms, 0),
  );
  const share = Math.round(overhead / Math.max(1, measured.length));

  return members.map((item, index) => {
    const targets = memberTargets(item);
    const found = targets.map(findSection).filter(Boolean);
    if (targets.length === 0 || found.length !== targets.length) {
      const missing =
        targets.filter((target) => !findSection(target)).join("、") || "?";
      return {
        item,
        ok: false,
        code: run.code || 1,
        out:
          `${run.out}\n` +
          `[gate] 合并执行未在输出中找到 ${missing} 的测试段，整段输出见上`,
        ms: Math.max(1, share),
      };
    }
    const ok = found.every(
      (section) =>
        /test result: ok\./.test(section.text) &&
        !/test result: FAILED/.test(section.text),
    );
    return {
      item,
      ok,
      code: ok ? 0 : run.code || 1,
      out: found.map((section) => section.text).join("\n"),
      ms: Math.max(1, (own[index] ?? 0) + share),
    };
  });
}

// vitest 的默认 reporter 对每个测试文件打一行：` ✓ <路径> (14 tests) 5ms`，
// 失败时括号里带 `| N failed`。按这一行归因即可，不必解析失败详情。
// 行首那个符号在不同 reporter 下会变（✓ / ❯ / ×），所以只认「非单词字符 + 空白」，
// 再靠 .test./.spec. 后缀确认是文件行，避免把用例明细行当成文件行。
const VITEST_FILE_LINE =
  /^\s*\W\s+(\S.*?)\s+\(([^)]*)\)(?:\s+(\d+(?:\.\d+)?)(ms|s))?\s*$/;

export function parseVitestSections(text) {
  const sections = [];
  for (const line of stripAnsi(text).split(/\r?\n/)) {
    const match = VITEST_FILE_LINE.exec(line);
    if (!match) continue;
    const file = match[1].trim();
    if (!/\.(?:test|spec)\.[cm]?[jt]sx?$/.test(file)) continue;
    const amount = Number(match[3]);
    const ms = Number.isFinite(amount)
      ? Math.round(match[4] === "s" ? amount * 1000 : amount)
      : 0;
    sections.push({ path: file, detail: match[2], ms });
  }
  return sections;
}

function splitMergedVitestRun(unit, run) {
  const members = unit.members ?? [];
  if (members.length <= 1) {
    return [
      {
        item: members[0],
        ok: run.ok,
        code: run.code,
        out: run.out,
        ms: run.ms,
      },
    ];
  }
  const sections = parseVitestSections(run.out);
  // 成员可能写的是目录（`src/features/orchestration/`），输出里是具体文件路径
  const findSection = (file) => {
    const want = file.replace(/\/+$/, "");
    return (
      sections.find(
        (section) =>
          section.path === want || section.path.startsWith(`${want}/`),
      ) ?? null
    );
  };
  // 输出格式变了（换了 reporter）时不能把跑绿的结果误判成失败：
  // 只要整条命令退出 0 且一个文件行都没解析到，就按成员全体通过、耗时均摊
  if (run.ok && sections.length === 0) {
    const share = Math.round(run.ms / members.length);
    return members.map((item) => ({
      item,
      ok: true,
      code: 0,
      out: run.out,
      ms: Math.max(1, share),
    }));
  }

  const own = members.map((item) => {
    const files = parseVitestCmd(item.cmd)?.files ?? [];
    const found = files.map(findSection).filter(Boolean);
    return files.length > 0 && found.length === files.length
      ? found.reduce((sum, section) => sum + section.ms, 0)
      : null;
  });
  const measured = own.filter((ms) => ms !== null);
  const overhead = Math.max(
    0,
    run.ms - measured.reduce((sum, ms) => sum + ms, 0),
  );
  const share = Math.round(overhead / Math.max(1, measured.length));

  return members.map((item, index) => {
    const files = parseVitestCmd(item.cmd)?.files ?? [];
    const found = files.map(findSection).filter(Boolean);
    if (files.length === 0 || found.length !== files.length) {
      const missing =
        files.filter((file) => !findSection(file)).join("、") || "?";
      return {
        item,
        ok: false,
        code: run.code || 1,
        out:
          `${run.out}\n` +
          `[gate] 合并执行未在输出中找到 ${missing} 的用例段，整段输出见上`,
        ms: Math.max(1, share),
      };
    }
    const ok = found.every((section) => !/\bfailed\b/.test(section.detail));
    return {
      item,
      ok,
      code: ok ? 0 : run.code || 1,
      // 失败的诊断信息（断言、堆栈）在文件行之外，整段交出去让 extractFailures 过滤
      out: ok
        ? found
            .map((section) => `${section.path} (${section.detail})`)
            .join("\n")
        : run.out,
      ms: Math.max(1, (own[index] ?? 0) + share),
    };
  });
}

export function splitMergedRun(unit, run) {
  return unit.kind === "vitest"
    ? splitMergedVitestRun(unit, run)
    : splitMergedCargoRun(unit, run);
}

// ---- diff 信号：一行改动可能破坏哪个既有不变量 ----

const SIGNALS = [
  {
    id: "dto",
    gates: ["contract"],
    re: /#\[ts\(export|struct\s+\w+Dto\b/,
    scope: (file) => file.endsWith(".rs"),
  },
  {
    id: "wire",
    gates: ["protocol-roundtrip"],
    re: /#\[serde\(.*?(?:rename|rename_all|default)/,
    scope: (file) => file.endsWith(".rs"),
    // 该门只跑 assistant-protocol 自己的 DTO 往返，别的 crate 改 serde 与它无关
    pkg: "assistant-protocol",
  },
  {
    id: "command",
    gates: ["command-contract"],
    re: /#\[tauri::command\]|generate_handler!\[/,
    scope: (file) => file.endsWith(".rs"),
  },
  {
    id: "cfg",
    gates: ["assembly"],
    re: /#\[cfg\(.*feature\s*=/,
    scope: (file) => file.startsWith("src-tauri/src/"),
  },
  {
    id: "shed",
    gates: ["feature-shed"],
    re: /^\s*dep:[a-z-]|^\[features\]/,
    scope: (file) => file.endsWith("Cargo.toml"),
  },
  {
    id: "foreign",
    gates: ["no-internal-deps"],
    re: /assistant_[a-z]/,
    scope: (file) => file.startsWith("src-tauri/crates/assistant-protocol/"),
  },
  {
    // 与 scripts/check-error-swallow.mjs 的 RS_PATTERN 对齐：只有 `let _ =`
    // 的右侧落在 IO/持久化落点才算吞没，`let _ = sender.send(..)` 属于正常丢弃
    id: "swallow-rs",
    gates: ["error-swallow"],
    re: /\blet\s*_\s*=\s*[^;]*(?:\bfs::write|\bwrite\(|\bwrite_all\(|\.clear\(|with_conn)/,
    scope: (file) => file.endsWith(".rs"),
  },
  {
    // 与 TS_PATTERNS 对齐：只认「空 catch 回调」和「catch 返回 null」
    id: "swallow-ts",
    gates: ["error-swallow"],
    re: /\.catch\(\s*\(\s*\)\s*=>\s*\{\s*\}\s*\)|\.catch\(\s*\(\s*\)\s*=>\s*null\s*(?:,?\s*\))/,
    scope: (file) => /\.(?:ts|tsx)$/.test(file),
  },
  {
    id: "sql",
    gates: ["cmd-thin"],
    re: /\b(?:INSERT\s+INTO|UPDATE\s+\w+\s+SET|DELETE\s+FROM|SELECT\s+\w+\s+FROM)\b/i,
    scope: (file) => file.startsWith("src-tauri/src/"),
  },
  {
    id: "i18n",
    gates: ["i18n-parity"],
    re: /\bt!\s*\(\s*"/,
    scope: (file) => file.endsWith(".rs"),
  },
  {
    id: "api",
    gates: ["reverse-compile"],
    re: /^pub\s+(?:fn|struct|enum|trait)\s/,
    scope: (file) => file.endsWith(".rs"),
  },
];

export function classifyDiff(changes, ctx = {}) {
  const hit = new Map();
  for (const change of changes) {
    for (const signal of SIGNALS) {
      if (signal.scope && !signal.scope(change.file)) continue;
      if (signal.pkg) {
        const pkg = ctx.packageOf
          ? ctx.packageOf(change.file)
          : change.file.startsWith(`src-tauri/crates/${signal.pkg}/`)
            ? signal.pkg
            : null;
        if (pkg !== signal.pkg) continue;
      }
      if (!signal.re.test(change.text)) continue;
      if (signal.id === "api" && !hasDependents(change.file, ctx)) continue;
      for (const gate of signal.gates) {
        if (hit.has(gate)) continue;
        hit.set(gate, {
          signal: signal.id,
          file: change.file,
          text: matchedLine(signal.re, change.text),
        });
      }
    }
  }
  return hit;
}

// 命中的是「哪一行」而不是「整个文件的开头」，--json 才能直接定位触发点
function matchedLine(re, text) {
  const single = new RegExp(re.source, re.flags.replace(/g/g, ""));
  const line = text.split("\n").find((part) => single.test(part));
  return (line ?? "").trim().slice(0, 80);
}

function hasDependents(file, ctx) {
  if (!ctx.packageOf || !ctx.dependents) return false;
  const pkg = ctx.packageOf(file);
  return Boolean(pkg && ctx.dependents.get(pkg)?.size);
}

// ---- 结构图：文件归属、反向依赖闭包 ----

export function packageDirs(metadata, root) {
  return metadata.packages
    .map((pkg) => ({
      name: pkg.name,
      dir: path
        .relative(root, path.dirname(pkg.manifest_path))
        .split(path.sep)
        .join("/"),
    }))
    .sort((a, b) => b.dir.length - a.dir.length);
}

export function ownerOf(file, dirs) {
  const hit = dirs.find(
    (entry) =>
      entry.dir === "" ||
      file === entry.dir ||
      file.startsWith(`${entry.dir}/`),
  );
  return hit ? hit.name : null;
}

export function ownedPackages(files, dirs) {
  const set = new Set();
  for (const file of files) {
    const name = ownerOf(file, dirs);
    if (name) set.add(name);
  }
  return set;
}

export function reverseEdges(metadata) {
  const names = new Map(metadata.packages.map((pkg) => [pkg.id, pkg.name]));
  const edges = new Map();
  for (const node of metadata.resolve?.nodes ?? []) {
    for (const dep of node.deps) {
      for (const kind of dep.dep_kinds) {
        if (kind.kind !== null && kind.kind !== "dev") continue;
        const from = names.get(node.id);
        const to = names.get(dep.pkg);
        if (!from || !to || from === to) continue;
        if (!edges.has(to)) edges.set(to, new Set());
        edges.get(to).add(from);
      }
    }
  }
  return edges;
}

export function reverseClosure(edges, seeds) {
  const out = new Set(seeds);
  const stack = [...seeds];
  while (stack.length) {
    const current = stack.pop();
    for (const up of edges.get(current) ?? []) {
      if (out.has(up)) continue;
      out.add(up);
      stack.push(up);
    }
  }
  return out;
}

// ---- 失效放大：决定时长的是编译失效范围，不是 diff 行数 ----

export function invalidation(files) {
  const result = {
    workspaceWide: false,
    features: false,
    manifests: new Set(),
    buildRs: new Set(),
  };
  for (const file of files) {
    if (file === "src-tauri/Cargo.toml") {
      result.workspaceWide = true;
      result.features = true;
      result.manifests.add("assistant-app");
    } else if (/^src-tauri\/crates\/[^/]+\/Cargo\.toml$/.test(file)) {
      result.manifests.add(file.split("/")[2]);
    } else if (file === "src-tauri/.cargo/config.toml") {
      result.workspaceWide = true;
    } else if (file.endsWith("/build.rs")) {
      result.buildRs.add(file.split("/").slice(0, 3).join("/"));
    }
  }
  return result;
}

export function affectedPackages(files, dirs, edges, inv) {
  const seeds = new Set(ownedPackages(files, dirs));
  for (const name of inv?.manifests ?? []) seeds.add(name);
  for (const dir of inv?.buildRs ?? []) {
    const name = ownerOf(dir, dirs);
    if (name) seeds.add(name);
  }
  return reverseClosure(edges, seeds);
}

// ---- 验收探针目录：只指向仓库已有命令，不新增独立规则 ----

export const GATE_CATALOG = {
  contract: {
    label: "契约生成物",
    cmd: "npm run contract:check",
    cwd: ".",
    kind: "node",
    base: 50,
  },
  "protocol-roundtrip": {
    label: "协议往返",
    cmd: "cargo test -p assistant-protocol --test protocol_bindings",
    cwd: "src-tauri",
    kind: "cargo-test",
  },
  "command-contract": {
    label: "命令契约",
    cmd: "npm run contract:gen:commands",
    cwd: ".",
    kind: "cargo-test",
  },
  assembly: {
    label: "特性装配",
    cmd: "cargo check -p assistant-app --no-default-features",
    cwd: "src-tauri",
    kind: "cargo-check",
  },
  "feature-shed": {
    label: "关闭态依赖",
    cmd: "node scripts/assert-feature-shed.mjs",
    cwd: ".",
    kind: "node",
    base: 8,
  },
  "no-internal-deps": {
    label: "协议无内部依赖",
    cmd: "cargo test -p assistant-protocol --test no_internal_deps",
    cwd: "src-tauri",
    kind: "cargo-test",
  },
  "error-swallow": {
    label: "错误吞没",
    cmd: "node scripts/check-error-swallow.mjs",
    cwd: ".",
    kind: "node",
  },
  "cmd-thin": {
    label: "命令层薄",
    cmd: "node scripts/check-cmd-thin.mjs",
    cwd: ".",
    kind: "node",
  },
  "i18n-parity": {
    label: "文案对齐",
    cmd: "node scripts/check-i18n.mjs --only rust",
    cwd: ".",
    kind: "node",
  },
  "reverse-compile": {
    label: "反向编译",
    cmd: null,
    cwd: "src-tauri",
    kind: "cargo-check",
  },
};

export function gateItems(hit, ctx = {}) {
  const items = [];
  for (const [gate, info] of hit) {
    const def = GATE_CATALOG[gate];
    if (!def) continue;
    const cmd =
      gate === "reverse-compile" ? reverseCompileCmd(ctx.affected) : def.cmd;
    if (!cmd) continue;
    items.push({
      id: gate,
      source: "probe",
      label: def.label,
      cmd,
      cwd: def.cwd,
      kind: def.kind,
      base: def.base,
      covers: [gate],
      signal: info.signal,
      file: info.file,
    });
  }
  return items;
}

function reverseCompileCmd(affected) {
  const targets = [...(affected ?? [])].filter(
    (name) => name !== "assistant-app",
  );
  if (targets.length === 0) return null;
  return `cargo check ${targets.map((name) => `-p ${name}`).join(" ")}`;
}

// ---- 成本估算：看编译失效范围，不看 diff 行数 ----

const KIND_BASE = {
  node: 5,
  format: 10,
  eslint: 30,
  typecheck: 35,
  vitest: 25,
  "cargo-fmt": 8,
  "cargo-check": 45,
  "cargo-clippy": 90,
  "cargo-test": 70,
  "cargo-build": 260,
};

// 增量缓存下的基线：首次冷编译才用 KIND_BASE，日常改动是「重编一个 crate」，
// 量级是秒而不是分钟，用冷编译基线会让首跑只敢选极少数项。
const KIND_WARM = {
  "cargo-fmt": 8,
  "cargo-check": 8,
  "cargo-clippy": 25,
  "cargo-test": 12,
  "cargo-build": 20,
};

const COMPILE_KINDS = new Set([
  "cargo-fmt",
  "cargo-check",
  "cargo-clippy",
  "cargo-test",
  "cargo-build",
]);

export function countChangedLines(changes) {
  return changes.reduce(
    (sum, change) => sum + (change.text ? change.text.split("\n").length : 0),
    0,
  );
}

export function compileFactor(ctx = {}) {
  const inv = ctx.invalidation;
  if (inv?.workspaceWide) return 3;
  if (inv?.features) return 2;
  const affected = ctx.affected?.size ?? 0;
  const total = ctx.totalPackages ?? 0;
  if (affected > 0 && total > 0) {
    return Math.min(2.5, 1 + (2 * affected) / total);
  }
  return 0.35;
}

// 增量缓存下只有「整 workspace / 特性开关失效」才需要大面积重编，
// 其余只是重编改动的那几个 crate，系数停在 1 附近
function warmFactor(ctx = {}) {
  const inv = ctx.invalidation;
  if (inv?.workspaceWide) return 2.5;
  if (inv?.features) return 2;
  return 1;
}

function costFactor(ctx = {}) {
  return ctx.cold === true ? compileFactor(ctx) : warmFactor(ctx);
}

function baseCost(item, cold) {
  if (Number.isFinite(item.base)) return item.base;
  const table = COMPILE_KINDS.has(item.kind) && !cold ? KIND_WARM : KIND_BASE;
  return table[item.kind] ?? KIND_BASE[item.kind] ?? 10;
}

function basisLabel(ctx = {}) {
  const head = ctx.cold === true ? "冷编译" : "增量缓存";
  const inv = ctx.invalidation;
  if (inv?.workspaceWide) return `${head}·全 workspace 失效`;
  if (inv?.features) return `${head}·特性开关失效`;
  if (ctx.cold === true && (ctx.affected?.size ?? 0) > 0) {
    return `${head}·受影响包重编`;
  }
  return head;
}

export function estimateCost(item, ctx = {}) {
  const cold = ctx.cold === true;
  const base = baseCost(item, cold);
  let cost = base;
  let basis = "固定开销";
  if (COMPILE_KINDS.has(item.kind)) {
    cost = base * costFactor(ctx);
    basis = basisLabel(ctx);
  }
  if (item.kind === "vitest") {
    cost += Math.min(15, countChangedLines(ctx.changes ?? []) / 200);
    basis = "前端用例";
  }
  // 精确到 target 的测试只编一个测试产物，比整包/整 workspace 便宜
  if (item.kind === "cargo-test" && /--lib\b/.test(item.cmd ?? "")) {
    cost *= 0.6;
    basis = `${basis}·单 crate lib`;
  } else if (
    item.kind === "cargo-test" &&
    /--test\s+\w+/.test(item.cmd ?? "")
  ) {
    cost *= 0.7;
    basis = `${basis}·单个测试目标`;
  }
  return { ...item, cost: Math.round(cost), costBasis: basis };
}

export function estimateAll(items, ctx = {}) {
  return items.map((item) => estimateCost(item, ctx));
}

export function summarize(items) {
  const runnable = items.filter((item) => item.runnable !== false);
  const total = runnable.reduce((sum, item) => sum + (item.cost ?? 0), 0);
  const longest = runnable.reduce(
    (max, item) => Math.max(max, item.cost ?? 0),
    0,
  );
  return { total, longest, count: runnable.length };
}

export function tierOf(seconds) {
  if (seconds <= 60) return "fast";
  if (seconds <= 300) return "medium";
  return "slow";
}

// ---- 实测耗时学习：一份清单 + 简单 EMA ----
// 公式估不准（首次冷编译、共享编译都会偏），所以把每次实测的毫秒数记进清单，
// 下次直接用实测值。为了「少动清单」：单次变化不到阈值就不落盘，一次运行只写一次。

export const TIMING_ALPHA = 0.3;
export const TIMING_WRITE_THRESHOLD = 0.05;
// 亚秒级命令的相对抖动很大，只按百分比判定会每次都写盘，所以再要一个绝对下限
export const TIMING_WRITE_MIN_MS = 1000;
const TIMING_MAX_ENTRIES = 200;

export function timingKey(item) {
  return item.id ?? item.cmd ?? null;
}

export function loadTimings(text) {
  if (!text) return {};
  let raw;
  try {
    raw = JSON.parse(text);
  } catch {
    return {};
  }
  if (!raw || typeof raw !== "object") return {};
  const out = {};
  for (const [key, entry] of Object.entries(raw)) {
    const ms = Number(entry?.ms);
    if (!Number.isFinite(ms) || ms <= 0) continue;
    const samples = Number(entry.samples);
    out[key] = {
      ms: Math.round(ms),
      samples:
        Number.isFinite(samples) && samples > 0 ? Math.round(samples) : 1,
      updatedAt: typeof entry.updatedAt === "string" ? entry.updatedAt : null,
    };
  }
  return out;
}

export function learnTiming(prev, measuredMs, now = null) {
  const ms = Math.round(Number(measuredMs));
  if (!Number.isFinite(ms) || ms <= 0) return prev ?? null;
  const stamp = now ?? new Date().toISOString();
  if (!prev) return { ms, samples: 1, updatedAt: stamp };
  // 早期样本权重高，之后稳定在 0.3：单次冷编译不会立刻把估计带偏
  const alpha = Math.max(TIMING_ALPHA, 1 / (prev.samples + 1));
  return {
    ms: Math.round(alpha * ms + (1 - alpha) * prev.ms),
    samples: prev.samples + 1,
    updatedAt: stamp,
  };
}

export function pruneTimings(timings) {
  const entries = Object.entries(timings);
  if (entries.length <= TIMING_MAX_ENTRIES) return timings;
  const kept = entries
    .sort((a, b) =>
      String(b[1].updatedAt ?? "").localeCompare(String(a[1].updatedAt ?? "")),
    )
    .slice(0, TIMING_MAX_ENTRIES);
  return Object.fromEntries(kept);
}

export function learnTimings(timings, results, now = null) {
  const next = { ...timings };
  for (const result of results ?? []) {
    const key = timingKey(result.item ?? {});
    if (!key || !Number.isFinite(result.ms) || result.ms <= 0) continue;
    next[key] = learnTiming(timings[key], result.ms, now);
  }
  return pruneTimings(next);
}

export function applyTimings(items, timings = {}) {
  return items.map((item) => {
    const key = timingKey(item);
    const entry = key ? timings[key] : null;
    if (!entry || !Number.isFinite(entry.ms) || entry.ms <= 0) return item;
    return {
      ...item,
      cost: Math.max(1, Math.round(entry.ms / 1000)),
      costBasis: `实测 ${entry.samples} 次`,
      measured: true,
    };
  });
}

// 新增键算变化；老键只有相对变化超过阈值才算，避免每跑一次都改清单
export function timingDelta(prev, next) {
  const changed = [];
  for (const key of new Set([...Object.keys(prev), ...Object.keys(next)])) {
    const before = prev[key]?.ms ?? null;
    const after = next[key]?.ms ?? null;
    if (before === null || after === null) {
      if (before !== after) changed.push(key);
      continue;
    }
    const shift = Math.abs(after - before);
    if (
      shift >= TIMING_WRITE_MIN_MS &&
      shift / Math.max(1, before) >= TIMING_WRITE_THRESHOLD
    ) {
      changed.push(key);
    }
  }
  return changed;
}

export function shouldPersistTimings(prev, next) {
  if (Object.keys(next).length === 0) return false;
  if (Object.keys(next).some((key) => !prev[key])) return true;
  return timingDelta(prev, next).length > 0;
}

// ---- 预算选择：先跑覆盖面/成本比高的，装不下就推迟 ----

function coveredGates(items) {
  const set = new Set();
  for (const item of items) {
    for (const gate of item.covers ?? []) set.add(gate);
  }
  return set;
}

// 每项「值多少」：门探针用覆盖的门数，测试用触发它的改动文件数。
// 之前测试项的 covers 为空被当成 1，同价项的密度完全相等，
// 于是预算选择退化成「按插入顺序切一刀」，无法解释为什么跑 A 不跑 B。
function itemValue(item) {
  if (item.covers?.length) return item.covers.length * 3;
  if (item.weight) return item.weight;
  if (item.source === "external") return 3;
  return 1;
}

function density(item) {
  return itemValue(item) / Math.max(1, item.cost ?? 1);
}

export function isExactEvidence(item) {
  return item.evidence === "exact";
}

export function selectByBudget(items, budget) {
  const runnable = items.filter((item) => item.runnable !== false);
  const blocked = items.filter((item) => item.runnable === false);
  const byDensity = [...runnable].sort(
    (a, b) =>
      density(b) - density(a) ||
      (a.cost ?? 0) - (b.cost ?? 0) ||
      String(a.id).localeCompare(String(b.id)),
  );
  // 两段式：定向证据（--test target / 同名测试）是「本次改动的直接证据」，
  // 先全进；预算剩余再按密度填广谱项（--lib / 全量 vitest）。
  // 只按密度排序会让「10 文件/126s 的广谱单测」压过「2 文件/147s 的定向集成测试」，
  // 于是 180s 预算验证的是相邻的通用单测，而不是本次改动。
  const exact = byDensity.filter(isExactEvidence);
  const broad = byDensity.filter((item) => !isExactEvidence(item));
  const ranked = [...exact, ...broad];
  const selected = [...exact];
  let remaining =
    budget - exact.reduce((sum, item) => sum + (item.cost ?? 0), 0);
  const deferred = [];
  for (const item of broad) {
    if ((item.cost ?? 0) <= remaining) {
      selected.push(item);
      remaining -= item.cost ?? 0;
    } else {
      deferred.push(item);
    }
  }
  const overshoot = remaining < 0 ? -remaining : 0;
  if (remaining < 0) remaining = 0;
  deferred.sort((a, b) => (a.cost ?? 0) - (b.cost ?? 0));
  const covered = coveredGates(selected);
  const uncovered = [...coveredGates(runnable)].filter(
    (gate) => !covered.has(gate),
  );
  return {
    selected,
    deferred,
    blocked,
    covered,
    uncovered,
    remaining,
    overshoot,
    ranked,
  };
}

export function plan(items, options = {}) {
  const mode = options.mode ?? "budget";
  if (mode === "all") {
    const runnable = items.filter((item) => item.runnable !== false);
    return {
      mode,
      selected: runnable,
      deferred: [],
      blocked: items.filter((item) => item.runnable === false),
      covered: coveredGates(runnable),
      uncovered: [],
      remaining: 0,
      overshoot: 0,
      ranked: runnable,
    };
  }
  const budget = Number.isFinite(options.budget) ? options.budget : 180;
  return { mode, ...selectByBudget(items, budget) };
}

// ---- 精确测试选择：从 diff 落到具体 target / 测试文件 ----
// 只挑「改动所对应的测试」，不因为改了 src/ 就把全量用例拉起来。

const RUST_TARGET_TEST = /^src-tauri\/crates\/([^/]+)\/tests\/([^/]+)\.rs$/;
const RUST_SOURCE = /^src-tauri\/(?:crates\/[^/]+\/src\/|src\/).+\.rs$/;
// 根包的集成测试落在 src-tauri/tests/<target>.rs，必须能精确到 target
const RUST_APP_TARGET_TEST = /^src-tauri\/tests\/([^/]+)\.rs$/;
// 根包的 build.rs 只影响 assistant-app 自身
const RUST_APP_BUILD = /^src-tauri\/build\.rs$/;
// 同名规则：src/<m>.rs 对应 tests/<m>.rs（与前端 a.ts → a.test.ts 同理）
const RUST_TEST_FILE = /^src-tauri\/(?:crates\/([^/]+)\/)?tests\/([^/]+)\.rs$/;
// crate 根文件改动会让该 crate 全部集成测试重编，需要单独标注
const RUST_CRATE_ROOT =
  /^src-tauri\/(?:crates\/([^/]+)\/|)(?:src\/)?(?:lib|main|mod)\.rs$/;
const FRONTEND_TEST_FILE = /^src\/(?:.+\/)?[^/]+\.test\.(?:ts|tsx)$/;
const SCRIPT_TEST_FILE = /^scripts\/(?:.+\/)?[^/]+\.test\.mjs$/;
const SOURCE_EXT = /\.(?:ts|tsx|mjs)$/;
const FRONTEND_SOURCE = /^src\/(?:.+\/)?[^/]+\.(?:ts|tsx)$/;
const SCRIPT_SOURCE = /^scripts\/(?:.+\/)?[^/]+\.mjs$/;
// 这些文件决定整个测试工程的装配方式，只能全量
const TEST_LAYOUT = new Set([
  "vitest.config.ts",
  "vite.config.ts",
  "src/testSetup.ts",
  "config/features.json",
]);
// package.json 只有碰到测试相关键才需要全量：加个无关 script 不该拉起全量用例
const PACKAGE_TEST_KEY =
  /^[+-]\s*"(?:devDependencies|dependencies|@?vitest[^"]*|vite[^"]*|jsdom[^"]*|happy-dom[^"]*|test[^"]*|coverage[^"]*)"\s*:/m;

function dirOf(file) {
  const index = file.lastIndexOf("/");
  return index === -1 ? "" : file.slice(0, index);
}

function stemOf(file) {
  const base = file.slice(file.lastIndexOf("/") + 1);
  return base.replace(SOURCE_EXT, "");
}

export function relatedTests(file, testFiles) {
  const dir = dirOf(file);
  const stem = stemOf(file);
  const prefix = dir ? `${dir}/` : "";
  const candidates = [
    `${prefix}${stem}.test.ts`,
    `${prefix}${stem}.test.tsx`,
    `${prefix}${stem}.test.mjs`,
    `${prefix}__tests__/${stem}.test.ts`,
    `${prefix}__tests__/${stem}.test.tsx`,
    `${prefix}__tests__/${stem}.test.mjs`,
  ];
  return candidates.filter((candidate) => testFiles.has(candidate));
}

export function testSelection(files, ctx = {}) {
  const testFiles = ctx.testFiles ?? new Set();
  const rustTestFiles = ctx.rustTestFiles ?? new Set();
  const textOf = ctx.textOf ?? (() => "");
  const cargo = new Map();
  const vitest = new Set();
  const unmatched = [];
  // crate 根改动会波及该 crate 全部集成测试，但只在 dry-run 标注，不默认跑
  const crateRoot = new Map();
  let vitestFull = false;
  // 改动文件数即「这条测试被触发的证据」，用于预算排序时区分同价项
  let vitestWeight = 0;

  const bump = (key, base, file) => {
    const entry = cargo.get(key) ?? { ...base, weight: 0, samples: [] };
    entry.weight += 1;
    if (entry.samples.length < 3) entry.samples.push(file);
    cargo.set(key, entry);
  };

  // src/<m>.rs → tests/<m>.rs，和前端 a.ts → a.test.ts 同一套思路
  const rustTwin = (file, pkg) => {
    if (!pkg) return null;
    const stem = file.slice(file.lastIndexOf("/") + 1).replace(/\.rs$/, "");
    if (stem === "lib" || stem === "main" || stem === "mod") return null;
    const prefix =
      pkg === "assistant-app" ? "src-tauri/" : `src-tauri/crates/${pkg}/`;
    const twin = `${prefix}tests/${stem}.rs`;
    return rustTestFiles.has(twin) ? stem : null;
  };

  const noteCrateRoot = (file, pkg) => {
    if (!pkg) return;
    const targets = [...rustTestFiles]
      .map((path) => RUST_TEST_FILE.exec(path))
      .filter((match) => match && (match[1] ?? "assistant-app") === pkg)
      .map((match) => match[2]);
    if (targets.length === 0) return;
    const entry = crateRoot.get(pkg) ?? { pkg, file, targets: [] };
    entry.targets = targets;
    crateRoot.set(pkg, entry);
  };

  for (const file of files) {
    const crateTarget = RUST_TARGET_TEST.exec(file);
    if (crateTarget) {
      const [, pkg, target] = crateTarget;
      bump(`${pkg}::${target}`, { pkg, target }, file);
      continue;
    }
    const appTarget = RUST_APP_TARGET_TEST.exec(file);
    if (appTarget) {
      bump(
        `assistant-app::${appTarget[1]}`,
        { pkg: "assistant-app", target: appTarget[1] },
        file,
      );
      continue;
    }
    if (RUST_SOURCE.test(file)) {
      const pkg = ctx.packageOf?.(file) ?? null;
      if (pkg) bump(`${pkg}::lib`, { pkg, target: null }, file);
      const twin = rustTwin(file, pkg);
      if (twin) bump(`${pkg}::${twin}`, { pkg, target: twin }, file);
      if (RUST_CRATE_ROOT.test(file)) noteCrateRoot(file, pkg);
      continue;
    }
    if (RUST_APP_BUILD.test(file)) {
      bump("assistant-app::lib", { pkg: "assistant-app", target: null }, file);
      continue;
    }
    if (file === "package.json") {
      // 只有测试相关键（依赖/脚本/覆盖率）变化才全量，加个无关 script 不算
      if (PACKAGE_TEST_KEY.test(textOf(file))) {
        vitestFull = true;
        vitestWeight += 1;
      }
      continue;
    }
    if (TEST_LAYOUT.has(file)) {
      vitestFull = true;
      vitestWeight += 1;
      continue;
    }
    if (FRONTEND_TEST_FILE.test(file) || SCRIPT_TEST_FILE.test(file)) {
      vitest.add(file);
      vitestWeight += 1;
      continue;
    }
    if (FRONTEND_SOURCE.test(file) || SCRIPT_SOURCE.test(file)) {
      const related = relatedTests(file, testFiles);
      if (related.length === 0) unmatched.push(file);
      for (const rel of related) vitest.add(rel);
      vitestWeight += 1;
    }
  }

  return {
    cargo: [...cargo.values()].sort((a, b) =>
      `${a.pkg}::${a.target ?? ""}`.localeCompare(
        `${b.pkg}::${b.target ?? ""}`,
      ),
    ),
    vitest: [...vitest].sort(),
    vitestFull,
    vitestWeight,
    unmatched,
    crateRoot: [...crateRoot.values()],
  };
}

export function selectionItems(selection) {
  if (!selection) return [];
  const items = [];
  const shorten = (pkg, file) => {
    const prefix =
      pkg === "assistant-app" ? "src-tauri/" : `src-tauri/crates/${pkg}/`;
    return file.startsWith(prefix) ? file.slice(prefix.length) : file;
  };
  for (const target of selection.cargo ?? []) {
    const weight = Math.max(1, target.weight ?? 1);
    items.push({
      id: target.target
        ? `test:${target.pkg}:${target.target}`
        : `test:${target.pkg}:lib`,
      source: "test",
      label: target.target
        ? `测试 ${target.pkg}/${target.target}`
        : `单测 ${target.pkg}`,
      cmd: target.target
        ? `cargo test -p ${target.pkg} --test ${target.target}`
        : `cargo test -p ${target.pkg} --lib`,
      cwd: "src-tauri",
      kind: "cargo-test",
      covers: [],
      weight,
      // 定向测试（--test <name>）是本次改动的直接证据；--lib 是整 crate 广谱扫描
      evidence: target.target ? "exact" : "broad",
      why: `${weight} 个改动文件：${(target.samples ?? [])
        .map((file) => shorten(target.pkg, file))
        .join("、")}`,
    });
  }
  if (selection.vitestFull) {
    items.push({
      id: "test:vitest:all",
      source: "test",
      label: "前端全量用例",
      cmd: "vitest run",
      cwd: ".",
      kind: "vitest",
      covers: [],
      weight: Math.max(1, selection.vitestWeight ?? 1),
      evidence: "broad",
      why: "测试装配文件改动，必须全量",
    });
  } else if ((selection.vitest ?? []).length > 0) {
    items.push({
      id: "test:vitest:related",
      source: "test",
      label: `前端用例 ${selection.vitest.length} 个文件`,
      cmd: `vitest run ${selection.vitest.join(" ")}`,
      cwd: ".",
      kind: "vitest",
      covers: [],
      weight: Math.max(1, selection.vitestWeight ?? 1),
      // 同名测试文件就是被改动源码的直接用例，和定向 Rust target 同级
      evidence: "exact",
      files: selection.vitest,
      why: `${selection.vitest.length} 个同名测试文件`,
    });
  }
  return items;
}

// ---- 输出过滤：失败只留关键行，成功压成一行摘要 ----

const ANSI = new RegExp(`${String.fromCharCode(27)}\\[[0-9;]*m`, "g");
const GENERIC_FAIL = [/error/i, /fail/i, /panic/, /assert/i, /不通过/, /失败/];
const KIND_FAIL = {
  cargo: [
    /^\s*error(?:\[\w+\])?:/,
    /\bpanicked at\b/,
    /^test .*FAILED/,
    /^\s*--> /,
    /^\s*warning:/,
    /^failures:/,
  ],
  vitest: [
    /FAIL/,
    /AssertionError/,
    /^expected/i,
    /^received/i,
    /❯ .*\.test\./,
    /Error:/,
  ],
  eslint: [/\s(error|warning)\s/],
  format: [/Code style issues/],
};

export function stripAnsi(text) {
  return String(text ?? "").replace(ANSI, "");
}

function failPatterns(kind) {
  if (String(kind ?? "").startsWith("cargo")) return KIND_FAIL.cargo;
  if (kind === "vitest") return KIND_FAIL.vitest;
  if (kind === "eslint") return KIND_FAIL.eslint;
  if (kind === "format") return KIND_FAIL.format;
  return GENERIC_FAIL;
}

export function extractFailures(text, kind, limit = 40) {
  const lines = stripAnsi(text).split(/\r?\n/);
  const patterns = failPatterns(kind);
  const indexes = [];
  lines.forEach((line, index) => {
    if (!patterns.some((re) => re.test(line))) return;
    // 只带紧随其后的定位行（--> file:line），避免把编译进度拉回来
    for (let i = index; i <= Math.min(lines.length - 1, index + 1); i += 1) {
      if (indexes[indexes.length - 1] !== i) indexes.push(i);
    }
  });
  if (indexes.length === 0) {
    const tail = lines.filter((line) => line.trim()).slice(-limit);
    return tail.join("\n") || "(无输出)";
  }
  const shown = indexes.slice(0, limit).map((index) => lines[index]);
  const rest = indexes.length - limit;
  return rest > 0
    ? `${shown.join("\n")}\n…另有 ${rest} 行关键输出未展示`
    : shown.join("\n");
}

export function summarizeOutput(text, kind, cmd = "") {
  const clean = stripAnsi(text);
  if (kind === "cargo-test") {
    let passed = 0;
    let failed = 0;
    for (const match of clean.matchAll(
      /test result: (?:ok|FAILED)\. (\d+) passed; (\d+) failed/g,
    )) {
      passed += Number(match[1]);
      failed += Number(match[2]);
    }
    if (passed + failed > 0) return `用例 ${passed} 通过 / ${failed} 失败`;
  }
  if (kind === "vitest") {
    const tests = /Tests\s+(\d+) passed/.exec(clean)?.[1];
    const files = /Test Files\s+(\d+) passed/.exec(clean)?.[1];
    if (tests) return `用例 ${tests} 通过${files ? `（${files} 个文件）` : ""}`;
  }
  if (kind === "cargo-clippy") {
    const warnings = [...clean.matchAll(/(\d+) warning/g)].pop()?.[1];
    return warnings ? `${warnings} 条警告` : "无警告";
  }
  if (kind === "cargo-check" || kind === "cargo-build") {
    return /Finished/.test(clean) ? "编译通过" : "已执行";
  }
  // 修复模式下 rustfmt 静默重写，输出为空不等于「本来就一致」，只有 --check 才能这么说
  if (kind === "cargo-fmt") {
    if (/\s--check\b/.test(cmd)) return clean.trim() ? "已执行" : "格式一致";
    return "已执行";
  }
  if (kind === "eslint") {
    const problems = /(\d+) problems?/.exec(clean)?.[1];
    return problems ? `${problems} 个问题` : "无问题";
  }
  if (kind === "format") {
    return /All matched files use Prettier/.test(clean) ? "格式一致" : "已执行";
  }
  if (kind === "typecheck") return "类型通过";
  const lines = clean.split(/\r?\n/).filter((line) => line.trim()).length;
  return lines > 0 ? `输出 ${lines} 行` : "无输出";
}
