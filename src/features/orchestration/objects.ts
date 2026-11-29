import type { I18nPath } from "@/i18n";
import { outerTrackAxisOf, routeOf } from "../canvas/geometry";
import { CANVAS_METRICS } from "../canvas/layout";
import type {
  CanvasBox,
  CanvasEdgeView,
  CanvasLabelView,
} from "../canvas/types";
import type { OrchCardContext, WorkflowEdge, WorkflowGroup } from "./types";

/**
 * 编排画布的非卡片对象（I69d §5）：边、条件标签、分组标题标签。
 * 三者都不产生 `CanvasCardView`，不进选中序列；几何由两端盒子推导，不存模板。
 */

const CONDITION_LABEL_SIZE = { w: 44, h: 18 };
const LABEL_GAP = 4;
const GROUP_LABEL_PADDING = 8;

const CONDITION_KEYS: Record<WorkflowEdge["condition"], I18nPath | null> = {
  always: null,
  onSuccess: "orch.edge.cond.onSuccess",
  onFailure: "orch.edge.cond.onFailure",
};

function centerOf(box: CanvasBox): { x: number; y: number } {
  return { x: box.x + box.w / 2, y: box.y + box.h / 2 };
}

/**
 * 边（I69d §5.1）：端点节点级直映射；路由按两端盒子相对位置派生（M1）——
 * 模板是 DAG，正常只出 `horizontal` / `vertical`；用户把后继拖到前驱左侧 / 上方时
 * 由 `routeOf` 转 `outer-track`，保证几何段长非负。编辑态 `phase` 恒 `idle`。
 */
export function orchEdgeOf(
  edge: WorkflowEdge,
  from: CanvasBox,
  to: CanvasBox,
): CanvasEdgeView {
  return {
    id: edge.id,
    from: edge.from,
    to: edge.to,
    route: routeOf(from, to),
    phase: "idle",
  };
}

/**
 * 条件标签定位（D9）：与 `edgeGeometryOf` 用同一个 `routeOf` 派生，按路由形态把
 * 44×18 的标签贴到线段外侧并留 4px 空隙——水平单段贴上方、竖直单段贴右侧、
 * 中缝折线贴缝外侧、外轨贴上轨上方 / 左轨左侧，避免连线穿过文字。
 */
function conditionLabelBoxOf(from: CanvasBox, to: CanvasBox): CanvasBox {
  const a = centerOf(from);
  const b = centerOf(to);
  const mid = { x: (a.x + b.x) / 2, y: (a.y + b.y) / 2 };
  const { w, h } = CONDITION_LABEL_SIZE;
  switch (routeOf(from, to)) {
    case "horizontal":
      if (a.y === b.y)
        return { x: mid.x - w / 2, y: mid.y - h - LABEL_GAP, w, h };
      return { x: mid.x - w / 2, y: Math.min(a.y, b.y) - h - LABEL_GAP, w, h };
    case "vertical":
      if (a.x === b.x) return { x: mid.x + LABEL_GAP, y: mid.y - h / 2, w, h };
      return { x: mid.x - w / 2, y: mid.y - h - 2, w, h };
    case "outer-track": {
      if (outerTrackAxisOf(from, to) === "top") {
        const trackY = Math.min(from.y, to.y) - CANVAS_METRICS.loopGutter;
        return { x: mid.x - w / 2, y: trackY - h - LABEL_GAP, w, h };
      }
      const trackX = Math.min(from.x, to.x) - CANVAS_METRICS.loopGutter;
      return { x: trackX - w - LABEL_GAP, y: mid.y - h / 2, w, h };
    }
  }
}

/**
 * 条件标签（I69d §5.2）：`always` 不生成；其余在两端盒子中心连线附近放一个只读标签。
 * 标签不参与几何预算，绝对定位覆盖在连线之外。
 */
export function orchEdgeLabelOf(
  edge: WorkflowEdge,
  from: CanvasBox,
  to: CanvasBox,
  t: OrchCardContext["t"],
): CanvasLabelView | null {
  const key = CONDITION_KEYS[edge.condition];
  if (key === null) return null;
  return {
    id: `cond-${edge.id}`,
    box: conditionLabelBoxOf(from, to),
    text: t(key),
    tone: "muted",
  };
}

/**
 * 分组标题标签（I69d §5.3）：`box` = 成员包围盒外扩 8px，`text` = 组标题。
 * 空分组不画（保存期已拒，渲染层不补建）；虚线框走 INC3 可选字段，默认关闭。
 */
export function orchGroupLabelOf(
  group: WorkflowGroup,
  boxes: readonly CanvasBox[],
  options?: { frame?: boolean },
): CanvasLabelView | null {
  if (boxes.length === 0) return null;

  const left = Math.min(...boxes.map((box) => box.x)) - GROUP_LABEL_PADDING;
  const top = Math.min(...boxes.map((box) => box.y)) - GROUP_LABEL_PADDING;
  const right =
    Math.max(...boxes.map((box) => box.x + box.w)) + GROUP_LABEL_PADDING;
  const bottom =
    Math.max(...boxes.map((box) => box.y + box.h)) + GROUP_LABEL_PADDING;

  const label: CanvasLabelView = {
    id: `group-${group.id}`,
    box: { x: left, y: top, w: right - left, h: bottom - top },
    text: group.title,
    tone: "muted",
  };
  if (options?.frame === true) label.frame = true;
  return label;
}
