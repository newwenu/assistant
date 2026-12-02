import "../test-runner-guard.mjs";
import path from "node:path";
import { describe, expect, it } from "vitest";
import {
  GATE_CATALOG,
  GATE_RESULT_NOTE,
  affectedPackages,
  applyTimings,
  canonicalize,
  classifyDiff,
  compileFactor,
  countChangedLines,
  dedupe,
  estimateAll,
  estimateCost,
  extractFailures,
  findLegacyAcceptance,
  formatGateResult,
  gateItems,
  guardCommand,
  LEGACY_HINT,
  inferKind,
  invalidation,
  isMutating,
  learnTiming,
  learnTimings,
  loadTimings,
  mergeCargoTestRuns,
  mergeVitestUnits,
  npmScriptName,
  ownedPackages,
  ownerOf,
  packageDirs,
  parseAcceptBlocks,
  parseCargoTestCmd,
  parseCargoTestSections,
  parseVitestCmd,
  parseVitestSections,
  plan,
  pruneTimings,
  referencedPackages,
  relatedTests,
  replaceGateResult,
  resultSignature,
  resultWave,
  reverseClosure,
  reverseEdges,
  scriptReachesCargo,
  selectAcceptItems,
  selectByBudget,
  selectionItems,
  shouldPersistTimings,
  splitLanes,
  splitMergedRun,
  stripAnsi,
  summarize,
  summarizeOutput,
  testSelection,
  tierOf,
  unitLane,
  writesSource,
} from "./core.mjs";

const PKG_SET = new Set([
  "assistant-app",
  "assistant-protocol",
  "assistant-config",
]);

function dirs() {
  return [
    { name: "assistant-config", dir: "src-tauri/crates/assistant-config" },
    { name: "assistant-protocol", dir: "src-tauri/crates/assistant-protocol" },
    { name: "assistant-app", dir: "src-tauri" },
  ];
}

describe("findLegacyAcceptance", () => {
  const DOC = [
    "# I69 任务清单",
    "",
    "## R1 — 模板 schema v1（I69 §4.2 / DU2）",
    "",
    "- [x] 说明里也有命令 `cargo test -p assistant-app`",
    "",
    "> 验收：`cargo test -p assistant-orchestrator`；`npm run contract:check`。",
    "",
    "## R2 — 持久化与崩溃收口（I69 §4.3 / DU3）",
    "",
    "- [x] 台账写失败 `cargo test -p assistant-storage` 只是描述",
    "",
    "> 验收：`cargo test -p assistant-storage`。",
  ].join("\n");

  it("只认声明行，正文里的命令不算", () => {
    const found = findLegacyAcceptance(DOC);
    expect(found.map((entry) => entry.line)).toEqual([7, 13]);
    expect(found[0].section).toContain("R1");
    expect(found[1].section).toContain("R2");
  });

  it("全角与半角冒号都认", () => {
    expect(findLegacyAcceptance("> 验收：`cargo test`")[0].line).toBe(1);
    expect(findLegacyAcceptance("> 验收: `cargo test`")[0].line).toBe(1);
  });
});

describe("parseAcceptBlocks", () => {
  const BLOCK_DOC = [
    "# 清单",
    "",
    "## R5 — 前端接缝与断线补齐（DU6）",
    "",
    "```gate-accept",
    "- name: 编排集成测试",
    "  run: cargo test -p assistant-orchestrator --test compile",
    "- name: 前端用例",
    "  run: npx vitest run src/features/orchestration/",
    "  cwd: .",
    "- name: 画布空态人工核对",
    "  manual: true",
    "  note: 打开画布确认空态与断线提示符合 I69b §4",
    "```",
  ].join("\n");

  it("按条目取 run 原值，cargo 默认在 src-tauri 执行", () => {
    const { blocks, errors } = parseAcceptBlocks(BLOCK_DOC);
    expect(errors).toHaveLength(0);
    expect(blocks).toHaveLength(1);
    expect(blocks[0].section).toContain("R5");
    const [cargo, vitest, manual] = blocks[0].items;
    expect(cargo).toMatchObject({
      name: "编排集成测试",
      cmd: "cargo test -p assistant-orchestrator --test compile",
      cwd: "src-tauri",
      runnable: true,
    });
    expect(vitest).toMatchObject({
      cmd: "npx vitest run src/features/orchestration/",
      cwd: ".",
    });
    expect(manual).toMatchObject({
      manual: true,
      runnable: false,
      reason: "需人工",
    });
  });

  it("命令原样保留分号与英文括号，不再被切段", () => {
    const doc = [
      "```gate-accept",
      '- run: node -e "process.exit(0)"; echo done',
      "```",
    ].join("\n");
    const { blocks, errors } = parseAcceptBlocks(doc);
    expect(errors).toHaveLength(0);
    expect(blocks[0].items[0].cmd).toBe('node -e "process.exit(0)"; echo done');
  });

  it("字段写错带行号报错，不静默跳过", () => {
    const doc = ["```gate-accept", "- name: 缺 run", "```"].join("\n");
    const { blocks, errors } = parseAcceptBlocks(doc);
    expect(blocks[0].items).toHaveLength(0);
    expect(errors).toHaveLength(0);
    expect(blocks[0].errors[0]).toMatchObject({ line: 2 });
    expect(blocks[0].errors[0].message).toContain("缺少 run");
  });

  it("未知字段与重复字段都报错", () => {
    const doc = [
      "```gate-accept",
      "- run: cargo test",
      "  cmd: cargo clippy",
      "```",
    ].join("\n");
    const { blocks } = parseAcceptBlocks(doc);
    expect(blocks[0].errors[0].message).toContain("未知字段 cmd");
    const dup = [
      "```gate-accept",
      "- run: cargo test",
      "  run: cargo clippy",
      "```",
    ].join("\n");
    const parsed = parseAcceptBlocks(dup);
    expect(parsed.blocks[0].errors[0].message).toContain("重复");
  });

  it("围栏未闭合按结构性错误上报", () => {
    const doc = "```gate-accept\n- run: cargo test\n";
    const { errors } = parseAcceptBlocks(doc);
    expect(errors[0].message).toContain("未闭合");
  });

  it("run 整体包反引号时剥离，不支持的执行器标记不可执行", () => {
    const doc = [
      "```gate-accept",
      "- run: `cargo fmt --check`",
      "- run: powershell -NoProfile -Command ls",
      "```",
    ].join("\n");
    const { blocks } = parseAcceptBlocks(doc);
    expect(blocks[0].items[0].cmd).toBe("cargo fmt --check");
    expect(blocks[0].items[1]).toMatchObject({ runnable: false });
    expect(blocks[0].items[1].reason).toContain("不支持的执行器");
  });

  it("eslint 可作为执行器，--fix 原样保留", () => {
    const doc = [
      "```gate-accept",
      "- name: 修复 lint",
      "  run: eslint . --fix --max-warnings 0",
      "```",
    ].join("\n");
    const { blocks, errors } = parseAcceptBlocks(doc);
    expect(errors).toEqual([]);
    expect(blocks[0].items[0]).toMatchObject({
      cmd: "eslint . --fix --max-warnings 0",
      cwd: ".",
      runnable: true,
    });
  });
});

describe("selectAcceptItems", () => {
  const DOC = [
    "## R5 — 前端接缝（DU6）",
    "",
    "```gate-accept",
    "- run: npx vitest run src/features/orchestration/",
    "```",
    "",
    "## R6 — 后续",
    "",
    "```gate-accept",
    "wave: R6",
    "- run: npm run typecheck",
    "```",
  ].join("\n");

  it("--wave 命中所在标题或块级 wave", () => {
    const bySection = selectAcceptItems(DOC, { wave: "R5" });
    expect(bySection).toMatchObject({ found: true, source: "block" });
    expect(bySection.items.map((item) => item.cmd)).toEqual([
      "npx vitest run src/features/orchestration/",
    ]);
    const byWave = selectAcceptItems(DOC, { wave: "R6" });
    expect(byWave.items.map((item) => item.cmd)).toEqual(["npm run typecheck"]);
  });

  it("只报命中块的错误，别的阶段写错不影响本阶段", () => {
    const doc = [
      "## R5 — 好块",
      "```gate-accept",
      "- run: cargo test",
      "```",
      "## R6 — 坏块",
      "```gate-accept",
      "- name: 缺 run",
      "```",
    ].join("\n");
    expect(selectAcceptItems(doc, { wave: "R5" }).errors).toHaveLength(0);
    expect(selectAcceptItems(doc, { wave: "R6" }).errors).toHaveLength(1);
  });

  it("旧版 `> 验收：` 不再解析，只报带行号的改写提示", () => {
    const legacy = selectAcceptItems(
      "## R2 — x\n\n> 验收：`cargo test -p foo`。\n",
      { wave: "R2" },
    );
    expect(legacy).toMatchObject({ found: true, source: "none" });
    expect(legacy.items).toHaveLength(0);
    expect(legacy.errors).toEqual([{ line: 3, message: LEGACY_HINT }]);
  });

  it("阶段存在但没有块时照常返回空条目，不退回全文扫命令", () => {
    const doc = [
      "## R6 — 只有正文",
      "",
      "- [ ] 正文里提到 `cargo test -p bar`，但没写验收声明",
    ].join("\n");
    const result = selectAcceptItems(doc, { wave: "R6" });
    expect(result).toMatchObject({ found: true, source: "none" });
    expect(result.items).toHaveLength(0);
    expect(result.errors).toHaveLength(0);
  });

  it("旧写法按阶段隔离：别的阶段没改完不影响本阶段", () => {
    const doc = [
      "## R4 — 旧写法",
      "",
      "> 验收：`cargo test -p foo`。",
      "",
      "## R5 — 新写法",
      "",
      "```gate-accept",
      "- run: npx vitest run",
      "```",
    ].join("\n");
    const r4 = selectAcceptItems(doc, { wave: "R4" });
    expect(r4.errors).toEqual([{ line: 3, message: LEGACY_HINT }]);
    expect(r4.items).toHaveLength(0);
    const r5 = selectAcceptItems(doc, { wave: "R5" });
    expect(r5.source).toBe("block");
    expect(r5.items.map((item) => item.cmd)).toEqual(["npx vitest run"]);
    expect(r5.errors).toHaveLength(0);
  });

  it("阶段号大小写、纯数字与 DU 编号都能命中同一段", () => {
    const doc = [
      "## R2 — 持久化（I69 §4.3 / DU3）",
      "```gate-accept",
      "- run: cargo test -p assistant-storage",
      "```",
    ].join("\n");
    for (const wave of ["r2", "2", "DU3", "du3"]) {
      expect(selectAcceptItems(doc, { wave }).title).toContain("R2");
    }
  });

  it("阶段不存在时 found=false 并给出可用标题", () => {
    const missing = selectAcceptItems(DOC, { wave: "R9" });
    expect(missing.found).toBe(false);
    expect(missing.titles.length).toBeGreaterThan(0);
  });
});

