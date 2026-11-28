// 参考: docs/store/I69a-agent-orchestration-base-spec.md §8 — 三表落库与崩溃收口（A12 / A13 / A14 / A15 / A29）

mod common;

use assistant_storage::conversations::{delete_conversation, insert_conversation};
use assistant_storage::orchestration::{
    create_run, ensure_schema, get_run, get_template, list_node_runs, recover_orphaned,
    save_node_run, save_run, save_template, NodeRunRow, RunRow, TemplateRow,
};
use common::conv;

fn run_row(id: &str, state: &str) -> RunRow {
    RunRow {
        id: id.to_string(),
        template_id: "tpl".to_string(),
        template_version: 1,
        origin_conversation_id: "conv-1".to_string(),
        client_run_key: None,
        state: state.to_string(),
        reason: None,
        started_at: 10,
        updated_at: 10,
        finished_at: None,
    }
}

fn node_row(run_id: &str, node_id: &str, state: &str) -> NodeRunRow {
    NodeRunRow {
        run_id: run_id.to_string(),
        node_id: node_id.to_string(),
        kind: "turn".to_string(),
        conversation_id: Some("conv-1".to_string()),
        turn_id: Some("conv-1:1".to_string()),
        assistant_message_id: Some("msg-1".to_string()),
        state: state.to_string(),
        attempt: 1,
        note: None,
        reason: None,
        started_at: Some(12),
        finished_at: None,
    }
}

#[test]
fn run_and_node_rows_survive_reopen() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("ledger.db");

    {
        let conn = common::init_db_at(&path);
        create_run(&conn, &run_row("run-1", "running")).unwrap();
        save_node_run(&conn, &node_row("run-1", "a", "finished")).unwrap();
        let mut second = node_row("run-1", "b", "running");
        second.finished_at = None;
        save_node_run(&conn, &second).unwrap();
    }

    let conn = common::init_db_at(&path);
    let run = get_run(&conn, "run-1").unwrap().expect("重启后 run 应可读");
    assert_eq!(run.state, "running", "状态必须与终止前一致");
    assert_eq!(run.template_version, 1);

    let nodes = list_node_runs(&conn, "run-1").unwrap();
    assert_eq!(nodes.len(), 2);
    assert_eq!(nodes[0].node_id, "a");
    assert_eq!(nodes[0].state, "finished");
    assert_eq!(nodes[0].assistant_message_id.as_deref(), Some("msg-1"));
    assert_eq!(nodes[1].node_id, "b");
    assert_eq!(nodes[1].state, "running");
}

#[test]
fn template_row_survives_reopen_with_spec_and_layout_split() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("ledger.db");
    let spec = r#"{"nodes":[{"id":"a","kind":"turn"}],"edges":[]}"#.to_string();
    let layout = r#"{"positions":{"a":{"x":12,"y":34}}}"#.to_string();

    {
        let conn = common::init_db_at(&path);
        save_template(
            &conn,
            &TemplateRow {
                id: "tpl".to_string(),
                name: "流程".to_string(),
                version: 1,
                spec_json: spec.clone(),
                layout_json: layout.clone(),
                created_at: 5,
                updated_at: 5,
            },
        )
        .unwrap();
    }

    let conn = common::init_db_at(&path);
    let row = get_template(&conn, "tpl").unwrap().expect("模板行应可读");
    assert_eq!(row.version, 1, "版本不随保存 / 重开改变");
    assert_eq!(row.spec_json, spec, "语义列原样回读");
    assert_eq!(row.layout_json, layout, "坐标列与语义列分列");

    // 只改坐标不得动语义列，也不得改 created_at。
    save_template(
        &conn,
        &TemplateRow {
            layout_json: r#"{"positions":{}}"#.to_string(),
            updated_at: 9,
            ..row.clone()
        },
    )
    .unwrap();
    let reloaded = get_template(&conn, "tpl").unwrap().unwrap();
    assert_eq!(reloaded.spec_json, spec);
    assert_eq!(reloaded.created_at, 5, "首次创建时间不得被覆盖");
    assert_eq!(reloaded.updated_at, 9);
}

#[test]
fn duplicate_start_with_same_client_key_returns_existing_run() {
    let conn = common::init_db();
    let mut first = run_row("run-1", "running");
    first.client_run_key = Some("key-1".to_string());
    let mut second = run_row("run-2", "running");
    second.client_run_key = Some("key-1".to_string());

    let stored = create_run(&conn, &first).unwrap();
    assert_eq!(stored.id, "run-1");

    let stored = create_run(&conn, &second).unwrap();
    assert_eq!(stored.id, "run-1", "同一幂等键必须返回既有 run");
    assert!(
        get_run(&conn, "run-2").unwrap().is_none(),
        "重复发起不得产生第二条 run"
    );
}

#[test]
fn null_client_key_allows_concurrent_runs() {
    let conn = common::init_db();
    create_run(&conn, &run_row("run-1", "running")).unwrap();
    create_run(&conn, &run_row("run-2", "running")).unwrap();
    assert!(get_run(&conn, "run-1").unwrap().is_some());
    assert!(
        get_run(&conn, "run-2").unwrap().is_some(),
        "幂等键为 NULL 时不参与唯一约束"
    );
}

