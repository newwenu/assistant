// 参考: docs/store/I69a-agent-orchestration-base-spec.md §8.7 / §13 A26 — `reconcile` 校正。
// 断言三件事：丢事件后把台账拉回事实、不发起新 turn、不回退已终态的状态。

use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, Mutex};

use assistant_orchestrator::{
    LaunchError, LaunchTurnSpec, LedgerError, MemoryLedger, NodeKind, NodeRunRecord, NodeRunState,
    Orchestrator, OrchestratorError, RunHost, RunLedger, RunRecord, RunState, StartedTurn,
    TurnStatusTap, INTERRUPTED_REASON, MESSAGE_FAILED_REASON, ORPHANED_REASON,
};

/// 静默宿主：`reconcile` 不得发起 turn，所以这里只记录是否被调用。
#[derive(Default)]
struct SilentHost {
    clock: AtomicI64,
    launches: Mutex<Vec<String>>,
}

impl SilentHost {
    fn launches(&self) -> Vec<String> {
        self.launches.lock().unwrap().clone()
    }
}

#[async_trait::async_trait]
impl RunHost for SilentHost {
    fn now_ms(&self) -> i64 {
        self.clock.fetch_add(1, Ordering::SeqCst)
    }

    async fn launch_turn(&self, spec: LaunchTurnSpec) -> Result<StartedTurn, LaunchError> {
        self.launches.lock().unwrap().push(spec.content.clone());
        spec.tap
            .on_terminated("conv:1", TurnStatusTap::Completed, None);
        Ok(StartedTurn {
            turn_id: "conv:1".to_string(),
            assistant_message_id: "m1".to_string(),
            turn_index: 1,
        })
    }

    fn cancel_conversation(&self, _conversation_id: &str) {}

    fn is_conversation_busy(&self, _conversation_id: &str) -> bool {
        false
    }

    fn workspace_root(&self, _conversation_id: &str) -> Option<String> {
        Some("/ws".to_string())
    }
}

fn run_row(state: RunState) -> RunRecord {
    RunRecord {
        id: "run-1".to_string(),
        template_id: "tpl".to_string(),
        template_version: 1,
        origin_conversation_id: "conv-origin".to_string(),
        client_run_key: None,
        state,
        reason: None,
        started_at: 10,
        updated_at: 10,
        finished_at: if state.is_terminal() { Some(10) } else { None },
    }
}

fn node_row(node_id: &str, state: NodeRunState, message_id: Option<&str>) -> NodeRunRecord {
    NodeRunRecord {
        run_id: "run-1".to_string(),
        node_id: node_id.to_string(),
        kind: NodeKind::Turn,
        conversation_id: Some("conv-origin".to_string()),
        turn_id: None,
        assistant_message_id: message_id.map(str::to_string),
        state,
        attempt: 1,
        note: None,
        reason: None,
        started_at: Some(10),
        finished_at: None,
    }
}

/// 直接写台账模拟「事件丢了、台账停在旧状态」的现场。
fn seed(ledger: &MemoryLedger, run: RunRecord, nodes: &[NodeRunRecord]) -> Result<(), LedgerError> {
    ledger.create_run(&run)?;
    ledger.save_run(&run)?;
    for rec in nodes {
        ledger.save_node_run(rec)?;
    }
    Ok(())
}

fn find<'a>(nodes: &'a [NodeRunRecord], id: &str) -> &'a NodeRunRecord {
    nodes
        .iter()
        .find(|rec| rec.node_id == id)
        .expect("节点行存在")
}

#[tokio::test]
async fn a26_reconcile_pulls_ledger_back_to_fact_without_launching_turns() {
    let host = Arc::new(SilentHost::default());
    let ledger = Arc::new(MemoryLedger::new());

    let run = run_row(RunState::Running);
    let nodes = vec![
        node_row("ok", NodeRunState::Running, Some("m1")),
        node_row("orphan", NodeRunState::Running, Some("m2")),
        node_row("fail", NodeRunState::Running, Some("m3")),
        node_row("interrupted", NodeRunState::Running, Some("m4")),
        node_row("done", NodeRunState::Finished, Some("m5")),
        node_row("gate", NodeRunState::Waiting, None),
    ];
    seed(&ledger, run, &nodes).expect("台账可写");

    ledger.set_message_status("m1", "completed");
    ledger.set_message_status("m2", "streaming");
    ledger.set_message_status("m3", "failed");
    ledger.set_message_status("m4", "interrupted");
    // 已终态节点的消息仍停在 streaming：不得把 `finished` 回退成 `failed`。
    ledger.set_message_status("m5", "streaming");

    let orchestrator = Orchestrator::new(host.clone(), ledger.clone());
    orchestrator.reconcile("run-1").expect("校正应成功");

    let (run, nodes) = orchestrator.snapshot("run-1").expect("快照可读");
    assert_eq!(find(&nodes, "ok").state, NodeRunState::Finished);
    assert_eq!(find(&nodes, "ok").reason, None);
    assert_eq!(find(&nodes, "orphan").state, NodeRunState::Failed);
    assert_eq!(
        find(&nodes, "orphan").reason.as_deref(),
        Some(ORPHANED_REASON)
    );
    assert_eq!(find(&nodes, "fail").state, NodeRunState::Failed);
    assert_eq!(
        find(&nodes, "fail").reason.as_deref(),
        Some(MESSAGE_FAILED_REASON)
    );
    assert_eq!(find(&nodes, "interrupted").state, NodeRunState::Failed);
    assert_eq!(
        find(&nodes, "interrupted").reason.as_deref(),
        Some(INTERRUPTED_REASON)
    );
    assert_eq!(
        find(&nodes, "done").state,
        NodeRunState::Finished,
        "已终态节点不得回退"
    );
    assert_eq!(
        find(&nodes, "gate").state,
        NodeRunState::Waiting,
        "hitl 的 waiting 不归 reconcile 处理"
    );

    assert_eq!(
        run.state,
        RunState::Failed,
        "有失败节点时 run 必须收口为 failed"
    );
    assert!(run.finished_at.is_some());
    assert!(host.launches().is_empty(), "reconcile 不得发起新 turn");
}

