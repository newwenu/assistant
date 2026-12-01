// 参考: docs/store/I69a-agent-orchestration-base-spec.md §6.5 / §8.1 — 模板读写。
// 与台账共用同一连接句柄；语义校验只在本层做，未通过的模板不写库（I69b §2.4）。

use assistant_storage::orchestration as store;
use assistant_storage::orchestration::{SharedConn, TemplateRow};

use crate::model::WorkflowTemplate;
use crate::template_compat::{summarize, TemplateSummary};
use crate::validate::{load_template, validate, LoadError, ValidateError};

#[derive(Debug, Clone, thiserror::Error)]
pub enum TemplateError {
    #[error(transparent)]
    Load(#[from] LoadError),
    #[error("template storage failure: {0}")]
    Backend(String),
}

/// 模板三表的读写入口：读侧把行还原成领域模板（含版本与语义校验），
/// 写侧先校验再整行替换（`id` 已存在即覆盖，§6.5）。
pub struct TemplateStore {
    conn: SharedConn,
}

impl TemplateStore {
    pub fn new(conn: SharedConn) -> Self {
        Self { conn }
    }

    pub fn get(&self, id: &str) -> Result<Option<WorkflowTemplate>, TemplateError> {
        let row = store::with_conn(&self.conn, |conn| store::get_template(conn, id))
            .map_err(TemplateError::Backend)?;
        row.as_ref().map(row_template).transpose()
    }

    pub fn list(&self) -> Result<Vec<WorkflowTemplate>, TemplateError> {
        let rows =
            store::with_conn(&self.conn, store::list_templates).map_err(TemplateError::Backend)?;
        rows.iter().map(row_template).collect()
    }

    /// 列表容错入口（I90 §10 M1）：直接取原始行、逐行判定兼容性，不反序列化整份模板；
    /// 单行版本不等或 JSON 损坏只标记该行，不得中断整表（J15）。
    pub fn list_summaries(&self) -> Result<Vec<TemplateSummary>, TemplateError> {
        let rows =
            store::with_conn(&self.conn, store::list_templates).map_err(TemplateError::Backend)?;
        Ok(rows.iter().map(summarize).collect())
    }

    /// 删除（I90 §10 M5）：硬删，只删模板行，不级联 run 台账；`false` 表示目标不存在。
    pub fn delete(&self, id: &str) -> Result<bool, TemplateError> {
        store::with_conn(&self.conn, |conn| store::delete_template(conn, id))
            .map_err(TemplateError::Backend)
    }

    /// 只读模板名（run 概览的 `templateName` join）：不反序列化、不校验，
    /// 模板行缺失或损坏时回 `None`，不得因单个模板坏掉让整张 run 列表失败。
    pub fn name(&self, id: &str) -> Result<Option<String>, TemplateError> {
        let row = store::with_conn(&self.conn, |conn| store::get_template(conn, id))
            .map_err(TemplateError::Backend)?;
        Ok(row.map(|row| row.name))
    }

    /// 保存：校验未通过即返回全部 `issues` 且**不写库**；空表 = 已落库。
    pub fn save(
        &self,
        template: &WorkflowTemplate,
        now_ms: i64,
    ) -> Result<Vec<ValidateError>, TemplateError> {
        if let Err(errors) = validate(template) {
            return Ok(errors);
        }
        let spec_json = template
            .spec_json()
            .map_err(|err| TemplateError::Backend(err.to_string()))?;
        let layout_json = template
            .layout_json()
            .map_err(|err| TemplateError::Backend(err.to_string()))?;
        // `created_at` 保留首次落库值：覆盖保存只推进 `updated_at`（§6.5）。
        let created_at =
            store::with_conn(&self.conn, |conn| store::get_template(conn, &template.id))
                .map_err(TemplateError::Backend)?
                .map_or(now_ms, |row| row.created_at);
        let row = TemplateRow {
            id: template.id.clone(),
            name: template.name.clone(),
            version: template.version,
            spec_json,
            layout_json,
            created_at,
            updated_at: now_ms,
        };
        store::with_conn(&self.conn, |conn| store::save_template(conn, &row))
            .map_err(TemplateError::Backend)?;
        Ok(Vec::new())
    }
}

fn row_template(row: &TemplateRow) -> Result<WorkflowTemplate, TemplateError> {
    load_template(
        &row.id,
        &row.name,
        row.version,
        &row.spec_json,
        &row.layout_json,
    )
    .map_err(TemplateError::Load)
}
