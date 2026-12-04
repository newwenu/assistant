#![allow(dead_code)]

use assistant_protocol::core::llm::{
    Arguments, AttachmentRef, FilePart, FinishReason, ImagePart, LlmFailure, Message, Part,
    PartDelta, PartKind, ReasoningPart, RetryNotice, Role, StreamEvent, TextPart, ToolCallPart,
    ToolResultPart, Usage,
};
use assistant_protocol::TokenUsageDto;

use crate::base::{ChatMessage, ProviderErrorCode, ToolCall};
use crate::types::chat_delta::{ChatDelta, TokenUsage};
use crate::types::message::{ContentBlock, MessageRole};
use crate::types::unified::{ToolCallCompletion, UnifiedResponse, UnifiedTokenUsage};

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

fn content_block_to_part(block: &ContentBlock) -> Part {
    match block {
        ContentBlock::Text { text } => Part::Text(TextPart { text: text.clone() }),
        ContentBlock::Thinking {
            thinking,
            signature,
        } => Part::Reasoning(ReasoningPart {
            text: thinking.clone(),
            signature: signature.clone(),
        }),
        ContentBlock::Image {
            attachment,
            cached_data,
            file_path,
        } => Part::Image(ImagePart {
            attachment: AttachmentRef {
                id: attachment.attachment_id.clone(),
                media_type: attachment.media_type.clone(),
                bytes: attachment.bytes,
                width: attachment.width,
                height: attachment.height,
                name: attachment.name.clone(),
            },
            cached_data: cached_data.clone(),
            file_path: file_path.clone(),
        }),
        ContentBlock::File {
            attachment,
            cached_data,
            file_path,
        } => Part::File(FilePart {
            attachment: AttachmentRef {
                id: attachment.attachment_id.clone(),
                media_type: None,
                bytes: Some(attachment.bytes),
                width: None,
                height: None,
                name: Some(attachment.name.clone()),
            },
            cached_data: cached_data.clone(),
            file_path: file_path.clone(),
        }),
        ContentBlock::ToolUse { id, name, input } => Part::ToolCall(ToolCallPart {
            id: id.clone(),
            name: name.clone(),
            arguments: Arguments::Raw(input.clone()),
        }),
        ContentBlock::ToolResult { id, output } => Part::ToolResult(ToolResultPart {
            call_id: id.clone(),
            output: output.clone(),
            is_error: false,
        }),
    }
}

fn part_to_content_block(part: &Part) -> ContentBlock {
    match part {
        Part::Text(text) => ContentBlock::Text {
            text: text.text.clone(),
        },
        Part::Reasoning(reasoning) => ContentBlock::Thinking {
            thinking: reasoning.text.clone(),
            signature: reasoning.signature.clone(),
        },
        Part::Image(image) => ContentBlock::Image {
            attachment: crate::types::ImageAttachmentRef {
                attachment_id: image.attachment.id.clone(),
                media_type: image.attachment.media_type.clone(),
                bytes: image.attachment.bytes,
                width: image.attachment.width,
                height: image.attachment.height,
                name: image.attachment.name.clone(),
            },
            cached_data: image.cached_data.clone(),
            file_path: image.file_path.clone(),
        },
        Part::File(file) => ContentBlock::File {
            attachment: crate::types::FileAttachmentRef {
                attachment_id: file.attachment.id.clone(),
                name: file.attachment.name.clone().unwrap_or_default(),
                bytes: file.attachment.bytes.unwrap_or(0),
            },
            cached_data: file.cached_data.clone(),
            file_path: file.file_path.clone(),
        },
        Part::ToolCall(call) => ContentBlock::ToolUse {
            id: call.id.clone(),
            name: call.name.clone(),
            input: call.arguments.as_raw(),
        },
        Part::ToolResult(result) => ContentBlock::ToolResult {
            id: result.call_id.clone(),
            output: result.output.clone(),
        },
    }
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
    let mut index = 0usize;
    if let Some(reasoning) = &response.reasoning_content {
        events.push(StreamEvent::PartStart {
            index,
            kind: PartKind::Reasoning,
        });
        events.push(StreamEvent::PartDelta {
            index,
            delta: PartDelta::Reasoning(reasoning.clone()),
        });
        events.push(StreamEvent::PartEnd { index });
        index += 1;
    }
    if let Some(text) = &response.text {
        events.push(StreamEvent::PartStart {
            index,
            kind: PartKind::Text,
        });
        events.push(StreamEvent::PartDelta {
            index,
            delta: PartDelta::Text(text.clone()),
        });
        events.push(StreamEvent::PartEnd { index });
        index += 1;
    }
    if let Some(tool_call) = &response.tool_call {
        events.push(StreamEvent::PartStart {
            index,
            kind: PartKind::ToolCall,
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
    let finish = finish_of(response);
    if finish.is_some() || usage.is_some() {
        events.push(StreamEvent::MessageEnd {
            finish: finish.unwrap_or(FinishReason::Stop),
            usage,
        });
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
            index: 0,
            delta: PartDelta::Text(text.clone()),
        });
    }
    if let Some(reasoning) = &delta.delta_reasoning {
        events.push(StreamEvent::PartDelta {
            index: 0,
            delta: PartDelta::Reasoning(reasoning.clone()),
        });
    }
    if let Some(arguments) = &delta.delta_tool_call_arguments {
        let index = delta.delta_tool_call_index.unwrap_or(0);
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
        None if usage.is_some() => events.push(StreamEvent::MessageEnd {
            finish: FinishReason::Stop,
            usage,
        }),
        None => {}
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
    use crate::types::message::ImageAttachmentRef;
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
                index: 0,
                kind: PartKind::Reasoning
            }
        ));
        assert!(matches!(
            events[3],
            StreamEvent::PartStart {
                index: 1,
                kind: PartKind::Text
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
