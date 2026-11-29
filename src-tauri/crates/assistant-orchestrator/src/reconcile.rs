// 参考: docs/store/I69a-agent-orchestration-base-spec.md §8.7 — `reconcile` 校正表。
// 只读三处事实（台账 / `is_conversation_busy` / `messages.status`），只前推不改回退；
// **不发事件、不唤醒循环、不发起 turn**（§8.4 末条）。

use crate::ledger::RunRecord;
use crate::run::{transition_node, transition_run, NodeRunState, RunState};
use crate::{
    Orchestrator, OrchestratorError, INTERRUPTED_REASON, MESSAGE_FAILED_REASON, ORPHANED_REASON,
};

impl Orchestrator {
    /// 把丢了事件的台账拉回事实：`running` 节点按「会话不忙 + 消息状态」前推到终态，
    /// 然后按 §9.1 重算 run 状态。`hitl` 的 `waiting`、`pending`、已终态行一律不动。
    pub fn reconcile(&self, run_id: &str) -> Result<RunRecord, OrchestratorError> {
        let Some(mut run) = self.ledger.get_run(run_id)? else {
            return Err(OrchestratorError::RunNotFound {
                run_id: run_id.to_string(),
            });
        };
        if run.state.is_terminal() {
            return Ok(run);
        }

        let now = self.host.now_ms();
        let mut nodes = self.ledger.list_node_runs(run_id)?;

        for rec in nodes.iter_mut() {
            if rec.state != NodeRunState::Running {
                continue;
            }
            let (Some(message_id), Some(conversation_id)) = (
                rec.assistant_message_id.as_deref(),
                rec.conversation_id.as_deref(),
            ) else {
                continue;
            };
            if self.host.is_conversation_busy(conversation_id) {
                continue;
            }
            let Some(status) = self.ledger.message_status(message_id)? else {
                continue;
            };
            let (to, reason) = match status.as_str() {
                "completed" => (NodeRunState::Finished, None),
                "failed" => (NodeRunState::Failed, Some(MESSAGE_FAILED_REASON)),
                "interrupted" => (NodeRunState::Failed, Some(INTERRUPTED_REASON)),
                "streaming" => (NodeRunState::Failed, Some(ORPHANED_REASON)),
                other => {
                    log::debug!(
                        "reconcile 跳过未知消息状态: run={run_id} node={} status={other}",
                        rec.node_id
                    );
                    continue;
                }
            };
            rec.state = transition_node(rec.state, to);
            rec.reason = reason.map(str::to_string);
            rec.finished_at = Some(now);
            self.ledger.save_node_run(rec)?;
        }

        // 崩溃窗口里停在 `pending` 的 run 先补到 `running`，否则终态前推不在闭集内。
        if run.state == RunState::Pending {
            run.state = transition_run(run.state, RunState::Running);
            run.updated_at = now;
            self.ledger.save_run(&run)?;
        }

        let unfinished: Vec<&crate::ledger::NodeRunRecord> = nodes
            .iter()
            .filter(|rec| !rec.state.is_terminal())
            .collect();
        let failed = nodes
            .iter()
            .any(|rec| matches!(rec.state, NodeRunState::Failed | NodeRunState::Cancelled));
        let target = if failed {
            RunState::Failed
        } else if unfinished.is_empty() {
            RunState::Finished
        } else if unfinished
            .iter()
            .all(|rec| rec.state == NodeRunState::Waiting)
        {
            RunState::Waiting
        } else {
            RunState::Running
        };

        if target != run.state {
            // `waiting` 不能直达 `finished`（§8.2），与循环收口同一走法。
            if run.state == RunState::Waiting && target == RunState::Finished {
                run.state = transition_run(run.state, RunState::Running);
            }
            run.state = transition_run(run.state, target);
            run.updated_at = now;
            if run.state.is_terminal() {
                run.finished_at = Some(now);
            }
            self.ledger.save_run(&run)?;
        }

        Ok(run)
    }
}
