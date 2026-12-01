// Rust 阶段验收门禁：git diff 推断验收项 + 外部清单合并 + 成本预算选择 + 串行执行。
// 判定逻辑全部在 core.mjs（纯函数、有单测），本文件只负责 I/O 与交互；
// 对外命令由上一级的门面 scripts/gate.mjs 提供。

import { spawn, spawnSync } from "node:child_process";
import fs from "node:fs";
import path from "node:path";
import readline from "node:readline";
import { fileURLToPath } from "node:url";
import {
  affectedPackages,
  applyTimings,
  canonicalize,
  classifyDiff,
  countChangedLines,
  dedupe,
  estimateAll,
  extractFailures,
  formatGateResult,
  gateItems,
  guardCommand,
  invalidation,
  learnTimings,
  loadTimings,
  mergeCargoTestRuns,
  mergeVitestUnits,
  ownerOf,
  packageDirs,
  plan,
  replaceGateResult,
  resultWave,
  reverseEdges,
  selectAcceptItems,
  selectionItems,
  shouldPersistTimings,
  splitLanes,
  splitMergedRun,
  summarize,
  summarizeOutput,
  testSelection,
  tierOf,
  writesSource,
} from "./core.mjs";

// 仓库根取两级：本文件在 scripts/gate/，门面在上一级 scripts/gate.mjs
const ROOT = path.resolve(
  path.dirname(fileURLToPath(import.meta.url)),
  "../..",
);
const TIER_LABEL = { fast: "快", medium: "中", slow: "慢" };
const TIMINGS_FILE = "config/gate-timings.json";
// 错误详情落盘：终端会被裁切、滚屏，事后回看只能靠文件。
// 每次运行开头删掉上一次的结果，有错再写，避免把过期错误当成本次结果。
const ERROR_FILE = "temp-backup/gate-last-error.md";
// 交互兜底：没人按键时提示会一直挂住进程（agent 误写 --pick 就是这样卡住的）。
// 超时不按「回车=默认」处理——无人应答时照默认执行等于静默跑一批命令，
// 直接失败更安全。用 Symbol 区分「超时」与「用户输入」。
const PICK_TIMEOUT = Symbol("pick-timeout");
const PICK_TIMEOUT_SECONDS = 60;
const errorNotes = [];

function noteError(title, lines) {
  errorNotes.push({ title, lines });
}

function flushErrorNotes() {
  const target = path.join(ROOT, ERROR_FILE);
  if (errorNotes.length === 0) {
    fs.rmSync(target, { force: true });
    return;
  }
  const stamp = new Date().toISOString().replace("T", " ").slice(0, 19);
  const body = [
    "# gate 本次运行的错误详情",
    "",
    `时间：${stamp}`,
    `命令：node scripts/gate.mjs ${process.argv.slice(2).join(" ")}`,
    "",
    ...errorNotes.flatMap((note, index) => [
      `## ${index + 1}. ${note.title}`,
      "",
      ...note.lines,
      "",
    ]),
  ].join("\n");
  try {
    fs.mkdirSync(path.dirname(target), { recursive: true });
    fs.writeFileSync(target, body, "utf8");
    console.error(`[gate] 错误详情已写入 ${ERROR_FILE}`);
  } catch (error) {
    console.error(`[gate] 错误详情写入失败：${error?.message ?? error}`);
  }
}

// 所有「停下报错」的出口共用：打印、记档、返回退出码
function failWith(title, lines) {
  const text = Array.isArray(lines) ? lines.join("\n") : String(lines);
  console.error(text);
  noteError(title, text.split("\n"));
  return 2;
}

function readTimings() {
  try {
    return loadTimings(fs.readFileSync(path.join(ROOT, TIMINGS_FILE), "utf8"));
  } catch {
    return {};
  }
}

function writeTimings(timings) {
  const target = path.join(ROOT, TIMINGS_FILE);
  fs.mkdirSync(path.dirname(target), { recursive: true });
  fs.writeFileSync(target, `${JSON.stringify(timings, null, 2)}\n`, "utf8");
}

// 有没有现成编译产物：有构建缓存目录就按增量估，否则按冷编译估。
// 只查 .fingerprint 不够——清理过的 target 会缺这个目录，但 build/deps 仍在。
function hasBuildCache() {
  const markers = [
    "debug/.fingerprint",
    "debug/build",
    "debug/deps",
    "debug/incremental",
  ];
  return markers.some((rel) => {
    try {
      const dir = path.join(ROOT, "src-tauri", "target", rel);
      return fs.readdirSync(dir).length > 0;
    } catch {
      return false;
    }
  });
}