describe("guardCommand", () => {
  // 基准必须是绝对路径：写成 Windows 字面量（如 G:\repo）在 POSIX 上会被
  // `path.resolve` 当成相对路径拼到 cwd 下，护栏就会把合法 cwd 误判成「越出仓库」。
  const root = path.resolve("repo-fixture");

  it("正常验收命令放行", () => {
    expect(
      guardCommand(
        { cmd: "cargo test -p assistant-storage", cwd: "src-tauri" },
        { root },
      ),
    ).toMatchObject({ ok: true });
    expect(
      guardCommand(
        { cmd: "npx vitest run src/features/orchestration/" },
        { root },
      ),
    ).toMatchObject({ ok: true });
  });

  it("自指涉直接拒绝，避免清单递归调用 gate 自己", () => {
    const selfRef = guardCommand(
      {
        cmd: "node scripts/gate.mjs docs/store/I69-agent-orchestration-tasklist.md R5 --yes",
      },
      { root },
    );
    expect(selfRef).toMatchObject({ ok: false });
    expect(selfRef.reason).toContain("自指涉");
    expect(
      guardCommand({ cmd: "node scripts/gate/core.mjs" }, { root }).ok,
    ).toBe(false);
    expect(
      guardCommand({ cmd: "node scripts/gate/cli.mjs" }, { root }).ok,
    ).toBe(false);
  });

  it("改动仓库状态的命令一律拒绝", () => {
    for (const cmd of [
      "git commit -m x",
      "git push origin main",
      "rm -rf src",
      "npm install lodash",
      "cargo publish",
      "cargo test > out.txt",
    ]) {
      expect(guardCommand({ cmd }, { root }).ok, cmd).toBe(false);
    }
    // 2>&1 是读取输出，不是写文件
    expect(guardCommand({ cmd: "cargo test 2>&1" }, { root }).ok).toBe(true);
  });

  it("cwd 越出仓库、空命令、占位参数、引号不配对都拒绝", () => {
    expect(
      guardCommand({ cmd: "npm run typecheck", cwd: "../elsewhere" }, { root })
        .reason,
    ).toContain("越出仓库");
    expect(guardCommand({ cmd: "   " }, { root }).reason).toBe("命令为空");
    expect(guardCommand({ cmd: "cargo test -p <crate>" }, { root }).ok).toBe(
      false,
    );
    expect(
      guardCommand({ cmd: 'node -e "console.log(1)' }, { root }).reason,
    ).toContain("引号");
  });
});

describe("canonicalize", () => {
  it("npm run lint 原样执行，不改写为 lint:fix", () => {
    const [item] = canonicalize({
      id: "external",
      source: "external",
      cmd: "npm run lint",
      cwd: ".",
      asserts: [],
      manual: false,
      runnable: true,
    });
    expect(item).toMatchObject({
      id: "external",
      cmd: "npm run lint",
      kind: "eslint",
      runnable: true,
    });
  });

  it("cargo fmt 直接修复，显式 --check 仍按只读校验，cargo test --test 补上包名", () => {
    const [fmt] = canonicalize({
      cmd: "cargo fmt",
      runnable: true,
      manual: false,
    });
    expect(fmt).toMatchObject({ cmd: "cargo fmt --all", runnable: true });
    const [fmtAll] = canonicalize({
      cmd: "cargo fmt --all",
      runnable: true,
      manual: false,
    });
    expect(fmtAll.cmd).toBe("cargo fmt --all");
    const [check] = canonicalize({
      cmd: "cargo fmt --all -- --check",
      runnable: true,
      manual: false,
    });
    expect(check.cmd).toBe("cargo fmt --all -- --check");
    const [test] = canonicalize({
      cmd: "cargo test --test protocol_bindings",
      runnable: true,
      manual: false,
    });
    expect(test.cmd).toBe(
      "cargo test -p assistant-app --test protocol_bindings",
    );
  });

  it("要求干净工作区的修复工具一律拦截，--allow-dirty 不豁免", () => {
    for (const cmd of [
      "cargo clippy --fix",
      "cargo fix",
      "cargo fix --edition",
    ]) {
      const [item] = canonicalize({ cmd, runnable: true, manual: false });
      expect(item, cmd).toMatchObject({
        runnable: false,
        reason: "要求干净工作区（会重写源码）",
      });
    }
    // --allow-dirty 正是绕开干净基线保护、改写源码的开关，写了也不能放行
    const [dirty] = canonicalize({
      cmd: "cargo fix --allow-dirty",
      runnable: true,
      manual: false,
    });
    expect(dirty.runnable).toBe(false);
  });

  it("格式化与 lint 修复不要求干净基线，照常执行", () => {
    const [item] = canonicalize({
      cmd: "eslint . --fix --max-warnings 0",
      runnable: true,
      manual: false,
    });
    expect(item).toMatchObject({
      cmd: "eslint . --fix --max-warnings 0",
      kind: "eslint",
      runnable: true,
    });
    for (const cmd of [
      "npm run lint:fix",
      "cargo fmt --all",
      "prettier --write src",
      "npx eslint src --fix",
    ]) {
      expect(isMutating(cmd), cmd).toBe(false);
    }
    // 会丢弃工作区已有内容的命令与 --fix 无关，仍然拦
    expect(isMutating("git checkout -- .")).toBe(true);
    expect(isMutating("cargo clean")).toBe(true);
  });

  it("未知包标为不可执行，拼写相近时给出建议", () => {
    const [item] = canonicalize(
      {
        cmd: "cargo test -p assistant-protocol-",
        runnable: true,
        manual: false,
      },
      { packages: PKG_SET },
    );
    expect(item.runnable).toBe(false);
    expect(item.reason).toContain("assistant-protocol");
  });

  it("已知包保持可执行", () => {
    const [item] = canonicalize(
      {
        cmd: "cargo test -p assistant-protocol --test protocol_bindings",
        runnable: true,
        manual: false,
      },
      { packages: PKG_SET },
    );
    expect(item.runnable).toBe(true);
  });
});

describe("referencedPackages", () => {
  it("同时识别 -p 与 --package", () => {
    expect(referencedPackages("cargo test -p a --package b -p c")).toEqual([
      "a",
      "b",
      "c",
    ]);
  });
});

describe("车道划分", () => {
  const scripts = {
    "contract:gen:commands":
      "cd src-tauri && cargo test -p assistant-app --test command_contract",
    "contract:gen":
      "npm run contract:gen:vault && npm run contract:gen:commands",
    "contract:check": "node scripts/contract-check.mjs",
    "lint:fix": "eslint . --fix",
    test: "vitest run",
  };
  const unitOf = (cmd, kind) => ({
    cmd,
    cwd: ".",
    kind,
    members: [{ cmd, kind }],
    merged: false,
  });

  it("npm script 名解析", () => {
    expect(npmScriptName("npm run contract:gen:commands")).toBe(
      "contract:gen:commands",
    );
    expect(npmScriptName("npm run lint:fix -- --rule x")).toBe("lint:fix");
    expect(npmScriptName("npm test")).toBeNull();
    expect(npmScriptName("npx vitest run a.test.ts")).toBeNull();
    expect(npmScriptName("cargo test -p x")).toBeNull();
  });

  it("script 里直接或间接出现 cargo 才算 cargo 车道", () => {
    expect(scriptReachesCargo("contract:gen:commands", scripts)).toBe(true);
    expect(scriptReachesCargo("contract:gen", scripts)).toBe(true);
    expect(scriptReachesCargo("contract:check", scripts)).toBe(false);
    expect(scriptReachesCargo("lint:fix", scripts)).toBe(false);
    expect(scriptReachesCargo("missing", scripts)).toBe(false);
    expect(scriptReachesCargo(null, scripts)).toBe(false);
  });

  it("script 循环引用不会递归失控", () => {
    const cyclic = { a: "npm run b", b: "npm run a" };
    expect(scriptReachesCargo("a", cyclic)).toBe(false);
  });

  it("cargo 类 kind 与间接 cargo 都进 cargo 车道", () => {
    expect(
      unitLane(unitOf("cargo test -p x --lib", "cargo-test"), scripts),
    ).toBe("cargo");
    expect(unitLane(unitOf("cargo clippy", "cargo-clippy"), scripts)).toBe(
      "cargo",
    );
    expect(
      unitLane(unitOf("npm run contract:gen:commands", "node"), scripts),
    ).toBe("cargo");
    expect(
      unitLane(unitOf("npx vitest run a.test.ts", "vitest"), scripts),
    ).toBe("other");
    expect(unitLane(unitOf("node scripts/x.mjs", "node"), scripts)).toBe(
      "other",
    );
    expect(unitLane(unitOf("npm run lint:fix", "eslint"), scripts)).toBe(
      "other",
    );
  });

  it("按车道分组且车道内保持原顺序", () => {
    const units = [
      unitOf("npx vitest run a.test.ts", "vitest"),
      unitOf("cargo test -p x --lib", "cargo-test"),
      unitOf("npm run contract:gen:commands", "node"),
      unitOf("node scripts/x.mjs", "node"),
      unitOf("cargo test -p y --lib", "cargo-test"),
    ];
    const { cargo, other } = splitLanes(units, scripts);
    expect(cargo.map((unit) => unit.cmd)).toEqual([
      "cargo test -p x --lib",
      "npm run contract:gen:commands",
      "cargo test -p y --lib",
    ]);
    expect(other.map((unit) => unit.cmd)).toEqual([
      "npx vitest run a.test.ts",
      "node scripts/x.mjs",
    ]);
  });

  it("单车道时另一条为空，顺序与入参一致", () => {
    const units = [
      unitOf("cargo test -p x --lib", "cargo-test"),
      unitOf("cargo test -p y --lib", "cargo-test"),
    ];
    const lanes = splitLanes(units, scripts);
    expect(lanes.cargo).toHaveLength(2);
    expect(lanes.other).toEqual([]);
    expect(splitLanes([], scripts)).toEqual({ cargo: [], other: [] });
  });

  it("缺省没有 script 表时只看 kind 与命令行", () => {
    const units = [
      unitOf("cargo test -p x --lib", "cargo-test"),
      unitOf("npm run contract:gen:commands", "node"),
    ];
    const lanes = splitLanes(units);
    expect(lanes.cargo).toHaveLength(1);
    expect(lanes.other).toHaveLength(1);
  });
});

