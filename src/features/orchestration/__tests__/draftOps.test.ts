import { describe, expect, it } from "vitest";
import type {
  WorkflowEdgeDto,
  WorkflowGroupDto,
  WorkflowNodeDto,
  WorkflowTemplateDto,
} from "@/types/protocol.contract";
import type { CanvasEditResult } from "@/features/canvas/CanvasViewport";
import { CARD_METRICS } from "@/features/canvas/presets/metrics";
import { draftOf, type TemplateDraft } from "../draft";
import {
  allowedConditionsOf,
  applyEditResult,
  defaultConditionOf,
  freePositionOf,
  placeNode,
  setCondition,
  setGroup,
  setParams,
  setTitle,
} from "../draftOps";

function nodeOf(
  id: string,
  kind: WorkflowNodeDto["kind"] = "turn",
  groupId: string | null = null,
): WorkflowNodeDto {
  return {
    id,
    kind,
    title: "",
    params:
      kind === "turn"
        ? { content: "", modeId: null, providerId: null, modelId: null }
        : null,
    groupId,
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

function draftWith(
  nodes: WorkflowNodeDto[],
  edges: WorkflowEdgeDto[] = [],
  groups: WorkflowGroupDto[] = [],
): TemplateDraft {
  const template: WorkflowTemplateDto = {
    id: "tpl-1",
    name: "模板",
    version: 1,
    spec: { nodes, edges, groups },
    layout: { positions: {} },
  };
  return draftOf(template);
}

function emptyResult(patch: Partial<CanvasEditResult> = {}): CanvasEditResult {
  return {
    moved: [],
    removed: { nodes: [], edges: [] },
    addedEdges: [],
    rewired: [],
    ...patch,
  };
}

describe("条件闭集与默认值", () => {
  it("defaults to always for turn sources and onSuccess for hitl sources", () => {
    expect(defaultConditionOf("turn")).toBe("always");
    expect(defaultConditionOf("hitl")).toBe("onSuccess");
  });

  it("narrows the hitl source by dropping always, and keeps the rest open", () => {
    expect(allowedConditionsOf("turn")).toEqual([
      "always",
      "onSuccess",
      "onFailure",
    ]);
    expect(allowedConditionsOf("hitl")).toEqual(["onSuccess", "onFailure"]);
    expect(allowedConditionsOf("unknown")).toEqual([
      "always",
      "onSuccess",
      "onFailure",
    ]);
    expect(allowedConditionsOf(null)).toEqual([
      "always",
      "onSuccess",
      "onFailure",
    ]);
  });
});

describe("placeNode", () => {
  it("generates a template-unique id and centers the drop point", () => {
    const draft = draftWith([nodeOf("node-2"), nodeOf("node-5")]);
    const next = placeNode(draft, { kind: "turn", point: { x: 100, y: 200 } });
    expect(next.spec.nodes.map((node) => node.id)).toEqual([
      "node-2",
      "node-5",
      "node-6",
    ]);
    expect(next.layout.positions["node-6"]).toEqual({
      x: 100 - CARD_METRICS.cellW / 2,
      y: 200 - CARD_METRICS.cellH / 2,
    });
  });

  it("gives turn cards the four-field params and hitl cards none", () => {
    const draft = draftWith([]);
    const turn = placeNode(draft, { kind: "turn", point: { x: 0, y: 0 } });
    expect(turn.spec.nodes[0].params).toEqual({
      content: "",
      modeId: null,
      providerId: null,
      modelId: null,
    });
    const hitl = placeNode(draft, { kind: "hitl", point: { x: 0, y: 0 } });
    expect(hitl.spec.nodes[0].params).toBeNull();
  });

  it("ignores kinds outside the closed set", () => {
    const draft = draftWith([]);
    expect(placeNode(draft, { kind: "tool", point: { x: 0, y: 0 } })).toBe(
      draft,
    );
  });

  it("moves the second card beside the first instead of stacking", () => {
    const draft = draftWith([]);
    const first = placeNode(draft, { kind: "turn", point: { x: 0, y: 0 } });
    const second = placeNode(first, { kind: "turn", point: { x: 0, y: 0 } });
    const firstPosition = first.layout.positions["node-1"];
    const secondPosition = second.layout.positions["node-2"];
    expect(secondPosition.x).toBe(
      firstPosition.x + CARD_METRICS.cellW + CARD_METRICS.gap,
    );
    expect(secondPosition.y).toBe(firstPosition.y);
  });

  it("places six cards at one point without any overlap", () => {
    let draft = draftWith([]);
    for (let index = 0; index < 6; index += 1) {
      draft = placeNode(draft, { kind: "turn", point: { x: 0, y: 0 } });
    }
    const boxes = Object.values(draft.layout.positions).map((position) => ({
      x: position.x,
      y: position.y,
      w: CARD_METRICS.cellW,
      h: CARD_METRICS.cellH,
    }));
    expect(boxes).toHaveLength(6);
    for (let i = 0; i < boxes.length; i += 1) {
      for (let j = i + 1; j < boxes.length; j += 1) {
        const a = boxes[i];
        const b = boxes[j];
        const apart =
          a.x + a.w <= b.x ||
          b.x + b.w <= a.x ||
          a.y + a.h <= b.y ||
          b.y + b.h <= a.y;
        expect(apart, `cards ${i} and ${j} overlap`).toBe(true);
      }
    }
  });
});

describe("freePositionOf", () => {
  const stepX = CARD_METRICS.cellW + CARD_METRICS.gap;
  const stepY = CARD_METRICS.cellH + CARD_METRICS.gap;

  function rectAt(x: number, y: number) {
    return { x, y, w: CARD_METRICS.cellW, h: CARD_METRICS.cellH };
  }

  /** 以落点为原点铺满半径 `radius` 内的全部网格位。 */
  function filledRing(radius: number) {
    const rects = [];
    for (let dx = -radius; dx <= radius; dx += 1) {
      for (let dy = -radius; dy <= radius; dy += 1) {
        rects.push(rectAt(dx * stepX, dy * stepY));
      }
    }
    return rects;
  }

  it("keeps the drop point when it is free", () => {
    expect(freePositionOf({ x: 10, y: 20 }, [])).toEqual({ x: 10, y: 20 });
  });

  it("grows to the right before the next ring", () => {
    expect(freePositionOf({ x: 0, y: 0 }, [rectAt(0, 0)])).toEqual({
      x: stepX,
      y: 0,
    });
  });

  it("stays within three grid steps of the drop point", () => {
    const taken = filledRing(2);
    expect(freePositionOf({ x: 0, y: 0 }, taken)).toEqual({
      x: 3 * stepX,
      y: 0,
    });
  });

  it("stops at the drop point once the 7×7 ring is exhausted", () => {
    const taken = filledRing(3);
    expect(freePositionOf({ x: 0, y: 0 }, taken)).toEqual({ x: 0, y: 0 });
  });

  it("is deterministic for the same input", () => {
    const taken = [rectAt(0, 0), rectAt(stepX, 0)];
    const first = freePositionOf({ x: 0, y: 0 }, taken);
    expect(freePositionOf({ x: 0, y: 0 }, taken)).toEqual(first);
  });
});

describe("applyEditResult", () => {
  it("merges moves into layout positions only", () => {
    const draft = draftWith([nodeOf("n1"), nodeOf("n2")]);
    const next = applyEditResult(
      draft,
      emptyResult({ moved: [{ id: "n1", x: 12, y: 34 }] }),
    );
    expect(next.layout.positions).toEqual({ n1: { x: 12, y: 34 } });
    expect(next.spec.nodes).toEqual(draft.spec.nodes);
  });

  it("ignores moves of unknown nodes", () => {
    const draft = draftWith([nodeOf("n1")]);
    const next = applyEditResult(
      draft,
      emptyResult({ moved: [{ id: "ghost", x: 1, y: 2 }] }),
    );
    expect(next.layout.positions).toEqual({});
  });

  it("cascades node removal to its edges and group membership", () => {
    const draft = draftWith(
      [nodeOf("n1", "turn", "g1"), nodeOf("n2", "turn", "g1"), nodeOf("n3")],
      [edgeOf("e1", "n1", "n2"), edgeOf("e2", "n2", "n3")],
      [{ id: "g1", title: "组", nodeIds: ["n1", "n2"] }],
    );
    const next = applyEditResult(
      draft,
      emptyResult({ removed: { nodes: ["n2"], edges: [] } }),
    );
    expect(next.spec.nodes.map((node) => node.id)).toEqual(["n1", "n3"]);
    expect(next.spec.edges).toEqual([]);
    expect(next.spec.groups).toEqual([
      { id: "g1", title: "组", nodeIds: ["n1"] },
    ]);
    expect(next.layout.positions).toEqual({});
  });

  it("removes only the edge when an edge is deleted", () => {
    const draft = draftWith(
      [nodeOf("n1"), nodeOf("n2")],
      [edgeOf("e1", "n1", "n2"), edgeOf("e2", "n2", "n1")],
    );
    const next = applyEditResult(
      draft,
      emptyResult({ removed: { nodes: [], edges: ["e1"] } }),
    );
    expect(next.spec.nodes).toHaveLength(2);
    expect(next.spec.edges.map((edge) => edge.id)).toEqual(["e2"]);
  });

  it("adds edges with the source-kind default condition", () => {
    const draft = draftWith([nodeOf("n1", "turn"), nodeOf("n2", "hitl")]);
    const next = applyEditResult(
      draft,
      emptyResult({
        addedEdges: [
          { id: "e-turn", from: "n1", to: "n2" },
          { id: "e-hitl", from: "n2", to: "n1" },
        ],
      }),
    );
    expect(next.spec.edges).toEqual([
      { id: "e-turn", from: "n1", to: "n2", condition: "always" },
      { id: "e-hitl", from: "n2", to: "n1", condition: "onSuccess" },
    ]);
  });

  it("drops added edges with missing endpoints or self loops", () => {
    const draft = draftWith([nodeOf("n1")]);
    const next = applyEditResult(
      draft,
      emptyResult({
        addedEdges: [
          { id: "e-ghost", from: "n1", to: "ghost" },
          { id: "e-self", from: "n1", to: "n1" },
        ],
      }),
    );
    expect(next.spec.edges).toEqual([]);
  });

  it("rewires endpoints while keeping the condition", () => {
    const draft = draftWith(
      [nodeOf("n1"), nodeOf("n2", "hitl")],
      [edgeOf("e1", "n1", "n1", "always")],
    );
    const next = applyEditResult(
      draft,
      emptyResult({ rewired: [{ id: "e1", from: "n1", to: "n2" }] }),
    );
    expect(next.spec.edges[0]).toEqual({
      id: "e1",
      from: "n1",
      to: "n2",
      condition: "always",
    });
  });

  it("ignores rewires of unknown edges", () => {
    const draft = draftWith([nodeOf("n1")], []);
    const next = applyEditResult(
      draft,
      emptyResult({ rewired: [{ id: "ghost", from: "n1", to: "n1" }] }),
    );
    expect(next.spec.edges).toEqual([]);
  });

  it("keeps the last report for a repeated id", () => {
    const draft = draftWith([nodeOf("n1"), nodeOf("n2")]);
    const next = applyEditResult(
      draft,
      emptyResult({
        addedEdges: [
          { id: "e1", from: "n1", to: "n2" },
          { id: "e1", from: "n2", to: "n1" },
        ],
      }),
    );
    expect(next.spec.edges).toHaveLength(1);
    expect(next.spec.edges[0]).toMatchObject({ from: "n2", to: "n1" });
  });

  it("leaves the draft untouched for an empty result", () => {
    const draft = draftWith([nodeOf("n1")], [edgeOf("e1", "n1", "n1")]);
    const next = applyEditResult(draft, emptyResult());
    expect(next.spec.edges).toEqual(draft.spec.edges);
    expect(next.layout.positions).toEqual({});
  });
});

describe("setParams", () => {
  it("merges only the given fields", () => {
    const draft = draftWith([nodeOf("n1")]);
    const next = setParams(draft, "n1", { content: "总结" });
    expect(next.spec.nodes[0].params).toEqual({
      content: "总结",
      modeId: null,
      providerId: null,
      modelId: null,
    });
  });

  it("treats an explicit null as clearing the field", () => {
    const draft = draftWith([
      {
        ...nodeOf("n1"),
        params: {
          content: "c",
          modeId: "m1",
          providerId: "p1",
          modelId: "mo1",
        },
      },
    ]);
    const next = setParams(draft, "n1", { modeId: null });
    expect(next.spec.nodes[0].params?.modeId).toBeNull();
    expect(next.spec.nodes[0].params?.providerId).toBe("p1");
  });

  it("does not touch hitl cards or unknown nodes", () => {
    const draft = draftWith([nodeOf("n1", "hitl")]);
    expect(setParams(draft, "n1", { content: "x" })).toBe(draft);
    expect(setParams(draft, "ghost", { content: "x" })).toBe(draft);
  });
});

describe("setTitle", () => {
  it("accepts an empty title without writing a default back", () => {
    const draft = draftWith([{ ...nodeOf("n1"), title: "研究" }]);
    const next = setTitle(draft, "n1", "");
    expect(next.spec.nodes[0].title).toBe("");
  });

  it("is a no-op when the title does not change", () => {
    const draft = draftWith([{ ...nodeOf("n1"), title: "研究" }]);
    expect(setTitle(draft, "n1", "研究")).toBe(draft);
  });
});

describe("setCondition", () => {
  it("rejects always on a hitl source", () => {
    const draft = draftWith(
      [nodeOf("n1", "hitl"), nodeOf("n2")],
      [edgeOf("e1", "n1", "n2", "onSuccess")],
    );
    expect(setCondition(draft, "e1", "always")).toBe(draft);
  });

  it("allows the narrowed values and keeps turn sources fully open", () => {
    const draft = draftWith(
      [nodeOf("n1", "hitl"), nodeOf("n2"), nodeOf("n3")],
      [edgeOf("e1", "n1", "n2", "onSuccess"), edgeOf("e2", "n2", "n3")],
    );
    const next = setCondition(draft, "e1", "onFailure");
    expect(next.spec.edges[0].condition).toBe("onFailure");
    const turnNext = setCondition(draft, "e2", "onFailure");
    expect(turnNext.spec.edges[1].condition).toBe("onFailure");
  });

  it("ignores unknown edges and unchanged conditions", () => {
    const draft = draftWith(
      [nodeOf("n1"), nodeOf("n2")],
      [edgeOf("e1", "n1", "n2", "always")],
    );
    expect(setCondition(draft, "ghost", "onFailure")).toBe(draft);
    expect(setCondition(draft, "e1", "always")).toBe(draft);
  });
});

describe("setGroup", () => {
  it("moves a node into a group and drops the old membership", () => {
    const draft = draftWith(
      [nodeOf("n1", "turn", "g1")],
      [],
      [
        { id: "g1", title: "组一", nodeIds: ["n1"] },
        { id: "g2", title: "组二", nodeIds: [] },
      ],
    );
    const next = setGroup(draft, "n1", "g2");
    expect(next.spec.nodes[0].groupId).toBe("g2");
    expect(next.spec.groups).toEqual([
      { id: "g1", title: "组一", nodeIds: [] },
      { id: "g2", title: "组二", nodeIds: ["n1"] },
    ]);
  });

  it("removes membership when the group is cleared", () => {
    const draft = draftWith(
      [nodeOf("n1", "turn", "g1")],
      [],
      [{ id: "g1", title: "组一", nodeIds: ["n1"] }],
    );
    const next = setGroup(draft, "n1", null);
    expect(next.spec.nodes[0].groupId).toBeNull();
    expect(next.spec.groups[0].nodeIds).toEqual([]);
  });

  it("ignores unknown nodes and unknown target groups", () => {
    const draft = draftWith(
      [nodeOf("n1", "turn", "g1")],
      [],
      [{ id: "g1", title: "组一", nodeIds: ["n1"] }],
    );
    expect(setGroup(draft, "ghost", "g1")).toBe(draft);
    expect(setGroup(draft, "n1", "ghost")).toBe(draft);
  });
});
