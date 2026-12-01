import { beforeEach, describe, expect, it, vi } from "vitest";

const calls: { command: string; args: unknown }[] = [];

vi.mock("@/services/system/tauriInvoke", () => ({
  tauriInvoke: (command: string, args?: unknown): Promise<unknown> => {
    calls.push({ command, args });
    return Promise.resolve(undefined);
  },
}));

import { orchestrationService } from "../orchestration.service";
import {
  budgetInputOf,
  budgetSummaryOf,
  createRunForm,
  duplicateBindingsOf,
  isRunCancellable,
  nodeConversationsOf,
  originWorkspaceOf,
  parseBudgetField,
  renewRunFormKey,
  startInputOf,
  withNodeBinding,
  withRunFormFields,
  type RunFormState,
} from "../runForm";

const MINUTE_MS = 60_000;

function formOf(patch: Partial<RunFormState> = {}): RunFormState {
  return {
    ...createRunForm("tpl-1", "key-1"),
    ...patch,
  };
}

describe("parseBudgetField — 留空 = 未配置，0 是非法输入", () => {
  it("treats blank input as not configured", () => {
    expect(parseBudgetField("")).toEqual({ kind: "empty" });
    expect(parseBudgetField("   ")).toEqual({ kind: "empty" });
  });

  it("rejects zero, negatives, fractions and non-numeric text", () => {
    for (const text of ["0", "-1", "1.5", "abc", "1e3", "+2"]) {
      expect(parseBudgetField(text), text).toEqual({ kind: "invalid" });
    }
  });

  it("accepts positive integers only", () => {
    expect(parseBudgetField("3")).toEqual({ kind: "value", value: 3 });
    expect(parseBudgetField(" 12 ")).toEqual({ kind: "value", value: 12 });
  });
});

describe("createRunForm — 三项预算预填可见默认值，清空即未配置", () => {
  it("prefills run time, node count and concurrency", () => {
    const form = createRunForm("tpl-1", "key-1");
    expect(form.wallClockMinutes).toBe("60");
    expect(form.maxNodes).toBe("100");
    expect(form.maxParallel).toBe("4");
  });

  it("treats a cleared field as not configured again", () => {
    expect(budgetInputOf(formOf({ maxNodes: "" }))).toEqual({
      ok: true,
      budgets: {
        wallClockMs: 60 * MINUTE_MS,
        maxNodes: null,
        maxParallel: 4,
      },
    });
  });
});

describe("budgetInputOf — 分钟 → wallClockMs 只在派发点换算一次", () => {
  it("returns null for the whole group when every field is blank", () => {
    const check = budgetInputOf(
      formOf({ wallClockMinutes: "", maxNodes: "", maxParallel: "" }),
    );
    expect(check).toEqual({ ok: true, budgets: null });
  });

  it("converts minutes once and keeps unset siblings null", () => {
    const check = budgetInputOf(
      formOf({ wallClockMinutes: "3", maxNodes: "", maxParallel: "" }),
    );
    expect(check).toEqual({
      ok: true,
      budgets: {
        wallClockMs: 3 * MINUTE_MS,
        maxNodes: null,
        maxParallel: null,
      },
    });
  });

  it("reports the offending field instead of filling a default", () => {
    const check = budgetInputOf(formOf({ maxNodes: "0" }));
    expect(check).toEqual({ ok: false, field: "maxNodes" });
  });
});

describe("startInputOf — 表单 → 发起意图（来源会话由页面补上）", () => {
  it("leaves the origin conversation to the page", () => {
    const attempt = startInputOf(formOf());
    expect(attempt.ok && "originConversationId" in attempt.input).toBe(false);
  });

  it("passes the current clientRunKey and the converted budgets", () => {
    const attempt = startInputOf(
      formOf({ wallClockMinutes: "2", maxNodes: "", maxParallel: "4" }),
    );
    expect(attempt).toEqual({
      ok: true,
      input: {
        templateId: "tpl-1",
        clientRunKey: "key-1",
        budgets: {
          wallClockMs: 2 * MINUTE_MS,
          maxNodes: null,
          maxParallel: 4,
        },
        nodeConversations: null,
      },
    });
  });

  it("does not dispatch when a budget field is invalid", () => {
    const attempt = startInputOf(formOf({ maxParallel: "0" }));
    expect(attempt).toEqual({
      ok: false,
      reason: "budgetInvalid",
      field: "maxParallel",
    });
  });
});

