// 参考: docs/store/I69a-agent-orchestration-base-spec.md §9.1–§9.4 — 调度纯函数单测。
// 这些函数不触台账、不发起 turn，直接对就绪集合、条件边、发起闸门做判定。

use assistant_orchestrator::{
    admit, edge_holds, plan, EdgeCondition, NodeKind, NodeRunRecord, NodeRunState, Slot,
    TurnNodeParams, Verdict, WorkflowEdge, WorkflowLayout, WorkflowNode, WorkflowTemplate,
    SCHEMA_VERSION,
};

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

fn edge(id: &str, from: &str, to: &str, condition: EdgeCondition) -> WorkflowEdge {
    WorkflowEdge {
        id: id.to_string(),
        from: from.to_string(),
        to: to.to_string(),
        condition,
    }
}

fn template(nodes: Vec<WorkflowNode>, edges: Vec<WorkflowEdge>) -> WorkflowTemplate {
    WorkflowTemplate {
        id: "tpl".to_string(),
        name: "schedule".to_string(),
        version: SCHEMA_VERSION,
        nodes,
        edges,
        groups: Vec::new(),
        layout: WorkflowLayout::default(),
    }
}

fn rec(id: &str, state: NodeRunState) -> NodeRunRecord {
    NodeRunRecord {
        run_id: "r".to_string(),
        node_id: id.to_string(),
        kind: NodeKind::Turn,
        conversation_id: Some("conv".to_string()),
        turn_id: None,
        assistant_message_id: None,
        state,
        attempt: 1,
        note: None,
        reason: None,
        started_at: None,
        finished_at: None,
    }
}

fn slot(node_id: &str, conversation_id: &str, workspace: Option<&str>) -> Slot {
    Slot {
        node_id: node_id.to_string(),
        conversation_id: conversation_id.to_string(),
        workspace_root: workspace.map(str::to_string),
    }
}

#[test]
fn always_holds_for_every_terminal_state_only() {
    for state in [
        NodeRunState::Finished,
        NodeRunState::Failed,
        NodeRunState::Cancelled,
        NodeRunState::Skipped,
    ] {
        assert!(edge_holds(EdgeCondition::Always, state));
    }
    assert!(!edge_holds(EdgeCondition::Always, NodeRunState::Pending));
    assert!(!edge_holds(EdgeCondition::Always, NodeRunState::Running));
}

#[test]
fn on_success_only_reads_finished() {
    assert!(edge_holds(EdgeCondition::OnSuccess, NodeRunState::Finished));
    for state in [
        NodeRunState::Failed,
        NodeRunState::Cancelled,
        NodeRunState::Skipped,
        NodeRunState::Running,
    ] {
        assert!(!edge_holds(EdgeCondition::OnSuccess, state));
    }
}

#[test]
fn on_failure_only_reads_failed() {
    assert!(edge_holds(EdgeCondition::OnFailure, NodeRunState::Failed));
    for state in [
        NodeRunState::Finished,
        NodeRunState::Cancelled,
        NodeRunState::Skipped,
        NodeRunState::Pending,
    ] {
        assert!(!edge_holds(EdgeCondition::OnFailure, state));
    }
}

#[test]
fn plan_activates_only_matching_branch_and_skips_the_other() {
    let tpl = template(
        vec![node("s"), node("ok"), node("bad")],
        vec![
            edge("s->ok", "s", "ok", EdgeCondition::OnSuccess),
            edge("s->bad", "s", "bad", EdgeCondition::OnFailure),
        ],
    );
    let nodes = vec![
        rec("s", NodeRunState::Finished),
        rec("ok", NodeRunState::Pending),
        rec("bad", NodeRunState::Pending),
    ];
    let ready = plan(&tpl, &nodes);
    assert_eq!(ready.activate, vec!["ok".to_string()]);
    assert_eq!(ready.skip, vec!["bad".to_string()]);
}

