import { describe, expect, it } from "vitest";
import { zhCN } from "@/i18n/locales/index.generated";
import type {
  WorkflowValidationIssueDto,
  WorkflowValidationIssueKindDto,
} from "@/types/protocol.contract";
import { ISSUE_KIND_KEYS, emptyIssueMarks, issueMarksOf } from "../issues";

function textAtPath(locale: object, path: string): string | undefined {
  let cursor: unknown = locale;
  for (const key of path.split(".")) {
    if (typeof cursor !== "object" || cursor === null) return undefined;
    cursor = (cursor as Record<string, unknown>)[key];
  }
  return typeof cursor === "string" ? cursor : undefined;
}

function issueOf(
  kind: WorkflowValidationIssueKindDto,
  at: { nodeId?: string; edgeId?: string; groupId?: string },
  message = "细节",
): WorkflowValidationIssueDto {
  return {
    kind,
    nodeId: at.nodeId ?? null,
    edgeId: at.edgeId ?? null,
    groupId: at.groupId ?? null,
    message,
  };
}

describe("ISSUE_KIND_KEYS", () => {
  it("covers the whole closed set with resolvable zh-CN keys", () => {
    const kinds = Object.keys(ISSUE_KIND_KEYS);
    expect(kinds).toHaveLength(10);
    for (const key of Object.values(ISSUE_KIND_KEYS)) {
      expect(textAtPath(zhCN, key)).toBeTypeOf("string");
    }
  });
});

describe("issueMarksOf", () => {
  it("returns an empty mark set for no issues", () => {
    const marks = issueMarksOf([]);
    expect(marks.count).toBe(0);
    expect(marks.entries).toHaveLength(0);
    expect(marks.nodes.size).toBe(0);
  });

  it("shares one frozen empty set across non-invalid states", () => {
    expect(emptyIssueMarks()).toBe(emptyIssueMarks());
  });

  it("maps node / edge / group locating fields to their own channels", () => {
    const marks = issueMarksOf([
      issueOf("missingRequiredParams", { nodeId: "n1" }, "缺 content"),
      issueOf("danglingEdge", { edgeId: "e1" }, "端点不存在"),
      issueOf("emptyGroup", { groupId: "g1" }, "空分组"),
    ]);
    expect(marks.nodes.get("n1")).toBe("缺 content");
    expect(marks.edges.get("e1")).toBe("端点不存在");
    expect(marks.groups.get("g1")).toBe("空分组");
    expect(marks.count).toBe(3);
  });

  it("keeps the first message per target but lists every issue", () => {
    const marks = issueMarksOf([
      issueOf("duplicateId", { nodeId: "n1" }, "第一条"),
      issueOf("unknownNodeKind", { nodeId: "n1" }, "第二条"),
    ]);
    expect(marks.nodes.get("n1")).toBe("第一条");
    expect(marks.entries).toHaveLength(2);
    expect(marks.entries.map((entry) => entry.key)).toEqual([
      "duplicateId:0",
      "unknownNodeKind:1",
    ]);
  });

  it("never marks member nodes for group-class issues", () => {
    const marks = issueMarksOf([
      issueOf("nodeInMultipleGroups", { nodeId: "n1" }, "属于两个分组"),
      issueOf(
        "groupReferencesUnknownNode",
        { nodeId: "ghost" },
        "引用缺失节点",
      ),
      issueOf("duplicateGroup", { groupId: "g1" }, "分组标题重复"),
    ]);
    expect(marks.nodes.size).toBe(0);
    expect(marks.groups.get("g1")).toBe("分组标题重复");
    expect(marks.entries.map((entry) => entry.target)).toEqual([
      "group",
      "group",
      "group",
    ]);
    expect(marks.entries.map((entry) => entry.targetId)).toEqual([
      null,
      null,
      "g1",
    ]);
  });

  it("keeps an issue with no locating field listable but unmarked", () => {
    const marks = issueMarksOf([issueOf("cycle", {}, "存在环")]);
    expect(marks.entries).toHaveLength(1);
    expect(marks.entries[0].target).toBe("none");
    expect(marks.entries[0].targetId).toBeNull();
    expect(marks.nodes.size + marks.edges.size + marks.groups.size).toBe(0);
  });

  it("pairs every entry with the i18n key of its kind", () => {
    const marks = issueMarksOf([
      issueOf("conditionKindMismatch", { edgeId: "e1" }),
      issueOf("duplicateId", { nodeId: "n1" }),
    ]);
    expect(marks.entries.map((entry) => entry.kindKey)).toEqual([
      ISSUE_KIND_KEYS.conditionKindMismatch,
      ISSUE_KIND_KEYS.duplicateId,
    ]);
  });
});
