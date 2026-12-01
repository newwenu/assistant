// 参考: docs/store/I69b-agent-orchestration-contract-spec.md §2.5 — 模板 DTO ↔ 领域映射。
// 语义面（`nodes` / `edges` / `groups`）与呈现面（`layout`）分列（INV13）；
// `hitl` 的 `params` 在这里归一化为 `null`（§2.5.2，不新增第 11 类校验）。

use std::collections::{BTreeMap, BTreeSet};

use assistant_orchestrator::{
    NodeKind, TemplateIncompatibility, TemplateSummary, TurnNodeParams, ValidateError,
    ValidateErrorKind, WorkflowEdge, WorkflowGroup, WorkflowLayout, WorkflowNode, WorkflowTemplate,
    SCHEMA_VERSION,
};

use super::node::node_kind_dto;
use crate::protocol::{
    TurnNodeParamsDto, TurnNodeToolOverrideDto, WorkflowEdgeConditionDto, WorkflowEdgeDto,
    WorkflowGroupDto, WorkflowLayoutDto, WorkflowNodeDto, WorkflowPositionDto, WorkflowSpecDto,
    WorkflowTemplateDto, WorkflowTemplateIncompatibilityDto, WorkflowTemplateSaveInputDto,
    WorkflowTemplateSummaryDto, WorkflowValidationIssueDto, WorkflowValidationIssueKindDto,
};

/// 白名单值域上限（I90 §4 P6）：单工具名长度与整表条数。
const MAX_TOOL_NAME_LEN: usize = 128;
const MAX_ENABLED_TOOLS: usize = 64;

pub fn to_template_dto(template: &WorkflowTemplate) -> WorkflowTemplateDto {
    WorkflowTemplateDto {
        id: template.id.clone(),
        name: template.name.clone(),
        version: template.version,
        spec: WorkflowSpecDto {
            nodes: template.nodes.iter().map(node_dto).collect(),
            edges: template.edges.iter().map(edge_dto).collect(),
            groups: template.groups.iter().map(group_dto).collect(),
        },
        layout: layout_dto(&template.layout),
    }
}

/// 摘要映射（I90 §10 M3）：兼容判定与计数由 `template_compat` 定稿，这里只换 DTO 形状。
pub fn to_summary_dto(summary: &TemplateSummary) -> WorkflowTemplateSummaryDto {
    WorkflowTemplateSummaryDto {
        id: summary.id.clone(),
        name: summary.name.clone(),
        version: summary.version,
        node_count: summary.node_count,
        edge_count: summary.edge_count,
        compatible: summary.incompatibility.is_none(),
        incompatible_reason: summary.incompatibility.map(incompatibility_dto),
    }
}

fn incompatibility_dto(reason: TemplateIncompatibility) -> WorkflowTemplateIncompatibilityDto {
    match reason {
        TemplateIncompatibility::VersionMismatch => {
            WorkflowTemplateIncompatibilityDto::VersionMismatch
        }
        TemplateIncompatibility::Malformed => WorkflowTemplateIncompatibilityDto::Malformed,
    }
}

/// 入参 → 领域：`version` 由宿主写 `SCHEMA_VERSION`，时间列与派生量一律不读入参。
///
/// 未知节点类别无法表示成领域闭集，按 §2.5.1 拒绝：只回这一类 `issues`、不继续校验，
/// 因为节点被丢弃后下游边会被连带报成悬空边，噪声掩盖真正的缺陷。
///
/// 覆盖值域校验（I90 §9 V1–V4）与这里同一出口：越界即回 `issues`，调用方不落库。
pub fn from_save_input(
    input: &WorkflowTemplateSaveInputDto,
) -> Result<WorkflowTemplate, Vec<WorkflowValidationIssueDto>> {
    let mut kind_issues = Vec::new();
    let mut override_issues = Vec::new();
    let mut nodes = Vec::with_capacity(input.spec.nodes.len());
    for node in &input.spec.nodes {
        let kind = match node.kind {
            crate::protocol::WorkflowNodeKindDto::Turn => NodeKind::Turn,
            crate::protocol::WorkflowNodeKindDto::Hitl => NodeKind::Hitl,
            crate::protocol::WorkflowNodeKindDto::Unknown => {
                kind_issues.push(WorkflowValidationIssueDto {
                    kind: WorkflowValidationIssueKindDto::UnknownNodeKind,
                    node_id: Some(node.id.clone()),
                    edge_id: None,
                    group_id: None,
                    message: format!("node `{}` has unknown kind", node.id),
                });
                continue;
            }
        };
        nodes.push(WorkflowNode {
            id: node.id.clone(),
            kind,
            title: node.title.clone(),
            // `hitl` 不消费 turn 参数：入参带了也归一化为 `null`（§2.5.2）。
            params: match kind {
                NodeKind::Turn => {
                    if let Some(issue) = node
                        .params
                        .as_ref()
                        .and_then(|params| override_issue(&node.id, params.tool_override.as_ref()))
                    {
                        override_issues.push(issue);
                    }
                    node.params.as_ref().map(params_from_dto)
                }
                NodeKind::Hitl => None,
            },
            group_id: node.group_id.clone(),
        });
    }
    if !kind_issues.is_empty() {
        return Err(kind_issues);
    }
    if !override_issues.is_empty() {
        return Err(override_issues);
    }

    Ok(WorkflowTemplate {
        id: input.id.trim().to_string(),
        name: input.name.trim().to_string(),
        version: SCHEMA_VERSION,
        nodes,
        edges: input.spec.edges.iter().map(edge_from_dto).collect(),
        groups: input.spec.groups.iter().map(group_from_dto).collect(),
        layout: layout_from_dto(&input.layout),
    })
}

