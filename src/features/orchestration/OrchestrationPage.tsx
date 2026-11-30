import { App, Button, Dropdown, Empty, Input, Select, Spin } from "antd";
import type { MenuProps } from "antd";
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
  PaletteDragOut,
  PlaceSource,
  Point,
} from "@/features/canvas/types";
import { CanvasPalette } from "@/features/canvas/CanvasPalette";
import { DockArea } from "@/features/dock/DockArea";
import type {
  DockAreaClassNames,
  DockAreaLabels,
} from "@/features/dock/DockArea";
import {
  clampDockValue,
  DOCK_MARGIN,
  DockPanel,
} from "@/features/dock/DockPanel";
import {
  DEFAULT_DOCK_VIEW,
  loadDockView,
  saveDockView,
} from "@/features/dock/viewPrefs";
import type {
  DockArea as DockAreaName,
  DockMode,
  DockOffset,
  DockPanelClassNames,
  DockPanelLabels,
  DockDropPoint,
  DockPickup,
} from "@/features/dock/DockPanel";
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

/** 区域壳的共用部件；根类按区域拼接，栅格位置由 CSS 静态给出（I89 L1a）。 */
const DOCK_AREA_PARTS = {
  head: styles.dockAreaHead,
  name: styles.dockAreaName,
  toggle: styles.dockAreaToggle,
  divider: styles.dockAreaDivider,
  strip: styles.dockAreaStrip,
  content: styles.dockAreaContent,
} as const;

const DOCK_AREA_CLASSES: Record<DockAreaName, DockAreaClassNames> = {
  left: {
    ...DOCK_AREA_PARTS,
    root: `${styles.dockArea} ${styles.dockAreaLeft}`,
  },
  right: {
    ...DOCK_AREA_PARTS,
    root: `${styles.dockArea} ${styles.dockAreaRight}`,
  },
  bottom: {
    ...DOCK_AREA_PARTS,
    root: `${styles.dockArea} ${styles.dockAreaBottom}`,
  },
};

/** 面板壳的共用部件：各面板只在根类上补自己的尺寸（I89 C2 / C3）。 */
const DOCK_PANEL_PARTS = {
  head: styles.dockPanelHead,
  grip: styles.dockPanelHeadGrip,
  title: styles.dockPanelTitle,
  menu: styles.dockPanelMenu,
  toggle: styles.dockPanelToggle,
  body: styles.dockPanelBody,
} as const;

/** 参数面板：共用基类 + 右区域尺寸，停靠 / 悬浮都由区域与坞层排版。 */
const PARAM_CLASSES: DockPanelClassNames = {
  ...DOCK_PANEL_PARTS,
  root: `${styles.dockPanel} ${styles.paramPanel}`,
};

/** 汇总列表：共用基类 + 底区域尺寸（P4）。 */
const ISSUE_CLASSES: DockPanelClassNames = {
  ...DOCK_PANEL_PARTS,
  root: `${styles.dockPanel} ${styles.issuePanel}`,
};

/**
 * 来源会话的缺省模式 id：编排画布只跑 agent 链路，来源会话必须落在 agent 模式，
 * 否则未显式选模式的节点（`modeId = null`，继承会话）会落到 chat 缺省模式。
 */
const NEW_AGENT_MODE_ID = "builtin-agent";

/** 三块可停靠面板：互斥、拾起与落点都按这个键统一处理（I89 S5 / U12）。 */
type PanelKey = "palette" | "param" | "issue";

/** 面板形态状态：页面持有，壳只展示（I89 J1 / S5）。 */
interface PanelDockState {
  mode: DockMode;
  area: DockAreaName;
  offset: DockOffset;
}

/** 拾起手势会话：夹取边界与起点在按下时读一次，拖动中只做坐标比较（I89 C10）。 */
interface PanelDragSession {
  panel: PanelKey;
  pointerId: number;
  startX: number;
  startY: number;
  origin: DockOffset;
  bounds: DOMRect;
  size: { w: number; h: number };
}

/** 落点命中的区域层序：底 > 右 > 左，矩形重叠时取上层（I89 R10）。 */
const DOCK_HIT_ORDER: readonly DockAreaName[] = ["bottom", "right", "left"];

/** 悬浮态点击阈值：位移小于它视为点击而非拖动，不触发落点吸附（I89 U12）。 */
const FLOATING_DROP_THRESHOLD = 4;

