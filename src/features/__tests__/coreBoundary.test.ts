// P4-10：装配面已由 `config/features.json` 单源生成（P4-1…P4-7），原先逐装配点
// 对账的用例（清单 schema / 装配点齐备 / 双向一致 / 足迹冻结 / 三张手工表闭包）
// 随生成物消失——schema 由 `scripts/feature-manifest.mjs` 在加载时抛错，装配点由
// `contract:check` 快照比对，足迹豁免表随「core 不再点名特性」一并删除。
// 本文件只留四类门禁：生成器覆盖（M7 收缩后的唯一装配一致性门禁）、
// 调用方字面量（M34）、特性契约不回流（F9）、关闭态证据（F10 / F12，J9 硬约束）。

import { describe, expect, it } from "vitest";
import fs from "node:fs";
import path from "node:path";
import { spawnSync } from "node:child_process";
import { FEATURE_IDS } from "@/types/features.contract";
import {
  readRepoFile,
  repoFileExists,
  repoPath,
  expectNonEmpty,
} from "@/test-utils/paths";

// M34：调用方必须是「遍历 + 无名词」，不得按特性名分支。`FeatureId` 类型化后
// 字符串字面量仍可合法赋值，类型层拦不住「写死某个特性名」——测试是唯一判据。
const TRAVERSAL_FILES = [
  "src-tauri/build.rs",
  "src-tauri/capabilities/default.json",
  "src-tauri/src/plugins.rs",
  "src-tauri/src/lifecycle.rs",
  "src-tauri/src/boot/build/state.rs",
  "src-tauri/src/ipc.rs",
  "src-tauri/src/window/mod.rs",
  "src-tauri/src/tray.rs",
  "src-tauri/src/cmd/config.rs",
  "src-tauri/tauri.conf.json",
  "src/App.tsx",
  "src/layouts/AppShell.tsx",
];

// 关闭态探针前缀：默认 `settings`（vault 的设置项文案），工具型特性用 `tools`
// （文案键在 `tools.<id>.*`，源码在 `src/tools/<id>/`）。
const FEATURE_PROBE_PREFIX: Record<string, string> = {
  timekeeper: "tools",
  serial_debug: "tools",
  model_convert: "tools",
};

interface FeatureEntry {
  default: boolean;
}

function declaredFeatures(): Record<string, FeatureEntry> {
  return JSON.parse(readRepoFile("config/features.json")) as Record<
    string,
    FeatureEntry
  >;
}

function featureEnv(name: string): string {
  return `${name.toUpperCase()}_ENABLED`;
}

// 与 `scripts/gen-feature-assembly.mjs` 的 `aclPluginName()` 同规则：Tauri 插件标识
// 不允许下划线，`serial_debug` 在 ACL / 前端 namespace 上是 `serial-debug`。
function aclPluginName(name: string): string {
  return name.replace(/_/g, "-");
}

function read(relative: string): string {
  return readRepoFile(relative);
}

function exists(relative: string): boolean {
  return repoFileExists(relative);
}

function collect(relativeDir: string, out: string[] = []): string[] {
  const absolute = repoPath(relativeDir);
  if (!fs.existsSync(absolute)) return out;
  for (const entry of fs.readdirSync(absolute, { withFileTypes: true })) {
    const child = path.join(relativeDir, entry.name).split(path.sep).join("/");
    if (entry.isDirectory()) {
      collect(child, out);
    } else if (/\.(ts|tsx|json)$/.test(entry.name)) {
      out.push(child);
    }
  }
  return out;
}

function isTestArtifact(relative: string): boolean {
  return (
    relative.includes("/__tests__/") ||
    relative.startsWith("src-tauri/tests/") ||
    /\.test\.(ts|tsx)$/.test(relative)
  );
}

// `src/features/<id>/tool/**` 是特性工具页：UI 适配层，只**读**全仓唯一生成的
// wire 契约（命令 DTO），与迁入前 `src/tools/<id>/` 的依赖方向一致。
// 本断言约束的是特性**自有**契约（设置项 conf DTO 等）不得寄居主契约。
const FEATURE_TOOL_UI_PATTERN = /^src\/features\/[a-z0-9_]+\/tool\//;

