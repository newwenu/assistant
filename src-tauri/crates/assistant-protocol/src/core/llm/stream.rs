use super::usage::{LlmFailure, Usage};

/// 部件序号：由 provider 适配器分配，同一 `index` 的增量按到达顺序拼接。
pub type PartIndex = usize;

/// 正文部件固定占用该序号（正文流不跨 chunk 分组，序号只需稳定）。
pub const TEXT_PART_INDEX: PartIndex = 0;
/// 推理部件固定占用该序号。
pub const REASONING_PART_INDEX: PartIndex = 1;
/// 工具调用部件序号基址：`基址 + provider 工具序号`，避免与正文/推理序号撞车。
///
/// 工具序号必须在整条流内稳定（OpenAI `tool_calls[].index`、Gemini `part_index`、
/// Anthropic content block 序号），否则跨 chunk 的片段会被分到不同槽。
pub const TOOL_PART_INDEX_BASE: PartIndex = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PartKind {
    Text,
    Reasoning,
    Image,
    File,
    ToolCall,
    ToolResult,
}

#[derive(Debug, Clone, PartialEq)]
pub enum PartDelta {
    Text(String),
    Reasoning(String),
    ArgumentsChunk(String),
    ArgumentsSnapshot(String),
}

/// `Other` 承载 provider 自定义结束原因，调用方不得窄化。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FinishReason {
    Stop,
    Length,
    ToolUse,
    ContentFiltered,
    Failed,
    Other(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RetryNotice {
    pub attempt: u32,
    pub max_attempts: u32,
    pub delay_ms: u64,
    pub message: String,
    pub error_code: Option<String>,
}

/// 工具调用部件开启时的身份声明。`id` 缺失（部分方言只给快照）时由折叠层按 `index` 合成。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ToolCallHead {
    pub id: Option<String>,
    pub name: Option<String>,
}

/// 控制面事件与数据面事件同层但为独立变体，消费方必须显式匹配。
#[derive(Debug, Clone, PartialEq)]
pub enum StreamEvent {
    PartStart {
        index: PartIndex,
        kind: PartKind,
        /// 仅 `kind == ToolCall` 时由适配器给出，其余恒 `None`。
        tool: Option<ToolCallHead>,
    },
    PartDelta {
        index: PartIndex,
        delta: PartDelta,
    },
    PartEnd {
        index: PartIndex,
    },
    /// 用量上报但流尚未结束（如 Anthropic `message_start`）；不得据此终止消费。
    Usage(Usage),
    MessageEnd {
        finish: FinishReason,
        usage: Option<Usage>,
    },
    Retry(RetryNotice),
    Failed(LlmFailure),
}
