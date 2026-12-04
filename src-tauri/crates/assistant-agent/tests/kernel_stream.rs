#![cfg(feature = "test-doubles")]

mod common;

use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll};
use std::time::Duration;

use assistant_agent::agent::tool_call::{ToolCallAccumulator, ToolCallBoundary};
use assistant_agent::kernel::ports::test_doubles::{FixedClock, ManualClock};
use assistant_agent::kernel::stream::{
    consume as consume_with_clock, is_output_limit_reached, StreamAccumulator, StreamError,
    StreamOutcome,
};
use assistant_agent::kernel::Clock;
use assistant_protocol::core::llm::{
    FinishReason, PartDelta, PartKind, StreamEvent, ToolCallHead, TEXT_PART_INDEX,
    TOOL_PART_INDEX_BASE,
};
use assistant_providers::base::{ChatDelta, ProviderError, TokenUsage};
use assistant_providers::finish_to_str;
use common::chat::{delta_text as text_delta, events_of, events_stream};
use common::stream::PacedStream;
use futures::stream::{self, Stream};
use tokio_util::sync::CancellationToken;

/// 测试包装：显式注入固定时钟，调用点只关心流与回调。
async fn consume<S, F>(
    stream: S,
    token: CancellationToken,
    timeout: Option<Duration>,
    on_delta: F,
) -> Result<StreamOutcome, StreamError>
where
    S: Stream<Item = Result<StreamEvent, ProviderError>> + Unpin,
    F: FnMut(u32, &StreamEvent) + Send,
{
    let clock = FixedClock::default();
    let request_started = clock.now();
    consume_with_clock(stream, token, timeout, &clock, request_started, on_delta).await
}

fn reasoning_delta(text: &str) -> ChatDelta {
    ChatDelta {
        delta_reasoning: Some(text.to_string()),
        ..Default::default()
    }
}

fn usage_delta(prompt: u32, completion: u32, total: u32) -> ChatDelta {
    ChatDelta {
        usage: Some(TokenUsage {
            prompt_tokens: prompt,
            completion_tokens: completion,
            total_tokens: total,
            cache_read_tokens: Some(0),
            cache_write_tokens: None,
            reasoning_tokens: None,
            context_window_tokens: None,
        }),
        ..Default::default()
    }
}

/// 把单个脚本 `ChatDelta` 喂给折叠层，等价于旧 `apply_delta` 的调用点。
fn apply(accum: &mut StreamAccumulator, delta: &ChatDelta) {
    for event in events_of(delta) {
        accum.apply_stream_event(&event);
    }
}

/// 先吐出预设事件，然后永远挂起（用于超时 / 取消分支）。
struct StallingStream {
    pending: Vec<StreamEvent>,
    index: usize,
}

impl StallingStream {
    fn new(pending: Vec<ChatDelta>) -> Self {
        Self {
            pending: pending.iter().flat_map(events_of).collect(),
            index: 0,
        }
    }
}

impl Stream for StallingStream {
    type Item = Result<StreamEvent, ProviderError>;

    fn poll_next(mut self: Pin<&mut Self>, _cx: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        if self.index < self.pending.len() {
            let event = self.pending[self.index].clone();
            self.index += 1;
            Poll::Ready(Some(Ok(event)))
        } else {
            Poll::Pending
        }
    }
}

#[tokio::test]
async fn seq_starts_at_one_and_increases_monotonically() {
    let deltas = events_stream(vec![
        text_delta("a"),
        reasoning_delta("think"),
        text_delta("b"),
        ChatDelta::finish("stop"),
    ]);
    let seen: Arc<Mutex<Vec<u32>>> = Arc::new(Mutex::new(Vec::new()));
    let seen_clone = Arc::clone(&seen);

    let outcome = consume(
        stream::iter(deltas),
        CancellationToken::new(),
        None,
        move |seq, _event| seen_clone.lock().unwrap().push(seq),
    )
    .await
    .expect("stream completes");

    assert_eq!(outcome.full_content, "ab");
    assert_eq!(outcome.full_reasoning, "think");
    assert_eq!(outcome.finish_reason.as_deref(), Some("stop"));
    assert!(outcome.has_effective_output);
    assert_eq!(*seen.lock().unwrap(), vec![1, 2, 3, 4]);
}

#[tokio::test]
async fn finish_reason_terminates_stream_before_end() {
    let deltas = events_stream(vec![text_delta("hi"), ChatDelta::finish("stop")]);

    let outcome = consume(
        stream::iter(deltas),
        CancellationToken::new(),
        None,
        |_seq, _event| {},
    )
    .await
    .expect("stream completes");

    assert_eq!(outcome.full_content, "hi");
}

