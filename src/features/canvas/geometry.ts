import type { CanvasBox, EdgeRoute, Point } from "./types";

export type AnchorSide = "left" | "right" | "top" | "bottom";

/** 箭头（M2）：落点即目标锚点，`angle` 为末段切线角（度，SVG 顺时针为正）。 */
export interface EdgeArrow {
  x: number;
  y: number;
  angle: number;
}

export interface EdgeGeometry {
  d: string;
  arrow: EdgeArrow;
}

export interface EdgeAnchors {
  source: AnchorSide;
  target: AnchorSide;
}

/** 拐角圆角半径（M2）：常量，短段自动折半，不出现尖角拼接。 */
const CORNER_RADIUS = 8;

function centerOf(box: CanvasBox): Point {
  return { x: box.x + box.w / 2, y: box.y + box.h / 2 };
}

export function anchorOf(box: CanvasBox, side: AnchorSide): Point {
  switch (side) {
    case "right":
      return { x: box.x + box.w, y: box.y + box.h / 2 };
    case "left":
      return { x: box.x, y: box.y + box.h / 2 };
    case "bottom":
      return { x: box.x + box.w / 2, y: box.y + box.h };
    case "top":
      return { x: box.x + box.w / 2, y: box.y };
  }
}

/** 两盒相交（严格重叠，边贴边不算）：此时正向锚点会反向，必须绕行。 */
function intersects(a: CanvasBox, b: CanvasBox): boolean {
  return (
    a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h
  );
}

/**
 * 路由派生（M1）：先判方向——目标在源左侧 / 上方取 `outer-track`（否则段长为负画不出线）；
 * 两盒相交时同样取 `outer-track`——正向锚点会落在对方盒子内部，折线要往回折、箭头指反；
 * 目标在右下方按两端盒子缝隙大小取主轴。
 */
export function routeOf(from: CanvasBox, to: CanvasBox): EdgeRoute {
  if (to.x + to.w <= from.x || to.y + to.h <= from.y) return "outer-track";
  if (intersects(from, to)) return "outer-track";
  const toRight = to.x >= from.x + from.w;
  const toBelow = to.y >= from.y + from.h;
  if (toRight && toBelow) {
    return to.x - (from.x + from.w) >= to.y - (from.y + from.h)
      ? "horizontal"
      : "vertical";
  }
  if (toRight) return "horizontal";
  if (toBelow) return "vertical";
  const a = centerOf(from);
  const b = centerOf(to);
  return Math.abs(b.x - a.x) >= Math.abs(b.y - a.y) ? "horizontal" : "vertical";
}

/**
 * 外轨方向（M2）：目标整体在左走「上沿轨道」，整体在上走「左侧轨道」；
 * 两盒相交时按重叠较小的那条轴选轨道——近似并排走上方、近似上下叠放走左侧，
 * 绕行段因此总贴着更近的那条缝，不会横跨整张卡片。
 */
export function outerTrackAxisOf(
  from: CanvasBox,
  to: CanvasBox,
): "top" | "left" {
  if (to.x + to.w <= from.x) return "top";
  if (to.y + to.h <= from.y) return "left";
  const overlapX =
    Math.min(from.x + from.w, to.x + to.w) - Math.max(from.x, to.x);
  const overlapY =
    Math.min(from.y + from.h, to.y + to.h) - Math.max(from.y, to.y);
  return overlapY <= overlapX ? "left" : "top";
}

/**
 * 锚点推导（M3）：按两端盒子相对位置取边，不看 route 常量表。
 * 反向 / 上行取「靠近对方的那条边」，端点手柄与箭头因此落在同一锚点。
 * 外轨两种情况各取一组同侧锚点：走上方轨道取（上 / 上），走左侧轨道取（左 / 左）
 * ——这样绕行不会穿过任何一端盒子。
 */
export function anchorsOf(from: CanvasBox, to: CanvasBox): EdgeAnchors {
  switch (routeOf(from, to)) {
    case "vertical":
      return { source: "bottom", target: "top" };
    case "horizontal":
      return { source: "right", target: "left" };
    case "outer-track":
      return outerTrackAxisOf(from, to) === "top"
        ? { source: "top", target: "top" }
        : { source: "left", target: "left" };
  }
}

function round(value: number): number {
  return Math.round(value * 100) / 100;
}

