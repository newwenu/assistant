use assistant_protocol::core::llm::{
    Arguments, FinishReason, LlmFailure, Message, Part, PartDelta, PartKind, RetryNotice, Role,
    StreamEvent, ToolCallHead, ToolCallPart, Usage, REASONING_PART_INDEX, TEXT_PART_INDEX,
    TOOL_PART_INDEX_BASE,
};
use assistant_protocol::{
    CommandErrorCodeDto, ProviderErrorPayloadDto, RetryNotificationDto, TokenUsageDto,
};

use crate::base::{ChatMessage, ProviderError, ProviderErrorCode, ProviderErrorPayload, ToolCall};
use crate::types::chat_delta::{ChatDelta, TokenUsage};
use crate::types::message::{
    content_block_to_part, parse_content, part_to_content_block, MessageRole,
};
use crate::types::unified::{ToolCallCompletion, UnifiedResponse, UnifiedTokenUsage};

pub fn unified_responses_to_events(
    responses: Vec<UnifiedResponse>,
    context_window_tokens: Option<u32>,
) -> Vec<StreamEvent> {
    responses
        .into_iter()
        .flat_map(|r| unified_response_to_events(&r, context_window_tokens))
        .collect()
}

pub fn chat_message_to_core(message: &ChatMessage) -> Message {
    let role = match message.role {
        MessageRole::System => Role::System,
        MessageRole::User => Role::User,
        MessageRole::Assistant => Role::Assistant,
        MessageRole::Tool => Role::Tool,
    };
    let mut core = match &message.content_blocks {
        Some(blocks) => Message {
            role,
            parts: blocks.iter().map(content_block_to_part).collect(),
            tool_call_id: message.tool_call_id.clone(),
            name: message.name.clone(),
            is_error: message.is_error,
            signature: message.thinking_signature.clone(),
        },
        None => {
            let mut core = Message::from_stored_content(role, &message.content);
            core.tool_call_id = message.tool_call_id.clone();
            core.name = message.name.clone();
            core.is_error = message.is_error;
            core.signature = message.thinking_signature.clone();
            core
        }
    };
    if let Some(tool_calls) = &message.tool_calls {
        core.parts.extend(tool_calls.iter().map(|call| {
            Part::ToolCall(ToolCallPart {
                id: call.id.clone(),
                name: call.name.clone(),
                arguments: Arguments::Raw(call.arguments.clone()),
            })
        }));
    }
    core
}

pub fn core_to_chat_message(message: &Message) -> ChatMessage {
    let mut tool_calls = Vec::new();
    let mut parts = Vec::new();
    for part in &message.parts {
        match part {
            Part::ToolCall(call) => tool_calls.push(ToolCall {
                id: call.id.clone(),
                name: call.name.clone(),
                arguments: call.arguments.as_raw(),
            }),
            other => parts.push(other.clone()),
        }
    }
    let content = assistant_protocol::core::llm::message::parts_to_stored_content(&parts);
    let content_blocks = match parts.as_slice() {
        [Part::Text(_)] | [] => None,
        _ => Some(parts.iter().map(part_to_content_block).collect()),
    };
    ChatMessage {
        role: match message.role {
            Role::System => MessageRole::System,
            Role::User => MessageRole::User,
            Role::Assistant => MessageRole::Assistant,
            Role::Tool => MessageRole::Tool,
        },
        content,
        tool_calls: if tool_calls.is_empty() {
            None
        } else {
            Some(tool_calls)
        },
        tool_call_id: message.tool_call_id.clone(),
        name: message.name.clone(),
        is_error: message.is_error,
        thinking_signature: message.signature.clone(),
        content_blocks,
    }
}