#[tokio::test]
async fn cancelled_stream_keeps_accumulated_content() {
    let token = CancellationToken::new();
    let cancel_handle = token.clone();

    let result = consume(
        StallingStream::new(vec![text_delta("partial")]),
        token,
        None,
        move |_seq, _event| cancel_handle.cancel(),
    )
    .await;

    match result {
        Err(StreamError::Cancelled(partial)) => {
            assert_eq!(partial.full_content, "partial");
            assert!(partial.has_effective_output);
        }
        other => panic!(
            "expected Cancelled, got {:?}",
            other.map(|o| o.full_content)
        ),
    }
}

#[tokio::test(start_paused = true)]
async fn timeout_keeps_accumulated_content() {
    let result = consume(
        StallingStream::new(vec![text_delta("before-timeout")]),
        CancellationToken::new(),
        Some(Duration::from_millis(20)),
        |_seq, _event| {},
    )
    .await;

    match result {
        Err(StreamError::Timeout(partial)) => {
            assert_eq!(partial.full_content, "before-timeout");
        }
        other => panic!("expected Timeout, got {:?}", other.map(|o| o.full_content)),
    }
}

#[tokio::test]
async fn provider_error_returns_partial_outcome() {
    let mut deltas = events_stream(vec![text_delta("kept")]);
    deltas.push(Err(ProviderError::StreamError("boom".to_string())));

    let result = consume(
        stream::iter(deltas),
        CancellationToken::new(),
        None,
        |_seq, _event| {},
    )
    .await;

    match result {
        Err(StreamError::Provider(_, partial)) => {
            assert_eq!(partial.full_content, "kept");
        }
        other => panic!(
            "expected Provider error, got {:?}",
            other.map(|o| o.full_content)
        ),
    }
}

#[tokio::test]
async fn tool_call_fragments_are_forwarded_to_callback_untouched() {
    let deltas = events_stream(vec![
        ChatDelta {
            delta_tool_call_id: Some("call_1".to_string()),
            delta_tool_call_name: Some("read".to_string()),
            ..Default::default()
        },
        ChatDelta {
            delta_tool_call_arguments: Some("{\"path\":".to_string()),
            ..Default::default()
        },
        ChatDelta {
            delta_tool_call_arguments: Some("\"a.txt\"}".to_string()),
            ..Default::default()
        },
        ChatDelta::finish("tool_calls"),
    ]);

    let mut seen = Vec::new();
    let outcome = consume(
        stream::iter(deltas),
        CancellationToken::new(),
        None,
        |_seq, event| seen.push(event.clone()),
    )
    .await
    .expect("stream completes");

    assert_eq!(seen.len(), 4, "raw fragments reach the caller");
    match &seen[0] {
        StreamEvent::PartStart {
            tool: Some(head), ..
        } => {
            assert_eq!(head.id.as_deref(), Some("call_1"));
            assert_eq!(head.name.as_deref(), Some("read"));
        }
        other => panic!("expected tool PartStart, got {other:?}"),
    }
    match (&seen[1], &seen[2]) {
        (
            StreamEvent::PartDelta {
                delta: PartDelta::ArgumentsChunk(first),
                ..
            },
            StreamEvent::PartDelta {
                delta: PartDelta::ArgumentsChunk(second),
                ..
            },
        ) => {
            assert_eq!(first, "{\"path\":");
            assert_eq!(second, "\"a.txt\"}");
        }
        other => panic!("expected argument chunks, got {other:?}"),
    }
    assert!(!outcome.has_effective_output);
}

#[tokio::test]
async fn retry_notification_splits_attempt_usages() {
    let deltas = events_stream(vec![
        text_delta("first"),
        usage_delta(10, 2, 12),
        ChatDelta::retry_notification(1, 3, 100, "retrying"),
        text_delta("second"),
        usage_delta(20, 4, 24),
        ChatDelta::finish("stop"),
    ]);

    let outcome = consume(
        stream::iter(deltas),
        CancellationToken::new(),
        None,
        |_seq, _event| {},
    )
    .await
    .expect("stream completes");

    assert_eq!(outcome.full_content, "firstsecond");
    assert_eq!(outcome.attempt_usages.len(), 2);
    assert_eq!(outcome.attempt_usages[0].prompt_tokens, Some(10));
    assert_eq!(outcome.attempt_usages[1].prompt_tokens, Some(20));
    assert_eq!(outcome.total_tokens, Some(24));
}

