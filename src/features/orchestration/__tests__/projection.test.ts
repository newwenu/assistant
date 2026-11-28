import { describe, expect, it } from "vitest";
import type {
  WorkflowNodeRunDto,
  WorkflowRunDto,
  WorkflowRunEventDto,
} from "@/types/protocol.contract";
import {
  applyEvent,
  applyEvents,
  applySnapshot,
  dropRun,
  EMPTY_PROJECTION,
  eventLevelOf,
  isRunViewConsistent,
  nodeCountsOf,
} from "../projection";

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

function nodeEventOf(
  runId: string,
  nodeId: string,
  state: WorkflowNodeRunDto["state"],
  at = 300,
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
  runId: string,
  runState: WorkflowRunDto["state"],
  at = 400,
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

describe("eventLevelOf — 两级互斥", () => {
  it("accepts a node-level event", () => {
    expect(eventLevelOf(nodeEventOf("run-1", "n1", "running"))).toBe("node");
  });

  it("accepts a run-level event", () => {
    expect(eventLevelOf(runEventOf("run-1", "running"))).toBe("run");
  });

  it("rejects events that fill both levels or neither", () => {
    const both = {
      ...nodeEventOf("run-1", "n1", "running"),
      runState: "running",
    } as WorkflowRunEventDto;
    expect(eventLevelOf(both)).toBeNull();
    expect(
      eventLevelOf({
        ...runEventOf("run-1", "running"),
        runState: null,
      }),
    ).toBeNull();
  });
});

describe("nodeCountsOf — 台账聚合口径", () => {
  it("counts every state and totals the rows", () => {
    const nodes = [
      nodeOf("run-1", "n1", "finished"),
      nodeOf("run-1", "n2", "running"),
      nodeOf("run-1", "n3", "skipped"),
      nodeOf("run-1", "n4", "pending"),
    ];
    expect(nodeCountsOf(nodes)).toEqual({
      total: 4,
      pending: 1,
      running: 1,
      waiting: 0,
      finished: 1,
      failed: 0,
      skipped: 1,
      cancelled: 0,
    });
  });
});

describe("applySnapshot — 全量替换", () => {
  it("replaces the run and its node rows, ignoring foreign rows", () => {
    const projection = applySnapshot(
      EMPTY_PROJECTION,
      runOf("run-1", "pending"),
      [
        nodeOf("run-1", "n1", "pending"),
        nodeOf("run-1", "n2", "pending"),
        nodeOf("run-2", "n9", "running"),
      ],
    );

    expect(projection.runs.get("run-1")?.state).toBe("pending");
    expect(Array.from(projection.nodes.get("run-1")!.keys())).toEqual([
      "n1",
      "n2",
    ]);
    expect(projection.nodes.has("run-2")).toBe(false);
  });

  it("discards local increments when a snapshot arrives again", () => {
    const first = applySnapshot(EMPTY_PROJECTION, runOf("run-1", "running"), [
      nodeOf("run-1", "n1", "running"),
    ]);
    const advanced = applyEvent(first, nodeEventOf("run-1", "n1", "finished"));
    expect(advanced.nodes.get("run-1")!.get("n1")!.state).toBe("finished");

    const refreshed = applySnapshot(advanced, runOf("run-1", "running"), [
      nodeOf("run-1", "n1", "running"),
    ]);
    expect(refreshed.nodes.get("run-1")!.get("n1")!.state).toBe("running");
  });
});

describe("applyEvent — 键控增量", () => {
  it("updates the node row and recounts the run in place", () => {
    const projection = applySnapshot(
      EMPTY_PROJECTION,
      runOf("run-1", "running"),
      [nodeOf("run-1", "n1", "running"), nodeOf("run-1", "n2", "pending")],
    );
    const next = applyEvent(projection, nodeEventOf("run-1", "n1", "finished"));

    expect(next.nodes.get("run-1")!.get("n1")!.state).toBe("finished");
    expect(next.runs.get("run-1")!.nodeCounts.finished).toBe(1);
    expect(next.runs.get("run-1")!.nodeCounts.running).toBe(0);
  });

  it("updates only the run overview on a run-level event", () => {
    const projection = applySnapshot(
      EMPTY_PROJECTION,
      runOf("run-1", "running"),
      [nodeOf("run-1", "n1", "finished")],
    );
    const next = applyEvent(projection, runEventOf("run-1", "finished"));

    expect(next.runs.get("run-1")!.state).toBe("finished");
    expect(next.nodes.get("run-1")!.get("n1")!.state).toBe("finished");
  });

  it("keeps parallel runs apart — one run's event never touches another", () => {
    let projection = applySnapshot(
      EMPTY_PROJECTION,
      runOf("run-1", "running"),
      [nodeOf("run-1", "n1", "running")],
    );
    projection = applySnapshot(projection, runOf("run-2", "running"), [
      nodeOf("run-2", "n1", "pending"),
    ]);
    projection = applyEvent(projection, nodeEventOf("run-2", "n1", "finished"));

    expect(projection.nodes.get("run-1")!.get("n1")!.state).toBe("running");
    expect(projection.nodes.get("run-2")!.get("n1")!.state).toBe("finished");
  });

  it("never fabricates a view for a run or node it does not hold", () => {
    const projection = applySnapshot(
      EMPTY_PROJECTION,
      runOf("run-1", "running"),
      [nodeOf("run-1", "n1", "running")],
    );
    const foreign = applyEvent(
      projection,
      nodeEventOf("run-9", "n1", "running"),
    );
    expect(foreign).toBe(projection);

    const unknownNode = applyEvent(
      projection,
      nodeEventOf("run-1", "n9", "running"),
    );
    expect(unknownNode).toBe(projection);
  });

  it("ignores malformed events instead of guessing a level", () => {
    const projection = applySnapshot(
      EMPTY_PROJECTION,
      runOf("run-1", "running"),
      [nodeOf("run-1", "n1", "running")],
    );
    const malformed = {
      ...nodeEventOf("run-1", "n1", "finished"),
      runState: "finished",
    } as WorkflowRunEventDto;
    expect(applyEvent(projection, malformed)).toBe(projection);
  });

  it("folds a batch without reordering", () => {
    const projection = applySnapshot(
      EMPTY_PROJECTION,
      runOf("run-1", "running"),
      [nodeOf("run-1", "n1", "running")],
    );
    const next = applyEvents(projection, [
      nodeEventOf("run-1", "n1", "finished", 300),
      runEventOf("run-1", "finished", 301),
    ]);
    expect(next.nodes.get("run-1")!.get("n1")!.state).toBe("finished");
    expect(next.runs.get("run-1")!.state).toBe("finished");
  });
});

describe("dropRun", () => {
  it("removes the run and its node rows", () => {
    const projection = applySnapshot(
      EMPTY_PROJECTION,
      runOf("run-1", "running"),
      [nodeOf("run-1", "n1", "running")],
    );
    const next = dropRun(projection, "run-1");
    expect(next.runs.has("run-1")).toBe(false);
    expect(next.nodes.has("run-1")).toBe(false);
  });

  it("returns the same projection when the run is absent", () => {
    const projection = applySnapshot(
      EMPTY_PROJECTION,
      runOf("run-1", "running"),
      [],
    );
    expect(dropRun(projection, "run-9")).toBe(projection);
  });
});

describe("isRunViewConsistent — 与台账比对", () => {
  it("reports drift when a node state differs", () => {
    const projection = applySnapshot(
      EMPTY_PROJECTION,
      runOf("run-1", "running"),
      [nodeOf("run-1", "n1", "running")],
    );
    expect(
      isRunViewConsistent(projection, runOf("run-1", "running"), [
        nodeOf("run-1", "n1", "finished"),
      ]),
    ).toBe(false);
  });

  it("reports drift when the run overview differs", () => {
    const projection = applySnapshot(
      EMPTY_PROJECTION,
      runOf("run-1", "running"),
      [nodeOf("run-1", "n1", "finished")],
    );
    expect(
      isRunViewConsistent(projection, runOf("run-1", "finished"), [
        nodeOf("run-1", "n1", "finished"),
      ]),
    ).toBe(false);
  });

  it("reports drift when the node row count differs", () => {
    const projection = applySnapshot(
      EMPTY_PROJECTION,
      runOf("run-1", "running"),
      [nodeOf("run-1", "n1", "finished")],
    );
    expect(
      isRunViewConsistent(projection, runOf("run-1", "running"), [
        nodeOf("run-1", "n1", "finished"),
        nodeOf("run-1", "n2", "pending"),
      ]),
    ).toBe(false);
  });

  it("reports consistency for identical views", () => {
    const nodes = [nodeOf("run-1", "n1", "finished")];
    const projection = applySnapshot(
      EMPTY_PROJECTION,
      runOf("run-1", "running"),
      nodes,
    );
    expect(
      isRunViewConsistent(projection, runOf("run-1", "running"), nodes),
    ).toBe(true);
  });
});
