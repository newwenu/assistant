// 参考: docs/store/I69a-agent-orchestration-base-spec.md §9.5 / §13 A22 — `hitl` 闸门。
// 断言四件事：run 停在 `waiting`、proceed / reject 分别置 `finished` / `failed`、
// `note` 只落台账不进对话历史、闸门没有默认超时（只能由 resolve / 取消唤醒）。

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use assistant_orchestrator::{
    EdgeCondition, LaunchError, LaunchTurnSpec, MemoryLedger, NodeKind, NodeRunState, Orchestrator,
    RunHost, RunLedger, RunStartInput, RunState, StartedTurn, TurnNodeParams, TurnStatusTap,
    WorkflowEdge, WorkflowLayout, WorkflowNode, WorkflowTemplate, REJECTED_REASON, SCHEMA_VERSION,
};

/// 立即完成型宿主：turn 发起后同步回调 `Completed`，只有 `FAIL` 内容走 `Failed`。
#[derive(Default)]
struct InstantHost {
    clock: AtomicI64,
    counter: AtomicI64,
    launches: Mutex<Vec<String>>,
}

impl InstantHost {
    fn launches(&self) -> Vec<String> {
        self.launches.lock().unwrap().clone()
    }
}

#[async_trait::async_trait]
impl RunHost for InstantHost {
    fn now_ms(&self) -> i64 {
        self.clock.fetch_add(1, Ordering::SeqCst)
    }