/** 折线转 SVG path（M2）：拐角按常量半径倒圆，短段半径折半。 */
function roundedPathOf(points: readonly Point[]): string {
  if (points.length === 0) return "";
  const first = points[0];
  let d = `M ${round(first.x)} ${round(first.y)}`;
  for (let index = 1; index < points.length - 1; index += 1) {
    const prev = points[index - 1];
    const corner = points[index];
    const next = points[index + 1];
    const inX = corner.x - prev.x;
    const inY = corner.y - prev.y;
    const outX = next.x - corner.x;
    const outY = next.y - corner.y;
    const inLength = Math.hypot(inX, inY);
    const outLength = Math.hypot(outX, outY);
    if (inLength === 0 || outLength === 0) {
      d += ` L ${round(corner.x)} ${round(corner.y)}`;
      continue;
    }
    const radius = Math.min(CORNER_RADIUS, inLength / 2, outLength / 2);
    const entry = {
      x: corner.x - (inX / inLength) * radius,
      y: corner.y - (inY / inLength) * radius,
    };
    const exit = {
      x: corner.x + (outX / outLength) * radius,
      y: corner.y + (outY / outLength) * radius,
    };
    d += ` L ${round(entry.x)} ${round(entry.y)} Q ${round(corner.x)} ${round(corner.y)} ${round(exit.x)} ${round(exit.y)}`;
  }
  const last = points[points.length - 1];
  d += ` L ${round(last.x)} ${round(last.y)}`;
  return d;
}

function arrowOf(points: readonly Point[]): EdgeArrow {
  const tip = points[points.length - 1];
  const prev = points[points.length - 2] ?? tip;
  const angle = Math.atan2(tip.y - prev.y, tip.x - prev.x) * (180 / Math.PI);
  return { x: tip.x, y: tip.y, angle };
}

/**
 * 边几何（M2）：源锚点起、目标锚点止的 SVG path；同行 / 同列退化为单段直线，
 * 斜置补三段（中缝取两端锚点的中点，即两盒之间那段空隙的中点）；外轨按「目标在左 / 在上」
 * 分两种朝向，参考系取两端盒子包围盒的上沿 / 左沿（而非世界原点），随盒子移动。
 */
export function edgeGeometryOf(
  from: CanvasBox,
  to: CanvasBox,
  route: EdgeRoute,
  gutter: number,
): EdgeGeometry {
  const anchors = anchorsOf(from, to);
  const source = anchorOf(from, anchors.source);
  const target = anchorOf(to, anchors.target);
  const a = centerOf(from);
  const b = centerOf(to);

  let points: readonly Point[];
  switch (route) {
    case "horizontal": {
      if (a.y === b.y) {
        points = [source, target];
        break;
      }
      /** 中缝取两端锚点的中点，即两盒之间那段空隙的中点（取两端盒子中心平均时，
          盒子不等宽会把缝落进宽盒内部，折线先往回折再出去）。 */
      const midX = (source.x + target.x) / 2;
      points = [
        source,
        { x: midX, y: source.y },
        { x: midX, y: target.y },
        target,
      ];
      break;
    }
    case "vertical": {
      if (a.x === b.x) {
        points = [source, target];
        break;
      }
      const midY = (source.y + target.y) / 2;
      points = [
        source,
        { x: source.x, y: midY },
        { x: target.x, y: midY },
        target,
      ];
      break;
    }
    case "outer-track": {
      if (anchors.source === "top") {
        const trackY = Math.min(from.y, to.y) - gutter;
        points = [
          source,
          { x: source.x, y: trackY },
          { x: target.x, y: trackY },
          target,
        ];
        break;
      }
      const trackX = Math.min(from.x, to.x) - gutter;
      points = [
        source,
        { x: trackX, y: source.y },
        { x: trackX, y: target.y },
        target,
      ];
      break;
    }
  }

  return { d: roundedPathOf(points), arrow: arrowOf(points) };
}

/**
 * 连线拖拽预览：与最终连线同构的正交折线（从端口沿出口方向出去、在光标处拐弯），
 * 不用斜直线——斜线既看不出最终走向，也和落下后的正交形态对不上。
 */
export function connectPreviewPathOf(
  start: Point,
  side: AnchorSide,
  point: Point,
): string {
  if (side === "left" || side === "right") {
    if (start.y === point.y) return roundedPathOf([start, point]);
    const midX = (start.x + point.x) / 2;
    return roundedPathOf([
      start,
      { x: midX, y: start.y },
      { x: midX, y: point.y },
      point,
    ]);
  }
  if (start.x === point.x) return roundedPathOf([start, point]);
  const midY = (start.y + point.y) / 2;
  return roundedPathOf([
    start,
    { x: start.x, y: midY },
    { x: point.x, y: midY },
    point,
  ]);
}
