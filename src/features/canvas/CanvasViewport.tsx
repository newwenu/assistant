import { MinusOutlined, PlusOutlined, ReloadOutlined } from "@ant-design/icons";
import { Button } from "antd";
import {
  useCallback,
  useEffect,
  useMemo,
  useRef,
  useState,
  type CSSProperties,
  type ReactNode,
  type RefObject,
} from "react";
import { useTranslation } from "react-i18next";
import { CANVAS_METRICS } from "./layout";
import { anchorOf, anchorsOf, connectPreviewPathOf, routeOf } from "./geometry";
import {
  anchorWithinViewport,
  gestureCenter,
  gestureDistance,
  normalizeWheelDelta,
  panBy,
  pinchTo,
  resetViewport,
  wheelZoomFactor,
  zoomAt,
  type CanvasViewportState,
} from "./viewport";
import type {
  CanvasCardView,
  CanvasEdgeView,
  CanvasLabelView,
  CanvasBox,
  CanvasPortSide,
  EdgeRoute,
  PaletteDragOut,
  PlaceSource,
  Point,
  RectLike,
} from "./types";
import { CanvasCard } from "./CanvasCard";
import { CanvasEdge, type EdgeEndpointSide } from "./CanvasEdge";
import { CanvasLabel } from "./CanvasLabel";
import { CanvasLegend, type CanvasLegendGroup } from "./CanvasLegend";
import styles from "./canvas.module.css";

const ZOOM_IN_FACTOR = 1.1;
const ZOOM_OUT_FACTOR = 1 / 1.1;
const WHEEL_PAN_FACTOR = 0.5;
const PINCH_POINTER_COUNT = 2;
/** 拖拽与点击的分界（§7.8）：位移超过 3px 视为拖拽，未超过视为点击。 */
const DRAG_THRESHOLD = 3;
/** 拖拽结束后抑制同一次手势合成的 click，避免「拖一下就选中」。 */
const CLICK_SUPPRESS_MS = 400;
/**
 * 只有真正移动焦点的按键才算「键盘导航」：按 Shift（横向平移）、Ctrl+0（复位）、
 * Esc（清选中）时浏览器同样会把当前焦点元素判成 `:focus-visible`，在指针模态下
 * 会凭空长出一圈焦点框，故只认 `Tab`（含 Shift+Tab）。
 */
const KEYBOARD_NAV_KEYS: ReadonlySet<string> = new Set(["Tab"]);
/** 端点手柄半径（I68 §6.3）：画在卡片之上的独立手柄层，选中边时两个端点各一个。 */
const EDGE_HANDLE_RADIUS = 6;

interface CanvasPointer {
  x: number;
  y: number;
  onCard: boolean;
}

interface CardDragState {
  pointerId: number;
  id: string;
  startX: number;
  startY: number;
  box: CanvasBox;
  moved: boolean;
  /** 回收区矩形：拖拽开始时读一次，后续移动只做坐标比较（I89 U9）。 */
  trash: DOMRect | null;
}

interface ReconnectState {
  pointerId: number;
  id: string;
  side: EdgeEndpointSide;
}

interface ConnectState {
  pointerId: number;
  from: string;
  side: CanvasPortSide;
  start: Point;
}

interface EdgeEndpoints {
  from: string;
  to: string;
  /** 端点改写后按 M1 重算的路由（派生值，不进草稿）。 */
  route?: EdgeRoute;
}

/**
 * 视口状态跨实例保留（§9.1）：内容换了，视口仍然有意义；选中则随内容清空。
 * 只存一份模块级快照，不写 store、不进任何 DTO（N1 / N2）。
 */
let persistedViewport: CanvasViewportState | null = null;

export interface CanvasPlaceRequest {
  kind: string;
  /** 递增令牌：变化即请求在视口中心落一张卡片。 */
  token: number;
}

/**
 * 定位请求（I69c §3.6）：汇总列表点击后把目标盒子平移到视口中心。
 * 只改视口 `x` / `y`，不改缩放、不改任何卡片与模板数据。
 */
export interface CanvasFocusRequest {
  box: CanvasBox;
  /** 递增令牌：变化即请求平移视口。 */
  token: number;
}

export interface CanvasEditMove {
  id: string;
  x: number;
  y: number;
}

export interface CanvasEditEdge {
  id: string;
  from: string;
  to: string;
}

export interface CanvasEditResult {
  moved: readonly CanvasEditMove[];
  removed: {
    nodes: readonly string[];
    edges: readonly string[];
  };
  addedEdges: readonly CanvasEditEdge[];
  rewired: readonly CanvasEditEdge[];
}

export interface CanvasViewportProps {
  cards: readonly CanvasCardView[];
  edges?: readonly CanvasEdgeView[];
  labels?: readonly CanvasLabelView[];
  legendGroups?: readonly CanvasLegendGroup[];
  showFacilityLegend?: boolean;
  header?: ReactNode;
  /** 首次挂载时的视口；一旦用户操作过，视口按 §9.1 跨实例保留。 */
  initialViewport?: CanvasViewportState;
  selectedId?: string | null;
  onSelect?: (id: string | null) => void;
  /** 外轨连线的绕行间距；默认取观测栅格度量，画布预设传 `CARD_METRICS.loopGutter`。 */
  gutter?: number;
  /** 放置栏落下的卡片（编辑层会话状态，由调用方持有；不持久化）。 */
  placedCards?: readonly CanvasCardView[];
  /** 从放置栏落卡：把类别、落点与来源交给调用方生成卡片。 */
  onDropCard?: (kind: string, point: Point, source: PlaceSource) => void;
  /** 放置栏回车的落点请求：视口中心，由视口算好世界坐标再回调。 */
  placeRequest?: CanvasPlaceRequest | null;
  /** 放置栏拖出会话：视口接管指针、画落点预览，画布内松手才落卡（I89 U10）。 */
  paletteDrag?: PaletteDragOut | null;
  /** 拖出会话结束（落卡或取消）：视口回调，调用方据此清空会话（I89 U10）。 */
  onPaletteDragDone?: () => void;
  /** 汇总列表点击定位：把目标盒子平移到视口中心（只改视口平移，不改缩放）。 */
  focusRequest?: CanvasFocusRequest | null;
  /** 恢复默认视图：令牌变化即回到 `initialViewport` 基线（I89 J24）。 */
  resetRequest?: { token: number } | null;
  /** 放置栏拖入时的落点预览框尺寸；省略则取观测栅格单元。 */
  dropPreviewSize?: { w: number; h: number };
  /** 回收区根节点：卡片拖到其矩形内松手即删除（I89 U7 / U9）。 */
  trashRef?: RefObject<HTMLElement | null>;
  /** 指针进入 / 离开回收区：由调用方切换回收区高亮（I89 U8）。 */
  onTrashHover?: (active: boolean) => void;
  onEditResult?: (result: CanvasEditResult) => void;
}