pub fn issue_dto(err: &ValidateError) -> WorkflowValidationIssueDto {
    WorkflowValidationIssueDto {
        kind: issue_kind_dto(err.kind),
        node_id: err.node_id.clone(),
        edge_id: err.edge_id.clone(),
        group_id: err.group_id.clone(),
        message: err.message.clone(),
    }
}

fn issue_kind_dto(kind: ValidateErrorKind) -> WorkflowValidationIssueKindDto {
    match kind {
        ValidateErrorKind::DuplicateId => WorkflowValidationIssueKindDto::DuplicateId,
        ValidateErrorKind::DanglingEdge => WorkflowValidationIssueKindDto::DanglingEdge,
        ValidateErrorKind::Cycle => WorkflowValidationIssueKindDto::Cycle,
        ValidateErrorKind::MissingRequiredParams => {
            WorkflowValidationIssueKindDto::MissingRequiredParams
        }
        ValidateErrorKind::UnknownNodeKind => WorkflowValidationIssueKindDto::UnknownNodeKind,
        ValidateErrorKind::ConditionKindMismatch => {
            WorkflowValidationIssueKindDto::ConditionKindMismatch
        }
        ValidateErrorKind::GroupReferencesUnknownNode => {
            WorkflowValidationIssueKindDto::GroupReferencesUnknownNode
        }
        ValidateErrorKind::EmptyGroup => WorkflowValidationIssueKindDto::EmptyGroup,
        ValidateErrorKind::DuplicateGroup => WorkflowValidationIssueKindDto::DuplicateGroup,
        ValidateErrorKind::NodeInMultipleGroups => {
            WorkflowValidationIssueKindDto::NodeInMultipleGroups
        }
    }
}

fn node_dto(node: &WorkflowNode) -> WorkflowNodeDto {
    WorkflowNodeDto {
        id: node.id.clone(),
        kind: node_kind_dto(node.kind),
        title: node.title.clone(),
        params: match node.kind {
            NodeKind::Turn => node.params.as_ref().map(params_dto),
            NodeKind::Hitl => None,
        },
        group_id: node.group_id.clone(),
    }
}

fn params_dto(params: &TurnNodeParams) -> TurnNodeParamsDto {
    TurnNodeParamsDto {
        content: params.content.clone(),
        mode_id: params.mode_id.clone(),
        provider_id: params.provider_id.clone(),
        model_id: params.model_id.clone(),
        tool_override: params
            .tool_override
            .as_ref()
            .and_then(|value| serde_json::from_value(value.clone()).ok()),
    }
}

fn params_from_dto(params: &TurnNodeParamsDto) -> TurnNodeParams {
    TurnNodeParams {
        content: params.content.clone(),
        mode_id: params.mode_id.clone(),
        provider_id: params.provider_id.clone(),
        model_id: params.model_id.clone(),
        tool_override: params.tool_override.as_ref().and_then(tool_override_value),
    }
}

/// 覆盖入参 → 不透明 JSON：三段全继承归 `None`（U3 的规范形），其余原样落库。
fn tool_override_value(override_dto: &TurnNodeToolOverrideDto) -> Option<serde_json::Value> {
    if override_dto.max_tool_tier.is_none()
        && override_dto.approval_level.is_none()
        && override_dto.enabled_tools.is_none()
    {
        return None;
    }
    serde_json::to_value(override_dto).ok()
}

