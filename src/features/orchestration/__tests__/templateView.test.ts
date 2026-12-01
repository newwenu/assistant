import { describe, expect, it } from "vitest";
import { zhCN } from "@/i18n/locales/index.generated";
import type { I18nPath } from "@/i18n";
import { CARD_METRICS } from "@/features/canvas/presets/metrics";
import type {
  WorkflowEdgeDto,
  WorkflowGroupDto,
  WorkflowLayoutDto,
  WorkflowNodeDto,
  WorkflowTemplateDto,
} from "@/types/protocol.contract";
import type { NodeRunOverlay } from "../types";
import { issueMarksOf } from "../issues";
import { resolvePositions, viewOfTemplate } from "../templateView";

function textAtPath(locale: object, path: string): string | undefined {
  let cursor: unknown = locale;
  for (const key of path.split(".")) {
    if (typeof cursor !== "object" || cursor === null) return undefined;
    cursor = (cursor as Record<string, unknown>)[key];
  }
  return typeof cursor === "string" ? cursor : undefined;
}

const t = (key: I18nPath): string => {
  const text = textAtPath(zhCN, key);
  if (text === undefined) throw new Error(`missing zh-CN key: ${key}`);
  return text;
};

const STEP_X = CARD_METRICS.cellW + CARD_METRICS.gap;

function nodeOf(
  id: string,
  kind: WorkflowNodeDto["kind"] = "turn",
): WorkflowNodeDto {
  return {
    id,
    kind,
    title: id,
    params: {
      content: `内容 ${id}`,
      modeId: null,
      providerId: null,
      modelId: null,
      toolOverride: null,
    },
    groupId: null,
  };
}

function edgeOf(
  id: string,
  from: string,
  to: string,
  condition: WorkflowEdgeDto["condition"] = "always",
): WorkflowEdgeDto {
  return { id, from, to, condition };
}

function templateOf(
  nodes: WorkflowNodeDto[],
  layout: WorkflowLayoutDto,
  edges: WorkflowEdgeDto[] = [],
  groups: WorkflowGroupDto[] = [],
): WorkflowTemplateDto {
  return {
    id: "tpl-1",
    name: "模板",
    version: 1,
    spec: { nodes, edges, groups },
    layout,
  };
}

describe("resolvePositions", () => {
  it("keeps stored positions and fills missing ones on a deterministic grid", () => {
    const spec = {
      nodes: [nodeOf("n1"), nodeOf("n2"), nodeOf("n3")],
      edges: [],
      groups: [],
    };
    const first = resolvePositions(spec, { positions: {} });
    expect(first.positions.n1).toEqual({ x: 0, y: 0 });
    expect(first.positions.n2).toEqual({ x: STEP_X, y: 0 });
    expect(first.positions.n3).toEqual({ x: 2 * STEP_X, y: 0 });
    expect(first.filled).toEqual(["n1", "n2", "n3"]);

    const second = resolvePositions(spec, { positions: {} });
    expect(second).toEqual(first);
  });

  it("avoids overlapping an existing box", () => {
    const spec = { nodes: [nodeOf("n1"), nodeOf("n2")], edges: [], groups: [] };
    const result = resolvePositions(spec, {
      positions: { n1: { x: 10, y: 10 } },
    });
    expect(result.positions.n1).toEqual({ x: 10, y: 10 });
    expect(result.positions.n2).toEqual({ x: STEP_X, y: 0 });
    expect(result.filled).toEqual(["n2"]);
  });

  it("takes the first free slot instead of appending after the last node", () => {
    const spec = { nodes: [nodeOf("n1"), nodeOf("n2")], edges: [], groups: [] };
    const result = resolvePositions(spec, {
      positions: { n1: { x: STEP_X, y: 0 } },
    });
    expect(result.positions.n2).toEqual({ x: 0, y: 0 });
  });
});