function parseArgs(argv) {
  const opts = {
    budget: 180,
    mode: "budget",
    text: null,
    wave: null,
    base: "HEAD",
    dryRun: false,
    json: false,
    yes: false,
    tests: true,
    learn: true,
    record: true,
    merge: true,
    parallel: true,
    cold: null,
    verbose: false,
    brief: false,
    full: false,
    show: null,
    sections: null,
    out: null,
    pick: false,
    pickTimeout: PICK_TIMEOUT_SECONDS,
  };
  const positional = [];
  for (let index = 0; index < argv.length; index += 1) {
    const arg = argv[index];
    if (!arg.startsWith("--")) {
      positional.push(arg);
      continue;
    }
    const next = () => argv[(index += 1)];
    if (arg === "--budget") opts.budget = Number(next());
    else if (arg === "--all") opts.mode = "all";
    else if (arg === "--text") opts.text = next();
    else if (arg === "--wave") opts.wave = next();
    else if (arg === "--base") opts.base = next();
    else if (arg === "--dry-run") opts.dryRun = true;
    else if (arg === "--json") opts.json = true;
    else if (arg === "--yes") opts.yes = true;
    else if (arg === "--no-tests") opts.tests = false;
    else if (arg === "--no-learn") opts.learn = false;
    else if (arg === "--no-record") opts.record = false;
    else if (arg === "--no-merge") opts.merge = false;
    else if (arg === "--no-parallel") opts.parallel = false;
    else if (arg === "--cold") opts.cold = true;
    else if (arg === "--warm") opts.cold = false;
    else if (arg === "--verbose") opts.verbose = true;
    else if (arg === "--brief") opts.brief = true;
    else if (arg === "--full") opts.full = true;
    else if (arg === "--show") opts.show = next() ?? "";
    else if (arg === "--out") opts.out = next() ?? "";
    else if (arg === "--pick") opts.pick = true;
    else if (arg === "--pick-timeout") opts.pickTimeout = Number(next());
  }
  // 位置参数：`gate <清单文件> <阶段号>`，与 --text / --wave 等价
  if (!opts.text && positional.length > 0) opts.text = positional[0];
  if (!opts.wave && positional.length > 1) opts.wave = positional[1];
  if (!Number.isFinite(opts.budget) || opts.budget <= 0) opts.budget = 180;
  if (!Number.isFinite(opts.pickTimeout) || opts.pickTimeout <= 0) {
    opts.pickTimeout = PICK_TIMEOUT_SECONDS;
  }
  // `--show` 指定要哪些段落（逗号/空格分隔，all=全部）；给了它就忽略 brief/full
  if (opts.show) {
    const names = opts.show
      .split(/[,，\s]+/)
      .map((name) => name.trim().toLowerCase())
      .filter(Boolean);
    opts.sections = names.includes("all") ? PLAN_SECTIONS : names;
    opts.brief = false;
  } else if ((opts.yes || opts.dryRun) && !opts.full) {
    // `--yes` / `--dry-run` 都是「先看结论」的用法：默认只给摘要与清单，
    // 需要完整计划时用 `--full` 或 `--show` 显式展开。
    opts.brief = true;
  }
  return opts;
}

function git(args) {
  const result = spawnSync("git", args, {
    cwd: ROOT,
    encoding: "utf8",
    maxBuffer: 32 * 1024 * 1024,
  });
  return result.status === 0 ? result.stdout : null;
}

function parseUnifiedDiff(text) {
  const changes = [];
  let current = null;
  for (const line of text.split("\n")) {
    if (line.startsWith("diff --git ")) {
      current = { file: null, text: [] };
      changes.push(current);
    } else if (current && line.startsWith("+++ b/")) {
      current.file = line.slice(6);
    } else if (current && line.startsWith("+") && !line.startsWith("+++")) {
      current.text.push(line.slice(1));
    }
  }
  return changes
    .filter((change) => change.file && change.text.length > 0)
    .map((change) => ({ file: change.file, text: change.text.join("\n") }));
}

function untrackedChanges() {
  const listed = git(["ls-files", "--others", "--exclude-standard"]);
  if (!listed) return [];
  const changes = [];
  for (const file of listed.split("\n").map((line) => line.trim())) {
    if (!file) continue;
    const absolute = path.join(ROOT, file);
    try {
      const stat = fs.statSync(absolute);
      if (!stat.isFile() || stat.size > 512 * 1024) continue;
      const text = fs.readFileSync(absolute, "utf8");
      changes.push({ file: file.split(path.sep).join("/"), text });
    } catch {
      continue;
    }
  }
  return changes;
}

function collectChanges(base) {
  const diff = git(["diff", "--unified=0", "--no-color", base]);
  const tracked = diff ? parseUnifiedDiff(diff) : [];
  const seen = new Set(tracked.map((change) => change.file));
  const untracked = untrackedChanges().filter(
    (change) => !seen.has(change.file),
  );
  return [...tracked, ...untracked];
}

function cargoMetadata() {
  const run = (args) =>
    spawnSync("cargo", args, {
      cwd: path.join(ROOT, "src-tauri"),
      encoding: "utf8",
      maxBuffer: 64 * 1024 * 1024,
    });
  let result = run(["metadata", "--format-version", "1", "--offline"]);
  if (result.status !== 0)
    result = run(["metadata", "--format-version", "1", "--no-deps"]);
  if (result.status !== 0) return null;
  try {
    return JSON.parse(result.stdout);
  } catch {
    return null;
  }
}

function trackedFiles() {
  // 含未跟踪但未被忽略的文件，否则新增的测试文件会漏掉
  const listed = git([
    "ls-files",
    "--cached",
    "--others",
    "--exclude-standard",
  ]);
  if (!listed) return new Set();
  return new Set(
    listed
      .split("\n")
      .map((line) => line.trim())
      .filter(Boolean),
  );
}

function readAcceptanceText(source) {
  if (!source) return "";
  if (source === "-") return fs.readFileSync(0, "utf8");
  return fs.readFileSync(path.resolve(ROOT, source), "utf8");
}

function stampNow() {
  const now = new Date();
  const pad = (value) => String(value).padStart(2, "0");
  return (
    `${now.getFullYear()}-${pad(now.getMonth() + 1)}-${pad(now.getDate())} ` +
    `${pad(now.getHours())}:${pad(now.getMinutes())}`
  );
}