#[tokio::test]
async fn missing_usage_keeps_tokens_none() {
    let deltas = events_stream(vec![text_delta("no usage"), ChatDelta::finish("stop")]);

    let outcome = consume(
        stream::iter(deltas),
        CancellationToken::new(),
        None,
        |_seq, _event| {},
    )
    .await
    .expect("stream completes");

    assert_eq!(outcome.total_tokens, None);
    assert_eq!(outcome.prompt_tokens, None);
    assert!(outcome.attempt_usages.is_empty());
}

/// H6：`timeout` 是整段封顶，不是 chunk 间隔超时。
///
/// 流每 60ms 稳定产出一个 chunk（永不「卡住」），预算 100ms：
/// 若实现只看单次间隔，永远不会超时；正确实现应在累计 100ms 后失败。
#[tokio::test]
async fn timeout_caps_whole_call_even_when_chunks_keep_arriving() {
    let clock = Arc::new(ManualClock::starting_now());
    let request_started = clock.now();
    let chunks = events_of(&text_delta("a"))
        .into_iter()
        .chain(events_of(&text_delta("b")))
        .chain(events_of(&text_delta("c")))
        .collect();

    let result = consume_with_clock(
        PacedStream::new(clock.clone(), Duration::from_millis(60), chunks),
        CancellationToken::new(),
        Some(Duration::from_millis(100)),
        clock.as_ref(),
        request_started,
        |_seq, _event| {},
    )
    .await;

    match result {
        Err(StreamError::Timeout(partial)) => {
            assert_eq!(
                partial.full_content, "ab",
                "封顶预算用尽时应保留已到达的 chunk"
            );
        }
        other => panic!(
            "expected Timeout (整段封顶), got {:?}",
            other.map(|o| o.full_content)
        ),
    }
}

#[tokio::test]
async fn empty_stream_completes_without_output() {
    let deltas: Vec<Result<StreamEvent, ProviderError>> = vec![];

    let outcome = consume(
        stream::iter(deltas),
        CancellationToken::new(),
        None,
        |_seq, _event| {},
    )
    .await
    .expect("stream completes");

    assert_eq!(outcome.full_content, "");
    assert!(!outcome.has_effective_output);
    assert!(outcome.attempt_usages.is_empty());
}

// ─── StreamAccumulator 单测（迁自旧 chat 链路测试 b7） ───

#[test]
fn accumulator_text_only_collects_content_and_usage() {
    let mut accum = StreamAccumulator::new();

    apply(&mut accum, &text_delta("Hello"));
    apply(&mut accum, &text_delta(" world"));
    apply(&mut accum, &usage_delta(100, 50, 150));
    apply(&mut accum, &ChatDelta::finish("stop"));

    let outcome = accum.into_outcome();
    assert_eq!(outcome.full_content, "Hello world");
    assert_eq!(outcome.full_reasoning, "");
    assert_eq!(outcome.total_tokens, Some(150));
    assert_eq!(outcome.prompt_tokens, Some(100));
    assert_eq!(outcome.finish_reason.as_deref(), Some("stop"));
    assert!(outcome.has_effective_output);
}

#[test]
fn accumulator_reasoning_is_kept_separate_from_content() {
    let mut accum = StreamAccumulator::new();

    apply(&mut accum, &reasoning_delta("Let me think"));
    apply(&mut accum, &reasoning_delta("..."));
    apply(&mut accum, &text_delta("Answer"));
    apply(&mut accum, &ChatDelta::finish("stop"));

    let outcome = accum.into_outcome();
    assert_eq!(outcome.full_content, "Answer");
    assert_eq!(outcome.full_reasoning, "Let me think...");
    assert!(outcome.has_effective_output);
}

#[test]
fn accumulator_usage_overwrite_keeps_latest() {
    let mut accum = StreamAccumulator::new();

    apply(&mut accum, &usage_delta(100, 20, 120));
    apply(&mut accum, &usage_delta(100, 50, 150));

    let outcome = accum.into_outcome();
    assert_eq!(outcome.total_tokens, Some(150));
    assert_eq!(outcome.prompt_tokens, Some(100));
}

#[test]
fn accumulator_prefers_provider_total_when_consistent() {
    let mut accum = StreamAccumulator::new();
    let delta = ChatDelta {
        usage: Some(TokenUsage {
            prompt_tokens: 100,
            completion_tokens: 20,
            total_tokens: 130,
            ..Default::default()
        }),
        ..Default::default()
    };

    apply(&mut accum, &delta);
    let outcome = accum.into_outcome();

    assert_eq!(outcome.total_tokens, Some(130), "provider total wins");
    assert!(!outcome.estimated);
}

