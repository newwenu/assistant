import { App, Button, Empty, Input, Select, Spin } from "antd";
import {
  useCallback,
  useEffect,
  useMemo,
  useReducer,
  useRef,
  useState,
} from "react";
import { useTranslation } from "react-i18next";
import type { I18nPath } from "@/i18n";
import type {
  CanvasBox,
  CanvasLabelView,
  EdgePhase,
  Point,
} from "@/features/canvas/types";
import { CanvasPalette } from "@/features/canvas/CanvasPalette";
import {
  CanvasViewport,
  type CanvasEditResult,
  type CanvasFocusRequest,
  type CanvasPlaceRequest,
} from "@/features/canvas/CanvasViewport";
import { CANVAS_METRICS } from "@/features/canvas/layout";
import { CARD_METRICS } from "@/features/canvas/presets/metrics";
import { useProviderStore } from "@/stores/providerStore";
import { useAgentModeStore } from "@/stores/agent/agentModeStore";
import { createLogger } from "@/services/system/logger";
import type {
  TurnNodeParamsDto,
  WorkflowEdgeConditionDto,
  WorkflowPositionDto,
  WorkflowRunDto,
  WorkflowRunEventDto,
  WorkflowSpecDto,
  WorkflowTemplateSummaryDto,
} from "@/types/protocol.contract";
import { orchestrationService } from "./orchestration.service";
import {
  EMPTY_DRAFT_STATE,
  draftReducer,
  isEditingLocked,
  type DraftStatus,
} from "./draft";
import { viewOfTemplate } from "./templateView";
import {
  applyEditResult,
  placeNode,
  setCondition,
  setParams,
  setTitle,
} from "./draftOps";
import { orchPaletteItemsOf } from "./cardKinds";
import { ParamPanel, type ParamOption } from "./ParamPanel";
import { IssueList } from "./IssueList";
import {
  emptyIssueMarks,
  issueMarksOf,
  issueRowsOf,
  type IssueEntry,
} from "./issues";
import { eventLevelOf } from "./projection";
import { reconcileRun, reconnectRun, syncRunView } from "./reconnect";
import { subscribeWorkflowRunEvents } from "./events";
import { RUN_STATE_KEYS, type RunStartDraft } from "./runForm";
import { RunPanel, type GateTarget } from "./RunPanel";
import {
  EMPTY_OVERLAY_STATE,
  applyRunEvent,
  beginOverlay,
  edgePhasesOf,
  knownNodeIdsOf,
  overlayOf,
} from "./overlay";
import styles from "./orchestration.module.css";

const STATUS_KEYS: Record<DraftStatus, I18nPath> = {
  loading: "orch.toolbar.status.loading",
  clean: "orch.toolbar.status.clean",
  dirty: "orch.toolbar.status.dirty",
  saving: "orch.toolbar.status.saving",
  invalid: "orch.toolbar.status.invalid",
};

const EMPTY_PHASES: ReadonlyMap<string, EdgePhase> = new Map();

/** chat 侧新建会话的缺省模式 id：与 `chatConversationSlice` 同值，这里只读复用。 */
const NEW_CHAT_MODE_ID = "builtin-default";

const log = createLogger("orchestrationPage");