// 执行结束（通过或未通过）都回写结果：只替换清单里预置的那一行
// `> gate-result: <批次号> …`。没有该行就什么都不写（不插入、不追加），
// 清单其余内容逐字节不变；重复执行也只留一行，历史版本由 git 记录。
function recordGateResult({
  opts,
  acceptance,
  results,
  changes,
  failed = 0,
  skipped = 0,
}) {
  if (!opts.record || opts.json || opts.dryRun) return;
  if (!opts.wave || !opts.text || opts.text === "-") return;
  const file = path.resolve(ROOT, opts.text);
  if (!fs.existsSync(file)) return;
  const wave = resultWave(acceptance.blocks?.[0], opts.wave);
  const line = formatGateResult({
    wave,
    at: stampNow(),
    ran: results.length,
    total: results.length + skipped,
    ms: results.reduce((sum, result) => sum + (result.ms ?? 0), 0),
    base: (git(["rev-parse", "--short", "HEAD"]) ?? "unknown").trim(),
    dirty: changes.length,
    failed,
    skipped,
  });
  const before = fs.readFileSync(file, "utf8");
  const next = replaceGateResult(before, { wave, line });
  if (!next.replaced) {
    console.log(
      `[gate] 未回写结果：${opts.text} 里没有批次 ${wave} 的结果行；` +
        "在门禁块之后加下面这一行（加一次即可），之后每次执行都会原地替换它：",
    );
    console.log(`    ${line}`);
    return;
  }
  fs.writeFileSync(file, next.text, "utf8");
  console.log(`[gate] 已替换结果行 ${opts.text}:${next.line}`);
}

// 执行时的短标题：外部命令的 label 一律是「外部命令」，只印 label
// 会让每一行都长得一样，看不出跑的是哪条。
function itemTitle(item) {
  const label = item.label ?? item.id;
  if (item.source === "external" && !item.manual) {
    return item.name ? `${item.name} · ${item.cmd}` : item.cmd;
  }
  return label;
}

function itemLine(index, item, marker = "") {
  const cost = `${item.cost}s`.padStart(5);
  const label = item.label ?? item.id;
  const tags = [
    item.evidence === "exact" ? "定向" : "",
    (item.covers ?? []).join(","),
    item.measured ? "实测" : "",
  ].filter(Boolean);
  const tag = tags.length > 0 ? ` · ${tags.join(" · ")}` : "";
  const why = item.why ? `  ← ${item.why}` : "";
  return `${String(index).padStart(2)}.${marker} ${cost} ${TIER_LABEL[tierOf(item.cost)]} ${label}${tag} · ${item.cmd}${why}`;
}

function selectionLines(ctx) {
  const { selection } = ctx;
  if (!selection) return [];
  const lines = [];
  const cargo = selection.cargo ?? [];
  const cargoHint = cargo.length
    ? cargo
        .map((target) =>
          target.target
            ? `${target.pkg}/${target.target}`
            : `${target.pkg} lib`,
        )
        .join("、")
    : "无";
  const vitestHint = selection.vitestFull
    ? "全量（测试装配改动）"
    : selection.vitest.length
      ? `${selection.vitest.length} 个文件`
      : "无";
  lines.push(`[gate] 关联测试：Rust ${cargoHint}；前端 ${vitestHint}`);
  for (const entry of selection.crateRoot ?? []) {
    lines.push(
      `[gate] 注意：${entry.pkg} 的 crate 根（${entry.file}）改动会让全部 ` +
        `${entry.targets.length} 个集成测试重编（未默认选中）：` +
        entry.targets.slice(0, 6).join("、") +
        (entry.targets.length > 6 ? " 等" : ""),
    );
  }
  if (selection.unmatched.length > 0) {
    const shown = selection.unmatched.slice(0, 5).join("、");
    const rest = selection.unmatched.length - 5;
    lines.push(
      `[gate] 无同名测试文件（不跑全量）：${shown}${rest > 0 ? ` 等 ${selection.unmatched.length} 个` : ""}`,
    );
  }
  return lines;
}

// 计划输出按「段落」拆分：调用方用 --show 只要自己需要的段落，
// 不必再靠 Select-String 之类的手段二次裁切——那样会连段落结构一起丢掉。
const PLAN_SECTIONS = [
  "head",
  "budget",
  "coverage",
  "notes",
  "cost",
  "selection",
  "blocked",
  "items",
];
const SECTION_LABEL = {
  head: "改动摘要（diff/失效/命中门/成本基线/验收来源）",
  budget: "预算与超预算",
  coverage: "门覆盖（已覆盖/未覆盖）",
  notes: "crate 根提示（摘要）",
  cost: "耗时来源/成本基线明细",
  selection: "关联测试与 crate 根明细",
  blocked: "已覆盖（不重复执行）/ 不可执行",
  items: "可选项/待执行清单",
};
// 简洁模式默认保留的段落：结论 + 覆盖面 + 清单，明细留给 --show/--full
const BRIEF_SECTIONS = [
  "head",
  "budget",
  "coverage",
  "notes",
  "blocked",
  "items",
];
// `--show` 在 --json 下映射到的顶层键，保证两种输出同一套过滤语义
const SECTION_JSON_KEYS = {
  head: ["changes", "invalidation", "gates", "acceptance", "gateHits", "cost"],
  budget: ["selected", "deferred", "overshoot"],
  coverage: ["uncovered", "selected"],
  notes: ["tests"],
  cost: ["cost"],
  selection: ["tests"],
  blocked: ["blocked"],
  items: ["selected", "deferred"],
};

// 摘要里要能看出「跑的是哪类项」，否则只有一个总数无法判断覆盖面
function briefCounts(items) {
  const counts = { exact: 0, broad: 0, probe: 0, external: 0 };
  for (const item of items) {
    if (item.source === "external") counts.external += 1;
    else if (item.source === "probe") counts.probe += 1;
    else if (item.evidence === "exact") counts.exact += 1;
    else counts.broad += 1;
  }
  return counts;
}

