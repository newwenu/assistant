// 参考: docs/store/I69b-agent-orchestration-contract-spec.md §2.1 / §3.3 — 台账校正。
// 校正只前推不回退、不发起新 turn、不发事件；命令层只转发 runId 并映射结果。
// 校正相关的错误码映射（§2.3）只在本文件内实现，不另立集中错误文件。

use assistant_i18n::t;
use assistant_orchestrator::OrchestratorError;
use tauri::{command, AppHandle};

use crate::boot::access;
use crate::protocol::{CommandErrorCodeDto, CommandErrorDto, WorkflowRunDto};

use super::run::run_dto;

#[command]
pub fn reconcile_workflow_run(
    app: AppHandle,
    run_id: String,
) -> Result<WorkflowRunDto, CommandErrorDto> {
    let orchestrator =
        access::orchestration(&app).map_err(|err| CommandErrorDto::internal(err.to_string()))?;
    orchestrator.reconcile(&run_id).map_err(reconcile_error)?;
    let (rec, nodes) = orchestrator.snapshot(&run_id).map_err(reconcile_error)?;
    run_dto(&app, &orchestrator, &rec, &nodes)
}

/// 本命令可命中的 `OrchestratorError` 逐一映射；其余属未预期，降级为内部错误。
fn reconcile_error(err: OrchestratorError) -> CommandErrorDto {
    match err {
        OrchestratorError::RunNotFound { .. } => {
            CommandErrorDto::new(CommandErrorCodeDto::Validation, t("workflow.run_not_found"))
        }
        OrchestratorError::Ledger(_) => CommandErrorDto::new(
            CommandErrorCodeDto::StorageFailure,
            t("workflow.storage_failure"),
        ),
        other => CommandErrorDto::internal(other.to_string()),
    }
}
