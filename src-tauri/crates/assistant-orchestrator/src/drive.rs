// 参考: docs/store/I69a-agent-orchestration-base-spec.md §5.5 / §9.7 — 驱动循环与收口顺序。
// 本文件只放 `run()` 循环体、`select!` 三路、`JoinSet` 排空与收口；DTO 映射与 wire 类型不属本层。

use std::future::Future;
use std::pin::Pin;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::Duration;

use tokio::sync::oneshot;
use tokio::task::JoinSet;

use crate::compile::CompiledTurn;
use crate::event::RunEventSink;
use crate::ledger::{LedgerError, NodeRunRecord, RunLedger, RunRecord};
use crate::model::{NodeKind, WorkflowNode};
use crate::orchestrator::{RunBudgets, RunControl, RunStartInput};
use crate::port::{RunHost, TurnStatusTap, TurnTap};
use crate::run::{NodeRunState, RunState};
use crate::schedule::{admit, plan, Slot};
use crate::tap::ChannelTap;
use crate::transition::apply_node_state;
use crate::validate::validate;
use crate::{
    Orchestrator, OrchestratorError, CANCELLED_REASON, DEFAULT_MAX_PARALLEL, LEDGER_REASON,
    NODE_LIMIT_REASON, SKIP_REASON, TIMEOUT_REASON,
};

#[derive(Debug, Clone)]
pub struct RunOutcome {
    pub run: RunRecord,
    pub nodes: Vec<NodeRunRecord>,
}

/// `start_run` 的返回值：发起时刻的台账快照 + 待宿主 `spawn` 的驱动 future。
/// 不带 `Debug`：`RunDrive` 是不可打印的 future，派生会给调用方添无谓约束。
pub struct RunStarted {
    pub run: RunRecord,
    pub nodes: Vec<NodeRunRecord>,
    pub drive: RunDrive,
}

/// 驱动 future：由宿主侧异步运行时消费；crate 不自行 spawn（§9.7）。
pub type RunDrive = Pin<Box<dyn Future<Output = Result<RunOutcome, OrchestratorError>> + Send>>;

/// 发起前置检查与首批台账写的结果。
struct PreparedRun {
    input: RunStartInput,
    run: RunRecord,
    nodes: Vec<NodeRunRecord>,
    control: Arc<RunControl>,
    budgets: RunBudgets,
    max_parallel: usize,
    deadline_ms: Option<i64>,
}

enum Prepared {
    /// `PreparedRun` 远大于 `RunOutcome`：装箱避免 `Prepared` 整体按最大变体尺寸分配。
    Start(Box<PreparedRun>),
    Aborted(RunOutcome),
}

/// `select!` 的唤醒来源（§9.7「唤醒来源」表）。
enum Wake {
    /// turn 终态结果远大于其余两个空变体，装箱避免整个 `Wake` 变宽。
    Turn(Box<Result<(NodeRunRecord, Option<LedgerError>), tokio::task::JoinError>>),
    Gate,
    Timeout,
}

impl Orchestrator {
    /// 跑完一条 run：R4 支持跨会话并行、条件边、冲突域、并行上限、`hitl` 闸门与预算闸门（§9）。
    pub async fn run(&self, input: RunStartInput) -> Result<RunOutcome, OrchestratorError> {
        match self.prepare_run(input)? {
            Prepared::Start(prepared) => self.drive(*prepared).await,
            Prepared::Aborted(outcome) => Ok(outcome),
        }
    }

    /// 宿主侧发起入口（§9.7）：同步做完前置检查与首批台账写，交出快照与待驱动的 future。
    ///
    /// `spawn` 由宿主执行：crate 不感知运行时，只交出 future（§9.7「无宿主依赖」）。
    pub fn start_run(
        self: &Arc<Self>,
        input: RunStartInput,
    ) -> Result<RunStarted, OrchestratorError> {
        match self.prepare_run(input)? {
            Prepared::Start(prepared) => {
                let run = prepared.run.clone();
                let nodes = prepared.nodes.clone();
                let this = Arc::clone(self);
                Ok(RunStarted {
                    run,
                    nodes,
                    drive: Box::pin(async move { this.drive(*prepared).await }),
                })
            }
            Prepared::Aborted(outcome) => Ok(RunStarted {
                run: outcome.run.clone(),
                nodes: outcome.nodes.clone(),
                drive: Box::pin(std::future::ready(Ok(outcome))),
            }),
        }
    }

