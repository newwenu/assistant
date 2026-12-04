use crate::base::{ChatMessage, MessageRole};
use crate::types::{blocks_of, plain_text_of, ContentBlock, ToolSpec};
use serde_json::{json, Value};

/// 目标端点：两条端点共用 `convert_messages`，但原生附件 part 形状不同。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum OpenAiTarget {
    ChatCompletions,
    Responses,
}

pub(crate) fn role_str(role: &MessageRole) -> &'static str {
    match role {
        MessageRole::System => "system",
        MessageRole::User => "user",
        MessageRole::Assistant => "assistant",
        MessageRole::Tool => "tool",
    }
}

fn text_part(target: OpenAiTarget, text: String) -> Value {
    match target {
        OpenAiTarget::ChatCompletions => json!({ "type": "text", "text": text }),
        OpenAiTarget::Responses => json!({ "type": "input_text", "text": text }),
    }
}

fn convert_content_block(block: &ContentBlock, target: OpenAiTarget) -> Option<Value> {
    match block {
        ContentBlock::Text { text } => Some(text_part(target, text.clone())),
        ContentBlock::Image {
            attachment,
            cached_data,
            ..
        } => {
            let mt = attachment.media_type.as_deref().unwrap_or("image/png");
            let Some(data) = cached_data.as_deref().filter(|d| !d.is_empty()) else {
                // 缺少 bytes 时降级为文本，避免发出 `data:...;base64,` 空 URI 触发 API 报错
                return Some(text_part(
                    target,
                    format!(
                        "[image unavailable: {}]",
                        attachment.name.as_deref().unwrap_or("unknown")
                    ),
                ));
            };
            let url = format!("data:{};base64,{}", mt, data);
            Some(match target {
                OpenAiTarget::ChatCompletions => json!({
                    "type": "image_url",
                    "image_url": { "url": url }
                }),
                OpenAiTarget::Responses => json!({
                    "type": "input_image",
                    "image_url": url
                }),
            })
        }
        ContentBlock::File {
            attachment,
            cached_data,
            ..
        } => {
            let is_pdf = attachment.name.to_ascii_lowercase().ends_with(".pdf");
            let data = cached_data.as_deref().filter(|d| !d.is_empty());
            match (target, is_pdf, data) {
                (OpenAiTarget::Responses, true, Some(data)) => Some(json!({
                    "type": "input_file",
                    "file_data": format!("data:application/pdf;base64,{}", data),
                    "filename": attachment.name,
                })),
                (_, true, Some(_)) => {
                    // Chat Completions 没有原生 PDF 字段；正常情况下 project_files
                    // 已按端点能力跳过 rehydrate，这里只兜底并明确告警。
                    log::warn!(
                        "[openai] PDF 端点不支持原生附件，已降级为占位文本: {}",
                        attachment.name
                    );
                    Some(text_part(target, attachment.handle_text()))
                }
                _ => Some(text_part(target, attachment.handle_text())),
            }
        }
        // Thinking / ToolUse / ToolResult 由 ChatMessage 的专用字段承载，
        // 不进入 content parts；返回 None 避免产出空对象。
        _ => None,
    }
}

fn build_content(m: &ChatMessage, target: OpenAiTarget) -> Value {
    let blocks = blocks_of(m);
    let has_media = blocks
        .as_ref()
        .map(|b| {
            b.iter().any(|block| {
                matches!(
                    block,
                    ContentBlock::Image { .. } | ContentBlock::File { .. }
                )
            })
        })
        .unwrap_or(false);

    if let (true, Some(blocks)) = (has_media, blocks.as_ref()) {
        let parts: Vec<Value> = blocks
            .iter()
            .filter_map(|block| convert_content_block(block, target))
            .collect();
        if !parts.is_empty() {
            return json!(parts);
        }
    }

    // 无媒体时保持字符串形状（部分第三方兼容端点只接受字符串 content）；
    // 正文一律从块里取纯文本，避免把 ContentBlock JSON 字面量发给模型。
    json!(text_content(m))
}

/// 消息正文的纯文本视图：有内容块时拼接文本块，否则原样返回 `content`。
fn text_content(m: &ChatMessage) -> String {
    match blocks_of(m) {
        Some(blocks) => plain_text_of(&blocks),
        None => m.content.clone(),
    }
}