describe("改写源码判定", () => {
  const scripts = {
    "lint:fix": "eslint . --fix --cache",
    format: "prettier --write src scripts",
    "format:check": "prettier --check src scripts",
  };

  it("直接命令里带 --fix / --write 才算改写", () => {
    expect(writesSource({ cmd: "eslint . --fix" }, scripts)).toBe(true);
    expect(writesSource({ cmd: "prettier --write src" }, scripts)).toBe(true);
    expect(writesSource({ cmd: "eslint . --max-warnings 0" }, scripts)).toBe(
      false,
    );
    expect(writesSource({ cmd: "prettier --check src" }, scripts)).toBe(false);
  });

  it("cargo fmt 默认写文件，--check 只读", () => {
    expect(writesSource({ cmd: "cargo fmt --all" }, scripts)).toBe(true);
    expect(writesSource({ cmd: "cargo fmt --check" }, scripts)).toBe(false);
  });

  it("npm script 体里带 --fix / --write 也算改写", () => {
    expect(writesSource({ cmd: "npm run lint:fix" }, scripts)).toBe(true);
    expect(writesSource({ cmd: "npm run format" }, scripts)).toBe(true);
    expect(writesSource({ cmd: "npm run format:check" }, scripts)).toBe(false);
  });

  it("只读命令与未知 script 不算改写", () => {
    expect(writesSource({ cmd: "npm run typecheck" }, scripts)).toBe(false);
    expect(writesSource({ cmd: "cargo clippy --all-targets" }, scripts)).toBe(
      false,
    );
    expect(writesSource({ cmd: "npx vitest run a.test.ts" }, scripts)).toBe(
      false,
    );
    expect(writesSource({ cmd: "npm run missing" }, scripts)).toBe(false);
  });
});

describe("inferKind", () => {
  it.each([
    ["cargo fmt --all", "cargo-fmt"],
    ["cargo clippy --all-targets", "cargo-clippy"],
    ["cargo test -p x", "cargo-test"],
    ["cargo check --no-default-features", "cargo-check"],
    ["cargo build", "cargo-build"],
    ["vitest run", "vitest"],
    ["npx vitest run a.test.ts", "vitest"],
    ["npm test", "vitest"],
    ["npm run format:check", "format"],
    ["eslint . --max-warnings 0", "eslint"],
    ["npm run lint:fix", "eslint"],
    ["tsc -p tsconfig.json --noEmit", "typecheck"],
    ["node scripts/x.mjs", "node"],
  ])("%s -> %s", (cmd, kind) => {
    expect(inferKind(cmd)).toBe(kind);
  });

  it("canonicalize 给外部命令补 kind", () => {
    const [clippy] = canonicalize({
      cmd: "cargo clippy --all-targets",
      runnable: true,
      manual: false,
    });
    expect(clippy.kind).toBe("cargo-clippy");
  });
});
describe("dedupe", () => {
  it("contract:check 覆盖 contract:gen", () => {
    const { kept, drop } = dedupe([
      { cmd: "npm run contract:check" },
      { cmd: "npm run contract:gen" },
    ]);
    expect(kept.map((item) => item.cmd)).toEqual(["npm run contract:check"]);
    expect(drop[0].dropped).toContain("contract:check");
  });

  it("clippy 覆盖不带特性的 cargo check", () => {
    const { kept, drop } = dedupe([
      { cmd: "cargo clippy --all-targets" },
      { cmd: "cargo check -p assistant-app" },
    ]);
    expect(kept.map((item) => item.cmd)).toEqual([
      "cargo clippy --all-targets",
    ]);
    expect(drop[0].dropped).toBe("被 clippy 覆盖");
  });

  it("带特性的 cargo check 不会被 clippy 覆盖", () => {
    const { kept } = dedupe([
      { cmd: "cargo clippy --all-targets" },
      { cmd: "cargo check --no-default-features" },
    ]);
    expect(kept).toHaveLength(2);
  });

  it("整包测试覆盖单测试，全量 vitest 覆盖单文件", () => {
    const { kept } = dedupe([
      { cmd: "cargo test -p assistant-app" },
      { cmd: "cargo test -p assistant-app --test command_contract" },
      { cmd: "vitest run" },
      { cmd: "vitest run src/foo.test.ts" },
    ]);
    expect(kept.map((item) => item.cmd)).toEqual([
      "cargo test -p assistant-app",
      "vitest run",
    ]);
  });

  it("整包测试不覆盖名字只是前缀相同的别的包", () => {
    const { kept } = dedupe([
      { cmd: "cargo test -p assistant-app", cwd: "src-tauri" },
      {
        cmd: "cargo test -p assistant-app-extra --test x",
        cwd: "src-tauri",
      },
    ]);
    expect(kept.map((item) => item.cmd)).toEqual([
      "cargo test -p assistant-app",
      "cargo test -p assistant-app-extra --test x",
    ]);
  });

  it("同包但 cwd 不同的定向测试不被整包覆盖", () => {
    const { kept } = dedupe([
      { cmd: "cargo test -p assistant-app", cwd: "src-tauri" },
      { cmd: "cargo test -p assistant-app --test x", cwd: "elsewhere" },
    ]);
    expect(kept).toHaveLength(2);
  });

  it("同命令同 cwd 只保留一份", () => {
    const { kept, drop } = dedupe([
      { cmd: "npm run contract:check", cwd: "." },
      { cmd: "npm run contract:check", cwd: "." },
    ]);
    expect(kept).toHaveLength(1);
    expect(drop[0].dropped).toBe("重复命令");
  });
});

describe("合并执行", () => {
  const cargoItem = (pkg, target, extra = {}) => ({
    id: target ? `test:${pkg}:${target}` : `test:${pkg}:lib`,
    cmd: target
      ? `cargo test -p ${pkg} --test ${target}`
      : `cargo test -p ${pkg} --lib`,
    cwd: "src-tauri",
    kind: "cargo-test",
    cost: 1,
    ...extra,
  });

  it("parseCargoTestCmd 只认 -p + --lib/--test 的形态", () => {
    expect(parseCargoTestCmd("cargo test -p assistant-app --lib")).toEqual({
      pkg: "assistant-app",
      targets: ["lib"],
    });
    expect(
      parseCargoTestCmd("cargo test -p assistant-app --test a --test b"),
    ).toEqual({ pkg: "assistant-app", targets: ["a", "b"] });
    expect(parseCargoTestCmd("cargo test -p assistant-app")).toBe(null);
    expect(
      parseCargoTestCmd("cargo test -p assistant-app --all-features --lib"),
    ).toBe(null);
    expect(
      parseCargoTestCmd(
        "cargo test -p assistant-app --lib -- --test-threads=1",
      ),
    ).toBe(null);
    expect(parseCargoTestCmd("cargo test --test a")).toBe(null);
    expect(parseCargoTestCmd("cargo test -p assistant-app --test")).toBe(null);
    expect(parseCargoTestCmd("vitest run a.test.ts")).toBe(null);
  });

  it("同包同 cwd 的定向测试合并成一条，带 --no-fail-fast", () => {
    const items = [
      cargoItem("assistant-orchestrator", "validate"),
      {
        id: "test:vitest:related",
        cmd: "vitest run a.test.ts",
        kind: "vitest",
      },
      cargoItem("assistant-orchestrator", "serial_run"),
      cargoItem("assistant-orchestrator", null),
      cargoItem("assistant-storage", "db"),
    ];
    const units = mergeCargoTestRuns(items);
    expect(units.map((unit) => unit.members.length)).toEqual([3, 1, 1]);
    expect(units[0].merged).toBe(true);
    expect(units[0].cmd).toBe(
      "cargo test -p assistant-orchestrator --test validate --test serial_run --lib --no-fail-fast",
    );
    expect(units[1].cmd).toBe("vitest run a.test.ts");
    expect(units[2].cmd).toBe("cargo test -p assistant-storage --test db");
  });

  it("单成员保持原命令，cwd 不同不合并", () => {
    const units = mergeCargoTestRuns([
      cargoItem("assistant-app", "a"),
      cargoItem("assistant-app", "b", { cwd: "." }),
    ]);
    expect(units.map((unit) => unit.cmd)).toEqual([
      "cargo test -p assistant-app --test a",
      "cargo test -p assistant-app --test b",
    ]);
    expect(units.every((unit) => unit.merged === false)).toBe(true);
  });

  it("不可执行 / 人工项不参与合并", () => {
    const units = mergeCargoTestRuns([
      cargoItem("assistant-app", "a", { runnable: false }),
      cargoItem("assistant-app", "b"),
    ]);
    expect(units.map((unit) => unit.members.length)).toEqual([1, 1]);
  });

  it("parseCargoTestSections 按 Running 行切段并识别 lib", () => {
    const output = [
      "   Compiling assistant-orchestrator v0.1.0",
      "    Finished `test` profile [unoptimized] target(s) in 0.1s",
      "     Running unittests src\\lib.rs (target\\debug\\deps\\x.exe)",
      "running 0 tests",
      "test result: ok. 0 passed; 0 failed; 0 ignored; finished in 0.00s",
      "     Running tests\\validate.rs (target\\debug\\deps\\validate.exe)",
      "running 22 tests",
      "test result: ok. 22 passed; 0 failed; 0 ignored; finished in 0.05s",
      "   Doc-tests assistant_orchestrator",
    ].join("\n");
    const sections = parseCargoTestSections(output);
    expect(sections.map((section) => section.target)).toEqual([
      "lib",
      "validate",
      null,
    ]);
    expect(sections[1].text).toContain("22 passed");
  });

  it("splitMergedRun 按段归因：通过项各记自身耗时 + 启动开销均摊", () => {
    const unit = {
      cmd: "cargo test -p x --lib --test a --test b --no-fail-fast",
      kind: "cargo-test",
      merged: true,
      members: [cargoItem("x", null), cargoItem("x", "a"), cargoItem("x", "b")],
    };
    const output = [
      "     Running unittests src\\lib.rs (target\\debug\\deps\\x.exe)",
      "running 0 tests",
      "test result: ok. 0 passed; 0 failed; 0 ignored; finished in 0.00s",
      "     Running tests\\a.rs (target\\debug\\deps\\a.exe)",
      "running 1 test",
      "test result: ok. 1 passed; 0 failed; 0 ignored; finished in 0.10s",
      "     Running tests\\b.rs (target\\debug\\deps\\b.exe)",
      "running 1 test",
      "test result: ok. 1 passed; 0 failed; 0 ignored; finished in 0.20s",
    ].join("\n");
    const results = splitMergedRun(unit, {
      ok: true,
      code: 0,
      out: output,
      ms: 900,
    });
    expect(results.map((result) => result.ok)).toEqual([true, true, true]);
    expect(results.map((result) => result.item.id)).toEqual([
      "test:x:lib",
      "test:x:a",
      "test:x:b",
    ]);
    // 900ms - (0 + 100 + 200) = 600ms 均摊，每项 +200ms
    expect(results.map((result) => result.ms)).toEqual([200, 300, 400]);
  });

  it("splitMergedRun 单项失败只让该成员失败", () => {
    const unit = {
      cmd: "cargo test -p x --test a --test b --no-fail-fast",
      kind: "cargo-test",
      merged: true,
      members: [cargoItem("x", "a"), cargoItem("x", "b")],
    };
    const output = [
      "     Running tests\\a.rs (target\\debug\\deps\\a.exe)",
      "running 1 test",
      "test a_case ... FAILED",
      "test result: FAILED. 0 passed; 1 failed; 0 ignored; finished in 0.01s",
      "     Running tests\\b.rs (target\\debug\\deps\\b.exe)",
      "running 1 test",
      "test result: ok. 1 passed; 0 failed; 0 ignored; finished in 0.02s",
    ].join("\n");
    const results = splitMergedRun(unit, {
      ok: false,
      code: 101,
      out: output,
      ms: 500,
    });
    expect(results.map((result) => result.ok)).toEqual([false, true]);
    expect(results[0].out).toContain("a_case ... FAILED");
    expect(results[1].out).not.toContain("a_case");
    expect(results[0].code).toBe(101);
    expect(results[1].code).toBe(0);
  });

  it("splitMergedRun 编译失败时全部成员按失败上报", () => {
    const unit = {
      cmd: "cargo test -p x --test a --test b --no-fail-fast",
      kind: "cargo-test",
      merged: true,
      members: [cargoItem("x", "a"), cargoItem("x", "b")],
    };
    const results = splitMergedRun(unit, {
      ok: false,
      code: 101,
      out: "error[E0425]: cannot find value `nope` in this scope",
      ms: 400,
    });
    expect(results.map((result) => result.ok)).toEqual([false, false]);
    expect(results[0].out).toContain("error[E0425]");
    expect(results[1].out).toContain("未在输出中找到 b 的测试段");
  });

  it("splitMergedRun 单成员直接透传", () => {
    const item = cargoItem("x", "a");
    const results = splitMergedRun(
      { cmd: item.cmd, kind: item.kind, members: [item], merged: false },
      { ok: true, code: 0, out: "whatever", ms: 321 },
    );
    expect(results).toHaveLength(1);
    expect(results[0]).toMatchObject({ item, ok: true, code: 0, ms: 321 });
  });
});

