import type {
  WorkflowLayoutDto,
  WorkflowSpecDto,
  WorkflowTemplateDto,
  WorkflowValidationIssueDto,
} from "@/types/protocol.contract";

/**
 * 模板草稿状态机（I69c §3.4）：草稿是前端内存态，不进 localStorage / IndexedDB，
 * 也不进任何 DTO。本文件是纯 reducer——无 I/O、无定时器、无自动保存；
 * 「重新拉取」与「换 key 重挂载」由调用方完成，reducer 只切状态。
 */
export type DraftStatus = "loading" | "clean" | "dirty" | "saving" | "invalid";

export interface TemplateDraft {
  readonly id: string;
  readonly name: string;
  readonly version: number;
  readonly spec: WorkflowSpecDto;
  readonly layout: WorkflowLayoutDto;
}

export interface DraftState {
  readonly status: DraftStatus;
  readonly draft: TemplateDraft | null;
  readonly baseline: TemplateDraft | null;
  readonly issues: readonly WorkflowValidationIssueDto[];
  readonly error: string | null;
}

export type DraftAction =
  | { type: "loaded"; template: WorkflowTemplateDto }
  | {
      type: "edit";
      patch: {
        name?: string;
        spec?: WorkflowSpecDto;
        layout?: WorkflowLayoutDto;
      };
    }
  | { type: "saveStart" }
  | { type: "saveOk"; template: WorkflowTemplateDto }
  | { type: "saveIssues"; issues: readonly WorkflowValidationIssueDto[] }
  | { type: "saveFail"; error: string }
  | { type: "discard" }
  | { type: "unload" };

export const EMPTY_DRAFT_STATE: DraftState = {
  status: "loading",
  draft: null,
  baseline: null,
  issues: [],
  error: null,
};

export function draftOf(template: WorkflowTemplateDto): TemplateDraft {
  return {
    id: template.id,
    name: template.name,
    version: template.version,
    spec: template.spec,
    layout: template.layout,
  };
}

/** `saving` 与 `loading` 期间编辑控件禁用；画布仍可平移缩放（§3.4）。 */
export function isEditingLocked(status: DraftStatus): boolean {
  return status === "loading" || status === "saving";
}

export function draftReducer(
  state: DraftState,
  action: DraftAction,
): DraftState {
  switch (action.type) {
    case "loaded": {
      const draft = draftOf(action.template);
      return {
        status: "clean",
        draft,
        baseline: draft,
        issues: [],
        error: null,
      };
    }
    case "edit": {
      if (state.draft === null || isEditingLocked(state.status)) return state;
      const next: TemplateDraft = {
        ...state.draft,
        name: action.patch.name ?? state.draft.name,
        spec: action.patch.spec ?? state.draft.spec,
        layout: action.patch.layout ?? state.draft.layout,
      };
      return {
        ...state,
        status: "dirty",
        draft: next,
        issues: [],
        error: null,
      };
    }
    case "saveStart": {
      if (state.status !== "dirty" && state.status !== "invalid") return state;
      return { ...state, status: "saving", error: null };
    }
    case "saveOk": {
      if (state.status !== "saving") return state;
      const draft = draftOf(action.template);
      return {
        status: "clean",
        draft,
        baseline: draft,
        issues: [],
        error: null,
      };
    }
    case "saveIssues": {
      if (state.status !== "saving") return state;
      return {
        ...state,
        status: "invalid",
        issues: action.issues,
        error: null,
      };
    }
    case "saveFail": {
      if (state.status !== "saving") return state;
      return { ...state, status: "dirty", error: action.error };
    }
    case "discard": {
      if (state.baseline === null) return state;
      return {
        status: "clean",
        draft: state.baseline,
        baseline: state.baseline,
        issues: [],
        error: null,
      };
    }
    case "unload": {
      // 当前模板被删除、或库内已无可打开模板：草稿回到首屏选择态（I90 §10 M11–M12）。
      return EMPTY_DRAFT_STATE;
    }
  }
}
