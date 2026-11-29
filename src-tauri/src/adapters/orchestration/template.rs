// 参考: docs/store/I69b-agent-orchestration-contract-spec.md §2.5 — 模板 DTO ↔ 领域映射。
// 语义面（`nodes` / `edges` / `groups`）与呈现面（`layout`）分列（INV13）；
// `hitl` 的 `params` 在这里归一化为 `null`（§2.5.2，不新增第 11 类校验）。

use std::collections::BTreeMap;

use assistant_orchestrator::{
    NodeKind, TurnNodeParams, ValidateError, ValidateErrorKind, WorkflowEdge, WorkflowGroup,
    WorkflowLayout, WorkflowNode, WorkflowTemplate, SCHEMA_VERSION,
};

use super::node::node_kind_dto;
use crate::protocol::{
    TurnNodeParamsDto, WorkflowEdgeConditionDto, WorkflowEdgeDto, WorkflowGroupDto,
    WorkflowLayoutDto, WorkflowNodeDto, WorkflowPositionDto, WorkflowSpecDto, WorkflowTemplateDto,
    WorkflowTemplateSaveInputDto, WorkflowTemplateSummaryDto, WorkflowValidationIssueDto,
    WorkflowValidationIssueKindDto,
};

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

pub fn to_summary_dto(template: &WorkflowTemplate) -> WorkflowTemplateSummaryDto {
    WorkflowTemplateSummaryDto {
        id: template.id.clone(),
        name: template.name.clone(),
        version: template.version,
        node_count: template.nodes.len() as i64,
        edge_count: template.edges.len() as i64,
    }
}

/// 入参 → 领域：`version` 由宿主写 `SCHEMA_VERSION`，时间列与派生量一律不读入参。
///
/// 未知节点类别无法表示成领域闭集，按 §2.5.1 拒绝：只回这一类 `issues`、不继续校验，
/// 因为节点被丢弃后下游边会被连带报成悬空边，噪声掩盖真正的缺陷。
pub fn from_save_input(
    input: &WorkflowTemplateSaveInputDto,
) -> Result<WorkflowTemplate, Vec<WorkflowValidationIssueDto>> {
    let mut issues = Vec::new();
    let mut nodes = Vec::with_capacity(input.spec.nodes.len());
    for node in &input.spec.nodes {
        let kind = match node.kind {
            crate::protocol::WorkflowNodeKindDto::Turn => NodeKind::Turn,
            crate::protocol::WorkflowNodeKindDto::Hitl => NodeKind::Hitl,
            crate::protocol::WorkflowNodeKindDto::Unknown => {
                issues.push(WorkflowValidationIssueDto {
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
                NodeKind::Turn => node.params.as_ref().map(params_from_dto),
                NodeKind::Hitl => None,
            },
            group_id: node.group_id.clone(),
        });
    }
    if !issues.is_empty() {
        return Err(issues);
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
    }
}

fn params_from_dto(params: &TurnNodeParamsDto) -> TurnNodeParams {
    TurnNodeParams {
        content: params.content.clone(),
        mode_id: params.mode_id.clone(),
        provider_id: params.provider_id.clone(),
        model_id: params.model_id.clone(),
    }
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
