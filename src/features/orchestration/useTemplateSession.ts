import { App } from "antd";
import {
  useCallback,
  useEffect,
  useReducer,
  useRef,
  useState,
  type Dispatch,
} from "react";
import { useTranslation } from "react-i18next";
import type { WorkflowTemplateSummaryDto } from "@/types/protocol.contract";
import { orchestrationService } from "./orchestration.service";
import {
  EMPTY_DRAFT_STATE,
  draftReducer,
  type DraftAction,
  type DraftState,
} from "./draft";

/** 命令错误只取 `message`（后端已本地化）；非对象错误退回字符串形式。 */
export function errorMessageOf(error: unknown): string {
  if (typeof error === "object" && error !== null) {
    const message = (error as { message?: unknown }).message;
    if (typeof message === "string" && message !== "") return message;
  }
  return String(error);
}

/** 新模板的空 spec / layout（§3.7）：每次新建都现造一份，避免共享可变数组。 */
function emptyTemplateOf(id: string, name: string) {
  return {
    id,
    name,
    spec: { nodes: [], edges: [], groups: [] },
    layout: { positions: {} },
  };
}

export interface TemplateSessionOptions {
  /** 模板装载 / 新建成功后重置画布选中与视口（页面注入，会话不碰画布状态）。 */
  onTemplateLoaded: () => void;
  /** 保存成功后撤销选中；不换画布 key，与装载路径区分开。 */
  onTemplateSaved: () => void;
}

/** 模板会话（§15 K4）：列表、装载、切换、新建、保存与草稿状态；不碰 run / 画布 / dock。 */
export interface TemplateSession {
  state: DraftState;
  dispatch: Dispatch<DraftAction>;
  templates: WorkflowTemplateSummaryDto[] | null;
  /** 库内有不兼容行且无一张可打开：页面据此进入「无可打开模板」态（§10 M12）。 */
  noCompatible: boolean;
  pageError: string | null;
  loadTemplate: (id: string) => Promise<void>;
  refreshTemplates: () => Promise<void>;
  createTemplate: () => Promise<void>;
  switchTemplate: (nextId: string) => void;
  discardChanges: () => void;
  saveDraft: () => Promise<boolean>;
  /** 删除模板（§10 M11）：成功回 `null`，失败回错误文案；删的是当前模板则草稿回到首屏选择态。 */
  deleteTemplate: (id: string) => Promise<string | null>;
}

/**
 * 模板会话状态与命令的唯一落点：草稿状态机、摘要表、首屏装载、保存 / 丢弃 / 切换。
 * 画布与选中由页面持有，这里只经注入回调通知「草稿已被替换」。
 */