#[test]
fn orphan_scan_marks_run_only_when_no_active_turn() {
    let conn = common::init_db();
    create_run(&conn, &run_row("run-live", "running")).unwrap();
    save_node_run(&conn, &node_row("run-live", "a", "running")).unwrap();
    create_run(&conn, &run_row("run-dead", "running")).unwrap();
    let mut dead = node_row("run-dead", "a", "running");
    dead.conversation_id = Some("conv-dead".to_string());
    save_node_run(&conn, &dead).unwrap();

    // 活跃判定只来自回调：`conv-1` 仍忙，`conv-dead` 已无活跃 turn。
    let orphaned =
        recover_orphaned(&conn, 99, &|conversation_id| conversation_id == "conv-1").unwrap();
    assert_eq!(orphaned, vec!["run-dead".to_string()]);

    let live = get_run(&conn, "run-live").unwrap().unwrap();
    assert_eq!(live.state, "running", "仍有活跃 turn 的 run 不得改动");
    assert_eq!(
        list_node_runs(&conn, "run-live").unwrap()[0].state,
        "running"
    );

    let dead_run = get_run(&conn, "run-dead").unwrap().unwrap();
    assert_eq!(dead_run.state, "orphaned");
    assert_eq!(
        dead_run.finished_at,
        Some(99),
        "收口时间取扫描传入的单调毫秒"
    );
    let dead_node = &list_node_runs(&conn, "run-dead").unwrap()[0];
    assert_eq!(dead_node.state, "failed");
    assert_eq!(dead_node.reason.as_deref(), Some("orphaned"));
    assert_eq!(dead_node.finished_at, Some(99));
}

#[test]
fn orphan_scan_ignores_terminal_runs() {
    let conn = common::init_db();
    create_run(&conn, &run_row("run-done", "finished")).unwrap();
    save_node_run(&conn, &node_row("run-done", "a", "running")).unwrap();

    let orphaned = recover_orphaned(&conn, 99, &|_| false).unwrap();
    assert!(orphaned.is_empty(), "终态 run 不在扫描范围");
    assert_eq!(
        get_run(&conn, "run-done").unwrap().unwrap().state,
        "finished"
    );
}

#[test]
fn deleting_conversation_keeps_ledger_rows() {
    let conn = common::init_db();
    insert_conversation(&conn, &conv("conv-1")).unwrap();
    create_run(&conn, &run_row("run-1", "finished")).unwrap();
    save_node_run(&conn, &node_row("run-1", "a", "finished")).unwrap();

    // 引用列不加外键（§8.5）：删会话必须成功，台账行保留。
    delete_conversation(&conn, "conv-1").expect("删会话不得被台账阻塞");

    let nodes = list_node_runs(&conn, "run-1").unwrap();
    assert_eq!(nodes.len(), 1);
    assert_eq!(
        nodes[0].assistant_message_id.as_deref(),
        Some("msg-1"),
        "悬空引用原样保留，读取侧按「结果已删除」呈现"
    );
}

#[test]
fn save_run_reports_missing_row() {
    let conn = common::init_db();
    let updated = save_run(&conn, &run_row("run-ghost", "finished")).unwrap();
    assert!(
        !updated,
        "行不存在必须返回 false，由调用方映射为 RunNotFound"
    );
}

#[test]
fn schema_is_idempotent_and_has_no_event_table() {
    let conn = common::init_db();
    // 建表幂等：重复执行不报错，也不改变既有数据（迁移只做 CREATE IF NOT EXISTS）。
    ensure_schema(&conn).unwrap();
    ensure_schema(&conn).unwrap();

    let mut stmt = conn
        .prepare("SELECT name FROM sqlite_master WHERE type = 'table' ORDER BY name")
        .unwrap();
    let tables: Vec<String> = stmt
        .query_map([], |row| row.get::<_, String>(0))
        .unwrap()
        .collect::<Result<Vec<_>, _>>()
        .unwrap();

    let mut ledger_tables: Vec<&str> = tables
        .iter()
        .filter(|name| name.starts_with("workflow_"))
        .map(String::as_str)
        .collect();
    ledger_tables.sort_unstable();
    assert_eq!(
        ledger_tables,
        vec!["workflow_node_runs", "workflow_runs", "workflow_templates"],
        "台账只有三张表，不落原始事件（§8.6）"
    );

    let mut idx = conn
        .prepare("SELECT name FROM sqlite_master WHERE type = 'index'")
        .unwrap();
    let indexes: Vec<String> = idx
        .query_map([], |row| row.get::<_, String>(0))
        .unwrap()
        .collect::<Result<Vec<_>, _>>()
        .unwrap();
    assert!(indexes.contains(&"idx_node_runs_turn".to_string()));
    assert!(indexes.contains(&"idx_runs_origin".to_string()));
}
