import { createLogger } from "@/services/system/logger";
import type {
  WorkflowEdgeDto,
  WorkflowNodeRunDto,
  WorkflowRunEventDto,
  WorkflowSpecDto,
} from "@/types/protocol.contract";
import type { EdgePhase } from "../canvas/types";
import {
  applyEvent,
  EMPTY_PROJECTION,
  eventLevelOf,
  type OrchestrationProjection,
} from "./projection";
import type { NodeRunOverlay } from "./types";

const log = createLogger("orchestrationOverlay");

/**
 * 叠加态（I69c §4.1 / §4.3）：当前选中 run 的键控投影 + 事件 `at` 上界。
 * 节点行本身复用 `projection.ts` 的两级键控表，本文件只补两件事：
 * 1. 哪条事件还能落地（`runId` 相等、同键 `at` 单调不减、同 `state` + 同 `at` 幂等）；
 * 2. 投影 → 视图量的派生（`NodeRunOverlay` 与边相位）。
 * 不另立第二份节点表，也不在组件里写 run 字段。
 */
export interface RunOverlayState {
  /** 当前叠加的 run；`null` 即编辑态（无叠加）。 */
  readonly runId: string | null;
  readonly projection: OrchestrationProjection;
  /** `nodeId → 已落地的 at`：同一 `(runId, nodeId)` 的乱序抑制上界。 */
  readonly stamps: ReadonlyMap<string, number>;
  /** run 级事件的 `at` 上界（单一流，同样单调不减）。 */
  readonly runStamp: number | null;
  /** 模板中不存在而被丢弃的事件数（只计数告警，不补建节点、不改写模板）。 */
  readonly ignored: number;
}

export const EMPTY_OVERLAY_STATE: RunOverlayState = {
  runId: null,
  projection: EMPTY_PROJECTION,
  stamps: new Map(),
  runStamp: null,
  ignored: 0,
};

const EMPTY_NODE_OVERLAYS: ReadonlyMap<string, NodeRunOverlay> = new Map();

/**
 * 进入 / 重连叠加态：投影已是全量快照（`reconnect.ts` 的全量替换），
 * 本地增量与 `at` 上界一并丢弃，断线期间的漏事件不靠旧事件回放补齐。
 */
export function beginOverlay(
  projection: OrchestrationProjection,
  runId: string,
): RunOverlayState {
  return { runId, projection, stamps: new Map(), runStamp: null, ignored: 0 };
}

/**
 * 事件增量（§4.3 纪律表）：
 * - `runId` 不等即丢弃——视图只叠加当前选中的 run，不做多 run 同屏；
 * - 同键 `at` 小于已落地上界即丢弃——乱序事件不回退视图；
 * - 同 `state` + 同 `at` 幂等——重复投递不产生第二次可见变更；
 * - 模板中不存在的 `nodeId` 忽略并计数告警，绝不补建节点。
 */
export function applyRunEvent(
  state: RunOverlayState,
  event: WorkflowRunEventDto,
  knownNodeIds: ReadonlySet<string>,
): RunOverlayState {
  const level = eventLevelOf(event);
  if (level === null) return state;
  if (state.runId === null || event.runId !== state.runId) return state;

  if (level === "run") {
    const stamp = state.runStamp;
    if (stamp !== null && event.at < stamp) return state;
    const projection = applyEvent(state.projection, event);
    if (projection === state.projection && stamp === event.at) return state;
    return {
      ...state,
      projection,
      runStamp: stamp === null ? event.at : Math.max(stamp, event.at),
    };
  }

  const nodeId = event.nodeId;
  if (nodeId === null) return state;
  if (!knownNodeIds.has(nodeId)) {
    log.warn("丢弃模板中不存在的节点事件", {
      runId: event.runId,
      nodeId,
      at: event.at,
    });
    return { ...state, ignored: state.ignored + 1 };
  }

  const stamp = state.stamps.get(nodeId);
  if (stamp !== undefined && event.at < stamp) return state;

  const row = state.projection.nodes.get(state.runId)?.get(nodeId);
  if (row !== undefined && rowMatchesEvent(row, event)) {
    // 同 state 的重复投递不再造新行：只把 `at` 上界推到不倒退（幂等）。
    if (stamp !== undefined && event.at <= stamp) return state;
    const stamps = new Map(state.stamps);
    stamps.set(
      nodeId,
      stamp === undefined ? event.at : Math.max(stamp, event.at),
    );
    return { ...state, stamps };
  }

  const projection = applyEvent(state.projection, event);
  const nextStamp = stamp === undefined ? event.at : Math.max(stamp, event.at);
  if (projection === state.projection && nextStamp === stamp) return state;

  const stamps = new Map(state.stamps);
  stamps.set(nodeId, nextStamp);
  return { ...state, projection, stamps };
}

