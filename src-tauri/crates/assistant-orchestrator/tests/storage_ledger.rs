// 参考: docs/store/I69a-agent-orchestration-base-spec.md §8 — 落库版台账（A12 / A13 / A14）

use std::sync::{Arc, Mutex};

use assistant_orchestrator::{
    LedgerError, NodeKind, NodeRunRecord, NodeRunState, RunLedger, RunRecord, RunState,
    StorageLedger,
};

fn open_ledger(path: &std::path::Path) -> StorageLedger {
    let conn = assistant_storage::db::init_db(path).expect("测试库应可创建");
    StorageLedger::new(Arc::new(Mutex::new(conn)))
}

fn run_record(id: &str, key: Option<&str>) -> RunRecord {
    RunRecord {
        id: id.to_string(),
        template_id: "tpl".to_string(),
        template_version: 1,
        origin_conversation_id: "conv-1".to_string(),
        client_run_key: key.map(str::to_string),
        state: RunState::Running,
        reason: None,
        started_at: 10,
        updated_at: 10,
        finished_at: None,
    }
}

fn node_record(run_id: &str, node_id: &str, state: NodeRunState) -> NodeRunRecord {
    NodeRunRecord {
        run_id: run_id.to_string(),
        node_id: node_id.to_string(),
        kind: NodeKind::Turn,
        conversation_id: Some("conv-1".to_string()),
        turn_id: Some("conv-1:1".to_string()),
        assistant_message_id: Some("msg-1".to_string()),
        state,
        attempt: 1,
        note: None,
        reason: None,
        started_at: Some(12),
        finished_at: None,
    }
}

#[test]
fn ledger_round_trips_through_reopen() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("ledger.db");

    {
        let ledger = open_ledger(&path);
        ledger.create_run(&run_record("run-1", None)).unwrap();
        ledger
            .save_node_run(&node_record("run-1", "a", NodeRunState::Finished))
            .unwrap();
        ledger
            .save_node_run(&node_record("run-1", "b", NodeRunState::Running))
            .unwrap();
    }

    let ledger = open_ledger(&path);
    let run = ledger.get_run("run-1").unwrap().expect("重启后 run 可读");
    assert_eq!(run.state, RunState::Running);
    assert_eq!(run.started_at, 10, "时间列原样回读，不被改写");

    let nodes = ledger.list_node_runs("run-1").unwrap();
    assert_eq!(nodes.len(), 2);
    assert_eq!(nodes[0].state, NodeRunState::Finished);
    assert_eq!(nodes[0].kind, NodeKind::Turn);
    assert_eq!(nodes[1].state, NodeRunState::Running);
    assert_eq!(nodes[1].attempt, 1);
}

#[test]
fn create_run_is_idempotent_on_client_key() {
    let dir = tempfile::tempdir().unwrap();
    let ledger = open_ledger(&dir.path().join("ledger.db"));

    ledger
        .create_run(&run_record("run-1", Some("key-1")))
        .unwrap();
    ledger
        .create_run(&run_record("run-2", Some("key-1")))
        .unwrap();

    assert!(
        ledger.get_run("run-2").unwrap().is_none(),
        "重复发起被幂等键吸收，不产生第二条 run"
    );
    assert!(ledger.get_run("run-1").unwrap().is_some());
}

#[test]
fn save_run_of_missing_row_reports_run_not_found() {
    let dir = tempfile::tempdir().unwrap();
    let ledger = open_ledger(&dir.path().join("ledger.db"));

    let err = ledger
        .save_run(&run_record("run-ghost", None))
        .expect_err("不存在的 run 不得被更新");
    assert!(
        matches!(err, LedgerError::RunNotFound { .. }),
        "实际错误: {err}"
    );
}

#[test]
fn recover_orphaned_closes_dead_runs_only() {
    let dir = tempfile::tempdir().unwrap();
    let ledger = open_ledger(&dir.path().join("ledger.db"));

    let mut live = run_record("run-live", None);
    live.origin_conversation_id = "conv-live".to_string();
    ledger.create_run(&live).unwrap();
    let mut live_node = node_record("run-live", "a", NodeRunState::Running);
    live_node.conversation_id = Some("conv-live".to_string());
    ledger.save_node_run(&live_node).unwrap();

    let mut dead = run_record("run-dead", None);
    dead.origin_conversation_id = "conv-dead".to_string();
    ledger.create_run(&dead).unwrap();
    let mut dead_node = node_record("run-dead", "a", NodeRunState::Running);
    dead_node.conversation_id = Some("conv-dead".to_string());
    ledger.save_node_run(&dead_node).unwrap();

    let orphaned = ledger
        .recover_orphaned(&|conversation_id| conversation_id == "conv-live")
        .unwrap();
    assert_eq!(orphaned, vec!["run-dead".to_string()]);

    let live = ledger.get_run("run-live").unwrap().unwrap();
    assert_eq!(live.state, RunState::Running, "活跃 run 不得被误判");
    let dead = ledger.get_run("run-dead").unwrap().unwrap();
    assert_eq!(dead.state, RunState::Orphaned);
    assert!(dead.finished_at.is_some());

    let dead_nodes = ledger.list_node_runs("run-dead").unwrap();
    assert_eq!(dead_nodes[0].state, NodeRunState::Failed);
    assert_eq!(dead_nodes[0].reason.as_deref(), Some("orphaned"));
}
