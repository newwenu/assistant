// 参考: docs/store/I69a-agent-orchestration-base-spec.md §6.1–§6.2 — schema v1 冻结。
// 语义（`nodes` / `edges` / `groups`）参与校验与调度；`layout` 只呈现，两者分列（INV13 / D13）。
// 节点类别与边条件都是编译期闭集，不做运行时注册（INV5 / D18）。

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

/// 模板 schema 版本；`WorkflowTemplate::version` 必须与之相等才可加载（§6.2 第 8 条 / D22）。
/// I90 §4 P1：升为 2（节点级工具覆盖进 schema），v1 一律 `VersionMismatch` 拒载。
pub const SCHEMA_VERSION: i64 = 2;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkflowTemplate {
    pub id: String,
    pub name: String,
    pub version: i64,
    #[serde(default)]
    pub nodes: Vec<WorkflowNode>,
    #[serde(default)]
    pub edges: Vec<WorkflowEdge>,
    #[serde(default)]
    pub groups: Vec<WorkflowGroup>,
    #[serde(default)]
    pub layout: WorkflowLayout,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkflowNode {
    pub id: String,
    pub kind: NodeKind,
    pub title: String,
    pub params: Option<TurnNodeParams>,
    pub group_id: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum NodeKind {
    Turn,
    Hitl,
}

/// turn 节点参数：只接受常量，不接受对上游输出的引用（D11）。
///
/// `tool_override` 是不透明 JSON（I90 §4 P7）：编排层只转发、不解码，
/// 解码点唯一落在宿主的装配入口。因 `Value` 只有 `PartialEq`，本结构不再 derive `Eq`。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TurnNodeParams {
    pub content: String,
    pub mode_id: Option<String>,
    pub provider_id: Option<String>,
    pub model_id: Option<String>,
    /// 键缺失同样归 `None`（继承），兼容手写模板（I90 §4 P5）。
    pub tool_override: Option<serde_json::Value>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkflowEdge {
    pub id: String,
    pub from: String,
    pub to: String,
    pub condition: EdgeCondition,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum EdgeCondition {
    Always,
    OnSuccess,
    OnFailure,
}

/// 模板级分组：`group` 不在 `NodeKind` 闭集内，成员关系另由 `WorkflowNode::group_id` 冗余表达。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkflowGroup {
    pub id: String,
    pub title: String,
    pub node_ids: Vec<String>,
}

/// 呈现字段：坐标只用于画布，不参与校验与调度（INV13 / D13）。
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkflowLayout {
    #[serde(default)]
    pub positions: HashMap<String, Position>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Position {
    pub x: f64,
    pub y: f64,
}

/// `spec_json` 的序列化视图：只含语义（§8.1 的 `spec_json` 列口径），坐标不进此文档。
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct WorkflowSpecRef<'a> {
    nodes: &'a [WorkflowNode],
    edges: &'a [WorkflowEdge],
    groups: &'a [WorkflowGroup],
}

impl WorkflowTemplate {
    /// 语义文档：只序列化 `nodes` / `edges` / `groups`；`layout` 变更不改变本文档（A10）。
    pub fn spec_json(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string(&WorkflowSpecRef {
            nodes: &self.nodes,
            edges: &self.edges,
            groups: &self.groups,
        })
    }

    /// 呈现文档：只序列化坐标，落 `layout_json` 列（§8.1）。
    pub fn layout_json(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string(&self.layout)
    }
}