/// 出站装配的统一规范化入口：把 `content` 里的块 JSON 一次解码进 `content_blocks`。
///
/// 只预热缓存，**不改写 `content`、不往返 `Message`**：往返会重新编码 JSON 串并丢掉
/// `cached_data` / `file_path` 运行时缓存，破坏「出站块序列逐字节一致」的判据。
/// 下游一律经 [`crate::types::blocks_of`] 读缓存，不再各自解析 `content`。
#[must_use = "返回值是新消息，漏赋值会静默不生效"]
pub fn normalize_chat_message(mut message: ChatMessage) -> ChatMessage {
    if message.content_blocks.is_none() {
        message.content_blocks = parse_content(&message.content);
    }
    message
}

pub fn unified_response_to_events(
    response: &UnifiedResponse,
    context_window_tokens: Option<u32>,
) -> Vec<StreamEvent> {
    let mut events = Vec::new();
    let usage = response
        .usage
        .as_ref()
        .map(|u| unified_usage_to_core(u, context_window_tokens));
    if let Some(reasoning) = &response.reasoning_content {
        events.push(StreamEvent::PartStart {
            index: REASONING_PART_INDEX,
            kind: PartKind::Reasoning,
            tool: None,
        });
        events.push(StreamEvent::PartDelta {
            index: REASONING_PART_INDEX,
            delta: PartDelta::Reasoning(reasoning.clone()),
        });
        events.push(StreamEvent::PartEnd {
            index: REASONING_PART_INDEX,
        });
    }
    if let Some(text) = &response.text {
        events.push(StreamEvent::PartStart {
            index: TEXT_PART_INDEX,
            kind: PartKind::Text,
            tool: None,
        });
        events.push(StreamEvent::PartDelta {
            index: TEXT_PART_INDEX,
            delta: PartDelta::Text(text.clone()),
        });
        events.push(StreamEvent::PartEnd {
            index: TEXT_PART_INDEX,
        });
    }
    if let Some(tool_call) = &response.tool_call {
        let index = TOOL_PART_INDEX_BASE + tool_call.tool_call_index.unwrap_or(0);
        events.push(StreamEvent::PartStart {
            index,
            kind: PartKind::ToolCall,
            tool: Some(ToolCallHead {
                id: tool_call.id.clone(),
                name: tool_call.name.clone(),
            }),
        });
        if let Some(arguments) = &tool_call.arguments {
            let delta = if tool_call.arguments_is_snapshot {
                PartDelta::ArgumentsSnapshot(arguments.clone())
            } else {
                PartDelta::ArgumentsChunk(arguments.clone())
            };
            events.push(StreamEvent::PartDelta { index, delta });
        }
        events.push(StreamEvent::PartEnd { index });
    }
    if matches!(
        response.tool_call_completion,
        Some(ToolCallCompletion::Failed)
    ) {
        events.push(StreamEvent::Failed(LlmFailure {
            code: provider_code_str(ProviderErrorCode::StreamError).to_string(),
            message: "tool call stream failed".to_string(),
            retryable: false,
            status: None,
        }));
        return events;
    }
    match finish_of(response) {
        Some(finish) => events.push(StreamEvent::MessageEnd { finish, usage }),
        None => {
            if let Some(usage) = usage {
                events.push(StreamEvent::Usage(usage));
            }
        }
    }
    events
}

fn finish_of(response: &UnifiedResponse) -> Option<FinishReason> {
    match response.tool_call_completion {
        Some(ToolCallCompletion::OutputLimit) => Some(FinishReason::Length),
        Some(ToolCallCompletion::ContentFiltered) => Some(FinishReason::ContentFiltered),
        Some(ToolCallCompletion::NormalToolUse) => Some(FinishReason::ToolUse),
        Some(ToolCallCompletion::Failed) => Some(FinishReason::Failed),
        Some(ToolCallCompletion::NormalNoToolUse) => Some(finish_from_str(
            response.finish_reason.as_deref().unwrap_or("stop"),
        )),
        Some(ToolCallCompletion::Unknown) | None => {
            response.finish_reason.as_deref().map(finish_from_str)
        }
    }
}