#[tokio::test]
async fn a26_reconcile_promotes_pending_run_when_all_nodes_are_done() {
    let host = Arc::new(SilentHost::default());
    let ledger = Arc::new(MemoryLedger::new());

    let run = run_row(RunState::Pending);
    let nodes = vec![
        node_row("a", NodeRunState::Finished, Some("m1")),
        node_row("b", NodeRunState::Finished, Some("m2")),
    ];
    seed(&ledger, run, &nodes).expect("台账可写");

    let orchestrator = Orchestrator::new(host.clone(), ledger.clone());
    orchestrator.reconcile("run-1").expect("校正应成功");

    let run = orchestrator.get_run("run-1").expect("run 可读");
    assert_eq!(run.state, RunState::Finished);
    assert!(run.finished_at.is_some());
    assert!(host.launches().is_empty());
}

#[tokio::test]
async fn a26_reconcile_leaves_rows_untouched_when_message_status_is_unknown() {
    let host = Arc::new(SilentHost::default());
    let ledger = Arc::new(MemoryLedger::new());

    let run = run_row(RunState::Running);
    let nodes = vec![node_row("a", NodeRunState::Running, Some("m1"))];
    seed(&ledger, run, &nodes).expect("台账可写");
    // 不注入消息状态：`message_status` 回 `None`，校正按「未知」不动。

    let orchestrator = Orchestrator::new(host.clone(), ledger.clone());
    orchestrator.reconcile("run-1").expect("校正应成功");

    let (run, nodes) = orchestrator.snapshot("run-1").expect("快照可读");
    assert_eq!(run.state, RunState::Running, "无新事实时不得推进");
    assert_eq!(find(&nodes, "a").state, NodeRunState::Running);
}

#[tokio::test]
async fn a26_reconcile_is_noop_on_terminal_run() {
    let host = Arc::new(SilentHost::default());
    let ledger = Arc::new(MemoryLedger::new());

    let run = run_row(RunState::Finished);
    let nodes = vec![node_row("a", NodeRunState::Finished, Some("m1"))];
    seed(&ledger, run, &nodes).expect("台账可写");
    ledger.set_message_status("m1", "streaming");

    let orchestrator = Orchestrator::new(host.clone(), ledger.clone());
    let after = orchestrator.reconcile("run-1").expect("校正应成功");

    assert_eq!(after.state, RunState::Finished);
    assert_eq!(
        find(&orchestrator.snapshot("run-1").expect("快照可读").1, "a").state,
        NodeRunState::Finished
    );
}

#[tokio::test]
async fn a26_reconcile_of_missing_run_reports_run_not_found() {
    let host = Arc::new(SilentHost::default());
    let ledger = Arc::new(MemoryLedger::new());
    let orchestrator = Orchestrator::new(host.clone(), ledger.clone());

    let err = orchestrator
        .reconcile("run-404")
        .expect_err("不存在的 run 必须报错");
    assert!(
        matches!(err, OrchestratorError::RunNotFound { .. }),
        "实际错误: {err}"
    );
}

/// 交叉校验：`RunLedger` 的读通道是 `reconcile` 唯一事实来源，这里显式用 trait 方法读回，
/// 避免测试只依赖 `Orchestrator` 的封装而漏掉台账契约。
#[tokio::test]
async fn a26_reconcile_result_is_visible_through_ledger_reads() {
    let host = Arc::new(SilentHost::default());
    let ledger = Arc::new(MemoryLedger::new());

    let run = run_row(RunState::Running);
    let nodes = vec![node_row("a", NodeRunState::Running, Some("m1"))];
    seed(&ledger, run, &nodes).expect("台账可写");
    ledger.set_message_status("m1", "completed");

    let orchestrator = Orchestrator::new(host.clone(), ledger.clone());
    orchestrator.reconcile("run-1").expect("校正应成功");

    let saved = ledger
        .get_run("run-1")
        .expect("台账可读")
        .expect("run 存在");
    let saved_nodes = ledger.list_node_runs("run-1").expect("台账可读");
    assert_eq!(saved.state, RunState::Finished);
    assert_eq!(find(&saved_nodes, "a").state, NodeRunState::Finished);
    assert_eq!(ledger.list_runs(None, None, 10).expect("台账可读").len(), 1);
}
