import type { CanvasEditResult } from "../canvas/CanvasViewport";
import type { PlaceSource } from "../canvas/types";
import { CARD_METRICS } from "../canvas/presets/metrics";
import type {
  ApprovalLevelDto,
  ToolTierDto,
  TurnNodeParamsDto,
  TurnNodeToolOverrideDto,
  WorkflowEdgeConditionDto,
  WorkflowEdgeDto,
  WorkflowGroupDto,
  WorkflowLayoutDto,
  WorkflowNodeDto,
  WorkflowNodeKindDto,
  WorkflowPositionDto,
  WorkflowSpecDto,
} from "@/types/protocol.contract";
import type { TemplateDraft } from "./draft";

/**
 * 草稿操作矩阵（I69c §3.5）：画布侧只报增量，本文件把增量合并进草稿。
 * 全部函数是纯函数——无 I/O、无随机、无时间因素；同输入必得同输出。
 * 草稿合并后由 `viewOfTemplate` 重新派生视图，不在此处改任何视图字段。
 */

/** 条件闭集（I69b 契约）：新增边的默认条件按源节点类别收窄。 */
export const EDGE_CONDITIONS: readonly WorkflowEdgeConditionDto[] = [
  "always",
  "onSuccess",
  "onFailure",
];

/** 新增边默认条件：`hitl` 源默认「成功」，其余源默认「始终」。 */
export function defaultConditionOf(
  kind: WorkflowNodeKindDto,
): WorkflowEdgeConditionDto {
  return kind === "hitl" ? "onSuccess" : "always";
}

/**
 * 条件下拉可选项：`hitl` 源无「始终」；未知类别按开放集合兜底，
 * 不窄化、不臆造新值。
 */
export function allowedConditionsOf(
  kind: WorkflowNodeKindDto | null,
): readonly WorkflowEdgeConditionDto[] {
  if (kind === "hitl") return ["onSuccess", "onFailure"];
  return EDGE_CONDITIONS;
}

const NODE_ID_PREFIX = "node-";

/** 前端生成的全模板唯一 id：按已有序号取下一个，不与既有 id 冲突。 */
function nextNodeIdOf(spec: WorkflowSpecDto): string {
  const taken = new Set(spec.nodes.map((node) => node.id));
  let max = 0;
  for (const id of taken) {
    const match = /^node-(\d+)$/.exec(id);
    if (match !== null) max = Math.max(max, Number(match[1]));
  }
  let index = max + 1;
  while (taken.has(`${NODE_ID_PREFIX}${index}`)) index += 1;
  return `${NODE_ID_PREFIX}${index}`;
}

export interface PlaceNodeInput {
  kind: string;
  /** 落点世界坐标：卡片中心对齐指针位置。 */
  point: WorkflowPositionDto;
  /** 落卡来源：`click` 走错位放置，`drag` 落点即位置；缺省按 `drag`。 */
  source?: PlaceSource;
}

/**
 * 点击放置的错位步长：点击 / 回车的落点恒为视口中心，连点会完全叠死；
 * 每多一张压在落点上的卡片就沿右下错开这么多，形成可辨认的阶梯。
 */
const CLICK_PLACE_OFFSET = 24;

interface CardRect {
  readonly x: number;
  readonly y: number;
  readonly w: number;
  readonly h: number;
}

function overlaps(a: CardRect, b: CardRect): boolean {
  return (
    a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h
  );
}

/**
 * 落在该位置的已落位卡片数：点击错位按它取步数，纯函数、确定序、无随机。
 * 只统计「与落点矩形相交」的卡片，不寻找空位——这不是避让，只是错开叠放。
 */
function stackCountOf(
  position: WorkflowPositionDto,
  layout: WorkflowLayoutDto,
): number {
  const box: CardRect = {
    x: position.x,
    y: position.y,
    w: CARD_METRICS.cellW,
    h: CARD_METRICS.cellH,
  };
  return Object.values(layout.positions).filter((other) =>
    overlaps(box, {
      x: other.x,
      y: other.y,
      w: CARD_METRICS.cellW,
      h: CARD_METRICS.cellH,
    }),
  ).length;
}