function boxesOf(cards: readonly CanvasCardView[]): Map<string, CanvasBox> {
  const boxes = new Map<string, CanvasBox>();
  for (const card of cards) boxes.set(card.id, card.box);
  return boxes;
}

function cardIdAtPoint(clientX: number, clientY: number): string | null {
  if (typeof document.elementFromPoint !== "function") return null;
  const element = document.elementFromPoint(clientX, clientY);
  if (!(element instanceof Element)) return null;
  const card = element.closest("[data-canvas-card]");
  if (!(card instanceof HTMLElement)) return null;
  return card.dataset.cardId ?? null;
}

/**
 * 回收区判定只用矩形包含：被拖动的卡片恒在指针下方，`elementFromPoint`
 * 会命中卡片本身（I89 U9）。矩形在拖拽开始时读一次，这里只做坐标比较。
 */
function isPointInRect(
  rect: RectLike | null,
  clientX: number,
  clientY: number,
): boolean {
  if (rect === null) return false;
  return (
    clientX >= rect.left &&
    clientX <= rect.right &&
    clientY >= rect.top &&
    clientY <= rect.bottom
  );
}

export function CanvasViewport({
  cards,
  edges = [],
  labels = [],
  legendGroups,
  showFacilityLegend,
  header,
  initialViewport,
  selectedId,
  onSelect,
  gutter = CANVAS_METRICS.loopGutter,
  placedCards = [],
  onDropCard,
  placeRequest = null,
  paletteDrag = null,
  onPaletteDragDone,
  dropPreviewSize = { w: CANVAS_METRICS.cellW, h: CANVAS_METRICS.cellH },
  focusRequest = null,
  resetRequest = null,
  trashRef,
  onTrashHover,
  onEditResult,
}: CanvasViewportProps) {
  const { t } = useTranslation();
  const surfaceRef = useRef<HTMLDivElement | null>(null);
  const rectRef = useRef<DOMRect | null>(null);
  const dragRef = useRef<{
    pointerId: number;
    x: number;
    y: number;
    dx: number;
    dy: number;
  } | null>(null);
  const pointersRef = useRef<Map<number, CanvasPointer>>(new Map());
  const pinchRef = useRef<{
    center: Point;
    distance: number;
  } | null>(null);
  const wheelRef = useRef<{
    dx: number;
    dy: number;
    zoomFactor: number;
    anchor: Point | null;
  } | null>(null);
  const frameRef = useRef<number | null>(null);
  const [viewport, setViewport] = useState<CanvasViewportState>(
    () => persistedViewport ?? initialViewport ?? resetViewport(),
  );
  const viewportRef = useRef<CanvasViewportState>(viewport);
  const [panning, setPanning] = useState(false);
  const [internalSelected, setInternalSelected] = useState<string | null>(null);
  /**
   * 输入模态（指针 / 键盘）：只用来决定焦点框是否显示，不进任何几何与投影。
   * 指针模态下抑制 `:focus-visible`，避免「点过画布后按 Shift 横向平移」时
   * 视口或卡片上冒出伪焦点框；真正的键盘导航（Tab / 方向键等）仍保留 2px 描边。
   */
  const [inputModality, setInputModality] = useState<"pointer" | "keyboard">(
    "pointer",
  );

  /**
   * 编辑层会话状态（§5.1 / §6.1）：只存位移、删除与端点改写，不回写预设、不持久化。
   * 内容仍由 `cards` / `edges` 提供，故投影刷新不会覆盖用户的编辑结果。
   */
  const [movedBoxes, setMovedBoxes] = useState<ReadonlyMap<string, CanvasBox>>(
    new Map(),
  );
  const [removedCards, setRemovedCards] = useState<ReadonlySet<string>>(
    new Set(),
  );
  const [removedEdges, setRemovedEdges] = useState<ReadonlySet<string>>(
    new Set(),
  );
  const [edgeEndpoints, setEdgeEndpoints] = useState<
    ReadonlyMap<string, EdgeEndpoints>
  >(new Map());
  const [addedEdges, setAddedEdges] = useState<readonly CanvasEdgeView[]>([]);
  const [connectPreview, setConnectPreview] = useState<{
    start: Point;
    side: CanvasPortSide;
    point: Point;
  } | null>(null);
  /** 放置栏拖入中的落点预览（世界坐标左上角；松手即清空）。 */
  const [dropPoint, setDropPoint] = useState<Point | null>(null);

  const cardDragRef = useRef<CardDragState | null>(null);
  const reconnectRef = useRef<ReconnectState | null>(null);
  const connectRef = useRef<ConnectState | null>(null);
  /** 边命中区上的「轻点」候选：指针被视口捕获后合成 click 落不到 path 上，
      选中改由 pointerup 落定（与卡片同一口径）。 */
  const edgeTapRef = useRef<{
    pointerId: number;
    id: string;
    x: number;
    y: number;
  } | null>(null);
  const suppressClickUntilRef = useRef(0);
  const cardsRef = useRef(cards);
  const boxesRef = useRef<Map<string, CanvasBox>>(new Map());
  const onDropCardRef = useRef(onDropCard);
  onDropCardRef.current = onDropCard;
  const onPaletteDragDoneRef = useRef(onPaletteDragDone);
  onPaletteDragDoneRef.current = onPaletteDragDone;
  const onEditResultRef = useRef(onEditResult);
  onEditResultRef.current = onEditResult;
  const edgeEndpointsRef = useRef(edgeEndpoints);
  edgeEndpointsRef.current = edgeEndpoints;
  const edgesRef = useRef(edges);
  edgesRef.current = edges;
  const addedEdgesRef = useRef(addedEdges);
  addedEdgesRef.current = addedEdges;
  /** 位移的最新值（状态更新可能晚于 pointerup，故用镜像引用取终值回填）。 */
  const movedBoxesRef = useRef<ReadonlyMap<string, CanvasBox>>(new Map());

  const emitEditResult = useCallback((result: CanvasEditResult) => {
    onEditResultRef.current?.(result);
  }, []);

  const selected = selectedId === undefined ? internalSelected : selectedId;

  const commit = useCallback((next: CanvasViewportState) => {
    persistedViewport = next;
    viewportRef.current = next;
    setViewport(next);
  }, []);

  useEffect(() => {
    if (cardsRef.current === cards) return;
    cardsRef.current = cards;
    if (selectedId === undefined) setInternalSelected(null);
  }, [cards, selectedId]);

  const select = useCallback(
    (id: string | null) => {
      if (selectedId === undefined) setInternalSelected(id);
      onSelect?.(id);
    },
    [onSelect, selectedId],
  );

  /** 拖拽结束后，同一次手势的 click 不应再改变选中（§7.8）。 */
  const selectCard = useCallback(
    (id: string) => {
      if (performance.now() < suppressClickUntilRef.current) return;
      select(id);
    },
    [select],
  );

  /** 回收区高亮只在跨过边界时回调一次，避免每次 pointermove 都写状态（I89 U8）。 */
  const trashHoverRef = useRef(false);
  const setTrashHover = useCallback(
    (active: boolean) => {
      if (trashHoverRef.current === active) return;
      trashHoverRef.current = active;
      onTrashHover?.(active);
    },
    [onTrashHover],
  );

  /**
   * 删除卡片的唯一出口：Delete 键与「拖回回收区」共用同一条链路（I89 J17）。
   * 级联边先记进 `removedEdges`，模板侧的 `applyEditResult` 再按 `removed.nodes` 合并。
   */
  const removeCard = useCallback(
    (id: string) => {
      setRemovedCards((prev) => new Set(prev).add(id));
      setRemovedEdges((prev) => {
        const next = new Set(prev);
        for (const edge of [...edges, ...addedEdges]) {
          if (edge.from === id || edge.to === id) next.add(edge.id);
        }
        return next;
      });
      setMovedBoxes((prev) => {
        if (!prev.has(id)) return prev;
        const next = new Map(prev);
        next.delete(id);
        movedBoxesRef.current = next;
        return next;
      });
      emitEditResult({
        moved: [],
        removed: { nodes: [id], edges: [] },
        addedEdges: [],
        rewired: [],
      });
    },
    [addedEdges, edges, emitEditResult],
  );

  /** 任何指针按下都回到指针模态（含浮层控件，故挂在根节点捕获阶段）。 */
  const markPointerModality = useCallback(() => {
    setInputModality("pointer");
  }, []);

  /** 只有 `Tab` / `Shift+Tab` 才算键盘导航；修饰键与快捷键不切换模态。 */
  const markKeyboardModality = useCallback(
    (event: React.KeyboardEvent<HTMLDivElement>) => {
      if (!KEYBOARD_NAV_KEYS.has(event.key)) return;
      setInputModality("keyboard");
    },
    [],
  );

  /**
   * 视口矩形只在指针 / 滚轮 / 按钮处理器里读一次（§6.2）：不进渲染路径，
   * 也不参与任何几何推导；拖拽期间沿用同一份快照。
   */
  const readRect = useCallback((): DOMRect | null => {
    const surface = surfaceRef.current;
    if (surface === null) return null;
    const rect = surface.getBoundingClientRect();
    rectRef.current = rect;
    return rect;
  }, []);

  const surfaceCenter = useCallback((): Point | null => {
    const rect = readRect();
    if (rect === null) return null;
    return { x: rect.width / 2, y: rect.height / 2 };
  }, [readRect]);

  /** 屏幕坐标 → 世界坐标（编辑层位移用；不进渲染路径）。 */
  const worldPointOf = useCallback(
    (clientX: number, clientY: number): Point | null => {
      const rect = rectRef.current ?? readRect();
      if (rect === null) return null;
      const { x, y, scale } = viewportRef.current;
      return {
        x: (clientX - rect.left - x) / scale,
        y: (clientY - rect.top - y) / scale,
      };
    },
    [readRect],
  );

  const zoomBy = useCallback(
    (factor: number) => {
      const anchor = surfaceCenter();
      if (anchor === null) return;
      commit(zoomAt(viewportRef.current, anchor, factor));
    },
    [commit, surfaceCenter],
  );

  /**
   * 复位回到调用方给的基线（`initialViewport`），而不是硬编码的世界原点：
   * 示例页把内容让开浮层后，复位若跳回 `(0, 0)` 会与首次进入的位置不一致。
   */
  const reset = useCallback(() => {
    commit(resetViewport(initialViewport));
  }, [commit, initialViewport]);

  /**
   * 单帧合帧（§12.6 允许的唯一 rAF 用法）：拖拽、双指、滚轮共用同一帧回调。
   * 三者按「双指 → 滚轮 → 单指拖拽」顺序叠加到同一份 next 状态，
   * 一帧最多一次提交，高回报率触控板不会打穿 React 渲染。
   */
  const flushGesture = useCallback(() => {
    frameRef.current = null;
    let next = viewportRef.current;
    let changed = false;

    const pinch = pinchRef.current;
    if (pinch !== null) {
      const points = Array.from(pointersRef.current.values());
      if (points.length === PINCH_POINTER_COUNT) {
        const center = gestureCenter(points[0], points[1]);
        const distance = gestureDistance(points[0], points[1]);
        pinchRef.current = { center, distance };
        next = pinchTo(next, pinch.center, pinch.distance, center, distance);
        changed = true;
      }
    }

    const wheel = wheelRef.current;
    if (wheel !== null) {
      wheelRef.current = null;
      if (wheel.anchor !== null && wheel.zoomFactor !== 1) {
        next = zoomAt(next, wheel.anchor, wheel.zoomFactor);
        changed = true;
      }
      if (wheel.dx !== 0 || wheel.dy !== 0) {
        next = panBy(next, wheel.dx, wheel.dy);
        changed = true;
      }
    }

    const drag = dragRef.current;
    if (drag !== null && (drag.dx !== 0 || drag.dy !== 0)) {
      next = panBy(next, drag.dx, drag.dy);
      drag.dx = 0;
      drag.dy = 0;
      changed = true;
    }

    if (changed) commit(next);
  }, [commit]);

  const scheduleGesture = useCallback(() => {
    if (frameRef.current !== null) return;
    frameRef.current = requestAnimationFrame(flushGesture);
  }, [flushGesture]);

  useEffect(
    () => () => {
      if (frameRef.current !== null) cancelAnimationFrame(frameRef.current);
      frameRef.current = null;
    },
    [],
  );

  useEffect(() => {
    const surface = surfaceRef.current;
    if (surface === null) return undefined;

    const accumulateWheel = (): {
      dx: number;
      dy: number;
      zoomFactor: number;
      anchor: Point | null;
    } => {
      const pending = wheelRef.current ?? {
        dx: 0,
        dy: 0,
        zoomFactor: 1,
        anchor: null,
      };
      wheelRef.current = pending;
      return pending;
    };

    const handleWheel = (event: WheelEvent) => {
      event.preventDefault();
      const delta = normalizeWheelDelta(event);

      if (event.ctrlKey || event.metaKey) {
        const rect = readRect();
        if (rect === null) return;
        const pending = accumulateWheel();
        pending.zoomFactor *= wheelZoomFactor(delta.y);
        pending.anchor = anchorWithinViewport(
          { x: event.clientX - rect.left, y: event.clientY - rect.top },
          rect.width,
          rect.height,
        );
        scheduleGesture();
        return;
      }

      const pending = accumulateWheel();
      if (event.shiftKey) {
        pending.dx -= delta.y * WHEEL_PAN_FACTOR;
      } else {
        pending.dx -= delta.x * WHEEL_PAN_FACTOR;
        pending.dy -= delta.y * WHEEL_PAN_FACTOR;
      }
      scheduleGesture();
    };

    surface.addEventListener("wheel", handleWheel, { passive: false });
    return () => surface.removeEventListener("wheel", handleWheel);
  }, [readRect, scheduleGesture]);

  const beginPan = useCallback(
    (pointerId: number, x: number, y: number) => {
      readRect();
      dragRef.current = { pointerId, x, y, dx: 0, dy: 0 };
      setPanning(true);
    },
    [readRect],
  );

  const beginPinch = useCallback(() => {
    const points = Array.from(pointersRef.current.values());
    if (points.length !== PINCH_POINTER_COUNT) return;
    dragRef.current = null;
    cardDragRef.current = null;
    setTrashHover(false);
    pinchRef.current = {
      center: gestureCenter(points[0], points[1]),
      distance: gestureDistance(points[0], points[1]),
    };
    setPanning(true);
  }, [setTrashHover]);

  const handlePointerDown = useCallback(
    (event: React.PointerEvent<HTMLDivElement>) => {
      if (event.pointerType === "mouse" && event.button !== 0) return;
      if (pinchRef.current !== null) return;

      const target = event.target;
      const element = target instanceof Element ? target : null;
      const cardElement = element?.closest("[data-canvas-card]") ?? null;
      const onCard = cardElement !== null;
      const edgeId =
        element?.closest("[data-edge-id]")?.getAttribute("data-edge-id") ??
        null;
      pointersRef.current.set(event.pointerId, {
        x: event.clientX,
        y: event.clientY,
        onCard,
      });
      // 卡片上的指针也捕获到视口：点击仍由 click 合成事件决定（target 取
      // pointerdown/up 的共同祖先），但指针移出视口后不会留下陈旧条目。
      event.currentTarget.setPointerCapture(event.pointerId);

      if (pointersRef.current.size === PINCH_POINTER_COUNT) {
        beginPinch();
        return;
      }

      if (onCard && cardElement instanceof HTMLElement) {
        const id = cardElement.dataset.cardId;
        const box = id === undefined ? undefined : boxesRef.current.get(id);
        if (id !== undefined && box !== undefined) {
          readRect();
          cardDragRef.current = {
            pointerId: event.pointerId,
            id,
            startX: event.clientX,
            startY: event.clientY,
            box,
            moved: false,
            trash: trashRef?.current?.getBoundingClientRect() ?? null,
          };
        }
        return;
      }

      // 连线命中区 / 端点手柄是编辑对象，不参与视口平移。
      if (element?.closest("[data-edge-id], [data-edge-handle]") != null) {
        if (edgeId !== null) {
          edgeTapRef.current = {
            pointerId: event.pointerId,
            id: edgeId,
            x: event.clientX,
            y: event.clientY,
          };
        }
        return;
      }

      beginPan(event.pointerId, event.clientX, event.clientY);
    },
    [beginPan, beginPinch, readRect, trashRef],
  );

  const handlePointerMove = useCallback(
    (event: React.PointerEvent<HTMLDivElement>) => {
      const pointer = pointersRef.current.get(event.pointerId);

      if (
        connectRef.current !== null &&
        connectRef.current.pointerId === event.pointerId
      ) {
        const point = worldPointOf(event.clientX, event.clientY);
        if (point !== null) {
          setConnectPreview({
            start: connectRef.current.start,
            side: connectRef.current.side,
            point,
          });
        }
        if (pointer !== undefined) {
          pointer.x = event.clientX;
          pointer.y = event.clientY;
        }
        return;
      }

      if (pointer === undefined) return;
      pointer.x = event.clientX;
      pointer.y = event.clientY;

      const edgeTap = edgeTapRef.current;
      if (
        edgeTap !== null &&
        edgeTap.pointerId === event.pointerId &&
        Math.hypot(event.clientX - edgeTap.x, event.clientY - edgeTap.y) >
          DRAG_THRESHOLD
      ) {
        edgeTapRef.current = null;
      }

      if (pinchRef.current !== null) {
        scheduleGesture();
        return;
      }

      const cardDrag = cardDragRef.current;
      if (cardDrag !== null && cardDrag.pointerId === event.pointerId) {
        const dx =
          (event.clientX - cardDrag.startX) / viewportRef.current.scale;
        const dy =
          (event.clientY - cardDrag.startY) / viewportRef.current.scale;
        if (
          !cardDrag.moved &&
          Math.hypot(
            event.clientX - cardDrag.startX,
            event.clientY - cardDrag.startY,
          ) > DRAG_THRESHOLD
        ) {
          cardDrag.moved = true;
        }
        if (cardDrag.moved) {
          const box: CanvasBox = {
            x: cardDrag.box.x + dx,
            y: cardDrag.box.y + dy,
            w: cardDrag.box.w,
            h: cardDrag.box.h,
          };
          setMovedBoxes((prev) => {
            const next = new Map(prev).set(cardDrag.id, box);
            movedBoxesRef.current = next;
            return next;
          });
          setTrashHover(
            isPointInRect(cardDrag.trash, event.clientX, event.clientY),
          );
        }
        return;
      }

      const drag = dragRef.current;
      if (drag === null || drag.pointerId !== event.pointerId) return;
      drag.dx += event.clientX - drag.x;
      drag.dy += event.clientY - drag.y;
      drag.x = event.clientX;
      drag.y = event.clientY;
      scheduleGesture();
    },
    [scheduleGesture, setTrashHover, worldPointOf],
  );

  /** 端点手柄拖拽落到另一张卡片：只改写端点，不校验类型、不重算区带（§6.4 E5）。 */
  const finishReconnect = useCallback(
    (event: React.PointerEvent<HTMLDivElement>) => {
      const reconnect = reconnectRef.current;
      if (reconnect === null) return;
      reconnectRef.current = null;
      const targetId = cardIdAtPoint(event.clientX, event.clientY);
      if (targetId !== null) {
        const current = edgeEndpointsRef.current.get(reconnect.id);
        const next: EdgeEndpoints = {
          from:
            reconnect.side === "source"
              ? targetId
              : (current?.from ?? targetId),
          to:
            reconnect.side === "target" ? targetId : (current?.to ?? targetId),
        };
        if (next.from === next.to) {
          return;
        }
        const nextFrom = boxesRef.current.get(next.from);
        const nextTo = boxesRef.current.get(next.to);
        if (nextFrom !== undefined && nextTo !== undefined) {
          next.route = routeOf(nextFrom, nextTo);
        }
        const base =
          edgesRef.current.find((edge) => edge.id === reconnect.id) ??
          addedEdgesRef.current.find((edge) => edge.id === reconnect.id);
        const before = current ?? base;
        setEdgeEndpoints((prev) => new Map(prev).set(reconnect.id, next));
        if (
          before !== undefined &&
          (next.from !== before.from || next.to !== before.to)
        ) {
          emitEditResult({
            moved: [],
            removed: { nodes: [], edges: [] },
            addedEdges: [],
            rewired: [{ id: reconnect.id, from: next.from, to: next.to }],
          });
        }
      }
      if (event.currentTarget.hasPointerCapture(event.pointerId)) {
        event.currentTarget.releasePointerCapture(event.pointerId);
      }
    },
    [emitEditResult],
  );

  /** 从占位端口圆点拖出，落在另一张卡片：新建一条示例连线（会话状态，不持久化）。 */
  const finishConnect = useCallback(
    (event: React.PointerEvent<HTMLDivElement>) => {
      const connect = connectRef.current;
      if (connect === null) return;
      connectRef.current = null;
      setConnectPreview(null);
      const targetId = cardIdAtPoint(event.clientX, event.clientY);
      if (targetId !== null && targetId !== connect.from) {
        const fromBox = boxesRef.current.get(connect.from);
        const toBox = boxesRef.current.get(targetId);
        const route =
          fromBox !== undefined && toBox !== undefined
            ? routeOf(fromBox, toBox)
            : "horizontal";
        const id = `${connect.from}->${targetId}-${Math.round(performance.now())}`;
        setAddedEdges((prev) => [
          ...prev,
          { id, from: connect.from, to: targetId, route, phase: "idle" },
        ]);
        emitEditResult({
          moved: [],
          removed: { nodes: [], edges: [] },
          addedEdges: [{ id, from: connect.from, to: targetId }],
          rewired: [],
        });
      }
      if (event.currentTarget.hasPointerCapture(event.pointerId)) {
        event.currentTarget.releasePointerCapture(event.pointerId);
      }
    },
    [emitEditResult],
  );

  const endPointer = useCallback(
    (event: React.PointerEvent<HTMLDivElement>) => {
      if (
        reconnectRef.current !== null &&
        reconnectRef.current.pointerId === event.pointerId
      ) {
        finishReconnect(event);
        return;
      }

      if (
        connectRef.current !== null &&
        connectRef.current.pointerId === event.pointerId
      ) {
        finishConnect(event);
        return;
      }

      const pointer = pointersRef.current.get(event.pointerId);
      if (pointer === undefined) return;
      pointer.x = event.clientX;
      pointer.y = event.clientY;

      if (frameRef.current !== null) {
        cancelAnimationFrame(frameRef.current);
        frameRef.current = null;
      }

      const pinch = pinchRef.current;
      pinchRef.current = null;
      if (pinch !== null && pointersRef.current.size === PINCH_POINTER_COUNT) {
        const points = Array.from(pointersRef.current.values());
        const center = gestureCenter(points[0], points[1]);
        const distance = gestureDistance(points[0], points[1]);
        commit(
          pinchTo(
            viewportRef.current,
            pinch.center,
            pinch.distance,
            center,
            distance,
          ),
        );
      } else {
        flushGesture();
      }

      const cardDrag = cardDragRef.current;
      if (cardDrag !== null && cardDrag.pointerId === event.pointerId) {
        cardDragRef.current = null;
        setTrashHover(false);
        const droppedOnTrash =
          event.type !== "pointercancel" &&
          cardDrag.moved &&
          isPointInRect(cardDrag.trash, event.clientX, event.clientY);
        if (droppedOnTrash) {
          suppressClickUntilRef.current = performance.now() + CLICK_SUPPRESS_MS;
          if (selected === cardDrag.id) select(null);
          removeCard(cardDrag.id);
        } else if (cardDrag.moved) {
          suppressClickUntilRef.current = performance.now() + CLICK_SUPPRESS_MS;
          const box = movedBoxesRef.current.get(cardDrag.id);
          if (box !== undefined) {
            emitEditResult({
              moved: [{ id: cardDrag.id, x: box.x, y: box.y }],
              removed: { nodes: [], edges: [] },
              addedEdges: [],
              rewired: [],
            });
          }
        } else {
          selectCard(cardDrag.id);
        }
      }

      const edgeTap = edgeTapRef.current;
      if (edgeTap !== null && edgeTap.pointerId === event.pointerId) {
        edgeTapRef.current = null;
        select(edgeTap.id);
      }

      pointersRef.current.delete(event.pointerId);
      if (event.currentTarget.hasPointerCapture(event.pointerId)) {
        event.currentTarget.releasePointerCapture(event.pointerId);
      }

      if (pointersRef.current.size === 0) {
        dragRef.current = null;
        rectRef.current = null;
        setPanning(false);
        return;
      }

      const [remainingId, remaining] = Array.from(
        pointersRef.current.entries(),
      )[0];
      if (remaining.onCard) {
        dragRef.current = null;
        setPanning(false);
        return;
      }
      beginPan(remainingId, remaining.x, remaining.y);
    },
    [
      beginPan,
      commit,
      emitEditResult,
      finishConnect,
      finishReconnect,
      flushGesture,
      removeCard,
      select,
      selectCard,
      selected,
      setTrashHover,
    ],
  );

  const handlePortDown = useCallback(
    (
      cardId: string,
      side: CanvasPortSide,
      event: React.PointerEvent<HTMLSpanElement>,
    ) => {
      if (event.pointerType === "mouse" && event.button !== 0) return;
      const box = boxesRef.current.get(cardId);
      if (box === undefined) return;
      event.preventDefault();
      event.stopPropagation();
      const start = anchorOf(box, side);
      readRect();
      connectRef.current = {
        pointerId: event.pointerId,
        from: cardId,
        side,
        start,
      };
      setConnectPreview({ start, side, point: start });
      event.currentTarget.setPointerCapture(event.pointerId);
    },
    [readRect],
  );

  const handleEdgeHandleDown = useCallback(
    (
      id: string,
      side: EdgeEndpointSide,
      event: React.PointerEvent<SVGCircleElement>,
    ) => {
      event.preventDefault();
      event.stopPropagation();
      reconnectRef.current = { pointerId: event.pointerId, id, side };
      event.currentTarget.setPointerCapture(event.pointerId);
    },
    [],
  );

  const removeSelected = useCallback(() => {
    const id = selected;
    if (id === null) return;
    if (
      edges.some((edge) => edge.id === id) ||
      addedEdges.some((edge) => edge.id === id)
    ) {
      setRemovedEdges((prev) => new Set(prev).add(id));
      select(null);
      emitEditResult({
        moved: [],
        removed: { nodes: [], edges: [id] },
        addedEdges: [],
        rewired: [],
      });
      return;
    }
    select(null);
    removeCard(id);
  }, [addedEdges, edges, emitEditResult, removeCard, select, selected]);

  const handleKeyDown = useCallback(
    (event: React.KeyboardEvent<HTMLDivElement>) => {
      if (event.key === "Escape") {
        select(null);
        return;
      }
      if (event.key === "Delete" || event.key === "Backspace") {
        if (selected === null) return;
        event.preventDefault();
        removeSelected();
        return;
      }
      if (!event.ctrlKey && !event.metaKey) return;
      if (event.key === "+" || event.key === "=") {
        event.preventDefault();
        zoomBy(ZOOM_IN_FACTOR);
        return;
      }
      if (event.key === "-") {
        event.preventDefault();
        zoomBy(ZOOM_OUT_FACTOR);
        return;
      }
      if (event.key === "0") {
        event.preventDefault();
        reset();
      }
    },
    [removeSelected, reset, select, selected, zoomBy],
  );

  const visibleCards = useMemo(() => {
    const all = [...cards, ...placedCards];
    return all
      .filter((card) => !removedCards.has(card.id))
      .map((card) => {
        const box = movedBoxes.get(card.id);
        return box === undefined ? card : { ...card, box };
      });
  }, [cards, movedBoxes, placedCards, removedCards]);

  const boxes = useMemo(() => boxesOf(visibleCards), [visibleCards]);
  boxesRef.current = boxes;

  const visibleEdges = useMemo(() => {
    const merged = new Map<string, CanvasEdgeView>();
    for (const edge of [...edges, ...addedEdges]) merged.set(edge.id, edge);
    return Array.from(merged.values())
      .filter((edge) => !removedEdges.has(edge.id))
      .map((edge) => {
        const endpoints = edgeEndpoints.get(edge.id);
        return endpoints === undefined
          ? edge
          : {
              ...edge,
              from: endpoints.from,
              to: endpoints.to,
              route: endpoints.route ?? edge.route,
            };
      })
      .filter(
        (edge) =>
          boxes.has(edge.from) && boxes.has(edge.to) && edge.from !== edge.to,
      );
  }, [addedEdges, boxes, edgeEndpoints, edges, removedEdges]);

  /** 边层视框（M6）：覆盖全部卡片盒子 + 外轨间距，使命中描边落在 `<svg>` 自身范围内。
      SVG 根对超出视口的绘制虽可 `overflow: visible`，但命中测试只认视口内区域，
      故不能用一个零尺寸根。 */
  const edgeLayerFrame = useMemo(() => {
    if (boxes.size === 0) return null;
    let minX = Number.POSITIVE_INFINITY;
    let minY = Number.POSITIVE_INFINITY;
    let maxX = Number.NEGATIVE_INFINITY;
    let maxY = Number.NEGATIVE_INFINITY;
    for (const box of boxes.values()) {
      minX = Math.min(minX, box.x);
      minY = Math.min(minY, box.y);
      maxX = Math.max(maxX, box.x + box.w);
      maxY = Math.max(maxY, box.y + box.h);
    }
    const pad = gutter + 16;
    const frame = {
      x: minX - pad,
      y: minY - pad,
      w: maxX - minX + pad * 2,
      h: maxY - minY + pad * 2,
    };
    return {
      viewBox: `${frame.x} ${frame.y} ${frame.w} ${frame.h}`,
      style: {
        left: frame.x,
        top: frame.y,
        width: frame.w,
        height: frame.h,
      },
    };
  }, [boxes, gutter]);

  const edgeNodes = useMemo(
    () =>
      visibleEdges.map((edge) => {
        const from = boxes.get(edge.from);
        const to = boxes.get(edge.to);
        if (from === undefined || to === undefined) return null;
        return (
          <CanvasEdge
            key={edge.id}
            edge={edge}
            from={from}
            to={to}
            gutter={gutter}
            selected={edge.id === selected}
            onSelect={select}
          />
        );
      }),
    [boxes, gutter, select, selected, visibleEdges],
  );

  const cardNodes = useMemo(
    () =>
      visibleCards.map((card) => (
        <CanvasCard
          key={card.id}
          card={card}
          selected={card.id === selected}
          onSelect={selectCard}
          onPortDown={handlePortDown}
        />
      )),
    [handlePortDown, selectCard, selected, visibleCards],
  );

  const labelNodes = useMemo(
    () => labels.map((label) => <CanvasLabel key={label.id} label={label} />),
    [labels],
  );

  /** 端点手柄层：必须画在卡片之上——卡片侧边同时是运行态色带，压在手柄下层会把
      半个圆（连同可点区域）吃掉。锚点与边线同源（M3），只换层不换位置。 */
  const handleNodes = useMemo(() => {
    const edge = visibleEdges.find((candidate) => candidate.id === selected);
    if (edge === undefined) return null;
    const from = boxes.get(edge.from);
    const to = boxes.get(edge.to);
    if (from === undefined || to === undefined) return null;
    const sides = anchorsOf(from, to);
    const label = `${t("canvas.edge.label")} ${edge.from} → ${edge.to}`;
    const handles: { side: EdgeEndpointSide; point: Point }[] = [
      { side: "source", point: anchorOf(from, sides.source) },
      { side: "target", point: anchorOf(to, sides.target) },
    ];
    return handles.map((handle) => (
      <circle
        key={`${edge.id}-handle-${handle.side}`}
        className={styles.edgeHandle}
        data-edge-handle={handle.side}
        aria-label={`${label} ${handle.side}`}
        r={EDGE_HANDLE_RADIUS}
        cx={handle.point.x}
        cy={handle.point.y}
        onPointerDown={(event) =>
          handleEdgeHandleDown(edge.id, handle.side, event)
        }
      />
    ));
  }, [boxes, handleEdgeHandleDown, selected, t, visibleEdges]);

  const previewNode = useMemo(() => {
    if (connectPreview === null || edgeLayerFrame === null) return null;
    return (
      <svg
        className={styles.edgeLayer}
        viewBox={edgeLayerFrame.viewBox}
        style={edgeLayerFrame.style}
        aria-hidden="true"
      >
        <path
          className={styles.connectPreview}
          d={connectPreviewPathOf(
            connectPreview.start,
            connectPreview.side,
            connectPreview.point,
          )}
        />
      </svg>
    );
  }, [connectPreview, edgeLayerFrame]);

  const dropNode = useMemo(() => {
    if (dropPoint === null) return null;
    return (
      <div
        className={styles.dropPreview}
        aria-hidden="true"
        style={{
          left: dropPoint.x,
          top: dropPoint.y,
          width: dropPreviewSize.w,
          height: dropPreviewSize.h,
        }}
      />
    );
  }, [dropPoint, dropPreviewSize.h, dropPreviewSize.w]);

  /** 放置栏回车：视口中心 → 世界坐标 → 交给调用方生成卡片。 */
  useEffect(() => {
    if (placeRequest === null) return;
    const rect = readRect();
    if (rect === null) return;
    const { x, y, scale } = viewportRef.current;
    const point = {
      x: (rect.width / 2 - x) / scale,
      y: (rect.height / 2 - y) / scale,
    };
    onDropCardRef.current?.(placeRequest.kind, point, "click");
    // 只认令牌变化：回调与视口状态不进依赖，避免每次渲染都落卡。
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [placeRequest?.token]);

  /**
   * 放置栏拖出（I89 U10）：指针被放置栏条目捕获，视口只能在窗口层面听。
   * 落点判定用「在画布内且不在放置栏内」：拖出后又拖回放置栏即取消（U10 规则 3）。
   */
  useEffect(() => {
    if (paletteDrag === null) return;
    const rect = readRect();
    if (rect === null) return;
    const target = (clientX: number, clientY: number): boolean =>
      isPointInRect(rect, clientX, clientY) &&
      !isPointInRect(paletteDrag.source, clientX, clientY);
    const handleMove = (event: PointerEvent): void => {
      if (event.pointerId !== paletteDrag.pointerId) return;
      if (!target(event.clientX, event.clientY)) {
        setDropPoint(null);
        return;
      }
      const point = worldPointOf(event.clientX, event.clientY);
      if (point === null) return;
      setDropPoint({
        x: point.x - dropPreviewSize.w / 2,
        y: point.y - dropPreviewSize.h / 2,
      });
    };
    const handleUp = (event: PointerEvent): void => {
      if (event.pointerId !== paletteDrag.pointerId) return;
      setDropPoint(null);
      if (target(event.clientX, event.clientY)) {
        const point = worldPointOf(event.clientX, event.clientY);
        if (point !== null) {
          onDropCardRef.current?.(paletteDrag.kind, point, "drag");
        }
      }
      onPaletteDragDoneRef.current?.();
    };
    const handleCancel = (event: PointerEvent): void => {
      if (event.pointerId !== paletteDrag.pointerId) return;
      setDropPoint(null);
      onPaletteDragDoneRef.current?.();
    };
    window.addEventListener("pointermove", handleMove, true);
    window.addEventListener("pointerup", handleUp, true);
    window.addEventListener("pointercancel", handleCancel, true);
    return () => {
      window.removeEventListener("pointermove", handleMove, true);
      window.removeEventListener("pointerup", handleUp, true);
      window.removeEventListener("pointercancel", handleCancel, true);
      setDropPoint(null);
    };
  }, [
    paletteDrag,
    dropPreviewSize.h,
    dropPreviewSize.w,
    readRect,
    worldPointOf,
  ]);

  /** 汇总列表点击定位（I69c §3.6）：目标盒子中心对齐视口中心，缩放不变。 */
  useEffect(() => {
    if (focusRequest === null) return;
    const rect = readRect();
    if (rect === null) return;
    const { scale } = viewportRef.current;
    commit({
      scale,
      x: rect.width / 2 - (focusRequest.box.x + focusRequest.box.w / 2) * scale,
      y:
        rect.height / 2 - (focusRequest.box.y + focusRequest.box.h / 2) * scale,
    });
    // 只认令牌变化：视口状态与提交函数不进依赖，避免每次渲染都平移。
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [focusRequest?.token]);

  /** 恢复默认视图（I89 J24）：令牌变化即回到调用方给的基线，不硬编码世界原点。 */
  useEffect(() => {
    if (resetRequest === null) return;
    reset();
    // 只认令牌变化：复位函数与视口状态不进依赖，避免每次渲染都重置。
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [resetRequest?.token]);

  const worldStyle = {
    transform: `translate(${viewport.x}px, ${viewport.y}px) scale(${viewport.scale})`,
  };

  const gridOrigin = `${viewport.x}px ${viewport.y}px`;
  const gridStyle = (step: number): CSSProperties => {
    const size = `${step * viewport.scale}px`;
    return {
      backgroundSize: `${size} ${size}, ${size} ${size}`,
      backgroundPosition: `${gridOrigin}, ${gridOrigin}`,
    };
  };
  const minorGridStyle = gridStyle(CANVAS_METRICS.gridMinor);
  const majorGridStyle = gridStyle(CANVAS_METRICS.gridMajor);

  return (
    <div
      className={styles.viewport}
      data-modality={inputModality}
      onPointerDownCapture={markPointerModality}
      onKeyDownCapture={markKeyboardModality}
    >
      <div
        ref={surfaceRef}
        className={styles.surface}
        role="group"
        aria-label={t("canvas.viewport")}
        tabIndex={0}
        data-panning={panning}
        onPointerDown={handlePointerDown}
        onPointerMove={handlePointerMove}
        onPointerUp={endPointer}
        onPointerCancel={endPointer}
        onKeyDown={handleKeyDown}
      >
        <div className={styles.grid} aria-hidden="true">
          <div className={styles.gridMinor} style={minorGridStyle} />
          <div className={styles.gridMajor} style={majorGridStyle} />
        </div>
        <div className={styles.world} style={worldStyle}>
          {edgeLayerFrame === null ? null : (
            <svg
              className={styles.edgeLayer}
              viewBox={edgeLayerFrame.viewBox}
              style={edgeLayerFrame.style}
            >
              {edgeNodes}
            </svg>
          )}
          <div className={styles.layer}>{cardNodes}</div>
          <div className={styles.layerOverlays}>
            {labelNodes}
            {previewNode}
            {dropNode}
            {handleNodes === null || edgeLayerFrame === null ? null : (
              <svg
                className={styles.edgeLayer}
                viewBox={edgeLayerFrame.viewBox}
                style={edgeLayerFrame.style}
              >
                {handleNodes}
              </svg>
            )}
          </div>
        </div>
      </div>
      {header === null || header === undefined ? null : (
        <div className={styles.floatingHeader}>{header}</div>
      )}
      <div className={styles.floatingControls}>
        <span className={styles.zoomLevel} aria-label={t("canvas.zoom_level")}>
          {`×${viewport.scale.toFixed(2)}`}
        </span>
        <Button
          type="text"
          size="small"
          icon={<MinusOutlined />}
          aria-label={t("canvas.zoom_out")}
          onClick={() => zoomBy(ZOOM_OUT_FACTOR)}
        />
        <Button
          type="text"
          size="small"
          icon={<PlusOutlined />}
          aria-label={t("canvas.zoom_in")}
          onClick={() => zoomBy(ZOOM_IN_FACTOR)}
        />
        <Button
          type="text"
          size="small"
          icon={<ReloadOutlined />}
          aria-label={t("canvas.zoom_reset")}
          onClick={reset}
        />
      </div>
      <CanvasLegend
        groups={legendGroups}
        showFacilityGroups={showFacilityLegend}
      />
    </div>
  );
}