describe("vitest 合并执行", () => {
  const vitestItem = (files, extra = {}) => ({
    id: `test:vitest:${files.join("_")}`,
    cmd: `vitest run ${files.join(" ")}`,
    cwd: ".",
    kind: "vitest",
    files,
    ...extra,
  });

  it("parseVitestCmd 只认带文件的 run 形态", () => {
    expect(parseVitestCmd("vitest run a.test.ts")).toEqual({
      prefix: "vitest",
      files: ["a.test.ts"],
    });
    expect(parseVitestCmd("npx vitest run a.test.ts b.test.ts")).toEqual({
      prefix: "npx vitest",
      files: ["a.test.ts", "b.test.ts"],
    });
    expect(parseVitestCmd("vitest run")).toBe(null);
    expect(parseVitestCmd("npm test")).toBe(null);
    expect(parseVitestCmd("vitest run a.test.ts -t foo")).toBe(null);
    expect(parseVitestCmd("vitest run --coverage a.test.ts")).toBe(null);
    expect(parseVitestCmd("cargo test -p x --lib")).toBe(null);
  });

  it("同 cwd 的多条 vitest 并成一条，文件去重保序", () => {
    const units = mergeVitestUnits(
      mergeCargoTestRuns([
        vitestItem(["a.test.ts"]),
        vitestItem(["b.test.ts", "a.test.ts"]),
        vitestItem(["c.test.ts"], { cwd: "src" }),
      ]),
    );
    expect(units.map((unit) => unit.members.length)).toEqual([2, 1]);
    expect(units[0].merged).toBe(true);
    expect(units[0].cmd).toBe("vitest run a.test.ts b.test.ts");
    expect(units[1].cmd).toBe("vitest run c.test.ts");
  });

  it("npx 与裸 vitest 可合并，沿用首项的写法", () => {
    const units = mergeVitestUnits(
      mergeCargoTestRuns([
        { ...vitestItem(["a.test.ts"]), cmd: "npx vitest run a.test.ts" },
        vitestItem(["b.test.ts"]),
      ]),
    );
    expect(units).toHaveLength(1);
    expect(units[0].cmd).toBe("npx vitest run a.test.ts b.test.ts");
  });

  it("裸 vitest run 与带开关的项不参与合并", () => {
    const units = mergeVitestUnits(
      mergeCargoTestRuns([
        { ...vitestItem([]), cmd: "vitest run" },
        vitestItem(["a.test.ts"]),
        { ...vitestItem(["b.test.ts"]), cmd: "vitest run b.test.ts -t foo" },
      ]),
    );
    expect(units.map((unit) => unit.merged)).toEqual([false, false, false]);
    expect(units.map((unit) => unit.cmd)).toEqual([
      "vitest run",
      "vitest run a.test.ts",
      "vitest run b.test.ts -t foo",
    ]);
  });

  it("parseVitestSections 按文件行切段并识别耗时单位", () => {
    const output = [
      " RUN  v5.0.3 G:/codeversion/assistant",
      "",
      " ✓ src/features/canvas/__tests__/geometry.test.ts (14 tests) 5ms",
      " ✓ scripts/gate/core.test.mjs (144 tests) 31ms",
      " ❯ src/features/orchestration/__tests__/draft.test.ts (3 tests | 1 failed) 1.20s",
      " Test Files  2 passed (3)",
    ].join("\n");
    const sections = parseVitestSections(output);
    expect(sections.map((section) => section.path)).toEqual([
      "src/features/canvas/__tests__/geometry.test.ts",
      "scripts/gate/core.test.mjs",
      "src/features/orchestration/__tests__/draft.test.ts",
    ]);
    expect(sections.map((section) => section.ms)).toEqual([5, 31, 1200]);
  });

  it("splitMergedRun 按文件行归因：失败只落在自己的成员", () => {
    const unit = {
      cmd: "vitest run a.test.ts b.test.ts",
      cwd: ".",
      kind: "vitest",
      merged: true,
      members: [vitestItem(["a.test.ts"]), vitestItem(["b.test.ts"])],
    };
    const output = [
      " ✓ a.test.ts (4 tests) 10ms",
      " ❯ b.test.ts (3 tests | 1 failed) 20ms",
      " FAIL  b.test.ts > b_case",
      "AssertionError: expected 1 to be 2",
    ].join("\n");
    const results = splitMergedRun(unit, {
      ok: false,
      code: 1,
      out: output,
      ms: 700,
    });
    expect(results.map((result) => result.ok)).toEqual([true, false]);
    // 700ms - (10 + 20) = 670ms 均摊，每项 +335ms
    expect(results[0].ms).toBe(345);
    expect(results[1].ms).toBe(355);
    expect(results[0].out).not.toContain("AssertionError");
    expect(results[1].out).toContain("AssertionError");
  });

  it("成员写目录时按前缀匹配到具体文件", () => {
    const unit = {
      cmd: "vitest run src/features/orchestration/ a.test.ts",
      cwd: ".",
      kind: "vitest",
      merged: true,
      members: [
        vitestItem(["src/features/orchestration/"]),
        vitestItem(["a.test.ts"]),
      ],
    };
    const output = [
      " ✓ src/features/orchestration/__tests__/draft.test.ts (5 tests) 8ms",
      " ✓ a.test.ts (2 tests) 3ms",
    ].join("\n");
    const results = splitMergedRun(unit, {
      ok: true,
      code: 0,
      out: output,
      ms: 400,
    });
    expect(results.map((result) => result.ok)).toEqual([true, true]);
    expect(results[0].ms).toBe(203);
    expect(results[1].ms).toBe(198);
  });

  it("输出无可解析文件行但退出 0 时按全体通过，不误判", () => {
    const unit = {
      cmd: "vitest run a.test.ts b.test.ts",
      cwd: ".",
      kind: "vitest",
      merged: true,
      members: [vitestItem(["a.test.ts"]), vitestItem(["b.test.ts"])],
    };
    const results = splitMergedRun(unit, {
      ok: true,
      code: 0,
      out: "Tests  6 passed (6)",
      ms: 300,
    });
    expect(results.map((result) => result.ok)).toEqual([true, true]);
    expect(results.map((result) => result.ms)).toEqual([150, 150]);
  });

  it("找不到某成员的文件段且整条失败时按失败上报", () => {
    const unit = {
      cmd: "vitest run a.test.ts b.test.ts",
      cwd: ".",
      kind: "vitest",
      merged: true,
      members: [vitestItem(["a.test.ts"]), vitestItem(["b.test.ts"])],
    };
    const results = splitMergedRun(unit, {
      ok: false,
      code: 1,
      out: " ✓ a.test.ts (4 tests) 10ms",
      ms: 500,
    });
    expect(results.map((result) => result.ok)).toEqual([true, false]);
    expect(results[1].out).toContain("未在输出中找到 b.test.ts");
  });
});