/**
 * 放置栏落卡：类别只取 `turn` / `hitl`，其余原样返回（调用方不生成未知类别）。
 * 拖出（`drag`）落点即位置：松手处就是卡片出现处，不做任何避让。
 * 点击 / 回车（`click`）落点由视口中心给出，按压在落点上的卡片数沿右下错开
 * `CLICK_PLACE_OFFSET` 的整数倍，避免连点完全叠死。
 * 每次放置都生成全模板唯一 id。
 */
export function placeNode(
  draft: TemplateDraft,
  input: PlaceNodeInput,
): TemplateDraft {
  if (input.kind !== "turn" && input.kind !== "hitl") return draft;
  const id = nextNodeIdOf(draft.spec);
  const node: WorkflowNodeDto = {
    id,
    kind: input.kind,
    title: "",
    params:
      input.kind === "turn"
        ? {
            content: "",
            modeId: null,
            providerId: null,
            modelId: null,
            toolOverride: null,
          }
        : null,
    groupId: null,
  };
  const desired: WorkflowPositionDto = {
    x: input.point.x - CARD_METRICS.cellW / 2,
    y: input.point.y - CARD_METRICS.cellH / 2,
  };
  const stacked =
    input.source === "click" ? stackCountOf(desired, draft.layout) : 0;
  const position: WorkflowPositionDto = {
    x: desired.x + stacked * CLICK_PLACE_OFFSET,
    y: desired.y + stacked * CLICK_PLACE_OFFSET,
  };
  return {
    ...draft,
    spec: { ...draft.spec, nodes: [...draft.spec.nodes, node] },
    layout: { positions: { ...draft.layout.positions, [id]: position } },
  };
}

function groupsAfterRemoval(
  groups: readonly WorkflowGroupDto[],
  removed: ReadonlySet<string>,
): WorkflowGroupDto[] {
  if (removed.size === 0) return [...groups];
  return groups.map((group) => {
    const nodeIds = group.nodeIds.filter((id) => !removed.has(id));
    return nodeIds.length === group.nodeIds.length
      ? group
      : { ...group, nodeIds };
  });
}

/**
 * 合并画布增量（§2.1 接缝）：只认 `moved` / `removed` / `addedEdges` / `rewired`，
 * 不接 route、尺寸与锚点。删除节点时级联删其两端边并移出分组；
 * 重复 id 以最后一次为准。
 */
export function applyEditResult(
  draft: TemplateDraft,
  result: CanvasEditResult,
): TemplateDraft {
  const nodes = new Map(draft.spec.nodes.map((node) => [node.id, node]));
  const edges = new Map(draft.spec.edges.map((edge) => [edge.id, edge]));
  const positions = new Map(Object.entries(draft.layout.positions));

  for (const move of result.moved) {
    if (!nodes.has(move.id)) continue;
    positions.set(move.id, { x: move.x, y: move.y });
  }

  const removedNodes = new Set(result.removed.nodes);
  for (const id of removedNodes) {
    nodes.delete(id);
    positions.delete(id);
  }
  for (const id of result.removed.edges) edges.delete(id);
  if (removedNodes.size > 0) {
    for (const [id, edge] of edges) {
      if (removedNodes.has(edge.from) || removedNodes.has(edge.to)) {
        edges.delete(id);
      }
    }
  }

  for (const edge of result.rewired) {
    const current = edges.get(edge.id);
    if (current === undefined) continue;
    edges.set(edge.id, { ...current, from: edge.from, to: edge.to });
  }

  for (const added of result.addedEdges) {
    const from = nodes.get(added.from);
    if (from === undefined) continue;
    if (!nodes.has(added.to) || added.from === added.to) continue;
    edges.set(added.id, {
      id: added.id,
      from: added.from,
      to: added.to,
      condition: defaultConditionOf(from.kind),
    });
  }

  const layout: WorkflowLayoutDto = {
    positions: Object.fromEntries(positions),
  };
  const spec: WorkflowSpecDto = {
    nodes: [...nodes.values()],
    edges: [...edges.values()],
    groups: groupsAfterRemoval(draft.spec.groups, removedNodes),
  };
  return { ...draft, spec, layout };
}

