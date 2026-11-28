// 参考: docs/store/I69b-agent-orchestration-contract-spec.md §2.2 — run 发起入参解析。
// 会话存在性由调用方给判定闭包（命令层读库，适配层只做映射与键校验），
// 未知 `nodeId` 键与会话不存在分属两个错误码（§2.3 映射表）。

use std::collections::BTreeMap;

use assistant_orchestrator::{RunStartInput, WorkflowTemplate};

use crate::protocol::WorkflowRunStartInputDto;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StartInputError {
    UnknownNodeKey { node_id: String },
    ConversationNotFound { conversation_id: String },
}

pub fn start_input(
    input: &WorkflowRunStartInputDto,
    template: &WorkflowTemplate,
    run_id: String,
    conversation_exists: impl Fn(&str) -> bool,
) -> Result<RunStartInput, StartInputError> {
    let mut node_conversations = BTreeMap::new();
    if let Some(bindings) = &input.node_conversations {
        for (node_id, conversation_id) in bindings {
            if !template.nodes.iter().any(|node| &node.id == node_id) {
                return Err(StartInputError::UnknownNodeKey {
                    node_id: node_id.clone(),
                });
            }
            if !conversation_exists(conversation_id) {
                return Err(StartInputError::ConversationNotFound {
                    conversation_id: conversation_id.clone(),
                });
            }
            node_conversations.insert(node_id.clone(), conversation_id.clone());
        }
    }

    if !conversation_exists(&input.origin_conversation_id) {
        return Err(StartInputError::ConversationNotFound {
            conversation_id: input.origin_conversation_id.clone(),
        });
    }

    let budgets = input.budgets.as_ref();
    Ok(RunStartInput {
        run_id,
        template: template.clone(),
        origin_conversation_id: input.origin_conversation_id.clone(),
        client_run_key: input
            .client_run_key
            .as_deref()
            .map(str::trim)
            .filter(|key| !key.is_empty())
            .map(str::to_string),
        node_conversations,
        // `None` = 未配置；0 / 负数同样按未配置处理，不得用 0 表示无限（INV11）。
        max_parallel: budgets
            .and_then(|b| b.max_parallel)
            .and_then(|v| usize::try_from(v).ok())
            .filter(|v| *v > 0),
        wall_clock_ms: budgets.and_then(|b| b.wall_clock_ms).filter(|v| *v > 0),
        max_nodes: budgets
            .and_then(|b| b.max_nodes)
            .and_then(|v| usize::try_from(v).ok())
            .filter(|v| *v > 0),
    })
}
