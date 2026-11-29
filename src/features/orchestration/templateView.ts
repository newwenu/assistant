import type { I18nPath } from "@/i18n";
import { CARD_METRICS } from "../canvas/presets/metrics";
import type {
  CanvasBox,
  CanvasCardView,
  CanvasEdgeView,
  CanvasLabelView,
  EdgePhase,
} from "../canvas/types";
import type {
  WorkflowEdgeDto,
  WorkflowGroupDto,
  WorkflowLayoutDto,
  WorkflowNodeDto,
  WorkflowPositionDto,
  WorkflowSpecDto,
  WorkflowTemplateDto,
} from "@/types/protocol.contract";
import { orchCardOf } from "./cardKinds";
import { orchEdgeLabelOf, orchEdgeOf, orchGroupLabelOf } from "./objects";
import type { IssueMarks } from "./issues";
import type { NodeRunOverlay } from "./types";

/**
 * 模板 → 视图派生（I69c §2.2）：画布不读 DTO，模板先投影成
 * `CanvasCardView` / `CanvasEdgeView` / `CanvasLabelView` 再交给视口。
 * 派生是单向的：视图 → 模板只经「编辑结果 + 草稿」回写（§3.4）。
 */

const STEP_X = CARD_METRICS.cellW + CARD_METRICS.gap;
const STEP_Y = CARD_METRICS.cellH + CARD_METRICS.gap;

function boxOf(position: WorkflowPositionDto): CanvasBox {
  return {
    x: position.x,
    y: position.y,
    w: CARD_METRICS.cellW,
    h: CARD_METRICS.cellH,
  };
}

function overlaps(a: CanvasBox, b: CanvasBox): boolean {
  return (
    a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h
  );
}

/**
 * `layout` 缺位兜底（§2.4）：按 `nodes[]` 顺序，为每个缺坐标节点取
 * 「第一个不与已有 box 重叠的网格位」。同输入必得同输出，无随机、无时间因素。
 * 调用方在编辑态把结果写回草稿 `layout` 并置 `dirty`；叠加态只渲染不写回。
 */
export function resolvePositions(
  spec: WorkflowSpecDto,
  layout: WorkflowLayoutDto,
): { positions: Record<string, WorkflowPositionDto>; filled: string[] } {
  const positions: Record<string, WorkflowPositionDto> = {};
  const boxes: CanvasBox[] = [];
  const filled: string[] = [];

  for (const node of spec.nodes) {
    const known = layout.positions[node.id];
    if (known !== undefined) {
      positions[node.id] = { x: known.x, y: known.y };
      boxes.push(boxOf(known));
    }
  }

  const limit = spec.nodes.length + 1;
  for (const node of spec.nodes) {
    if (positions[node.id] !== undefined) continue;
    let slot: WorkflowPositionDto | null = null;
    for (let row = 0; row < limit && slot === null; row += 1) {
      for (let col = 0; col < limit && slot === null; col += 1) {
        const candidate = { x: col * STEP_X, y: row * STEP_Y };
        if (!boxes.some((box) => overlaps(boxOf(candidate), box))) {
          slot = candidate;
        }
      }
    }
    if (slot === null) slot = { x: 0, y: spec.nodes.length * STEP_Y };
    positions[node.id] = slot;
    boxes.push(boxOf(slot));
    filled.push(node.id);
  }

  return { positions, filled };
}

export interface OrchViewOptions {
  t: (key: I18nPath) => string;
  /** 运行态叠加：`nodeId → 视图量`；缺项即编辑态。 */
  overlay?: ReadonlyMap<string, NodeRunOverlay>;
  /** 边相位：缺项即 `idle`。 */
  phases?: ReadonlyMap<string, EdgePhase>;
  /** 只在运行态算时长；不传即不出 `measure`。 */
  nowMs?: number;
  /** 分组虚线框（I69d INC3，默认关闭）。 */
  groupFrames?: boolean;
  /** 校验标注（I69c §3.6）：`saving` / `clean` 等无 issues 的态不传。 */
  issues?: IssueMarks;
}

export interface OrchTemplateView {
  cards: CanvasCardView[];
  edges: CanvasEdgeView[];
  labels: CanvasLabelView[];
  positions: Record<string, WorkflowPositionDto>;
  filled: string[];
}

function edgeViewsOf(
  edges: readonly WorkflowEdgeDto[],
  boxes: ReadonlyMap<string, CanvasBox>,
  phases: ReadonlyMap<string, EdgePhase> | undefined,
  t: OrchViewOptions["t"],
  issueEdges: ReadonlyMap<string, string> | undefined,
): { edges: CanvasEdgeView[]; labels: CanvasLabelView[] } {
  const views: CanvasEdgeView[] = [];
  const labels: CanvasLabelView[] = [];

  for (const edge of edges) {
    const from = boxes.get(edge.from);
    const to = boxes.get(edge.to);
    if (from === undefined || to === undefined) continue;
    const view = orchEdgeOf(edge, from, to);
    const issue = issueEdges?.get(edge.id);
    views.push({
      ...view,
      phase: phases?.get(edge.id) ?? "idle",
      ...(issue === undefined ? {} : { issue }),
    });
    const label = orchEdgeLabelOf(edge, from, to, t);
    if (label !== null) labels.push(label);
  }

  return { edges: views, labels };
}

function groupLabelsOf(
  groups: readonly WorkflowGroupDto[],
  boxes: ReadonlyMap<string, CanvasBox>,
  groupFrames: boolean,
  issueGroups: ReadonlyMap<string, string> | undefined,
): CanvasLabelView[] {
  const labels: CanvasLabelView[] = [];
  for (const group of groups) {
    const members = group.nodeIds
      .map((id) => boxes.get(id))
      .filter((box): box is CanvasBox => box !== undefined);
    const label = orchGroupLabelOf(group, members, { frame: groupFrames });
    if (label === null) continue;
    const issue = issueGroups?.get(group.id);
    labels.push(
      issue === undefined ? label : { ...label, tone: "danger", issue },
    );
  }
  return labels;
}

/**
 * 一次派生出画布所需的全部视图。未知 `kind` 走 `orchCardOf` 的降级路径，
 * 模板数据零改写（S2 / UI2）。
 */
export function viewOfTemplate(
  template: Pick<WorkflowTemplateDto, "spec" | "layout">,
  options: OrchViewOptions,
): OrchTemplateView {
  const { positions, filled } = resolvePositions(
    template.spec,
    template.layout,
  );

  const boxes = new Map<string, CanvasBox>();
  for (const node of template.spec.nodes) {
    boxes.set(node.id, boxOf(positions[node.id]));
  }

  const cards = template.spec.nodes.map((node: WorkflowNodeDto) => {
    const card = orchCardOf(node, options.overlay?.get(node.id) ?? null, {
      box: boxOf(positions[node.id]),
      t: options.t,
      nowMs: options.nowMs,
    });
    const issue = options.issues?.nodes.get(node.id);
    return issue === undefined
      ? card
      : { ...card, tone: "danger" as const, issue };
  });

  const edgeViews = edgeViewsOf(
    template.spec.edges,
    boxes,
    options.phases,
    options.t,
    options.issues?.edges,
  );
  const groupLabels = groupLabelsOf(
    template.spec.groups,
    boxes,
    options.groupFrames === true,
    options.issues?.groups,
  );

  return {
    cards,
    edges: edgeViews.edges,
    labels: [...edgeViews.labels, ...groupLabels],
    positions,
    filled,
  };
}