/** 行与事件逐字段一致：用于「同 state + 同 at 幂等」的判定，不做事件重放。 */
function rowMatchesEvent(
  row: WorkflowNodeRunDto,
  event: WorkflowRunEventDto,
): boolean {
  return (
    row.state === event.state &&
    row.reason === event.reason &&
    row.turnId === event.turnId &&
    row.assistantMessageId === event.assistantMessageId &&
    row.note === event.note
  );
}

/**
 * 叠加态 → 视图量：`nodeId → NodeRunOverlay`（I69d §2.3 的六个视图量）。
 * 事件 `at` 与 `attempt` / `tokens` 不进视图；无选中 run 或该 run 无节点行时
 * 返回空表，视图即回到编辑态。
 */
export function overlayOf(
  state: RunOverlayState,
): ReadonlyMap<string, NodeRunOverlay> {
  if (state.runId === null) return EMPTY_NODE_OVERLAYS;
  const nodes = state.projection.nodes.get(state.runId);
  if (nodes === undefined || nodes.size === 0) return EMPTY_NODE_OVERLAYS;

  const overlays = new Map<string, NodeRunOverlay>();
  for (const [nodeId, row] of nodes) {
    overlays.set(nodeId, {
      state: row.state,
      turnId: row.turnId,
      messageId: row.assistantMessageId,
      reason: row.reason,
      note: row.note,
      startedAt: row.startedAt,
    });
  }
  return overlays;
}

/**
 * 边相位派生（I69c §4.4）：取值仍在 `EdgePhase` 闭集内。
 * `running` 节点出边 `active`；下游 `skipped` → 上游到它的边 `untaken`；
 * 下游已离开 `pending` 即「已走通」`passed`；上游已走通而下游未动 → `idle`；
 * 两端都未动 → `untaken`。无 run 时整表为空，视图按缺项取 `idle`。
 */
export function edgePhaseOf(
  edge: Pick<WorkflowEdgeDto, "from" | "to">,
  overlay: ReadonlyMap<string, NodeRunOverlay>,
): EdgePhase {
  const from = overlay.get(edge.from);
  const to = overlay.get(edge.to);
  if (from === undefined || to === undefined) return "untaken";
  if (from.state === "running") return "active";
  if (to.state === "skipped") return "untaken";
  if (to.state !== "pending") return "passed";
  if (from.state !== "pending") return "idle";
  return "untaken";
}

const EMPTY_EDGE_PHASES: ReadonlyMap<string, EdgePhase> = new Map();

/** 模板边 → 相位表；无叠加（空表）时返回空表，画布缺项即 `idle`（§4.4「无 run 全 idle」）。 */
export function edgePhasesOf(
  edges: readonly WorkflowEdgeDto[],
  overlay: ReadonlyMap<string, NodeRunOverlay>,
): ReadonlyMap<string, EdgePhase> {
  if (overlay.size === 0) return EMPTY_EDGE_PHASES;
  const phases = new Map<string, EdgePhase>();
  for (const edge of edges) {
    phases.set(edge.id, edgePhaseOf(edge, overlay));
  }
  return phases;
}

/** 模板节点 id 集：事件落点的白名单，模板外的事件只丢弃不建行。 */
export function knownNodeIdsOf(spec: WorkflowSpecDto): ReadonlySet<string> {
  return new Set(spec.nodes.map((node) => node.id));
}
