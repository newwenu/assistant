import { beforeEach, describe, expect, it, vi } from "vitest";
import type { WorkflowRunEventDto } from "@/types/protocol.contract";

interface RawEvent {
  payload: unknown;
}

const listenMock = vi.hoisted(() => {
  const calls: string[] = [];
  const handlers = new Map<string, (event: RawEvent) => void>();
  let unlistenCount = 0;
  let failNext: Error | null = null;

  const listen = (name: string, handler: (event: RawEvent) => void) => {
    if (failNext !== null) {
      const err = failNext;
      failNext = null;
      return Promise.reject(err);
    }
    calls.push(name);
    handlers.set(name, handler);
    return Promise.resolve(() => {
      unlistenCount += 1;
      handlers.delete(name);
    });
  };

  return {
    calls,
    handlers,
    listen,
    failWith(err: Error) {
      failNext = err;
    },
    get unlistenCount() {
      return unlistenCount;
    },
    reset() {
      calls.length = 0;
      handlers.clear();
      unlistenCount = 0;
      failNext = null;
    },
  };
});

vi.mock("@tauri-apps/api/event", () => ({ listen: listenMock.listen }));

import {
  resetWorkflowRunEvents,
  subscribeWorkflowRunEvents,
  WORKFLOW_RUN_EVENT,
} from "../events";

function eventOf(nodeId: string | null): WorkflowRunEventDto {
  return {
    runId: "run-1",
    nodeId,
    kind: nodeId === null ? null : "turn",
    state: nodeId === null ? null : "running",
    runState: nodeId === null ? "running" : null,
    reason: null,
    turnId: null,
    assistantMessageId: null,
    note: null,
    at: 100,
  };
}

function emit(payload: unknown): void {
  const handler = listenMock.handlers.get(WORKFLOW_RUN_EVENT);
  expect(handler).toBeDefined();
  handler!({ payload });
}

beforeEach(() => {
  resetWorkflowRunEvents();
  listenMock.reset();
});

describe("subscribeWorkflowRunEvents — 全仓唯一订阅入口", () => {
  it("shares one Tauri subscription between handlers", async () => {
    const first = vi.fn();
    const second = vi.fn();
    const offFirst = await subscribeWorkflowRunEvents(first);
    const offSecond = await subscribeWorkflowRunEvents(second);

    expect(listenMock.calls).toEqual([WORKFLOW_RUN_EVENT]);

    emit(eventOf("n1"));
    expect(first).toHaveBeenCalledTimes(1);
    expect(second).toHaveBeenCalledTimes(1);
    expect(first.mock.calls[0][0]).toMatchObject({
      runId: "run-1",
      nodeId: "n1",
    });

    offFirst();
    offSecond();
  });

  it("drops malformed payloads instead of crashing the subscription", async () => {
    const handler = vi.fn();
    const off = await subscribeWorkflowRunEvents(handler);

    emit({ runId: "run-1" });
    emit(eventOf("n1"));

    expect(handler).toHaveBeenCalledTimes(1);
    expect(handler.mock.calls[0][0]).toMatchObject({ nodeId: "n1" });
    off();
  });

  it("isolates a throwing handler from the others", async () => {
    const boom = vi.fn(() => {
      throw new Error("handler failed");
    });
    const healthy = vi.fn();
    const offBoom = await subscribeWorkflowRunEvents(boom);
    const offHealthy = await subscribeWorkflowRunEvents(healthy);

    emit(eventOf("n1"));

    expect(healthy).toHaveBeenCalledTimes(1);
    offBoom();
    offHealthy();
  });

  it("keeps the subscription until the last handler leaves", async () => {
    const first = vi.fn();
    const second = vi.fn();
    const offFirst = await subscribeWorkflowRunEvents(first);
    const offSecond = await subscribeWorkflowRunEvents(second);

    offFirst();
    emit(eventOf("n1"));
    expect(second).toHaveBeenCalledTimes(1);
    expect(first).not.toHaveBeenCalled();
    offSecond();
    expect(listenMock.unlistenCount).toBe(1);
  });

  it("re-subscribes after the last handler leaves", async () => {
    const handler = vi.fn();
    const off = await subscribeWorkflowRunEvents(handler);
    off();
    expect(listenMock.unlistenCount).toBe(1);

    const again = vi.fn();
    const offAgain = await subscribeWorkflowRunEvents(again);
    expect(listenMock.calls).toEqual([WORKFLOW_RUN_EVENT, WORKFLOW_RUN_EVENT]);
    emit(eventOf("n1"));
    expect(again).toHaveBeenCalledTimes(1);
    offAgain();
  });

  it("leaves no half state when the subscription fails, and can retry", async () => {
    listenMock.failWith(new Error("listen failed"));
    const handler = vi.fn();
    await expect(subscribeWorkflowRunEvents(handler)).rejects.toThrow(
      "listen failed",
    );

    const off = await subscribeWorkflowRunEvents(handler);
    emit(eventOf("n1"));
    expect(handler).toHaveBeenCalledTimes(1);
    off();
  });
});