    async fn launch_turn(&self, spec: LaunchTurnSpec) -> Result<StartedTurn, LaunchError> {
        let n = self.counter.fetch_add(1, Ordering::SeqCst) + 1;
        self.launches.lock().unwrap().push(spec.content.clone());
        let turn_id = format!("conv:{n}");
        let status = if spec.content.contains("FAIL") {
            TurnStatusTap::Failed
        } else {
            TurnStatusTap::Completed
        };
        spec.tap.on_terminated(&turn_id, status, None);
        Ok(StartedTurn {
            turn_id,
            assistant_message_id: format!("m{n}"),
            turn_index: n,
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

fn turn_node(id: &str, content: &str) -> WorkflowNode {
    WorkflowNode {
        id: id.to_string(),
        kind: NodeKind::Turn,
        title: id.to_string(),
        params: Some(TurnNodeParams {
            content: content.to_string(),
            mode_id: None,
            provider_id: None,
            model_id: None,
            tool_override: None,
        }),
        group_id: None,
    }
}

fn hitl_node(id: &str) -> WorkflowNode {
    WorkflowNode {
        id: id.to_string(),
        kind: NodeKind::Hitl,
        title: id.to_string(),
        params: None,
        group_id: None,
    }
}

fn edge(from: &str, to: &str) -> WorkflowEdge {
    WorkflowEdge {
        id: format!("{from}->{to}"),
        from: from.to_string(),
        to: to.to_string(),
        condition: EdgeCondition::OnSuccess,
    }
}

/// a(turn) → g(hitl) → b(turn)：闸门之前先跑一个节点，闸门之后还有一个节点，
/// 这样 proceed / reject 的分支差异能落到 `b` 是否被发起上。
fn gated_chain() -> WorkflowTemplate {
    WorkflowTemplate {
        id: "tpl".to_string(),
        name: "gated".to_string(),
        version: SCHEMA_VERSION,
        nodes: vec![
            turn_node("a", "step a"),
            hitl_node("g"),
            turn_node("b", "step b"),
        ],
        edges: vec![edge("a", "g"), edge("g", "b")],
        groups: Vec::new(),
        layout: WorkflowLayout::default(),
    }
}

fn input(template: WorkflowTemplate) -> RunStartInput {
    RunStartInput {
        run_id: "run-1".to_string(),
        template,
        origin_conversation_id: "conv-origin".to_string(),
        client_run_key: None,
        node_conversations: BTreeMap::new(),
        max_parallel: None,
        wall_clock_ms: None,
        max_nodes: None,
    }
}

/// 等到台账里的 run 进入目标状态；循环驱动与测试线程不同步，只能靠台账观察。
async fn wait_run_state(ledger: &MemoryLedger, run_id: &str, state: RunState) {
    for _ in 0..400 {
        if let Some(rec) = ledger.get_run(run_id).expect("台账可读") {
            if rec.state == state {
                return;
            }
        }
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    panic!("run {run_id} 未在预期时间内进入 {state:?}");
}

fn find<'a>(
    nodes: &'a [assistant_orchestrator::NodeRunRecord],
    id: &str,
) -> &'a assistant_orchestrator::NodeRunRecord {
    nodes
        .iter()
        .find(|rec| rec.node_id == id)
        .expect("节点行存在")
}

#[tokio::test]
async fn a22_gate_proceed_finishes_node_and_note_stays_out_of_conversation() {
    let host = Arc::new(InstantHost::default());
    let ledger = Arc::new(MemoryLedger::new());
    let orchestrator = Arc::new(Orchestrator::new(host.clone(), ledger.clone()));

    let driving = {
        let orchestrator = Arc::clone(&orchestrator);
        tokio::spawn(async move { orchestrator.run(input(gated_chain())).await })
    };
    wait_run_state(&ledger, "run-1", RunState::Waiting).await;

    // 闸门挂起时：节点 `waiting`、run `waiting`、`hitl` 不绑定会话（不发起 turn）。
    let gate = ledger
        .list_node_runs("run-1")
        .expect("台账可读")
        .into_iter()
        .find(|rec| rec.node_id == "g")
        .expect("闸门节点存在");
    assert_eq!(gate.state, NodeRunState::Waiting);
    assert!(gate.conversation_id.is_none(), "hitl 不得绑定会话");

    let resolved = orchestrator
        .resolve_gate("run-1", "g", true, Some("批准".to_string()))
        .expect("闸门可解决");
    assert_eq!(resolved.state, NodeRunState::Finished);
    assert_eq!(resolved.note.as_deref(), Some("批准"));

    let outcome = driving
        .await
        .expect("驱动任务不应 panic")
        .expect("run 应成功收口");
    assert_eq!(outcome.run.state, RunState::Finished);
    assert_eq!(find(&outcome.nodes, "b").state, NodeRunState::Finished);

    // note 不进对话历史：两次 turn 的内容只来自模板，未携带闸门备注。
    assert_eq!(host.launches(), vec!["step a", "step b"]);
    let saved = find(&outcome.nodes, "g");
    assert_eq!(saved.note.as_deref(), Some("批准"), "note 必须落台账");
}

#[tokio::test]
async fn a22_gate_reject_fails_node_and_skips_downstream() {
    let host = Arc::new(InstantHost::default());
    let ledger = Arc::new(MemoryLedger::new());
    let orchestrator = Arc::new(Orchestrator::new(host.clone(), ledger.clone()));

    let driving = {
        let orchestrator = Arc::clone(&orchestrator);
        tokio::spawn(async move { orchestrator.run(input(gated_chain())).await })
    };
    wait_run_state(&ledger, "run-1", RunState::Waiting).await;

    let resolved = orchestrator
        .resolve_gate("run-1", "g", false, Some("不批准".to_string()))
        .expect("闸门可解决");
    assert_eq!(resolved.state, NodeRunState::Failed);
    assert_eq!(resolved.reason.as_deref(), Some(REJECTED_REASON));

    let outcome = driving
        .await
        .expect("驱动任务不应 panic")
        .expect("run 应成功收口");
    assert_eq!(outcome.run.state, RunState::Failed);
    assert_eq!(find(&outcome.nodes, "g").state, NodeRunState::Failed);
    assert_eq!(find(&outcome.nodes, "b").state, NodeRunState::Skipped);
    assert_eq!(
        host.launches(),
        vec!["step a"],
        "reject 后不得发起下游 turn"
    );
}

#[tokio::test]
async fn a22_resolving_a_terminal_gate_is_idempotent() {
    let host = Arc::new(InstantHost::default());
    let ledger = Arc::new(MemoryLedger::new());
    let orchestrator = Arc::new(Orchestrator::new(host.clone(), ledger.clone()));

    let driving = {
        let orchestrator = Arc::clone(&orchestrator);
        tokio::spawn(async move { orchestrator.run(input(gated_chain())).await })
    };
    wait_run_state(&ledger, "run-1", RunState::Waiting).await;

    let first = orchestrator
        .resolve_gate("run-1", "g", true, Some("批准".to_string()))
        .expect("首次解决");
    let second = orchestrator
        .resolve_gate("run-1", "g", false, Some("改判".to_string()))
        .expect("重复解决返回既有行而不是报错");

    assert_eq!(
        second.state,
        NodeRunState::Finished,
        "已终态节点不得被二次改写"
    );
    assert_eq!(second.note.as_deref(), Some("批准"), "note 不得被二次改写");
    assert_eq!(first.state, second.state);
    driving
        .await
        .expect("驱动任务不应 panic")
        .expect("run 应成功收口");
}

#[tokio::test]
async fn gate_without_wall_clock_has_no_default_timeout() {
    let host = Arc::new(InstantHost::default());
    let ledger = Arc::new(MemoryLedger::new());
    let orchestrator = Arc::new(Orchestrator::new(host.clone(), ledger.clone()));

    let driving = {
        let orchestrator = Arc::clone(&orchestrator);
        tokio::spawn(async move { orchestrator.run(input(gated_chain())).await })
    };
    wait_run_state(&ledger, "run-1", RunState::Waiting).await;

    // 未配置墙钟即无定时分支：挂起一段时间后仍必须停在 `waiting`（不得自行收口）。
    tokio::time::sleep(Duration::from_millis(120)).await;
    let run = ledger
        .get_run("run-1")
        .expect("台账可读")
        .expect("run 存在");
    assert_eq!(run.state, RunState::Waiting, "闸门不得有默认超时");
    assert!(run.finished_at.is_none());

    // 收尾：取消唤醒循环，避免任务悬挂到测试结束。
    orchestrator.cancel_run("run-1").expect("取消应成功");
    let outcome = driving
        .await
        .expect("驱动任务不应 panic")
        .expect("取消应正常收口");
    assert_eq!(outcome.run.state, RunState::Cancelled);
}

#[tokio::test]
async fn resolving_a_pending_node_reports_gate_not_pending() {
    let host = Arc::new(InstantHost::default());
    let ledger = Arc::new(MemoryLedger::new());
    let orchestrator = Orchestrator::new(host.clone(), ledger.clone());

    let driving = {
        let orchestrator = Arc::new(orchestrator);
        let handle = Arc::clone(&orchestrator);
        let drive = tokio::spawn(async move { handle.run(input(gated_chain())).await });
        (orchestrator, drive)
    };
    wait_run_state(&ledger, "run-1", RunState::Waiting).await;

    // `b` 尚未进入 `waiting`（还停在 `pending`）：不是待决闸门。
    let err = driving
        .0
        .resolve_gate("run-1", "b", true, None)
        .expect_err("未进入 waiting 的节点不得被解决");
    assert!(
        matches!(
            err,
            assistant_orchestrator::OrchestratorError::GateNotPending { .. }
        ),
        "实际错误: {err}"
    );

    driving.0.cancel_run("run-1").expect("取消应成功");
    driving
        .1
        .await
        .expect("驱动任务不应 panic")
        .expect("取消应正常收口");
}
