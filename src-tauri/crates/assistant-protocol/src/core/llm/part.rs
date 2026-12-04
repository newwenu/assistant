use serde_json::Value;

/// 附件引用：只承载「指向哪个附件 + 展示元数据」，字节内容由附件仓储负责。
#[derive(Debug, Clone, PartialEq)]
pub struct AttachmentRef {
    pub id: String,
    pub media_type: Option<String>,
    pub bytes: Option<u64>,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub name: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TextPart {
    pub text: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ReasoningPart {
    pub text: String,
    pub signature: Option<String>,
}

/// 工具调用参数：强制调用方区分「已解析的完整参数」与「流式拼接中的原始文本」。
#[derive(Debug, Clone, PartialEq)]
pub enum Arguments {
    Parsed(Value),
    Raw(String),
}

impl Arguments {
    /// 出站投影用：`Parsed` 重新序列化，`Raw` 直通。
    pub fn as_raw(&self) -> String {
        match self {
            Self::Parsed(value) => value.to_string(),
            Self::Raw(raw) => raw.clone(),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ToolCallPart {
    pub id: String,
    pub name: String,
    pub arguments: Arguments,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ToolResultPart {
    pub call_id: String,
    pub output: String,
    pub is_error: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ImagePart {
    pub attachment: AttachmentRef,
    pub cached_data: Option<String>,
    pub file_path: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FilePart {
    pub attachment: AttachmentRef,
    pub cached_data: Option<String>,
    pub file_path: Option<String>,
}

/// 消息内容的唯一真相源；顺序即语义顺序。
#[derive(Debug, Clone, PartialEq)]
pub enum Part {
    Text(TextPart),
    Reasoning(ReasoningPart),
    Image(ImagePart),
    File(FilePart),
    ToolCall(ToolCallPart),
    ToolResult(ToolResultPart),
}
