import { describe, expect, it } from "vitest";

import type { OrbBallGeometry } from "../../stores/orbStore";
import {
  createGeometryReporter,
  geometryFromBall,
  geometryFromConf,
  geometryFromEdges,
} from "../useOrbGeometry";

function geometry(ballWidth: number, ballHeight: number): OrbBallGeometry {
  return {
    ballWidth,
    ballHeight,
    windowWidth: ballWidth + 4,
    windowHeight: ballHeight + 4,
  };
}

describe("geometryFromBall", () => {
  it("窗口尺寸为球尺寸加两侧内边", () => {
    expect(geometryFromBall(68, 84)).toEqual({
      ballWidth: 68,
      ballHeight: 84,
      windowWidth: 72,
      windowHeight: 88,
    });
  });
});

describe("geometryFromEdges", () => {
  it("合法区间内的宽高各自采信", () => {
    expect(geometryFromEdges(60, 84)).toEqual(geometry(60, 84));
  });

  it("null 或缺失时两轴都回落正方形兜底", () => {
    expect(geometryFromEdges(null, null)).toEqual(geometry(84, 84));
    expect(geometryFromEdges(undefined, undefined)).toEqual(geometry(84, 84));
  });

  it("越界或非有限值逐轴回落兜底", () => {
    expect(geometryFromEdges(10, 200)).toEqual(geometry(84, 84));
    expect(geometryFromEdges(Number.NaN, 30)).toEqual(geometry(84, 30));
  });

  it("conf 缺省与字段缺失等价", () => {
    expect(geometryFromConf(null)).toEqual(geometry(84, 84));
    expect(
      geometryFromConf({
        clickThrough: false,
        alwaysOnTop: true,
        opacityPercent: 100,
        hideOnPointerHover: false,
        hoverDelayMs: 0,
        idleOpacityPercent: 85,
        positionX: null,
        positionY: null,
        ballWidth: null,
        ballHeight: null,
      }),
    ).toEqual(geometry(84, 84));
  });
});

describe("createGeometryReporter", () => {
  it("同一时刻只发一个请求，后到的覆盖待发送值", async () => {
    const applied: Array<[number, number]> = [];
    const gate: { release: (() => void) | null } = { release: null };

    const reporter = createGeometryReporter({
      apply: async (width, height) => {
        applied.push([width, height]);
        await new Promise<void>((resolve) => {
          gate.release = resolve;
        });
        return geometry(width, height);
      },
      onGeometry: () => {},
    });

    reporter.report({ width: 504, height: 624 });
    reporter.report({ width: 1000, height: 1000 });
    reporter.report({ width: 720, height: 880 });

    await Promise.resolve();
    expect(applied).toEqual([[504, 624]]);

    gate.release?.();
    await new Promise<void>((resolve) => setTimeout(resolve, 0));
    expect(applied).toEqual([
      [504, 624],
      [720, 880],
    ]);
  });

  it("四舍五入后上报并回传几何", async () => {
    const results: OrbBallGeometry[] = [];
    const reporter = createGeometryReporter({
      apply: (width, height) => Promise.resolve(geometry(width, height)),
      onGeometry: (g) => results.push(g),
    });

    reporter.report({ width: 504.6, height: 623.4 });
    await new Promise<void>((resolve) => setTimeout(resolve, 0));

    expect(results).toEqual([geometry(505, 623)]);
  });

  it("非法尺寸不上报", async () => {
    let calls = 0;
    const reporter = createGeometryReporter({
      apply: (width, height) => {
        calls++;
        return Promise.resolve(geometry(width, height));
      },
      onGeometry: () => {},
    });

    reporter.report({ width: 0, height: 84 });
    reporter.report({ width: Number.NaN, height: 84 });
    await new Promise<void>((resolve) => setTimeout(resolve, 0));

    expect(calls).toBe(0);
  });

  it("失败只回调错误，不中断后续上报", async () => {
    const errors: unknown[] = [];
    const results: OrbBallGeometry[] = [];
    let attempt = 0;
    const reporter = createGeometryReporter({
      apply: (width, height) => {
        attempt++;
        if (attempt === 1) return Promise.reject(new Error("ipc failed"));
        return Promise.resolve(geometry(width, height));
      },
      onGeometry: (g) => results.push(g),
      onError: (e) => errors.push(e),
    });

    reporter.report({ width: 504, height: 624 });
    await new Promise<void>((resolve) => setTimeout(resolve, 0));
    reporter.report({ width: 72, height: 88 });
    await new Promise<void>((resolve) => setTimeout(resolve, 0));

    expect(errors).toHaveLength(1);
    expect(results).toEqual([geometry(72, 88)]);
  });
});
