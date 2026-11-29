// 参考: docs/store/I69a-agent-orchestration-base-spec.md §5.5 / §9.7 — 驱动循环与收口顺序。
// 本文件只放 `run()` 循环体、`JoinSet` 排空与收口；DTO 映射与 wire 类型不属本层。

use std::sync::atomic::Ordering;
use std::sync::Arc;

use tokio::sync::oneshot;
use tokio::task::JoinSet;

use crate::compile::CompiledTurn;
use crate::event::RunEventSink;
use crate::ledger::{LedgerError, NodeRunRecord, RunLedger, RunRecord};
use crate::model::WorkflowNode;
use crate::orchestrator::{RunControl, RunStartInput};
use crate::port::{RunHost, TurnStatusTap, TurnTap};
use crate::run::{NodeRunState, RunState};
use crate::schedule::{admit, plan, Slot};
use crate::tap::ChannelTap;
use crate::transition::apply_node_state;
use crate::validate::validate;
use crate::{
    Orchestrator, OrchestratorError, CANCELLED_REASON, DEFAULT_MAX_PARALLEL, LEDGER_REASON,
    SKIP_REASON,
};

#[derive(Debug, Clone)]
pub struct RunOutcome {
    pub run: RunRecord,
    pub nodes: Vec<NodeRunRecord>,
}

