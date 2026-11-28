export const WINDOW_MAIN = "main";
export const WINDOW_ORB = "orb";

export const ORB_BALL_LONG_EDGE = 84;
export const ORB_BALL_MIN_SHORT_EDGE = 24;
export const ORB_BALL_FALLBACK = { width: 84, height: 84 } as const;
export const ORB_EXPANDED_WIDTH = 420;
export const ORB_EXPANDED_HEIGHT = 600;
export const ORB_CHROME_INSET = 2;

export const TITLEBAR_HEIGHT = 38;
export const MINI_TITLEBAR_HEIGHT = 32;
export const MACOS_TRAFFIC_LIGHT_OFFSET = 80;
export const TITLEBAR_PADDING_LEFT = 12;

export const MINI_WINDOW_WIDTH = 280;
export const MINI_WINDOW_HEIGHT = 420;
export const MINI_DENSITY_BREAKPOINT = 320;

export const SIDEBAR_WIDTH = 240;
export const SIDEBAR_COLLAPSED_WIDTH = 64;

export const PET_DRAG_THRESHOLD_PX = 8;
export const TOUCH_DRAG_THRESHOLD_PX = 12;
export const LONG_PRESS_MOVE_TOLERANCE_PX = 8;
export const EXPAND_DIRECTION_HYSTERESIS_PX = 24;

export const ORB_BLUR_COLLAPSE_DELAY_MS = 200;
export const ORB_SNAP_DELAY_MS = 1000;
export const LONG_PRESS_DURATION_MS = 500;
export const CONTEXT_MENU_DEDUPE_MS = 700;

/** 截图选区最小边长（CSS 逻辑像素）：小于它视为误触，不提交裁剪。 */
export const SCREENSHOT_MIN_SELECTION_CSS_PX = 8;

export const CHAT_INPUT_MIN_ROWS = 1;
export const CHAT_INPUT_MAX_ROWS = 4;
export const CHAT_AUTO_TITLE_LENGTH = 20;
export const STREAM_COALESCE_TIMER_MS = 32;
/** 单页消息护栏（I46 §7.1）：只在 turn 边界截断，后端页容量另由 `TURNS_PER_PAGE` 控制。 */
export const MESSAGES_PAGE_SIZE = 50;
/** 过程行折叠阈值（I46 §5.4）：达到该条数且已 settled 才允许折叠。1 = 单步也成组。 */
export const PROCESS_COLLAPSE_THRESHOLD = 1;
export const VIRTUAL_SCROLL_THRESHOLD = 100;
export const VIRTUAL_SCROLL_OVERSCAN = 5;
export const SCROLL_LOAD_THRESHOLD_PX = 100;
export const CONTEXT_WARN_THRESHOLD = 0.7;
export const CONTEXT_DANGER_THRESHOLD = 0.9;
export const COMPACTION_THRESHOLD_PERCENT = 80;
export const MAX_SUMMARY_REQUEST_TOKENS = 4096;
export const ORB_HISTORY_LIST_LIMIT = 50;

export const TOOL_DEFAULT_MAX_WIDTH = 640;
export const TOOL_WIDE_MAX_WIDTH = 960;
export const TOOL_CARD_GAP = 12;
export const TOOL_SEARCH_THRESHOLD = 0.3;
export const RECENT_TOOLS_LIMIT = 10;
export const COMMAND_PALETTE_MAX_PER_CATEGORY = 5;
