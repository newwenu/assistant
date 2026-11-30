import type { DockArea, DockMode } from "./DockPanel";

/**
 * 视图记忆（I89 J24）：只记「面板归属哪个区域、什么形态」与「区域是否折叠」。
 * 悬浮位移不进记忆——像素位置是测量而非意图，窗口尺寸变化后恢复旧位移会落到可见区外，
 * 恢复时一律按区域的默认贴角重新摆放。
 */
export interface DockPlacement {
  mode: DockMode;
  area: DockArea;
}

export interface DockViewState {
  /** 「记住视图」开关：关掉后下次进入按默认视图，且不再写盘。 */
  remember: boolean;
  palette: DockPlacement;
  param: DockPlacement;
  issue: DockPlacement;
  /** 区域折叠是区域属性（I89 J20），同样属于视图记忆的范围。 */
  collapsed: Record<DockArea, boolean>;
}

/** 默认视图与 `OrchestrationPage` 的初始状态同源：放置栏悬浮、参数面板停靠右、汇总停靠底。 */
export const DEFAULT_DOCK_VIEW: DockViewState = {
  remember: false,
  palette: { mode: "floating", area: "left" },
  param: { mode: "docked", area: "right" },
  issue: { mode: "docked", area: "bottom" },
  collapsed: { left: false, right: false, bottom: false },
};

const STORAGE_KEY = "orchestration.dockView";

function isArea(value: unknown): value is DockArea {
  return value === "left" || value === "right" || value === "bottom";
}

function isMode(value: unknown): value is DockMode {
  return value === "docked" || value === "floating";
}

function readPlacement(value: unknown, fallback: DockPlacement): DockPlacement {
  if (typeof value !== "object" || value === null) return fallback;
  const record = value as Record<string, unknown>;
  return {
    mode: isMode(record.mode) ? record.mode : fallback.mode,
    area: isArea(record.area) ? record.area : fallback.area,
  };
}

function readRaw(): Record<string, unknown> {
  try {
    const raw = window.localStorage.getItem(STORAGE_KEY);
    if (raw === null) return {};
    const parsed: unknown = JSON.parse(raw);
    return typeof parsed === "object" && parsed !== null
      ? (parsed as Record<string, unknown>)
      : {};
  } catch {
    return {};
  }
}

/**
 * 读取视图记忆：`remember` 不是 `true` 时整份回默认——关掉开关后残留的旧值不得生效，
 * 否则「取消记住」会被上一份记录悄悄覆盖。非法值逐字段回落到默认。
 */
export function loadDockView(): DockViewState {
  const raw = readRaw();
  if (raw.remember !== true) return DEFAULT_DOCK_VIEW;
  const collapsed =
    typeof raw.collapsed === "object" && raw.collapsed !== null
      ? (raw.collapsed as Record<string, unknown>)
      : {};
  return {
    remember: true,
    palette: readPlacement(raw.palette, DEFAULT_DOCK_VIEW.palette),
    param: readPlacement(raw.param, DEFAULT_DOCK_VIEW.param),
    issue: readPlacement(raw.issue, DEFAULT_DOCK_VIEW.issue),
    collapsed: {
      left: collapsed.left === true,
      right: collapsed.right === true,
      bottom: collapsed.bottom === true,
    },
  };
}

/** 存储不可用（隐私模式 / 配额满）时退化为会话态，不阻断交互。 */
export function saveDockView(state: DockViewState): void {
  try {
    window.localStorage.setItem(STORAGE_KEY, JSON.stringify(state));
  } catch {
    /* 视图记忆是便利项，写盘失败不影响停靠坞本身 */
  }
}