impl Orchestrator {
    /// 跑完一条 run：R3 支持跨会话并行、条件边、冲突域与并行上限（§9）。
    pub async fn run(&self, input: RunStartInput) -> Result<RunOutcome, OrchestratorError> {
        if input.template.nodes.is_empty() {
            return Err(OrchestratorError::EmptyTemplate {
                template_id: input.template.id.clone(),
            });
        }
        // 保存期校验在这里复用：非法模板（含环）不得进入发起阶段（A9）。
        if let Err(errors) = validate(&input.template) {
            return Err(OrchestratorError::InvalidTemplate { errors });
        }

        let max_parallel = input.max_parallel.unwrap_or(DEFAULT_MAX_PARALLEL).max(1);

        let now = self.host.now_ms();
        let mut run = RunRecord {
            id: input.run_id.clone(),
            template_id: input.template.id.clone(),
            template_version: input.template.version,
            origin_conversation_id: input.origin_conversation_id.clone(),
            client_run_key: input.client_run_key.clone(),
            state: RunState::Pending,
            reason: None,
            started_at: now,
            updated_at: now,
            finished_at: None,
        };
        self.ledger.create_run(&run)?;
        self.set_run_state(&mut run, RunState::Running)?;

        let mut nodes = match self.materialize_nodes(&input) {
            Ok(nodes) => nodes,
            Err(OrchestratorError::Ledger(err)) => return Ok(self.abort_for_ledger(run, err)),
            Err(err) => return Err(err),
        };

        let control = self.control_for(&input.run_id);
        let mut join_set: JoinSet<(NodeRunRecord, Option<LedgerError>)> = JoinSet::new();
        let mut ledger_failed = false;

        loop {
            // 取消优先于一切：先收口所有在跑任务，再统一置 cancelled（幂等）。
            if control.cancelled.load(Ordering::SeqCst) {
                self.drain_join_set(&mut nodes, &mut join_set).await;
                return Ok(self.finalize_cancelled(run, nodes, &control));
            }

            let ready = plan(&input.template, &nodes);
            for node_id in &ready.skip {
                let idx = node_index(&nodes, node_id);
                if let Err(err) = self.set_node_state(
                    &mut nodes[idx],
                    NodeRunState::Skipped,
                    Some(SKIP_REASON.to_string()),
                ) {
                    log::error!("跳过节点写入失败: run={} node={node_id} {err}", run.id);
                    ledger_failed = true;
                }
            }
            if ledger_failed {
                break;
            }
            // 跳过会把下游入边变成「已判定」，必须重新推进才能级联收口。
            if !ready.skip.is_empty() {
                continue;
            }

            let running_slots = control.running_slots();
            let candidates: Vec<Slot> = ready
                .activate
                .iter()
                .map(|node_id| {
                    let rec = &nodes[node_index(&nodes, node_id)];
                    let conversation_id = rec.conversation_id.clone().unwrap_or_default();
                    Slot {
                        workspace_root: self.host.workspace_root(&conversation_id),
                        conversation_id,
                        node_id: node_id.clone(),
                    }
                })
                .collect();
            let to_launch = admit(&candidates, &running_slots, max_parallel);

            if !to_launch.is_empty() {
                for node_id in &to_launch {
                    if control.cancelled.load(Ordering::SeqCst) {
                        break;
                    }
                    let idx = node_index(&nodes, node_id);
                    if let Err(err) =
                        self.set_node_state(&mut nodes[idx], NodeRunState::Running, None)
                    {
                        log::error!("运行节点写入失败: run={} node={node_id} {err}", run.id);
                        ledger_failed = true;
                        break;
                    }
                    let conversation_id = nodes[idx].conversation_id.clone().unwrap_or_default();
                    control.mark_running(Slot {
                        workspace_root: self.host.workspace_root(&conversation_id),
                        conversation_id,
                        node_id: node_id.clone(),
                    });
                    let node = input
                        .template
                        .nodes
                        .iter()
                        .find(|node| &node.id == node_id)
                        .expect("就绪节点必在模板中")
                        .clone();
                    let rec = nodes[idx].clone();
                    let host = self.host.clone();
                    let ledger = self.ledger.clone();
                    let events = self.events.clone();
                    join_set
                        .spawn(async move { drive_node(host, ledger, events, node, rec).await });
                }
                if ledger_failed {
                    break;
                }
                continue;
            }

            if join_set.is_empty() {
                // 无就绪、无在跑：若期间被取消，交回顶部统一收口。
                if control.cancelled.load(Ordering::SeqCst) {
                    continue;
                }
                break;
            }

            if let Some(result) = join_set.join_next().await {
                match result {
                    Ok((rec, err)) => {
                        if let Some(err) = err {
                            log::error!(
                                "节点台账写入失败: run={} node={} {err}",
                                run.id,
                                rec.node_id
                            );
                            ledger_failed = true;
                        }
                        control.forget_running(&rec.node_id);
                        let idx = node_index(&nodes, &rec.node_id);
                        nodes[idx].turn_id = rec.turn_id;
                        nodes[idx].assistant_message_id = rec.assistant_message_id;
                        if rec.state.is_terminal() {
                            nodes[idx].state = rec.state;
                            nodes[idx].reason = rec.reason;
                            nodes[idx].finished_at = rec.finished_at;
                        }
                    }
                    Err(err) => {
                        log::error!("节点任务异常: run={} {err}", run.id);
                    }
                }
            }
        }

        if control.cancelled.load(Ordering::SeqCst) {
            self.drain_join_set(&mut nodes, &mut join_set).await;
            return Ok(self.finalize_cancelled(run, nodes, &control));
        }

        if ledger_failed {
            run.reason = Some(LEDGER_REASON.to_string());
            if let Err(err) = self.set_run_state(&mut run, RunState::Failed) {
                log::error!("run {} 收口写入失败: {err}", run.id);
            }
            self.drop_control(&input.run_id);
            return Ok(RunOutcome { run, nodes });
        }

        let failed = nodes
            .iter()
            .any(|rec| matches!(rec.state, NodeRunState::Failed | NodeRunState::Cancelled));
        if !failed {
            if let Some(rec) = nodes.iter().find(|rec| !rec.state.is_terminal()) {
                self.drop_control(&input.run_id);
                return Err(OrchestratorError::Stalled {
                    node_id: rec.node_id.clone(),
                });
            }
        }

        let terminal = if failed {
            RunState::Failed
        } else {
            RunState::Finished
        };
        self.set_run_state(&mut run, terminal)?;
        self.drop_control(&input.run_id);
        Ok(RunOutcome { run, nodes })
    }

    /// 取消收口：清空在跑槽位，把未终态节点统一置 `cancelled`，run 置 `cancelled`。
    fn finalize_cancelled(
        &self,
        mut run: RunRecord,
        mut nodes: Vec<NodeRunRecord>,
        control: &RunControl,
    ) -> RunOutcome {
        control.take_running();
        for rec in nodes.iter_mut() {
            if rec.state.is_terminal() {
                continue;
            }
            if let Err(err) = self.set_node_state(
                rec,
                NodeRunState::Cancelled,
                Some(CANCELLED_REASON.to_string()),
            ) {
                log::error!(
                    "取消收口写入失败: run={} node={} {err}",
                    rec.run_id,
                    rec.node_id
                );
            }
        }
        run.reason = None;
        if let Err(err) = self.set_run_state(&mut run, RunState::Cancelled) {
            log::error!("run {} 取消收口写入失败: {err}", run.id);
        }
        self.drop_control(&run.id);
        RunOutcome { run, nodes }
    }

