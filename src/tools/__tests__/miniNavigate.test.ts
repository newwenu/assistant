import { describe, expect, it } from "vitest";
import { resolveNavigateMode } from "@/tools/framework/miniNavigate";
import { setFeatureTools } from "@/tools/framework/registry";
import timekeeperTool from "@/features/timekeeper/tool/meta";

describe("mini 路由形态判断", () => {
  it("启动器允许保持 mini", () => {
    expect(resolveNavigateMode("/")).toBe("mini");
  });

  it("特性工具未收集时按 normal 处理", () => {
    expect(resolveNavigateMode("/tools/timekeeper")).toBe("normal");
  });

  it("miniFriendly 特性工具收集后允许保持 mini", () => {
    setFeatureTools([timekeeperTool]);
    expect(resolveNavigateMode("/tools/timekeeper")).toBe("mini");
  });

  it("不兼容工具与非工具路由要求 normal", () => {
    expect(resolveNavigateMode("/tools/json-viewer")).toBe("normal");
    expect(resolveNavigateMode("/tools/not-exist")).toBe("normal");
    expect(resolveNavigateMode("/settings/general")).toBe("normal");
    expect(resolveNavigateMode("/history")).toBe("normal");
  });
});