fn finish_from_str(reason: &str) -> FinishReason {
    match reason {
        "stop" | "end_turn" => FinishReason::Stop,
        "length" | "max_tokens" => FinishReason::Length,
        "tool_use" | "tool_calls" => FinishReason::ToolUse,
        "content_filter" | "content_filtered" => FinishReason::ContentFiltered,
        "error" | "failed" => FinishReason::Failed,
        other => FinishReason::Other(other.to_string()),
    }
}

pub fn unified_usage_to_core(
    usage: &UnifiedTokenUsage,
    context_window_tokens: Option<u32>,
) -> Usage {
    Usage {
        input_tokens: usage.prompt_token_count,
        output_tokens: usage.candidates_token_count,
        total_tokens: usage.total_token_count,
        cache_read_tokens: usage.cached_content_token_count,
        cache_write_tokens: usage.cache_creation_token_count,
        reasoning_tokens: usage.reasoning_token_count,
        context_window_tokens,
    }
}

pub fn chat_delta_to_events(
    delta: &ChatDelta,
    context_window_tokens: Option<u32>,
) -> Vec<StreamEvent> {
    let mut events = Vec::new();
    if let Some(retry) = &delta.delta_retry {
        events.push(StreamEvent::Retry(RetryNotice {
            attempt: retry.attempt,
            max_attempts: retry.max_attempts,
            delay_ms: retry.delay_ms,
            message: retry.message.clone(),
            error_code: retry
                .error_code
                .clone()
                .map(|code| provider_code_str(code).to_string()),
        }));
    }
    if let Some(text) = &delta.delta_text {
        events.push(StreamEvent::PartDelta {
            index: TEXT_PART_INDEX,
            delta: PartDelta::Text(text.clone()),
        });
    }
    if let Some(reasoning) = &delta.delta_reasoning {
        events.push(StreamEvent::PartDelta {
            index: REASONING_PART_INDEX,
            delta: PartDelta::Reasoning(reasoning.clone()),
        });
    }
    if let Some(arguments) = &delta.delta_tool_call_arguments {
        let index = TOOL_PART_INDEX_BASE + delta.delta_tool_call_index.unwrap_or(0);
        let head = ToolCallHead {
            id: delta.delta_tool_call_id.clone(),
            name: delta.delta_tool_call_name.clone(),
        };
        if head.id.as_ref().is_some_and(|id| !id.is_empty())
            || head.name.as_ref().is_some_and(|name| !name.is_empty())
        {
            events.push(StreamEvent::PartStart {
                index,
                kind: PartKind::ToolCall,
                tool: Some(head),
            });
        }
        let delta = if delta.delta_tool_call_arguments_is_snapshot {
            PartDelta::ArgumentsSnapshot(arguments.clone())
        } else {
            PartDelta::ArgumentsChunk(arguments.clone())
        };
        events.push(StreamEvent::PartDelta { index, delta });
    }
    let usage = delta
        .usage
        .as_ref()
        .map(|u| token_usage_to_core(u, context_window_tokens));
    match &delta.finish_reason {
        Some(reason) => events.push(StreamEvent::MessageEnd {
            finish: finish_from_str(reason),
            usage,
        }),
        None => {
            if let Some(usage) = usage {
                events.push(StreamEvent::Usage(usage));
            }
        }
    }
    events
}

fn token_usage_to_core(usage: &TokenUsage, context_window_tokens: Option<u32>) -> Usage {
    Usage {
        input_tokens: usage.prompt_tokens,
        output_tokens: usage.completion_tokens,
        total_tokens: usage.total_tokens,
        cache_read_tokens: usage.cache_read_tokens,
        cache_write_tokens: usage.cache_write_tokens,
        reasoning_tokens: usage.reasoning_tokens,
        context_window_tokens,
    }
}

pub fn usage_to_dto(usage: &Usage) -> TokenUsageDto {
    TokenUsageDto {
        prompt_tokens: usage.input_tokens,
        completion_tokens: usage.output_tokens,
        total_tokens: usage.total_tokens,
        cache_read_tokens: usage.cache_read_tokens,
        cache_write_tokens: usage.cache_write_tokens,
        reasoning_tokens: usage.reasoning_tokens,
        context_window_tokens: usage.context_window_tokens,
    }
}

