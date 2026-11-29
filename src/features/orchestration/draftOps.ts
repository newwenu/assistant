import type { CanvasEditResult } from "../canvas/CanvasViewport";
import { CARD_METRICS } from "../canvas/presets/metrics";
import type {
  TurnNodeParamsDto,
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
}

/** 放置避让的网格步长：卡片尺寸 + 间距，与视图派生同一组度量（不另立常量）。 */
const PLACE_STEP_X = CARD_METRICS.cellW + CARD_METRICS.gap;
const PLACE_STEP_Y = CARD_METRICS.cellH + CARD_METRICS.gap;

/**
 * 放置避让的环形半径上限：最远候选离落点 3 个网格步，仍在常见视口内。
 * 不读视口、不读 DOM——换算「落点 → 视口」属视口数学，不在本函数职责内。
 */
const MAX_PLACE_RADIUS = 3;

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

function freeOf(
  position: WorkflowPositionDto,
  taken: readonly CardRect[],
): boolean {
  const box: CardRect = {
    x: position.x,
    y: position.y,
    w: CARD_METRICS.cellW,
    h: CARD_METRICS.cellH,
  };
  return !taken.some((other) => overlaps(box, other));
}

/**
 * 同半径的环形偏移，按「右 → 下 → 左 → 上」固定顺序展开：
 * 连续放置优先向右、向下生长，不往视口左上角堆（那里更容易落到视口外）。
 */
function ringOffsets(radius: number): ReadonlyArray<readonly [number, number]> {
  const offsets: Array<readonly [number, number]> = [];
  for (let dy = 0; dy <= radius; dy += 1) offsets.push([radius, dy]);
  for (let dy = -1; dy >= -radius; dy -= 1) offsets.push([radius, dy]);
  for (let dx = radius - 1; dx >= -radius; dx -= 1) offsets.push([dx, radius]);
  for (let dy = radius - 1; dy >= -radius; dy -= 1) offsets.push([-radius, dy]);
  for (let dx = -radius + 1; dx <= radius - 1; dx += 1) {
    offsets.push([dx, -radius]);
  }
  return offsets;
}

/**
 * 落点避让（§3.5 放置）：落点空着就用落点；被占则从落点所在网格按环形
 * 由近到远找第一个不与任何已放置卡片重叠的网格位。纯函数、确定序、无随机。
 * 半径上限 `MAX_PLACE_RADIUS`：穷尽后停在落点，允许与已占卡片重叠——
 * 不把卡片推到世界坐标深处（画布不自动滚动，用户没有回看入口）。
 */
export function freePositionOf(
  desired: WorkflowPositionDto,
  taken: readonly CardRect[],
): WorkflowPositionDto {
  if (freeOf(desired, taken)) return desired;
  for (let radius = 1; radius <= MAX_PLACE_RADIUS; radius += 1) {
    for (const [dx, dy] of ringOffsets(radius)) {
      const candidate: WorkflowPositionDto = {
        x: desired.x + dx * PLACE_STEP_X,
        y: desired.y + dy * PLACE_STEP_Y,
      };
      if (freeOf(candidate, taken)) return candidate;
    }
  }
  return desired;
}

/** 已落位卡片盒：只用于放置避让，不进任何视图或模板字段。 */
function takenRectsOf(layout: WorkflowLayoutDto): CardRect[] {
  return Object.values(layout.positions).map((position) => ({
    x: position.x,
    y: position.y,
    w: CARD_METRICS.cellW,
    h: CARD_METRICS.cellH,
  }));
}

/**
 * 放置栏落卡：类别只取 `turn` / `hitl`，其余原样返回（调用方不生成未知类别）。
 * 落点空着就按落点（卡片中心对齐指针）；被占则就近找空位，避免连续放置重叠。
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
        ? { content: "", modeId: null, providerId: null, modelId: null }
        : null,
    groupId: null,
  };
  const desired: WorkflowPositionDto = {
    x: input.point.x - CARD_METRICS.cellW / 2,
    y: input.point.y - CARD_METRICS.cellH / 2,
  };
  const position = freePositionOf(desired, takenRectsOf(draft.layout));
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
    };
    return { ...node, params };
  });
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