    /// 发起前置检查与首批台账写（§9.7）：空模板 / 校验失败不落任何行、不发事件。
    fn prepare_run(&self, input: RunStartInput) -> Result<Prepared, OrchestratorError> {
        if input.template.nodes.is_empty() {
            return Err(OrchestratorError::EmptyTemplate {
                template_id: input.template.id.clone(),
            });
        }
        // 保存期校验在这里复用：非法模板（含环）不得进入发起阶段（A9）。
        if let Err(errors) = validate(&input.template) {
            return Err(OrchestratorError::InvalidTemplate { errors });
        }

        // 幂等键命中（§8.3）：返回既有 run 的当前快照，不产生新 run、不启动新循环。
        if let Some(key) = input.client_run_key.as_deref() {
            if let Some(existing) = self.ledger.find_run_by_key(
                &input.template.id,
                &input.origin_conversation_id,
                key,
            )? {
                let nodes = self.ledger.list_node_runs(&existing.id)?;
                log::debug!(
                    "run {} 被幂等键 {key} 吸收为既有 run {}",
                    input.run_id,
                    existing.id
                );
                return Ok(Prepared::Aborted(RunOutcome {
                    run: existing,
                    nodes,
                }));
            }
        }

        let max_parallel = input.max_parallel.unwrap_or(DEFAULT_MAX_PARALLEL).max(1);
        let budgets = RunBudgets {
            wall_clock_ms: input.wall_clock_ms,
            max_nodes: input.max_nodes,
            max_parallel: input.max_parallel,
        };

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

        let nodes = match self.materialize_nodes(&input) {
            Ok(nodes) => nodes,
            Err(OrchestratorError::Ledger(err)) => {
                return Ok(Prepared::Aborted(self.abort_for_ledger(run, err)));
            }
            Err(err) => return Err(err),
        };

        let control = self.control_for(&input.run_id, budgets);
        let deadline_ms = budgets
            .wall_clock_ms
            .map(|limit| run.started_at.saturating_add(limit.max(0)));
        Ok(Prepared::Start(Box::new(PreparedRun {
            input,
            run,
            nodes,
            control,
            budgets,
            max_parallel,
            deadline_ms,
        })))
    }

