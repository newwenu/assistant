// 参考: docs/store/I90-agent-orchestration-node-config-spec.md §10 M1–M5 / §14 A10–A11 —
// 列表容错（逐行兼容判定、坏行不中断整表）与硬删（不级联 run 台账）。

use std::sync::Arc;

use assistant_orchestrator::{TemplateIncompatibility, TemplateStore, SCHEMA_VERSION};
use assistant_storage::orchestration::{self as store, RunRow, SharedConn, TemplateRow};

fn template_row(id: &str, version: i64, spec_json: &str) -> TemplateRow {
    TemplateRow {
        id: id.to_string(),
        name: format!("模板 {id}"),
        version,
        spec_json: spec_json.to_string(),
        layout_json: "{}".to_string(),
        created_at: 10,
        updated_at: 10,
    }
}

fn run_row(id: &str, template_id: &str) -> RunRow {
    RunRow {
        id: id.to_string(),
        template_id: template_id.to_string(),
        template_version: SCHEMA_VERSION,
        origin_conversation_id: "conv-1".to_string(),
        client_run_key: None,
        state: "running".to_string(),
        reason: None,
        started_at: 10,
        updated_at: 10,
        finished_at: None,
    }
}

fn setup(rows: &[TemplateRow], runs: &[RunRow]) -> (tempfile::TempDir, SharedConn, TemplateStore) {
    let dir = tempfile::tempdir().unwrap();
    let conn = assistant_storage::db::init_db(&dir.path().join("tpl.db")).unwrap();
    let shared: SharedConn = Arc::new(std::sync::Mutex::new(conn));
    store::with_conn(&shared, |conn| {
        for row in rows {
            store::save_template(conn, row)?;
        }
        for run in runs {
            store::create_run(conn, run)?;
        }
        Ok(())
    })
    .unwrap();
    (dir, shared.clone(), TemplateStore::new(shared))
}

#[test]
fn list_summaries_survives_mixed_versions_and_malformed_rows() {
    let spec = r#"{"nodes":[{"id":"a","kind":"turn","title":"A"},{"id":"b","kind":"turn","title":"B"}],"edges":[]}"#;
    let rows = vec![
        template_row("ok", SCHEMA_VERSION, spec),
        template_row("old", SCHEMA_VERSION - 1, spec),
        template_row("broken", SCHEMA_VERSION, "{not-json"),
    ];
    let (_dir, _shared, store) = setup(&rows, &[]);

    let summaries = store.list_summaries().expect("整表不得因坏行失败");
    assert_eq!(summaries.len(), 3);

    let find = |id: &str| {
        summaries
            .iter()
            .find(|summary| summary.id == id)
            .unwrap_or_else(|| panic!("缺少摘要行 `{id}`"))
    };

    let ok = find("ok");
    assert_eq!(ok.incompatibility, None);
    assert_eq!(ok.node_count, Some(2));
    assert_eq!(ok.edge_count, Some(0));

    let old = find("old");
    assert_eq!(
        old.incompatibility,
        Some(TemplateIncompatibility::VersionMismatch)
    );
    // 版本不等仍按原始 JSON 尽力计数（§10 M3）。
    assert_eq!(old.node_count, Some(2));

    let broken = find("broken");
    assert_eq!(
        broken.incompatibility,
        Some(TemplateIncompatibility::Malformed)
    );
    // 解析不出计数即 `null`，不得用 `0` 冒充。
    assert_eq!(broken.node_count, None);
    assert_eq!(broken.edge_count, None);
}

#[test]
fn delete_is_hard_and_keeps_run_ledger() {
    let rows = vec![template_row(
        "tpl",
        SCHEMA_VERSION,
        r#"{"nodes":[],"edges":[]}"#,
    )];
    let runs = vec![run_row("run-1", "tpl")];
    let (_dir, shared, store) = setup(&rows, &runs);

    assert!(store.delete("tpl").unwrap(), "首删应命中一行");
    assert!(store.get("tpl").unwrap().is_none(), "模板行应已删除");

    let remaining =
        store::with_conn(&shared, |conn| store::list_runs(conn, None, None, 100)).unwrap();
    assert_eq!(remaining.len(), 1, "删除模板不得级联 run 台账");
    assert_eq!(remaining[0].template_id, "tpl");

    assert!(!store.delete("tpl").unwrap(), "重复删除应回 false");
}
