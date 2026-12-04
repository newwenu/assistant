use assistant_providers::types::{blocks_of, ChatMessage, ContentBlock, MessageRole};
use assistant_providers::{chat_message_to_core, core_to_chat_message, normalize_chat_message};

/// 存量样本：切换前用旧路径（`parse_content` 直读 `ContentBlock`）生成并留档的基线。
/// `blocks` 是 `serde_json::to_string(&blocks_of(..))` 的逐字节结果，`None` 表示
/// 「不是块 JSON，出站按 `content` 原文使用」。
struct Sample {
    name: &'static str,
    content: &'static str,
    blocks: Option<&'static str>,
}

const SAMPLES: &[Sample] = &[
    Sample {
        name: "纯文本",
        content: "hello world",
        blocks: None,
    },
    Sample {
        name: "块 JSON（文本 + 图片）",
        content: r#"[{"type":"text","text":"hi"},{"type":"image","attachment":{"attachmentId":"img-1","mediaType":"image/png"}}]"#,
        blocks: Some(
            r#"[{"type":"text","text":"hi"},{"type":"image","attachment":{"attachmentId":"img-1","mediaType":"image/png"}}]"#,
        ),
    },
    Sample {
        name: "块 JSON（文本 + 工具调用）",
        content: r#"[{"type":"text","text":"calling"},{"type":"tool_use","tool_use_id":"call-1","name":"read_file","input":"{}"}]"#,
        blocks: Some(
            r#"[{"type":"text","text":"calling"},{"type":"tool_use","tool_use_id":"call-1","name":"read_file","input":"{}"}]"#,
        ),
    },
    Sample {
        name: "块 JSON（思考块）",
        content: r#"[{"type":"thinking","thinking":"plan","signature":"sig-1"}]"#,
        blocks: Some(r#"[{"type":"thinking","thinking":"plan","signature":"sig-1"}]"#),
    },
    Sample {
        name: "损坏 JSON",
        content: r#"[{"type":"text""#,
        blocks: None,
    },
    Sample {
        name: "空串",
        content: "",
        blocks: None,
    },
    Sample {
        name: "空数组",
        content: "[]",
        blocks: None,
    },
];

fn message(content: &str) -> ChatMessage {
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

fn blocks_json(m: &ChatMessage) -> Option<String> {
    blocks_of(m).map(|blocks| serde_json::to_string(&blocks).expect("blocks must serialize"))
}

/// 出站序列的统一形状：块列表 + `tool_calls` 字段。纯文本（非块 JSON）按单 `Text` 计入，
/// 因为 `core_to_chat_message` 会把「单个文本块」折回 `content` 原文。
fn sequence_json(m: &ChatMessage) -> String {
    let mut seq = match blocks_of(m) {
        Some(blocks) => blocks,
        None if !m.content.is_empty() => vec![ContentBlock::Text {
            text: m.content.clone(),
        }],
        None => Vec::new(),
    };
    if let Some(calls) = &m.tool_calls {
        seq.extend(calls.iter().map(|call| ContentBlock::ToolUse {
            id: call.id.clone(),
            name: call.name.clone(),
            input: call.arguments.clone(),
        }));
    }
    serde_json::to_string(&seq).expect("blocks must serialize")
}

/// 桥接只预热 `content_blocks` 缓存：`content` 字符串必须逐字节不变，
/// 否则出站请求的正文会在切换后静默重编码。
#[test]
fn normalize_keeps_content_byte_identical() {
    for sample in SAMPLES {
        let normalized = normalize_chat_message(message(sample.content));
        assert_eq!(
            normalized.content.as_bytes(),
            sample.content.as_bytes(),
            "sample {} changed content",
            sample.name
        );
    }
}

/// 出站块序列对照：`blocks_of` 的结果序列化后与切换前基线逐字节一致。
#[test]
fn outbound_block_sequence_matches_baseline() {
    for sample in SAMPLES {
        let normalized = normalize_chat_message(message(sample.content));
        let actual = blocks_json(&normalized);
        assert_eq!(
            actual.as_deref(),
            sample.blocks,
            "sample {} block sequence drifted",
            sample.name
        );
    }
}

/// 出站转换（`ChatMessage` → `core::llm::Message` → `ChatMessage`）不改变块序列，
/// 也不改变纯文本样本的 `content` 原文。
#[test]
fn core_round_trip_preserves_block_sequence() {
    for sample in SAMPLES {
        let normalized = normalize_chat_message(message(sample.content));
        let core = chat_message_to_core(&normalized);
        let back = core_to_chat_message(&core);
        assert_eq!(
            sequence_json(&back),
            sequence_json(&normalized),
            "sample {} block sequence drifted across core round-trip",
            sample.name
        );
        if sample.blocks.is_none() {
            assert_eq!(
                back.content.as_bytes(),
                sample.content.as_bytes(),
                "sample {} plain content changed across core round-trip",
                sample.name
            );
        }
    }
}
