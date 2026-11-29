import type { I18nPath } from "@/i18n";
import type {
  WorkflowRunBudgetsDto,
  WorkflowRunBudgetsInputDto,
  WorkflowRunStartInputDto,
  WorkflowRunStateDto,
} from "@/types/protocol.contract";

const MINUTE_MS = 60_000;

/** run 概览徽标只由事件 / 台账的 `runState` 提供，不由节点 `state` 反推（§4.5）。 */
export const RUN_STATE_KEYS: Record<WorkflowRunStateDto, I18nPath> = {
  pending: "orch.run.state.pending",
  running: "orch.run.state.running",
  waiting: "orch.run.state.waiting",
  finished: "orch.run.state.finished",
  failed: "orch.run.state.failed",
  cancelled: "orch.run.state.cancelled",
  orphaned: "orch.run.state.orphaned",
};

/** 三项预算的输入文本：空串即「未配置」，`0` 不是未配置而是非法输入（§4.5）。 */
export interface RunBudgetFields {
  wallClockMinutes: string;
  maxNodes: string;
  maxParallel: string;
}

export type BudgetField = keyof RunBudgetFields;

export interface RunFormState extends RunBudgetFields {
  templateId: string;
  /** 来源会话必填（§4.5）：没有来源就没有 run 归属的对话上下文。 */
  originConversationId: string | null;
  /** 前端生成，同一表单重复提交复用同一键（§4.5）；成功后换新键。 */
  clientRunKey: string;
}

export function createRunForm(
  templateId: string,
  clientRunKey: string,
  originConversationId: string | null = null,
): RunFormState {
  return {
    templateId,
    originConversationId,
    clientRunKey,
    wallClockMinutes: "",
    maxNodes: "",
    maxParallel: "",
  };
}

/** 提交成功即「这张表单已用完」：换新键，避免下一次发起被当成同一次重投。 */
export function renewRunFormKey(
  form: RunFormState,
  clientRunKey: string,
): RunFormState {
  return { ...form, clientRunKey };
}

export function withRunFormFields(
  form: RunFormState,
  patch: Partial<RunBudgetFields> &
    Partial<Pick<RunFormState, "templateId" | "originConversationId">>,
): RunFormState {
  return { ...form, ...patch };
}

export type BudgetFieldParse =
  { kind: "empty" } | { kind: "invalid" } | { kind: "value"; value: number };

/**
 * 单项预算解析：留空 = 未配置；`0`、负数、小数、非数字一律非法（§4.5 / INV11）。
 * 不在这里补缺省值——未配置与 `0` 是两种不同的台账事实。
 */
export function parseBudgetField(text: string): BudgetFieldParse {
  const trimmed = text.trim();
  if (trimmed === "") return { kind: "empty" };
  if (!/^[0-9]+$/.test(trimmed)) return { kind: "invalid" };
  const value = Number(trimmed);
  if (!Number.isSafeInteger(value) || value <= 0) return { kind: "invalid" };
  return { kind: "value", value };
}

export type BudgetCheck =
  | { ok: true; budgets: WorkflowRunBudgetsInputDto | null }
  | { ok: false; field: BudgetField };

/**
 * 三项预算合成派发值：全留空 → `null`（整组未配置）；分钟 → `wallClockMs`
 * 只在这一处换算一次，表单不做双向同步（§4.5）。
 */
export function budgetInputOf(form: RunFormState): BudgetCheck {
  const fields: readonly BudgetField[] = [
    "wallClockMinutes",
    "maxNodes",
    "maxParallel",
  ];
  const parsed = new Map<BudgetField, BudgetFieldParse>();
  for (const field of fields) {
    const result = parseBudgetField(form[field]);
    if (result.kind === "invalid") return { ok: false, field };
    parsed.set(field, result);
  }
  const valueOf = (field: BudgetField): number | null => {
    const result = parsed.get(field);
    return result !== undefined && result.kind === "value"
      ? result.value
      : null;
  };
  const wallClockMinutes = valueOf("wallClockMinutes");
  const maxNodes = valueOf("maxNodes");
  const maxParallel = valueOf("maxParallel");
  if (wallClockMinutes === null && maxNodes === null && maxParallel === null) {
    return { ok: true, budgets: null };
  }
  return {
    ok: true,
    budgets: {
      wallClockMs:
        wallClockMinutes === null ? null : wallClockMinutes * MINUTE_MS,
      maxNodes,
      maxParallel,
    },
  };
}

export type StartAttempt =
  | { ok: true; input: WorkflowRunStartInputDto }
  | { ok: false; reason: "originRequired" }
  | { ok: false; reason: "budgetInvalid"; field: BudgetField };

/** 表单 → `start_workflow_run` 入参；不合法时给出可定位的原因，不发命令。 */
export function startInputOf(form: RunFormState): StartAttempt {
  const budget = budgetInputOf(form);
  if (!budget.ok) {
    return { ok: false, reason: "budgetInvalid", field: budget.field };
  }
  const origin = form.originConversationId;
  if (origin === null || origin === "")
    return { ok: false, reason: "originRequired" };
  return {
    ok: true,
    input: {
      templateId: form.templateId,
      originConversationId: origin,
      clientRunKey: form.clientRunKey,
      budgets: budget.budgets,
    },
  };
}

export interface BudgetSummary {
  wallClockMinutes: number | null;
  maxNodes: number | null;
  maxParallel: number | null;
}

/** 台账预算 → 展示量；`null` 就是未配置，展示侧不得写成 `0`（§4.5）。 */
export function budgetSummaryOf(
  budgets: WorkflowRunBudgetsDto | null,
): BudgetSummary {
  if (budgets === null) {
    return { wallClockMinutes: null, maxNodes: null, maxParallel: null };
  }
  return {
    wallClockMinutes:
      budgets.wallClockMs === null ? null : budgets.wallClockMs / MINUTE_MS,
    maxNodes: budgets.maxNodes,
    maxParallel: budgets.maxParallel,
  };
}

/** 只有未闭合的 run 才需要取消入口；已闭合的取消是幂等空操作，不给按钮。 */
const OPEN_RUN_STATES: readonly WorkflowRunStateDto[] = [
  "pending",
  "running",
  "waiting",
];

export function isRunCancellable(state: WorkflowRunStateDto): boolean {
  return OPEN_RUN_STATES.includes(state);
}