pub fn provider_code_from_str(code: &str) -> ProviderErrorCode {
    match code {
        "ApiKeyMissing" => ProviderErrorCode::ApiKeyMissing,
        "AuthFailed" => ProviderErrorCode::AuthFailed,
        "RateLimited" => ProviderErrorCode::RateLimited,
        "ModelNotFound" => ProviderErrorCode::ModelNotFound,
        "ContextOverflow" => ProviderErrorCode::ContextOverflow,
        "NetworkError" => ProviderErrorCode::NetworkError,
        "Timeout" => ProviderErrorCode::Timeout,
        "ServerError" => ProviderErrorCode::ServerError,
        "RequestRejected" => ProviderErrorCode::RequestRejected,
        "ParseError" => ProviderErrorCode::ParseError,
        "Cancelled" => ProviderErrorCode::Cancelled,
        _ => ProviderErrorCode::StreamError,
    }
}

/// 中性失败事件还原为 provider 侧权威错误类型，供消费层走既有失败分类。
pub fn failure_to_provider_error(failure: &LlmFailure) -> ProviderError {
    let message = failure.message.clone();
    match provider_code_from_str(&failure.code) {
        ProviderErrorCode::ApiKeyMissing => ProviderError::ApiKeyMissing(message),
        ProviderErrorCode::AuthFailed => ProviderError::AuthFailed(message),
        ProviderErrorCode::RateLimited => ProviderError::RateLimited {
            retry_after_ms: None,
        },
        ProviderErrorCode::ModelNotFound => ProviderError::ModelNotFound(message),
        ProviderErrorCode::ContextOverflow => ProviderError::ContextOverflow(message),
        ProviderErrorCode::NetworkError => ProviderError::NetworkError(message),
        ProviderErrorCode::Timeout => ProviderError::Timeout(message),
        ProviderErrorCode::ServerError => ProviderError::ServerError(message),
        ProviderErrorCode::RequestRejected => ProviderError::RequestRejected(message),
        ProviderErrorCode::ParseError => ProviderError::ParseError(message),
        ProviderErrorCode::Cancelled => ProviderError::Cancelled,
        ProviderErrorCode::StreamError | ProviderErrorCode::InternalError => {
            ProviderError::StreamError(message)
        }
    }
}

/// 中性结束原因 → 线上 `finish_reason` 字符串；未知值原样透出，不窄化。
pub fn finish_to_str(finish: &FinishReason) -> String {
    match finish {
        FinishReason::Stop => "stop".to_string(),
        FinishReason::Length => "length".to_string(),
        FinishReason::ToolUse => "tool_use".to_string(),
        FinishReason::ContentFiltered => "content_filter".to_string(),
        FinishReason::Failed => "error".to_string(),
        FinishReason::Other(other) => other.clone(),
    }
}

/// `StreamEvent` 投影出的线上增量字段；`None` 表示该事件不产生线上载荷（部件边界 / 参数片段）。
#[derive(Debug, Clone, Default)]
pub struct StreamEventPayload {
    pub delta_text: Option<String>,
    pub delta_reasoning: Option<String>,
    pub finish_reason: Option<String>,
    pub usage: Option<TokenUsageDto>,
    pub delta_retry: Option<RetryNotificationDto>,
    pub error: Option<ProviderErrorPayloadDto>,
}

