import type {
  WorkflowNodeRunDto,
  WorkflowRunDto,
} from "@/types/protocol.contract";
import {
  applySnapshot,
  EMPTY_PROJECTION,
  isRunViewConsistent,
  type OrchestrationProjection,
} from "./projection";
import { orchestrationService } from "./orchestration.service";

/** 台账全量快照：run 概览 + 该 run 的全部节点行（I69b §3.3「重连」）。 */
export interface RunLedgerSnapshot {
  run: WorkflowRunDto;
  nodes: readonly WorkflowNodeRunDto[];
}

/** 读台账的三个命令，注入以便单测不碰 Tauri。 */
export interface RunLedgerReader {
  getRun: (runId: string) => Promise<WorkflowRunDto>;
  listNodeRuns: (runId: string) => Promise<WorkflowNodeRunDto[]>;
  reconcileRun: (runId: string) => Promise<WorkflowRunDto>;
}

const defaultReader: RunLedgerReader = {
  getRun: (runId) => orchestrationService.getRun(runId),
  listNodeRuns: (runId) => orchestrationService.listNodeRuns(runId),
  reconcileRun: (runId) => orchestrationService.reconcileRun(runId),
};

export interface ReconnectOptions {
  /** 断线前的本地投影；缺省从空投影开始（首次进入 / 切换 run）。 */
  projection?: OrchestrationProjection;
  reader?: RunLedgerReader;
}

/** 全量读：`get_workflow_run` 与 `list_workflow_node_runs` 并发，二者是同一台账的两次查询。 */
export async function loadRunSnapshot(
  runId: string,
  reader: RunLedgerReader = defaultReader,
): Promise<RunLedgerSnapshot> {
  const [run, nodes] = await Promise.all([
    reader.getRun(runId),
    reader.listNodeRuns(runId),
  ]);
  return { run, nodes };
}

/**
 * 重连 / 页面恢复（I69b §3.3「重连」）：全量重拉并丢弃本地增量。
 * 断线期间的漏事件由这次全量覆盖，不靠事件序列重建（K2）。
 */
export async function reconnectRun(
  runId: string,
  options: ReconnectOptions = {},
): Promise<OrchestrationProjection> {
  const reader = options.reader ?? defaultReader;
  const snapshot = await loadRunSnapshot(runId, reader);
  return applySnapshot(
    options.projection ?? EMPTY_PROJECTION,
    snapshot.run,
    snapshot.nodes,
  );
}

export type RunSyncStatus = "in-sync" | "drifted";

export interface RunSyncResult {
  status: RunSyncStatus;
  /** 已按台账替换的投影：`drifted` 时本地视图就地校正为台账事实。 */
  projection: OrchestrationProjection;
}

/**
 * 重连后的一致性核对：视图与台账不一致时以台账为准（K2），并给调用方
 * `drifted` 标记——`reconcile_workflow_run` 只由用户显式触发（K8），本函数不自动调。
 */
export async function syncRunView(
  runId: string,
  options: ReconnectOptions = {},
): Promise<RunSyncResult> {
  const reader = options.reader ?? defaultReader;
  const projection = options.projection ?? EMPTY_PROJECTION;
  const snapshot = await loadRunSnapshot(runId, reader);
  const status: RunSyncStatus = isRunViewConsistent(
    projection,
    snapshot.run,
    snapshot.nodes,
  )
    ? "in-sync"
    : "drifted";
  return {
    status,
    projection: applySnapshot(projection, snapshot.run, snapshot.nodes),
  };
}

/**
 * 漏事件校正（I69b §3.3「缺事件」）：仅由用户显式触发（K8）。
 * 校正不发事件，返回值即校正后的台账事实，前端照全量替换本地视图。
 */
export async function reconcileRun(
  runId: string,
  options: ReconnectOptions = {},
): Promise<OrchestrationProjection> {
  const reader = options.reader ?? defaultReader;
  const projection = options.projection ?? EMPTY_PROJECTION;
  const run = await reader.reconcileRun(runId);
  const nodes = await reader.listNodeRuns(runId);
  return applySnapshot(projection, run, nodes);
}
