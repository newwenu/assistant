use assistant_protocol::core::llm::message::{decode_part, Message};
use assistant_protocol::core::llm::Part;
use serde_json::Value;

/// 展示用块：主路径是 `core::llm` 的严格解码结果；严格解码失败的块保留原始
/// `type` 与占位文本（`Opaque`），使未知类型的降级口径与收敛前完全一致。
enum DisplayBlock {
    Part(Part),
    Opaque { kind: Option<String>, text: String },
}

/// 展示用块序列：先走 `core::llm` 的严格解码（与落盘 / 出站同一入口）；
/// 严格解码失败时（典型是未知块类型）退回逐块容错，避免一个未来新增的块类型
/// 把整条消息退化成原始 JSON。
fn display_parts(content: &str) -> Option<Vec<DisplayBlock>> {
    if let Some(parts) = Message::parse_stored_parts(content) {
        return Some(parts.into_iter().map(DisplayBlock::Part).collect());
    }
    let value: Value = serde_json::from_str(content).ok()?;
    let array = value.as_array()?;
    // 空数组视同「不是块数组」，回退按原字符串处理（与前端 buildContentBlocks 不产出 [] 对齐）
    if array.is_empty() {
        return None;
    }
    Some(array.iter().map(display_block).collect())
}

fn display_block(value: &Value) -> DisplayBlock {
    if let Some(part) = decode_part(value) {
        return DisplayBlock::Part(part);
    }
    let kind = value
        .get("type")
        .and_then(Value::as_str)
        .map(str::to_string);
    let text = match kind.as_deref() {
        // 已知类型但字段缺失：旧口径是「计入非空但不贡献文本」
        Some("text") | None => String::new(),
        Some(_) => block_placeholder(value).unwrap_or_default(),
    };
    DisplayBlock::Opaque { kind, text }
}

fn is_text_block(block: &DisplayBlock) -> bool {
    match block {
        DisplayBlock::Part(part) => matches!(part, Part::Text(_)),
        DisplayBlock::Opaque { kind, .. } => kind.as_deref() == Some("text"),
    }
}

fn is_image_block(block: &DisplayBlock) -> bool {
    match block {
        DisplayBlock::Part(part) => matches!(part, Part::Image(_)),
        DisplayBlock::Opaque { kind, .. } => kind.as_deref() == Some("image"),
    }
}

fn text_of_block(block: &DisplayBlock) -> Option<&str> {
    match block {
        DisplayBlock::Part(Part::Text(text)) => Some(&text.text),
        _ => None,
    }
}

/// 占位符的唯一生成口径：`image → [图片]`、`file → [文件 <name>]`（名字缺失或为空则
/// `[文件]`）、其它类型 → `[<kind>]`。占位符硬编码单一语言（受众是模型与索引，不是用户）。
fn placeholder_of(kind: &str, name: Option<&str>) -> String {
    match kind {
        "image" => "[图片]".to_string(),
        "file" => match name.filter(|n| !n.is_empty()) {
            Some(name) => format!("[文件 {}]", name),
            None => "[文件]".to_string(),
        },
        other => format!("[{}]", other),
    }
}

/// 未解码块（`Value` 形态）的占位符：取 `type` 与 `attachment.name` 后交给 [`placeholder_of`]。
fn block_placeholder(v: &Value) -> Option<String> {
    let kind = v.get("type").and_then(|t| t.as_str())?;
    let name = v
        .get("attachment")
        .and_then(|a| a.get("name"))
        .and_then(|n| n.as_str());
    Some(placeholder_of(kind, name))
}

/// [`block_placeholder`] 的已解码版本：`Part` 先归一到同一套 `type` 字符串，占位口径不变。
fn part_placeholder(part: &Part) -> Option<String> {
    let (kind, name) = match part {
        Part::Text(_) => return None,
        Part::Image(_) => ("image", None),
        Part::File(file) => ("file", file.attachment.name.as_deref()),
        Part::Reasoning(_) => ("thinking", None),
        Part::ToolCall(_) => ("tool_use", None),
        Part::ToolResult(_) => ("tool_result", None),
    };
    Some(placeholder_of(kind, name))
}

