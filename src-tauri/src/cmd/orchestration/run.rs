// 参考: docs/store/I69b-agent-orchestration-contract-spec.md §2.1 / §2.2 — run 发起、取消、单查、列表。
// 命令体只做参数映射与错误转换；调度、幂等键与驱动循环全在 `assistant-orchestrator`。
// run 相关的错误码映射（§2.3）只在本文件内实现，不另立集中错误文件。

use std::collections::BTreeMap;

use assistant_i18n::t;
use assistant_orchestrator::{
    NodeRunRecord, Orchestrator, OrchestratorError, RunRecord, RunStarted,
};
use assistant_storage::orchestration::{with_conn, SharedConn};
use tauri::{command, AppHandle};

use crate::adapters::orchestration::{start_input, to_run_dto, RunDtoContext, StartInputError};
use crate::boot::access;
use crate::protocol::{
    CommandErrorCodeDto, CommandErrorDto, WorkflowRunDto, WorkflowRunStartInputDto,
};

use super::template::{load_template, template_name};

const DEFAULT_LIST_LIMIT: i64 = 20;
const MAX_LIST_LIMIT: i64 = 100;

/// run 概览映射：模板名 + 进程内预算快照 + 读时时刻三处上下文在这里补齐。
pub fn run_dto_with_name(
    orchestrator: &Orchestrator,
    rec: &RunRecord,
    nodes: &[NodeRunRecord],
    template_name: Option<&str>,
) -> WorkflowRunDto {
    let ctx = RunDtoContext {
        template_name,
        budgets: orchestrator.budgets(&rec.id),
        now_ms: orchestrator.now_ms(),
    };
    to_run_dto(rec, nodes, &ctx)
}

pub fn run_dto(
    app: &AppHandle,
    orchestrator: &Orchestrator,
    rec: &RunRecord,
    nodes: &[NodeRunRecord],
) -> Result<WorkflowRunDto, CommandErrorDto> {
    let name = template_name(app, &rec.template_id)?;
    Ok(run_dto_with_name(orchestrator, rec, nodes, name.as_deref()))
}

/// 发起：命令立即返回台账快照，驱动循环交宿主侧 `spawn`（§9.7，命令层不另发事件）。
#[command]
pub async fn start_workflow_run(
    app: AppHandle,
    input: WorkflowRunStartInputDto,
) -> Result<WorkflowRunDto, CommandErrorDto> {
    let orchestrator =
        access::orchestration(&app).map_err(|err| CommandErrorDto::internal(err.to_string()))?;
    let template = load_template(&app, &input.template_id)?;

    let conn = access::orchestration_ledger(&app)
        .map_err(|err| CommandErrorDto::internal(err.to_string()))?
        .conn();
    let run_id = uuid::Uuid::new_v4().to_string();
    // 会话查询失败不能被吞成「会话不存在」：先记下，命中时改判存储失败。
    let db_error = std::cell::RefCell::new(None::<String>);
    let exists = |conversation_id: &str| match conversation_exists(&conn, conversation_id) {
        Ok(found) => found,
        Err(err) => {
            db_error.borrow_mut().get_or_insert(err);
            false
        }
    };
    let start = match start_input(&input, &template, run_id, exists) {
        Ok(start) => start,
        Err(err) => {
            if let Some(db_err) = db_error.borrow_mut().take() {
                log::warn!("workflow 发起前会话查询失败: {db_err}");
                return Err(storage_failure());
            }
            return Err(start_error(err));
        }
    };

    let started = orchestrator.start_run(start).map_err(run_error)?;
    let RunStarted { run, nodes, drive } = started;
    let dto = run_dto_with_name(&orchestrator, &run, &nodes, Some(&template.name));
    tauri::async_runtime::spawn(async move {
        match drive.await {
            Ok(outcome) => log::debug!(
                "workflow run {} 收口: {:?}",
                outcome.run.id,
                outcome.run.state
            ),
            Err(err) => log::error!("workflow run 驱动失败: {err}"),
        }
    });
    Ok(dto)
}