function planSectionLines(planResult, ctx, options = {}) {
  const info = summarize(planResult.selected);
  const deferredCost = planResult.deferred.reduce(
    (sum, item) => sum + (item.cost ?? 0),
    0,
  );
  const brief = options.brief === true;
  const lines = Object.fromEntries(PLAN_SECTIONS.map((key) => [key, []]));

  if (brief) {
    const head = [];
    if (ctx.acceptance?.title) head.push(ctx.acceptance.title);
    head.push(`diff ${ctx.changes.length} 文件/${ctx.changedLines} 行`);
    head.push(`失效 ${ctx.invalidHint}`);
    head.push(`命中门 ${ctx.gateHint}`);
    head.push(ctx.cold ? "冷编译" : "增量缓存");
    lines.head.push(`[gate] ${head.join(" · ")}`);
  } else {
    lines.head.push(
      `[gate] diff ${ctx.changes.length} 文件 / ${ctx.changedLines} 行新增；` +
        `失效 ${ctx.invalidHint}；命中门 ${ctx.gateHint}`,
    );
    if (ctx.acceptance?.file) {
      const kind =
        ctx.acceptance.source === "block"
          ? `gate-accept 块 ${ctx.acceptance.items} 项`
          : "该阶段未声明 gate-accept 块";
      lines.head.push(
        `[gate] 验收来源：${ctx.acceptance.file}` +
          (ctx.acceptance.title ? ` · ${ctx.acceptance.title}` : "") +
          `（${kind}）`,
      );
    }
  }

  if (brief) {
    const counts = briefCounts(planResult.selected);
    const breakdown = [
      counts.exact ? `定向 ${counts.exact}` : "",
      counts.broad ? `广谱 ${counts.broad}` : "",
      counts.probe ? `门探针 ${counts.probe}` : "",
      counts.external ? `外部 ${counts.external}` : "",
    ]
      .filter(Boolean)
      .join(" · ");
    const tail = [];
    if (planResult.deferred.length > 0) {
      tail.push(`未跑 ${planResult.deferred.length} 项/${deferredCost}s`);
    }
    if (ctx.overshoot > 0) tail.push(`超预算 ${ctx.overshoot}s`);
    lines.budget.push(
      `[gate] 预算 ${ctx.budget}s：跑 ${planResult.selected.length} 项/${info.total}s` +
        (breakdown ? `（${breakdown}）` : "") +
        (tail.length > 0 ? ` · ${tail.join(" · ")}` : ""),
    );
  } else {
    lines.budget.push(
      `[gate] 预算 ${ctx.budget}s：默认跑 ${planResult.selected.length} 项` +
        `（预估 ${info.total}s，最长 ${info.longest}s/${TIER_LABEL[tierOf(info.longest)]}）` +
        (planResult.deferred.length > 0
          ? `；另有 ${planResult.deferred.length} 项未跑（合计 ${deferredCost}s，--all 全跑或 --pick 按编号自选）`
          : ""),
    );
    if (ctx.overshoot > 0) {
      lines.budget.push(
        `[gate] 定向测试优先：全部入选后超出预算 ${ctx.overshoot}s` +
          "（--budget 调大或按编号裁剪；定向项是本次改动的直接证据，不因预算被推迟）",
      );
    }
  }

  const covered = [...(planResult.covered ?? [])];
  const uncovered = planResult.uncovered ?? [];
  if (covered.length > 0 || uncovered.length > 0) {
    const need = planResult.deferred
      .filter((item) =>
        (item.covers ?? []).some((gate) => uncovered.includes(gate)),
      )
      .map((item) => item.cmd);
    lines.coverage.push(
      `[gate] 门覆盖：已覆盖 ${covered.length > 0 ? covered.join("、") : "无"}；` +
        `未覆盖 ${uncovered.length > 0 ? uncovered.join("、") : "无"}` +
        (need.length > 0 ? `（需 ${need.join("；")}）` : ""),
    );
  }

  const roots = ctx.selection?.crateRoot ?? [];
  if (roots.length > 0) {
    lines.notes.push(
      `[gate] 提示：${roots.map((entry) => entry.pkg).join("、")} 的 crate 根改动` +
        "会让同 crate 集成测试重编（明细见 --show selection）",
    );
  }

  if (ctx.measured > 0) {
    lines.cost.push(
      `[gate] 耗时来源：实测 ${ctx.measured} 项 / 公式 ${ctx.totalItems - ctx.measured} 项` +
        `（清单 ${TIMINGS_FILE}）`,
    );
  } else {
    lines.cost.push(
      `[gate] 成本基线：${ctx.cold ? "冷编译" : "增量缓存"}` +
        `（${ctx.cold ? "未检测到构建产物，可用 --warm 覆盖" : "src-tauri/target 已有构建产物，可用 --cold 覆盖"}）`,
    );
  }

  lines.selection.push(...selectionLines(ctx));

  if (planResult.blocked.length > 0) {
    // 两类要分开：`dropped` 是被更强的等价项覆盖（跑过就等于跑过它），
    // `reason` 才是真的跑不了（占位参数 / 需人工 / 会改工作区）。
    const dropped = planResult.blocked.filter((item) => item.dropped);
    const unrunnable = planResult.blocked.filter((item) => !item.dropped);
    if (brief) {
      if (dropped.length > 0) {
        lines.blocked.push(
          `[gate] 已覆盖（不重复执行）：${dropped
            .map((item) => `${item.cmd}（${item.dropped}）`)
            .join("；")}`,
        );
      }
      if (unrunnable.length > 0) {
        lines.blocked.push(
          `[gate] 不可执行：${unrunnable
            .map(
              (item) =>
                `${item.label ?? item.cmd}（${item.reason ?? "未知原因"}）`,
            )
            .join("；")}`,
        );
      }
    } else {
      if (dropped.length > 0) {
        lines.blocked.push("[gate] 已覆盖（不重复执行）：");
        dropped.forEach((item) =>
          lines.blocked.push(`   - ${item.cmd}（${item.dropped}）`),
        );
      }
      if (unrunnable.length > 0) {
        lines.blocked.push("[gate] 不可执行：");
        unrunnable.forEach((item) =>
          lines.blocked.push(
            `   - ${item.label ?? item.cmd}（${item.reason ?? "未知原因"}）`,
          ),
        );
      }
    }
  }

  if (options.showOptions) {
    // dry-run：把每一项都摊开，让运行者按编号挑选，而不是只看到「跑这些/跑那些」
    const defaultSet = new Set(planResult.selected);
    lines.items.push("[gate] 可选项（* 为预算默认勾选，按性价比排序）：");
    (planResult.ranked ?? []).forEach((item, index) =>
      lines.items.push(
        itemLine(index + 1, item, defaultSet.has(item) ? "*" : " "),
      ),
    );
  } else if (!brief && planResult.selected.length > 0) {
    lines.items.push("[gate] 待执行：");
    planResult.selected.forEach((item, index) =>
      lines.items.push(itemLine(index + 1, item)),
    );
  }
  return lines;
}

