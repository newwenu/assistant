// 参考: docs/store/I69a-agent-orchestration-base-spec.md §6.3 — 保存期校验（纯函数）。
// 检测顺序固定：1 重复 id → 2 悬空边 → 3 环 → 其余语义项；错误累积、不首错即停。
// 结构错位的边不参与环检测，保证同一缺陷不被报成两类（A30）。

use std::collections::{HashMap, HashSet};

use serde::Deserialize;

use crate::model::{
    EdgeCondition, NodeKind, TurnNodeParams, WorkflowEdge, WorkflowGroup, WorkflowLayout,
    WorkflowNode, WorkflowTemplate, SCHEMA_VERSION,
};

/// 非法类闭集：恰 10 值，与 §6.3 表格逐行对应。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ValidateErrorKind {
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

/// 闭集自证清单：新增 / 删减非法类必须同步本数组（数量与内容都受断言约束）。
pub const VALIDATE_ERROR_KINDS: [ValidateErrorKind; 10] = [
    ValidateErrorKind::DuplicateId,
    ValidateErrorKind::DanglingEdge,
    ValidateErrorKind::Cycle,
    ValidateErrorKind::MissingRequiredParams,
    ValidateErrorKind::UnknownNodeKind,
    ValidateErrorKind::ConditionKindMismatch,
    ValidateErrorKind::GroupReferencesUnknownNode,
    ValidateErrorKind::EmptyGroup,
    ValidateErrorKind::DuplicateGroup,
    ValidateErrorKind::NodeInMultipleGroups,
];

/// 单条校验错误：`message` 只供展示、不作判据；定位至少带 `node_id` / `edge_id` / `group_id` 之一。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidateError {
    pub kind: ValidateErrorKind,
    pub node_id: Option<String>,
    pub edge_id: Option<String>,
    pub group_id: Option<String>,
    pub message: String,
}

impl ValidateError {
    fn node(kind: ValidateErrorKind, node_id: &str, message: String) -> Self {
        Self {
            kind,
            node_id: Some(node_id.to_string()),
            edge_id: None,
            group_id: None,
            message,
        }
    }

    fn edge(kind: ValidateErrorKind, edge_id: &str, message: String) -> Self {
        Self {
            kind,
            node_id: None,
            edge_id: Some(edge_id.to_string()),
            group_id: None,
            message,
        }
    }

    fn group(kind: ValidateErrorKind, group_id: &str, message: String) -> Self {
        Self {
            kind,
            node_id: None,
            edge_id: None,
            group_id: Some(group_id.to_string()),
            message,
        }
    }
}

/// 保存期校验入口：合法返回 `Ok(())`，非法返回全部错误（不首错即停）。
pub fn validate(template: &WorkflowTemplate) -> Result<(), Vec<ValidateError>> {
    let mut errors = Vec::new();
    check_duplicate_ids(template, &mut errors);
    check_dangling_edges(template, &mut errors);
    check_cycles(template, &mut errors);
    check_required_params(template, &mut errors);
    check_condition_kinds(template, &mut errors);
    check_groups(template, &mut errors);

    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors)
    }
}

/// 1. 同类内 id 重复：每个重复 id 只报一条（节点与边是两个命名空间）。
fn check_duplicate_ids(template: &WorkflowTemplate, errors: &mut Vec<ValidateError>) {
    let mut seen_nodes = HashSet::new();
    let mut reported_nodes = HashSet::new();
    for node in &template.nodes {
        if !seen_nodes.insert(node.id.as_str()) && reported_nodes.insert(node.id.as_str()) {
            errors.push(ValidateError::node(
                ValidateErrorKind::DuplicateId,
                &node.id,
                format!("node id `{}` is duplicated", node.id),
            ));
        }
    }

    let mut seen_edges = HashSet::new();
    let mut reported_edges = HashSet::new();
    for edge in &template.edges {
        if !seen_edges.insert(edge.id.as_str()) && reported_edges.insert(edge.id.as_str()) {
            errors.push(ValidateError::edge(
                ValidateErrorKind::DuplicateId,
                &edge.id,
                format!("edge id `{}` is duplicated", edge.id),
            ));
        }
    }
}

/// 2. 悬空边：`from` / `to` 任一不指向已存在的节点即拒。
fn check_dangling_edges(template: &WorkflowTemplate, errors: &mut Vec<ValidateError>) {
    let node_ids = existing_node_ids(template);
    for edge in &template.edges {
        let mut missing = Vec::new();
        if !node_ids.contains(edge.from.as_str()) {
            missing.push(edge.from.as_str());
        }
        if !node_ids.contains(edge.to.as_str()) {
            missing.push(edge.to.as_str());
        }
        if !missing.is_empty() {
            errors.push(ValidateError::edge(
                ValidateErrorKind::DanglingEdge,
                &edge.id,
                format!(
                    "edge `{}` points to unknown node(s): {}",
                    edge.id,
                    missing.join(", ")
                ),
            ));
        }
    }
}

