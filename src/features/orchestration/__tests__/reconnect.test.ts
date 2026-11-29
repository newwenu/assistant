import { describe, expect, it, vi } from "vitest";
import type {
  WorkflowNodeRunDto,
  WorkflowRunDto,
} from "@/types/protocol.contract";
import { applyEvent, applySnapshot, EMPTY_PROJECTION } from "../projection";
import {
  loadRunSnapshot,
  reconcileRun,
  reconnectRun,
  syncRunView,
  type RunLedgerReader,
} from "../reconnect";

function runOf(id: string, state: WorkflowRunDto["state"]): WorkflowRunDto {
  return {
    id,
    templateId: "tpl-1",
    templateVersion: 1,
    templateName: "示例模板",
    originConversationId: "conv-1",
    clientRunKey: null,
    state,
    reason: null,
    startedAt: 100,
    updatedAt: 200,
    finishedAt: null,
    elapsedMs: null,
    budgets: null,
    nodeCounts: {
      total: 1,
      pending: 0,
      running: 1,
      waiting: 0,
      finished: 0,
      failed: 0,
      skipped: 0,
      cancelled: 0,
    },
  };
}

function nodeOf(
  runId: string,
  nodeId: string,
  state: WorkflowNodeRunDto["state"],
): WorkflowNodeRunDto {
  return {
    runId,
    nodeId,
    kind: "turn",
    conversationId: "conv-1",
    turnId: null,
    assistantMessageId: null,
    state,
    attempt: 1,
    note: null,
    reason: null,
    startedAt: null,
    finishedAt: null,
    tokens: null,
  };
}

function readerOf(overrides: Partial<RunLedgerReader> = {}): RunLedgerReader {
  return {
    getRun: vi.fn((runId: string) => Promise.resolve(runOf(runId, "running"))),
    listNodeRuns: vi.fn((runId: string) =>
      Promise.resolve([nodeOf(runId, "n1", "running")]),
    ),
    reconcileRun: vi.fn((runId: string) =>
      Promise.resolve(runOf(runId, "running")),
    ),
    ...overrides,
  };
}

describe("loadRunSnapshot — 台账全量读", () => {
  it("reads the run overview and node rows in one pass", async () => {
    const reader = readerOf();
    const snapshot = await loadRunSnapshot("run-1", reader);

    expect(snapshot.run.id).toBe("run-1");
    expect(snapshot.nodes.map((node) => node.nodeId)).toEqual(["n1"]);
    expect(reader.getRun).toHaveBeenCalledWith("run-1");
    expect(reader.listNodeRuns).toHaveBeenCalledWith("run-1");
  });
});

describe("reconnectRun — 重连丢弃本地增量", () => {
  it("rebuilds the view from the ledger, not from local increments", async () => {
    const local = applySnapshot(EMPTY_PROJECTION, runOf("run-1", "running"), [
      nodeOf("run-1", "n1", "finished"),
    ]);
    const stale = applyEvent(local, {
      runId: "run-1",
      nodeId: "n1",
      kind: "turn",
      state: "finished",
      runState: null,
      reason: null,
      turnId: null,
      assistantMessageId: null,
      note: null,
      at: 300,
    });
    expect(stale.nodes.get("run-1")!.get("n1")!.state).toBe("finished");

    const projection = await reconnectRun("run-1", {
      projection: stale,
      reader: readerOf(),
    });
    expect(projection.nodes.get("run-1")!.get("n1")!.state).toBe("running");
  });

  it("starts from an empty projection when there is no local view", async () => {
    const projection = await reconnectRun("run-1", { reader: readerOf() });
    expect(projection.runs.get("run-1")?.state).toBe("running");
    expect(projection.nodes.get("run-1")?.size).toBe(1);
  });
});

describe("syncRunView — 一致性核对", () => {
  it("reports in-sync without drift", async () => {
    const projection = applySnapshot(
      EMPTY_PROJECTION,
      runOf("run-1", "running"),
      [nodeOf("run-1", "n1", "running")],
    );
    const result = await syncRunView("run-1", {
      projection,
      reader: readerOf(),
    });
    expect(result.status).toBe("in-sync");
  });

  it("reports drift and replaces the view with ledger facts", async () => {
    const projection = applySnapshot(
      EMPTY_PROJECTION,
      runOf("run-1", "running"),
      [nodeOf("run-1", "n1", "finished")],
    );
    const result = await syncRunView("run-1", {
      projection,
      reader: readerOf(),
    });
    expect(result.status).toBe("drifted");
    expect(result.projection.nodes.get("run-1")!.get("n1")!.state).toBe(
      "running",
    );
  });

  it("never calls reconcile on its own (K8)", async () => {
    const reader = readerOf();
    await syncRunView("run-1", { reader });
    expect(reader.reconcileRun).not.toHaveBeenCalled();
  });
});

describe("reconcileRun — 用户显式校正", () => {
  it("calls reconcile_workflow_run and reloads the node rows", async () => {
    const reader = readerOf({
      reconcileRun: vi.fn((runId: string) =>
        Promise.resolve(runOf(runId, "finished")),
      ),
      listNodeRuns: vi.fn((runId: string) =>
        Promise.resolve([nodeOf(runId, "n1", "finished")]),
      ),
    });
    const projection = await reconcileRun("run-1", { reader });

    expect(reader.reconcileRun).toHaveBeenCalledWith("run-1");
    expect(projection.runs.get("run-1")!.state).toBe("finished");
    expect(projection.nodes.get("run-1")!.get("n1")!.state).toBe("finished");
  });
});
