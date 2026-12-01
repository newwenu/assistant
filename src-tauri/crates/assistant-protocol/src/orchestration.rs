use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::agent::{ApprovalLevelDto, ToolTierDto};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, TS)]
#[serde(rename_all = "camelCase")]
pub enum WorkflowNodeKindDto {
    Turn,
    Hitl,
    Unknown,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, TS)]
#[serde(rename_all = "camelCase")]
pub enum WorkflowEdgeConditionDto {
    Always,
    OnSuccess,
    OnFailure,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, TS)]
#[serde(rename_all = "camelCase")]
pub enum WorkflowRunStateDto {
    Pending,
    Running,
    Waiting,
    Finished,
    Failed,
    Cancelled,
    Orphaned,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, TS)]
#[serde(rename_all = "camelCase")]
pub enum WorkflowNodeRunStateDto {
    Pending,
    Running,
    Waiting,
    Finished,
    Failed,
    Skipped,
    Cancelled,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, TS)]
#[serde(rename_all = "camelCase")]
pub enum WorkflowValidationIssueKindDto {
    DuplicateId,
    DanglingEdge,
    Cycle,
    MissingRequiredParams,
    UnknownNodeKind,
    ConditionKindMismatch,
    GroupReferencesUnknownNode,
    EmptyGroup,
    DuplicateGroup,
    NodeInMultipleGroups,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct WorkflowPositionDto {
    pub x: f64,
    pub y: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct WorkflowRunBudgetsDto {
    pub wall_clock_ms: Option<i64>,
    pub max_nodes: Option<i64>,
    pub max_parallel: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorkflowRunBudgetsInputDto {
    #[ts(optional = nullable)]
    pub wall_clock_ms: Option<i64>,
    #[ts(optional = nullable)]
    pub max_nodes: Option<i64>,
    #[ts(optional = nullable)]
    pub max_parallel: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct WorkflowTokenUsageDto {
    pub prompt_tokens: i64,
    pub completion_tokens: i64,
    pub total_tokens: i64,
}

/// 节点级工具覆盖（I90 §4 P2–P3）：输入 DTO，三段均可缺省，缺省即继承；
/// 未知键在命令反序列化阶段即被拒（P9），不做宽松忽略。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TurnNodeToolOverrideDto {
    #[ts(optional = nullable)]
    pub max_tool_tier: Option<ToolTierDto>,
    #[ts(optional = nullable)]
    pub approval_level: Option<ApprovalLevelDto>,
    #[ts(optional = nullable)]
    pub enabled_tools: Option<Vec<String>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct TurnNodeParamsDto {
    pub content: String,
    pub mode_id: Option<String>,
    pub provider_id: Option<String>,
    pub model_id: Option<String>,
    /// 继承态写 `null`（P4 / P5）；与同结构另外四字段一致，前端声明为必填可空。
    pub tool_override: Option<TurnNodeToolOverrideDto>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct WorkflowNodeDto {
    pub id: String,
    pub kind: WorkflowNodeKindDto,
    pub title: String,
    pub params: Option<TurnNodeParamsDto>,
    pub group_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct WorkflowEdgeDto {
    pub id: String,
    pub from: String,
    pub to: String,
    pub condition: WorkflowEdgeConditionDto,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct WorkflowGroupDto {
    pub id: String,
    pub title: String,
    pub node_ids: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct WorkflowSpecDto {
    pub nodes: Vec<WorkflowNodeDto>,
    pub edges: Vec<WorkflowEdgeDto>,
    pub groups: Vec<WorkflowGroupDto>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct WorkflowLayoutDto {
    pub positions: BTreeMap<String, WorkflowPositionDto>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct WorkflowTemplateDto {
    pub id: String,
    pub name: String,
    pub version: i64,
    pub spec: WorkflowSpecDto,
    pub layout: WorkflowLayoutDto,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorkflowTemplateSaveInputDto {
    pub id: String,
    pub name: String,
    pub spec: WorkflowSpecDto,
    pub layout: WorkflowLayoutDto,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct WorkflowValidationIssueDto {
    pub kind: WorkflowValidationIssueKindDto,
    pub node_id: Option<String>,
    pub edge_id: Option<String>,
    pub group_id: Option<String>,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct WorkflowTemplateSaveResultDto {
    pub template: Option<WorkflowTemplateDto>,
    pub issues: Vec<WorkflowValidationIssueDto>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct WorkflowTemplateSummaryDto {
    pub id: String,
    pub name: String,
    pub version: i64,
    pub node_count: Option<i64>,
    pub edge_count: Option<i64>,
    pub compatible: bool,
    pub incompatible_reason: Option<WorkflowTemplateIncompatibilityDto>,
}

/// 不兼容原因（I90 §10 M2）：三值闭集的非兼容两项；兼容行的 `incompatibleReason` 为 `null`。
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, TS)]
#[serde(rename_all = "camelCase")]
pub enum WorkflowTemplateIncompatibilityDto {
    VersionMismatch,
    Malformed,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct WorkflowNodeCountsDto {
    pub total: i64,
    pub pending: i64,
    pub running: i64,
    pub waiting: i64,
    pub finished: i64,
    pub failed: i64,
    pub skipped: i64,
    pub cancelled: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct WorkflowRunDto {
    pub id: String,
    pub template_id: String,
    pub template_version: i64,
    pub template_name: Option<String>,
    pub origin_conversation_id: String,
    pub client_run_key: Option<String>,
    pub state: WorkflowRunStateDto,
    pub reason: Option<String>,
    pub started_at: i64,
    pub updated_at: i64,
    pub finished_at: Option<i64>,
    pub elapsed_ms: Option<i64>,
    pub budgets: Option<WorkflowRunBudgetsDto>,
    pub node_counts: WorkflowNodeCountsDto,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct WorkflowNodeRunDto {
    pub run_id: String,
    pub node_id: String,
    pub kind: WorkflowNodeKindDto,
    pub conversation_id: Option<String>,
    pub turn_id: Option<String>,
    pub assistant_message_id: Option<String>,
    pub state: WorkflowNodeRunStateDto,
    pub attempt: i64,
    pub note: Option<String>,
    pub reason: Option<String>,
    pub started_at: Option<i64>,
    pub finished_at: Option<i64>,
    pub tokens: Option<WorkflowTokenUsageDto>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct WorkflowRunEventDto {
    pub run_id: String,
    pub node_id: Option<String>,
    pub kind: Option<WorkflowNodeKindDto>,
    pub state: Option<WorkflowNodeRunStateDto>,
    pub run_state: Option<WorkflowRunStateDto>,
    pub reason: Option<String>,
    pub turn_id: Option<String>,
    pub assistant_message_id: Option<String>,
    pub note: Option<String>,
    pub at: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorkflowRunStartInputDto {
    pub template_id: String,
    pub origin_conversation_id: String,
    #[ts(optional = nullable)]
    pub node_conversations: Option<BTreeMap<String, String>>,
    #[ts(optional = nullable)]
    pub client_run_key: Option<String>,
    #[ts(optional = nullable)]
    pub budgets: Option<WorkflowRunBudgetsInputDto>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorkflowGateInputDto {
    pub run_id: String,
    pub node_id: String,
    pub proceed: bool,
    #[ts(optional = nullable)]
    pub note: Option<String>,
}
