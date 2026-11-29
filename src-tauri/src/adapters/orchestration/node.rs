// 参考: docs/store/I69b-agent-orchestration-contract-spec.md §2.5 / §2.5.2 — 节点明细映射。
// `tokens` 的 join 只在本文件：按 `assistantMessageId` 读用量，零记录回 `null`（未知，不用 0 冒充）。

use assistant_orchestrator::{NodeKind, NodeRunRecord, NodeRunState};
use rusqlite::Connection;

use crate::protocol::{
    WorkflowNodeKindDto, WorkflowNodeRunDto, WorkflowNodeRunStateDto, WorkflowTokenUsageDto,
};

pub fn node_kind_dto(kind: NodeKind) -> WorkflowNodeKindDto {
    match kind {
        NodeKind::Turn => WorkflowNodeKindDto::Turn,
        NodeKind::Hitl => WorkflowNodeKindDto::Hitl,
    }
}

pub fn node_state_dto(state: NodeRunState) -> WorkflowNodeRunStateDto {
    match state {
        NodeRunState::Pending => WorkflowNodeRunStateDto::Pending,
        NodeRunState::Running => WorkflowNodeRunStateDto::Running,
        NodeRunState::Waiting => WorkflowNodeRunStateDto::Waiting,
        NodeRunState::Finished => WorkflowNodeRunStateDto::Finished,
        NodeRunState::Failed => WorkflowNodeRunStateDto::Failed,
        NodeRunState::Skipped => WorkflowNodeRunStateDto::Skipped,
        NodeRunState::Cancelled => WorkflowNodeRunStateDto::Cancelled,
    }
}

/// 用量 join：`hitl` 与未发起 turn 的节点没有 `assistant_message_id`，直接 `null`；
/// 读失败只降级本字段（`null`），不把节点明细整体打成错误。
pub fn node_tokens(conn: &Connection, rec: &NodeRunRecord) -> Option<WorkflowTokenUsageDto> {
    let message_id = rec.assistant_message_id.as_deref()?;
    match assistant_storage::token_usage::get_usage_by_message_id(conn, message_id) {
        Ok(usage) => usage.map(|usage| WorkflowTokenUsageDto {
            prompt_tokens: usage.prompt_tokens,
            completion_tokens: usage.completion_tokens,
            total_tokens: usage.total_tokens,
        }),
        Err(err) => {
            log::warn!(
                "节点用量读取失败: run={} node={} {err}",
                rec.run_id,
                rec.node_id
            );
            None
        }
    }
}

pub fn to_node_run_dto(
    rec: &NodeRunRecord,
    tokens: Option<WorkflowTokenUsageDto>,
) -> WorkflowNodeRunDto {
    WorkflowNodeRunDto {
        run_id: rec.run_id.clone(),
        node_id: rec.node_id.clone(),
        kind: node_kind_dto(rec.kind),
        conversation_id: rec.conversation_id.clone(),
        turn_id: rec.turn_id.clone(),
        assistant_message_id: rec.assistant_message_id.clone(),
        state: node_state_dto(rec.state),
        attempt: rec.attempt,
        note: rec.note.clone(),
        reason: rec.reason.clone(),
        started_at: rec.started_at,
        finished_at: rec.finished_at,
        tokens,
    }
}
