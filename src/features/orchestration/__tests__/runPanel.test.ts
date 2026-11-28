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
  isRunCancellable,
  parseBudgetField,
  renewRunFormKey,
  startInputOf,
  withRunFormFields,
  type RunFormState,
} from "../runForm";

const MINUTE_MS = 60_000;

function formOf(patch: Partial<RunFormState> = {}): RunFormState {
  return {
    ...createRunForm("tpl-1", "key-1", "conv-1"),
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

describe("budgetInputOf — 分钟 → wallClockMs 只在派发点换算一次", () => {
  it("returns null for the whole group when every field is blank", () => {
    const check = budgetInputOf(formOf());
    expect(check).toEqual({ ok: true, budgets: null });
  });

  it("converts minutes once and keeps unset siblings null", () => {
    const check = budgetInputOf(formOf({ wallClockMinutes: "3" }));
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

describe("startInputOf — 表单 → start_workflow_run 入参", () => {
  it("requires an origin conversation", () => {
    const attempt = startInputOf(formOf({ originConversationId: null }));
    expect(attempt).toEqual({ ok: false, reason: "originRequired" });
  });

  it("passes the current clientRunKey and the converted budgets", () => {
    const attempt = startInputOf(
      formOf({ wallClockMinutes: "2", maxParallel: "4" }),
    );
    expect(attempt).toEqual({
      ok: true,
      input: {
        templateId: "tpl-1",
        originConversationId: "conv-1",
        clientRunKey: "key-1",
        budgets: {
          wallClockMs: 2 * MINUTE_MS,
          maxNodes: null,
          maxParallel: 4,
        },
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

  it("reads origin conversation candidates through the existing chat command", async () => {
    await orchestrationService.listConversations();
    expect(calls.map((call) => call.command)).toEqual(["list_conversations"]);
    expect(calls[0].args).toEqual({ providerId: null });
  });
});