function replaceNode(
  draft: TemplateDraft,
  nodeId: string,
  patch: (node: WorkflowNodeDto) => WorkflowNodeDto | null,
): TemplateDraft {
  let changed = false;
  const nodes = draft.spec.nodes.map((node) => {
    if (node.id !== nodeId) return node;
    const next = patch(node);
    if (next === null || next === node) return node;
    changed = true;
    return next;
  });
  return changed ? { ...draft, spec: { ...draft.spec, nodes } } : draft;
}

/** 改标题：空串合法（渲染时按类别默认名兜底，不回写标题）。 */
export function setTitle(
  draft: TemplateDraft,
  nodeId: string,
  title: string,
): TemplateDraft {
  return replaceNode(draft, nodeId, (node) =>
    node.title === title ? null : { ...node, title },
  );
}

/** 改 `turn` 参数：只合并给定字段，显式 `null` 表示清空（取会话当前值）。 */
export function setParams(
  draft: TemplateDraft,
  nodeId: string,
  patch: Partial<TurnNodeParamsDto>,
): TemplateDraft {
  return replaceNode(draft, nodeId, (node) => {
    if (node.kind !== "turn" || node.params === null) return null;
    const params: TurnNodeParamsDto = {
      content: patch.content ?? node.params.content,
      modeId: patch.modeId === undefined ? node.params.modeId : patch.modeId,
      providerId:
        patch.providerId === undefined
          ? node.params.providerId
          : patch.providerId,
      modelId:
        patch.modelId === undefined ? node.params.modelId : patch.modelId,
      toolOverride:
        patch.toolOverride === undefined
          ? node.params.toolOverride
          : patch.toolOverride,
    };
    return { ...node, params };
  });
}

/**
 * 节点工具覆盖的取值构造（I90 §8 U2–U3）：与 `setParams` 同一套草稿语义的纯函数，
 * 供参数面板与用例共用。
 *
 * 继承态一律写 `null` 而非镜像值（T6）：单维度继承 → 该键为 `null`；
 * 三段全继承 → 整个 `toolOverride` 归 `null`，模板里不留空对象。
 */
export function normalizeToolOverride(
  override: TurnNodeToolOverrideDto | null,
): TurnNodeToolOverrideDto | null {
  if (override === null) return null;
  if (
    (override.maxToolTier ?? null) === null &&
    (override.approvalLevel ?? null) === null &&
    (override.enabledTools ?? null) === null
  ) {
    return null;
  }
  return override;
}

/**
 * 审批级别的默认档（U2）：取四档里最宽的一档，它与「继承」在合成上等价
 * （C3 取更严，`none` 永不改变有效值），所以「默认填充」不会改变任何节点的运行行为；
 * 更严的默认会让无人值守的编排节点卡在审批超时上被拒（编排页没有审批界面）。
 */
export const DEFAULT_APPROVAL_LEVEL: ApprovalLevelDto = "none";

/** 改审批级别：选到默认档即回到继承（等价于不写），避免模板里留下空转字段。 */
export function withOverrideLevel(
  current: TurnNodeToolOverrideDto | null,
  level: ApprovalLevelDto,
): TurnNodeToolOverrideDto | null {
  return normalizeToolOverride({
    maxToolTier: current?.maxToolTier ?? null,
    approvalLevel: level === DEFAULT_APPROVAL_LEVEL ? null : level,
    enabledTools: current?.enabledTools ?? null,
  });
}

