import { describe, expect, it } from "vitest";

import { toBoxStyle } from "../size";

describe("toBoxStyle", () => {
  it("数字按正方形边长换算两轴 px", () => {
    expect(toBoxStyle(84)).toEqual({ width: "84px", height: "84px" });
  });

  it("CSS 字符串保持原样且两轴同值", () => {
    expect(toBoxStyle("100%")).toEqual({ width: "100%", height: "100%" });
  });

  it("宽高对象分别换算两轴", () => {
    expect(toBoxStyle({ width: 68, height: 84 })).toEqual({
      width: "68px",
      height: "84px",
    });
  });

  it("缺省时回落到默认值", () => {
    expect(toBoxStyle(undefined)).toEqual({
      width: "100%",
      height: "100%",
    });
    expect(toBoxStyle(undefined, 44)).toEqual({
      width: "44px",
      height: "44px",
    });
  });
});
