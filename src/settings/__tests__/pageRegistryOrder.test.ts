import { describe, expect, it } from "vitest";
import {
  DEFAULT_SETTINGS_PAGE_ID,
  getBuiltinPages,
  getOverviewPage,
} from "@/settings/core/registry/builtinRegistry";

// A5 顺序快照：改造前 builtinRegistry.ts 的 `builtinPages` 数组字面量顺序。
// 改动设置页顺序必须同步改这里，否则视为顺序漂移。
const PAGE_ORDER = [
  "general",
  "appearance",
  "shortcuts",
  "providers",
  "agents",
  "mcp-servers",
  "resource",
  "about",
];

const PAGE_ORDERS = [0, 10, 20, 30, 40, 50, 55, 60, 70];

describe("A5 设置页顺序快照", () => {
  it("glob 收集 9 个页面，默认落地页不在导航列表内", () => {
    expect(getOverviewPage().id).toBe(DEFAULT_SETTINGS_PAGE_ID);
    expect(getBuiltinPages().map((page) => page.id)).toEqual(PAGE_ORDER);
    expect(
      getBuiltinPages().some((page) => page.id === DEFAULT_SETTINGS_PAGE_ID),
    ).toBe(false);
  });

  it("9 个页面的 order 与改造前一致", () => {
    const orders = [
      getOverviewPage().order,
      ...getBuiltinPages().map((page) => page.order),
    ];
    expect(orders.slice().sort((a, b) => a - b)).toEqual(PAGE_ORDERS);
  });

  it("order 唯一（排序键无并列）", () => {
    const orders = [
      getOverviewPage().order,
      ...getBuiltinPages().map((page) => page.order),
    ];
    expect(new Set(orders).size).toBe(orders.length);
  });
});