/** 按缓存的区域矩形判定落点；都不命中即保持悬浮（I89 U12）。 */
function hitDockArea(
  areas: Record<DockAreaName, DOMRect | null>,
  x: number,
  y: number,
): DockAreaName | null {
  for (const name of DOCK_HIT_ORDER) {
    const rect = areas[name];
    if (rect === null) continue;
    if (
      x >= rect.left &&
      x <= rect.right &&
      y >= rect.top &&
      y <= rect.bottom
    ) {
      return name;
    }
  }
  return null;
}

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
  /** 停靠坞层：悬浮面板的漫游容器，夹取边界显式取自它（I89 L3 / T5）。 */
  const dockLayerRef = useRef<HTMLDivElement | null>(null);
  /** 主体容器：拾起时从它下面按 `data-dock-area-host` 读四个区域矩形（I89 C10）。 */
  const bodyRef = useRef<HTMLDivElement | null>(null);
  /** 拾起手势会话：跨面板重挂载也存活，拖动跟随与落点判定都读它（I89 U12）。 */
  const dragSessionRef = useRef<PanelDragSession | null>(null);
  /** 拾起时缓存的区域矩形：拖动中不再重读，松手直接命中（I89 C10）。 */
  const dragAreasRef = useRef<Record<DockAreaName, DOMRect | null> | null>(
    null,
  );
  /** 悬浮态拖动起点：用来区分「拖动吸附」与「单纯点击标题条」（I89 U12）。 */
  const dragOriginPointRef = useRef<{
    pointerId: number;
    x: number;
    y: number;
  } | null>(null);
  /** 拖动中的面板键：转悬浮后壳会重挂载，靠它维持 Z3 的层级抬升（I89 Z3）。 */
  const [dragPanel, setDragPanel] = useState<PanelKey | null>(null);
  /** 回收区：放置栏内容区矩形，卡片拖回即删除（I89 C7 / U7）。 */
  const paletteTrashRef = useRef<HTMLDivElement | null>(null);
  const [trashActive, setTrashActive] = useState(false);
  /** 放置栏拖出会话：条目越过阈值后交给视口接管指针（I89 U10）。 */
  const [paletteDrag, setPaletteDrag] = useState<PaletteDragOut | null>(null);
  /** 视图记忆只在首次挂载读一次，之后由「记住视图」开关决定是否写回（I89 J24）。 */
  const [viewInit] = useState(loadDockView);
  const [rememberView, setRememberView] = useState(viewInit.remember);
  /** 放置栏形态、所属区域与悬浮位移由页面持有，面板壳只做展示（I89 J1 / S5）。 */
  const [paletteDock, setPaletteDock] = useState<PanelDockState>({
    ...viewInit.palette,
    offset: { x: DOCK_MARGIN, y: DOCK_MARGIN },
  });
  /** 折叠是区域属性：空区域折叠状态也保留，面板移入后立即生效（I89 T3）。 */
  const [areaCollapsed, setAreaCollapsed] = useState<
    Record<DockAreaName, boolean>
  >({ ...viewInit.collapsed });
  /** 参数面板：默认停靠右区域；悬浮时与其它面板互斥（I89 S5 / J10）。 */
  const [paramDock, setParamDock] = useState<PanelDockState>({
    ...viewInit.param,
    offset: { x: DOCK_MARGIN, y: DOCK_MARGIN },
  });
  /** 汇总列表：默认停靠底区域；列表清空即整体不渲染（P4）。 */
  const [issueDock, setIssueDock] = useState<PanelDockState>({
    ...viewInit.issue,
    offset: { x: DOCK_MARGIN, y: DOCK_MARGIN },
  });
  /** 恢复默认视图的令牌：变化即让画布回到基线视口（I89 J24 / A19）。 */
  const [viewReset, setViewReset] = useState<{ token: number } | null>(null);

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
   * provider / model 取第一个配了默认模型的提供商，mode 取内置 agent 模式。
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
          NEW_AGENT_MODE_ID,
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
    (kind: string, point: Point, source: PlaceSource) => {
      // 落点请求是一次性的：消费后立刻清空，换 key 重挂载时不会重复落卡。
      setPlaceRequest(null);
      if (draft === null) return;
      const next = placeNode(draft, { kind, point, source });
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

  const handlePaletteDragOut = useCallback((drag: PaletteDragOut) => {
    setPaletteDrag(drag);
  }, []);

  const handlePaletteDragDone = useCallback(() => {
    setPaletteDrag(null);
  }, []);

  /**
   * 悬浮互斥：同一时刻最多一个面板悬浮，切新悬浮时其余面板回落区域（I89 S5）。
   * 三块面板各有一条独立状态，互斥只在这里归一，壳本身不感知彼此。
   */
  const dockFloatingOthers = useCallback(
    (keep: "palette" | "param" | "issue") => {
      if (keep !== "palette") {
        setPaletteDock((prev) =>
          prev.mode === "docked" ? prev : { ...prev, mode: "docked" },
        );
      }
      if (keep !== "param") {
        setParamDock((prev) =>
          prev.mode === "docked" ? prev : { ...prev, mode: "docked" },
        );
      }
      if (keep !== "issue") {
        setIssueDock((prev) =>
          prev.mode === "docked" ? prev : { ...prev, mode: "docked" },
        );
      }
    },
    [],
  );

  const handlePaletteMode = useCallback(
    (mode: DockMode) => {
      setPaletteDock((prev) => (prev.mode === mode ? prev : { ...prev, mode }));
      if (mode === "floating") {
        dockFloatingOthers("palette");
      }
    },
    [dockFloatingOthers],
  );

  const handlePaletteArea = useCallback((area: DockAreaName) => {
    setPaletteDock((prev) => (prev.area === area ? prev : { ...prev, area }));
  }, []);

  const handlePaletteOffset = useCallback((offset: DockOffset) => {
    setPaletteDock((prev) =>
      prev.offset.x === offset.x && prev.offset.y === offset.y
        ? prev
        : { ...prev, offset },
    );
  }, []);

  const handleParamMode = useCallback(
    (mode: DockMode) => {
      setParamDock((prev) => (prev.mode === mode ? prev : { ...prev, mode }));
      if (mode === "floating") {
        dockFloatingOthers("param");
      }
    },
    [dockFloatingOthers],
  );

  const handleParamArea = useCallback((area: DockAreaName) => {
    setParamDock((prev) => (prev.area === area ? prev : { ...prev, area }));
  }, []);

  const handleParamOffset = useCallback((offset: DockOffset) => {
    setParamDock((prev) =>
      prev.offset.x === offset.x && prev.offset.y === offset.y
        ? prev
        : { ...prev, offset },
    );
  }, []);

  const handleIssueMode = useCallback(
    (mode: DockMode) => {
      setIssueDock((prev) => (prev.mode === mode ? prev : { ...prev, mode }));
      if (mode === "floating") {
        dockFloatingOthers("issue");
      }
    },
    [dockFloatingOthers],
  );

  /**
   * 恢复默认视图：三块面板回默认归属、区域全部展开、画布回基线视口（I89 J24）。
   * 只回视图，不动草稿与选中，也不关掉「记住视图」——后者是偏好，不是视图。
   */
  const restoreDefaultView = useCallback(() => {
    const offset = { x: DOCK_MARGIN, y: DOCK_MARGIN };
    setPaletteDock({ ...DEFAULT_DOCK_VIEW.palette, offset });
    setParamDock({ ...DEFAULT_DOCK_VIEW.param, offset });
    setIssueDock({ ...DEFAULT_DOCK_VIEW.issue, offset });
    setAreaCollapsed({ ...DEFAULT_DOCK_VIEW.collapsed });
    setViewReset((prev) => ({ token: (prev?.token ?? 0) + 1 }));
  }, []);

  /** 视图菜单：一项记忆开关 + 一项恢复默认（I89 J24）。 */
  const viewMenu = useMemo<MenuProps>(
    () => ({
      items: [
        { key: "remember", label: t("orch.view.remember") },
        { type: "divider" },
        { key: "reset", label: t("orch.view.reset") },
      ],
      selectable: true,
      selectedKeys: rememberView ? ["remember"] : [],
      onClick: ({ key }) => {
        if (key === "remember") {
          setRememberView((value) => !value);
          return;
        }
        if (key === "reset") restoreDefaultView();
      },
    }),
    [rememberView, restoreDefaultView, t],
  );

  /**
   * 视图记忆写回：只跟随「归属」与折叠，拖动中的位移变化不写盘（I89 J24）。
   * 开关关闭时也写一份 `remember: false`，下次进入才不会捡回旧布局。
   */
  useEffect(() => {
    saveDockView({
      remember: rememberView,
      palette: { mode: paletteDock.mode, area: paletteDock.area },
      param: { mode: paramDock.mode, area: paramDock.area },
      issue: { mode: issueDock.mode, area: issueDock.area },
      collapsed: areaCollapsed,
    });
  }, [
    rememberView,
    paletteDock.mode,
    paletteDock.area,
    paramDock.mode,
    paramDock.area,
    issueDock.mode,
    issueDock.area,
    areaCollapsed,
  ]);

  const handleIssueArea = useCallback((area: DockAreaName) => {
    setIssueDock((prev) => (prev.area === area ? prev : { ...prev, area }));
  }, []);

  const handleIssueOffset = useCallback((offset: DockOffset) => {
    setIssueDock((prev) =>
      prev.offset.x === offset.x && prev.offset.y === offset.y
        ? prev
        : { ...prev, offset },
    );
  }, []);

  /** 面板状态统一写入口：拾起与落点按面板键分派，互斥逻辑不重复写（I89 S5）。 */
  const setPanelDock = useCallback(
    (panel: PanelKey, update: (prev: PanelDockState) => PanelDockState) => {
      const setter =
        panel === "palette"
          ? setPaletteDock
          : panel === "param"
            ? setParamDock
            : setIssueDock;
      setter(update);
    },
    [],
  );

  /** 区域矩形缓存：每次拾起重读一次，折叠后的条带矩形同样计入命中（I89 C10 / R10）。 */
  const readAreaRects = useCallback(() => {
    const rects: Record<DockAreaName, DOMRect | null> = {
      left: null,
      right: null,
      bottom: null,
    };
    const hosts =
      bodyRef.current?.querySelectorAll<HTMLElement>("[data-dock-area-host]") ??
      [];
    for (const host of hosts) {
      const name = host.dataset.dockArea;
      if (name === "left" || name === "right" || name === "bottom") {
        rects[name] = host.getBoundingClientRect();
      }
    }
    return rects;
  }, []);

  /** 停靠态拾起：原地转悬浮，并记下手势会话供 window 层跟随（I89 U12）。 */
  const beginPanelPickup = useCallback(
    (panel: PanelKey, pickup: DockPickup) => {
      const host = dockLayerRef.current;
      if (host === null) return;
      const bounds = host.getBoundingClientRect();
      const origin: DockOffset = {
        x: pickup.rect.left - bounds.left,
        y: pickup.rect.top - bounds.top,
      };
      dragAreasRef.current = readAreaRects();
      dragOriginPointRef.current = null;
      dragSessionRef.current = {
        panel,
        pointerId: pickup.pointerId,
        startX: pickup.clientX,
        startY: pickup.clientY,
        origin,
        bounds,
        size: { w: pickup.rect.width, h: pickup.rect.height },
      };
      setDragPanel(panel);
      dockFloatingOthers(panel);
      setPanelDock(panel, (prev) => ({
        ...prev,
        mode: "floating",
        offset: origin,
      }));
    },
    [dockFloatingOthers, readAreaRects, setPanelDock],
  );

  /** 松手落点：命中区域即停靠该区域，未命中保持悬浮并保留 `area` 供 `Esc` 回落（I89 U12）。 */
  const finishPanelDrop = useCallback(
    (panel: PanelKey, point: DockDropPoint) => {
      dragSessionRef.current = null;
      const areas = dragAreasRef.current ?? readAreaRects();
      dragAreasRef.current = null;
      setDragPanel(null);
      /** 悬浮态只是点了一下标题条（没位移）：保持悬浮，不吸附（I89 U12）。 */
      const originPoint = dragOriginPointRef.current;
      dragOriginPointRef.current = null;
      if (originPoint !== null) {
        const moved = Math.hypot(
          point.clientX - originPoint.x,
          point.clientY - originPoint.y,
        );
        if (moved < FLOATING_DROP_THRESHOLD) return;
      }
      const area = hitDockArea(areas, point.clientX, point.clientY);
      if (area === null) return;
      setPanelDock(panel, (prev) => ({ ...prev, mode: "docked", area }));
    },
    [readAreaRects, setPanelDock],
  );

  /** 悬浮态拾起只缓存区域矩形：跟随仍由壳自己做，松手再统一命中（I89 U12）。 */
  const handlePalettePickup = useCallback(
    (pickup: DockPickup) => {
      if (paletteDock.mode === "floating") {
        dragAreasRef.current = readAreaRects();
        dragOriginPointRef.current = {
          pointerId: pickup.pointerId,
          x: pickup.clientX,
          y: pickup.clientY,
        };
        return;
      }
      beginPanelPickup("palette", pickup);
    },
    [beginPanelPickup, paletteDock.mode, readAreaRects],
  );
  const handlePaletteDrop = useCallback(
    (point: DockDropPoint) => finishPanelDrop("palette", point),
    [finishPanelDrop],
  );

  const handleParamPickup = useCallback(
    (pickup: DockPickup) => {
      if (paramDock.mode === "floating") {
        dragAreasRef.current = readAreaRects();
        dragOriginPointRef.current = {
          pointerId: pickup.pointerId,
          x: pickup.clientX,
          y: pickup.clientY,
        };
        return;
      }
      beginPanelPickup("param", pickup);
    },
    [beginPanelPickup, paramDock.mode, readAreaRects],
  );
  const handleParamDrop = useCallback(
    (point: DockDropPoint) => finishPanelDrop("param", point),
    [finishPanelDrop],
  );

  const handleIssuePickup = useCallback(
    (pickup: DockPickup) => {
      if (issueDock.mode === "floating") {
        dragAreasRef.current = readAreaRects();
        dragOriginPointRef.current = {
          pointerId: pickup.pointerId,
          x: pickup.clientX,
          y: pickup.clientY,
        };
        return;
      }
      beginPanelPickup("issue", pickup);
    },
    [beginPanelPickup, issueDock.mode, readAreaRects],
  );
  const handleIssueDrop = useCallback(
    (point: DockDropPoint) => finishPanelDrop("issue", point),
    [finishPanelDrop],
  );

  /**
   * 停靠态拾起后的跟随与松手：监听挂在 window 上，面板转悬浮重挂载也不中断（I89 U12 / C10）。
   * 夹取用面板当前实际尺寸：转悬浮后宽高会变，不能沿用停靠态矩形。
   */
  useEffect(() => {
    const handleMove = (event: PointerEvent) => {
      const session = dragSessionRef.current;
      if (session === null || session.pointerId !== event.pointerId) return;
      const live =
        dockLayerRef.current?.querySelector<HTMLElement>("[data-dock-panel]");
      const width = live?.offsetWidth ?? session.size.w;
      const height = live?.offsetHeight ?? session.size.h;
      const maxX = session.bounds.width - width - DOCK_MARGIN;
      const maxY = session.bounds.height - height - DOCK_MARGIN;
      setPanelDock(session.panel, (prev) => ({
        ...prev,
        offset: {
          x: clampDockValue(
            session.origin.x + event.clientX - session.startX,
            -DOCK_MARGIN,
            maxX,
          ),
          y: clampDockValue(
            session.origin.y + event.clientY - session.startY,
            -DOCK_MARGIN,
            maxY,
          ),
        },
      }));
    };
    const handleUp = (event: PointerEvent) => {
      const session = dragSessionRef.current;
      if (session === null || session.pointerId !== event.pointerId) return;
      finishPanelDrop(session.panel, event);
    };
    const handleCancel = (event: PointerEvent) => {
      const session = dragSessionRef.current;
      if (session === null || session.pointerId !== event.pointerId) return;
      dragSessionRef.current = null;
      dragAreasRef.current = null;
      dragOriginPointRef.current = null;
      setDragPanel(null);
    };
    window.addEventListener("pointermove", handleMove);
    window.addEventListener("pointerup", handleUp);
    window.addEventListener("pointercancel", handleCancel);
    return () => {
      window.removeEventListener("pointermove", handleMove);
      window.removeEventListener("pointerup", handleUp);
      window.removeEventListener("pointercancel", handleCancel);
    };
  }, [finishPanelDrop, setPanelDock]);

  /** 选中被清空时参数面板回落右区域：悬浮的编辑器不能编辑不存在的对象（I89 U5）。 */
  useEffect(() => {
    if (selectedId !== null) return;
    setParamDock((prev) =>
      prev.mode === "docked"
        ? prev
        : { ...prev, mode: "docked", area: "right" },
    );
  }, [selectedId]);

  /** 待修列表清空时汇总面板整体不渲染；悬浮态回落上次区域，再出现时按停靠态展示。 */
  useEffect(() => {
    if (issueRows.length > 0) return;
    setIssueDock((prev) =>
      prev.mode === "docked" ? prev : { ...prev, mode: "docked" },
    );
  }, [issueRows.length]);

  const handleAreaCollapsed = useCallback(
    (area: DockAreaName, collapsed: boolean) => {
      setAreaCollapsed((prev) =>
        prev[area] === collapsed ? prev : { ...prev, [area]: collapsed },
      );
    },
    [],
  );

  const handleLeftCollapsed = useCallback(
    (collapsed: boolean) => handleAreaCollapsed("left", collapsed),
    [handleAreaCollapsed],
  );
  const handleRightCollapsed = useCallback(
    (collapsed: boolean) => handleAreaCollapsed("right", collapsed),
    [handleAreaCollapsed],
  );
  const handleBottomCollapsed = useCallback(
    (collapsed: boolean) => handleAreaCollapsed("bottom", collapsed),
    [handleAreaCollapsed],
  );

  /** 区域文案与动作名：展开 / 折叠是区域属性，不是面板形态（I89 C1 / T4）。 */
  const areaLabels = useMemo<Record<DockAreaName, DockAreaLabels>>(
    () => ({
      left: {
        name: t("canvas.dock_area_left"),
        expand: t("canvas.dock_expand"),
        collapse: t("canvas.dock_collapse"),
      },
      right: {
        name: t("canvas.dock_area_right"),
        expand: t("canvas.dock_expand"),
        collapse: t("canvas.dock_collapse"),
      },
      bottom: {
        name: t("canvas.dock_area_bottom"),
        expand: t("canvas.dock_expand"),
        collapse: t("canvas.dock_collapse"),
      },
    }),
    [t],
  );

  /** 面板菜单文案：壳不自带 i18n，文案由页面翻译后传入（I89 C7）。 */
  const panelLabels = useMemo<DockPanelLabels>(
    () => ({
      menu: t("orch.dock.menu"),
      floating: t("orch.dock.floating"),
      left: t("orch.dock.left"),
      right: t("orch.dock.right"),
      bottom: t("orch.dock.bottom"),
      minimize: t("orch.dock.minimize"),
      expand: t("orch.dock.expand"),
    }),
    [t],
  );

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

  /** 编排画布只跑 agent 链路：模式下拉只列 `kind === "agent"` 的模式（I89 J18 / C8）。 */
  const modeOptions = useMemo<ParamOption[]>(
    () =>
      modes
        .filter((mode) => mode.kind === "agent")
        .map((mode) => ({ value: mode.id, label: mode.name })),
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

  /** 保存草稿；返回 `true` 仅表示「已落库且无 issue」，「保存并启动」据此决定是否发起。 */
  const saveDraft = useCallback(async (): Promise<boolean> => {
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
      setSelectedId(null);
      setFocusRequest(null);
      await refreshTemplates();
      return true;
    } catch (error) {
      // 非校验类失败（含版本不等 D22）：回 dirty 并提示，绝不静默进 clean。
      if (aliveRef.current) {
        dispatch({ type: "saveFail", error: errorMessageOf(error) });
      }
      return false;
    }
  }, [draft, refreshTemplates, state.status, t]);

  /**
   * 保存并启动（U12）：运行目标就是当前模板且草稿未落库时，先保存再发起。
   * 保存不通过（校验 issue 或命令失败）就停在保存态，不发起一份「未保存内容」的运行；
   * 运行目标换成别的模板时没有要保存的草稿，直接发起。
   */
  const startRun = useCallback(
    async (input: RunStartDraft): Promise<boolean> => {
      if (
        draft !== null &&
        draft.id === input.templateId &&
        (state.status === "dirty" || state.status === "invalid")
      ) {
        const saved = await saveDraft();
        if (!saved) return false;
      }
      setRunBusy(true);
      try {
        const originConversationId = await createOriginConversation(
          input.templateId,
        );
        if (originConversationId === null || !aliveRef.current) return false;
        const run = await orchestrationService.startRun({
          ...input,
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
    [
      createOriginConversation,
      draft,
      draftId,
      message,
      refreshRuns,
      saveDraft,
      state.status,
      t,
    ],
  );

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
  /** 放置栏唯一实例：停靠时挂进对应区域内容，悬浮时挂进坞层（I89 S4）。 */
  const paletteNode = !locked ? (
    <CanvasPalette
      title={t("orch.palette.title")}
      items={paletteItems}
      mode={paletteDock.mode}
      area={paletteDock.area}
      offset={paletteDock.offset}
      boundsRef={dockLayerRef}
      trashRef={paletteTrashRef}
      trashActive={trashActive}
      onMode={handlePaletteMode}
      onArea={handlePaletteArea}
      onOffset={handlePaletteOffset}
      dragging={dragPanel === "palette"}
      onPickup={handlePalettePickup}
      onDrop={handlePaletteDrop}
      onPlace={requestPlace}
      onDragOut={handlePaletteDragOut}
    />
  ) : null;
  const paletteDocked = paletteDock.mode === "docked";
  const paramDocked = paramDock.mode === "docked";
  const issueDocked = issueDock.mode === "docked";
  /** 参数面板唯一实例：停靠时挂进对应区域内容，悬浮时挂进坞层（I89 S4）。 */
  const paramNode = (
    <DockPanel
      title={t("orch.paramPanel.title")}
      mode={paramDock.mode}
      area={paramDock.area}
      offset={paramDock.offset}
      labels={panelLabels}
      classNames={PARAM_CLASSES}
      boundsRef={dockLayerRef}
      dragging={dragPanel === "param"}
      onPickup={handleParamPickup}
      onDrop={handleParamDrop}
      onMode={handleParamMode}
      onArea={handleParamArea}
      onOffset={handleParamOffset}
    >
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
    </DockPanel>
  );
  /** 汇总列表唯一实例：有待修项才存在，否则底区域回到空态（P4）。 */
  const issueNode =
    issueRows.length === 0 ? null : (
      <DockPanel
        title={t("orch.issue.title")}
        mode={issueDock.mode}
        area={issueDock.area}
        offset={issueDock.offset}
        labels={panelLabels}
        classNames={ISSUE_CLASSES}
        boundsRef={dockLayerRef}
        dragging={dragPanel === "issue"}
        onPickup={handleIssuePickup}
        onDrop={handleIssueDrop}
        onMode={handleIssueMode}
        onArea={handleIssueArea}
        onOffset={handleIssueOffset}
      >
        <IssueList
          rows={issueRows}
          activeKey={activeIssueKey}
          onLocate={locateIssue}
        />
      </DockPanel>
    );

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
        <Dropdown menu={viewMenu} trigger={["click"]} placement="bottomRight">
          <Button size="small" aria-haspopup="menu">
            {t("orch.view.menu")}
          </Button>
        </Dropdown>
      </div>

      <div className={styles.body} ref={bodyRef}>
        <DockArea
          area="left"
          collapsed={areaCollapsed.left}
          classNames={DOCK_AREA_CLASSES.left}
          labels={areaLabels.left}
          onCollapsed={handleLeftCollapsed}
        >
          {paletteDocked && paletteDock.area === "left" ? paletteNode : null}
          {paramDocked && paramDock.area === "left" ? paramNode : null}
          {issueDocked && issueDock.area === "left" ? issueNode : null}
        </DockArea>

        <div className={styles.canvasHost}>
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
            paletteDrag={paletteDrag}
            onPaletteDragDone={handlePaletteDragDone}
            focusRequest={focusRequest}
            resetRequest={viewReset}
            trashRef={paletteTrashRef}
            onTrashHover={setTrashActive}
            onDropCard={handleDropCard}
            onEditResult={handleEditResult}
          />
        </div>

        <DockArea
          area="right"
          collapsed={areaCollapsed.right}
          classNames={DOCK_AREA_CLASSES.right}
          labels={areaLabels.right}
          onCollapsed={handleRightCollapsed}
        >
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
          {paletteDocked && paletteDock.area === "right" ? paletteNode : null}
          {paramDocked && paramDock.area === "right" ? paramNode : null}
          {issueDocked && issueDock.area === "right" ? issueNode : null}
        </DockArea>

        <DockArea
          area="bottom"
          collapsed={areaCollapsed.bottom}
          classNames={DOCK_AREA_CLASSES.bottom}
          labels={areaLabels.bottom}
          onCollapsed={handleBottomCollapsed}
        >
          {paletteDocked && paletteDock.area === "bottom" ? paletteNode : null}
          {paramDocked && paramDock.area === "bottom" ? paramNode : null}
          {issueDocked && issueDock.area === "bottom" ? issueNode : null}
        </DockArea>

        <div className={styles.dockLayer} ref={dockLayerRef}>
          {paletteDocked ? null : paletteNode}
          {paramDocked ? null : paramNode}
          {issueDocked ? null : issueNode}
        </div>
      </div>
    </div>
  );
}