describe("特性装配面单源生成（config/features.json 唯一真源）", () => {
  const features = declaredFeatures();
  const names = Object.keys(features).sort();

  it("每个清单特性都进入生成链（漏生成即失败）", () => {
    expectNonEmpty(names, "config/features.json 声明的特性");
    const problems: string[] = [];

    const aclNames = names.map(aclPluginName).sort();
    const generatedIds = [...FEATURE_IDS].sort();
    if (aclNames.join("|") !== generatedIds.join("|")) {
      problems.push(
        `src/types/features.contract.ts 的 FEATURE_IDS（${generatedIds.join(", ")}）≠ 清单派生（${aclNames.join(", ")}）`,
      );
    }

    const registry = read("src/features/registry.features.generated.ts");
    const flags = read("src/featureFlags.generated.d.ts");
    const mounts = read("src-tauri/src/feature_mounts.rs");

    for (const name of names) {
      const env = featureEnv(name);
      const acl = aclPluginName(name);
      if (!registry.includes(`if (__${env}__) {`)) {
        problems.push(`${name}: registry 缺少编译期守卫 if (__${env}__) {`);
      }
      if (!registry.includes(`await import("./${name}/module")`)) {
        problems.push(
          `${name}: registry 缺少 await import("./${name}/module")`,
        );
      }
      if (!flags.includes(`declare const __${env}__: boolean`)) {
        problems.push(
          `${name}: featureFlags.generated.d.ts 缺少 __${env}__ 声明`,
        );
      }
      if (!mounts.includes(`id: "${name}"`)) {
        problems.push(`${name}: feature_mounts.rs 的 MOUNTS 未登记 id ${name}`);
      }
      const capability = `src-tauri/capabilities/${name}.json`;
      if (!exists(capability)) {
        problems.push(`${name}: 缺少生成的能力文件 ${capability}`);
      } else if (!read(capability).includes(`"${acl}:default"`)) {
        problems.push(
          `${name}: ${capability} 的 permissions 缺少 ${acl}:default`,
        );
      }
    }

    expect(problems).toEqual([]);
  });

  it("遍历化后的调用方不再点名特性", () => {
    const problems: string[] = [];
    for (const file of TRAVERSAL_FILES) {
      const text = read(file).toLowerCase();
      for (const name of names) {
        if (text.includes(name.toLowerCase())) {
          problems.push(`${file} 仍出现特性名 ${name}`);
        }
      }
    }
    expect(problems).toEqual([]);
  });

  it("特性自有契约类型不回流主契约", () => {
    const problems: string[] = [];
    for (const name of names) {
      const bodyFiles = collect(`src/features/${name}`).filter(
        (file) => !isTestArtifact(file) && !FEATURE_TOOL_UI_PATTERN.test(file),
      );
      expectNonEmpty(bodyFiles, `src/features/${name}`);
      for (const file of bodyFiles) {
        if (read(file).includes("@/types/protocol.contract")) {
          problems.push(
            `${file}: 特性契约类型应从自身契约域导入，不得依赖 @/types/protocol.contract`,
          );
        }
      }
    }
    expect(problems).toEqual([]);
  });

  it("CI lane 覆盖每个清单特性（关闭态证据不留空洞）", () => {
    const ci = read(".github/workflows/ci.yml");
    const problems: string[] = [];
    if (!/\n\s+run: npm run build\s*\n/.test(ci)) {
      problems.push("ci.yml 缺少 full 前端构建步骤（npm run build）");
    }
    for (const name of names) {
      const lanes = [
        `cargo check -p assistant-app --no-default-features --features ${name}`,
        `cargo test -p assistant-app --no-default-features --features ${name} --test assembly_contract`,
        `node ../scripts/assert-feature-shed.mjs --features ${name}`,
      ];
      for (const lane of lanes) {
        if (!ci.includes(lane)) {
          problems.push(`ci.yml 缺少 lane：${lane}`);
        }
      }
      const probe = `node scripts/assert-feature-absent.mjs --feature ${name}`;
      if (!ci.includes(probe)) {
        problems.push(`ci.yml 缺少关闭态字符串探针：${name}`);
      }
      const prefix = FEATURE_PROBE_PREFIX[name];
      if (prefix !== undefined && !ci.includes(`${probe} --prefix ${prefix}`)) {
        problems.push(`ci.yml 的 ${name} 探针未带 --prefix ${prefix}`);
      }
      if (!ci.includes(`${featureEnv(name)}=0`)) {
        problems.push(`ci.yml 的 slim 构建未关闭 ${featureEnv(name)}`);
      }
      if (
        features[name].default !== true &&
        !ci.includes(`${featureEnv(name)}=1`)
      ) {
        problems.push(
          `ci.yml 的 full 构建未显式开启 ${featureEnv(name)}（清单 default 为 false）`,
        );
      }
    }
    expect(problems).toEqual([]);
  });

  it("关闭态产物不含特性专有字符串", (ctx) => {
    const distDir = repoPath("dist");
    const closed = names.filter(
      (name) => process.env[featureEnv(name)] === "0",
    );
    if (closed.length === 0) {
      ctx.skip();
      return;
    }
    expect(
      fs.existsSync(path.join(distDir, "assets")),
      "声明了关闭态（env=0）却没有 dist/assets：先跑 feature-build.ps1 -Task build -Without <id> 再验",
    ).toBe(true);
    for (const name of closed) {
      const result = spawnSync(
        process.execPath,
        [
          repoPath("scripts/assert-feature-absent.mjs"),
          "--feature",
          name,
          "--prefix",
          FEATURE_PROBE_PREFIX[name] ?? "settings",
          "--dist",
          distDir,
        ],
        { encoding: "utf8" },
      );
      expect(result.status, result.stderr ?? "").toBe(0);
    }
  });
});
