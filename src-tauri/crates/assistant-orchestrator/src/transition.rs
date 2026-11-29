// 参考: docs/store/I69a-agent-orchestration-base-spec.md §5.5 — 台账迁移写（run / node 两表）。
// 迁移合法性判定属 `run.rs` 的闭集，本文件只负责「判定通过后如何落库并发事件」。

use crate::event::{RunEvent, RunEventSink};
use crate::ledger::{LedgerError, NodeRunRecord, RunLedger};
use crate::model::NodeKind;
use crate::port::RunHost;
use crate::run::{transition_node, transition_run, NodeRunState, RunState};
use crate::{Orchestrator, OrchestratorError};

impl Orchestrator {
    pub(crate) fn set_run_state(
        &self,
        run: &mut crate::ledger::RunRecord,
        to: RunState,
    ) -> Result<(), LedgerError> {
        apply_run_state(
            self.host.as_ref(),
            self.ledger.as_ref(),
            self.events.as_ref(),
            run,
            to,
        )
    }

    pub(crate) fn set_node_state(
        &self,
        rec: &mut NodeRunRecord,
        to: NodeRunState,
        reason: Option<String>,
    ) -> Result<(), LedgerError> {
        apply_node_state(
            self.host.as_ref(),
            self.ledger.as_ref(),
            self.events.as_ref(),
            rec,
            to,
            reason,
        )
    }

    /// 建台账行前先做结构校验：结构错误必须在任何 turn 发起前返回。
    pub(crate) fn materialize_nodes(
        &self,
        input: &crate::orchestrator::RunStartInput,
    ) -> Result<Vec<NodeRunRecord>, OrchestratorError> {
        for node_id in input.node_conversations.keys() {
            if !input.template.nodes.iter().any(|node| &node.id == node_id) {
                return Err(OrchestratorError::UnknownNodeBinding {
                    node_id: node_id.clone(),
                });
            }
        }

        let mut nodes = Vec::with_capacity(input.template.nodes.len());
        for node in &input.template.nodes {
            if node.kind != NodeKind::Turn {
                return Err(OrchestratorError::UnsupportedNodeKind {
                    node_id: node.id.clone(),
                    kind: node.kind,
                });
            }
            let params = node
                .params
                .as_ref()
                .ok_or_else(|| OrchestratorError::MissingParams {
                    node_id: node.id.clone(),
                })?;
            if params.content.trim().is_empty() {
                return Err(OrchestratorError::MissingParams {
                    node_id: node.id.clone(),
                });
            }

            let conversation_id = input
                .node_conversations
                .get(&node.id)
                .cloned()
                .unwrap_or_else(|| input.origin_conversation_id.clone());
            let rec = NodeRunRecord {
                run_id: input.run_id.clone(),
                node_id: node.id.clone(),
                kind: node.kind,
                conversation_id: Some(conversation_id),
                turn_id: None,
                assistant_message_id: None,
                state: NodeRunState::Pending,
                attempt: 1,
                note: None,
                reason: None,
                started_at: None,
                finished_at: None,
            };
            self.ledger.save_node_run(&rec)?;
            nodes.push(rec);
        }
        Ok(nodes)
    }
}

pub(crate) fn apply_run_state(
    host: &dyn RunHost,
    ledger: &dyn RunLedger,
    events: &dyn RunEventSink,
    run: &mut crate::ledger::RunRecord,
    to: RunState,
) -> Result<(), LedgerError> {
    let next = transition_run(run.state, to);
    if next == run.state {
        return Ok(());
    }
    let now = host.now_ms();
    run.state = next;
    run.updated_at = now;
    if next.is_terminal() {
        run.finished_at = Some(now);
    }
    ledger.save_run(run)?;
    events.publish(RunEvent::RunStateChanged {
        run_id: run.id.clone(),
        state: next,
        reason: run.reason.clone(),
        at: now,
    });
    Ok(())
}

pub(crate) fn apply_node_state(
    host: &dyn RunHost,
    ledger: &dyn RunLedger,
    events: &dyn RunEventSink,
    rec: &mut NodeRunRecord,
    to: NodeRunState,
    reason: Option<String>,
) -> Result<(), LedgerError> {
    let next = transition_node(rec.state, to);
    if next == rec.state {
        return Ok(());
    }
    let now = host.now_ms();
    rec.state = next;
    rec.reason = reason;
    if next == NodeRunState::Running {
        rec.started_at = Some(now);
    }
    if next.is_terminal() {
        rec.finished_at = Some(now);
    }
    ledger.save_node_run(rec)?;
    events.publish(RunEvent::NodeStateChanged {
        run_id: rec.run_id.clone(),
        node_id: rec.node_id.clone(),
        state: next,
        reason: rec.reason.clone(),
        at: now,
    });
    Ok(())
}