function printPlan(planResult, ctx, options = {}) {
  const sections =
    options.sections ?? (options.brief ? BRIEF_SECTIONS : PLAN_SECTIONS);
  const chosen = new Set(sections);
  const lines = planSectionLines(planResult, ctx, options);
  for (const key of PLAN_SECTIONS) {
    if (!chosen.has(key)) continue;
    for (const line of lines[key]) console.log(line);
  }
}

async function choose(
  candidates,
  defaults,
  timeoutMs = PICK_TIMEOUT_SECONDS * 1000,
) {
  const defaultSet = new Set(defaults);
  console.log("[gate] 可执行项（* 为预算默认勾选，按性价比排序）：");
  candidates.forEach((item, index) =>
    console.log(itemLine(index + 1, item, defaultSet.has(item) ? "*" : " ")),
  );
  const rl = readline.createInterface({
    input: process.stdin,
    output: process.stdout,
  });
  const seconds = Math.round(timeoutMs / 1000);
  const answer = await new Promise((resolve) => {
    let settled = false;
    let timer = null;
    const finish = (value) => {
      if (settled) return;
      settled = true;
      clearTimeout(timer);
      resolve(value);
    };
    // agent 误写 `--pick` 时没人按键，提示会一直挂住整个进程
    timer = setTimeout(() => {
      rl.close();
      finish(PICK_TIMEOUT);
    }, timeoutMs);
    rl.question(
      `[gate] 回车=默认，all=全部，none=取消，或输入编号（${seconds}s 无输入按超时退出）：`,
      (value) => {
        rl.close();
        finish(value);
      },
    );
  });
  if (answer === PICK_TIMEOUT) return PICK_TIMEOUT;
  const trimmed = answer.trim();
  if (trimmed === "all") return candidates;
  if (trimmed === "none") return [];
  if (!trimmed) return defaults;
  const picked = new Set(
    trimmed
      .split(/[,，\s]+/)
      .map(Number)
      .filter((number) => number >= 1 && number <= candidates.length),
  );
  return candidates.filter((_, index) => picked.has(index + 1));
}

function runItem(item) {
  return new Promise((resolve) => {
    const started = Date.now();
    // 直接 spawn 不经过 npm script，PATH 里没有 node_modules/.bin，
    // 形如 `vitest run` 的命令会解析失败；这里按 npm 的约定补上该目录。
    const child = spawn(item.cmd, {
      cwd: path.join(ROOT, item.cwd ?? "."),
      shell: true,
      env: {
        ...process.env,
        PATH: [
          path.join(ROOT, "node_modules", ".bin"),
          process.env.PATH ?? "",
        ].join(path.delimiter),
      },
      stdio: ["ignore", "pipe", "pipe"],
    });
    let out = "";
    child.stdout.on("data", (chunk) => (out += chunk));
    child.stderr.on("data", (chunk) => (out += chunk));
    child.on("close", (code) => {
      resolve({ item, ok: code === 0, code, out, ms: Date.now() - started });
    });
  });
}

function npmScripts() {
  try {
    const raw = fs.readFileSync(path.join(ROOT, "package.json"), "utf8");
    return JSON.parse(raw).scripts ?? {};
  } catch {
    return {};
  }
}

