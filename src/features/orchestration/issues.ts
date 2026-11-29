import type { I18nPath } from "@/i18n";
import type {
  WorkflowValidationIssueDto,
  WorkflowValidationIssueKindDto,
} from "@/types/protocol.contract";

/**
 * 校验反馈（I69c §3.6）：`issues` → 行内标注集合 + 汇总列表项。
 * 全部为纯函数——同输入必得同输出，不读 DOM、不预校验、不做「已修计数」。
 * 定位一律取后端给的 `nodeId` / `edgeId` / `groupId`（§3.2），不解析 `message`。
 */

export type IssueTarget = "node" | "edge" | "group" | "none";

/** `kind` 闭集 → i18n 键（文案判据只认 `kind`，`message` 只作补充）。 */
export const ISSUE_KIND_KEYS: Record<WorkflowValidationIssueKindDto, I18nPath> =
  {
    duplicateId: "orch.issue.kind.duplicateId",
    danglingEdge: "orch.issue.kind.danglingEdge",
    cycle: "orch.issue.kind.cycle",
    missingRequiredParams: "orch.issue.kind.missingRequiredParams",
    unknownNodeKind: "orch.issue.kind.unknownNodeKind",
    conditionKindMismatch: "orch.issue.kind.conditionKindMismatch",
    groupReferencesUnknownNode: "orch.issue.kind.groupReferencesUnknownNode",
    emptyGroup: "orch.issue.kind.emptyGroup",
    duplicateGroup: "orch.issue.kind.duplicateGroup",
    nodeInMultipleGroups: "orch.issue.kind.nodeInMultipleGroups",
  };

/**
 * 分组类错误（I69c §3.6 + §2.3 第 4 条）：只标分组标题标签，**不在成员节点上标**。
 * 其中 `groupReferencesUnknownNode` / `nodeInMultipleGroups` 的定位字段是 `nodeId`
 * （I69a §6.3 第 7 / 10 项），并不携带 `groupId`，故只进汇总列表、不产生可见标注；
 * 悬空成员指向的节点本身也不在模板里，本来无处可标。
 */
const GROUP_LABEL_KINDS: ReadonlySet<WorkflowValidationIssueKindDto> = new Set([
  "groupReferencesUnknownNode",
  "emptyGroup",
  "duplicateGroup",
  "nodeInMultipleGroups",
]);

export interface IssueEntry {
  /** 列表项稳定键：`kind` + 序号，同 `kind` 多条也不串台。 */
  key: string;
  kind: WorkflowValidationIssueKindDto;
  kindKey: I18nPath;
  message: string;
  target: IssueTarget;
  targetId: string | null;
}

export interface IssueMarks {
  /** `nodeId` → 首条 `message`（行内浮层只显示首条）。 */
  nodes: ReadonlyMap<string, string>;
  edges: ReadonlyMap<string, string>;
  groups: ReadonlyMap<string, string>;
  /** 汇总列表项，与行内标注一一对应。 */
  entries: readonly IssueEntry[];
  /** 顶部「N 项待修」的计数口径：`issues` 条数，不是已修进度。 */
  count: number;
}

const EMPTY_MARKS: IssueMarks = {
  nodes: new Map(),
  edges: new Map(),
  groups: new Map(),
  entries: [],
  count: 0,
};

/** 空标注集合：`clean` / `dirty` / `saving` 三态共用同一份，不额外分配。 */
export function emptyIssueMarks(): IssueMarks {
  return EMPTY_MARKS;
}

function targetOf(issue: WorkflowValidationIssueDto): {
  target: IssueTarget;
  targetId: string | null;
} {
  if (GROUP_LABEL_KINDS.has(issue.kind)) {
    return { target: "group", targetId: issue.groupId };
  }
  if (issue.nodeId !== null) {
    return { target: "node", targetId: issue.nodeId };
  }
  if (issue.edgeId !== null) {
    return { target: "edge", targetId: issue.edgeId };
  }
  if (issue.groupId !== null) {
    return { target: "group", targetId: issue.groupId };
  }
  return { target: "none", targetId: null };
}

/**
 * 一次把全部 `issues` 摊成标注集合：不做「修一条再存一次」的串行修错（§3.2）。
 * 同一目标命中多条时只保留首条 `message` 作浮层，列表仍逐条展示。
 */
export function issueMarksOf(
  issues: readonly WorkflowValidationIssueDto[],
): IssueMarks {
  const nodes = new Map<string, string>();
  const edges = new Map<string, string>();
  const groups = new Map<string, string>();
  const entries: IssueEntry[] = [];

  issues.forEach((issue, index) => {
    const { target, targetId } = targetOf(issue);
    if (targetId !== null) {
      const marks =
        target === "node" ? nodes : target === "edge" ? edges : groups;
      if (!marks.has(targetId)) marks.set(targetId, issue.message);
    }
    entries.push({
      key: `${issue.kind}:${index}`,
      kind: issue.kind,
      kindKey: ISSUE_KIND_KEYS[issue.kind],
      message: issue.message,
      target,
      targetId,
    });
  });

  return { nodes, edges, groups, entries, count: issues.length };
}