/// 投影规则：正文/推理片段 → 增量文本；`MessageEnd` → 结束原因 + 用量；
/// `Retry` / `Failed` → 控制面载荷；部件边界与工具参数片段不进 wire（由工具累积层消费）。
pub fn project_stream_event(event: &StreamEvent) -> Option<StreamEventPayload> {
    match event {
        StreamEvent::PartDelta { delta, .. } => match delta {
            PartDelta::Text(text) => Some(StreamEventPayload {
                delta_text: Some(text.clone()),
                ..Default::default()
            }),
            PartDelta::Reasoning(text) => Some(StreamEventPayload {
                delta_reasoning: Some(text.clone()),
                ..Default::default()
            }),
            PartDelta::ArgumentsChunk(_) | PartDelta::ArgumentsSnapshot(_) => None,
        },
        StreamEvent::MessageEnd { finish, usage } => Some(StreamEventPayload {
            finish_reason: Some(finish_to_str(finish)),
            usage: usage.as_ref().map(usage_to_dto),
            ..Default::default()
        }),
        StreamEvent::Retry(notice) => Some(StreamEventPayload {
            delta_retry: Some(RetryNotificationDto {
                attempt: notice.attempt,
                max_attempts: notice.max_attempts,
                delay_ms: notice.delay_ms,
                message: notice.message.clone(),
                error_code: notice
                    .error_code
                    .as_deref()
                    .map(|code| CommandErrorCodeDto::from(provider_code_from_str(code))),
            }),
            ..Default::default()
        }),
        StreamEvent::Failed(failure) => Some(StreamEventPayload {
            error: Some(
                ProviderErrorPayload {
                    code: provider_code_from_str(&failure.code),
                    message: failure.message.clone(),
                    retry_after_ms: None,
                    retryable: failure.retryable,
                    http_status: failure.status,
                    provider: None,
                    provider_code: None,
                }
                .into(),
            ),
            ..Default::default()
        }),
        StreamEvent::PartStart { .. } | StreamEvent::PartEnd { .. } | StreamEvent::Usage(_) => None,
    }
}

/// 重试通知事件：适配器在等待重试前下发，消费层据此切分 attempt。
pub fn retry_event(
    attempt: u32,
    max_attempts: u32,
    delay_ms: u64,
    message: impl std::fmt::Display,
    error_code: Option<ProviderErrorCode>,
) -> StreamEvent {
    StreamEvent::Retry(RetryNotice {
        attempt,
        max_attempts,
        delay_ms,
        message: message.to_string(),
        error_code: error_code.map(|code| provider_code_str(code).to_string()),
    })
}

/// 结束事件：适配器在流正常收尾但无统一响应可投影时下发。
pub fn finish_event(reason: &str) -> StreamEvent {
    StreamEvent::MessageEnd {
        finish: finish_from_str(reason),
        usage: None,
    }
}

