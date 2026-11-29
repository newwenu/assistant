// 参考: docs/store/I69b-agent-orchestration-contract-spec.md §2.5 / §2.5.2 — run 概览映射。
// 派生量全部在这里算：`elapsedMs`（读时算）、`nodeCounts`（台账聚合）、`templateName`（join 模板表）；
// `budgets` 只在编排层进程内控制块有效，非本进程 / 已终态回 `null`（I69a §8.1）。

use assistant_orchestrator::{NodeRunRecord, RunBudgets, RunRecord, RunState};

use crate::protocol::{
    WorkflowNodeCountsDto, WorkflowRunBudgetsDto, WorkflowRunDto, WorkflowRunStateDto,
};

/// run 映射的宿主上下文：模板名、进程内预算快照与读时时刻。
pub struct RunDtoContext<'a> {
    pub template_name: Option<&'a str>,
    pub budgets: Option<RunBudgets>,
    pub now_ms: i64,
}

pub fn run_state_dto(state: RunState) -> WorkflowRunStateDto {
    match state {
        RunState::Pending => WorkflowRunStateDto::Pending,
        RunState::Running => WorkflowRunStateDto::Running,
        RunState::Waiting => WorkflowRunStateDto::Waiting,
        RunState::Finished => WorkflowRunStateDto::Finished,
        RunState::Failed => WorkflowRunStateDto::Failed,
        RunState::Cancelled => WorkflowRunStateDto::Cancelled,
        RunState::Orphaned => WorkflowRunStateDto::Orphaned,
    }
}

/// 台账聚合（INV8）：计数只从节点行读，不由事件序列累加。
pub fn node_counts(nodes: &[NodeRunRecord]) -> WorkflowNodeCountsDto {
    let mut counts = WorkflowNodeCountsDto {
        total: nodes.len() as i64,
        pending: 0,
        running: 0,
        waiting: 0,
        finished: 0,
        failed: 0,
        skipped: 0,
        cancelled: 0,
    };
    for node in nodes {
        match node.state {
            assistant_orchestrator::NodeRunState::Pending => counts.pending += 1,
            assistant_orchestrator::NodeRunState::Running => counts.running += 1,
            assistant_orchestrator::NodeRunState::Waiting => counts.waiting += 1,
            assistant_orchestrator::NodeRunState::Finished => counts.finished += 1,
            assistant_orchestrator::NodeRunState::Failed => counts.failed += 1,
            assistant_orchestrator::NodeRunState::Skipped => counts.skipped += 1,
            assistant_orchestrator::NodeRunState::Cancelled => counts.cancelled += 1,
        }
    }
    counts
}

pub fn to_run_dto(
    rec: &RunRecord,
    nodes: &[NodeRunRecord],
    ctx: &RunDtoContext<'_>,
) -> WorkflowRunDto {
    WorkflowRunDto {
        id: rec.id.clone(),
        template_id: rec.template_id.clone(),
        template_version: rec.template_version,
        template_name: ctx.template_name.map(str::to_string),
        origin_conversation_id: rec.origin_conversation_id.clone(),
        client_run_key: rec.client_run_key.clone(),
        state: run_state_dto(rec.state),
        reason: rec.reason.clone(),
        started_at: rec.started_at,
        updated_at: rec.updated_at,
        finished_at: rec.finished_at,
        elapsed_ms: elapsed_ms(rec, ctx.now_ms),
        budgets: ctx.budgets.map(budgets_dto),
        node_counts: node_counts(nodes),
    }
}

pub fn budgets_dto(budgets: RunBudgets) -> WorkflowRunBudgetsDto {
    WorkflowRunBudgetsDto {
        wall_clock_ms: budgets.wall_clock_ms,
        max_nodes: budgets.max_nodes.map(|v| v as i64),
        max_parallel: budgets.max_parallel.map(|v| v as i64),
    }
}

/// 墙钟差值：终态用 `finishedAt`，非终态用读时时刻；`startedAt` 缺失（≤0）回 `null`。
fn elapsed_ms(rec: &RunRecord, now_ms: i64) -> Option<i64> {
    if rec.started_at <= 0 {
        return None;
    }
    let end = rec.finished_at.unwrap_or(now_ms);
    Some((end - rec.started_at).max(0))
}
