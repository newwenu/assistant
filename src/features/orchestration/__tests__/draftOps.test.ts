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
  clearOverrideTools,
  DEFAULT_APPROVAL_LEVEL,
  defaultConditionOf,
  inferredTierOf,
  placeNode,
  setCondition,
  setGroup,
  setParams,
  setTitle,
  withOverrideLevel,
  withOverrideTools,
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
        ? {
            content: "",
            modeId: null,
            providerId: null,
            modelId: null,
            toolOverride: null,
          }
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

  it("gives turn cards the five-field params and hitl cards none", () => {
    const draft = draftWith([]);
    const turn = placeNode(draft, { kind: "turn", point: { x: 0, y: 0 } });
    expect(turn.spec.nodes[0].params).toEqual({
      content: "",
      modeId: null,
      providerId: null,
      modelId: null,
      toolOverride: null,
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

  it("places the second card at the same point, no avoidance", () => {
    const draft = draftWith([]);
    const first = placeNode(draft, { kind: "turn", point: { x: 0, y: 0 } });
    const second = placeNode(first, { kind: "turn", point: { x: 0, y: 0 } });
    expect(second.layout.positions["node-2"]).toEqual(
      second.layout.positions["node-1"],
    );
  });

  it("keeps the drop point even when a card is already there", () => {
    const draft = draftWith([]);
    const first = placeNode(draft, {
      kind: "turn",
      point: { x: 400, y: 300 },
    });
    const second = placeNode(first, {
      kind: "hitl",
      point: { x: 400, y: 300 },
    });
    const firstPosition = first.layout.positions["node-1"];
    const secondPosition = second.layout.positions["node-2"];
    expect(secondPosition).toEqual(firstPosition);
    expect(secondPosition).toEqual({
      x: 400 - CARD_METRICS.cellW / 2,
      y: 300 - CARD_METRICS.cellH / 2,
    });
  });

  it("stacks click placements with a fixed diagonal offset", () => {
    const draft = draftWith([]);
    const point = { x: 0, y: 0 };
    const baseX = point.x - CARD_METRICS.cellW / 2;
    const baseY = point.y - CARD_METRICS.cellH / 2;
    const first = placeNode(draft, { kind: "turn", point, source: "click" });
    const second = placeNode(first, { kind: "turn", point, source: "click" });
    const third = placeNode(second, { kind: "turn", point, source: "click" });
    expect(first.layout.positions["node-1"]).toEqual({ x: baseX, y: baseY });
    expect(second.layout.positions["node-2"]).toEqual({
      x: baseX + 24,
      y: baseY + 24,
    });
    expect(third.layout.positions["node-3"]).toEqual({
      x: baseX + 48,
      y: baseY + 48,
    });
  });

  it("does not stagger click placements at a free point", () => {
    const draft = draftWith([]);
    const first = placeNode(draft, {
      kind: "turn",
      point: { x: 0, y: 0 },
      source: "click",
    });
    const second = placeNode(first, {
      kind: "turn",
      point: { x: 2000, y: 2000 },
      source: "click",
    });
    expect(second.layout.positions["node-2"]).toEqual({
      x: 2000 - CARD_METRICS.cellW / 2,
      y: 2000 - CARD_METRICS.cellH / 2,
    });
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
      toolOverride: null,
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
          toolOverride: null,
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

describe("节点工具覆盖（I90 §8 U2–U5 / A8）", () => {
  it("keeps the inherit state as null when untouched", () => {
    const draft = draftWith([nodeOf("n1")]);
    const next = setParams(draft, "n1", { content: "总结" });
    expect(next.spec.nodes[0].params?.toolOverride).toBeNull();
  });

  it("writes back null when the whole override returns to inherit", () => {
    const draft = draftWith([
      {
        ...nodeOf("n1"),
        params: {
          content: "c",
          modeId: null,
          providerId: null,
          modelId: null,
          toolOverride: { approvalLevel: "all_os_tools" },
        },
      },
    ]);
    const next = setParams(draft, "n1", {
      toolOverride: withOverrideLevel(
        { approvalLevel: "all_os_tools" },
        DEFAULT_APPROVAL_LEVEL,
      ),
    });
    expect(next.spec.nodes[0].params?.toolOverride).toBeNull();
  });

  it("keeps only the checked tools and treats an empty list as no tools", () => {
    const narrowed = withOverrideTools(null, ["read_file", "write_file"]);
    expect(narrowed).toEqual({
      maxToolTier: null,
      approvalLevel: null,
      enabledTools: ["read_file", "write_file"],
    });

    expect(withOverrideTools(narrowed, [])).toEqual({
      maxToolTier: null,
      approvalLevel: null,
      enabledTools: [],
    });

    const draft = draftWith([nodeOf("n1")]);
    const next = setParams(draft, "n1", { toolOverride: narrowed });
    expect(next.spec.nodes[0].params?.toolOverride?.enabledTools).toEqual([
      "read_file",
      "write_file",
    ]);
  });

  it("keeps an explicit list even when every candidate is checked", () => {
    expect(withOverrideTools(null, ["search", "read_file"])).toEqual({
      maxToolTier: null,
      approvalLevel: null,
      enabledTools: ["search", "read_file"],
    });
  });

  it("clears the whitelist dimension alone when following the conversation again", () => {
    const base = withOverrideTools(withOverrideLevel(null, "all_os_tools"), [
      "read_file",
    ]);
    expect(clearOverrideTools(base)).toEqual({
      maxToolTier: null,
      approvalLevel: "all_os_tools",
      enabledTools: null,
    });
    expect(clearOverrideTools(withOverrideTools(null, []))).toBeNull();
  });

  it("keeps the other dimensions when one dimension changes", () => {
    const base = withOverrideTools(null, ["read_file"]);
    const next = withOverrideLevel(base, "all_os_tools");
    expect(next).toEqual({
      maxToolTier: null,
      approvalLevel: "all_os_tools",
      enabledTools: ["read_file"],
    });
    expect(withOverrideTools(next, [])?.approvalLevel).toBe("all_os_tools");
  });

  it("infers the tier ceiling from the selected tools", () => {
    const tools = [
      { id: "read", tier: "sandbox" },
      { id: "run", tier: "os" },
      { id: "fetch", tier: "external" },
    ] as const;
    expect(inferredTierOf(null, tools)).toBeNull();
    expect(inferredTierOf([], tools)).toBeNull();
    expect(inferredTierOf(["read"], tools)).toBe("sandbox");
    expect(inferredTierOf(["read", "run"], tools)).toBe("os");
    expect(inferredTierOf(["read", "fetch", "gone"], tools)).toBe("external");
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
