use super::usage::{LlmFailure, Usage};

/// 部件序号：由 provider 适配器分配，同一 `index` 的增量按到达顺序拼接。
pub type PartIndex = usize;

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

/// 控制面事件与数据面事件同层但为独立变体，消费方必须显式匹配。
#[derive(Debug, Clone, PartialEq)]
pub enum StreamEvent {
    PartStart {
        index: PartIndex,
        kind: PartKind,
    },
    PartDelta {
        index: PartIndex,
        delta: PartDelta,
    },
    PartEnd {
        index: PartIndex,
    },
    MessageEnd {
        finish: FinishReason,
        usage: Option<Usage>,
    },
    Retry(RetryNotice),
    Failed(LlmFailure),
}