/** 命令错误只取 `message`（后端已本地化）；非对象错误退回字符串形式。 */
function errorMessageOf(error: unknown): string {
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

/**
 * 汇总列表点击后的定位盒（§3.6）：节点取卡片盒、边取两端中点、分组取标签盒。
 * 目标在视图里不存在（如悬空成员指向的节点）时返回 `null`，只保留列表项。
 */
function issueTargetBoxOf(
  entry: IssueEntry,
  spec: WorkflowSpecDto,
  positions: Record<string, WorkflowPositionDto>,
  labels: readonly CanvasLabelView[],
): CanvasBox | null {
  if (entry.targetId === null) return null;
  if (entry.target === "node") {
    const position = positions[entry.targetId];
    return position === undefined
      ? null
      : {
          x: position.x,
          y: position.y,
          w: CARD_METRICS.cellW,
          h: CARD_METRICS.cellH,
        };
  }
  if (entry.target === "edge") {
    const edge = spec.edges.find((item) => item.id === entry.targetId);
    if (edge === undefined) return null;
    const from = positions[edge.from];
    const to = positions[edge.to];
    if (from === undefined || to === undefined) return null;
    return {
      x: (from.x + to.x) / 2 + CARD_METRICS.cellW / 2,
      y: (from.y + to.y) / 2 + CARD_METRICS.cellH / 2,
      w: 0,
      h: 0,
    };
  }
  if (entry.target === "group") {
    return (
      labels.find((label) => label.id === `group-${entry.targetId}`)?.box ??
      null
    );
  }
  return null;
}

/**
 * 编排 Agent 页（I69c §3）：草稿状态机 + 画布视口 + 参数面板。
 * 编辑只经草稿 → `viewOfTemplate` → 画布单向派生，模板数据零改写；
 * 画布侧只报增量，合并规则全在 `draftOps`。无自动保存、无本地持久化；
 * 丢弃与切换模板一律换 `CanvasViewport` key 重挂载。
 */
export function OrchestrationPage() {
  const { t } = useTranslation();
  const { message, modal } = App.useApp();
  const [state, dispatch] = useReducer(draftReducer, EMPTY_DRAFT_STATE);
  const [templates, setTemplates] = useState<
    WorkflowTemplateSummaryDto[] | null
  >(null);
  const [runs, setRuns] = useState<WorkflowRunDto[] | null>(null);
  const [selectedRunId, setSelectedRunId] = useState<string | null>(null);
  const [overlayState, setOverlayState] = useState(EMPTY_OVERLAY_STATE);
  const [drifted, setDrifted] = useState(false);
  const [runBusy, setRunBusy] = useState(false);
  const [pageError, setPageError] = useState<string | null>(null);
  const [selectedId, setSelectedId] = useState<string | null>(null);
  /** 已定位的校验项：再点同一项即取消选中，避免「选了没法退」。 */
  const [activeIssueKeyState, setActiveIssueKey] = useState<string | null>(
    null,
  );
  const [canvasKey, setCanvasKey] = useState(0);
  const [placeRequest, setPlaceRequest] = useState<CanvasPlaceRequest | null>(
    null,
  );
  const [focusRequest, setFocusRequest] = useState<CanvasFocusRequest | null>(
    null,
  );
  const placeTokenRef = useRef(0);
  const focusTokenRef = useRef(0);
  const aliveRef = useRef(true);
  /** 放置栏的漫游容器：P1 是画布宿主，P2 换成停靠坞层（I89 L3）。 */
  const canvasHostRef = useRef<HTMLDivElement | null>(null);

  const providers = useProviderStore((store) => store.providers);
  const loadProviders = useProviderStore((store) => store.loadProviders);
  const modes = useAgentModeStore((store) => store.modes);
  const loadModes = useAgentModeStore((store) => store.loadModes);

  useEffect(() => {
    aliveRef.current = true;
    return () => {
      aliveRef.current = false;
    };
  }, []);

  useEffect(() => {
    if (providers.length === 0) void loadProviders();
  }, [loadProviders, providers.length]);

  useEffect(() => {
    if (modes.length === 0) void loadModes();
  }, [loadModes, modes.length]);

  const loadTemplate = useCallback(
    async (id: string) => {
      try {
        const template = await orchestrationService.getTemplate(id);
        if (!aliveRef.current) return;
        dispatch({ type: "loaded", template });
        setSelectedId(null);
        setFocusRequest(null);
        setCanvasKey((key) => key + 1);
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
    [t],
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
        if (list.length > 0) await loadTemplate(list[0].id);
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
  }, [loadTemplate, t]);

  const draft = state.draft;
  const draftId = draft?.id ?? null;

  /** 事件落点白名单随模板走；订阅本身只建一次，编辑不重订阅。 */
  const knownNodeIdsRef = useRef<ReadonlySet<string>>(new Set());
  useEffect(() => {
    knownNodeIdsRef.current =
      draft === null ? new Set<string>() : knownNodeIdsOf(draft.spec);
  }, [draft]);

  /** run 候选只来自台账查询，不从前端记录反推（§4.1）。 */
  const refreshRuns = useCallback(async () => {
    if (draftId === null) {
      if (aliveRef.current) setRuns(null);
      return;
    }
    try {
      const list = await orchestrationService.listRuns({ templateId: draftId });
      if (aliveRef.current) setRuns(list);
    } catch {
      // 候选表拉取失败不影响编辑：叠加入口保持空表。
      if (aliveRef.current) setRuns([]);
    }
  }, [draftId]);

  useEffect(() => {
    void refreshRuns();
  }, [refreshRuns]);

  /**
   * 来源会话（§4.5）：每次发起都新建一个空会话作为来源容器，用户不再选择。
   * 走编排域自己的 `create_workflow_origin_conversation`：标题在创建时就按
   * 「模板名 · 发起时刻」定好，不留 chat 的占位标题（编排节点不经 sendMessage，K9）。
   * provider / model 取第一个配了默认模型的提供商，mode 用 chat 侧同一缺省值。
   */
  const createOriginConversation = useCallback(
    async (templateId: string): Promise<string | null> => {
      const provider =
        providers.find((item) => item.defaultModel.trim() !== "") ??
        providers[0];
      const modelId =
        provider === undefined
          ? ""
          : provider.defaultModel.trim() !== ""
            ? provider.defaultModel.trim()
            : (provider.models[0]?.id ?? "");
      if (provider === undefined || modelId === "") {
        message.error(t("orch.runPanel.originNewNoProvider"));
        return null;
      }
      try {
        return await orchestrationService.createOriginConversation(
          templateId,
          provider.id,
          modelId,
          NEW_CHAT_MODE_ID,
        );
      } catch (error: unknown) {
        log.warn("新建来源会话失败", error);
        if (aliveRef.current) {
          message.error(
            `${t("orch.runPanel.originNewFailed")}: ${errorMessageOf(error)}`,
          );
        }
        return null;
      }
    },
    [message, providers, t],
  );

  /** 换模板即退出叠加：run 属于上一张模板，不跨模板保留。 */
  useEffect(() => {
    setSelectedRunId(null);
  }, [draftId]);

  /** 重连（§3.3）：先全量后增量——选中 run 即整表重拉，丢弃本地增量。 */
  useEffect(() => {
    if (selectedRunId === null) {
      setOverlayState(EMPTY_OVERLAY_STATE);
      setDrifted(false);
      return;
    }
    let cancelled = false;
    void (async () => {
      try {
        const projection = await reconnectRun(selectedRunId);
        if (cancelled || !aliveRef.current) return;
        setOverlayState(beginOverlay(projection, selectedRunId));
        setDrifted(false);
      } catch (error) {
        if (cancelled || !aliveRef.current) return;
        message.error(`${t("orch.run.loadFailed")}: ${errorMessageOf(error)}`);
        setSelectedRunId(null);
      }
    })();
    return () => {
      cancelled = true;
    };
  }, [message, selectedRunId, t]);

  /** 事件只经 `events.ts` 的唯一订阅入口进来（§4.3 / UI10）。 */
  const handleRunEvent = useCallback((event: WorkflowRunEventDto) => {
    setOverlayState((prev) =>
      applyRunEvent(prev, event, knownNodeIdsRef.current),
    );
    if (eventLevelOf(event) !== "run" || event.runState === null) return;
    const runState = event.runState;
    const reason = event.reason;
    setRuns((prev) => {
      if (prev === null) return prev;
      let changed = false;
      const next = prev.map((run) => {
        if (run.id !== event.runId) return run;
        if (run.state === runState && run.reason === reason) return run;
        changed = true;
        return { ...run, state: runState, reason };
      });
      return changed ? next : prev;
    });
  }, []);

  useEffect(() => {
    let off: (() => void) | null = null;
    let cancelled = false;
    void subscribeWorkflowRunEvents(handleRunEvent)
      .then((unsubscribe) => {
        if (cancelled) unsubscribe();
        else off = unsubscribe;
      })
      .catch((error: unknown) => {
        // 订阅失败不改叠加态：仍可经选中 run 的全量快照查看。
        log.warn("工作流 run 事件订阅失败", error);
      });
    return () => {
      cancelled = true;
      if (off !== null) off();
    };
  }, [handleRunEvent]);

  const overlay = useMemo(() => overlayOf(overlayState), [overlayState]);
  const phases = useMemo(
    () =>
      draft === null ? EMPTY_PHASES : edgePhasesOf(draft.spec.edges, overlay),
    [draft, overlay],
  );

  const selectedRun = useMemo(
    () => runs?.find((item) => item.id === selectedRunId) ?? null,
    [runs, selectedRunId],
  );

  /** 等待决策的 HITL 节点：叠加态与模板类别同时成立才给 gate 表单（§4.5）。 */
  const gateTarget = useMemo<GateTarget | null>(() => {
    if (draft === null || selectedRunId === null) return null;
    for (const [nodeId, nodeOverlay] of overlay) {
      if (nodeOverlay.state !== "waiting") continue;
      const node = draft.spec.nodes.find((item) => item.id === nodeId);
      if (node?.kind !== "hitl") continue;
      return { nodeId, note: nodeOverlay.note };
    }
    return null;
  }, [draft, overlay, selectedRunId]);

  const overlayStateRef = useRef(overlayState);
  useEffect(() => {
    overlayStateRef.current = overlayState;
  }, [overlayState]);

  /**
   * 一致性核对（K2 / K8）：只比较、不自动校正——`reconcile_workflow_run` 必须由
   * 用户点「校正」显式发起。触发点是回到前台，等价于「断开后再回来」。
   */
  const checkDrift = useCallback(async () => {
    if (selectedRunId === null) return;
    try {
      const result = await syncRunView(selectedRunId, {
        projection: overlayStateRef.current.projection,
      });
      if (!aliveRef.current) return;
      // 不一致时以台账为准（K2）：本地视图整体替换，不在前端自行修补状态。
      if (result.status === "drifted") {
        setOverlayState(beginOverlay(result.projection, selectedRunId));
      }
      setDrifted(result.status === "drifted");
    } catch (error) {
      log.warn("run 视图一致性核对失败", error);
    }
  }, [selectedRunId]);

  useEffect(() => {
    const handler = () => void checkDrift();
    window.addEventListener("focus", handler);
    return () => window.removeEventListener("focus", handler);
  }, [checkDrift]);

  /** 整表重拉（§4.5）：取消 / 校正后一律全量替换，不合并本地增量。 */
  const reloadOverlay = useCallback(async (runId: string) => {
    const projection = await reconnectRun(runId);
    if (!aliveRef.current) return;
    setOverlayState(beginOverlay(projection, runId));
    setDrifted(false);
  }, []);

  const startRun = useCallback(
    async (draft: RunStartDraft): Promise<boolean> => {
      setRunBusy(true);
      try {
        const originConversationId = await createOriginConversation(
          draft.templateId,
        );
        if (originConversationId === null || !aliveRef.current) return false;
        const run = await orchestrationService.startRun({
          ...draft,
          originConversationId,
        });
        if (!aliveRef.current) return false;
        await refreshRuns();
        // 只有发起在当前模板上才切换叠加对象；跨模板 run 不进当前候选表。
        if (aliveRef.current && run.templateId === draftId) {
          setSelectedRunId(run.id);
        }
        return true;
      } catch (error) {
        if (aliveRef.current) {
          message.error(
            `${t("orch.runPanel.startFailed")}: ${errorMessageOf(error)}`,
          );
        }
        return false;
      } finally {
        if (aliveRef.current) setRunBusy(false);
      }
    },
    [createOriginConversation, draftId, message, refreshRuns, t],
  );

  /** 取消（§4.5）：二次确认在面板，这里只管命令 + 整表重拉；重复取消是幂等空操作。 */
  const cancelSelectedRun = useCallback(async () => {
    if (selectedRunId === null) return;
    setRunBusy(true);
    try {
      await orchestrationService.cancelRun(selectedRunId);
      if (!aliveRef.current) return;
      message.success(t("orch.runPanel.cancelDone"));
      await reloadOverlay(selectedRunId);
      await refreshRuns();
    } catch (error) {
      if (aliveRef.current) {
        message.error(
          `${t("orch.runPanel.cancelFailed")}: ${errorMessageOf(error)}`,
        );
      }
    } finally {
      if (aliveRef.current) setRunBusy(false);
    }
  }, [message, refreshRuns, reloadOverlay, selectedRunId, t]);

  /** 校正（K8）：只由用户显式发起，返回的台账事实整表替换本地视图。 */
  const reconcileSelectedRun = useCallback(async () => {
    if (selectedRunId === null) return;
    setRunBusy(true);
    try {
      const projection = await reconcileRun(selectedRunId);
      if (!aliveRef.current) return;
      setOverlayState(beginOverlay(projection, selectedRunId));
      setDrifted(false);
      message.success(t("orch.runPanel.reconcileDone"));
      await refreshRuns();
    } catch (error) {
      if (aliveRef.current) {
        message.error(
          `${t("orch.runPanel.reconcileFailed")}: ${errorMessageOf(error)}`,
        );
      }
    } finally {
      if (aliveRef.current) setRunBusy(false);
    }
  }, [message, refreshRuns, selectedRunId, t]);

  /** gate 决策只发 `resolve_workflow_gate`，不自动 resolve、不代填 `note`（§4.5）。 */
  const resolveGate = useCallback(
    async (nodeId: string, proceed: boolean) => {
      if (selectedRunId === null) return;
      setRunBusy(true);
      try {
        await orchestrationService.resolveGate({
          runId: selectedRunId,
          nodeId,
          proceed,
        });
      } catch (error) {
        if (aliveRef.current) {
          message.error(
            `${t("orch.runPanel.gateFailed")}: ${errorMessageOf(error)}`,
          );
        }
      } finally {
        if (aliveRef.current) setRunBusy(false);
      }
    },
    [message, selectedRunId, t],
  );

  /** 只有 `invalid` 态携带 `issues`；其余态共用空标注集合，视图派生零额外分支。 */
  const marks = useMemo(
    () =>
      state.issues.length === 0
        ? emptyIssueMarks()
        : issueMarksOf(state.issues),
    [state.issues],
  );

  /** 列表行带上目标展示名：把「缺必填参数」落到具体卡片，不再是孤立的技术串。 */
  const issueRows = useMemo(
    () => issueRowsOf(marks.entries, draft?.spec ?? null, t),
    [draft, marks.entries, t],
  );

  /** 已定位项失效（重新保存后 `issues` 换了一批）即自动收起高亮。 */
  const activeIssueKey = useMemo(
    () =>
      issueRows.find((row) => row.entry.key === activeIssueKeyState)?.entry
        .key ?? null,
    [activeIssueKeyState, issueRows],
  );

  const view = useMemo(
    () =>
      draft === null
        ? null
        : viewOfTemplate(
            { spec: draft.spec, layout: draft.layout },
            { t, issues: marks, overlay, phases },
          ),
    [draft, marks, t, overlay, phases],
  );

  /** 落位兜底结果立即写回草稿并置 dirty（§2.4 规则 2）；叠加态只渲染不写回。 */
  useEffect(() => {
    if (draft === null || view === null) return;
    if (selectedRunId !== null) return;
    if (view.filled.length === 0) return;
    if (isEditingLocked(state.status)) return;
    dispatch({
      type: "edit",
      patch: { layout: { positions: view.positions } },
    });
  }, [draft, selectedRunId, state.status, view]);

  const handleEditResult = useCallback(
    (result: CanvasEditResult) => {
      if (draft === null) return;
      const next = applyEditResult(draft, result);
      dispatch({
        type: "edit",
        patch: { spec: next.spec, layout: next.layout },
      });
    },
    [draft],
  );

  const handleDropCard = useCallback(
    (kind: string, point: Point) => {
      // 落点请求是一次性的：消费后立刻清空，换 key 重挂载时不会重复落卡。
      setPlaceRequest(null);
      if (draft === null) return;
      const next = placeNode(draft, { kind, point });
      if (next === draft) return;
      dispatch({
        type: "edit",
        patch: { spec: next.spec, layout: next.layout },
      });
      const last = next.spec.nodes[next.spec.nodes.length - 1];
      if (last !== undefined) {
        setSelectedId(last.id);
        setActiveIssueKey(null);
      }
    },
    [draft],
  );

  const requestPlace = useCallback((kind: string) => {
    placeTokenRef.current += 1;
    setPlaceRequest({ kind, token: placeTokenRef.current });
  }, []);

  const selectedNode = useMemo(
    () => draft?.spec.nodes.find((node) => node.id === selectedId) ?? null,
    [draft, selectedId],
  );
  const selectedEdge = useMemo(
    () => draft?.spec.edges.find((edge) => edge.id === selectedId) ?? null,
    [draft, selectedId],
  );
  const edgeSourceKind = useMemo(() => {
    if (draft === null || selectedEdge === null) return null;
    return (
      draft.spec.nodes.find((node) => node.id === selectedEdge.from)?.kind ??
      null
    );
  }, [draft, selectedEdge]);

  const modeOptions = useMemo<ParamOption[]>(
    () => modes.map((mode) => ({ value: mode.id, label: mode.name })),
    [modes],
  );
  const providerOptions = useMemo<ParamOption[]>(
    () =>
      providers.map((provider) => ({
        value: provider.id,
        label: provider.name,
      })),
    [providers],
  );
  const modelOptions = useMemo<ParamOption[]>(() => {
    const providerId = selectedNode?.params?.providerId ?? null;
    const provider = providers.find((item) => item.id === providerId);
    return (provider?.models ?? []).map((model) => ({
      value: model.id,
      label: model.name,
    }));
  }, [providers, selectedNode]);

  const handleTitle = useCallback(
    (title: string) => {
      if (draft === null || selectedId === null) return;
      const next = setTitle(draft, selectedId, title);
      if (next !== draft)
        dispatch({ type: "edit", patch: { spec: next.spec } });
    },
    [draft, selectedId],
  );

  const handleParams = useCallback(
    (patch: Partial<TurnNodeParamsDto>) => {
      if (draft === null || selectedId === null) return;
      const next = setParams(draft, selectedId, patch);
      if (next !== draft)
        dispatch({ type: "edit", patch: { spec: next.spec } });
    },
    [draft, selectedId],
  );

  const handleCondition = useCallback(
    (condition: WorkflowEdgeConditionDto) => {
      if (draft === null || selectedId === null) return;
      const next = setCondition(draft, selectedId, condition);
      if (next !== draft)
        dispatch({ type: "edit", patch: { spec: next.spec } });
    },
    [draft, selectedId],
  );

  const saveDraft = useCallback(async () => {
    if (draft === null) return;
    if (state.status !== "dirty" && state.status !== "invalid") return;
    dispatch({ type: "saveStart" });
    try {
      const result = await orchestrationService.saveTemplate({
        id: draft.id,
        name: draft.name,
        spec: draft.spec,
        layout: draft.layout,
      });
      if (!aliveRef.current) return;
      if (result.issues.length > 0) {
        // 校验不通过：草稿原样保留，一次标全部 issues，停在 invalid。
        dispatch({ type: "saveIssues", issues: result.issues });
        return;
      }
      if (result.template === null) {
        dispatch({ type: "saveFail", error: t("orch.toolbar.saveFailed") });
        return;
      }
      dispatch({ type: "saveOk", template: result.template });
      setSelectedId(null);
      setFocusRequest(null);
      await refreshTemplates();
    } catch (error) {
      // 非校验类失败（含版本不等 D22）：回 dirty 并提示，绝不静默进 clean。
      if (aliveRef.current) {
        dispatch({ type: "saveFail", error: errorMessageOf(error) });
      }
    }
  }, [draft, refreshTemplates, state.status, t]);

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
      setSelectedId(null);
      setFocusRequest(null);
      setCanvasKey((key) => key + 1);
      setPageError(null);
      await refreshTemplates();
    } catch (error) {
      if (aliveRef.current) {
        setPageError(
          `${t("orch.toolbar.saveFailed")}: ${errorMessageOf(error)}`,
        );
      }
    }
  }, [refreshTemplates, t]);

  const locateIssue = useCallback(
    (entry: IssueEntry) => {
      if (draft === null || view === null) return;
      // 同一项再点一次＝取消：清选中与高亮，画布回到未选态。
      if (entry.key === activeIssueKeyState) {
        setActiveIssueKey(null);
        setSelectedId(null);
        return;
      }
      setActiveIssueKey(entry.key);
      setSelectedId(
        entry.target === "node" || entry.target === "edge"
          ? entry.targetId
          : null,
      );
      const box = issueTargetBoxOf(
        entry,
        draft.spec,
        view.positions,
        view.labels,
      );
      if (box === null) return;
      focusTokenRef.current += 1;
      setFocusRequest({ box, token: focusTokenRef.current });
    },
    [activeIssueKeyState, draft, view],
  );

  /** 画布上的选中变化（点卡片 / 点空白 / Esc）一并撤销列表高亮，两处选中不打架。 */
  const selectOnCanvas = useCallback((id: string | null) => {
    setSelectedId(id);
    setActiveIssueKey(null);
  }, []);

  const discardChanges = useCallback(() => {
    if (draft === null) return;
    modal.confirm({
      title: t("orch.toolbar.discardConfirm"),
      okText: t("orch.toolbar.discardOk"),
      cancelText: t("orch.toolbar.discardCancel"),
      // 丢弃即重新拉取（§3.4）：草稿、issues 与画布位置一并回到已存版本。
      onOk: () => void loadTemplate(draft.id),
    });
  }, [draft, loadTemplate, modal, t]);

  const switchTemplate = useCallback(
    (nextId: string) => {
      if (nextId === draft?.id) return;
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
    [draft?.id, loadTemplate, modal, state.status, t],
  );

  if (pageError !== null) {
    return (
      <div className={styles.centerPage}>
        <Empty image={Empty.PRESENTED_IMAGE_SIMPLE} description={pageError} />
      </div>
    );
  }

  if (templates !== null && templates.length === 0) {
    return (
      <div className={styles.centerPage}>
        <Empty
          image={Empty.PRESENTED_IMAGE_SIMPLE}
          description={t("orch.page.noTemplates")}
        >
          <Button type="primary" onClick={() => void createTemplate()}>
            {t("orch.page.newTemplate")}
          </Button>
        </Empty>
      </div>
    );
  }

  if (draft === null || view === null) {
    return (
      <div className={styles.centerPage}>
        <Spin />
      </div>
    );
  }

  const locked = isEditingLocked(state.status);
  const paletteItems = orchPaletteItemsOf(t);

  return (
    <div className={styles.page}>
      <div className={styles.toolbar}>
        <Input
          size="small"
          className={styles.templateName}
          value={draft.name}
          disabled={locked}
          aria-label={t("orch.toolbar.name")}
          placeholder={t("orch.toolbar.namePlaceholder")}
          onChange={(event) =>
            dispatch({ type: "edit", patch: { name: event.target.value } })
          }
          onPressEnter={(event) => event.currentTarget.blur()}
        />
        <span className={styles.toolbarLabel}>
          {t("orch.toolbar.templates")}
        </span>
        <Select
          size="small"
          value={draft.id}
          className={styles.templateSelect}
          disabled={templates === null}
          aria-label={t("orch.toolbar.templates")}
          placeholder={t("orch.toolbar.noTemplate")}
          options={(templates ?? []).map((template) => ({
            value: template.id,
            label:
              template.name.trim() === ""
                ? t("orch.template.unnamed")
                : template.name,
          }))}
          onChange={(value: string) => switchTemplate(value)}
        />
        <span className={styles.toolbarLabel}>{t("orch.toolbar.runs")}</span>
        <Select
          size="small"
          allowClear
          value={selectedRunId ?? undefined}
          className={styles.runSelect}
          disabled={runs === null}
          aria-label={t("orch.toolbar.runs")}
          placeholder={t("orch.toolbar.noRun")}
          options={(runs ?? []).map((run) => ({
            value: run.id,
            label: `${t(RUN_STATE_KEYS[run.state])} · ${run.id.slice(0, 8)}`,
          }))}
          onChange={(value: string | undefined) =>
            setSelectedRunId(value ?? null)
          }
        />
        <span className={styles.status} data-status={state.status}>
          {t(STATUS_KEYS[state.status])}
        </span>
        {state.status === "invalid" && (
          <span className={styles.issueCount}>
            {t("orch.toolbar.issueCount", { count: marks.count })}
          </span>
        )}
        {state.error !== null && (
          <span className={styles.saveError} role="alert">
            {`${t("orch.toolbar.saveFailed")}: ${state.error}`}
          </span>
        )}
        <Button
          size="small"
          type="primary"
          loading={state.status === "saving"}
          disabled={
            locked || (state.status !== "dirty" && state.status !== "invalid")
          }
          onClick={() => void saveDraft()}
        >
          {t("orch.toolbar.save")}
        </Button>
        <Button
          size="small"
          disabled={
            locked || (state.status !== "dirty" && state.status !== "invalid")
          }
          onClick={discardChanges}
        >
          {t("orch.toolbar.discard")}
        </Button>
      </div>

      <div className={styles.body}>
        <div className={styles.canvasHost} ref={canvasHostRef}>
          {!locked && (
            <CanvasPalette
              title={t("orch.palette.title")}
              items={paletteItems}
              hostRef={canvasHostRef}
              onPlace={requestPlace}
            />
          )}
          <CanvasViewport
            key={canvasKey}
            cards={view.cards}
            edges={view.edges}
            labels={view.labels}
            selectedId={selectedId}
            onSelect={selectOnCanvas}
            gutter={CANVAS_METRICS.loopGutter}
            dropPreviewSize={{ w: CARD_METRICS.cellW, h: CARD_METRICS.cellH }}
            placeRequest={placeRequest}
            focusRequest={focusRequest}
            onDropCard={handleDropCard}
            onEditResult={handleEditResult}
          />
          <IssueList
            rows={issueRows}
            activeKey={activeIssueKey}
            onLocate={locateIssue}
          />
        </div>

        <div className={styles.side}>
          <RunPanel
            templateId={draft.id}
            templates={templates ?? []}
            run={selectedRun}
            drifted={drifted}
            busy={runBusy}
            gate={gateTarget}
            onStart={startRun}
            onCancel={() => void cancelSelectedRun()}
            onReconcile={() => void reconcileSelectedRun()}
            onResolveGate={(nodeId, proceed) =>
              void resolveGate(nodeId, proceed)
            }
          />
          <ParamPanel
            node={selectedNode}
            edge={selectedEdge}
            edgeSourceKind={edgeSourceKind}
            modeOptions={modeOptions}
            providerOptions={providerOptions}
            modelOptions={modelOptions}
            disabled={locked}
            onTitle={handleTitle}
            onParams={handleParams}
            onCondition={handleCondition}
          />
        </div>
      </div>
    </div>
  );
}