describe("classifyDiff", () => {
  it("Dto 改动命中契约门", () => {
    const hit = classifyDiff([
      {
        file: "src-tauri/crates/assistant-vault/src/dto/conf.rs",
        text: "#[ts(export)]\npub struct X;",
      },
    ]);
    expect(hit.get("contract")).toMatchObject({ signal: "dto" });
  });

  it("serde 属性命中协议往返", () => {
    const hit = classifyDiff([
      {
        file: "src-tauri/crates/assistant-protocol/src/chat/message.rs",
        text: '#[serde(rename_all = "camelCase")]',
      },
    ]);
    expect(hit.has("protocol-roundtrip")).toBe(true);
  });

  it("别的 crate 改 serde 不命中协议往返", () => {
    const file = "src-tauri/crates/assistant-orchestrator/src/model.rs";
    const text = '#[serde(rename_all = "camelCase")]';
    const ctx = { packageOf: () => "assistant-orchestrator" };
    expect(classifyDiff([{ file, text }], ctx).has("protocol-roundtrip")).toBe(
      false,
    );
    expect(classifyDiff([{ file, text }]).has("protocol-roundtrip")).toBe(
      false,
    );
  });

  it("tauri command 命中命令契约", () => {
    const hit = classifyDiff([
      {
        file: "src-tauri/src/cmd/app.rs",
        text: "#[tauri::command]\npub fn x() {}",
      },
    ]);
    expect(hit.has("command-contract")).toBe(true);
  });

  it("scope 不匹配的文本不命中", () => {
    const hit = classifyDiff([{ file: "src/App.tsx", text: "#[ts(export)]" }]);
    expect(hit.size).toBe(0);
  });

  it("吞没信号只在 Rust 文件生效", () => {
    expect(
      classifyDiff([{ file: "src/util.ts", text: "let _ = 1" }]).size,
    ).toBe(0);
    expect(
      classifyDiff([
        { file: "src-tauri/src/lib.rs", text: "let _ = fs::write(p, b);" },
      ]).has("error-swallow"),
    ).toBe(true);
  });

  it("let _ = 丢弃非 IO 结果不算吞没", () => {
    // 与 scripts/check-error-swallow.mjs 对齐：右侧不是 IO/持久化落点就不算
    expect(
      classifyDiff([
        {
          file: "src-tauri/src/lib.rs",
          text: "let _ = sender.send(payload);",
        },
      ]).has("error-swallow"),
    ).toBe(false);
    expect(
      classifyDiff([
        { file: "src-tauri/src/lib.rs", text: "let _ = run();" },
      ]).has("error-swallow"),
    ).toBe(false);
    expect(
      classifyDiff([
        { file: "src-tauri/src/lib.rs", text: "let _ = conn.write_all(&buf);" },
      ]).has("error-swallow"),
    ).toBe(true);
  });

  it("前端只认空 catch 与 catch 返回 null", () => {
    expect(
      classifyDiff([{ file: "src/util.ts", text: "p.catch(() => {});" }]).has(
        "error-swallow",
      ),
    ).toBe(true);
    expect(
      classifyDiff([{ file: "src/util.ts", text: "p.catch(() => null);" }]).has(
        "error-swallow",
      ),
    ).toBe(true);
    expect(
      classifyDiff([
        { file: "src/util.ts", text: "p.catch(() => fallback());" },
      ]).has("error-swallow"),
    ).toBe(false);
  });

  it("命中记录带上触发行，便于 --json 定位", () => {
    const text = [
      "fn a() {",
      "    let ok = 1;",
      "    let _ = fs::write(p, b);",
      "}",
    ].join("\n");
    const info = classifyDiff([{ file: "src-tauri/src/lib.rs", text }]).get(
      "error-swallow",
    );
    expect(info.signal).toBe("swallow-rs");
    expect(info.text).toBe("let _ = fs::write(p, b);");
    expect(info.file).toBe("src-tauri/src/lib.rs");
  });

  it("pub API 只有存在反向依赖时才命中反向编译", () => {
    const file = "src-tauri/crates/assistant-protocol/src/lib.rs";
    const base = { packageOf: () => "assistant-protocol" };
    expect(classifyDiff([{ file, text: "pub fn f() {}" }], base).size).toBe(0);
    const withDeps = {
      ...base,
      dependents: new Map([["assistant-protocol", new Set(["assistant-app"])]]),
    };
    expect(
      classifyDiff([{ file, text: "pub fn f() {}" }], withDeps).has(
        "reverse-compile",
      ),
    ).toBe(true);
  });

  it("Cargo.toml 特性段命中关闭态依赖", () => {
    const hit = classifyDiff([
      { file: "src-tauri/crates/assistant-vault/Cargo.toml", text: "dep:foo" },
    ]);
    expect(hit.has("feature-shed")).toBe(true);
  });
});

describe("结构图", () => {
  it("packageDirs 按目录长度倒序，ownerOf 归属最深目录", () => {
    const list = packageDirs(
      {
        packages: [
          {
            name: "assistant-app",
            manifest_path: "G:/repo/src-tauri/Cargo.toml",
          },
          {
            name: "assistant-protocol",
            manifest_path:
              "G:/repo/src-tauri/crates/assistant-protocol/Cargo.toml",
          },
        ],
      },
      "G:/repo",
    );
    expect(list.map((entry) => entry.dir)).toEqual([
      "src-tauri/crates/assistant-protocol",
      "src-tauri",
    ]);
    expect(
      ownerOf("src-tauri/crates/assistant-protocol/src/lib.rs", list),
    ).toBe("assistant-protocol");
    expect(ownerOf("src-tauri/src/main.rs", list)).toBe("assistant-app");
    expect(ownerOf("README.md", list)).toBeNull();
  });

  it("ownedPackages 汇总多文件归属", () => {
    expect([
      ...ownedPackages(
        [
          "src-tauri/src/main.rs",
          "src-tauri/crates/assistant-config/src/lib.rs",
        ],
        dirs(),
      ),
    ]).toEqual(["assistant-app", "assistant-config"]);
  });

  it("reverseEdges 保留 normal/dev、跳过 build 依赖并累积反向边", () => {
    const metadata = {
      packages: [
        { id: "a", name: "a" },
        { id: "b", name: "b" },
        { id: "dev", name: "dev" },
        { id: "build", name: "build" },
      ],
      resolve: {
        nodes: [
          {
            id: "a",
            deps: [
              { pkg: "b", dep_kinds: [{ kind: null }] },
              { pkg: "dev", dep_kinds: [{ kind: "dev" }] },
              { pkg: "build", dep_kinds: [{ kind: "build" }] },
            ],
          },
        ],
      },
    };
    const edges = reverseEdges(metadata);
    expect([...(edges.get("b") ?? [])]).toEqual(["a"]);
    expect([...(edges.get("dev") ?? [])]).toEqual(["a"]);
    expect(edges.get("build") ?? new Set()).toEqual(new Set());
  });

  it("reverseClosure 取传递反向依赖", () => {
    const edges = new Map([
      ["b", new Set(["a"])],
      ["a", new Set(["root"])],
    ]);
    expect([...reverseClosure(edges, ["b"])]).toEqual(["b", "a", "root"]);
  });

  it("affectedPackages 把 manifest 与 build.rs 也纳入种子", () => {
    const edges = new Map([["assistant-config", new Set(["assistant-app"])]]);
    const inv = invalidation(["src-tauri/crates/assistant-config/Cargo.toml"]);
    const affected = affectedPackages(
      ["src-tauri/crates/assistant-config/src/lib.rs"],
      dirs(),
      edges,
      inv,
    );
    expect([...affected].sort()).toEqual(["assistant-app", "assistant-config"]);
  });
});

describe("invalidation", () => {
  it("workspace Cargo.toml 触发全量失效与特性失效", () => {
    expect(invalidation(["src-tauri/Cargo.toml"])).toMatchObject({
      workspaceWide: true,
      features: true,
    });
  });

  it("成员 Cargo.toml 只记包，不触发全量", () => {
    const inv = invalidation(["src-tauri/crates/assistant-vault/Cargo.toml"]);
    expect(inv.workspaceWide).toBe(false);
    expect([...inv.manifests]).toEqual(["assistant-vault"]);
  });

  it("cargo 配置与 build.rs 分别放大", () => {
    const inv = invalidation([
      "src-tauri/.cargo/config.toml",
      "src-tauri/crates/assistant-i18n/build.rs",
    ]);
    expect(inv.workspaceWide).toBe(true);
    expect([...inv.buildRs]).toEqual(["src-tauri/crates/assistant-i18n"]);
  });
});

describe("gateItems", () => {
  it("命中门映射到仓库已有探针命令", () => {
    const items = gateItems(
      new Map([
        ["contract", { signal: "dto", file: "x.rs" }],
        ["feature-shed", { signal: "shed", file: "Cargo.toml" }],
      ]),
    );
    expect(items.map((item) => [item.id, item.cmd])).toEqual([
      ["contract", GATE_CATALOG.contract.cmd],
      ["feature-shed", GATE_CATALOG["feature-shed"].cmd],
    ]);
  });

  it("反向编译按受影响包动态拼命令，排除根包", () => {
    const items = gateItems(
      new Map([["reverse-compile", { signal: "api", file: "x.rs" }]]),
      { affected: new Set(["assistant-app", "assistant-protocol"]) },
    );
    expect(items[0].cmd).toBe("cargo check -p assistant-protocol");
  });

  it("没有受影响包时不产出反向编译项", () => {
    const items = gateItems(
      new Map([["reverse-compile", { signal: "api", file: "x.rs" }]]),
      { affected: new Set(["assistant-app"]) },
    );
    expect(items).toHaveLength(0);
  });
});

