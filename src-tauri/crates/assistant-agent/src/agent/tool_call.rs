use std::collections::BTreeMap;

use assistant_protocol::core::llm::{
    PartDelta, PartIndex, PartKind, StreamEvent, ToolCallHead, TOOL_PART_INDEX_BASE,
};
use log::{error, warn};
use serde_json::Value;

/// 触发终结的边界，只用于日志与测试断言。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToolCallBoundary {
    NewTool,
    FinishReason,
    StreamEnd,
}

/// 累积完成的工具调用。`arguments` 已解析，`raw_arguments` 保留原始文本。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct FinalizedToolCall {
    pub tool_id: String,
    pub tool_name: String,
    pub raw_arguments: String,
    pub arguments: Value,
    pub is_error: bool,
    pub parse_error: Option<String>,
}

/// 单 callId 的 `ArgsDelta` 累计发射上限（UTF-8 字节，按 `char` 边界截断）。
const MAX_ARGS_DELTA_BYTES: usize = 4096;

#[derive(Debug, Clone, Default)]
struct PendingToolCall {
    tool_id: String,
    tool_name: String,
    raw_arguments: String,
    /// 已发出的 `ArgsDelta` 字节数（与 `raw_arguments` 独立，只用于限流）。
    args_emitted_bytes: usize,
    /// 触顶或快照不可续后关闭，此后该 callId 不再发 `ArgsDelta`。
    args_delta_closed: bool,
}

impl PendingToolCall {
    fn has_pending(&self) -> bool {
        !self.tool_id.is_empty()
    }

    fn has_meaningful_payload(&self) -> bool {
        !self.tool_name.is_empty() || !self.raw_arguments.is_empty()
    }

    fn start_new(&mut self, tool_id: String, tool_name: Option<String>) {
        self.tool_id = tool_id;
        self.tool_name = tool_name.unwrap_or_default();
        self.raw_arguments.clear();
        self.args_emitted_bytes = 0;
        self.args_delta_closed = false;
    }

    fn update_tool_name_if_missing(&mut self, tool_name: Option<String>) {
        if self.tool_name.is_empty() {
            self.tool_name = tool_name.unwrap_or_default();
        }
    }

    fn append_arguments(&mut self, arguments_chunk: &str) {
        self.raw_arguments.push_str(arguments_chunk);
    }

    fn replace_arguments(&mut self, arguments_snapshot: &str) {
        self.raw_arguments.clear();
        self.raw_arguments.push_str(arguments_snapshot);
    }

    /// 产出本次可发射的增量（已按上限截断）；`None` 表示不发。
    fn take_emit_chunk(&mut self, delta: &str) -> Option<String> {
        if self.args_delta_closed || delta.is_empty() {
            return None;
        }
        let remaining = MAX_ARGS_DELTA_BYTES.saturating_sub(self.args_emitted_bytes);
        if remaining == 0 {
            self.args_delta_closed = true;
            return None;
        }
        let chunk = if delta.len() <= remaining {
            delta.to_string()
        } else {
            self.args_delta_closed = true;
            delta[..floor_char_boundary(delta, remaining)].to_string()
        };
        self.args_emitted_bytes += chunk.len();
        if self.args_emitted_bytes >= MAX_ARGS_DELTA_BYTES {
            self.args_delta_closed = true;
        }
        Some(chunk)
    }

    fn finalize(&mut self, boundary: ToolCallBoundary) -> Option<FinalizedToolCall> {
        if !self.has_pending() {
            return None;
        }

        if !self.has_meaningful_payload() {
            self.tool_id.clear();
            self.tool_name.clear();
            self.raw_arguments.clear();
            return None;
        }

        let tool_id = std::mem::take(&mut self.tool_id);
        let tool_name = std::mem::take(&mut self.tool_name);
        let raw_arguments = std::mem::take(&mut self.raw_arguments);

        let (arguments, is_error, parse_error) = match serde_json::from_str::<Value>(&raw_arguments)
        {
            Ok(value) => (value, false, None),
            Err(e) => {
                let error_msg = e.to_string();
                let repaired = repair_truncated_json(&raw_arguments)
                    .and_then(|candidate| serde_json::from_str::<Value>(&candidate).ok());
                match repaired {
                    Some(value) => {
                        warn!(
                            "Tool call arguments repaired at boundary={:?}: tool_id={}, tool_name={}, raw_len={}",
                            boundary, tool_id, tool_name, raw_arguments.len()
                        );
                        (value, false, Some(error_msg))
                    }
                    None => {
                        error!(
                            "Tool call arguments parsing failed at boundary={:?}: tool_id={}, tool_name={}, raw_len={}, error={}",
                            boundary, tool_id, tool_name, raw_arguments.len(), error_msg
                        );
                        (Value::Object(serde_json::Map::new()), true, Some(error_msg))
                    }
                }
            }
        };

        Some(FinalizedToolCall {
            tool_id,
            tool_name,
            raw_arguments,
            arguments,
            is_error,
            parse_error,
        })
    }
}

