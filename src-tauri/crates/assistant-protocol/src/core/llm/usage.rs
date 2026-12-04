/// 用量：`input` / `output` 为中性命名，映射层负责与各家方言对齐。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Usage {
    pub input_tokens: u32,
    pub output_tokens: u32,
    pub total_tokens: u32,
    pub cache_read_tokens: Option<u32>,
    pub cache_write_tokens: Option<u32>,
    pub reasoning_tokens: Option<u32>,
    pub context_window_tokens: Option<u32>,
}

/// 失败事件载荷：只描述「发生了什么」，权威错误类型仍在 providers 侧。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LlmFailure {
    pub code: String,
    pub message: String,
    pub retryable: bool,
    pub status: Option<u16>,
}
