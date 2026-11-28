import { memo, useMemo } from "react";
import { useTranslation } from "react-i18next";
import { anchorOf, anchorsOf, edgeGeometryOf, routeOf } from "./geometry";
import type { CanvasBox, CanvasEdgeView } from "./types";
import styles from "./canvas.module.css";

/** 端点手柄的方位（I68 §6.3）：源 / 目标各一个，拖拽后落到目标卡片锚点。 */
export type EdgeEndpointSide = "source" | "target";

export interface CanvasEdgeProps {
  edge: CanvasEdgeView;
  from: CanvasBox;
  to: CanvasBox;
  gutter: number;
  selected: boolean;
  onSelect: (id: string) => void;
  onHandleDown: (
    id: string,
    side: EdgeEndpointSide,
    event: React.PointerEvent<SVGCircleElement>,
  ) => void;
}

/** 命中带宽度（M4）：细线也能点中，空白处点不中。 */
const HIT_STROKE_WIDTH = 12;
const HANDLE_RADIUS = 6;
const ARROW_PATH = "M 0 0 L -7 -5 L -7 5 Z";

/**
 * 连线渲染器（I68 §6.3 / §6.4）：视觉层只认相位与选中态；命中区、端点手柄是编辑层。
 * 描边、命中、箭头共用同一条 `d`（M2 / M4），锚点按两端盒子相对位置推导（M3）。
 */
function CanvasEdgeImpl({
  edge,
  from,
  to,
  gutter,
  selected,
  onSelect,
  onHandleDown,
}: CanvasEdgeProps) {
  const { t } = useTranslation();
  /** 路由按当前盒子相对位置派生（M1）：卡片被拖到左侧 / 上方后旧路由立刻失效，
      `edge.route` 只是提交时的快照，不能用来决定几何朝向。 */
  const route = routeOf(from, to);
  const geometry = useMemo(
    () => edgeGeometryOf(from, to, route, gutter),
    [from, to, route, gutter],
  );
  const sides = anchorsOf(from, to);
  const sourcePoint = anchorOf(from, sides.source);
  const targetPoint = anchorOf(to, sides.target);
  const showArrow = edge.phase === "passed" || edge.phase === "active";
  const label = `${t("canvas.edge.label")} ${edge.from} → ${edge.to}`;

  const handleKeyDown = (event: React.KeyboardEvent<SVGGElement>) => {
    if (event.key !== "Enter" && event.key !== " ") return;
    event.preventDefault();
    onSelect(edge.id);
  };

  return (
    <g
      className={styles.edge}
      data-phase={edge.phase}
      data-selected={selected}
      data-issue={edge.issue !== undefined}
    >
      {edge.issue !== undefined && <title>{edge.issue}</title>}
      <path
        className={styles.edgeLine}
        data-phase={edge.phase}
        d={geometry.d}
      />
      {showArrow && (
        <path
          className={styles.edgeArrow}
          d={ARROW_PATH}
          transform={`translate(${geometry.arrow.x} ${geometry.arrow.y}) rotate(${geometry.arrow.angle})`}
        />
      )}
      <g
        role="button"
        tabIndex={0}
        aria-pressed={selected}
        aria-label={label}
        onClick={() => onSelect(edge.id)}
        onKeyDown={handleKeyDown}
      >
        <path
          className={styles.edgeHit}
          data-edge-id={edge.id}
          d={geometry.d}
          strokeWidth={HIT_STROKE_WIDTH}
        />
      </g>
      {selected && (
        <>
          <circle
            className={styles.edgeHandle}
            data-edge-handle="source"
            aria-label={`${label} source`}
            r={HANDLE_RADIUS}
            cx={sourcePoint.x}
            cy={sourcePoint.y}
            onPointerDown={(event) => onHandleDown(edge.id, "source", event)}
          />
          <circle
            className={styles.edgeHandle}
            data-edge-handle="target"
            aria-label={`${label} target`}
            r={HANDLE_RADIUS}
            cx={targetPoint.x}
            cy={targetPoint.y}
            onPointerDown={(event) => onHandleDown(edge.id, "target", event)}
          />
        </>
      )}
    </g>
  );
}

export const CanvasEdge = memo(CanvasEdgeImpl);