/// 对截断 JSON 做最小补全（补齐未闭合字符串与括号）。
pub fn repair_truncated_json(raw: &str) -> Option<String> {
    let mut in_string = false;
    let mut escape = false;
    let mut stack: Vec<u8> = Vec::new();
    let mut last_significant: Option<u8> = None;

    for &b in raw.as_bytes() {
        if escape {
            escape = false;
            continue;
        }
        if in_string {
            match b {
                b'\\' => escape = true,
                b'"' => {
                    in_string = false;
                    last_significant = Some(b'"');
                }
                _ => {}
            }
            continue;
        }
        match b {
            b'"' => {
                in_string = true;
                last_significant = Some(b'"');
            }
            b'{' => {
                stack.push(b'{');
                last_significant = Some(b'{');
            }
            b'[' => {
                stack.push(b'[');
                last_significant = Some(b'[');
            }
            b'}' => {
                if stack.pop() != Some(b'{') {
                    return None;
                }
                last_significant = Some(b'}');
            }
            b']' => {
                if stack.pop() != Some(b'[') {
                    return None;
                }
                last_significant = Some(b']');
            }
            b' ' | b'\t' | b'\n' | b'\r' => {}
            other => last_significant = Some(other),
        }
    }

    if !in_string && stack.is_empty() {
        return None;
    }

    if !in_string {
        if let Some(b',') | Some(b':') = last_significant {
            return None;
        }
    }

    let mut out = String::with_capacity(raw.len() + stack.len() + 1);
    out.push_str(raw);
    if in_string {
        out.push('"');
    }
    while let Some(c) = stack.pop() {
        out.push(match c {
            b'{' => '}',
            b'[' => ']',
            _ => unreachable!(),
        });
    }
    Some(out)
}

#[derive(Debug, Clone, Default)]
pub struct ToolCallDeltaOutcome {
    pub finalized_previous: Option<FinalizedToolCall>,
    /// 新建 pending 的身份声明（`params_chunk` 为空串），先于 `params_partial` 发出。
    pub opened: Option<ToolCallParamsChunk>,
    pub params_partial: Option<ToolCallParamsChunk>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolCallParamsChunk {
    pub tool_id: String,
    pub tool_name: String,
    pub params_chunk: String,
}

/// 重试丢弃时需要补发终态的调用身份：`ArgsDelta` 已声明过，不能凭空消失。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiscardedToolCall {
    pub tool_id: String,
    pub tool_name: String,
}

/// 跨 chunk 累积工具调用参数。provider 只负责透传片段与快照标记，分组与拼接在此完成。
#[derive(Debug, Clone, Default)]
pub struct ToolCallAccumulator {
    pending: BTreeMap<usize, PendingToolCall>,
    /// 工具部件开启时的身份声明，按 `PartIndex` 暂存，供后续参数片段补全 id / name。
    heads: BTreeMap<PartIndex, ToolCallHead>,
}

impl ToolCallAccumulator {
    pub fn new() -> Self {
        Self::default()
    }

    /// 从 provider 中立流事件累积。分组键由 `PartIndex` 决定，`PartStart` 声明身份、
    /// `PartDelta` 追加或覆盖参数、`PartEnd` 释放身份暂存。
    pub fn apply_stream_event(&mut self, event: &StreamEvent) -> ToolCallDeltaOutcome {
        match event {
            StreamEvent::PartStart {
                index,
                kind: PartKind::ToolCall,
                tool,
            } => {
                let head = tool.clone().unwrap_or_default();
                self.heads.insert(*index, head.clone());
                if head.id.as_ref().is_some_and(|id| !id.is_empty()) {
                    self.apply_delta(tool_part_key(*index), head.id, head.name, None, false)
                } else {
                    ToolCallDeltaOutcome::default()
                }
            }
            StreamEvent::PartDelta { index, delta } => {
                let head = self.heads.get(index).cloned().unwrap_or_default();
                match delta {
                    PartDelta::ArgumentsChunk(chunk) => self.apply_delta(
                        tool_part_key(*index),
                        head.id,
                        head.name,
                        Some(chunk.clone()),
                        false,
                    ),
                    PartDelta::ArgumentsSnapshot(snapshot) => self.apply_delta(
                        tool_part_key(*index),
                        head.id,
                        head.name,
                        Some(snapshot.clone()),
                        true,
                    ),
                    PartDelta::Text(_) | PartDelta::Reasoning(_) => ToolCallDeltaOutcome::default(),
                }
            }
            StreamEvent::PartEnd { index } => {
                self.heads.remove(index);
                ToolCallDeltaOutcome::default()
            }
            _ => ToolCallDeltaOutcome::default(),
        }
    }

