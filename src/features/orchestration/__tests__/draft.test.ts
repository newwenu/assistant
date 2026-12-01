import { describe, expect, it } from "vitest";
import type { WorkflowTemplateDto } from "@/types/protocol.contract";
import {
  EMPTY_DRAFT_STATE,
  draftReducer,
  isEditingLocked,
  type DraftState,
} from "../draft";

function templateOf(name = "模板"): WorkflowTemplateDto {
  return {
    id: "tpl-1",
    name,
    version: 1,
    spec: {
      nodes: [
        {
          id: "n1",
          kind: "turn",
          title: "研究",
          params: {
            content: "总结",
            modeId: null,
            providerId: null,
            modelId: null,
            toolOverride: null,
          },
          groupId: null,
        },
      ],
      edges: [],
      groups: [],
    },
    layout: { positions: { n1: { x: 0, y: 0 } } },
  };
}

function cleanState(): DraftState {
  return draftReducer(EMPTY_DRAFT_STATE, {
    type: "loaded",
    template: templateOf(),
  });
}

describe("draftReducer", () => {
  it("starts in loading with no draft", () => {
    expect(EMPTY_DRAFT_STATE.status).toBe("loading");
    expect(EMPTY_DRAFT_STATE.draft).toBeNull();
    expect(isEditingLocked(EMPTY_DRAFT_STATE.status)).toBe(true);
  });

  it("moves loading to clean on a fetched template", () => {
    const state = cleanState();
    expect(state.status).toBe("clean");
    expect(state.draft?.name).toBe("模板");
    expect(state.baseline?.name).toBe("模板");
    expect(isEditingLocked(state.status)).toBe(false);
  });

  it("marks dirty on any edit without pre-validating", () => {
    const state = draftReducer(cleanState(), {
      type: "edit",
      patch: { name: "新名字" },
    });
    expect(state.status).toBe("dirty");
    expect(state.draft?.name).toBe("新名字");
    expect(state.baseline?.name).toBe("模板");
  });

  it("rejects edits while saving", () => {
    const saving = draftReducer(
      draftReducer(cleanState(), { type: "edit", patch: { name: "x" } }),
      { type: "saveStart" },
    );
    expect(saving.status).toBe("saving");
    expect(isEditingLocked(saving.status)).toBe(true);
    const edited = draftReducer(saving, {
      type: "edit",
      patch: { name: "y" },
    });
    expect(edited).toBe(saving);
  });

  it("does not enter saving from clean", () => {
    const state = draftReducer(cleanState(), { type: "saveStart" });
    expect(state.status).toBe("clean");
  });

  it("clears old issues when the user edits an invalid draft", () => {
    const invalid = draftReducer(
      draftReducer(cleanState(), { type: "edit", patch: { name: "x" } }),
      {
        type: "saveStart",
      },
    );
    const withIssues = draftReducer(invalid, {
      type: "saveIssues",
      issues: [
        {
          kind: "duplicateId",
          nodeId: "n1",
          edgeId: null,
          groupId: null,
          message: "重复 id",
        },
      ],
    });
    expect(withIssues.status).toBe("invalid");
    expect(withIssues.issues).toHaveLength(1);
    expect(withIssues.draft?.name).toBe("x");

    const edited = draftReducer(withIssues, {
      type: "edit",
      patch: { name: "y" },
    });
    expect(edited.status).toBe("dirty");
    expect(edited.issues).toHaveLength(0);
  });

  it("moves saving to clean and rebases on a successful save", () => {
    const state = draftReducer(
      draftReducer(cleanState(), { type: "edit", patch: { name: "x" } }),
      { type: "saveStart" },
    );
    const saved = draftReducer(state, {
      type: "saveOk",
      template: templateOf("x"),
    });
    expect(saved.status).toBe("clean");
    expect(saved.draft?.name).toBe("x");
    expect(saved.baseline?.name).toBe("x");
    expect(saved.issues).toHaveLength(0);
  });

  it("keeps the draft when a non-validation failure returns to dirty", () => {
    const saving = draftReducer(
      draftReducer(cleanState(), { type: "edit", patch: { name: "x" } }),
      { type: "saveStart" },
    );
    const failed = draftReducer(saving, {
      type: "saveFail",
      error: "StorageFailure",
    });
    expect(failed.status).toBe("dirty");
    expect(failed.draft?.name).toBe("x");
    expect(failed.error).toBe("StorageFailure");
  });

  it("discards back to the baseline", () => {
    const dirty = draftReducer(cleanState(), {
      type: "edit",
      patch: { name: "x" },
    });
    const discarded = draftReducer(dirty, { type: "discard" });
    expect(discarded.status).toBe("clean");
    expect(discarded.draft?.name).toBe("模板");
    expect(discarded.issues).toHaveLength(0);
  });

  it("ignores discard without a baseline", () => {
    expect(draftReducer(EMPTY_DRAFT_STATE, { type: "discard" })).toBe(
      EMPTY_DRAFT_STATE,
    );
  });

  it("allows a retry from invalid by going back through saving", () => {
    const invalid = draftReducer(
      draftReducer(cleanState(), { type: "edit", patch: { name: "x" } }),
      { type: "saveStart" },
    );
    const withIssues = draftReducer(invalid, {
      type: "saveIssues",
      issues: [
        {
          kind: "emptyGroup",
          nodeId: null,
          edgeId: null,
          groupId: "g1",
          message: "空分组",
        },
      ],
    });
    const saving = draftReducer(withIssues, { type: "saveStart" });
    expect(saving.status).toBe("saving");
    expect(saving.issues).toHaveLength(1);
    expect(saving.draft?.name).toBe("x");
  });

  it("ignores save results outside the saving state", () => {
    const clean = cleanState();
    expect(
      draftReducer(clean, { type: "saveOk", template: templateOf("x") }),
    ).toBe(clean);
    expect(
      draftReducer(clean, {
        type: "saveIssues",
        issues: [
          {
            kind: "cycle",
            nodeId: null,
            edgeId: "e1",
            groupId: null,
            message: "存在环",
          },
        ],
      }),
    ).toBe(clean);
    expect(draftReducer(clean, { type: "saveFail", error: "x" })).toBe(clean);
  });

  it("clears the failure message when a new save starts", () => {
    const saving = draftReducer(
      draftReducer(cleanState(), { type: "edit", patch: { name: "x" } }),
      { type: "saveStart" },
    );
    const failed = draftReducer(saving, {
      type: "saveFail",
      error: "StorageFailure",
    });
    const retried = draftReducer(failed, { type: "saveStart" });
    expect(retried.status).toBe("saving");
    expect(retried.error).toBeNull();
  });

  it("clears issues when an invalid draft is discarded to the baseline", () => {
    const withIssues = draftReducer(
      draftReducer(
        draftReducer(cleanState(), { type: "edit", patch: { name: "x" } }),
        { type: "saveStart" },
      ),
      {
        type: "saveIssues",
        issues: [
          {
            kind: "duplicateId",
            nodeId: "n1",
            edgeId: null,
            groupId: null,
            message: "重复 id",
          },
        ],
      },
    );
    const discarded = draftReducer(withIssues, { type: "discard" });
    expect(discarded.status).toBe("clean");
    expect(discarded.draft?.name).toBe("模板");
    expect(discarded.issues).toHaveLength(0);
  });
});
