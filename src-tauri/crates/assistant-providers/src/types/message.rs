use assistant_protocol::core::llm::{
    Arguments, AttachmentRef, FilePart, ImagePart, Message, Part, ReasoningPart, TextPart,
    ToolCallPart, ToolResultPart,
};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub enum MessageRole {
    System,
    User,
    Assistant,
    Tool,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct ChatMessage {
    pub role: MessageRole,
    pub content: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool_calls: Option<Vec<crate::types::tool::ToolCall>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool_call_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default)]
    pub is_error: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thinking_signature: Option<String>,
    #[serde(skip)]
    pub content_blocks: Option<Vec<ContentBlock>>,
}

pub fn message_role_from_str(role: &str) -> MessageRole {
    match role {
        "system" => MessageRole::System,
        "assistant" => MessageRole::Assistant,
        "tool" => MessageRole::Tool,
        "user" | "" => MessageRole::User,
        other => {
            // 兜底到 user 是历史行为：`user` 之外的角色一旦漏认，工具结果就会被当成
            // 用户发言发给模型。存量库的 role 取值受控，走到这里说明出现了非预期取值，
            // 必须留痕，否则只会在 wire 上表现为「工具输出变成 user 消息」。
            log::warn!(
                "[providers] 消息角色取值非预期，已按 user 处理: {:?}",
                other
            );
            MessageRole::User
        }
    }
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub enum ContentBlockType {
    Text,
    Image,
    File,
    Thinking,
    ToolUse,
    ToolResult,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct ImageAttachmentRef {
    #[serde(rename = "attachmentId")]
    pub attachment_id: String,
    #[serde(rename = "mediaType", skip_serializing_if = "Option::is_none")]
    pub media_type: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bytes: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub width: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub height: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct FileAttachmentRef {
    #[serde(rename = "attachmentId")]
    pub attachment_id: String,
    pub name: String,
    pub bytes: u64,
}

impl FileAttachmentRef {
    /// 降级为纯文本时使用的占位描述（Provider 转换器与投影共用）。
    pub fn handle_text(&self) -> String {
        format!("[file: {} ({})]", self.name, format_size(self.bytes))
    }
}

fn format_size(bytes: u64) -> String {
    if bytes >= 1_048_576 {
        format!("{:.1} MB", bytes as f64 / 1_048_576.0)
    } else if bytes >= 1024 {
        format!("{:.1} KB", bytes as f64 / 1024.0)
    } else {
        format!("{} B", bytes)
    }
}

#[derive(Serialize, Deserialize, Debug, Clone)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ContentBlock {
    Text {
        text: String,
    },
    Image {
        #[serde(rename = "attachment")]
        attachment: ImageAttachmentRef,
        #[serde(skip_serializing)]
        cached_data: Option<String>,
        #[serde(skip_serializing)]
        file_path: Option<String>,
    },
    File {
        #[serde(rename = "attachment")]
        attachment: FileAttachmentRef,
        #[serde(skip_serializing)]
        cached_data: Option<String>,
        #[serde(skip_serializing)]
        file_path: Option<String>,
    },
    Thinking {
        thinking: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        signature: Option<String>,
    },
    ToolUse {
        #[serde(rename = "tool_use_id")]
        id: String,
        name: String,
        input: String,
    },
    ToolResult {
        #[serde(rename = "tool_use_id")]
        id: String,
        output: String,
    },
}

/// 块 JSON 串 → 线形状块列表。解码统一走 `core::llm::Message` 的入口，
/// 纯文本 / 损坏 JSON / 空数组都返回 `None`（调用方按纯文本原样使用 `content`）。
pub fn parse_content(content: &str) -> Option<Vec<ContentBlock>> {
    Message::parse_stored_parts(content)
        .map(|parts| parts.iter().map(part_to_content_block).collect())
}

/// 线形状块 → 中性 `Part`；运行时缓存字段（`cached_data` / `file_path`）一并带过去。
pub fn content_block_to_part(block: &ContentBlock) -> Part {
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
        }),
    }
}

/// 中性 `Part` → 线形状块。
pub fn part_to_content_block(part: &Part) -> ContentBlock {
    match part {
        Part::Text(text) => ContentBlock::Text {
            text: text.text.clone(),
        },
        Part::Reasoning(reasoning) => ContentBlock::Thinking {
            thinking: reasoning.text.clone(),
            signature: reasoning.signature.clone(),
        },
        Part::Image(image) => ContentBlock::Image {
            attachment: ImageAttachmentRef {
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
            attachment: FileAttachmentRef {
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

/// 统一取数：优先内存缓存 `content_blocks`，否则解析 `content` 里的 JSON 块。
/// 返回 `None` 表示该消息是存量纯文本，调用方应原样使用 `content`。
pub fn blocks_of(m: &ChatMessage) -> Option<Vec<ContentBlock>> {
    m.content_blocks
        .clone()
        .or_else(|| parse_content(&m.content))
}

/// 统一写回：块与 `content` 必须同步更新，否则下游 [`blocks_of`] 会读到旧串。
pub fn set_blocks(m: &mut ChatMessage, blocks: Vec<ContentBlock>) {
    if let Ok(json) = serde_json::to_string(&blocks) {
        m.content = json;
    }
    m.content_blocks = Some(blocks);
}

/// 拼接全部 `Text` 块，供「纯文本出站形状」使用；非文本块不参与。
pub fn plain_text_of(blocks: &[ContentBlock]) -> String {
    blocks
        .iter()
        .filter_map(|b| match b {
            ContentBlock::Text { text } => Some(text.as_str()),
            _ => None,
        })
        .collect::<Vec<_>>()
        .join("\n")
}
