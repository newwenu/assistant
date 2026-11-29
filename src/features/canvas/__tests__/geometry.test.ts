import { describe, expect, it } from "vitest";
import {
  anchorOf,
  anchorsOf,
  connectPreviewPathOf,
  edgeGeometryOf,
  outerTrackAxisOf,
  routeOf,
} from "@/features/canvas/geometry";
import type { CanvasBox } from "@/features/canvas/types";

const a: CanvasBox = { x: 0, y: 24, w: 132, h: 78 };
const b: CanvasBox = { x: 140, y: 24, w: 132, h: 78 };
const c: CanvasBox = { x: 420, y: 24, w: 132, h: 78 };
const d: CanvasBox = { x: 420, y: 110, w: 132, h: 78 };
const gutter = 16;

describe("anchorOf", () => {
  it("resolves the four sides from a box", () => {
    expect(anchorOf(a, "right")).toEqual({ x: 132, y: 63 });
    expect(anchorOf(a, "left")).toEqual({ x: 0, y: 63 });
    expect(anchorOf(a, "bottom")).toEqual({ x: 66, y: 102 });
    expect(anchorOf(a, "top")).toEqual({ x: 66, y: 24 });
  });
});

describe("routeOf", () => {
  it("covers the four quadrants", () => {
    expect(routeOf(a, b)).toBe("horizontal");
    expect(routeOf(a, c)).toBe("horizontal");
    expect(routeOf(c, d)).toBe("vertical");
    expect(routeOf(d, a)).toBe("outer-track");
  });

  it("routes a target above the source around the outer track", () => {
    const above: CanvasBox = { x: 0, y: -100, w: 132, h: 78 };
    expect(routeOf(a, above)).toBe("outer-track");
  });

  it("picks the main axis by gap size when the target is right and below", () => {
    const wide: CanvasBox = { x: 300, y: 110, w: 132, h: 78 };
    const tall: CanvasBox = { x: 140, y: 200, w: 132, h: 78 };
    expect(routeOf(a, wide)).toBe("horizontal");
    expect(routeOf(a, tall)).toBe("vertical");
  });

  it("routes overlapping boxes around the outer track instead of a backwards dogleg", () => {
    const overlap: CanvasBox = { x: 60, y: 60, w: 132, h: 78 };
    expect(routeOf(a, overlap)).toBe("outer-track");
    expect(outerTrackAxisOf(a, overlap)).toBe("left");
    expect(anchorsOf(a, overlap)).toEqual({ source: "left", target: "left" });
    const geometry = edgeGeometryOf(a, overlap, "outer-track", gutter);
    expect(geometry.d.startsWith("M 0 63")).toBe(true);
    expect(geometry.d.endsWith("L 60 99")).toBe(true);
    expect(geometry.arrow).toEqual({ x: 60, y: 99, angle: 0 });
  });
});

describe("outerTrackAxisOf", () => {
  it("takes the top track for a target on the left and the left track for one above", () => {
    const left: CanvasBox = { x: -300, y: 40, w: 132, h: 78 };
    const above: CanvasBox = { x: 0, y: -100, w: 132, h: 78 };
    expect(outerTrackAxisOf(a, left)).toBe("top");
    expect(outerTrackAxisOf(a, above)).toBe("left");
  });
});

describe("anchorsOf", () => {
  it("derives sides from the relative position, not a route table", () => {
    expect(anchorsOf(a, b)).toEqual({ source: "right", target: "left" });
    expect(anchorsOf(c, d)).toEqual({ source: "bottom", target: "top" });
    const left: CanvasBox = { x: -300, y: 40, w: 132, h: 78 };
    const above: CanvasBox = { x: 0, y: -100, w: 132, h: 78 };
    expect(anchorsOf(a, left)).toEqual({ source: "top", target: "top" });
    expect(anchorsOf(a, above)).toEqual({ source: "left", target: "left" });
  });
});

