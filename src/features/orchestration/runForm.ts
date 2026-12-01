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
  /**
   * 节点会话绑定（I90 §7 D1）：键为 `turn` 节点 id、值为既有会话 id；
   * 空映射即「无绑定」，下发时按 D3 归一成 `null`。绑定是 run 级事实，不写进模板。
   */
  nodeConversations: Readonly<Record<string, string>>;
  /**
   * 来源会话工作区（I90 §7 D6）：`null` 即未配置；空串同样按未配置处理。
   * 它不进 `RunStartDraft`，由页面在建来源会话时单独传（U8）。
   */
  originWorkspaceRoot: string | null;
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
    nodeConversations: {},
    originWorkspaceRoot: null,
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

/** 可改字段：幂等键只由 `renewRunFormKey` 换，表单不能顺手改它。 */
export type RunFormPatch = Partial<RunBudgetFields> &
  Partial<
    Pick<
      RunFormState,
      "templateId" | "nodeConversations" | "originWorkspaceRoot"
    >
  >;

export function withRunFormFields(
  form: RunFormState,
  patch: RunFormPatch,
): RunFormState {
  return { ...form, ...patch };
}

/**
 * 绑定 / 解绑单个节点（I90 §7 D4）：`null` 即解绑，回落到来源会话。
 * 只改表单状态，不调命令、不写模板。
 */
export function withNodeBinding(
  form: RunFormState,
  nodeId: string,
  conversationId: string | null,
): RunFormState {
  const next: Record<string, string> = { ...form.nodeConversations };
  if (conversationId === null) {
    delete next[nodeId];
  } else {
    next[nodeId] = conversationId;
  }
  return { ...form, nodeConversations: next };
}

/** 重复绑定分组（I90 §7 D5）：同一会话被 ≥ 2 个节点绑定时给出警告，但仍允许提交。 */
export interface DuplicateBinding {
  conversationId: string;
  nodeIds: readonly string[];
}

export function duplicateBindingsOf(form: RunFormState): DuplicateBinding[] {
  const groups = new Map<string, string[]>();
  for (const [nodeId, conversationId] of Object.entries(
    form.nodeConversations,
  )) {
    const list = groups.get(conversationId);
    if (list === undefined) {
      groups.set(conversationId, [nodeId]);
    } else {
      list.push(nodeId);
    }
  }
  const duplicates: DuplicateBinding[] = [];
  for (const [conversationId, nodeIds] of groups) {
    if (nodeIds.length > 1) duplicates.push({ conversationId, nodeIds });
  }
  return duplicates;
}

/** 来源会话工作区归一（I90 §7 D6）：空白一律视为未配置，不下发空串。 */
export function originWorkspaceOf(form: RunFormState): string | null {
  const root = form.originWorkspaceRoot;
  if (root === null || root.trim() === "") return null;
  return root;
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
      nodeConversations: nodeConversationsOf(form),
    },
  };
}

/**
 * 绑定映射下发形状（I90 §7 D3）：无绑定下发 `null` 而非空对象，
 * 避免「空映射」与「未配置」两种形状并存。
 */
export function nodeConversationsOf(
  form: RunFormState,
): Record<string, string> | null {
  const entries = Object.entries(form.nodeConversations);
  if (entries.length === 0) return null;
  return Object.fromEntries(entries);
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