describe("viewOfTemplate", () => {
  it("derives one card per node and one edge per endpoint pair", () => {
    const template = templateOf(
      [nodeOf("n1"), nodeOf("n2", "hitl")],
      { positions: {} },
      [edgeOf("e1", "n1", "n2", "onSuccess")],
    );
    const view = viewOfTemplate(template, { t });
    expect(view.cards).toHaveLength(2);
    expect(view.edges).toHaveLength(1);
    expect(view.cards[0].box).toEqual({
      x: 0,
      y: 0,
      w: CARD_METRICS.cellW,
      h: CARD_METRICS.cellH,
    });
    expect(view.labels.map((label) => label.text)).toEqual([
      t("orch.edge.cond.onSuccess"),
    ]);
  });

  it("drops edges whose endpoints are missing instead of inventing boxes", () => {
    const template = templateOf([nodeOf("n1")], { positions: {} }, [
      edgeOf("e1", "n1", "ghost"),
    ]);
    const view = viewOfTemplate(template, { t });
    expect(view.edges).toHaveLength(0);
    expect(view.labels).toHaveLength(0);
  });

  it("does not mutate the template while deriving", () => {
    const template = templateOf(
      [nodeOf("n1", "unknown")],
      { positions: {} },
      [edgeOf("e1", "n1", "n1")],
      [{ id: "g1", title: "组", nodeIds: ["n1"] }],
    );
    const before = JSON.parse(JSON.stringify(template)) as unknown;
    viewOfTemplate(template, { t });
    expect(JSON.parse(JSON.stringify(template)) as unknown).toEqual(before);
  });

  it("applies the run overlay only to nodes that have one", () => {
    const overlay: NodeRunOverlay = {
      state: "running",
      reason: null,
      turnId: null,
      messageId: null,
      note: null,
      startedAt: 1_000,
    };
    const template = templateOf([nodeOf("n1"), nodeOf("n2")], {
      positions: {},
    });
    const view = viewOfTemplate(template, {
      t,
      overlay: new Map([["n1", overlay]]),
      nowMs: 2_000,
    });
    expect(view.cards[0].status).toBe(t("orch.node.state.running"));
    expect(view.cards[0].measure).toBe("1.0s");
    expect(view.cards[1].status).toBeUndefined();
    expect(view.cards[1].measure).toBeUndefined();
  });

  it("defaults edges to idle and honours explicit phases", () => {
    const template = templateOf(
      [nodeOf("n1"), nodeOf("n2")],
      { positions: {} },
      [edgeOf("e1", "n1", "n2")],
    );
    const idle = viewOfTemplate(template, { t });
    expect(idle.edges[0].phase).toBe("idle");
    const passed = viewOfTemplate(template, {
      t,
      phases: new Map([["e1", "passed"]]),
    });
    expect(passed.edges[0].phase).toBe("passed");
  });

  it("always emits the group title and only frames it on demand", () => {
    const template = templateOf(
      [nodeOf("n1"), nodeOf("n2")],
      { positions: {} },
      [],
      [{ id: "g1", title: "第一组", nodeIds: ["n1", "n2"] }],
    );
    const plain = viewOfTemplate(template, { t });
    expect(plain.labels).toHaveLength(1);
    expect(plain.labels[0].frame).toBeUndefined();
    expect(plain.labels[0].text).toBe("第一组");
    const framed = viewOfTemplate(template, { t, groupFrames: true });
    expect(framed.labels[0].frame).toBe(true);
  });

  it("reports filled ids so the editor can persist them", () => {
    const template = templateOf([nodeOf("n1"), nodeOf("n2")], {
      positions: { n1: { x: 0, y: 0 } },
    });
    const view = viewOfTemplate(template, { t });
    expect(view.filled).toEqual(["n2"]);
    expect(view.positions.n1).toEqual({ x: 0, y: 0 });
  });

  it("marks node, edge and group label from the issue marks", () => {
    const template = templateOf(
      [nodeOf("n1"), nodeOf("n2")],
      { positions: {} },
      [edgeOf("e1", "n1", "n2")],
      [{ id: "g1", title: "组", nodeIds: ["n1", "n2"] }],
    );
    const view = viewOfTemplate(template, {
      t,
      issues: issueMarksOf([
        {
          kind: "missingRequiredParams",
          nodeId: "n1",
          edgeId: null,
          groupId: null,
          message: "缺 content",
        },
        {
          kind: "danglingEdge",
          nodeId: null,
          edgeId: "e1",
          groupId: null,
          message: "端点不存在",
        },
        {
          kind: "emptyGroup",
          nodeId: null,
          edgeId: null,
          groupId: "g1",
          message: "空分组",
        },
      ]),
    });
    expect(view.cards[0].tone).toBe("danger");
    expect(view.cards[0].issue).toBe("缺 content");
    expect(view.cards[1].issue).toBeUndefined();
    expect(view.edges[0].issue).toBe("端点不存在");
    const groupLabel = view.labels.find((label) => label.id === "group-g1");
    expect(groupLabel?.tone).toBe("danger");
    expect(groupLabel?.issue).toBe("空分组");
  });

  it("leaves the view untouched when no issue marks are passed", () => {
    const template = templateOf([nodeOf("n1")], { positions: {} });
    const view = viewOfTemplate(template, { t });
    expect(view.cards[0].tone).toBe("default");
    expect(view.cards[0].issue).toBeUndefined();
  });
});