#[test]
fn accumulator_falls_back_when_total_below_sum() {
    let mut accum = StreamAccumulator::new();
    let delta = ChatDelta {
        usage: Some(TokenUsage {
            prompt_tokens: 100,
            completion_tokens: 20,
            total_tokens: 90,
            ..Default::default()
        }),
        ..Default::default()
    };

    apply(&mut accum, &delta);
    let outcome = accum.into_outcome();

    assert_eq!(outcome.total_tokens, Some(120), "P + C wins over bad total");
    assert!(outcome.estimated);
}

#[test]
fn accumulator_retry_splits_attempt_usages() {
    let mut accum = StreamAccumulator::new();

    apply(&mut accum, &usage_delta(100, 10, 110));
    apply(&mut accum, &ChatDelta::retry_notification(1, 3, 0, "retry"));
    apply(&mut accum, &usage_delta(200, 20, 220));

    let outcome = accum.into_outcome();

    assert_eq!(outcome.attempt_usages.len(), 2, "retry keeps both attempts");
    assert_eq!(outcome.attempt_usages[0].prompt_tokens, Some(100));
    assert_eq!(outcome.attempt_usages[1].prompt_tokens, Some(200));
    assert_eq!(
        outcome.prompt_tokens,
        Some(200),
        "latest attempt drives the outcome"
    );
}

#[test]
fn accumulator_empty_delta_has_no_effective_output() {
    let mut accum = StreamAccumulator::new();

    apply(&mut accum, &ChatDelta::default());
    assert!(!accum.has_effective_output());

    apply(&mut accum, &usage_delta(100, 50, 150));
    assert!(!accum.has_effective_output());
}

#[test]
fn output_limit_finish_reasons_are_recognized() {
    for reason in ["length", "max_tokens", "MAX_TOKENS", "max_output_tokens"] {
        assert!(
            is_output_limit_reached(Some(reason)),
            "应识别为输出上限截断: {reason}"
        );
    }
    for reason in ["stop", "tool_calls", "end_turn", "STOP", ""] {
        assert!(
            !is_output_limit_reached(Some(reason)),
            "不得误判为输出上限截断: {reason}"
        );
    }
    assert!(!is_output_limit_reached(None));
}

// ─── 压缩链路（迁自旧 chat 链路测试 g4 / g6 / g7） ───

#[tokio::test]
async fn compaction_stream_forwards_text_and_finish_fragments() {
    let deltas = events_stream(vec![
        reasoning_delta("thinking"),
        ChatDelta {
            delta_tool_call_id: Some("tc_1".to_string()),
            ..Default::default()
        },
        ChatDelta {
            delta_tool_call_name: Some("search".to_string()),
            ..Default::default()
        },
        ChatDelta {
            delta_tool_call_arguments: Some("{}".to_string()),
            ..Default::default()
        },
        text_delta("Summary text"),
        ChatDelta::finish("stop"),
    ]);

    let emitted_text: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
    let emitted_finish: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
    let et = emitted_text.clone();
    let ef = emitted_finish.clone();

    let outcome = consume(
        stream::iter(deltas),
        CancellationToken::new(),
        Some(Duration::from_secs(30)),
        move |_seq, event| match event {
            StreamEvent::PartDelta {
                delta: PartDelta::Text(text),
                ..
            } if !text.is_empty() => et.lock().unwrap().push(text.clone()),
            StreamEvent::MessageEnd { finish, .. } => {
                ef.lock().unwrap().push(finish_to_str(finish))
            }
            _ => {}
        },
    )
    .await
    .expect("stream completes");

    assert_eq!(outcome.full_content, "Summary text");
    assert_eq!(outcome.full_reasoning, "thinking");
    assert_eq!(
        *emitted_text.lock().unwrap(),
        vec!["Summary text".to_string()]
    );
    assert_eq!(*emitted_finish.lock().unwrap(), vec!["stop".to_string()]);
}

#[tokio::test]
async fn compaction_summary_is_outcome_full_content() {
    let deltas = events_stream(vec![
        text_delta("The user asked about "),
        text_delta("Rust async patterns. "),
        text_delta("Key points: tokio::select!"),
        ChatDelta::finish("stop"),
    ]);

    let outcome = consume(
        stream::iter(deltas),
        CancellationToken::new(),
        Some(Duration::from_secs(30)),
        |_seq, _event| {},
    )
    .await
    .expect("stream completes");

    assert_eq!(
        outcome.full_content,
        "The user asked about Rust async patterns. Key points: tokio::select!"
    );
    assert!(outcome.has_effective_output);
    assert_eq!(outcome.finish_reason.as_deref(), Some("stop"));
}

