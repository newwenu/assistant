// 参考: docs/store/I69a-agent-orchestration-base-spec.md §5.5 — 台账迁移写（run / node 两表）。
// 迁移合法性判定属 `run.rs` 的闭集，本文件只负责「判定通过后如何落库并发事件」。

use crate::event::{RunEvent, RunEventSink};
use crate::ledger::{LedgerError, NodeRunRecord, RunLedger, RunRecord};
use crate::model::NodeKind;
use crate::port::RunHost;
use crate::run::{transition_node, transition_run, NodeRunState, RunState};
use crate::{Orchestrator, OrchestratorError};

impl Orchestrator {
    pub(crate) fn set_run_state(
        &self,
        run: &mut RunRecord,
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

    /// run 收口：`waiting` 不能直达 `finished`（§8.2 迁移表），先回 `running` 再收口，
    /// 因此 gate 解决后前端会看到 `waiting → running → finished` 两条 run 级事件。
    pub(crate) fn settle_run_state(
        &self,
        run: &mut RunRecord,
        to: RunState,
    ) -> Result<(), LedgerError> {
        if run.state == RunState::Waiting && to == RunState::Finished {
            self.set_run_state(run, RunState::Running)?;
        }
        self.set_run_state(run, to)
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

    /// 唤醒后重读台账的节点行并补发事件：`resolve_workflow_gate` 只改台账不发声，
    /// 事件仍由循环发（§9.7 单发射点）。
    pub(crate) fn publish_node_snapshot(&self, rec: &NodeRunRecord) {
        self.events.publish(node_event(rec, self.host.now_ms()));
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
            let conversation_id = match node.kind {
                NodeKind::Turn => {
                    let params =
                        node.params
                            .as_ref()
                            .ok_or_else(|| OrchestratorError::MissingParams {
                                node_id: node.id.clone(),
                            })?;
                    if params.content.trim().is_empty() {
                        return Err(OrchestratorError::MissingParams {
                            node_id: node.id.clone(),
                        });
                    }
                    Some(
                        input
                            .node_conversations
                            .get(&node.id)
                            .cloned()
                            .unwrap_or_else(|| input.origin_conversation_id.clone()),
                    )
                }
                // `hitl` 不发起 turn：会话归属恒为 NULL，即使 `nodeConversations` 写了也不落该列（§9.5）。
                NodeKind::Hitl => None,
            };
            let rec = NodeRunRecord {
                run_id: input.run_id.clone(),
                node_id: node.id.clone(),
                kind: node.kind,
                conversation_id,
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
    run: &mut RunRecord,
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
    events.publish(node_event(rec, now));
    Ok(())
}

/// 节点级事件一律取自台账迁移后的行值（§1.1「字段来源」）。
fn node_event(rec: &NodeRunRecord, at: i64) -> RunEvent {
    RunEvent::NodeStateChanged {
        run_id: rec.run_id.clone(),
        node_id: rec.node_id.clone(),
        kind: rec.kind,
        state: rec.state,
        reason: rec.reason.clone(),
        turn_id: rec.turn_id.clone(),
        assistant_message_id: rec.assistant_message_id.clone(),
        note: rec.note.clone(),
        at,
    }
}