describe("节点会话绑定 — 绑定是 run 级事实，只改表单状态（§14 A6 / A8）", () => {
  it("sends no bindings at all when every node falls back to the origin", () => {
    expect(nodeConversationsOf(formOf())).toBeNull();
  });

  it("maps only the bound nodes, leaving the rest to the origin conversation", () => {
    const form = withNodeBinding(formOf(), "n1", "conv-a");
    expect(nodeConversationsOf(form)).toEqual({ n1: "conv-a" });
    expect(startInputOf(form)).toEqual({
      ok: true,
      input: {
        templateId: "tpl-1",
        clientRunKey: "key-1",
        budgets: {
          wallClockMs: 60 * MINUTE_MS,
          maxNodes: 100,
          maxParallel: 4,
        },
        nodeConversations: { n1: "conv-a" },
      },
    });
  });

  it("unbinds a node back to the origin without touching the others", () => {
    const bound = withNodeBinding(
      withNodeBinding(formOf(), "n1", "conv-a"),
      "n2",
      "conv-b",
    );
    const unbound = withNodeBinding(bound, "n1", null);
    expect(nodeConversationsOf(unbound)).toEqual({ n2: "conv-b" });
    expect(
      nodeConversationsOf(withNodeBinding(unbound, "n2", null)),
    ).toBeNull();
  });

  it("warns on duplicate bindings but keeps them dispatchable", () => {
    const form = withNodeBinding(
      withNodeBinding(formOf(), "n1", "conv-a"),
      "n2",
      "conv-a",
    );
    expect(duplicateBindingsOf(form)).toEqual([
      { conversationId: "conv-a", nodeIds: ["n1", "n2"] },
    ]);
    expect(nodeConversationsOf(form)).toEqual({ n1: "conv-a", n2: "conv-a" });
  });

  it("keeps binding and workspace edits in the form only, dispatching nothing", () => {
    calls.length = 0;
    const form = withRunFormFields(withNodeBinding(formOf(), "n1", "conv-a"), {
      originWorkspaceRoot: "D:/work",
    });
    expect(form.nodeConversations).toEqual({ n1: "conv-a" });
    expect(form.originWorkspaceRoot).toBe("D:/work");
    expect(calls).toEqual([]);
  });
});

describe("来源会话工作区 — null / 空串即未配置，有值原样下发（§14 A8）", () => {
  it("treats null and blank as not configured", () => {
    expect(originWorkspaceOf(formOf())).toBeNull();
    expect(originWorkspaceOf(formOf({ originWorkspaceRoot: "" }))).toBeNull();
    expect(originWorkspaceOf(formOf({ originWorkspaceRoot: "  " }))).toBeNull();
  });

  it("passes a chosen directory through unchanged", () => {
    expect(originWorkspaceOf(formOf({ originWorkspaceRoot: "D:/work" }))).toBe(
      "D:/work",
    );
  });

  it("keeps the workspace out of the start draft and on the form instead", () => {
    const attempt = startInputOf(formOf({ originWorkspaceRoot: "D:/work" }));
    expect(attempt.ok).toBe(true);
    expect(attempt.ok && "originWorkspaceRoot" in attempt.input).toBe(false);
  });
});

describe("clientRunKey — 同一表单复用，成功后换新键", () => {
  it("keeps the key while the form is being edited", () => {
    const form = formOf();
    const edited = withRunFormFields(form, { maxNodes: "5" });
    expect(edited.clientRunKey).toBe("key-1");
  });

  it("swaps the key only after an accepted start", () => {
    const form = formOf();
    expect(renewRunFormKey(form, "key-2").clientRunKey).toBe("key-2");
  });
});

describe("budgetSummaryOf — 未配置显示为 null，不写成 0", () => {
  it("maps a missing budget group to all nulls", () => {
    expect(budgetSummaryOf(null)).toEqual({
      wallClockMinutes: null,
      maxNodes: null,
      maxParallel: null,
    });
  });

  it("divides wallClockMs back to minutes exactly once", () => {
    expect(
      budgetSummaryOf({
        wallClockMs: 3 * MINUTE_MS,
        maxNodes: 10,
        maxParallel: null,
      }),
    ).toEqual({ wallClockMinutes: 3, maxNodes: 10, maxParallel: null });
  });
});

describe("isRunCancellable — 只有未闭合的 run 给取消入口", () => {
  it("offers cancel only for open states", () => {
    expect(isRunCancellable("pending")).toBe(true);
    expect(isRunCancellable("running")).toBe(true);
    expect(isRunCancellable("waiting")).toBe(true);
  });

  it("hides cancel once the run is closed", () => {
    for (const state of [
      "finished",
      "failed",
      "cancelled",
      "orphaned",
    ] as const) {
      expect(isRunCancellable(state), state).toBe(false);
    }
  });
});

describe("run 控制只走 orchestrationService", () => {
  beforeEach(() => {
    calls.length = 0;
  });

  it("routes start / cancel / reconcile / gate through the frozen commands", async () => {
    await orchestrationService.startRun({
      templateId: "tpl-1",
      originConversationId: "conv-1",
      clientRunKey: "key-1",
      budgets: null,
    });
    await orchestrationService.cancelRun("run-1");
    await orchestrationService.reconcileRun("run-1");
    await orchestrationService.resolveGate({
      runId: "run-1",
      nodeId: "n1",
      proceed: true,
    });

    expect(calls.map((call) => call.command)).toEqual([
      "start_workflow_run",
      "cancel_workflow_run",
      "reconcile_workflow_run",
      "resolve_workflow_gate",
    ]);
    expect(calls[1].args).toEqual({ runId: "run-1" });
    expect(calls[2].args).toEqual({ runId: "run-1" });
    expect(calls[3].args).toEqual({
      input: { runId: "run-1", nodeId: "n1", proceed: true },
    });
  });

  it("creates an origin conversation through the orchestration command", async () => {
    await orchestrationService.createOriginConversation(
      "tpl-1",
      "p1",
      "m1",
      "builtin-default",
      null,
    );
    expect(calls.map((call) => call.command)).toEqual([
      "create_workflow_origin_conversation",
    ]);
    expect(calls[0].args).toEqual({
      templateId: "tpl-1",
      providerId: "p1",
      modelId: "m1",
      modeId: "builtin-default",
      workspaceRoot: null,
    });
  });
});