export function useTemplateSession({
  onTemplateLoaded,
  onTemplateSaved,
}: TemplateSessionOptions): TemplateSession {
  const { t } = useTranslation();
  const { modal } = App.useApp();
  const [state, dispatch] = useReducer(draftReducer, EMPTY_DRAFT_STATE);
  const [templates, setTemplates] = useState<
    WorkflowTemplateSummaryDto[] | null
  >(null);
  const [pageError, setPageError] = useState<string | null>(null);
  const aliveRef = useRef(true);

  useEffect(() => {
    aliveRef.current = true;
    return () => {
      aliveRef.current = false;
    };
  }, []);

  const loadTemplate = useCallback(
    async (id: string) => {
      try {
        const template = await orchestrationService.getTemplate(id);
        if (!aliveRef.current) return;
        dispatch({ type: "loaded", template });
        onTemplateLoaded();
        setPageError(null);
      } catch (error) {
        // 版本不等（D22）等读取失败一律停在 loading，不进入 clean。
        if (aliveRef.current) {
          setPageError(
            `${t("orch.page.loadFailed")}: ${errorMessageOf(error)}`,
          );
        }
      }
    },
    [onTemplateLoaded, t],
  );

  const refreshTemplates = useCallback(async () => {
    try {
      const list = await orchestrationService.listTemplates();
      if (aliveRef.current) setTemplates(list);
    } catch {
      // 摘要表刷新失败不改草稿状态：保存结果已由 save 响应确认。
    }
  }, []);

  useEffect(() => {
    let cancelled = false;
    void (async () => {
      try {
        const list = await orchestrationService.listTemplates();
        if (cancelled || !aliveRef.current) return;
        setTemplates(list);
      } catch (error) {
        if (!cancelled && aliveRef.current) {
          setPageError(
            `${t("orch.page.loadFailed")}: ${errorMessageOf(error)}`,
          );
        }
      }
    })();
    return () => {
      cancelled = true;
    };
  }, [t]);

  /**
   * 首屏选择（§10 M12）：草稿为空时打开第一张 `compatible` 模板。
   * 删除当前模板后同样回到本态（`unload` 把草稿清空，这里再挑一张可打开的）。
   * 无可打开行时不装载，由页面据 `noCompatible` 进入处置态。
   */
  useEffect(() => {
    if (templates === null || state.draft !== null) return;
    const first = templates.find((row) => row.compatible);
    if (first !== undefined) void loadTemplate(first.id);
  }, [loadTemplate, state.draft, templates]);

  const createTemplate = useCallback(async () => {
    const input = emptyTemplateOf(
      `tpl-${crypto.randomUUID()}`,
      t("orch.template.defaultName"),
    );
    try {
      const result = await orchestrationService.saveTemplate(input);
      if (!aliveRef.current) return;
      if (result.template === null) {
        setPageError(t("orch.toolbar.saveFailed"));
        return;
      }
      dispatch({ type: "loaded", template: result.template });
      onTemplateLoaded();
      setPageError(null);
      await refreshTemplates();
    } catch (error) {
      if (aliveRef.current) {
        setPageError(
          `${t("orch.toolbar.saveFailed")}: ${errorMessageOf(error)}`,
        );
      }
    }
  }, [onTemplateLoaded, refreshTemplates, t]);

  const saveDraft = useCallback(async (): Promise<boolean> => {
    const draft = state.draft;
    if (draft === null) return false;
    if (state.status !== "dirty" && state.status !== "invalid") return false;
    dispatch({ type: "saveStart" });
    try {
      const result = await orchestrationService.saveTemplate({
        id: draft.id,
        name: draft.name,
        spec: draft.spec,
        layout: draft.layout,
      });
      if (!aliveRef.current) return false;
      if (result.issues.length > 0) {
        // 校验不通过：草稿原样保留，一次标全部 issues，停在 invalid。
        dispatch({ type: "saveIssues", issues: result.issues });
        return false;
      }
      if (result.template === null) {
        dispatch({ type: "saveFail", error: t("orch.toolbar.saveFailed") });
        return false;
      }
      dispatch({ type: "saveOk", template: result.template });
      onTemplateSaved();
      await refreshTemplates();
      return true;
    } catch (error) {
      // 非校验类失败（含版本不等 D22）：回 dirty 并提示，绝不静默进 clean。
      if (aliveRef.current) {
        dispatch({ type: "saveFail", error: errorMessageOf(error) });
      }
      return false;
    }
  }, [onTemplateSaved, refreshTemplates, state.draft, state.status, t]);

  const discardChanges = useCallback(() => {
    const draft = state.draft;
    if (draft === null) return;
    modal.confirm({
      title: t("orch.toolbar.discardConfirm"),
      okText: t("orch.toolbar.discardOk"),
      cancelText: t("orch.toolbar.discardCancel"),
      // 丢弃即重新拉取（§3.4）：草稿、issues 与画布位置一并回到已存版本。
      onOk: () => void loadTemplate(draft.id),
    });
  }, [loadTemplate, modal, state.draft, t]);

  const switchTemplate = useCallback(
    (nextId: string) => {
      if (nextId === state.draft?.id) return;
      if (state.status === "dirty" || state.status === "invalid") {
        modal.confirm({
          title: t("orch.toolbar.discardConfirm"),
          okText: t("orch.toolbar.discardOk"),
          cancelText: t("orch.toolbar.discardCancel"),
          onOk: () => loadTemplate(nextId),
        });
        return;
      }
      void loadTemplate(nextId);
    },
    [loadTemplate, modal, state.draft?.id, state.status, t],
  );

  /**
   * 删除（§10 M11）：硬删后重跑 `listTemplates()`；删的是当前模板即 `unload`，
   * 由首屏选择重新挑一张可打开的模板。失败只回错误文案，列表与草稿都不动。
   */
  const deleteTemplate = useCallback(
    async (id: string): Promise<string | null> => {
      try {
        await orchestrationService.deleteTemplate(id);
        if (!aliveRef.current) return null;
        if (state.draft?.id === id) dispatch({ type: "unload" });
        const list = await orchestrationService.listTemplates();
        if (aliveRef.current) setTemplates(list);
        return null;
      } catch (error) {
        return errorMessageOf(error);
      }
    },
    [state.draft?.id],
  );

  /** 库内无一张可打开模板（§10 M12）：页面据此进入「无可打开模板」态，不再整页报错。 */
  const noCompatible =
    templates !== null &&
    templates.length > 0 &&
    templates.every((row) => !row.compatible);

  return {
    state,
    dispatch,
    templates,
    noCompatible,
    pageError,
    loadTemplate,
    refreshTemplates,
    createTemplate,
    switchTemplate,
    discardChanges,
    saveDraft,
    deleteTemplate,
  };
}