describe("成本估算", () => {
  it("countChangedLines 按新增行计数", () => {
    expect(countChangedLines([{ text: "a\nb\nc" }, { text: "d" }])).toBe(4);
  });

  it("冷编译成本随失效范围放大", () => {
    const item = { kind: "cargo-test", cost: 0 };
    const base = { totalPackages: 10, cold: true };
    expect(
      estimateCost(item, { ...base, invalidation: { workspaceWide: true } })
        .cost,
    ).toBe(210);
    expect(
      estimateCost(item, { ...base, invalidation: { features: true } }).cost,
    ).toBe(140);
    expect(
      estimateCost(item, {
        ...base,
        affected: new Set(["a", "b", "c", "d", "e"]),
      }).cost,
    ).toBe(140);
    expect(estimateCost(item, base).cost).toBe(25);
  });

  it("默认按增量缓存估算，只有全量失效才放大", () => {
    const item = { kind: "cargo-test" };
    const warm = estimateCost(item, {});
    expect(warm.cost).toBe(12);
    expect(warm.costBasis).toBe("增量缓存");
    expect(estimateCost(item, { invalidation: { features: true } }).cost).toBe(
      24,
    );
    expect(
      estimateCost(item, { invalidation: { workspaceWide: true } }).cost,
    ).toBe(30);
  });

  it("非编译项不随失效放大，vitest 随改动行数小幅增加", () => {
    expect(
      estimateCost({ kind: "node" }, { invalidation: { workspaceWide: true } })
        .cost,
    ).toBe(5);
    expect(
      estimateCost({ kind: "vitest" }, { changes: [{ text: "x".repeat(1) }] })
        .cost,
    ).toBe(25);
    expect(
      estimateCost(
        { kind: "vitest" },
        { changes: [{ text: Array(3000).fill("x").join("\n") }] },
      ).cost,
    ).toBe(40);
  });

  it("compileFactor 分档：全量 / 特性 / 受影响 / 缓存", () => {
    expect(compileFactor({ invalidation: { workspaceWide: true } })).toBe(3);
    expect(compileFactor({ invalidation: { features: true } })).toBe(2);
    expect(
      compileFactor({ affected: new Set(["a", "b"]), totalPackages: 4 }),
    ).toBe(2);
    expect(compileFactor({})).toBe(0.35);
  });

  it("estimateAll 保留原始字段并补充 cost/costBasis", () => {
    const [item] = estimateAll(
      [{ id: "contract", kind: "node", base: 50 }],
      {},
    );
    expect(item).toMatchObject({
      id: "contract",
      cost: 50,
      costBasis: "固定开销",
    });
  });
});

describe("汇总与预算选择", () => {
  it("summarize 只算可执行项，tierOf 分三档", () => {
    expect(
      summarize([{ cost: 30 }, { cost: 20 }, { cost: 10, runnable: false }]),
    ).toEqual({
      total: 50,
      longest: 30,
      count: 2,
    });
    expect(tierOf(60)).toBe("fast");
    expect(tierOf(61)).toBe("medium");
    expect(tierOf(300)).toBe("medium");
    expect(tierOf(301)).toBe("slow");
  });

  it("预算不足时按覆盖密度挑选，被推迟项显式回报", () => {
    const items = [
      { id: "a", cost: 10, covers: ["g1"] },
      { id: "b", cost: 10, covers: ["g2"] },
      { id: "c", cost: 100, covers: ["g3"] },
      { id: "bad", cost: 5, runnable: false },
    ];
    const result = selectByBudget(items, 20);
    expect(result.selected.map((item) => item.id)).toEqual(["a", "b"]);
    expect(result.deferred.map((item) => item.id)).toEqual(["c"]);
    expect(result.blocked.map((item) => item.id)).toEqual(["bad"]);
    expect([...result.covered]).toEqual(["g1", "g2"]);
    expect(result.uncovered).toEqual(["g3"]);
    expect(result.remaining).toBe(0);
  });

  it("预算覆盖全部时不产生推迟项", () => {
    const result = selectByBudget([{ id: "a", cost: 10, covers: ["g1"] }], 30);
    expect(result.deferred).toEqual([]);
    expect(result.uncovered).toEqual([]);
  });

  it("plan 默认预算选择，mode=all 忽略预算", () => {
    const items = [
      { id: "a", cost: 100, covers: ["g1"] },
      { id: "b", cost: 100, covers: ["g2"] },
    ];
    const budgeted = plan(items, { budget: 120 });
    expect(budgeted.selected.map((item) => item.id)).toEqual(["a"]);
    expect(budgeted.uncovered).toEqual(["g2"]);
    const all = plan(items, { mode: "all" });
    expect(all.selected.map((item) => item.id)).toEqual(["a", "b"]);
  });

  it("plan 未给预算时默认 180 秒", () => {
    const result = plan([{ id: "a", cost: 200, covers: ["g1"] }]);
    expect(result.selected).toEqual([]);
    expect(result.deferred.map((item) => item.id)).toEqual(["a"]);
  });

  it("同价测试项按改动文件数排序，改动多的优先", () => {
    const items = [
      { id: "app-lib", cost: 126, weight: 9, covers: [] },
      { id: "orchestrator-lib", cost: 126, weight: 15, covers: [] },
      { id: "storage-lib", cost: 126, weight: 4, covers: [] },
    ];
    const result = selectByBudget(items, 126);
    expect(result.selected.map((item) => item.id)).toEqual([
      "orchestrator-lib",
    ]);
    expect(result.ranked.map((item) => item.id)).toEqual([
      "orchestrator-lib",
      "app-lib",
      "storage-lib",
    ]);
  });

  it("定向测试先于广谱单测入选，即使密度更低", () => {
    const items = [
      { id: "app-lib", cost: 126, weight: 10, evidence: "broad" },
      { id: "storage/orchestration", cost: 20, weight: 2, evidence: "exact" },
      { id: "storage/serial_run", cost: 20, weight: 2, evidence: "exact" },
    ];
    const result = selectByBudget(items, 50);
    expect(result.selected.map((item) => item.id)).toEqual([
      "storage/orchestration",
      "storage/serial_run",
    ]);
    expect(result.deferred.map((item) => item.id)).toEqual(["app-lib"]);
    expect(result.overshoot).toBe(0);
    expect(result.remaining).toBe(10);
  });

  it("定向测试装不下时全部入选并回报超预算，不用广谱项挤掉它", () => {
    const items = [
      { id: "probe", cost: 1, covers: ["g1"] },
      { id: "storage/orchestration", cost: 147, evidence: "exact" },
      { id: "storage/serial_run", cost: 147, evidence: "exact" },
    ];
    const result = selectByBudget(items, 180);
    expect(result.selected.map((item) => item.id)).toEqual([
      "storage/orchestration",
      "storage/serial_run",
    ]);
    expect(result.overshoot).toBe(114);
    expect(result.remaining).toBe(0);
    expect(result.deferred.map((item) => item.id)).toEqual(["probe"]);
  });
});

describe("耗时清单学习", () => {
  it("loadTimings 丢弃非法项，补齐 samples", () => {
    const timings = loadTimings(
      JSON.stringify({
        a: { ms: 1200, samples: 3, updatedAt: "2026-01-01T00:00:00.000Z" },
        b: { ms: "abc" },
        c: { ms: 0 },
        d: { ms: 500 },
      }),
    );
    expect(Object.keys(timings)).toEqual(["a", "d"]);
    expect(timings.a.samples).toBe(3);
    expect(timings.d.samples).toBe(1);
  });

  it("loadTimings 对空文本与坏 JSON 返回空清单", () => {
    expect(loadTimings("")).toEqual({});
    expect(loadTimings("{not json")).toEqual({});
    expect(loadTimings(null)).toEqual({});
  });

  it("learnTiming 首样本直接采用实测值", () => {
    const entry = learnTiming(null, 1234, "2026-01-01T00:00:00.000Z");
    expect(entry).toEqual({
      ms: 1234,
      samples: 1,
      updatedAt: "2026-01-01T00:00:00.000Z",
    });
  });

  it("learnTiming 第二样本按 0.5 折中，之后收敛到 0.3", () => {
    const first = { ms: 100, samples: 1, updatedAt: null };
    expect(learnTiming(first, 200).ms).toBe(150);
    const mature = { ms: 100, samples: 10, updatedAt: null };
    expect(learnTiming(mature, 200).ms).toBe(130);
    expect(learnTiming(mature, 200).samples).toBe(11);
  });

  it("learnTiming 忽略非法实测值", () => {
    const prev = { ms: 100, samples: 2, updatedAt: null };
    expect(learnTiming(prev, 0)).toBe(prev);
    expect(learnTiming(prev, -5)).toBe(prev);
    expect(learnTiming(null, 0)).toBe(null);
  });

  it("applyTimings 用实测覆盖公式估算，缺键保持原值", () => {
    const items = [
      { id: "test:a:lib", cost: 126, costBasis: "workspace 级失效" },
      { id: "test:b:lib", cost: 126, costBasis: "workspace 级失效" },
    ];
    const applied = applyTimings(items, {
      "test:a:lib": { ms: 18200, samples: 4, updatedAt: null },
    });
    expect(applied[0]).toMatchObject({
      cost: 18,
      costBasis: "实测 4 次",
      measured: true,
    });
    expect(applied[1]).toEqual(items[1]);
  });

  it("learnTimings 只更新跑过的项，未跑项原样保留", () => {
    const timings = {
      "test:a:lib": { ms: 20000, samples: 2, updatedAt: null },
    };
    const next = learnTimings(
      timings,
      [{ item: { id: "test:a:lib" }, ms: 10000 }],
      "2026-01-01T00:00:00.000Z",
    );
    expect(next["test:a:lib"].samples).toBe(3);
    expect(next["test:a:lib"].ms).toBe(16667);
  });

  it("shouldPersistTimings 只在新键或超阈值时要求写盘", () => {
    const prev = { a: { ms: 10000, samples: 5, updatedAt: null } };
    expect(shouldPersistTimings(prev, {})).toBe(false);
    expect(shouldPersistTimings(prev, { a: { ms: 10200, samples: 6 } })).toBe(
      false,
    );
    expect(shouldPersistTimings(prev, { a: { ms: 12000, samples: 6 } })).toBe(
      true,
    );
    expect(
      shouldPersistTimings(prev, {
        a: prev.a,
        b: { ms: 3000, samples: 1 },
      }),
    ).toBe(true);
  });

  it("shouldPersistTimings 亚秒级抖动即使百分比超阈值也不写盘", () => {
    const prev = { probe: { ms: 200, samples: 3, updatedAt: null } };
    expect(shouldPersistTimings(prev, { probe: { ms: 260, samples: 4 } })).toBe(
      false,
    );
    expect(
      shouldPersistTimings(prev, { probe: { ms: 1400, samples: 4 } }),
    ).toBe(true);
  });

  it("pruneTimings 超过上限时按更新时间保留最新", () => {
    const big = {};
    for (let index = 0; index < 205; index += 1) {
      big[`k${index}`] = {
        ms: 1000,
        samples: 1,
        updatedAt: `2026-01-${String(index + 1).padStart(2, "0")}T00:00:00.000Z`,
      };
    }
    const pruned = pruneTimings(big);
    expect(Object.keys(pruned)).toHaveLength(200);
    expect(pruned.k204).toBeDefined();
    expect(pruned.k0).toBeUndefined();
  });
});