fn content_is_empty(content: &Value) -> bool {
    match content {
        Value::String(text) => text.trim().is_empty(),
        Value::Array(parts) => parts.is_empty(),
        Value::Null => true,
        _ => false,
    }
}

pub(crate) fn convert_tools(tools: &[ToolSpec]) -> Vec<Value> {
    tools
        .iter()
        .map(|tool| {
            json!({
                "type": "function",
                "function": {
                    "name": tool.name,
                    "description": tool.description,
                    "parameters": tool.input_schema
                }
            })
        })
        .collect()
}

/// 出站工具参数必须是合法 JSON 文本：OpenAI 侧会二次解析，非法即整请求 400。
///
/// 历史里可能存有流式中断留下的截断片段（`{"path":`），一旦原样重放，该会话每一轮都会被
/// 拒绝且无法靠重试恢复。这里与 Anthropic / Gemini 同一口径降级为 `{}`，让坏行自愈；
/// 合法参数原样下发，保持字节稳定（利于 prompt 缓存命中）。
fn tool_arguments_json(arguments: &str) -> String {
    if arguments.trim().is_empty() {
        return "{}".to_string();
    }
    match serde_json::from_str::<Value>(arguments) {
        Ok(Value::Object(_)) => arguments.to_string(),
        _ => {
            log::warn!(
                "[openai] 工具参数不是合法 JSON 对象，已降级为 {{}}: len={}",
                arguments.len()
            );
            "{}".to_string()
        }
    }
}

/// 空工具结果的出站占位：`/responses` 的 `function_call_output` 不允许空 `output`。
const EMPTY_TOOL_OUTPUT: &str = "(空结果)";

pub(crate) fn convert_messages(messages: &[ChatMessage], target: OpenAiTarget) -> Vec<Value> {
    match target {
        // `/responses` 的 `input` 是 item 数组：工具调用与工具结果各有独立 item 类型，
        // 且任何 message item 的 `content` 不能为空（否则整请求 400），必须单独构造。
        OpenAiTarget::Responses => responses_input_items(messages),
        OpenAiTarget::ChatCompletions => messages.iter().map(chat_completion_message).collect(),
    }
}

fn chat_completion_message(m: &ChatMessage) -> Value {
    match m.role {
        MessageRole::Tool => {
            let tool_call_id = m.tool_call_id.as_deref().unwrap_or("");
            json!({
                "role": "tool",
                "tool_call_id": tool_call_id,
                "content": m.content
            })
        }
        MessageRole::Assistant if m.tool_calls.is_some() => {
            let tool_calls: Vec<Value> = m
                .tool_calls
                .as_ref()
                .map(|calls| {
                    calls
                        .iter()
                        .map(|tc| {
                            json!({
                                "id": tc.id,
                                "type": "function",
                                "function": {
                                    "name": tc.name,
                                    "arguments": tool_arguments_json(&tc.arguments)
                                }
                            })
                        })
                        .collect()
                })
                .unwrap_or_default();
            json!({
                "role": "assistant",
                "content": if m.content.is_empty() { Value::Null } else { json!(m.content) },
                "tool_calls": tool_calls
            })
        }
        _ => {
            json!({
                "role": role_str(&m.role),
                "content": build_content(m, OpenAiTarget::ChatCompletions)
            })
        }
    }
}