describe("edgeGeometryOf", () => {
  it("draws a horizontal edge from the right border to the left border", () => {
    const geometry = edgeGeometryOf(a, b, "horizontal", gutter);

    expect(geometry.d).toBe("M 132 63 L 140 63");
    expect(geometry.arrow).toEqual({ x: 140, y: 63, angle: 0 });
  });

  it("draws a vertical edge from the bottom border to the top border", () => {
    const geometry = edgeGeometryOf(c, d, "vertical", gutter);

    expect(geometry.d).toBe("M 486 102 L 486 110");
    expect(geometry.arrow).toEqual({ x: 486, y: 110, angle: 90 });
  });

  it("adds a rounded three-segment dogleg for an offset horizontal pair", () => {
    const offset: CanvasBox = { x: 140, y: 110, w: 132, h: 78 };
    const geometry = edgeGeometryOf(a, offset, "horizontal", gutter);

    expect(geometry.d.startsWith("M 132 63")).toBe(true);
    expect(geometry.d.endsWith("L 140 149")).toBe(true);
    expect(geometry.d.match(/ Q /g)).toHaveLength(2);
    expect(geometry.arrow).toEqual({ x: 140, y: 149, angle: 0 });
  });

  it("adds a rounded three-segment dogleg for an offset vertical pair", () => {
    const offset: CanvasBox = { x: 430, y: 200, w: 132, h: 78 };
    const geometry = edgeGeometryOf(c, offset, "vertical", gutter);

    expect(geometry.d.startsWith("M 486 102")).toBe(true);
    expect(geometry.d.endsWith("L 496 200")).toBe(true);
    expect(geometry.d.match(/ Q /g)).toHaveLength(2);
    expect(geometry.arrow).toEqual({ x: 496, y: 200, angle: 90 });
  });

  it("routes the outer track above the two-box bounding box", () => {
    const geometry = edgeGeometryOf(d, a, "outer-track", gutter);

    expect(geometry.d).toBe(
      "M 486 110 L 486 16 Q 486 8 478 8 L 74 8 Q 66 8 66 16 L 66 24",
    );
    expect(geometry.arrow).toEqual({ x: 66, y: 24, angle: 90 });
  });

  it("routes the outer track beside the two-box bounding box when the target is above", () => {
    const above: CanvasBox = { x: 0, y: -100, w: 132, h: 78 };
    const geometry = edgeGeometryOf(a, above, "outer-track", gutter);

    expect(geometry.d).toBe(
      "M 0 63 L -8 63 Q -16 63 -16 55 L -16 -53 Q -16 -61 -8 -61 L 0 -61",
    );
    expect(geometry.arrow).toEqual({ x: 0, y: -61, angle: 0 });
  });

  it("starts at the source anchor and ends at the target anchor in every quadrant", () => {
    const rightBelow: CanvasBox = { x: 300, y: 200, w: 132, h: 78 };
    const right: CanvasBox = { x: 300, y: 40, w: 132, h: 78 };
    const leftAbove: CanvasBox = { x: -300, y: -200, w: 132, h: 78 };
    const left: CanvasBox = { x: -300, y: 40, w: 132, h: 78 };
    const above: CanvasBox = { x: 0, y: -200, w: 132, h: 78 };
    const below: CanvasBox = { x: 0, y: 200, w: 132, h: 78 };
    const cases = [rightBelow, right, leftAbove, left, above, below];

    for (const to of cases) {
      const route = routeOf(a, to);
      const anchors = anchorsOf(a, to);
      const source = anchorOf(a, anchors.source);
      const target = anchorOf(to, anchors.target);
      const geometry = edgeGeometryOf(a, to, route, gutter);

      expect(geometry.d.startsWith(`M ${source.x} ${source.y}`)).toBe(true);
      expect(geometry.d.endsWith(`L ${target.x} ${target.y}`)).toBe(true);
      expect(geometry.arrow.x).toBe(target.x);
      expect(geometry.arrow.y).toBe(target.y);
      expect(Number.isFinite(geometry.arrow.angle)).toBe(true);
    }
  });

  it("never places the path inside either endpoint box", () => {
    const geometry = edgeGeometryOf(a, b, "horizontal", gutter);

    expect(geometry.d.startsWith(`M ${a.x + a.w} `)).toBe(true);
    expect(geometry.d.endsWith(`L ${b.x} ${b.y + b.h / 2}`)).toBe(true);
  });

  it("puts the dogleg seam in the gap between anchors, not inside the wider box", () => {
    const wide: CanvasBox = { x: 200, y: 140, w: 300, h: 78 };
    expect(routeOf(a, wide)).toBe("horizontal");
    const geometry = edgeGeometryOf(a, wide, "horizontal", gutter);

    expect(geometry.d.startsWith("M 132 63")).toBe(true);
    expect(geometry.d).toContain("Q 166 63");
    expect(geometry.d).toContain("Q 166 179");
    expect(geometry.d.endsWith("L 200 179")).toBe(true);
  });
});

describe("connectPreviewPathOf", () => {
  it("draws a straight preview for a horizontal port when the cursor stays level", () => {
    expect(
      connectPreviewPathOf({ x: 132, y: 63 }, "right", { x: 400, y: 63 }),
    ).toBe("M 132 63 L 400 63");
  });

  it("draws the same orthogonal dogleg the dropped edge will use", () => {
    const d = connectPreviewPathOf({ x: 132, y: 63 }, "right", {
      x: 400,
      y: 200,
    });

    expect(d.startsWith("M 132 63")).toBe(true);
    expect(d).toContain("Q 266 63");
    expect(d).toContain("Q 266 200");
    expect(d.endsWith("L 400 200")).toBe(true);
  });

  it("turns vertically for a bottom port", () => {
    expect(
      connectPreviewPathOf({ x: 66, y: 102 }, "bottom", { x: 66, y: 300 }),
    ).toBe("M 66 102 L 66 300");
  });
});