describe("relatedTests", () => {
  const testFiles = new Set([
    "src/features/chat/useChat.test.ts",
    "src/features/chat/__tests__/useChat.test.tsx",
    "scripts/gate/core.test.mjs",
  ]);

  it("优先同目录同名测试", () => {
    expect(relatedTests("src/features/chat/useChat.ts", testFiles)).toEqual([
      "src/features/chat/useChat.test.ts",
      "src/features/chat/__tests__/useChat.test.tsx",
    ]);
  });

  it("脚本目录同样按同名匹配", () => {
    expect(relatedTests("scripts/gate/core.mjs", testFiles)).toEqual([
      "scripts/gate/core.test.mjs",
    ]);
  });

  it("没有同名测试时返回空", () => {
    expect(relatedTests("src/features/chat/newThing.ts", testFiles)).toEqual(
      [],
    );
  });
});

describe("testSelection", () => {
  const packageOf = (file) =>
    file.startsWith("src-tauri/crates/assistant-protocol/")
      ? "assistant-protocol"
      : file.startsWith("src-tauri/")
        ? "assistant-app"
        : null;
  const testFiles = new Set([
    "src/features/chat/useChat.test.ts",
    "scripts/gate/core.test.mjs",
  ]);

  it("改 crate 内联源码落到该 crate 的 lib 单测", () => {
    const result = testSelection(
      ["src-tauri/crates/assistant-protocol/src/lib.rs"],
      { packageOf, testFiles },
    );
    expect(result.cargo).toEqual([
      expect.objectContaining({ pkg: "assistant-protocol", target: null }),
    ]);
    expect(result.vitest).toEqual([]);
  });

  it("改 integration test 落到对应 target", () => {
    const result = testSelection(
      ["src-tauri/crates/assistant-protocol/tests/protocol_bindings.rs"],
      { packageOf, testFiles },
    );
    expect(result.cargo).toEqual([
      expect.objectContaining({
        pkg: "assistant-protocol",
        target: "protocol_bindings",
      }),
    ]);
  });

  it("改根包集成测试精确到 target，不退回 lib", () => {
    const result = testSelection(
      ["src-tauri/tests/orchestration_contract.rs"],
      {
        packageOf,
        testFiles,
      },
    );
    expect(result.cargo).toEqual([
      expect.objectContaining({
        pkg: "assistant-app",
        target: "orchestration_contract",
      }),
    ]);
  });

  it("改根包源码与 build.rs 落到 assistant-app", () => {
    const result = testSelection(
      ["src-tauri/src/main.rs", "src-tauri/build.rs"],
      { packageOf, testFiles },
    );
    expect(result.cargo).toEqual([
      expect.objectContaining({ pkg: "assistant-app", target: null }),
    ]);
  });

  it("前端源码只挑同名测试，不拉全量", () => {
    const result = testSelection(["src/features/chat/useChat.ts"], {
      packageOf,
      testFiles,
    });
    expect(result.vitest).toEqual(["src/features/chat/useChat.test.ts"]);
    expect(result.vitestFull).toBe(false);
    expect(result.unmatched).toEqual([]);
  });

  it("没有同名测试时记入 unmatched", () => {
    const result = testSelection(["src/features/chat/newThing.ts"], {
      packageOf,
      testFiles,
    });
    expect(result.vitest).toEqual([]);
    expect(result.unmatched).toEqual(["src/features/chat/newThing.ts"]);
  });

  it("测试装配文件改动才全量", () => {
    const result = testSelection(["vitest.config.ts"], {
      packageOf,
      testFiles,
    });
    expect(result.vitestFull).toBe(true);
  });

  it("直接改测试文件只跑该文件", () => {
    const result = testSelection(["src/features/chat/useChat.test.ts"], {
      packageOf,
      testFiles,
    });
    expect(result.vitest).toEqual(["src/features/chat/useChat.test.ts"]);
  });

  it("Rust 源码按同名规则补上对应集成测试", () => {
    const rustTestFiles = new Set([
      "src-tauri/crates/assistant-storage/tests/db.rs",
      "src-tauri/crates/assistant-storage/tests/orchestration.rs",
    ]);
    const result = testSelection(
      ["src-tauri/crates/assistant-storage/src/db.rs"],
      {
        packageOf: () => "assistant-storage",
        testFiles,
        rustTestFiles,
      },
    );
    expect(result.cargo).toEqual([
      expect.objectContaining({ pkg: "assistant-storage", target: null }),
      expect.objectContaining({ pkg: "assistant-storage", target: "db" }),
    ]);
  });

  it("没有同名 Rust 测试时只跑 lib，不臆造 target", () => {
    const rustTestFiles = new Set([
      "src-tauri/crates/assistant-storage/tests/db.rs",
    ]);
    const result = testSelection(
      ["src-tauri/crates/assistant-storage/src/other.rs"],
      { packageOf: () => "assistant-storage", testFiles, rustTestFiles },
    );
    expect(result.cargo).toEqual([
      expect.objectContaining({ pkg: "assistant-storage", target: null }),
    ]);
  });

  it("根包源码按同名规则补上 tests/<m>.rs", () => {
    const rustTestFiles = new Set([
      "src-tauri/tests/orchestration_contract.rs",
    ]);
    const result = testSelection(["src-tauri/src/orchestration_contract.rs"], {
      packageOf,
      testFiles,
      rustTestFiles,
    });
    expect(result.cargo).toEqual([
      expect.objectContaining({ pkg: "assistant-app", target: null }),
      expect.objectContaining({
        pkg: "assistant-app",
        target: "orchestration_contract",
      }),
    ]);
  });

  it("crate 根改动标注全部集成测试但不默认选中", () => {
    const rustTestFiles = new Set([
      "src-tauri/crates/assistant-storage/tests/db.rs",
      "src-tauri/crates/assistant-storage/tests/orchestration.rs",
      "src-tauri/crates/assistant-storage/tests/query.rs",
    ]);
    const result = testSelection(
      ["src-tauri/crates/assistant-storage/src/lib.rs"],
      { packageOf: () => "assistant-storage", testFiles, rustTestFiles },
    );
    expect(result.crateRoot).toEqual([
      expect.objectContaining({
        pkg: "assistant-storage",
        targets: ["db", "orchestration", "query"],
      }),
    ]);
    expect(result.cargo).toEqual([
      expect.objectContaining({ pkg: "assistant-storage", target: null }),
    ]);
  });

  it("package.json 加无关 script 不触发全量", () => {
    const result = testSelection(["package.json"], {
      packageOf,
      testFiles,
      textOf: () => '+    "rust:gate": "node scripts/gate.mjs",',
    });
    expect(result.vitestFull).toBe(false);
    expect(result.unmatched).toEqual([]);
  });

  it("package.json 动测试依赖才触发全量", () => {
    const result = testSelection(["package.json"], {
      packageOf,
      testFiles,
      textOf: () => '+    "@vitest/coverage-v8": "^1.0.0",',
    });
    expect(result.vitestFull).toBe(true);
  });

  it("package.json 改 test 脚本才触发全量", () => {
    const result = testSelection(["package.json"], {
      packageOf,
      testFiles,
      textOf: () => '+    "test": "vitest run --coverage",',
    });
    expect(result.vitestFull).toBe(true);
  });

  it("同一 crate 多个改动合并成一条", () => {
    const result = testSelection(
      [
        "src-tauri/crates/assistant-protocol/src/lib.rs",
        "src-tauri/crates/assistant-protocol/src/message.rs",
      ],
      { packageOf, testFiles },
    );
    expect(result.cargo).toHaveLength(1);
    expect(result.cargo[0].weight).toBe(2);
  });
});

describe("selectionItems", () => {
  it("lib 单测与 target 测试分别拼命令", () => {
    const items = selectionItems({
      cargo: [
        { pkg: "assistant-protocol", target: null, weight: 3, samples: [] },
        { pkg: "assistant-protocol", target: "protocol_bindings" },
      ],
      vitest: [],
      vitestFull: false,
      unmatched: [],
    });
    expect(items.map((item) => item.cmd)).toEqual([
      "cargo test -p assistant-protocol --lib",
      "cargo test -p assistant-protocol --test protocol_bindings",
    ]);
    expect(items.every((item) => item.kind === "cargo-test")).toBe(true);
    expect(items.every((item) => item.cwd === "src-tauri")).toBe(true);
  });

  it("每项都带触发依据，便于解释为什么跑它", () => {
    const [item] = selectionItems({
      cargo: [
        {
          pkg: "assistant-orchestrator",
          target: null,
          weight: 15,
          samples: [
            "src-tauri/crates/assistant-orchestrator/src/lib.rs",
            "src-tauri/crates/assistant-orchestrator/src/run.rs",
          ],
        },
      ],
      vitest: [],
      vitestFull: false,
      unmatched: [],
    });
    expect(item.weight).toBe(15);
    expect(item.why).toContain("15 个改动文件");
    expect(item.why).toContain("src/lib.rs");
  });

  it("前端只传具体文件，全量时不带文件", () => {
    const related = selectionItems({
      cargo: [],
      vitest: ["src/a.test.ts", "src/b.test.ts"],
      vitestFull: false,
      unmatched: [],
    });
    expect(related[0].cmd).toBe("vitest run src/a.test.ts src/b.test.ts");
    const full = selectionItems({
      cargo: [],
      vitest: [],
      vitestFull: true,
      unmatched: [],
    });
    expect(full[0].cmd).toBe("vitest run");
  });

  it("没有可选项时不产出条目", () => {
    expect(
      selectionItems({
        cargo: [],
        vitest: [],
        vitestFull: false,
        unmatched: [],
      }),
    ).toEqual([]);
  });
});

