import { afterEach, describe, expect, it } from "vitest";
import { aggregate } from "@/features/aggregate";
import { modelConvertModule } from "@/features/model_convert/module";
import { serialDebugModule } from "@/features/serial_debug/module";
import { timekeeperModule } from "@/features/timekeeper/module";
import { getTools, setFeatureTools } from "@/tools/framework/registry";

// A4 顺序快照：改造前 registry.ts 的 `tools` 数组字面量顺序（规格 R4 要求
// 「迁移时逐项回填现状序号」并用快照比对）。改动工具顺序必须同步改这里，
// 否则视为顺序漂移。
const CORE_ORDER = [
  "hash-text",
  "uuid-generator",
  "base64-string-converter",
  "color-converter",
  "date-time-converter",
  "integer-base-converter",
  "url-encoder",
  "json-viewer",
  "regex-tester",
  "jwt-parser",
  "sql-formatter",
  "cron-parser",
  "text-diff",
  "text-statistics",
  "qrcode-generator",
  "calculator",
  "unit-converter",
  "password-generator",
  "ip-info",
  "image-compressor",
  "svg-preview",
  "fs-link",
];

const ALL_ORDER = [
  ...CORE_ORDER.slice(0, 12),
  "timekeeper",
  ...CORE_ORDER.slice(12),
  "serial-debug",
  "model-convert",
];

afterEach(() => setFeatureTools([]));

describe("A4 工具页顺序快照", () => {
  it("关闭态：核心 glob 收集 22 个工具，顺序与改造前一致", () => {
    expect(getTools().map((tool) => tool.id)).toEqual(CORE_ORDER);
  });

  it("开启态：特性工具按 order 并入后共 25 个，顺序与改造前一致", () => {
    const featureTools = aggregate([
      timekeeperModule,
      serialDebugModule,
      modelConvertModule,
    ]).tools;
    setFeatureTools(featureTools);
    expect(getTools().map((tool) => tool.id)).toEqual(ALL_ORDER);
  });

  it("order 唯一（排序键无并列）", () => {
    const orders = getTools().map((tool) => tool.order);
    expect(new Set(orders).size).toBe(orders.length);
  });
});