/// 单节点覆盖校验（I90 §9 V1–V4 / P6）：只查白名单值域，不查工具是否存在（V3）；
/// 空数组合法，表示「本节点无工具」（V2）。
///
/// 十类非法闭集不增（I69a §6.3）：覆盖越界归入既有「参数非法」一类，定位仍走 `nodeId`。
fn override_issue(
    node_id: &str,
    override_dto: Option<&TurnNodeToolOverrideDto>,
) -> Option<WorkflowValidationIssueDto> {
    let violation = tool_override_violation(override_dto?.enabled_tools.as_deref())?;
    Some(WorkflowValidationIssueDto {
        kind: WorkflowValidationIssueKindDto::MissingRequiredParams,
        node_id: Some(node_id.to_string()),
        edge_id: None,
        group_id: None,
        message: format!("node `{node_id}` tool override: {violation}"),
    })
}

fn tool_override_violation(tools: Option<&[String]>) -> Option<String> {
    let tools = tools?;
    if tools.len() > MAX_ENABLED_TOOLS {
        return Some(format!(
            "enabledTools has {} entries (max {MAX_ENABLED_TOOLS})",
            tools.len()
        ));
    }
    let mut seen = BTreeSet::new();
    for tool in tools {
        let name = tool.trim();
        if name.is_empty() {
            return Some("enabledTools contains a blank entry".to_string());
        }
        if name.chars().count() > MAX_TOOL_NAME_LEN {
            return Some(format!(
                "enabledTools entry is longer than {MAX_TOOL_NAME_LEN} chars"
            ));
        }
        if !seen.insert(name) {
            return Some(format!("enabledTools contains duplicate `{name}`"));
        }
    }
    None
}

fn edge_dto(edge: &WorkflowEdge) -> WorkflowEdgeDto {
    WorkflowEdgeDto {
        id: edge.id.clone(),
        from: edge.from.clone(),
        to: edge.to.clone(),
        condition: edge_condition_dto(edge.condition),
    }
}

fn edge_from_dto(edge: &WorkflowEdgeDto) -> WorkflowEdge {
    WorkflowEdge {
        id: edge.id.clone(),
        from: edge.from.clone(),
        to: edge.to.clone(),
        condition: edge_condition_from_dto(edge.condition),
    }
}

fn edge_condition_dto(
    condition: assistant_orchestrator::EdgeCondition,
) -> WorkflowEdgeConditionDto {
    use assistant_orchestrator::EdgeCondition;
    match condition {
        EdgeCondition::Always => WorkflowEdgeConditionDto::Always,
        EdgeCondition::OnSuccess => WorkflowEdgeConditionDto::OnSuccess,
        EdgeCondition::OnFailure => WorkflowEdgeConditionDto::OnFailure,
    }
}

fn edge_condition_from_dto(
    condition: WorkflowEdgeConditionDto,
) -> assistant_orchestrator::EdgeCondition {
    use assistant_orchestrator::EdgeCondition;
    match condition {
        WorkflowEdgeConditionDto::Always => EdgeCondition::Always,
        WorkflowEdgeConditionDto::OnSuccess => EdgeCondition::OnSuccess,
        WorkflowEdgeConditionDto::OnFailure => EdgeCondition::OnFailure,
    }
}

fn group_dto(group: &WorkflowGroup) -> WorkflowGroupDto {
    WorkflowGroupDto {
        id: group.id.clone(),
        title: group.title.clone(),
        node_ids: group.node_ids.clone(),
    }
}

fn group_from_dto(group: &WorkflowGroupDto) -> WorkflowGroup {
    WorkflowGroup {
        id: group.id.clone(),
        title: group.title.clone(),
        node_ids: group.node_ids.clone(),
    }
}

fn layout_dto(layout: &WorkflowLayout) -> WorkflowLayoutDto {
    WorkflowLayoutDto {
        positions: layout
            .positions
            .iter()
            .map(|(node_id, position)| {
                (
                    node_id.clone(),
                    WorkflowPositionDto {
                        x: position.x,
                        y: position.y,
                    },
                )
            })
            .collect::<BTreeMap<_, _>>(),
    }
}

fn layout_from_dto(layout: &WorkflowLayoutDto) -> WorkflowLayout {
    WorkflowLayout {
        positions: layout
            .positions
            .iter()
            .map(|(node_id, position)| {
                (
                    node_id.clone(),
                    assistant_orchestrator::Position {
                        x: position.x,
                        y: position.y,
                    },
                )
            })
            .collect(),
    }
}