describe("精确测试成本折价", () => {
  const base = {
    invalidation: {
      workspaceWide: false,
      features: false,
      manifests: new Set(),
      buildRs: new Set(),
    },
    affected: new Set(["assistant-protocol"]),
    totalPackages: 10,
    changes: [],
  };

  it("--lib 比整包便宜，--test 介于两者之间", () => {
    const whole = estimateCost(
      { kind: "cargo-test", cmd: "cargo test -p assistant-protocol" },
      base,
    );
    const lib = estimateCost(
      { kind: "cargo-test", cmd: "cargo test -p assistant-protocol --lib" },
      base,
    );
    const single = estimateCost(
      { kind: "cargo-test", cmd: "cargo test -p assistant-protocol --test x" },
      base,
    );
    expect(lib.cost).toBeLessThan(single.cost);
    expect(single.cost).toBeLessThan(whole.cost);
  });
});

describe("extractFailures", () => {
  it("cargo 失败只留错误行与上下文", () => {
    const out = [
      "   Compiling assistant-protocol v0.1.0",
      "warning: unused import",
      "  --> src/lib.rs:3:5",
      "error[E0308]: mismatched types",
      "  --> src/lib.rs:10:9",
      "   = note: expected `String`",
      "",
      "error: could not compile",
    ].join("\n");
    const kept = extractFailures(out, "cargo-check");
    expect(kept).toContain("error[E0308]");
    expect(kept).not.toContain("Compiling assistant-protocol");
  });

  it("vitest 失败保留断言与文件行", () => {
    const out = [
      " ❯ src/foo.test.ts (3 tests | 1 failed) 12ms",
      "   × does the thing",
      "AssertionError: expected 1 to be 2",
      "Tests  2 passed | 1 failed (3)",
    ].join("\n");
    const kept = extractFailures(out, "vitest");
    expect(kept).toContain("AssertionError");
    expect(kept).toContain("foo.test.ts");
  });

  it("没有可识别错误时回退到末尾若干行", () => {
    const kept = extractFailures("line1\nline2\nline3", "node", 2);
    expect(kept.split("\n")).toEqual(["line2", "line3"]);
  });

  it("超出上限折叠并说明剩余行数", () => {
    const out = Array.from(
      { length: 10 },
      (_, index) => `error: e${index}`,
    ).join("\n");
    const kept = extractFailures(out, "node", 4);
    expect(kept).toContain("另有");
    expect(
      kept.split("\n").filter((line) => line.startsWith("error:")),
    ).toHaveLength(4);
  });

  it("去掉 ANSI 颜色码", () => {
    expect(stripAnsi("\u001b[31merror\u001b[0m")).toBe("error");
  });
});

describe("summarizeOutput", () => {
  it("cargo test 汇总通过/失败数", () => {
    const out = [
      "test result: ok. 5 passed; 0 failed; 0 ignored",
      "test result: FAILED. 2 passed; 1 failed; 0 ignored",
    ].join("\n");
    expect(summarizeOutput(out, "cargo-test")).toBe("用例 7 通过 / 1 失败");
  });

  it("vitest 汇总用例与文件数", () => {
    const out = "Test Files  3 passed (3)\n     Tests  12 passed (12)";
    expect(summarizeOutput(out, "vitest")).toBe("用例 12 通过（3 个文件）");
  });

  it("clippy 取警告数，无警告时为无警告", () => {
    expect(
      summarizeOutput("warning: unused\n\n5 warnings emitted", "cargo-clippy"),
    ).toBe("5 条警告");
    expect(summarizeOutput("Finished dev profile", "cargo-clippy")).toBe(
      "无警告",
    );
  });

  it("eslint 与 prettier 的成功摘要", () => {
    expect(summarizeOutput("", "eslint")).toBe("无问题");
    expect(
      summarizeOutput("All matched files use Prettier code style!", "format"),
    ).toBe("格式一致");
  });

  it("cargo check 编译通过", () => {
    expect(summarizeOutput("    Finished dev profile", "cargo-check")).toBe(
      "编译通过",
    );
  });

  it("cargo fmt 修复模式不宣称格式一致，--check 才可以说", () => {
    expect(summarizeOutput("", "cargo-fmt", "cargo fmt --all")).toBe("已执行");
    expect(summarizeOutput("", "cargo-fmt", "cargo fmt --all -- --check")).toBe(
      "格式一致",
    );
  });

  it("未知类型退化为输出行数", () => {
    expect(summarizeOutput("a\n\nb\n", "node")).toBe("输出 2 行");
  });
});

describe("gate-result 结果行", () => {
  const MARK =
    "> gate-result: R2 | 2026-11-29 10:00 | 通过 4/4 项 | 9.0s | base=abc1234+dirty(3) · 旧记录";
  const DOC = [
    "## R2 — 持久化",
    "",
    "```gate-accept",
    "wave: R2",
    "- run: cargo test -p assistant-storage",
    "```",
    "",
    MARK,
    "",
    "### 功能实现总结",
    "正文不动。",
  ].join("\n");

  it("生成单行结果行：批次号、项数、耗时、基线与内容摘要", () => {
    const line = formatGateResult({
      wave: "R2",
      at: "2026-11-29 14:22",
      ran: 5,
      total: 5,
      ms: 12400,
      base: "abc1234",
      dirty: 7,
    });
    const body =
      "> gate-result: R2 | 2026-11-29 14:22 | 通过 5/5 项 | 12.4s | " +
      "base=abc1234+dirty(7)";
    expect(line).toBe(
      `${body} | v=1 sig=${resultSignature(body)} · ${GATE_RESULT_NOTE}`,
    );
    expect(line.split("\n")).toHaveLength(1);
  });

  it("干净基线不带 dirty 标记", () => {
    const line = formatGateResult({
      wave: "R2",
      at: "2026-11-29 14:22",
      ran: 5,
      total: 5,
      ms: 12400,
      base: "abc1234",
      dirty: 0,
    });
    expect(line).toContain("base=abc1234 | v=1 sig=");
    expect(line).not.toContain("dirty");
  });

  it("未通过时状态里写明失败 / 跳过项数与执行项数", () => {
    const line = formatGateResult({
      wave: "R2",
      at: "2026-11-29 14:22",
      ran: 3,
      total: 6,
      ms: 12400,
      base: "abc1234",
      dirty: 0,
      failed: 1,
      skipped: 2,
    });
    const body =
      "> gate-result: R2 | 2026-11-29 14:22 | 未通过 · 失败 1 · 跳过 2 · 执行 3/6 项 | " +
      "12.4s | base=abc1234";
    expect(line).toBe(
      `${body} | v=1 sig=${resultSignature(body)} · ${GATE_RESULT_NOTE}`,
    );
  });

  it("签名随字段变化：同输入稳定，改一个字段摘要就变", () => {
    const input = {
      wave: "R2",
      at: "2026-11-29 14:22",
      ran: 5,
      total: 5,
      ms: 12400,
      base: "abc1234",
      dirty: 0,
    };
    const sigOf = (line) => /sig=([0-9a-f]{16})/.exec(line)?.[1];
    const first = formatGateResult(input);
    expect(first).toBe(formatGateResult(input));
    expect(sigOf(first)).toMatch(/^[0-9a-f]{16}$/);
    expect(sigOf(formatGateResult({ ...input, base: "def5678" }))).not.toBe(
      sigOf(first),
    );
  });

  it("命中标识行时只换这一行，其余内容逐字节不变", () => {
    const next = replaceGateResult(DOC, {
      wave: "R2",
      line: "> gate-result: R2 | 新",
    });
    expect(next.replaced).toBe(true);
    expect(next.line).toBe(8);
    const before = DOC.split("\n");
    const after = next.text.split("\n");
    expect(after).toHaveLength(before.length);
    for (const index of before.keys()) {
      if (index === 7) continue;
      expect(after[index]).toBe(before[index]);
    }
    expect(after[7]).toBe("> gate-result: R2 | 新");
  });

  it("没有标识行时原样返回、不插入不追加", () => {
    const noMark = DOC.replace(`${MARK}\n\n`, "");
    const next = replaceGateResult(noMark, {
      wave: "R2",
      line: "> gate-result: R2 | 新",
    });
    expect(next).toMatchObject({ replaced: false, line: null });
    expect(next.text).toBe(noMark);
  });

  it("重复执行仍是同一行，不会追加第二条", () => {
    const once = replaceGateResult(DOC, {
      wave: "R2",
      line: "> gate-result: R2 | 第一次",
    });
    const twice = replaceGateResult(once.text, {
      wave: "R2",
      line: "> gate-result: R2 | 第二次",
    });
    expect(twice.text.split("\n")).toHaveLength(DOC.split("\n").length);
    expect(twice.text).toContain("> gate-result: R2 | 第二次");
    expect(twice.text).not.toContain("第一次");
  });

  it("只替换本批次：别的批次的结果行不动，纯数字批次号也能命中", () => {
    const two = `${DOC}\n> gate-result: R3 | 旧\n`;
    const next = replaceGateResult(two, {
      wave: "2",
      line: "> gate-result: R2 | 新",
    });
    expect(next.text).toContain("> gate-result: R3 | 旧");
    expect(next.text).toContain("> gate-result: R2 | 新");
    expect(next.line).toBe(8);
  });

  it("保留原文件的 CRLF", () => {
    const crlf = DOC.replace(/\n/g, "\r\n");
    const next = replaceGateResult(crlf, {
      wave: "R2",
      line: "> gate-result: R2 | 新",
    });
    expect(next.text).toContain("> gate-result: R2 | 新\r\n");
    expect(next.text.replace(/\r\n/g, "\n")).toBe(
      DOC.replace(MARK, "> gate-result: R2 | 新"),
    );
  });

  it("批次号写清单里的写法：块级 wave 优先，否则取标题里的词", () => {
    expect(resultWave({ wave: "R2", section: "R2 — x" }, "2")).toBe("R2");
    expect(
      resultWave({ wave: null, section: "R2 — 持久化（I69 §4.3 / DU3）" }, "2"),
    ).toBe("R2");
    expect(resultWave({ wave: null, section: "R6 — 后续" }, "r6")).toBe("R6");
    expect(resultWave(undefined, "r6")).toBe("R6");
  });
});