#[tokio::test]
async fn compaction_cancel_returns_partial_summary() {
    let deltas = events_stream(vec![text_delta("Partial summary"), text_delta(" content")]);
    let token = CancellationToken::new();
    let handle = token.clone();

    let result = consume(
        stream::iter(deltas),
        token,
        Some(Duration::from_secs(30)),
        move |seq, _event| {
            if seq == 1 {
                handle.cancel();
            }
        },
    )
    .await;

    match result {
        Err(StreamError::Cancelled(partial)) => {
            assert!(partial.has_effective_output);
            assert_eq!(partial.full_content, "Partial summary");
        }
        other => panic!(
            "expected Cancelled with partial, got {:?}",
            other.map(|o| o.full_content)
        ),
    }
}

#[tokio::test(start_paused = true)]
async fn compaction_timeout_returns_partial_summary() {
    let result = consume(
        StallingStream::new(vec![text_delta("Partial")]),
        CancellationToken::new(),
        Some(Duration::from_secs(30)),
        |_seq, _event| {},
    )
    .await;

    match result {
        Err(StreamError::Timeout(partial)) => {
            assert!(partial.has_effective_output);
            assert_eq!(partial.full_content, "Partial");
        }
        other => panic!(
            "expected Timeout with partial, got {:?}",
            other.map(|o| o.full_content)
        ),
    }
}

#[tokio::test]
async fn compaction_provider_error_returns_partial_summary() {
    let mut deltas = events_stream(vec![text_delta("Partial summary before error")]);
    deltas.push(Err(ProviderError::StreamError(
        "provider failed".to_string(),
    )));

    let result = consume(
        stream::iter(deltas),
        CancellationToken::new(),
        Some(Duration::from_secs(30)),
        |_seq, _event| {},
    )
    .await;

    match result {
        Err(StreamError::Provider(_, partial)) => {
            assert!(partial.has_effective_output);
            assert_eq!(partial.full_content, "Partial summary before error");
        }
        other => panic!(
            "expected Provider error with partial, got {:?}",
            other.map(|o| o.full_content)
        ),
    }
}

// ─── A7：交错保序 ───

/// A7：同一轮内「正文 → 工具调用 → 正文」交错到达，折叠后正文按到达顺序拼接。
///
/// 可证伪信号：切换前 `ChatDelta` 没有部件边界，正文与工具片段的先后只能靠字段出现
/// 次序推断；切换后 `PartIndex` 显式区分正文（0）与工具（≥2），交错顺序不再丢失。
#[tokio::test]
async fn interleaved_text_and_tool_parts_keep_arrival_order() {
    let events: Vec<Result<StreamEvent, ProviderError>> = vec![
        Ok(StreamEvent::PartStart {
            index: TEXT_PART_INDEX,
            kind: PartKind::Text,
            tool: None,
        }),
        Ok(StreamEvent::PartDelta {
            index: TEXT_PART_INDEX,
            delta: PartDelta::Text("before".to_string()),
        }),
        Ok(StreamEvent::PartStart {
            index: TOOL_PART_INDEX_BASE,
            kind: PartKind::ToolCall,
            tool: Some(ToolCallHead {
                id: Some("call_1".to_string()),
                name: Some("read".to_string()),
            }),
        }),
        Ok(StreamEvent::PartDelta {
            index: TOOL_PART_INDEX_BASE,
            delta: PartDelta::ArgumentsChunk("{\"path\":\"a.txt\"}".to_string()),
        }),
        Ok(StreamEvent::PartEnd {
            index: TOOL_PART_INDEX_BASE,
        }),
        Ok(StreamEvent::PartDelta {
            index: TEXT_PART_INDEX,
            delta: PartDelta::Text("after".to_string()),
        }),
        Ok(StreamEvent::MessageEnd {
            finish: FinishReason::Stop,
            usage: None,
        }),
    ];

    let mut tools = ToolCallAccumulator::new();
    let outcome = consume(
        stream::iter(events),
        CancellationToken::new(),
        None,
        |_seq, event| {
            tools.apply_stream_event(event);
        },
    )
    .await
    .expect("stream completes");

    assert_eq!(
        outcome.full_content, "beforeafter",
        "正文片段必须按到达顺序拼接，不因中间插入工具部件而重排"
    );
    assert_eq!(outcome.finish_reason.as_deref(), Some("stop"));

    let finalized = tools.finalize_all(ToolCallBoundary::FinishReason);
    assert_eq!(finalized.len(), 1, "工具部件应独立成组");
    assert_eq!(finalized[0].tool_id, "call_1");
    assert_eq!(finalized[0].tool_name, "read");
    assert_eq!(
        finalized[0].arguments,
        serde_json::json!({ "path": "a.txt" })
    );
}
