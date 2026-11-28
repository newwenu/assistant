import { describe, expect, it } from "vitest";
import type {
  WorkflowEdgeDto,
  WorkflowNodeRunDto,
  WorkflowRunDto,
  WorkflowRunEventDto,
  WorkflowSpecDto,
} from "@/types/protocol.contract";
import { applySnapshot, EMPTY_PROJECTION } from "../projection";
import {
  applyRunEvent,
  beginOverlay,
  edgePhaseOf,
  edgePhasesOf,
  EMPTY_OVERLAY_STATE,
  knownNodeIdsOf,
  overlayOf,
  type RunOverlayState,
} from "../overlay";

function runOf(state: WorkflowRunDto["state"] = "running"): WorkflowRunDto {
  return {
    id: "run-1",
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
      total: 2,
      pending: 2,
      running: 0,
      waiting: 0,
      finished: 0,
      failed: 0,
      skipped: 0,
      cancelled: 0,
    },
  };
}

function nodeOf(
  nodeId: string,
  state: WorkflowNodeRunDto["state"],
  runId = "run-1",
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

function nodeEventOf(
  nodeId: string,
  state: WorkflowNodeRunDto["state"],
  at: number,
  runId = "run-1",
): WorkflowRunEventDto {
  return {
    runId,
    nodeId,
    kind: "turn",
    state,
    runState: null,
    reason: null,
    turnId: null,
    assistantMessageId: null,
    note: null,
    at,
  };
}

function runEventOf(
  runState: WorkflowRunDto["state"],
  at: number,
  runId = "run-1",
): WorkflowRunEventDto {
  return {
    runId,
    nodeId: null,
    kind: null,
    state: null,
    runState,
    reason: null,
    turnId: null,
    assistantMessageId: null,
    note: null,
    at,
  };
}

function overlayWith(
  run: WorkflowRunDto,
  nodes: readonly WorkflowNodeRunDto[],
): RunOverlayState {
  return beginOverlay(applySnapshot(EMPTY_PROJECTION, run, nodes), run.id);
}

const KNOWN: ReadonlySet<string> = new Set(["n1", "n2"]);

describe("overlayOf — 台账行 → 视图量", () => {
  it("maps the six view fields and drops attempt / tokens", () => {
    const run = runOf();
    const row: WorkflowNodeRunDto = {
      ...nodeOf("n1", "waiting"),
      turnId: "turn-9",
      assistantMessageId: "msg-9",
      reason: "gate",
      note: "请确认",
      startedAt: 150,
      attempt: 3,
      tokens: { promptTokens: 1, completionTokens: 2, totalTokens: 3 },
    };
    const overlays = overlayOf(
      overlayWith(run, [row, nodeOf("n2", "pending")]),
    );

    expect(overlays.size).toBe(2);
    expect(overlays.get("n1")).toEqual({
      state: "waiting",
      turnId: "turn-9",
      messageId: "msg-9",
      reason: "gate",
      note: "请确认",
      startedAt: 150,
    });
    expect(overlays.get("n2")).toEqual({
      state: "pending",
      turnId: null,
      messageId: null,
      reason: null,
      note: null,
      startedAt: null,
    });
  });

  it("returns an empty table in edit mode and for a run without rows", () => {
    expect(overlayOf(EMPTY_OVERLAY_STATE).size).toBe(0);
    expect(overlayOf(beginOverlay(EMPTY_PROJECTION, "run-1")).size).toBe(0);
  });
});

describe("applyRunEvent — runId 键控与乱序 / 幂等", () => {
  it("discards events from another run without touching the state", () => {
    const state = overlayWith(runOf(), [nodeOf("n1", "pending")]);
    const next = applyRunEvent(
      state,
      nodeEventOf("n1", "running", 300, "run-2"),
      KNOWN,
    );

    expect(next).toBe(state);
    expect(overlayOf(next).get("n1")?.state).toBe("pending");
  });

  it("applies a node event to the existing row only", () => {
    const state = overlayWith(runOf(), [nodeOf("n1", "pending")]);
    const next = applyRunEvent(state, nodeEventOf("n1", "running", 300), KNOWN);

    expect(overlayOf(next).get("n1")?.state).toBe("running");
    expect(next.stamps.get("n1")).toBe(300);
  });

  it("suppresses a late event whose at is below the applied stamp", () => {
    const state = overlayWith(runOf(), [nodeOf("n1", "pending")]);
    const applied = applyRunEvent(
      state,
      nodeEventOf("n1", "running", 300),
      KNOWN,
    );
    const late = applyRunEvent(
      applied,
      nodeEventOf("n1", "failed", 250),
      KNOWN,
    );

    expect(late).toBe(applied);
    expect(overlayOf(late).get("n1")?.state).toBe("running");
  });

  it("is idempotent for the same state and the same at", () => {
    const state = overlayWith(runOf(), [nodeOf("n1", "pending")]);
    const event = nodeEventOf("n1", "running", 300);
    const once = applyRunEvent(state, event, KNOWN);
    const twice = applyRunEvent(once, event, KNOWN);

    expect(twice).toBe(once);
  });

  it("ignores node ids missing from the template and counts them", () => {
    const withGhost = overlayWith(runOf(), [
      nodeOf("n1", "pending"),
      nodeOf("ghost", "running"),
    ]);

    const next = applyRunEvent(
      withGhost,
      nodeEventOf("ghost", "running", 300),
      KNOWN,
    );

    expect(next.ignored).toBe(1);
    expect(next.projection).toBe(withGhost.projection);
    expect(overlayOf(next).get("ghost")?.state).toBe("running");
  });

  it("never creates a row for an unknown node", () => {
    const state = overlayWith(runOf(), [nodeOf("n1", "pending")]);
    const next = applyRunEvent(
      state,
      nodeEventOf("ghost", "running", 300),
      KNOWN,
    );

    expect(overlayOf(next).has("ghost")).toBe(false);
    expect(overlayOf(next).size).toBe(1);
  });

  it("applies a run-level event to the run row and suppresses late ones", () => {
    const state = overlayWith(runOf(), [nodeOf("n1", "pending")]);
    const finished = applyRunEvent(state, runEventOf("finished", 400), KNOWN);

    expect(finished.projection.runs.get("run-1")?.state).toBe("finished");
    expect(overlayOf(finished).get("n1")?.state).toBe("pending");

    const late = applyRunEvent(finished, runEventOf("running", 350), KNOWN);
    expect(late).toBe(finished);
  });
});

describe("edgePhaseOf — 边相位四类派生", () => {
  const edges: WorkflowEdgeDto[] = [
    { id: "e1", from: "n1", to: "n2", condition: "always" },
    { id: "e2", from: "n1", to: "n2", condition: "onSuccess" },
    { id: "e3", from: "n1", to: "n2", condition: "onFailure" },
    { id: "e4", from: "n1", to: "n2", condition: "always" },
  ];

  it("marks the outgoing edge of a running node active", () => {
    const overlay = overlayOf(
      overlayWith(runOf(), [nodeOf("n1", "running"), nodeOf("n2", "pending")]),
    );
    expect(edgePhaseOf(edges[0], overlay)).toBe("active");
  });

  it("marks the edge into a skipped node untaken", () => {
    const overlay = overlayOf(
      overlayWith(runOf(), [nodeOf("n1", "finished"), nodeOf("n2", "skipped")]),
    );
    expect(edgePhaseOf(edges[0], overlay)).toBe("untaken");
  });

  it("marks the edge into a reached node passed", () => {
    const overlay = overlayOf(
      overlayWith(runOf(), [nodeOf("n1", "finished"), nodeOf("n2", "waiting")]),
    );
    expect(edgePhaseOf(edges[0], overlay)).toBe("passed");
  });

  it("marks the edge idle when only the source has moved", () => {
    const overlay = overlayOf(
      overlayWith(runOf(), [nodeOf("n1", "finished"), nodeOf("n2", "pending")]),
    );
    expect(edgePhaseOf(edges[0], overlay)).toBe("idle");
  });

  it("marks the edge untaken when both ends are untouched", () => {
    const overlay = overlayOf(
      overlayWith(runOf(), [nodeOf("n1", "pending"), nodeOf("n2", "pending")]),
    );
    expect(edgePhaseOf(edges[0], overlay)).toBe("untaken");
  });

  it("keeps every edge idle when there is no run overlay", () => {
    expect(edgePhasesOf(edges, new Map()).size).toBe(0);
    expect(edgePhaseOf(edges[0], new Map())).toBe("untaken");
  });

  it("derives one phase per template edge", () => {
    const overlay = overlayOf(
      overlayWith(runOf(), [nodeOf("n1", "running"), nodeOf("n2", "skipped")]),
    );
    const phases = edgePhasesOf(edges, overlay);
    expect(phases.size).toBe(edges.length);
    for (const edge of edges) expect(phases.get(edge.id)).toBe("active");
  });
});

describe("knownNodeIdsOf — 模板节点白名单", () => {
  it("collects every template node id", () => {
    const spec: WorkflowSpecDto = {
      nodes: [
        { id: "n1", kind: "turn", title: "", params: null, groupId: null },
        { id: "n2", kind: "hitl", title: "", params: null, groupId: null },
      ],
      edges: [],
      groups: [],
    };
    expect(Array.from(knownNodeIdsOf(spec))).toEqual(["n1", "n2"]);
  });
});
