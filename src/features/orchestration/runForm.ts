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

/**
 * 三项预算的表单预填值：打开表单即带可见、可改、可清空的默认值，
 * 清空仍是「未配置」（INV11），不是后端隐式默认（I69a §9.6）。
 * 并行取后端缺省 4；节点取 100（高于 WQ1 的 60 节点基准，留余量）；
 * 运行时长取 60 分钟作安全闸。
 */
export const DEFAULT_BUDGET_FIELDS: RunBudgetFields = {
  wallClockMinutes: "60",
  maxNodes: "100",
  maxParallel: "4",
};

export interface RunFormState extends RunBudgetFields {
  templateId: string;
  /** 前端生成，同一表单重复提交复用同一键（§4.5）；成功后换新键。 */
  clientRunKey: string;
}

/**
 * 表单不再持有来源会话 id：发起时由页面统一新建一个空会话作为来源容器，
 * 用户无需选择，也就没有「未选来源」这种半成品状态。
 */
export function createRunForm(
  templateId: string,
  clientRunKey: string,
): RunFormState {
  return {
    templateId,
    clientRunKey,
    ...DEFAULT_BUDGET_FIELDS,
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
  patch: Partial<RunBudgetFields> & Partial<Pick<RunFormState, "templateId">>,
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

/**
 * 表单 → 发起意图：来源会话不在表单里，`originConversationId` 由页面在提交时
 * 新建会话后补上，这里只负责把模板、幂等键与预算收拢成可派发的形状。
 */
export type RunStartDraft = Omit<
  WorkflowRunStartInputDto,
  "originConversationId"
>;

export type StartAttempt =
  | { ok: true; input: RunStartDraft }
  | { ok: false; reason: "budgetInvalid"; field: BudgetField };

/** 表单 → 发起意图；不合法时给出可定位的原因，不发命令。 */
export function startInputOf(form: RunFormState): StartAttempt {
  const budget = budgetInputOf(form);
  if (!budget.ok) {
    return { ok: false, reason: "budgetInvalid", field: budget.field };
  }
  return {
    ok: true,
    input: {
      templateId: form.templateId,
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