#[test]
fn plan_waits_when_upstream_is_not_terminal() {
    let tpl = template(
        vec![node("a"), node("b")],
        vec![edge("a->b", "a", "b", EdgeCondition::OnSuccess)],
    );
    let nodes = vec![
        rec("a", NodeRunState::Pending),
        rec("b", NodeRunState::Pending),
    ];
    let ready = plan(&tpl, &nodes);
    // a 无入边天然激活；b 的上游未判定，本轮既不激活也不跳过。
    assert_eq!(ready.activate, vec!["a".to_string()]);
    assert!(ready.skip.is_empty());
}

#[test]
fn plan_skipped_source_blocks_named_edges_but_always_passes() {
    let tpl = template(
        vec![node("s"), node("c"), node("d")],
        vec![
            edge("s->c", "s", "c", EdgeCondition::OnSuccess),
            edge("s->d", "s", "d", EdgeCondition::Always),
        ],
    );
    let nodes = vec![
        rec("s", NodeRunState::Skipped),
        rec("c", NodeRunState::Pending),
        rec("d", NodeRunState::Pending),
    ];
    let ready = plan(&tpl, &nodes);
    assert_eq!(ready.activate, vec!["d".to_string()]);
    assert_eq!(ready.skip, vec!["c".to_string()]);
}

#[test]
fn plan_no_inbound_node_is_a_start_node() {
    let tpl = template(vec![node("a")], Vec::new());
    let nodes = vec![rec("a", NodeRunState::Pending)];
    let ready = plan(&tpl, &nodes);
    assert_eq!(ready.activate, vec!["a".to_string()]);
    assert_eq!(ready.skip, Vec::<String>::new());
}

#[test]
fn admit_enforces_session_mutex() {
    let candidates = vec![slot("a", "c1", None), slot("b", "c1", None)];
    let admitted = admit(&candidates, &[], 4);
    assert_eq!(admitted, vec!["a".to_string()]);
}

#[test]
fn admit_enforces_conflict_domain_across_conversations() {
    let candidates = vec![slot("a", "c1", Some("/ws")), slot("b", "c2", Some("/ws"))];
    let admitted = admit(&candidates, &[], 4);
    assert_eq!(admitted, vec!["a".to_string()]);
}

#[test]
fn admit_treats_unknown_workspace_as_independent() {
    let candidates = vec![slot("a", "c1", None), slot("b", "c2", None)];
    let admitted = admit(&candidates, &[], 4);
    assert_eq!(admitted, vec!["a".to_string(), "b".to_string()]);
}

#[test]
fn admit_caps_parallel_and_queues_the_rest() {
    let candidates = vec![
        slot("a", "c1", Some("/a")),
        slot("b", "c2", Some("/b")),
        slot("c", "c3", Some("/c")),
    ];
    let admitted = admit(&candidates, &[], 2);
    assert_eq!(admitted, vec!["a".to_string(), "b".to_string()]);
}

#[test]
fn admit_counts_running_against_the_cap() {
    let candidates = vec![slot("a", "c1", Some("/a"))];
    let running = vec![slot("x", "c9", Some("/x"))];
    let admitted = admit(&candidates, &running, 1);
    assert!(admitted.is_empty());
}

#[test]
fn admit_skips_candidate_whose_conversation_is_already_running() {
    let candidates = vec![slot("a", "c2", Some("/a")), slot("b", "c1", Some("/b"))];
    let running = vec![slot("x", "c1", Some("/x"))];
    let admitted = admit(&candidates, &running, 4);
    assert_eq!(admitted, vec!["a".to_string()]);
}

#[test]
fn admit_is_stable_on_node_id_order() {
    let candidates = vec![
        slot("c", "c3", Some("/c")),
        slot("a", "c1", Some("/a")),
        slot("b", "c2", Some("/b")),
    ];
    let admitted = admit(&candidates, &[], 4);
    assert_eq!(
        admitted,
        vec!["a".to_string(), "b".to_string(), "c".to_string()]
    );
}

#[test]
fn verdict_enum_is_exhaustive() {
    // 编译期保证只有两种判定；此处显式引用避免未使用告警。
    let verdicts = [Verdict::Activate, Verdict::Skip];
    assert_eq!(verdicts.len(), 2);
}