    /// 驱动循环：只在 `prepare_run` 之后调用，前置检查与首批台账写已完成。
    async fn drive(&self, prepared: PreparedRun) -> Result<RunOutcome, OrchestratorError> {
        let PreparedRun {
            input,
            mut run,
            mut nodes,
            control,
            budgets,
            max_parallel,
            deadline_ms,
        } = prepared;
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

            // `hitl` 激活：只把节点推进到 `waiting`，不发起 turn、不占并行槽位（§9.5）。
            let mut activated_gate = false;
            for node_id in &ready.activate {
                let idx = node_index(&nodes, node_id);
                if nodes[idx].kind != NodeKind::Hitl {
                    continue;
                }
                if let Err(err) = self.set_node_state(&mut nodes[idx], NodeRunState::Waiting, None)
                {
                    log::error!("闸门节点写入失败: run={} node={node_id} {err}", run.id);
                    ledger_failed = true;
                }
                activated_gate = true;
            }
            if ledger_failed {
                break;
            }
            if activated_gate {
                continue;
            }

            let running_slots = control.running_slots();
            let candidates: Vec<Slot> = ready
                .activate
                .iter()
                .filter(|node_id| nodes[node_index(&nodes, node_id)].kind == NodeKind::Turn)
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

            // 节点数闸门（§9.6）：已发起过的节点数（含 `failed`，不含 `skipped` 与 `hitl`）。
            let (to_launch, over_limit) = match budgets.max_nodes {
                Some(limit) => {
                    let room = limit.saturating_sub(control.launched());
                    if to_launch.len() > room {
                        (to_launch[..room].to_vec(), to_launch[room..].to_vec())
                    } else {
                        (to_launch, Vec::new())
                    }
                }
                None => (to_launch, Vec::new()),
            };

            let launched_any = !to_launch.is_empty();
            if launched_any {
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
                    control.mark_launched();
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
                // 闸门放行后重新有 turn 在跑：run 必须回到 `running`（`waiting→running` 在闭集内）。
                if run.state != RunState::Running {
                    if let Err(err) = self.set_run_state(&mut run, RunState::Running) {
                        log::error!("run {} 状态写入失败: {err}", run.id);
                        ledger_failed = true;
                    }
                }
                if ledger_failed {
                    break;
                }
            }

            if !over_limit.is_empty() {
                // 已发起的照常跑完，本轮起不再发起新节点，run 收口为 `failed(node_limit)`。
                for node_id in &over_limit {
                    let idx = node_index(&nodes, node_id);
                    if let Err(err) = self.set_node_state(
                        &mut nodes[idx],
                        NodeRunState::Failed,
                        Some(NODE_LIMIT_REASON.to_string()),
                    ) {
                        log::error!("节点数超限收口失败: run={} node={node_id} {err}", run.id);
                        ledger_failed = true;
                    }
                }
                if ledger_failed {
                    break;
                }
                run.reason = Some(NODE_LIMIT_REASON.to_string());
                if let Err(err) = self.settle_run_state(&mut run, RunState::Failed) {
                    log::error!("run {} 收口写入失败: {err}", run.id);
                }
                self.drain_join_set(&mut nodes, &mut join_set).await;
                self.drop_control(&input.run_id);
                return Ok(RunOutcome { run, nodes });
            }

            if launched_any {
                continue;
            }

            if join_set.is_empty() {
                // 无就绪、无在跑：若期间被取消，交回顶部统一收口。
                if control.cancelled.load(Ordering::SeqCst) {
                    continue;
                }
                let unfinished = nodes.iter().any(|rec| !rec.state.is_terminal());
                let waiting = nodes.iter().any(|rec| rec.state == NodeRunState::Waiting);
                if !unfinished || !waiting {
                    break;
                }
                // gate 挂起：run 停在 `waiting`，等 resolve / 取消 / 墙钟三路唤醒。
                if run.state != RunState::Waiting {
                    if let Err(err) = self.set_run_state(&mut run, RunState::Waiting) {
                        log::error!("run {} 状态写入失败: {err}", run.id);
                        ledger_failed = true;
                    }
                }
                if ledger_failed {
                    break;
                }
            }

            // 三路唤醒（§9.7）：turn 终态 / gate 唤醒 / 墙钟。未配置墙钟时不建定时分支。
            let notified = control.gate.notified();
            tokio::pin!(notified);
            let mut timer = deadline_ms.map(|deadline| {
                let remaining = deadline.saturating_sub(self.host.now_ms()).max(0) as u64;
                Box::pin(tokio::time::sleep(Duration::from_millis(remaining)))
            });
            let timer_fired = async {
                match timer.as_mut() {
                    Some(sleep) => sleep.as_mut().await,
                    None => std::future::pending::<()>().await,
                }
            };

            let wake = tokio::select! {
                biased;
                result = join_set.join_next(), if !join_set.is_empty() => {
                    match result {
                        Some(pair) => Wake::Turn(Box::new(pair)),
                        None => continue,
                    }
                }
                _ = notified => Wake::Gate,
                _ = timer_fired => Wake::Timeout,
            };

            match wake {
                Wake::Turn(result) => match *result {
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
                        if ledger_failed {
                            break;
                        }
                    }
                    Err(err) => {
                        log::error!("节点任务异常: run={} {err}", run.id);
                    }
                },
                Wake::Gate => {
                    // `resolve_gate` 只改台账不发声：唤醒后重读并补发事件（单发射点）。
                    if let Err(err) = self.refresh_nodes(&input.run_id, &mut nodes) {
                        log::error!("闸门唤醒重读台账失败: run={} {err}", run.id);
                        ledger_failed = true;
                    }
                    if ledger_failed {
                        break;
                    }
                }
                Wake::Timeout => {
                    // 墙钟超限：取消在跑 turn，run 收口为 `failed(timeout)`（§9.6）。
                    log::warn!(
                        "run {} 墙钟超限（{:?}ms），取消在跑节点",
                        run.id,
                        budgets.wall_clock_ms
                    );
                    for slot in control.take_running() {
                        self.host.cancel_conversation(&slot.conversation_id);
                    }
                    self.drain_join_set(&mut nodes, &mut join_set).await;
                    for rec in nodes.iter_mut() {
                        if rec.state != NodeRunState::Running {
                            continue;
                        }
                        if let Err(err) = self.set_node_state(
                            rec,
                            NodeRunState::Cancelled,
                            Some(TIMEOUT_REASON.to_string()),
                        ) {
                            log::error!(
                                "超限收口写入失败: run={} node={} {err}",
                                rec.run_id,
                                rec.node_id
                            );
                        }
                    }
                    run.reason = Some(TIMEOUT_REASON.to_string());
                    if let Err(err) = self.settle_run_state(&mut run, RunState::Failed) {
                        log::error!("run {} 收口写入失败: {err}", run.id);
                    }
                    self.drop_control(&input.run_id);
                    return Ok(RunOutcome { run, nodes });
                }
            }
        }

        if control.cancelled.load(Ordering::SeqCst) {
            self.drain_join_set(&mut nodes, &mut join_set).await;
            return Ok(self.finalize_cancelled(run, nodes, &control));
        }

        if ledger_failed {
            run.reason = Some(LEDGER_REASON.to_string());
            if let Err(err) = self.settle_run_state(&mut run, RunState::Failed) {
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
        self.settle_run_state(&mut run, terminal)?;
        self.drop_control(&input.run_id);
        Ok(RunOutcome { run, nodes })
    }

    /// 唤醒后重读台账：只有状态发生变化的行才补发事件，避免重复快照。
    fn refresh_nodes(&self, run_id: &str, nodes: &mut [NodeRunRecord]) -> Result<(), LedgerError> {
        for row in self.ledger.list_node_runs(run_id)? {
            let Some(idx) = nodes.iter().position(|rec| rec.node_id == row.node_id) else {
                continue;
            };
            if nodes[idx].state == row.state {
                continue;
            }
            nodes[idx] = row;
            self.publish_node_snapshot(&nodes[idx]);
        }
        Ok(())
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