#[command]
pub fn cancel_workflow_run(app: AppHandle, run_id: String) -> Result<(), CommandErrorDto> {
    let orchestrator =
        access::orchestration(&app).map_err(|err| CommandErrorDto::internal(err.to_string()))?;
    orchestrator.get_run(&run_id).map_err(run_error)?;
    orchestrator.cancel_run(&run_id).map_err(run_error)?;
    Ok(())
}

#[command]
pub fn get_workflow_run(app: AppHandle, run_id: String) -> Result<WorkflowRunDto, CommandErrorDto> {
    let orchestrator =
        access::orchestration(&app).map_err(|err| CommandErrorDto::internal(err.to_string()))?;
    let (rec, nodes) = orchestrator.snapshot(&run_id).map_err(run_error)?;
    run_dto(&app, &orchestrator, &rec, &nodes)
}

/// 列表：过滤是检索条件不是断言，未命中回空表（§2.3）；`limit` 缺省 20、上限 100。
#[command]
pub fn list_workflow_runs(
    app: AppHandle,
    template_id: Option<String>,
    origin_conversation_id: Option<String>,
    limit: Option<i64>,
) -> Result<Vec<WorkflowRunDto>, CommandErrorDto> {
    let orchestrator =
        access::orchestration(&app).map_err(|err| CommandErrorDto::internal(err.to_string()))?;
    let limit = limit.unwrap_or(DEFAULT_LIST_LIMIT).clamp(1, MAX_LIST_LIMIT);
    let snapshots = orchestrator
        .list_run_snapshots(
            template_id.as_deref(),
            origin_conversation_id.as_deref(),
            limit,
        )
        .map_err(run_error)?;

    // 同一模板只查一次名，避免逐条重复读模板行。
    let mut names: BTreeMap<String, Option<String>> = BTreeMap::new();
    let mut out = Vec::with_capacity(snapshots.len());
    for (rec, nodes) in &snapshots {
        let name = match names.get(&rec.template_id) {
            Some(name) => name.clone(),
            None => {
                let name = template_name(&app, &rec.template_id)?;
                names.insert(rec.template_id.clone(), name.clone());
                name
            }
        };
        out.push(run_dto_with_name(
            &orchestrator,
            rec,
            nodes,
            name.as_deref(),
        ));
    }
    Ok(out)
}

/// 发起入参：键写错属参数非法，会话不存在复用既有会话码（§2.3）。
fn start_error(err: StartInputError) -> CommandErrorDto {
    match err {
        StartInputError::UnknownNodeKey { .. } => reject("workflow.node_conversations_invalid"),
        StartInputError::ConversationNotFound { .. } => CommandErrorDto::new(
            CommandErrorCodeDto::ConversationNotFound,
            t("error.conversation_not_found"),
        ),
    }
}

/// 本组命令可命中的 `OrchestratorError` 逐一映射；其余属未预期，降级为内部错误。
fn run_error(err: OrchestratorError) -> CommandErrorDto {
    match err {
        OrchestratorError::EmptyTemplate { .. } => reject("workflow.template_empty"),
        OrchestratorError::InvalidTemplate { .. }
        | OrchestratorError::MissingParams { .. }
        | OrchestratorError::UnsupportedNodeKind { .. }
        | OrchestratorError::UnknownNodeBinding { .. } => reject("workflow.template_invalid"),
        OrchestratorError::RunNotFound { .. } => reject("workflow.run_not_found"),
        OrchestratorError::Ledger(_) => storage_failure(),
        other => CommandErrorDto::internal(other.to_string()),
    }
}

fn reject(key: &str) -> CommandErrorDto {
    CommandErrorDto::new(CommandErrorCodeDto::Validation, t(key))
}

fn storage_failure() -> CommandErrorDto {
    CommandErrorDto::new(
        CommandErrorCodeDto::StorageFailure,
        t("workflow.storage_failure"),
    )
}

fn conversation_exists(conn: &SharedConn, conversation_id: &str) -> Result<bool, String> {
    with_conn(conn, |conn| {
        assistant_storage::conversations::get_conversation_by_id(conn, conversation_id)
            .map(|row| row.is_some())
    })
}