/// Responses 端点的 `input` item 序列：消息是 `message` item，工具调用是 `function_call`
/// item，工具结果是 `function_call_output` item。
///
/// 与 Chat Completions 的差别不只是字段名：`role = "tool"` 与 `tool_calls` 数组在
/// `/responses` 上都不是合法输入，且空 `content` 的 message item 会被直接拒绝
/// （`input: Message content cannot be empty`）。因此这里逐条按 item 语义重排：
/// 只有工具调用的 assistant 轮次只产出 `function_call` item，不再补空 content 的 message。
fn responses_input_items(messages: &[ChatMessage]) -> Vec<Value> {
    let mut items: Vec<Value> = Vec::with_capacity(messages.len());

    for m in messages {
        match m.role {
            MessageRole::Tool => {
                let call_id = m.tool_call_id.as_deref().unwrap_or("");
                let output = if m.content.trim().is_empty() {
                    EMPTY_TOOL_OUTPUT.to_string()
                } else {
                    m.content.clone()
                };
                items.push(json!({
                    "type": "function_call_output",
                    "call_id": call_id,
                    "output": output,
                }));
            }
            MessageRole::Assistant => {
                let text = text_content(m);
                if !text.trim().is_empty() {
                    items.push(json!({ "role": "assistant", "content": text }));
                }
                if let Some(calls) = m.tool_calls.as_ref() {
                    for tc in calls {
                        items.push(json!({
                            "type": "function_call",
                            "call_id": tc.id,
                            "name": tc.name,
                            "arguments": tool_arguments_json(&tc.arguments),
                        }));
                    }
                }
            }
            _ => {
                let content = build_content(m, OpenAiTarget::Responses);
                if content_is_empty(&content) {
                    // 空消息在 Responses 上无法表达（没有「空 content」的合法 item），
                    // 直接不下发，避免整请求被拒。
                    log::warn!(
                        "[openai] /responses 输入存在空 content 的消息，已跳过: role={:?}",
                        m.role
                    );
                    continue;
                }
                items.push(json!({
                    "role": role_str(&m.role),
                    "content": content
                }));
            }
        }
    }

    items
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::base::MessageRole;
    use crate::types::{FileAttachmentRef, ImageAttachmentRef};

    fn message(role: MessageRole, blocks: Vec<ContentBlock>) -> ChatMessage {
        ChatMessage {
            role,
            content: "{}".to_string(),
            tool_calls: None,
            tool_call_id: None,
            name: None,
            is_error: false,
            thinking_signature: None,
            content_blocks: Some(blocks),
        }
    }

    fn text(text: &str) -> ContentBlock {
        ContentBlock::Text {
            text: text.to_string(),
        }
    }

    fn image() -> ContentBlock {
        ContentBlock::Image {
            attachment: ImageAttachmentRef {
                attachment_id: "a.png".to_string(),
                media_type: Some("image/png".to_string()),
                bytes: Some(1),
                width: Some(1),
                height: Some(1),
                name: Some("a.png".to_string()),
            },
            cached_data: Some("AAAA".to_string()),
            file_path: None,
        }
    }

    fn file(name: &str, cached: Option<&str>) -> ContentBlock {
        ContentBlock::File {
            attachment: FileAttachmentRef {
                attachment_id: "a.pdf".to_string(),
                name: name.to_string(),
                bytes: 1024,
            },
            cached_data: cached.map(str::to_string),
            file_path: None,
        }
    }

    #[test]
    fn chat_completions_text_and_image_shapes() {
        let msg = message(MessageRole::User, vec![text("hi"), image()]);
        let out = convert_messages(&[msg], OpenAiTarget::ChatCompletions);
        let parts = out[0]["content"].as_array().unwrap();
        assert_eq!(parts[0]["type"], json!("text"));
        assert_eq!(parts[1]["type"], json!("image_url"));
        assert!(parts[1]["image_url"]["url"].is_string());
    }

    #[test]
    fn responses_text_and_image_shapes() {
        let msg = message(MessageRole::User, vec![text("hi"), image()]);
        let out = convert_messages(&[msg], OpenAiTarget::Responses);
        let parts = out[0]["content"].as_array().unwrap();
        assert_eq!(parts[0]["type"], json!("input_text"));
        assert_eq!(parts[1]["type"], json!("input_image"));
        assert!(parts[1]["image_url"].is_string());
    }

    #[test]
    fn responses_pdf_becomes_input_file() {
        let msg = message(MessageRole::User, vec![file("a.pdf", Some("AAAA"))]);
        let out = convert_messages(&[msg], OpenAiTarget::Responses);
        let parts = out[0]["content"].as_array().unwrap();
        assert_eq!(parts[0]["type"], json!("input_file"));
        assert!(parts[0]["file_data"]
            .as_str()
            .unwrap()
            .starts_with("data:application/pdf;base64,"));
        assert_eq!(parts[0]["filename"], json!("a.pdf"));
    }

    #[test]
    fn chat_completions_pdf_degrades_to_text() {
        let msg = message(MessageRole::User, vec![file("a.pdf", Some("AAAA"))]);
        let out = convert_messages(&[msg], OpenAiTarget::ChatCompletions);
        let parts = out[0]["content"].as_array().unwrap();
        assert_eq!(parts[0]["type"], json!("text"));
        assert_eq!(parts[0]["text"], json!("[file: a.pdf (1.0 KB)]"));
    }

    #[test]
    fn pdf_without_cache_degrades_to_text() {
        let msg = message(MessageRole::User, vec![file("a.pdf", None)]);
        let out = convert_messages(&[msg], OpenAiTarget::Responses);
        let parts = out[0]["content"].as_array().unwrap();
        assert_eq!(parts[0]["type"], json!("input_text"));
    }

    #[test]
    fn non_pdf_file_always_text() {
        let msg = message(MessageRole::User, vec![file("a.txt", Some("AAAA"))]);
        let out = convert_messages(&[msg], OpenAiTarget::Responses);
        let parts = out[0]["content"].as_array().unwrap();
        assert_eq!(parts[0]["type"], json!("input_text"));
    }

    #[test]
    fn unsupported_blocks_are_skipped_not_empty_objects() {
        let msg = message(
            MessageRole::User,
            vec![
                text("hi"),
                ContentBlock::Thinking {
                    thinking: "t".to_string(),
                    signature: None,
                },
            ],
        );
        let out = convert_messages(&[msg], OpenAiTarget::ChatCompletions);
        // 纯文本块走字符串形状：Thinking 块不进入出站内容，也不会产出空对象
        assert_eq!(out[0]["content"], json!("hi"));
    }

    #[test]
    fn json_text_block_array_is_sent_as_plain_string() {
        let msg = ChatMessage {
            role: MessageRole::User,
            content: r#"[{"type":"text","text":"你好"}]"#.to_string(),
            tool_calls: None,
            tool_call_id: None,
            name: None,
            is_error: false,
            thinking_signature: None,
            content_blocks: None,
        };
        let out = convert_messages(&[msg], OpenAiTarget::ChatCompletions);
        assert_eq!(out[0]["content"], json!("你好"));
        assert!(!out[0]["content"].as_str().unwrap().contains("\"type\""));
    }

    #[test]
    fn second_round_tool_history_is_well_formed() {
        let assistant = ChatMessage {
            role: MessageRole::Assistant,
            content: String::new(),
            tool_calls: Some(vec![crate::base::ToolCall {
                id: "call_1".to_string(),
                name: "read_file".to_string(),
                arguments: r#"{"path":"a.txt"}"#.to_string(),
            }]),
            tool_call_id: None,
            name: None,
            is_error: false,
            thinking_signature: None,
            content_blocks: None,
        };
        let tool_result = ChatMessage {
            role: MessageRole::Tool,
            content: "file body".to_string(),
            tool_calls: None,
            tool_call_id: Some("call_1".to_string()),
            name: Some("read_file".to_string()),
            is_error: false,
            thinking_signature: None,
            content_blocks: None,
        };
        let out = convert_messages(&[assistant, tool_result], OpenAiTarget::ChatCompletions);
        assert_eq!(out[0]["role"], json!("assistant"));
        assert_eq!(out[0]["tool_calls"][0]["id"], json!("call_1"));
        assert_eq!(out[0]["tool_calls"][0]["type"], json!("function"));
        assert_eq!(
            out[0]["tool_calls"][0]["function"]["arguments"],
            json!(r#"{"path":"a.txt"}"#)
        );
        assert_eq!(out[1]["role"], json!("tool"));
        assert_eq!(out[1]["tool_call_id"], json!("call_1"));
        assert_eq!(out[1]["content"], json!("file body"));
    }

    #[test]
    fn invalid_tool_arguments_fall_back_to_empty_object_string() {
        let assistant = ChatMessage {
            role: MessageRole::Assistant,
            content: String::new(),
            tool_calls: Some(vec![crate::base::ToolCall {
                id: "call_1".to_string(),
                name: "read_file".to_string(),
                arguments: r#"{"path":"#.to_string(),
            }]),
            tool_call_id: None,
            name: None,
            is_error: true,
            thinking_signature: None,
            content_blocks: None,
        };
        let out = convert_messages(&[assistant], OpenAiTarget::ChatCompletions);
        let sent = out[0]["tool_calls"][0]["function"]["arguments"]
            .as_str()
            .expect("arguments 必须是字符串");
        assert_eq!(sent, "{}");
        assert!(serde_json::from_str::<Value>(sent).is_ok());
    }

    #[test]
    fn empty_tool_arguments_fall_back_to_empty_object_string() {
        let assistant = ChatMessage {
            role: MessageRole::Assistant,
            content: String::new(),
            tool_calls: Some(vec![crate::base::ToolCall {
                id: "call_1".to_string(),
                name: "read_file".to_string(),
                arguments: "   ".to_string(),
            }]),
            tool_call_id: None,
            name: None,
            is_error: false,
            thinking_signature: None,
            content_blocks: None,
        };
        let out = convert_messages(&[assistant], OpenAiTarget::Responses);
        assert_eq!(out[0]["type"], json!("function_call"));
        assert_eq!(out[0]["arguments"], json!("{}"));
    }

    #[test]
    fn responses_tool_history_becomes_function_call_items() {
        let assistant = ChatMessage {
            role: MessageRole::Assistant,
            content: String::new(),
            tool_calls: Some(vec![crate::base::ToolCall {
                id: "call_1".to_string(),
                name: "read_file".to_string(),
                arguments: r#"{"path":"a.txt"}"#.to_string(),
            }]),
            tool_call_id: None,
            name: None,
            is_error: false,
            thinking_signature: None,
            content_blocks: None,
        };
        let tool_result = ChatMessage {
            role: MessageRole::Tool,
            content: "file body".to_string(),
            tool_calls: None,
            tool_call_id: Some("call_1".to_string()),
            name: Some("read_file".to_string()),
            is_error: false,
            thinking_signature: None,
            content_blocks: None,
        };
        let out = convert_messages(&[assistant, tool_result], OpenAiTarget::Responses);
        // 只有工具调用的 assistant 轮次不产出空 content 的 message item
        assert_eq!(out.len(), 2);
        assert_eq!(out[0]["type"], json!("function_call"));
        assert_eq!(out[0]["call_id"], json!("call_1"));
        assert_eq!(out[0]["name"], json!("read_file"));
        assert_eq!(out[0]["arguments"], json!(r#"{"path":"a.txt"}"#));
        assert!(out[0].get("tool_calls").is_none());
        assert_eq!(out[1]["type"], json!("function_call_output"));
        assert_eq!(out[1]["call_id"], json!("call_1"));
        assert_eq!(out[1]["output"], json!("file body"));
        assert!(out[1].get("role").is_none());
    }

    #[test]
    fn responses_assistant_with_text_and_tool_call_keeps_message_item() {
        let assistant = ChatMessage {
            role: MessageRole::Assistant,
            content: "我来读一下".to_string(),
            tool_calls: Some(vec![crate::base::ToolCall {
                id: "call_1".to_string(),
                name: "read_file".to_string(),
                arguments: r#"{"path":"a.txt"}"#.to_string(),
            }]),
            tool_call_id: None,
            name: None,
            is_error: false,
            thinking_signature: None,
            content_blocks: None,
        };
        let out = convert_messages(&[assistant], OpenAiTarget::Responses);
        assert_eq!(out[0]["role"], json!("assistant"));
        assert_eq!(out[0]["content"], json!("我来读一下"));
        assert_eq!(out[1]["type"], json!("function_call"));
    }

    #[test]
    fn responses_drops_empty_message_items() {
        let empty_user = ChatMessage {
            role: MessageRole::User,
            content: "   ".to_string(),
            tool_calls: None,
            tool_call_id: None,
            name: None,
            is_error: false,
            thinking_signature: None,
            content_blocks: None,
        };
        let empty_assistant = ChatMessage {
            role: MessageRole::Assistant,
            content: String::new(),
            tool_calls: None,
            tool_call_id: None,
            name: None,
            is_error: false,
            thinking_signature: None,
            content_blocks: None,
        };
        let out = convert_messages(&[empty_user, empty_assistant], OpenAiTarget::Responses);
        assert!(out.is_empty());
    }

    #[test]
    fn convert_tools_wraps_spec_into_function_shape() {
        let tools = vec![ToolSpec {
            name: "search".to_string(),
            description: "search the web".to_string(),
            input_schema: json!({ "type": "object", "properties": { "q": { "type": "string" } } }),
        }];
        let converted = convert_tools(&tools);
        assert_eq!(converted.len(), 1);
        assert_eq!(converted[0]["type"], json!("function"));
        assert_eq!(converted[0]["function"]["name"], json!("search"));
        assert_eq!(
            converted[0]["function"]["description"],
            json!("search the web")
        );
        assert_eq!(
            converted[0]["function"]["parameters"]["properties"]["q"]["type"],
            json!("string")
        );
        assert!(converted[0].get("name").is_none());
    }
}
