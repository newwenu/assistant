use serde_json::{json, Value};

use super::part::{
    Arguments, AttachmentRef, FilePart, ImagePart, Part, ReasoningPart, TextPart, ToolCallPart,
    ToolResultPart,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    System,
    User,
    Assistant,
    Tool,
}

/// 不设 `content: String`：纯文本即单个 `Part::Text`。
#[derive(Debug, Clone, PartialEq)]
pub struct Message {
    pub role: Role,
    pub parts: Vec<Part>,
    pub tool_call_id: Option<String>,
    pub name: Option<String>,
    pub is_error: bool,
    pub signature: Option<String>,
}

impl Message {
    /// 磁盘 `content` 列 → parts。块 JSON 串解析失败或为空时整体降级为单个 `Text`。
    pub fn from_stored_content(role: Role, content: &str) -> Self {
        Self {
            role,
            parts: parse_blocks(content).unwrap_or_else(|| {
                vec![Part::Text(TextPart {
                    text: content.to_string(),
                })]
            }),
            tool_call_id: None,
            name: None,
            is_error: false,
            signature: None,
        }
    }

    /// parts → 磁盘 `content` 列。单个 `Text` 输出纯文本，其余输出块 JSON 串。
    pub fn to_stored_content(&self) -> String {
        parts_to_stored_content(&self.parts)
    }

    /// 严格解码：`None` 表示 `content` 不是块数组（纯文本、损坏 JSON、空数组），
    /// 调用方据此走「整体降级为单 `Text`」或自己的兜底路径。
    pub fn parse_stored_parts(content: &str) -> Option<Vec<Part>> {
        parse_blocks(content)
    }
}

/// 供只需要 parts 子集的调用方使用（如出站投影剔除工具调用后重新拼接 content）。
pub fn parts_to_stored_content(parts: &[Part]) -> String {
    if let [Part::Text(text)] = parts {
        return text.text.clone();
    }
    Value::Array(parts.iter().map(encode_part).collect()).to_string()
}

fn parse_blocks(content: &str) -> Option<Vec<Part>> {
    let array = serde_json::from_str::<Value>(content)
        .ok()?
        .as_array()
        .cloned()?;
    if array.is_empty() {
        return None;
    }
    array.iter().map(decode_part).collect()
}

/// 单块解码：识别 6 类块，未知类型或字段缺失返回 `None`。
/// 公开是为了让展示/检索等「按块容错」的调用方复用同一套类型映射，不再各自解析 JSON。
pub fn decode_part(value: &Value) -> Option<Part> {
    match value.get("type")?.as_str()? {
        "text" => Some(Part::Text(TextPart {
            text: value.get("text")?.as_str()?.to_string(),
        })),
        "thinking" => Some(Part::Reasoning(ReasoningPart {
            text: value.get("thinking")?.as_str()?.to_string(),
            signature: opt_str(value, "signature"),
        })),
        "image" => Some(Part::Image(ImagePart {
            attachment: decode_attachment(value.get("attachment")?)?,
            cached_data: None,
            file_path: None,
        })),
        "file" => Some(Part::File(FilePart {
            attachment: decode_attachment(value.get("attachment")?)?,
            cached_data: None,
            file_path: None,
        })),
        "tool_use" => Some(Part::ToolCall(ToolCallPart {
            id: value.get("tool_use_id")?.as_str()?.to_string(),
            name: value.get("name")?.as_str()?.to_string(),
            arguments: Arguments::Raw(value.get("input")?.as_str()?.to_string()),
        })),
        "tool_result" => Some(Part::ToolResult(ToolResultPart {
            call_id: value.get("tool_use_id")?.as_str()?.to_string(),
            output: value.get("output")?.as_str()?.to_string(),
        })),
        _ => None,
    }
}

fn encode_part(part: &Part) -> Value {
    match part {
        Part::Text(p) => json!({ "type": "text", "text": p.text }),
        Part::Reasoning(p) => match &p.signature {
            Some(signature) => {
                json!({ "type": "thinking", "thinking": p.text, "signature": signature })
            }
            None => json!({ "type": "thinking", "thinking": p.text }),
        },
        Part::Image(p) => {
            json!({ "type": "image", "attachment": encode_attachment(&p.attachment) })
        }
        Part::File(p) => json!({ "type": "file", "attachment": encode_attachment(&p.attachment) }),
        Part::ToolCall(p) => json!({
            "type": "tool_use",
            "tool_use_id": p.id,
            "name": p.name,
            "input": p.arguments.as_raw(),
        }),
        Part::ToolResult(p) => json!({
            "type": "tool_result",
            "tool_use_id": p.call_id,
            "output": p.output,
        }),
    }
}

fn decode_attachment(value: &Value) -> Option<AttachmentRef> {
    let id = value
        .get("attachmentId")
        .and_then(Value::as_str)
        .or_else(|| value.get("id").and_then(Value::as_str))?;
    Some(AttachmentRef {
        id: id.to_string(),
        media_type: opt_str(value, "mediaType"),
        bytes: value.get("bytes").and_then(Value::as_u64),
        width: value.get("width").and_then(Value::as_u64).map(|v| v as u32),
        height: value
            .get("height")
            .and_then(Value::as_u64)
            .map(|v| v as u32),
        name: opt_str(value, "name"),
    })
}

fn encode_attachment(attachment: &AttachmentRef) -> Value {
    let mut object = serde_json::Map::new();
    object.insert("attachmentId".to_string(), json!(attachment.id));
    if let Some(media_type) = &attachment.media_type {
        object.insert("mediaType".to_string(), json!(media_type));
    }
    if let Some(bytes) = attachment.bytes {
        object.insert("bytes".to_string(), json!(bytes));
    }
    if let Some(width) = attachment.width {
        object.insert("width".to_string(), json!(width));
    }
    if let Some(height) = attachment.height {
        object.insert("height".to_string(), json!(height));
    }
    if let Some(name) = &attachment.name {
        object.insert("name".to_string(), json!(name));
    }
    Value::Object(object)
}

fn opt_str(value: &Value, key: &str) -> Option<String> {
    value.get(key).and_then(Value::as_str).map(str::to_string)
}
