// 参考: docs/store/I69a-agent-orchestration-base-spec.md §6.1 / §7.1 — 编译层（G6）：
// `TurnNodeParams` → `LaunchTurnSpec` 序列；只做纯数据映射，tap 由运行时按节点注入，
// provider / model 的空缺由宿主按会话当前值补齐。

use std::collections::BTreeMap;
use std::sync::Arc;

use crate::model::{NodeKind, WorkflowNode, WorkflowTemplate};
use crate::port::{LaunchTurnSpec, TurnTap};

/// 编译产物：一个 `turn` 节点的发起入参（不含 tap）。
///
/// `tool_override` 只做不透明转发（I90 §4 P7）：编排层不解释覆盖语义，
/// 解码与收紧都在宿主侧；因此本结构去掉 `Eq`（`Value` 只实现 `PartialEq`，§12 R5）。
#[derive(Debug, Clone, PartialEq)]
pub struct CompiledTurn {
    pub node_id: String,
    pub conversation_id: String,
    pub content: String,
    pub mode_id: Option<String>,
    pub provider_id: Option<String>,
    pub model_id: Option<String>,
    pub tool_override: Option<serde_json::Value>,
}

impl CompiledTurn {
    /// 单节点编译：`hitl` 节点不产生 turn（返回 `None`），`turn` 节点必须有非空常量参数。
    pub fn from_node(
        node: &WorkflowNode,
        conversation_id: &str,
    ) -> Result<Option<Self>, CompileError> {
        if node.kind != NodeKind::Turn {
            return Ok(None);
        }
        let params = node
            .params
            .as_ref()
            .ok_or_else(|| CompileError::MissingParams {
                node_id: node.id.clone(),
            })?;
        if params.content.trim().is_empty() {
            return Err(CompileError::MissingParams {
                node_id: node.id.clone(),
            });
        }
        Ok(Some(Self {
            node_id: node.id.clone(),
            conversation_id: conversation_id.to_string(),
            content: params.content.clone(),
            mode_id: params.mode_id.clone(),
            provider_id: params.provider_id.clone(),
            model_id: params.model_id.clone(),
            tool_override: params.tool_override.clone(),
        }))
    }

    /// 运行期补 tap：编译层不持有 tap，唯一注入点在这里（A8）。
    pub fn into_spec(self, tap: Arc<dyn TurnTap>) -> LaunchTurnSpec {
        LaunchTurnSpec {
            conversation_id: self.conversation_id,
            content: self.content,
            mode_id: self.mode_id,
            provider_id: self.provider_id,
            model_id: self.model_id,
            tool_override: self.tool_override,
            tap,
        }
    }
}

#[derive(Debug, Clone, thiserror::Error)]
pub enum CompileError {
    #[error("node {node_id} has no turn params")]
    MissingParams { node_id: String },
    #[error("node binding references unknown node {node_id}")]
    UnknownNodeBinding { node_id: String },
}

/// 模板 → 发起序列：按模板声明顺序输出，节点未绑会话时回落到 `origin_conversation_id`（D12）。
pub fn compile_turns(
    template: &WorkflowTemplate,
    origin_conversation_id: &str,
    node_conversations: &BTreeMap<String, String>,
) -> Result<Vec<CompiledTurn>, CompileError> {
    for node_id in node_conversations.keys() {
        if !template.nodes.iter().any(|node| &node.id == node_id) {
            return Err(CompileError::UnknownNodeBinding {
                node_id: node_id.clone(),
            });
        }
    }

    let mut turns = Vec::new();
    for node in &template.nodes {
        let conversation_id = node_conversations
            .get(&node.id)
            .map(String::as_str)
            .unwrap_or(origin_conversation_id);
        if let Some(turn) = CompiledTurn::from_node(node, conversation_id)? {
            turns.push(turn);
        }
    }
    Ok(turns)
}