const WHITE: u8 = 0;
const GRAY: u8 = 1;
const BLACK: u8 = 2;

/// 3. 环（含自环）：只走「两端都存在」的边，因此悬空边不会被报成环；
///    每条回边各报一条，自环由回边分支自然覆盖（A30）。
fn check_cycles(template: &WorkflowTemplate, errors: &mut Vec<ValidateError>) {
    let node_ids = existing_node_ids(template);
    let mut adjacency: HashMap<&str, Vec<&WorkflowEdge>> = HashMap::new();
    for edge in &template.edges {
        if node_ids.contains(edge.from.as_str()) && node_ids.contains(edge.to.as_str()) {
            adjacency.entry(edge.from.as_str()).or_default().push(edge);
        }
    }

    let mut colors: HashMap<&str, u8> = node_ids.iter().map(|id| (*id, WHITE)).collect();
    // 按模板声明顺序起走，保证同一模板的报错顺序可复现。
    for node in &template.nodes {
        if colors.get(node.id.as_str()).copied() == Some(WHITE) {
            walk(node.id.as_str(), &adjacency, &mut colors, errors);
        }
    }
}

fn walk<'a>(
    id: &'a str,
    adjacency: &HashMap<&'a str, Vec<&'a WorkflowEdge>>,
    colors: &mut HashMap<&'a str, u8>,
    errors: &mut Vec<ValidateError>,
) {
    colors.insert(id, GRAY);
    if let Some(outgoing) = adjacency.get(id) {
        for edge in outgoing {
            match colors.get(edge.to.as_str()).copied() {
                Some(WHITE) => walk(edge.to.as_str(), adjacency, colors, errors),
                Some(GRAY) => errors.push(ValidateError::edge(
                    ValidateErrorKind::Cycle,
                    &edge.id,
                    format!("edge `{}` closes a cycle", edge.id),
                )),
                _ => {}
            }
        }
    }
    colors.insert(id, BLACK);
}

/// 4. 缺必填参数：`turn` 节点的 `params.content` 缺失或为空。
fn check_required_params(template: &WorkflowTemplate, errors: &mut Vec<ValidateError>) {
    for node in &template.nodes {
        if node.kind != NodeKind::Turn {
            continue;
        }
        let missing = match node.params.as_ref() {
            None => true,
            Some(params) => params.content.trim().is_empty(),
        };
        if missing {
            errors.push(ValidateError::node(
                ValidateErrorKind::MissingRequiredParams,
                &node.id,
                format!("turn node `{}` requires non-empty content", node.id),
            ));
        }
    }
}

/// 6. 条件与类别不匹配：`hitl` 源只有 `onSuccess` / `onFailure` 相容，`turn` 源三值全相容（A31）。
fn check_condition_kinds(template: &WorkflowTemplate, errors: &mut Vec<ValidateError>) {
    let kinds: HashMap<&str, NodeKind> = template
        .nodes
        .iter()
        .map(|node| (node.id.as_str(), node.kind))
        .collect();
    for edge in &template.edges {
        let Some(kind) = kinds.get(edge.from.as_str()) else {
            // 悬空边已在第 2 项报过，这里不重复定位同一缺陷。
            continue;
        };
        let compatible = match kind {
            NodeKind::Turn => true,
            NodeKind::Hitl => !matches!(edge.condition, EdgeCondition::Always),
        };
        if !compatible {
            errors.push(ValidateError::edge(
                ValidateErrorKind::ConditionKindMismatch,
                &edge.id,
                format!(
                    "edge `{}` uses `always` from a hitl node `{}`",
                    edge.id, edge.from
                ),
            ));
        }
    }
}