/// 派生文本：text 块取文本，非 text 块取占位符（不静默丢弃）。
fn derived_text_of_block(block: &DisplayBlock) -> Option<String> {
    match block {
        DisplayBlock::Part(part) => text_of_block(block)
            .map(str::to_string)
            .or_else(|| part_placeholder(part)),
        // 无 type 或 type=text 但字段缺失的块不贡献文本（旧口径），其余按占位
        DisplayBlock::Opaque { kind, text } => match kind.as_deref() {
            None | Some("text") => None,
            Some(_) => Some(text.clone()),
        },
    }
}

fn truncate_to_char_boundary(s: &str, max_bytes: usize) -> &str {
    if s.len() <= max_bytes {
        return s;
    }
    let mut end = max_bytes;
    while end > 0 && !s.is_char_boundary(end) {
        end -= 1;
    }
    &s[..end]
}

/// 空内容判定：解析不出块时按原字符串判定；有块时「存在任一非 text 块 → 非空」，
/// 否则「所有 text 块文本 trim 后为空 → 空」。
pub fn is_content_empty(content: &str) -> bool {
    if content.trim().is_empty() {
        return true;
    }
    if let Some(blocks) = display_parts(content) {
        return blocks.iter().all(|b| {
            is_text_block(b)
                && text_of_block(b)
                    .map(|t| t.trim().is_empty())
                    .unwrap_or(true)
        });
    }
    false
}

/// 固定宽度预览：按块累加（空格连接），文本块按剩余预算做字符边界截断，
/// 占位符整体放入或整体不放；结果长度不超过 `max_len + 1`（补一个 `…`）。
pub fn content_text_preview(content: &str, max_len: usize) -> String {
    let Some(blocks) = display_parts(content) else {
        let prefix = truncate_to_char_boundary(content, max_len);
        return if prefix.len() == content.len() {
            content.to_string()
        } else {
            format!("{}…", prefix)
        };
    };

    let mut out = String::new();
    let mut truncated = false;
    for block in blocks.iter() {
        let Some(piece) = derived_text_of_block(block) else {
            continue;
        };
        let sep_len = usize::from(!out.is_empty());
        if out.len() + sep_len + piece.len() <= max_len {
            if sep_len == 1 {
                out.push(' ');
            }
            out.push_str(&piece);
            continue;
        }
        if is_text_block(block) {
            let remaining = max_len.saturating_sub(out.len() + sep_len);
            let head = truncate_to_char_boundary(&piece, remaining);
            if !head.is_empty() {
                if sep_len == 1 {
                    out.push(' ');
                }
                out.push_str(head);
            }
        }
        truncated = true;
        break;
    }
    if truncated {
        out.push('…');
    }
    out
}

pub fn content_plain_text(content: &str) -> String {
    if let Some(blocks) = display_parts(content) {
        blocks
            .iter()
            .filter_map(derived_text_of_block)
            .collect::<Vec<_>>()
            .join("\n")
    } else {
        content.to_string()
    }
}