async function runAll(items, options = {}) {
  const {
    verbose = false,
    brief = false,
    merge = true,
    parallel = true,
  } = options;
  // 同包、同参数的定向 cargo 测试并成一条调用：省的是每次 cargo 启动的
  // 固定开销（约 0.35s）；vitest 同理（每次约 0.3–1s 的 node/模块图开销）。
  // 合并只减少启动次数，测试本体与通过判据完全不变。
  const units = merge
    ? mergeVitestUnits(mergeCargoTestRuns(items))
    : items.map((item) => ({
        cmd: item.cmd,
        cwd: item.cwd,
        kind: item.kind,
        members: [item],
        merged: false,
      }));
  const merged = units.filter((unit) => unit.merged);
  if (!brief && merged.length > 0) {
    const saved = merged.reduce(
      (sum, unit) => sum + (unit.members.length - 1),
      0,
    );
    const cargoGroups = merged.filter(
      (unit) => unit.kind === "cargo-test",
    ).length;
    const vitestGroups = merged.filter((unit) => unit.kind === "vitest").length;
    const groups = [
      cargoGroups > 0 ? `cargo ${cargoGroups} 组` : "",
      vitestGroups > 0 ? `vitest ${vitestGroups} 组` : "",
    ]
      .filter(Boolean)
      .join(" / ");
    console.log(
      `[gate] 合并执行：${items.length} 项 → ${units.length} 次调用` +
        `（${groups}，少 ${saved} 次启动）`,
    );
  }
  const byItem = new Map();
  const report = async (unit, tag = "") => {
    const title = unit.merged
      ? `${unit.members.length} 项${
          unit.kind === "vitest" ? "前端用例" : " cargo 测试"
        } · ${unit.cmd}`
      : itemTitle(unit.members[0]);
    // 简洁模式不报进度：结果行自带标题与耗时，省掉一半行数
    if (!brief) console.log(`[gate] 执行${tag} ${title} …`);
    const run = await runItem(unit);
    for (const result of splitMergedRun(unit, run)) {
      byItem.set(result.item, result);
      const summary = summarizeOutput(
        result.out,
        result.item.kind,
        result.item.cmd,
      );
      console.log(
        `[gate] ${result.ok ? "pass" : "fail"} ${itemTitle(result.item)} ` +
          `${(result.ms / 1000).toFixed(1)}s · ${summary}`,
      );
      if (!result.ok) {
        console.log(`\n----- ${itemTitle(result.item)} 关键输出 -----`);
        console.log(
          verbose
            ? result.out.trim() || `(exit ${result.code})`
            : extractFailures(result.out, result.item.kind),
        );
      }
    }
  };

  // 两条车道：cargo 链必须独占（抢 target 目录锁），其余命令不碰 target，
  // 与 cargo 链同时跑即可把短项藏进长项的墙钟里。链内仍是串行，
  // 只是两条链之间并发，所以归因与耗时学习的形状不变。
  // 例外：会改写源码的项（lint --fix / prettier --write / cargo fmt）先单独
  // 串行跑完，再进车道并发——边改文件边编译 / 跑用例会读到写了一半的源码。
  const scripts = npmScripts();
  const writing = units.filter((unit) => writesSource(unit, scripts));
  const executing = units.filter((unit) => !writesSource(unit, scripts));
  if (writing.length > 0 && !brief) {
    console.log(
      `[gate] 先执行 ${writing.length} 项会改写源码的项（独占，不与编译并发）`,
    );
  }
  for (const unit of writing) await report(unit, "[改写]");

  const lanes = parallel ? splitLanes(executing, scripts) : null;
  const concurrent = Boolean(
    lanes && lanes.cargo.length > 0 && lanes.other.length > 0,
  );
  if (concurrent) {
    if (!brief) {
      console.log(
        `[gate] 并行执行：cargo 车道 ${lanes.cargo.length} 次调用 ∥ ` +
          `其它车道 ${lanes.other.length} 次调用`,
      );
    }
    const tags = { cargo: "[cargo]", other: "[其它]" };
    await Promise.all(
      Object.entries(lanes).map(async ([lane, laneUnits]) => {
        for (const unit of laneUnits) await report(unit, tags[lane]);
      }),
    );
  } else {
    for (const unit of executing) await report(unit);
  }
  // 合并组内的成员可能被别的项插开，返回时按原计划顺序重排，
  // 让失败计数、错误落盘编号与计划清单一一对应
  return items.map((item) => byItem.get(item)).filter(Boolean);
}

function invalidHint(inv, affected) {
  if (inv.workspaceWide) return "workspace 级";
  if (inv.features) return "特性开关";
  if (affected.size > 0) return `${affected.size} 个包`;
  return "无编译失效";
}

