import type {
  WorkflowNodeCountsDto,
  WorkflowNodeRunDto,
  WorkflowRunDto,
  WorkflowRunEventDto,
} from "@/types/protocol.contract";

/**
 * 键控投影（I69b §1.2 / §3.3，R5 退出条件③）：run 与节点行各一份键控表，
 * 不用单缓冲。`nodes` 外层键是 `runId`、内层键是 `nodeId`——两级键控让并行 run
 * 互不串台（A25 / O12），且未持有全量节点行的 run 不会被事件凭空建出视图。
 * 本文件是纯函数：事件 + 全量快照 → 投影态，无 I/O、可单测。
 */
export interface OrchestrationProjection {
  readonly runs: ReadonlyMap<string, WorkflowRunDto>;
  readonly nodes: ReadonlyMap<string, ReadonlyMap<string, WorkflowNodeRunDto>>;
}

export const EMPTY_PROJECTION: OrchestrationProjection = {
  runs: new Map(),
  nodes: new Map(),
};

/** 事件两级互斥的判定结果：非法形态一律 `null`，调用方丢弃而不猜。 */
export type RunEventLevel = "node" | "run";

/**
 * 判定事件属于节点级还是 run 级（I69b §1.1「两级互斥」）：
 * 节点级 = `nodeId` / `kind` / `state` 非空且 `runState` 为空；
 * run 级 = 前三者为空且 `runState` 非空。中间态返回 `null`。
 */
export function eventLevelOf(event: WorkflowRunEventDto): RunEventLevel | null {
  const nodeFields =
    event.nodeId !== null && event.kind !== null && event.state !== null;
  if (nodeFields) return event.runState === null ? "node" : null;
  const runFields =
    event.nodeId === null && event.kind === null && event.state === null;
  if (!runFields) return null;
  return event.runState === null ? null : "run";
}

/** 台账聚合口径（与宿主 `nodeCounts` 同源）：只数状态，不判就绪（K7）。 */
export function nodeCountsOf(
  nodes: readonly WorkflowNodeRunDto[],
): WorkflowNodeCountsDto {
  const counts: WorkflowNodeCountsDto = {
    total: nodes.length,
    pending: 0,
    running: 0,
    waiting: 0,
    finished: 0,
    failed: 0,
    skipped: 0,
    cancelled: 0,
  };
  for (const node of nodes) {
    counts[node.state] += 1;
  }
  return counts;
}

function runViewOf(
  projection: OrchestrationProjection,
  runId: string,
): {
  run: WorkflowRunDto;
  nodes: ReadonlyMap<string, WorkflowNodeRunDto>;
} | null {
  const run = projection.runs.get(runId);
  const nodes = projection.nodes.get(runId);
  if (run === undefined || nodes === undefined) return null;
  return { run, nodes };
}

/**
 * 全量替换（重连 / 切换 run）：丢弃该 run 的本地增量，整表以台账为准（§3.3「重连」）。
 * 外来行（`runId` 不匹配）直接忽略，防止错表行污染。
 */
export function applySnapshot(
  projection: OrchestrationProjection,
  run: WorkflowRunDto,
  nodes: readonly WorkflowNodeRunDto[],
): OrchestrationProjection {
  const nodeRows = new Map<string, WorkflowNodeRunDto>();
  for (const node of nodes) {
    if (node.runId !== run.id) continue;
    nodeRows.set(node.nodeId, node);
  }
  const runs = new Map(projection.runs);
  runs.set(run.id, run);
  const allNodes = new Map(projection.nodes);
  allNodes.set(run.id, nodeRows);
  return { runs, nodes: allNodes };
}

/** 移除 run 及其节点行（关闭面板 / 切换选中）。 */
export function dropRun(
  projection: OrchestrationProjection,
  runId: string,
): OrchestrationProjection {
  if (!projection.runs.has(runId) && !projection.nodes.has(runId)) {
    return projection;
  }
  const runs = new Map(projection.runs);
  const nodes = new Map(projection.nodes);
  runs.delete(runId);
  nodes.delete(runId);
  return { runs, nodes };
}

/**
 * 事件增量（I69b §3.3「事件消费」）：只更新已持有全量行的 run。
 * 未持有该 run 时不建第二份视图（非当前 run 的事件由调用方按需处理）；
 * 节点行不存在时不凭事件造行（K2：状态只来自台账命令结果与事件对既有行的覆盖）。
 */
export function applyEvent(
  projection: OrchestrationProjection,
  event: WorkflowRunEventDto,
): OrchestrationProjection {
  const level = eventLevelOf(event);
  if (level === null) return projection;
  const view = runViewOf(projection, event.runId);
  if (view === null) return projection;

  if (level === "run") {
    const runState = event.runState;
    if (runState === null || view.run.state === runState) return projection;
    const runs = new Map(projection.runs);
    runs.set(event.runId, {
      ...view.run,
      state: runState,
      reason: event.reason,
    });
    return { ...projection, runs };
  }

  const nodeId = event.nodeId;
  const nodeState = event.state;
  if (nodeId === null || nodeState === null) return projection;
  const row = view.nodes.get(nodeId);
  if (row === undefined) return projection;

  const nodes = new Map(view.nodes);
  nodes.set(nodeId, {
    ...row,
    state: nodeState,
    reason: event.reason,
    turnId: event.turnId,
    assistantMessageId: event.assistantMessageId,
    note: event.note,
  });
  const runs = new Map(projection.runs);
  runs.set(event.runId, {
    ...view.run,
    nodeCounts: nodeCountsOf(Array.from(nodes.values())),
  });
  const allNodes = new Map(projection.nodes);
  allNodes.set(event.runId, nodes);
  return { runs, nodes: allNodes };
}

/** 一批事件的折叠：同一键的顺序由事件源保证单调，本函数不再重排。 */
export function applyEvents(
  projection: OrchestrationProjection,
  events: readonly WorkflowRunEventDto[],
): OrchestrationProjection {
  return events.reduce(applyEvent, projection);
}

/**
 * 一致性判定（§3.3「缺事件」）：只比对 run 状态与节点状态 / 计数，
 * 不一致以台账为准（K2），并提示用户显式触发 `reconcile_workflow_run`（K8）。
 * `elapsedMs` / `tokens` 是读时派生量，事件不带，故不参与比对。
 */
export function isRunViewConsistent(
  projection: OrchestrationProjection,
  run: WorkflowRunDto,
  nodes: readonly WorkflowNodeRunDto[],
): boolean {
  const view = runViewOf(projection, run.id);
  if (view === null) return false;
  if (view.run.state !== run.state) return false;
  if (view.nodes.size !== nodes.length) return false;
  for (const node of nodes) {
    const row = view.nodes.get(node.nodeId);
    if (row === undefined || row.state !== node.state) return false;
  }
  return true;
}
