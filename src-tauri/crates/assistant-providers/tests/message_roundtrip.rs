use assistant_protocol::core::llm::{Message, Part, Role, ToolResultPart};
use assistant_providers::types::message::{
    content_block_to_part, part_to_content_block, ContentBlock, FileAttachmentRef,
    ImageAttachmentRef,
};
use proptest::prelude::*;
use serde_json::Value;

fn wire(block: &ContentBlock) -> Value {
    serde_json::to_value(block).expect("ContentBlock 可序列化")
}

fn arb_image_attachment() -> impl Strategy<Value = ImageAttachmentRef> {
    (
        any::<String>(),
        proptest::option::of(any::<String>()),
        proptest::option::of(any::<u64>()),
        proptest::option::of(any::<u32>()),
        proptest::option::of(any::<u32>()),
        proptest::option::of(any::<String>()),
    )
        .prop_map(|(attachment_id, media_type, bytes, width, height, name)| {
            ImageAttachmentRef {
                attachment_id,
                media_type,
                bytes,
                width,
                height,
                name,
            }
        })
}

fn arb_content_block() -> impl Strategy<Value = ContentBlock> {
    prop_oneof![
        any::<String>().prop_map(|text| ContentBlock::Text { text }),
        (
            arb_image_attachment(),
            proptest::option::of(any::<String>()),
            proptest::option::of(any::<String>())
        )
            .prop_map(|(attachment, cached_data, file_path)| ContentBlock::Image {
                attachment,
                cached_data,
                file_path,
            }),
        (
            any::<String>(),
            any::<String>(),
            any::<u64>(),
            proptest::option::of(any::<String>()),
            proptest::option::of(any::<String>())
        )
            .prop_map(|(attachment_id, name, bytes, cached_data, file_path)| {
                ContentBlock::File {
                    attachment: FileAttachmentRef {
                        attachment_id,
                        name,
                        bytes,
                    },
                    cached_data,
                    file_path,
                }
            }),
        (any::<String>(), proptest::option::of(any::<String>())).prop_map(
            |(thinking, signature)| ContentBlock::Thinking {
                thinking,
                signature,
            }
        ),
        (any::<String>(), any::<String>(), any::<String>())
            .prop_map(|(id, name, input)| { ContentBlock::ToolUse { id, name, input } }),
        (any::<String>(), any::<String>())
            .prop_map(|(id, output)| ContentBlock::ToolResult { id, output }),
    ]
}

proptest! {
    /// 线形状 → 中性 `Part` → 线形状：线上承载的字段逐字段不变。
    #[test]
    fn block_part_block_preserves_wire_shape(block in arb_content_block()) {
        let part = content_block_to_part(&block);
        let back = part_to_content_block(&part);
        prop_assert_eq!(wire(&block), wire(&back));
    }

    /// 运行时缓存字段虽不上线，内存往返必须原样带回。
    #[test]
    fn block_part_block_preserves_runtime_cache(
        cached_data in proptest::option::of(any::<String>()),
        file_path in proptest::option::of(any::<String>()),
        attachment_id in any::<String>(),
    ) {
        let block = ContentBlock::Image {
            attachment: ImageAttachmentRef {
                attachment_id,
                media_type: None,
                bytes: None,
                width: None,
                height: None,
                name: None,
            },
            cached_data: cached_data.clone(),
            file_path: file_path.clone(),
        };
        match part_to_content_block(&content_block_to_part(&block)) {
            ContentBlock::Image {
                cached_data: got_cached,
                file_path: got_path,
                ..
            } => {
                prop_assert_eq!(got_cached, cached_data);
                prop_assert_eq!(got_path, file_path);
            }
            other => prop_assert!(false, "块类型改变了: {:?}", other),
        }
    }

    /// 非块 JSON 的 `content` 经 `Message` 解码再编码后逐字节不变（纯文本降级路径）。
    #[test]
    fn plain_text_stored_content_is_byte_stable(text in any::<String>()) {
        prop_assume!(Message::parse_stored_parts(&text).is_none());
        let message = Message::from_stored_content(Role::User, &text);
        prop_assert_eq!(message.to_stored_content(), text);
    }
}

/// `tool_result` 块只承载身份与输出，错误态由消息级 `is_error` 表达，块层无该字段。
#[test]
fn tool_result_roundtrip_keeps_identity_and_output() {
    let part = Part::ToolResult(ToolResultPart {
        call_id: "call-1".to_string(),
        output: "boom".to_string(),
    });
    match content_block_to_part(&part_to_content_block(&part)) {
        Part::ToolResult(result) => {
            assert_eq!(result.call_id, "call-1");
            assert_eq!(result.output, "boom");
        }
        other => panic!("类型改变了: {:?}", other),
    }
}