// 命中门要能定位到「是哪个信号、哪个文件触发的」，否则只能靠猜
function gateHintOf(hit) {
  if (hit.size === 0) return "无";
  return [...hit.entries()]
    .map(([gate, info]) => {
      const file = String(info.file ?? "").replace(/^src-tauri\//, "");
      return `${gate}（${info.signal} · ${file}）`;
    })
    .join("、");
}

async function main() {
  const opts = parseArgs(process.argv.slice(2));
  // 先清掉上次的错误详情：崩溃在写盘前也不会留下过期文件被误读
  fs.rmSync(path.join(ROOT, ERROR_FILE), { force: true });
  // `--show` 不带值时当作「列出可用段落」，方便调用方自查而不必猜名字
  if (opts.show === "") {
    console.log(
      `[gate] 可用输出段落（--show 逗号分隔，all=全部）：\n` +
        PLAN_SECTIONS.map((key) => `   - ${key}：${SECTION_LABEL[key]}`).join(
          "\n",
        ) +
        `\n默认简洁段落：${BRIEF_SECTIONS.join("、")}\n` +
        `配合 --json 时只输出对应键，可用 --out <文件> 落到磁盘。`,
    );
    return 0;
  }
  if (opts.out && !opts.json) {
    return failWith(
      "参数错误",
      "[gate] --out 只用于 --json 输出，文本模式请直接重定向",
    );
  }
  // 清单不设缺省值：写错阶段号时拿别的清单去解析只会跑错项，宁可停下要路径
  if (opts.wave && !opts.text) {
    return failWith("参数错误", [
      "[gate] --wave 需要同时给出清单文件：node scripts/gate.mjs <清单文件> --wave <批次号>",
    ]);
  }
  const unknown = (opts.sections ?? []).filter(
    (name) => !PLAN_SECTIONS.includes(name),
  );
  if (unknown.length > 0) {
    return failWith("未知输出段落", [
      `[gate] 未知输出段落：${unknown.join("、")}`,
      "可用段落：",
      ...PLAN_SECTIONS.map((key) => `   - ${key}：${SECTION_LABEL[key]}`),
    ]);
  }
  const changes = collectChanges(opts.base);
  const metadata = cargoMetadata();
  const dirs = metadata ? packageDirs(metadata, ROOT) : [];
  const edges = metadata ? reverseEdges(metadata) : new Map();
  const files = changes.map((change) => change.file);
  const inv = invalidation(files);
  const affected = affectedPackages(files, dirs, edges, inv);
  const hit = classifyDiff(changes, {
    packageOf: (file) => ownerOf(file, dirs),
    dependents: edges,
  });
  const packages = new Set((metadata?.packages ?? []).map((pkg) => pkg.name));

  const raw = readAcceptanceText(opts.text);
  const acceptance = selectAcceptItems(raw, { wave: opts.wave });
  if (opts.wave && !acceptance.found) {
    return failWith("阶段不存在", [
      `[gate] 清单 ${opts.text} 中找不到阶段「${opts.wave}」，可用阶段：`,
      ...acceptance.titles.map((title) => `   - ${title}`),
    ]);
  }
  // 执行块写错就停下报错，不猜、不跳过：静默少跑一项比直接失败更危险
  if (acceptance.errors.length > 0) {
    return failWith(`验收声明有误（${opts.text}）`, [
      `[gate] 验收声明有误 ${acceptance.errors.length} 处（${opts.text}）：`,
      ...acceptance.errors
        .slice()
        .sort((left, right) => left.line - right.line)
        .map((error) => `   第 ${error.line} 行：${error.message}`),
      "格式见 scripts/gate/core.mjs 顶部注释：```gate-accept 块内 `- ` 起条目，字段 name/run/cwd/manual/note",
    ]);
  }
  const external = acceptance.items.flatMap((item) =>
    canonicalize(
      {
        ...item,
        label: item.manual ? "人工确认" : (item.name ?? "外部命令"),
      },
      { packages },
    ),
  );
  const probes = gateItems(hit, { affected });
  const tracked = trackedFiles();
  const testFiles = new Set(
    [...tracked].filter((file) => /\.test\.(?:ts|tsx|mjs)$/.test(file)),
  );
  const rustTestFiles = new Set(
    [...tracked].filter((file) =>
      /^src-tauri\/(?:crates\/[^/]+\/)?tests\/[^/]+\.rs$/.test(file),
    ),
  );
  const textOf = (file) =>
    changes.find((change) => change.file === file)?.text ?? "";
  const selection = opts.tests
    ? testSelection(files, {
        packageOf: (file) => ownerOf(file, dirs),
        testFiles,
        rustTestFiles,
        textOf,
      })
    : null;
  const tests = selectionItems(selection);
  const { kept, drop } = dedupe([...external, ...probes, ...tests]);

  const cold = opts.cold ?? !hasBuildCache();
  const costCtx = {
    invalidation: inv,
    affected,
    totalPackages: metadata?.packages.length ?? 0,
    changes,
    cold,
  };
  const timings = opts.learn ? readTimings() : {};
  const items = applyTimings(estimateAll(kept, costCtx), timings);
  const measuredCount = items.filter((item) => item.measured).length;
  const planResult = plan(items, { mode: opts.mode, budget: opts.budget });
  for (const entry of drop) {
    planResult.blocked.push({
      ...entry,
      runnable: false,
      reason: entry.dropped,
    });
  }

  const ctx = {
    changes,
    changedLines: countChangedLines(changes),
    invalidHint: invalidHint(inv, affected),
    gateHint: gateHintOf(hit),
    budget: opts.budget,
    selection,
    measured: measuredCount,
    totalItems: items.length,
    cold,
    overshoot: planResult.overshoot ?? 0,
    acceptance: {
      file: opts.text ?? null,
      wave: opts.wave ?? null,
      title: acceptance.title ?? null,
      source: acceptance.source,
      items: acceptance.items.length,
    },
  };

  if (opts.json) {
    const payload = {
      // 只给文件名与新增行数：把改动正文塞进 JSON 会让输出远超终端容量
      // （未跟踪文件等于整篇内容），调用方需要正文时按 file 自行读取。
      changes: changes.map((change) => ({
        file: change.file,
        added: change.text ? change.text.split("\n").length : 0,
      })),
      invalidation: {
        workspaceWide: inv.workspaceWide,
        features: inv.features,
        affected: [...affected],
      },
      gates: [...hit.keys()],
      acceptance: ctx.acceptance,
      gateHits: [...hit.entries()].map(([gate, info]) => ({
        gate,
        signal: info.signal,
        file: info.file,
        text: info.text,
      })),
      cost: { cold, basis: cold ? "冷编译" : "增量缓存" },
      tests: {
        cargo: selection?.cargo ?? [],
        vitest: selection?.vitest ?? [],
        vitestFull: selection?.vitestFull ?? false,
        unmatched: selection?.unmatched ?? [],
        crateRoot: selection?.crateRoot ?? [],
      },
      selected: planResult.selected,
      deferred: planResult.deferred,
      blocked: planResult.blocked,
      uncovered: planResult.uncovered,
      overshoot: planResult.overshoot ?? 0,
    };
    // --show 同样作用于 JSON：只保留被选中段落对应的键，脚本侧不必再裁字段
    const keys = opts.sections
      ? Object.keys(payload).filter((key) =>
          opts.sections.some((section) =>
            SECTION_JSON_KEYS[section]?.includes(key),
          ),
        )
      : Object.keys(payload);
    const trimmed = Object.fromEntries(keys.map((key) => [key, payload[key]]));
    const body = `${JSON.stringify(trimmed, null, 2)}\n`;
    if (opts.out) {
      const outPath = path.resolve(ROOT, opts.out);
      fs.mkdirSync(path.dirname(outPath), { recursive: true });
      fs.writeFileSync(outPath, body, "utf8");
      const rel = path.relative(ROOT, outPath).split(path.sep).join("/");
      console.log(
        `[gate] 已写入 ${rel}（${keys.length} 个键 / ${body.length} 字节）`,
      );
      return 0;
    }
    // 全量 JSON 常常超出终端可视范围：先提醒一句，别让人以为输出被截断
    const lineCount = body.split("\n").length - 1;
    if (lineCount > 60) {
      console.error(
        `[gate] JSON 共 ${lineCount} 行，终端可能看不全；用 --out <文件> 落盘，或 --show 只取需要的段落`,
      );
    }
    console.log(body.replace(/\n$/, ""));
    return 0;
  }

  printPlan(planResult, ctx, {
    showOptions: opts.dryRun,
    brief: opts.brief,
    sections: opts.sections,
  });

  const runnable = items.filter((item) => item.runnable !== false);
  if (runnable.length === 0) {
    console.log("[gate] 无待执行项");
    return planResult.blocked.length === 0 ? 0 : 2;
  }

  // 交互只在显式 `--pick` 时发生：TTY 不等于「有人在看」，
  // agent / 管道 / IDE 任务里 stdin 也常常是 TTY，默认弹提示会把调用方卡住。
  const interactive = opts.pick && process.stdin.isTTY && !opts.yes;

  // 执行前护栏：命令一旦 spawn 就无法收回，所以在计划定稿后、执行前再校验一次。
  // 自指涉（执行项里再调 gate）会递归执行整批条目，写错的危险命令会直接改仓库，
  // 两者都不该「先跑起来再说」。dry-run 也照报，让问题在动手前就暴露。
  const verdicts = new Map();
  for (const item of runnable) {
    verdicts.set(item, guardCommand(item, { root: ROOT }));
  }
  const rejectedOf = (list) =>
    list
      .filter((item) => !verdicts.get(item)?.ok)
      .map((item) => ({ item, reason: verdicts.get(item)?.reason }));
  const rejectedAll = rejectedOf(runnable);
  if (rejectedAll.length > 0) {
    const lines = [
      `[gate] 护栏拒绝 ${rejectedAll.length} 项（不会执行）：`,
      ...rejectedAll.map(
        ({ item, reason }) => `   - ${itemTitle(item)}：${reason}`,
      ),
    ];
    console.error(lines.join("\n"));
    noteError("护栏拒绝", lines);
  }
  if (opts.dryRun) return rejectedAll.length > 0 ? 2 : 0;

  let selected = planResult.selected;
  if (opts.mode === "all") {
    selected = runnable;
  } else if (interactive) {
    selected = await choose(
      planResult.ranked ?? runnable,
      planResult.selected,
      opts.pickTimeout * 1000,
    );
    if (selected === PICK_TIMEOUT) {
      return failWith("交互超时", [
        `[gate] 交互选择 ${opts.pickTimeout}s 内无输入，已退出（未执行任何项）：`,
        "   人工选择：--pick；无人值守：--yes（预算默认）/ --all（全跑）",
      ]);
    }
  } else if (!opts.yes) {
    return failWith("需要确认", [
      "[gate] 未指定执行范围，未执行任何项：",
      "   --yes     按预算选择跑默认集合",
      "   --all     跑全部可执行项",
      "   --pick    在终端里逐项勾选（仅 TTY，默认 60s 无输入即退出）",
      "   --dry-run 只看计划不动手",
    ]);
  }

  // 被拒项不算执行、也不算通过，从选中集里摘掉后单独计数
  const rejected = rejectedOf(selected);
  const safe = selected.filter((item) => verdicts.get(item)?.ok);
  if (safe.length === 0) {
    return failWith("无可执行项", "[gate] 无可执行项：选中的项全部被护栏拒绝");
  }

  const results = await runAll(safe, {
    verbose: opts.verbose,
    brief: opts.brief,
    merge: opts.merge,
    parallel: opts.parallel,
  });
  if (opts.learn) {
    const next = learnTimings(timings, results);
    if (shouldPersistTimings(timings, next)) {
      writeTimings(next);
      console.log(
        `[gate] 已更新耗时清单 ${TIMINGS_FILE}（${Object.keys(next).length} 项）`,
      );
    } else if (results.length > 0 && !opts.brief) {
      console.log("[gate] 耗时清单变化未超阈值，本次不写盘");
    }
  }
  const failed = results.filter((result) => !result.ok);
  // `deferred` 本身就是「可执行但没选中」的那部分，再叠加
  // runnable - selected 会把同一批项数两遍，这里只保留后者。
  // `dropped` 项是被更强的等价项覆盖（那条已经跑过），不算跳过；
  // 只有真跑不了（占位参数 / 需人工 / 会改工作区）才计入。
  const unrunnable = planResult.blocked.filter((item) => !item.dropped);
  const skipped =
    runnable.length -
    selected.length +
    rejected.length +
    unrunnable.length +
    planResult.uncovered.length;

  // 无论这批是全部通过还是中途失败 / 有跳过，都原地替换清单里的结果行，
  // 让「跑过但没留痕」不再发生；未通过时状态里会写明失败 / 跳过各几项。
  recordGateResult({
    opts,
    acceptance,
    results,
    changes,
    failed: failed.length,
    skipped,
  });

  if (failed.length === 0 && skipped === 0) {
    console.log(
      "[gate] 完整验收通过" +
        (planResult.blocked.length > 0
          ? `（${planResult.blocked.length} 项已被等价命令覆盖）`
          : ""),
    );
    return 0;
  }
  console.log(
    `[gate] 未完整验收：失败 ${failed.length}，跳过 ${skipped}` +
      (failed.length > 0 ? "" : "（有跳过项，不能记为通过）"),
  );
  // 失败输出在终端只留摘录，完整的关键行同时落盘，方便事后逐条修
  if (failed.length > 0) {
    noteError(
      `失败项（${failed.length} 项）`,
      failed.flatMap((result) => [
        `### ${itemTitle(result.item)}（exit ${result.code}）`,
        "",
        "```",
        extractFailures(result.out, result.item.kind, 200),
        "```",
        "",
      ]),
    );
  }
  return failed.length > 0 ? 1 : 2;
}

main()
  .then((code) => {
    flushErrorNotes();
    process.exit(code);
  })
  .catch((error) => {
    const message = `[gate] 异常：${error?.message ?? error}`;
    console.error(message);
    noteError("运行异常", [message, "", "```", error?.stack ?? "", "```"]);
    flushErrorNotes();
    process.exit(1);
  });
