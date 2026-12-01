// 参考: docs/store/I69b-agent-orchestration-contract-spec.md §2.1 / §2.4 — 模板读存两条命令。
// 命令体只做参数映射与错误转换；校验、落库与版本口径全在 `assistant-orchestrator`。
// 模板相关的错误码映射（§2.3）只在本文件内实现，不另立集中错误文件。

use assistant_i18n::t;
use assistant_orchestrator::{LoadError, TemplateError, TemplateStore, WorkflowTemplate};
use tauri::{command, AppHandle};

use crate::adapters::orchestration::{from_save_input, issue_dto, to_summary_dto, to_template_dto};
use crate::boot::access;
use crate::protocol::{
    CommandErrorCodeDto, CommandErrorDto, WorkflowTemplateDto, WorkflowTemplateSaveInputDto,
    WorkflowTemplateSaveResultDto, WorkflowTemplateSummaryDto,
};

/// 模板存储入口：与台账共用同一份连接句柄，不另开库。
pub fn store(app: &AppHandle) -> Result<TemplateStore, CommandErrorDto> {
    let ledger = access::orchestration_ledger(app)
        .map_err(|err| CommandErrorDto::internal(err.to_string()))?;
    Ok(TemplateStore::new(ledger.conn()))
}

/// 读模板并映射「不存在」：读路径命中不到即 `Validation`（保存路径不存在即创建，§2.3）。
pub fn load_template(app: &AppHandle, id: &str) -> Result<WorkflowTemplate, CommandErrorDto> {
    store(app)?
        .get(id)
        .map_err(template_error)?
        .ok_or_else(|| reject("workflow.template_not_found"))
}

/// run 概览的 `templateName` 取值：模板行缺失回 `None`，不让单行缺失打断列表。
pub fn template_name(
    app: &AppHandle,
    template_id: &str,
) -> Result<Option<String>, CommandErrorDto> {
    store(app)?.name(template_id).map_err(template_error)
}

/// 版本不等 / 存量模板不合法属校验类；反序列化与存储失败归存储类（§2.3）。
fn template_error(err: TemplateError) -> CommandErrorDto {
    match err {
        TemplateError::Load(LoadError::VersionMismatch { .. }) => {
            reject("workflow.schema_version_mismatch")
        }
        TemplateError::Load(LoadError::Invalid { .. }) => reject("workflow.template_invalid"),
        TemplateError::Load(LoadError::Malformed(_)) | TemplateError::Backend(_) => {
            storage_failure()
        }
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

#[command]
pub fn list_workflow_templates(
    app: AppHandle,
) -> Result<Vec<WorkflowTemplateSummaryDto>, CommandErrorDto> {
    // 列表容错（I90 §10 M1）：逐行判定兼容性，单行坏掉不得中断整表。
    let summaries = store(&app)?.list_summaries().map_err(template_error)?;
    Ok(summaries.iter().map(to_summary_dto).collect())
}

/// 删除模板（I90 §10 M4–M6）：硬删、不级联 run 台账；目标不存在即 `workflow.template_not_found`。
#[command]
pub fn delete_workflow_template(app: AppHandle, id: String) -> Result<(), CommandErrorDto> {
    if id.trim().is_empty() {
        return Err(reject("workflow.template_id_required"));
    }
    if !store(&app)?.delete(&id).map_err(template_error)? {
        return Err(reject("workflow.template_not_found"));
    }
    Ok(())
}

#[command]
pub fn get_workflow_template(
    app: AppHandle,
    id: String,
) -> Result<WorkflowTemplateDto, CommandErrorDto> {
    Ok(to_template_dto(&load_template(&app, &id)?))
}

/// 保存：`id` / `name` 的 trim 空值属命令被拒（走 `CommandError`）；
/// 语义校验失败不写库、在 `issues` 内返回（§2.4，不走错误码）。
#[command]
pub fn save_workflow_template(
    app: AppHandle,
    input: WorkflowTemplateSaveInputDto,
) -> Result<WorkflowTemplateSaveResultDto, CommandErrorDto> {
    if input.id.trim().is_empty() {
        return Err(reject("workflow.template_id_required"));
    }
    if input.name.trim().is_empty() {
        return Err(reject("workflow.template_name_required"));
    }
    let template = match from_save_input(&input) {
        Ok(template) => template,
        Err(issues) => {
            return Ok(WorkflowTemplateSaveResultDto {
                template: None,
                issues,
            })
        }
    };

    let now_ms = access::orchestration(&app)
        .map_err(|err| CommandErrorDto::internal(err.to_string()))?
        .now_ms();
    let issues = store(&app)?
        .save(&template, now_ms)
        .map_err(template_error)?;
    if !issues.is_empty() {
        return Ok(WorkflowTemplateSaveResultDto {
            template: None,
            issues: issues.iter().map(issue_dto).collect(),
        });
    }
    Ok(WorkflowTemplateSaveResultDto {
        template: Some(to_template_dto(&template)),
        issues: Vec::new(),
    })
}
