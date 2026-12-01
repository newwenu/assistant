// 参考: docs/store/I69b-agent-orchestration-contract-spec.md §4 A25 — 多 run 事件不串台。
// 事件按 `(runId, nodeId)` 键控：两条 run 并行时，节点级事件只带本 run 的节点，
// run 级事件只带本 run 的 runId；这里用记录型 sink 逐条断言。

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, Mutex};

use assistant_orchestrator::{
    EdgeCondition, LaunchError, LaunchTurnSpec, MemoryLedger, NodeKind, NodeRunState, Orchestrator,
    RunEvent, RunEventSink, RunHost, RunStartInput, RunState, StartedTurn, TurnNodeParams,
    TurnStatusTap, WorkflowEdge, WorkflowLayout, WorkflowNode, WorkflowTemplate, SCHEMA_VERSION,
};

#[derive(Default)]
struct InstantHost {
    clock: AtomicI64,
    counter: AtomicI64,
}

#[async_trait::async_trait]
impl RunHost for InstantHost {
    fn now_ms(&self) -> i64 {
        self.clock.fetch_add(1, Ordering::SeqCst)
    }

    async fn launch_turn(&self, spec: LaunchTurnSpec) -> Result<StartedTurn, LaunchError> {
        let n = self.counter.fetch_add(1, Ordering::SeqCst) + 1;
        let turn_id = format!("conv:{n}");
        spec.tap
            .on_terminated(&turn_id, TurnStatusTap::Completed, None);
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

#[derive(Default)]
struct RecordingSink {
    events: Mutex<Vec<RunEvent>>,
}

impl RecordingSink {
    fn events(&self) -> Vec<RunEvent> {
        self.events
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }
}

impl RunEventSink for RecordingSink {
    fn publish(&self, event: RunEvent) {
        self.events
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push(event);
    }
}

fn node(id: &str) -> WorkflowNode {
    WorkflowNode {
        id: id.to_string(),
        kind: NodeKind::Turn,
        title: id.to_string(),
        params: Some(TurnNodeParams {
            content: format!("step {id}"),
            mode_id: None,
            provider_id: None,
            model_id: None,
            tool_override: None,
        }),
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

fn template(id: &str, nodes: Vec<WorkflowNode>, edges: Vec<WorkflowEdge>) -> WorkflowTemplate {
    WorkflowTemplate {
        id: id.to_string(),
        name: id.to_string(),
        version: SCHEMA_VERSION,
        nodes,
        edges,
        groups: Vec::new(),
        layout: WorkflowLayout::default(),
    }
}

fn input(run_id: &str, template: WorkflowTemplate) -> RunStartInput {
    RunStartInput {
        run_id: run_id.to_string(),
        template,
        origin_conversation_id: "conv-origin".to_string(),
        client_run_key: None,
        node_conversations: BTreeMap::new(),
        max_parallel: None,
        wall_clock_ms: None,
        max_nodes: None,
    }
}

fn event_run_id(event: &RunEvent) -> &str {
    match event {
        RunEvent::RunStateChanged { run_id, .. } | RunEvent::NodeStateChanged { run_id, .. } => {
            run_id
        }
    }
}

fn event_node(event: &RunEvent) -> Option<(&str, NodeRunState)> {
    match event {
        RunEvent::NodeStateChanged { node_id, state, .. } => Some((node_id.as_str(), *state)),
        RunEvent::RunStateChanged { .. } => None,
    }
}

fn event_run_state(event: &RunEvent) -> Option<RunState> {
    match event {
        RunEvent::RunStateChanged { state, .. } => Some(*state),
        RunEvent::NodeStateChanged { .. } => None,
    }
}

#[tokio::test]
async fn a25_two_concurrent_runs_do_not_cross_events() {
    let host = Arc::new(InstantHost::default());
    let sink = Arc::new(RecordingSink::default());
    let orchestrator = Arc::new(
        Orchestrator::new(host.clone(), Arc::new(MemoryLedger::new())).with_events(sink.clone()),
    );

    let alpha = template(
        "tpl-alpha",
        vec![node("a1"), node("a2")],
        vec![edge("a1", "a2")],
    );
    let beta = template(
        "tpl-beta",
        vec![node("b1"), node("b2")],
        vec![edge("b1", "b2")],
    );

    let run_alpha = {
        let orchestrator = Arc::clone(&orchestrator);
        tokio::spawn(async move { orchestrator.run(input("run-alpha", alpha)).await })
    };
    let run_beta = {
        let orchestrator = Arc::clone(&orchestrator);
        tokio::spawn(async move { orchestrator.run(input("run-beta", beta)).await })
    };

    let alpha_outcome = run_alpha
        .await
        .expect("任务不应 panic")
        .expect("run 应成功");
    let beta_outcome = run_beta.await.expect("任务不应 panic").expect("run 应成功");
    assert_eq!(alpha_outcome.run.state, RunState::Finished);
    assert_eq!(beta_outcome.run.state, RunState::Finished);

    let events = sink.events();
    assert!(!events.is_empty(), "两条 run 都应产生事件");

    for event in &events {
        let run_id = event_run_id(event);
        match event_node(event) {
            Some((node_id, _)) => {
                // 节点级事件必须落在本 run 自己的节点命名空间内。
                let expected_prefix = if run_id == "run-alpha" { "a" } else { "b" };
                assert!(
                    node_id.starts_with(expected_prefix),
                    "事件串台: run={run_id} node={node_id}"
                );
                assert!(
                    event_run_state(event).is_none(),
                    "节点级事件不得同时携带 runState"
                );
            }
            None => {
                assert!(
                    event_run_state(event).is_some(),
                    "run 级事件必须携带 runState"
                );
            }
        }
        assert!(
            matches!(run_id, "run-alpha" | "run-beta"),
            "事件 runId 必须属于这两条 run: {run_id}"
        );
    }

    // 两条 run 的终态事件各出现一次，互不覆盖。
    let terminal_alpha = events
        .iter()
        .filter(|event| {
            event_run_id(event) == "run-alpha" && event_run_state(event) == Some(RunState::Finished)
        })
        .count();
    let terminal_beta = events
        .iter()
        .filter(|event| {
            event_run_id(event) == "run-beta" && event_run_state(event) == Some(RunState::Finished)
        })
        .count();
    assert_eq!(terminal_alpha, 1);
    assert_eq!(terminal_beta, 1);
}

/// 事件键控的最小反例：同一 orchestrator 先跑完 alpha 再跑 beta，事件不得残留 alpha 的节点。
#[tokio::test]
async fn a25_sequential_runs_keep_event_keys_isolated() {
    let host = Arc::new(InstantHost::default());
    let sink = Arc::new(RecordingSink::default());
    let orchestrator = Arc::new(
        Orchestrator::new(host.clone(), Arc::new(MemoryLedger::new())).with_events(sink.clone()),
    );

    let alpha = template("tpl-alpha", vec![node("a1")], Vec::new());
    let beta = template("tpl-beta", vec![node("b1")], Vec::new());

    orchestrator
        .run(input("run-alpha", alpha))
        .await
        .expect("alpha 应成功");
    let events_before = sink.events().len();

    orchestrator
        .run(input("run-beta", beta))
        .await
        .expect("beta 应成功");

    let beta_events = sink.events()[events_before..].to_vec();
    assert!(!beta_events.is_empty());
    for event in &beta_events {
        assert_eq!(event_run_id(event), "run-beta");
        if let Some((node_id, _)) = event_node(event) {
            assert_eq!(node_id, "b1");
        }
    }
}