/// 导出专用派生文本（I51 §5.2）：`text` 块取原文，`image` 块输出
/// `![image omitted]` 占位（图片正文是 base64 / 附件引用，禁止写进导出文件），
/// 其余非文本块沿用既有占位符。返回 `(正文, 被省略的图片块数)`。
///
/// 与 [`content_plain_text`] 分开实现的原因：后者被全文检索复用，占位口径不能改。
pub fn content_markdown_text(content: &str) -> (String, usize) {
    let Some(blocks) = display_parts(content) else {
        return (content.to_string(), 0);
    };
    let mut images = 0usize;
    let parts_text: Vec<String> = blocks
        .iter()
        .filter_map(|block| {
            if is_text_block(block) {
                return text_of_block(block).map(str::to_string);
            }
            if is_image_block(block) {
                images += 1;
                return Some("![image omitted]".to_string());
            }
            derived_text_of_block(block)
        })
        .collect();
    (parts_text.join("\n"), images)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_plain_text_passthrough() {
        assert!(!is_content_empty("hello"));
        assert_eq!(content_plain_text("hello"), "hello");
        assert_eq!(content_text_preview("hello world", 5), "hello…");
    }

    #[test]
    fn test_empty_content() {
        assert!(is_content_empty(""));
        assert!(is_content_empty("   "));
    }

    #[test]
    fn test_content_blocks_text_only() {
        let json = r#"[{"type":"text","text":"hello"}]"#;
        assert!(!is_content_empty(json));
        assert_eq!(content_plain_text(json), "hello");
        assert_eq!(content_text_preview(json, 100), "hello");
    }

    #[test]
    fn test_content_blocks_image_only() {
        let json = r#"[{"type":"image","attachment":{"attachmentId":"abc.png"}}]"#;
        assert!(!is_content_empty(json));
        assert_eq!(content_plain_text(json), "[图片]");
    }

    #[test]
    fn test_content_blocks_file_only() {
        let json = r#"[{"type":"file","attachment":{"attachmentId":"a","name":"a.pdf"}}]"#;
        assert!(!is_content_empty(json));
        assert_eq!(content_plain_text(json), "[文件 a.pdf]");
        assert_eq!(content_text_preview(json, 100), "[文件 a.pdf]");
    }

    #[test]
    fn test_content_blocks_file_without_name() {
        let json = r#"[{"type":"file","attachment":{"attachmentId":"a"}}]"#;
        assert!(!is_content_empty(json));
        assert_eq!(content_plain_text(json), "[文件]");
    }

    #[test]
    fn test_content_blocks_empty_text_with_image() {
        let json = r#"[{"type":"text","text":""},{"type":"image"}]"#;
        assert!(!is_content_empty(json));
    }

    #[test]
    fn test_content_blocks_blank_text_only() {
        let json = r#"[{"type":"text","text":"   "}]"#;
        assert!(is_content_empty(json));
    }

    #[test]
    fn test_content_blocks_unknown_type_placeholder() {
        let json = r#"[{"type":"artifact"}]"#;
        assert!(!is_content_empty(json));
        assert_eq!(content_plain_text(json), "[artifact]");
    }

    #[test]
    fn test_empty_block_array_falls_back_to_raw() {
        // 空数组不视为块数组，按原字符串判定（前端 buildContentBlocks 不会产出 "[]"）
        assert!(!is_content_empty("[]"));
        assert_eq!(content_plain_text("[]"), "[]");
    }

    #[test]
    fn test_content_blocks_mixed() {
        let json = r#"[{"type":"text","text":"look at this"},{"type":"image","attachment":{"attachmentId":"abc.png"}}]"#;
        assert!(!is_content_empty(json));
        assert_eq!(content_plain_text(json), "look at this\n[图片]");
        assert_eq!(content_text_preview(json, 100), "look at this [图片]");
    }

    #[test]
    fn test_markdown_text_omits_image_payload() {
        let json = r#"[{"type":"text","text":"look at this"},{"type":"image","source":{"type":"base64","data":"QUJD"}}]"#;
        let (body, images) = content_markdown_text(json);
        assert!(body.contains("look at this"));
        assert!(body.contains("![image omitted]"));
        assert_eq!(images, 1);
        assert!(
            !body.contains("QUJD"),
            "base64 payload must never reach the exported markdown"
        );
    }

    #[test]
    fn test_preview_never_cuts_placeholder() {
        // 占位符放不下时整体不放，补省略号
        let json = r#"[{"type":"text","text":"abc"},{"type":"image"}]"#;
        assert_eq!(content_text_preview(json, 5), "abc…");
        // 占位符放得下时整体放入（"[图片]" 占 8 字节）
        assert_eq!(content_text_preview(json, 12), "abc [图片]");
        // 首个块即占位符且放不下 → 只剩省略号，不出现半个占位符
        assert_eq!(content_text_preview(r#"[{"type":"image"}]"#, 3), "…");
    }

    #[test]
    fn test_preview_truncates_text_block_by_budget() {
        let json = r#"[{"type":"text","text":"abcdefghij"}]"#;
        assert_eq!(content_text_preview(json, 4), "abcd…");
    }

    #[test]
    fn test_content_blocks_multiple_text() {
        let json = r#"[{"type":"text","text":"line1"},{"type":"text","text":"line2"}]"#;
        assert_eq!(content_plain_text(json), "line1\nline2");
        assert_eq!(content_text_preview(json, 100), "line1 line2");
    }

    #[test]
    fn test_non_content_block_json() {
        let json = r#"{"not":"blocks"}"#;
        assert!(!is_content_empty(json));
        assert_eq!(content_plain_text(json), json);
    }
}