/// 7–10. 分组项：悬空成员、空分组、id / title 重复、节点属多个分组。
fn check_groups(template: &WorkflowTemplate, errors: &mut Vec<ValidateError>) {
    let node_ids = existing_node_ids(template);

    for group in &template.groups {
        if group.node_ids.is_empty() {
            errors.push(ValidateError::group(
                ValidateErrorKind::EmptyGroup,
                &group.id,
                format!("group `{}` has no members", group.id),
            ));
        }
        for member in &group.node_ids {
            if !node_ids.contains(member.as_str()) {
                errors.push(ValidateError::node(
                    ValidateErrorKind::GroupReferencesUnknownNode,
                    member,
                    format!("group `{}` references unknown node `{member}`", group.id),
                ));
            }
        }
    }

    for (index, group) in template.groups.iter().enumerate() {
        let duplicated_id = template
            .groups
            .iter()
            .enumerate()
            .any(|(other, candidate)| other != index && candidate.id == group.id);
        if duplicated_id {
            errors.push(ValidateError::group(
                ValidateErrorKind::DuplicateGroup,
                &group.id,
                format!("group id `{}` is duplicated", group.id),
            ));
        }

        let duplicated_title = template
            .groups
            .iter()
            .enumerate()
            .any(|(other, candidate)| other != index && candidate.title == group.title);
        if duplicated_title {
            errors.push(ValidateError::group(
                ValidateErrorKind::DuplicateGroup,
                &group.id,
                format!("group title `{}` is duplicated", group.title),
            ));
        }
    }

    let mut memberships: HashMap<&str, HashSet<usize>> = HashMap::new();
    for (index, group) in template.groups.iter().enumerate() {
        for member in &group.node_ids {
            memberships
                .entry(member.as_str())
                .or_default()
                .insert(index);
        }
    }
    let mut reported = HashSet::new();
    for node in &template.nodes {
        let groups = memberships
            .get(node.id.as_str())
            .map(HashSet::len)
            .unwrap_or(0);
        if groups > 1 && reported.insert(node.id.as_str()) {
            errors.push(ValidateError::node(
                ValidateErrorKind::NodeInMultipleGroups,
                &node.id,
                format!("node `{}` belongs to {groups} groups", node.id),
            ));
        }
    }
}

fn existing_node_ids(template: &WorkflowTemplate) -> HashSet<&str> {
    template.nodes.iter().map(|node| node.id.as_str()).collect()
}

/// 读取侧错误：版本不等、JSON 损坏、语义非法三类。
#[derive(Debug, Clone, thiserror::Error)]
pub enum LoadError {
    #[error("template schema version {found} does not match current version {expected}")]
    VersionMismatch { found: i64, expected: i64 },
    #[error("template json is malformed: {0}")]
    Malformed(String),
    #[error("template is invalid ({} error(s))", .errors.len())]
    Invalid { errors: Vec<ValidateError> },
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawSpec {
    #[serde(default)]
    nodes: Vec<RawNode>,
    #[serde(default)]
    edges: Vec<WorkflowEdge>,
    #[serde(default)]
    groups: Vec<WorkflowGroup>,
}

/// 节点类别以字符串读入再映射：未知类别必须报 `UnknownNodeKind` 并定位到 `node_id`，
/// 不得让反序列化把未知值降级为默认态（A11）。
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawNode {
    id: String,
    kind: String,
    title: String,
    #[serde(default)]
    params: Option<TurnNodeParams>,
    #[serde(default)]
    group_id: Option<String>,
}

/// 读取侧入口（§8.1 的行形态）：`id` / `name` / `version` 是列，`spec_json` / `layout_json` 是两列。
/// `version` 与当前 schema 版本不等即拒绝，不降级、不迁移（A32 / D22）。
pub fn load_template(
    id: &str,
    name: &str,
    version: i64,
    spec_json: &str,
    layout_json: &str,
) -> Result<WorkflowTemplate, LoadError> {
    if version != SCHEMA_VERSION {
        return Err(LoadError::VersionMismatch {
            found: version,
            expected: SCHEMA_VERSION,
        });
    }

    let raw: RawSpec =
        serde_json::from_str(spec_json).map_err(|err| LoadError::Malformed(err.to_string()))?;
    let layout: WorkflowLayout = if layout_json.trim().is_empty() {
        WorkflowLayout::default()
    } else {
        serde_json::from_str(layout_json).map_err(|err| LoadError::Malformed(err.to_string()))?
    };

    let mut errors = Vec::new();
    let mut nodes = Vec::with_capacity(raw.nodes.len());
    for node in raw.nodes {
        let kind = match node.kind.as_str() {
            "turn" => NodeKind::Turn,
            "hitl" => NodeKind::Hitl,
            other => {
                errors.push(ValidateError::node(
                    ValidateErrorKind::UnknownNodeKind,
                    &node.id,
                    format!("node `{}` has unknown kind `{other}`", node.id),
                ));
                continue;
            }
        };
        nodes.push(WorkflowNode {
            id: node.id,
            kind,
            title: node.title,
            params: node.params,
            group_id: node.group_id,
        });
    }

    let template = WorkflowTemplate {
        id: id.to_string(),
        name: name.to_string(),
        version,
        nodes,
        edges: raw.edges,
        groups: raw.groups,
        layout,
    };

    if !errors.is_empty() {
        return Err(LoadError::Invalid { errors });
    }
    validate(&template).map_err(|errors| LoadError::Invalid { errors })?;
    Ok(template)
}