fn provider_code_str(code: ProviderErrorCode) -> &'static str {
    match code {
        ProviderErrorCode::ApiKeyMissing => "ApiKeyMissing",
        ProviderErrorCode::AuthFailed => "AuthFailed",
        ProviderErrorCode::RateLimited => "RateLimited",
        ProviderErrorCode::ModelNotFound => "ModelNotFound",
        ProviderErrorCode::ContextOverflow => "ContextOverflow",
        ProviderErrorCode::NetworkError => "NetworkError",
        ProviderErrorCode::Timeout => "Timeout",
        ProviderErrorCode::ServerError => "ServerError",
        ProviderErrorCode::RequestRejected => "RequestRejected",
        ProviderErrorCode::ParseError => "ParseError",
        ProviderErrorCode::Cancelled => "Cancelled",
        ProviderErrorCode::StreamError => "StreamError",
        ProviderErrorCode::InternalError => "InternalError",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::chat_delta::RetryNotification;
    use crate::types::message::{ContentBlock, ImageAttachmentRef};
    use serde_json::Value;

    fn plain(content: &str) -> ChatMessage {
        ChatMessage {
            role: MessageRole::User,
            content: content.to_string(),
            tool_calls: None,
            tool_call_id: None,
            name: None,
            is_error: false,
            thinking_signature: None,
            content_blocks: None,
        }
    }

    #[test]
    fn plain_text_message_roundtrip() {
        let original = plain("hello");
        let core = chat_message_to_core(&original);
        assert_eq!(core.parts.len(), 1);
        assert!(matches!(&core.parts[0], Part::Text(text) if text.text == "hello"));
        let back = core_to_chat_message(&core);
        assert_eq!(back.content, "hello");
        assert!(back.content_blocks.is_none());
        assert_eq!(back.role, MessageRole::User);
    }

    #[test]
    fn stored_block_message_roundtrip_keeps_block_sequence() {
        let stored = concat!(
            r#"[{"type":"text","text":"hi"},"#,
            r#"{"type":"thinking","thinking":"why","signature":"sig"},"#,
            r#"{"type":"image","attachment":{"attachmentId":"a1","mediaType":"image/png","bytes":10,"width":2,"height":3}},"#,
            r#"{"type":"tool_result","tool_use_id":"t1","output":"ok"}]"#
        );
        let original = plain(stored);
        let core = chat_message_to_core(&original);
        assert_eq!(core.parts.len(), 4);
        let back = core_to_chat_message(&core);
        let expected: Value = serde_json::from_str(stored).unwrap();
        let actual: Value = serde_json::from_str(&back.content).unwrap();
        assert_eq!(actual, expected);
        let blocks = back.content_blocks.expect("多部件消息保留块缓存");
        assert_eq!(blocks.len(), 4);
        let blocks_value = serde_json::to_value(&blocks).unwrap();
        assert_eq!(blocks_value, expected);
    }

    #[test]
    fn image_block_keeps_runtime_cache_slots() {
        let blocks = vec![
            ContentBlock::Text {
                text: "see image".to_string(),
            },
            ContentBlock::Image {
                attachment: ImageAttachmentRef {
                    attachment_id: "a1".to_string(),
                    media_type: Some("image/png".to_string()),
                    bytes: Some(5),
                    width: Some(1),
                    height: Some(1),
                    name: Some("pic.png".to_string()),
                },
                cached_data: Some("data:image/png;base64,xx".to_string()),
                file_path: Some("/tmp/pic.png".to_string()),
            },
        ];
        let mut original = plain("");
        original.content_blocks = Some(blocks);
        let core = chat_message_to_core(&original);
        let back = core_to_chat_message(&core);
        let restored = back.content_blocks.expect("块缓存直通");
        match &restored[1] {
            ContentBlock::Image {
                cached_data,
                file_path,
                ..
            } => {
                assert_eq!(cached_data.as_deref(), Some("data:image/png;base64,xx"));
                assert_eq!(file_path.as_deref(), Some("/tmp/pic.png"));
            }
            other => panic!("第二个块应为 Image: {other:?}"),
        }
    }

    #[test]
    fn tool_calls_roundtrip() {
        let mut original = plain("");
        original.role = MessageRole::Assistant;
        original.tool_calls = Some(vec![ToolCall {
            id: "call_1".to_string(),
            name: "search".to_string(),
            arguments: r#"{"q":"rust"}"#.to_string(),
        }]);
        let core = chat_message_to_core(&original);
        assert!(
            core.parts
                .iter()
                .any(|part| matches!(part, Part::ToolCall(_))),
            "工具调用应作为 ToolCall 部件进入 parts: {:?}",
            core.parts
        );
        let back = core_to_chat_message(&core);
        let calls = back.tool_calls.expect("工具调用直通");
        assert_eq!(calls.len(), 1);
        assert_eq!(calls[0].id, "call_1");
        assert_eq!(calls[0].arguments, r#"{"q":"rust"}"#);
    }

    #[test]
    fn unified_response_events_follow_part_order() {
        let response = UnifiedResponse {
            reasoning_content: Some("think".to_string()),
            text: Some("hello".to_string()),
            finish_reason: Some("stop".to_string()),
            usage: Some(UnifiedTokenUsage {
                prompt_token_count: 10,
                candidates_token_count: 5,
                total_token_count: 15,
                reasoning_token_count: Some(2),
                cached_content_token_count: Some(3),
                cache_creation_token_count: Some(1),
            }),
            ..Default::default()
        };
        let events = unified_response_to_events(&response, Some(200_000));
        assert_eq!(events.len(), 7);
        assert!(matches!(
            events[0],
            StreamEvent::PartStart {
                index: REASONING_PART_INDEX,
                kind: PartKind::Reasoning,
                ..
            }
        ));
        assert!(matches!(
            events[3],
            StreamEvent::PartStart {
                index: TEXT_PART_INDEX,
                kind: PartKind::Text,
                ..
            }
        ));
        match &events[6] {
            StreamEvent::MessageEnd { finish, usage } => {
                assert_eq!(*finish, FinishReason::Stop);
                let usage = usage.expect("用量随结束事件下传");
                assert_eq!(usage.input_tokens, 10);
                assert_eq!(usage.output_tokens, 5);
                assert_eq!(usage.total_tokens, 15);
                assert_eq!(usage.cache_read_tokens, Some(3));
                assert_eq!(usage.cache_write_tokens, Some(1));
                assert_eq!(usage.reasoning_tokens, Some(2));
                assert_eq!(usage.context_window_tokens, Some(200_000));
            }
            other => panic!("末事件应为 MessageEnd: {other:?}"),
        }
    }

    #[test]
    fn unified_response_failed_completion_emits_failed_event() {
        let response = UnifiedResponse {
            text: Some("partial".to_string()),
            tool_call_completion: Some(ToolCallCompletion::Failed),
            ..Default::default()
        };
        let events = unified_response_to_events(&response, None);
        assert!(matches!(events.last(), Some(StreamEvent::Failed(_))));
        assert!(!events
            .iter()
            .any(|event| matches!(event, StreamEvent::MessageEnd { .. })));
    }

    #[test]
    fn chat_delta_retry_and_finish_map_to_events() {
        let delta = ChatDelta {
            delta_retry: Some(RetryNotification {
                attempt: 1,
                max_attempts: 3,
                delay_ms: 100,
                message: "boom".to_string(),
                error_code: Some(ProviderErrorCode::RateLimited),
            }),
            finish_reason: Some("length".to_string()),
            usage: Some(TokenUsage {
                prompt_tokens: 4,
                completion_tokens: 2,
                total_tokens: 6,
                ..Default::default()
            }),
            ..Default::default()
        };
        let events = chat_delta_to_events(&delta, None);
        assert_eq!(events.len(), 2);
        match &events[0] {
            StreamEvent::Retry(notice) => {
                assert_eq!(notice.attempt, 1);
                assert_eq!(notice.max_attempts, 3);
                assert_eq!(notice.error_code.as_deref(), Some("RateLimited"));
            }
            other => panic!("首个事件应为 Retry: {other:?}"),
        }
        match &events[1] {
            StreamEvent::MessageEnd { finish, usage } => {
                assert_eq!(*finish, FinishReason::Length);
                let usage = usage.expect("用量随结束事件下传");
                assert_eq!(usage.input_tokens, 4);
                assert_eq!(usage.output_tokens, 2);
            }
            other => panic!("末事件应为 MessageEnd: {other:?}"),
        }
    }

    #[test]
    fn usage_projects_to_wire_dto() {
        let usage = Usage {
            input_tokens: 7,
            output_tokens: 3,
            total_tokens: 10,
            cache_read_tokens: Some(2),
            cache_write_tokens: Some(1),
            reasoning_tokens: Some(4),
            context_window_tokens: Some(100),
        };
        let dto = usage_to_dto(&usage);
        assert_eq!(dto.prompt_tokens, 7);
        assert_eq!(dto.completion_tokens, 3);
        assert_eq!(dto.total_tokens, 10);
        assert_eq!(dto.cache_read_tokens, Some(2));
        assert_eq!(dto.cache_write_tokens, Some(1));
        assert_eq!(dto.reasoning_tokens, Some(4));
        assert_eq!(dto.context_window_tokens, Some(100));
    }
}