    pub fn apply_delta(
        &mut self,
        key: usize,
        tool_id: Option<String>,
        tool_name: Option<String>,
        arguments: Option<String>,
        arguments_is_snapshot: bool,
    ) -> ToolCallDeltaOutcome {
        let mut outcome = ToolCallDeltaOutcome::default();
        let mut just_opened = false;

        let has_tool_id = tool_id.as_ref().is_some_and(|id| !id.is_empty());
        if !self.pending.contains_key(&key) {
            let start_id = if has_tool_id {
                tool_id.clone().filter(|id| !id.is_empty())
            } else if arguments_is_snapshot
                && tool_name.as_ref().is_some_and(|name| !name.is_empty())
            {
                Some(synthetic_tool_id(key))
            } else {
                None
            };
            let Some(start_id) = start_id else {
                return outcome;
            };
            let mut pending = PendingToolCall::default();
            pending.start_new(start_id, tool_name.clone());
            self.pending.insert(key, pending);
            just_opened = true;
        }

        let Some(pending) = self.pending.get_mut(&key) else {
            return outcome;
        };

        if let Some(tool_id) = tool_id.filter(|id| !id.is_empty()) {
            let is_new_tool = pending.tool_id != tool_id;
            if is_new_tool {
                outcome.finalized_previous = pending.finalize(ToolCallBoundary::NewTool);
                pending.start_new(tool_id, tool_name.clone());
                just_opened = true;
            } else {
                pending.update_tool_name_if_missing(tool_name.clone());
            }
        } else if tool_name.as_ref().is_some_and(|name| !name.is_empty()) {
            pending.update_tool_name_if_missing(tool_name.clone());
        }

        if just_opened {
            outcome.opened = Some(ToolCallParamsChunk {
                tool_id: pending.tool_id.clone(),
                tool_name: pending.tool_name.clone(),
                params_chunk: String::new(),
            });
        }

        if let Some(arguments) = arguments.filter(|a| !a.is_empty()) {
            if pending.has_pending() {
                let candidate = if arguments_is_snapshot {
                    match arguments.strip_prefix(pending.raw_arguments.as_str()) {
                        Some(suffix) => suffix.to_string(),
                        None => {
                            pending.args_delta_closed = true;
                            String::new()
                        }
                    }
                } else {
                    arguments.clone()
                };
                if arguments_is_snapshot {
                    pending.replace_arguments(&arguments);
                } else {
                    pending.append_arguments(&arguments);
                }
                if let Some(params_chunk) = pending.take_emit_chunk(&candidate) {
                    outcome.params_partial = Some(ToolCallParamsChunk {
                        tool_id: pending.tool_id.clone(),
                        tool_name: pending.tool_name.clone(),
                        params_chunk,
                    });
                }
            }
        }

        outcome
    }

    pub fn finalize_key(
        &mut self,
        key: &usize,
        boundary: ToolCallBoundary,
    ) -> Option<FinalizedToolCall> {
        let mut pending = self.pending.remove(key)?;
        pending.finalize(boundary)
    }

    pub fn finalize_all(&mut self, boundary: ToolCallBoundary) -> Vec<FinalizedToolCall> {
        let keys: Vec<_> = self.pending.keys().cloned().collect();
        keys.into_iter()
            .filter_map(|key| self.finalize_key(&key, boundary))
            .collect()
    }

    pub fn has_pending(&self) -> bool {
        self.pending.values().any(|p| p.has_pending())
    }

    /// 丢弃本次 attempt 已累积的片段（重试/重发前调用），返回必须补发终态的调用。
    ///
    /// 每个 pending 在建立时都已通过 `ArgsDelta` 对外声明过身份，`clear()` 不会回滚这些声明；
    /// 调用方必须为返回的每个调用补发终态，否则前端会留下永远停在 `preparing` 的卡片
    /// （I60 N21 / B15）。
    pub fn discard_pending(&mut self) -> Vec<DiscardedToolCall> {
        let discarded = self
            .pending
            .values()
            .filter(|pending| pending.has_pending())
            .map(|pending| DiscardedToolCall {
                tool_id: pending.tool_id.clone(),
                tool_name: pending.tool_name.clone(),
            })
            .collect();
        self.pending.clear();
        self.heads.clear();
        discarded
    }
}

/// 工具部件序号去掉基址即 provider 侧工具序号；分组键与合成 id 沿用旧口径。
fn tool_part_key(index: PartIndex) -> usize {
    index.saturating_sub(TOOL_PART_INDEX_BASE)
}

/// 无 id 的快照流（Gemini）按分组键合成稳定 id，保证同一轮内唯一。
fn synthetic_tool_id(key: usize) -> String {
    format!("call_{key}")
}

/// 不超过 `max` 的最大 `char` 边界（`max >= text.len()` 时返回长度）。
fn floor_char_boundary(text: &str, max: usize) -> usize {
    if max >= text.len() {
        return text.len();
    }
    let mut end = max;
    while end > 0 && !text.is_char_boundary(end) {
        end -= 1;
    }
    end
}