    /// 等待所有在跑任务结束，把各自返回的终态同步回内存（任务已自行落库与发事件）。
    async fn drain_join_set(
        &self,
        nodes: &mut [NodeRunRecord],
        join_set: &mut JoinSet<(NodeRunRecord, Option<LedgerError>)>,
    ) {
        while let Some(result) = join_set.join_next().await {
            match result {
                Ok((rec, err)) => {
                    if let Some(err) = err {
                        log::error!("取消期节点台账写入失败: node={} {err}", rec.node_id);
                    }
                    let idx = node_index(nodes, &rec.node_id);
                    nodes[idx].turn_id = rec.turn_id;
                    nodes[idx].assistant_message_id = rec.assistant_message_id;
                    if rec.state.is_terminal() {
                        nodes[idx].state = rec.state;
                        nodes[idx].reason = rec.reason;
                        nodes[idx].finished_at = rec.finished_at;
                    }
                }
                Err(err) => log::error!("取消期节点任务异常: {err}"),
            }
        }
    }

    fn abort_for_ledger(&self, mut run: RunRecord, err: LedgerError) -> RunOutcome {
        log::error!("台账写入失败，run {} 收口为 failed: {err}", run.id);
        run.reason = Some(LEDGER_REASON.to_string());
        if let Err(save_err) = self.set_run_state(&mut run, RunState::Failed) {
            log::error!("run {} 收口写入失败: {save_err}", run.id);
        }
        RunOutcome {
            run,
            nodes: Vec::new(),
        }
    }
}

/// 单节点执行：发起 turn → 等 tap 终态 → 落节点终态。运行于独立任务，可并行。
async fn drive_node(
    host: Arc<dyn RunHost>,
    ledger: Arc<dyn RunLedger>,
    events: Arc<dyn RunEventSink>,
    node: WorkflowNode,
    mut rec: NodeRunRecord,
) -> (NodeRunRecord, Option<LedgerError>) {
    let (tx, rx) = oneshot::channel();
    let tap: Arc<dyn TurnTap> = Arc::new(ChannelTap::new(tx));
    let compiled =
        match CompiledTurn::from_node(&node, rec.conversation_id.as_deref().unwrap_or_default()) {
            Ok(Some(compiled)) => compiled,
            _ => {
                let err = apply_node_state(
                    host.as_ref(),
                    ledger.as_ref(),
                    events.as_ref(),
                    &mut rec,
                    NodeRunState::Failed,
                    Some("compile".to_string()),
                )
                .err();
                return (rec, err);
            }
        };
    let spec = compiled.into_spec(tap);

    let (state, reason) = match host.launch_turn(spec).await {
        Ok(started) => {
            rec.turn_id = Some(started.turn_id);
            rec.assistant_message_id = Some(started.assistant_message_id);
            if let Err(err) = ledger.save_node_run(&rec) {
                return (rec, Some(err));
            }
            match rx.await {
                Ok(notice) => (node_state_from(notice.status), notice.error),
                Err(_) => {
                    log::error!("turn tap 通道丢失: run={} node={}", rec.run_id, rec.node_id);
                    (NodeRunState::Failed, Some("tap_lost".to_string()))
                }
            }
        }
        Err(err) => {
            log::warn!(
                "turn 发起被拒: run={} node={} reason={}",
                rec.run_id,
                rec.node_id,
                err.reason_label()
            );
            (NodeRunState::Failed, Some(err.reason_label().to_string()))
        }
    };

    let err = apply_node_state(
        host.as_ref(),
        ledger.as_ref(),
        events.as_ref(),
        &mut rec,
        state,
        reason,
    )
    .err();
    (rec, err)
}

fn node_index(nodes: &[NodeRunRecord], node_id: &str) -> usize {
    nodes
        .iter()
        .position(|rec| rec.node_id == node_id)
        .expect("节点必有台账行")
}

fn node_state_from(status: TurnStatusTap) -> NodeRunState {
    match status {
        TurnStatusTap::Completed => NodeRunState::Finished,
        TurnStatusTap::Cancelled => NodeRunState::Cancelled,
        TurnStatusTap::Failed | TurnStatusTap::Interrupted => NodeRunState::Failed,
    }
}
