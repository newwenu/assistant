use assistant_storage::content_codec::{
    content_markdown_text, content_plain_text, content_text_preview, is_content_empty,
};

/// 存量库样本：`content` 列的取值形态。期望值全部是收敛前（直接按 `serde_json::Value`
/// 读块）实测并留档的基线，收敛后必须逐字节一致。
struct Sample {
    name: &'static str,
    content: &'static str,
    empty: bool,
    plain: &'static str,
    preview_20: &'static str,
    markdown: &'static str,
    markdown_images: usize,
}

const SAMPLES: &[Sample] = &[
    Sample {
        name: "纯文本",
        content: "hello world",
        empty: false,
        plain: "hello world",
        preview_20: "hello world",
        markdown: "hello world",
        markdown_images: 0,
    },
    Sample {
        name: "纯文本（空白）",
        content: "   ",
        empty: true,
        plain: "   ",
        preview_20: "   ",
        markdown: "   ",
        markdown_images: 0,
    },
    Sample {
        name: "块 JSON（文本 + 图片）",
        content: r#"[{"type":"text","text":"look at this"},{"type":"image","attachment":{"attachmentId":"img-1","mediaType":"image/png"}}]"#,
        empty: false,
        plain: "look at this\n[图片]",
        preview_20: "look at this…",
        markdown: "look at this\n![image omitted]",
        markdown_images: 1,
    },
    Sample {
        name: "块 JSON（文件块）",
        content: r#"[{"type":"text","text":"see file"},{"type":"file","attachment":{"attachmentId":"f-1","name":"a.pdf","bytes":12}}]"#,
        empty: false,
        plain: "see file\n[文件 a.pdf]",
        preview_20: "see file…",
        markdown: "see file\n[文件 a.pdf]",
        markdown_images: 0,
    },
    Sample {
        name: "块 JSON（空白文本）",
        content: r#"[{"type":"text","text":"   "}]"#,
        empty: true,
        plain: "   ",
        preview_20: "   ",
        markdown: "   ",
        markdown_images: 0,
    },
    Sample {
        name: "块 JSON（未知块类型）",
        content: r#"[{"type":"artifact","id":"a-1"}]"#,
        empty: false,
        plain: "[artifact]",
        preview_20: "[artifact]",
        markdown: "[artifact]",
        markdown_images: 0,
    },
    Sample {
        name: "损坏 JSON",
        content: r#"[{"type":"text""#,
        empty: false,
        plain: r#"[{"type":"text""#,
        preview_20: r#"[{"type":"text""#,
        markdown: r#"[{"type":"text""#,
        markdown_images: 0,
    },
    Sample {
        name: "空串",
        content: "",
        empty: true,
        plain: "",
        preview_20: "",
        markdown: "",
        markdown_images: 0,
    },
    Sample {
        name: "空数组",
        content: "[]",
        empty: false,
        plain: "[]",
        preview_20: "[]",
        markdown: "[]",
        markdown_images: 0,
    },
];

#[test]
fn legacy_samples_keep_decode_baseline() {
    for sample in SAMPLES {
        assert_eq!(
            is_content_empty(sample.content),
            sample.empty,
            "sample {} is_content_empty drifted",
            sample.name
        );
        assert_eq!(
            content_plain_text(sample.content),
            sample.plain,
            "sample {} plain text drifted",
            sample.name
        );
        assert_eq!(
            content_text_preview(sample.content, 20),
            sample.preview_20,
            "sample {} preview drifted",
            sample.name
        );
        let (body, images) = content_markdown_text(sample.content);
        assert_eq!(
            body, sample.markdown,
            "sample {} markdown body drifted",
            sample.name
        );
        assert_eq!(
            images, sample.markdown_images,
            "sample {} markdown image count drifted",
            sample.name
        );
    }
}

/// 损坏 JSON 的降级口径：整体按原字符串使用，不抛错、不产生块。
#[test]
fn corrupt_json_degrades_to_raw_string() {
    let corrupt = r#"[{"type":"text""#;
    assert_eq!(content_plain_text(corrupt), corrupt);
    assert_eq!(content_text_preview(corrupt, 20), corrupt);
    assert_eq!(content_markdown_text(corrupt), (corrupt.to_string(), 0));
    assert!(!is_content_empty(corrupt));
}

/// 预览的截断口径：块 JSON 按块累加、占位符整体放入或整体不放，结果不超过
/// `max_len + 1`（补一个省略号）。
#[test]
fn preview_budget_baseline() {
    let mixed =
        r#"[{"type":"text","text":"abc"},{"type":"image","attachment":{"attachmentId":"i-1"}}]"#;
    assert_eq!(content_text_preview(mixed, 5), "abc…");
    assert_eq!(content_text_preview(mixed, 12), "abc [图片]");
    assert_eq!(content_text_preview(r#"[{"type":"image"}]"#, 3), "…");
}
