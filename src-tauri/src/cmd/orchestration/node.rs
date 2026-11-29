// 参考: docs/store/I69b-agent-orchestration-contract-spec.md §2.1 / §9.5 — 节点明细与 gate 解决。
// 命令体只做参数映射与错误转换；状态迁移与唤醒循环全在 `assistant-orchestrator`。
// 节点 / gate 相关的错误码映射（§2.3）只在本文件内实现，不另立集中错误文件。

use assistant_i18n::t;
use assistant_orchestrator::{NodeRunRecord, OrchestratorError};
use assistant_storage::orchestration::{with_conn, SharedConn};
use tauri::{command, AppHandle};

use crate::adapters::orchestration::{node_tokens, to_node_run_dto};
use crate::boot::access;
use crate::protocol::{
    CommandErrorCodeDto, CommandErrorDto, WorkflowGateInputDto, WorkflowNodeRunDto,
};

#[command]
pub fn list_workflow_node_runs(
    app: AppHandle,
    run_id: String,
) -> Result<Vec<WorkflowNodeRunDto>, CommandErrorDto> {
    let orchestrator =
        access::orchestration(&app).map_err(|err| CommandErrorDto::internal(err.to_string()))?;
    let (_, nodes) = orchestrator.snapshot(&run_id).map_err(node_error)?;
    let conn = access::orchestration_ledger(&app)
        .map_err(|err| CommandErrorDto::internal(err.to_string()))?
        .conn();
    Ok(nodes.iter().map(|rec| node_dto(&conn, rec)).collect())
}

/// gate 解决：重复解决已终态节点返回既有行（幂等）；节点从未进入 `waiting` 才报
/// `NoPendingInteraction`（§2.3 映射表）。
#[command]
pub fn resolve_workflow_gate(
    app: AppHandle,
    input: WorkflowGateInputDto,
) -> Result<WorkflowNodeRunDto, CommandErrorDto> {
    let orchestrator =
        access::orchestration(&app).map_err(|err| CommandErrorDto::internal(err.to_string()))?;
    let rec = orchestrator
        .resolve_gate(
            &input.run_id,
            &input.node_id,
            input.proceed,
            input.note.clone(),
        )
        .map_err(node_error)?;
    let conn = access::orchestration_ledger(&app)
        .map_err(|err| CommandErrorDto::internal(err.to_string()))?
        .conn();
    Ok(node_dto(&conn, &rec))
}

/// 本组命令可命中的 `OrchestratorError` 逐一映射；其余属未预期，降级为内部错误。
fn node_error(err: OrchestratorError) -> CommandErrorDto {
    match err {
        OrchestratorError::RunNotFound { .. } => reject("workflow.run_not_found"),
        OrchestratorError::NodeNotFound { .. } => reject("workflow.node_not_found"),
        OrchestratorError::GateNotPending { .. } => CommandErrorDto::new(
            CommandErrorCodeDto::NoPendingInteraction,
            t("workflow.gate_not_pending"),
        ),
        OrchestratorError::Ledger(_) => CommandErrorDto::new(
            CommandErrorCodeDto::StorageFailure,
            t("workflow.storage_failure"),
        ),
        other => CommandErrorDto::internal(other.to_string()),
    }
}

fn reject(key: &str) -> CommandErrorDto {
    CommandErrorDto::new(CommandErrorCodeDto::Validation, t(key))
}

/// 用量 join 的读侧入口：`with_conn` 的失败只可能来自闭包，而本闭包不返回错误，
/// 兜底分支按「用量未知」降级（`null`），不把节点明细整体打成错误。
fn node_dto(conn: &SharedConn, rec: &NodeRunRecord) -> WorkflowNodeRunDto {
    with_conn(conn, |conn| {
        Ok::<_, String>(to_node_run_dto(rec, node_tokens(conn, rec)))
    })
    .unwrap_or_else(|_| to_node_run_dto(rec, None))
}