/**
 * 改白名单（U2）：列表默认不勾选；一旦勾选就写显式名单（C4 取交集），
 * 全部取消勾选同样写显式空名单——「一个都没勾」= 本节点没有工具，不是继承模式（C4 空交集）。
 * 回到继承只走「跟随模式」这一显式动作（写 `null`），两种可见状态不能互相折叠。
 */
export function withOverrideTools(
  current: TurnNodeToolOverrideDto | null,
  selected: readonly string[],
): TurnNodeToolOverrideDto | null {
  return normalizeToolOverride({
    maxToolTier: current?.maxToolTier ?? null,
    approvalLevel: current?.approvalLevel ?? null,
    enabledTools: [...selected],
  });
}

/** 白名单回到继承（U2）：只清该维度，审批级别等其它维度的收紧保留。 */
export function clearOverrideTools(
  current: TurnNodeToolOverrideDto | null,
): TurnNodeToolOverrideDto | null {
  return normalizeToolOverride({
    maxToolTier: current?.maxToolTier ?? null,
    approvalLevel: current?.approvalLevel ?? null,
    enabledTools: null,
  });
}

/** 层级序：数值越大越靠外，只用于比较「最高层级」，不参与下发值。 */
const TIER_ORDER: readonly ToolTierDto[] = ["sandbox", "os", "external"];

/** 层级上限的自动推理（U2）：覆盖名单里所选工具的最高层级，即该节点能用到的最大暴露面。 */
export function inferredTierOf(
  enabledTools: readonly string[] | null,
  tools: readonly { readonly id: string; readonly tier: ToolTierDto }[],
): ToolTierDto | null {
  if (enabledTools === null) return null;
  const tierById = new Map(tools.map((tool) => [tool.id, tool.tier]));
  let widest: ToolTierDto | null = null;
  for (const id of enabledTools) {
    const tier = tierById.get(id);
    if (tier === undefined) continue;
    if (
      widest === null ||
      TIER_ORDER.indexOf(tier) > TIER_ORDER.indexOf(widest)
    ) {
      widest = tier;
    }
  }
  return widest;
}

/**
 * 改边条件：值必须落在该源节点类别的闭集内，越界值原样返回（不臆造、不窄化）。
 */
export function setCondition(
  draft: TemplateDraft,
  edgeId: string,
  condition: WorkflowEdgeConditionDto,
): TemplateDraft {
  const edge = draft.spec.edges.find((item) => item.id === edgeId);
  if (edge === undefined || edge.condition === condition) return draft;
  const source = draft.spec.nodes.find((node) => node.id === edge.from);
  if (!allowedConditionsOf(source?.kind ?? null).includes(condition)) {
    return draft;
  }
  const edges: WorkflowEdgeDto[] = draft.spec.edges.map((item) =>
    item.id === edgeId ? { ...item, condition } : item,
  );
  return { ...draft, spec: { ...draft.spec, edges } };
}

/** 改分组：`null` 表示移出分组；目标分组不存在时原样返回。 */
export function setGroup(
  draft: TemplateDraft,
  nodeId: string,
  groupId: string | null,
): TemplateDraft {
  const node = draft.spec.nodes.find((item) => item.id === nodeId);
  if (node === undefined || node.groupId === groupId) return draft;
  if (
    groupId !== null &&
    !draft.spec.groups.some((group) => group.id === groupId)
  ) {
    return draft;
  }
  const nodes = draft.spec.nodes.map((item) =>
    item.id === nodeId ? { ...item, groupId } : item,
  );
  const groups = draft.spec.groups.map((group) => {
    const nodeIds = group.nodeIds.filter((id) => id !== nodeId);
    if (group.id === groupId)
      return { ...group, nodeIds: [...nodeIds, nodeId] };
    return nodeIds.length === group.nodeIds.length
      ? group
      : { ...group, nodeIds };
  });
  return { ...draft, spec: { ...draft.spec, nodes, groups } };
}
