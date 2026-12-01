// 参考: docs/store/I69a-agent-orchestration-base-spec.md §8 — run 台账三表、索引与迁移。
//
// 本模块只做「列的原样存取」：`kind` / `state` 以 TEXT 落库、以 TEXT 读出，
// 闭集定义与状态迁移在编排层（`assistant-orchestrator`），存储层不持有枚举、
// 也不反向依赖编排层。时间列一律由调用方写入（宿主单调毫秒），本模块不取任何时钟。
//
// 引用列（`assistant_message_id` / `turn_id`）**不加外键**（§8.5）：会话删除会级联删
// `messages`，若加外键，台账行会被删会话阻塞或被连带删除；读取侧容忍悬空引用。

use std::sync::{Arc, Mutex};

use rusqlite::{params, Connection, ErrorCode, OptionalExtension};

/// 共享连接句柄：编排层只持句柄，不感知 `rusqlite` 类型（依赖只经本别名出现）。
pub type SharedConn = Arc<Mutex<Connection>>;

/// 连接类型的对外别名：调用方的存取闭包只经它声明参数，不直接引用 `rusqlite`。
pub type Conn = Connection;

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS workflow_templates (
  id           TEXT PRIMARY KEY,
  name         TEXT NOT NULL,
  version      INTEGER NOT NULL,
  spec_json    TEXT NOT NULL,
  layout_json  TEXT NOT NULL DEFAULT '{}',
  created_at   INTEGER NOT NULL,
  updated_at   INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS workflow_runs (
  id                      TEXT PRIMARY KEY,
  template_id             TEXT NOT NULL,
  template_version        INTEGER NOT NULL,
  origin_conversation_id  TEXT NOT NULL,
  client_run_key          TEXT,
  state                   TEXT NOT NULL,
  reason                  TEXT,
  started_at              INTEGER NOT NULL,
  updated_at              INTEGER NOT NULL,
  finished_at             INTEGER,
  UNIQUE (template_id, origin_conversation_id, client_run_key)
);

CREATE TABLE IF NOT EXISTS workflow_node_runs (
  run_id                 TEXT NOT NULL,
  node_id                TEXT NOT NULL,
  kind                   TEXT NOT NULL,
  conversation_id        TEXT,
  turn_id                TEXT,
  assistant_message_id   TEXT,
  state                  TEXT NOT NULL,
  attempt                INTEGER NOT NULL DEFAULT 1,
  note                   TEXT,
  reason                 TEXT,
  started_at             INTEGER,
  finished_at            INTEGER,
  PRIMARY KEY (run_id, node_id)
);

CREATE INDEX IF NOT EXISTS idx_node_runs_turn ON workflow_node_runs(turn_id);
CREATE INDEX IF NOT EXISTS idx_runs_origin ON workflow_runs(origin_conversation_id, started_at DESC);
";

/// 幂等建表：只在库初始化时调用一次，不做 ALTER 迁移（与 `db.rs` 既有约定一致）。
pub fn ensure_schema(conn: &Connection) -> Result<(), String> {
    conn.execute_batch(SCHEMA).map_err(|e| e.to_string())
}

/// 在共享句柄上执行一次存取：调用方不接触 `rusqlite` 类型，锁中毒按「继续用」处理
/// （台账不可用只会降级编排视图，不应让整个连接永久失效）。
pub fn with_conn<T>(
    conn: &SharedConn,
    f: impl FnOnce(&Connection) -> Result<T, String>,
) -> Result<T, String> {
    let guard = conn.lock().unwrap_or_else(|e| e.into_inner());
    f(&guard)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TemplateRow {
    pub id: String,
    pub name: String,
    pub version: i64,
    pub spec_json: String,
    pub layout_json: String,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunRow {
    pub id: String,
    pub template_id: String,
    pub template_version: i64,
    pub origin_conversation_id: String,
    pub client_run_key: Option<String>,
    pub state: String,
    pub reason: Option<String>,
    pub started_at: i64,
    pub updated_at: i64,
    pub finished_at: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NodeRunRow {
    pub run_id: String,
    pub node_id: String,
    pub kind: String,
    pub conversation_id: Option<String>,
    pub turn_id: Option<String>,
    pub assistant_message_id: Option<String>,
    pub state: String,
    pub attempt: i64,
    pub note: Option<String>,
    pub reason: Option<String>,
    pub started_at: Option<i64>,
    pub finished_at: Option<i64>,
}

/// 模板整行替换：`id` 已存在则覆盖其余列（`created_at` 保留首次值），否则新建（§6.5）。
pub fn save_template(conn: &Connection, row: &TemplateRow) -> Result<(), String> {
    conn.execute(
        "INSERT INTO workflow_templates (id, name, version, spec_json, layout_json, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
         ON CONFLICT(id) DO UPDATE SET
           name = excluded.name,
           version = excluded.version,
           spec_json = excluded.spec_json,
           layout_json = excluded.layout_json,
           updated_at = excluded.updated_at",
        params![
            row.id,
            row.name,
            row.version,
            row.spec_json,
            row.layout_json,
            row.created_at,
            row.updated_at
        ],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

pub fn get_template(conn: &Connection, id: &str) -> Result<Option<TemplateRow>, String> {
    conn.query_row(
        "SELECT id, name, version, spec_json, layout_json, created_at, updated_at
         FROM workflow_templates WHERE id = ?1",
        params![id],
        |row| {
            Ok(TemplateRow {
                id: row.get(0)?,
                name: row.get(1)?,
                version: row.get(2)?,
                spec_json: row.get(3)?,
                layout_json: row.get(4)?,
                created_at: row.get(5)?,
                updated_at: row.get(6)?,
            })
        },
    )
    .optional()
    .map_err(|e| e.to_string())
}

/// 模板列表：按更新时间倒序，供 `list_workflow_templates` 取摘要（§3.1）。
pub fn list_templates(conn: &Connection) -> Result<Vec<TemplateRow>, String> {
    let mut stmt = conn
        .prepare(
            "SELECT id, name, version, spec_json, layout_json, created_at, updated_at
             FROM workflow_templates ORDER BY updated_at DESC, id",
        )
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map([], |row| {
            Ok(TemplateRow {
                id: row.get(0)?,
                name: row.get(1)?,
                version: row.get(2)?,
                spec_json: row.get(3)?,
                layout_json: row.get(4)?,
                created_at: row.get(5)?,
                updated_at: row.get(6)?,
            })
        })
        .map_err(|e| e.to_string())?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())
}

/// 硬删模板行（I90 §10 M5）：只删模板本身，不级联 `workflow_runs` / `workflow_node_runs`；
/// 返回是否确有行被删除，供命令区分「不存在」与「已删除」。
pub fn delete_template(conn: &Connection, id: &str) -> Result<bool, String> {
    let affected = conn
        .execute("DELETE FROM workflow_templates WHERE id = ?1", params![id])
        .map_err(|e| e.to_string())?;
    Ok(affected > 0)
}

/// 幂等发起落库：同一 `(template_id, origin_conversation_id, client_run_key)` 已存在时
/// 返回既有行、不插入；`client_run_key = NULL` 不参与唯一键（允许并发多 run，§8.3）。
pub fn create_run(conn: &Connection, row: &RunRow) -> Result<RunRow, String> {
    if let Some(existing) = find_run_by_key(
        conn,
        &row.template_id,
        &row.origin_conversation_id,
        row.client_run_key.as_deref(),
    )? {
        return Ok(existing);
    }

    let inserted = conn.execute(
        "INSERT INTO workflow_runs
           (id, template_id, template_version, origin_conversation_id, client_run_key,
            state, reason, started_at, updated_at, finished_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
        params![
            row.id,
            row.template_id,
            row.template_version,
            row.origin_conversation_id,
            row.client_run_key,
            row.state,
            row.reason,
            row.started_at,
            row.updated_at,
            row.finished_at
        ],
    );

    match inserted {
        Ok(_) => Ok(row.clone()),
        // 唯一约束只可能来自 `run_id` 主键或幂等三元组：两者都按「已有行」返回，
        // 重复发起不产生新 run（A13）。
        Err(err) if is_constraint_violation(&err) => {
            if let Some(existing) = get_run(conn, &row.id)? {
                return Ok(existing);
            }
            if let Some(existing) = find_run_by_key(
                conn,
                &row.template_id,
                &row.origin_conversation_id,
                row.client_run_key.as_deref(),
            )? {
                return Ok(existing);
            }
            Err(err.to_string())
        }
        Err(err) => Err(err.to_string()),
    }
}

pub fn find_run_by_key(
    conn: &Connection,
    template_id: &str,
    origin_conversation_id: &str,
    client_run_key: Option<&str>,
) -> Result<Option<RunRow>, String> {
    let Some(key) = client_run_key else {
        return Ok(None);
    };
    conn.query_row(
        "SELECT id, template_id, template_version, origin_conversation_id, client_run_key,
                state, reason, started_at, updated_at, finished_at
         FROM workflow_runs
         WHERE template_id = ?1 AND origin_conversation_id = ?2 AND client_run_key = ?3",
        params![template_id, origin_conversation_id, key],
        run_from_row,
    )
    .optional()
    .map_err(|e| e.to_string())
}

/// 更新既有 run 行；返回 `false` 表示行不存在（由编排层映射为 `RunNotFound`）。
pub fn save_run(conn: &Connection, row: &RunRow) -> Result<bool, String> {
    let changed = conn
        .execute(
            "UPDATE workflow_runs SET
               template_id = ?2,
               template_version = ?3,
               origin_conversation_id = ?4,
               client_run_key = ?5,
               state = ?6,
               reason = ?7,
               started_at = ?8,
               updated_at = ?9,
               finished_at = ?10
             WHERE id = ?1",
            params![
                row.id,
                row.template_id,
                row.template_version,
                row.origin_conversation_id,
                row.client_run_key,
                row.state,
                row.reason,
                row.started_at,
                row.updated_at,
                row.finished_at
            ],
        )
        .map_err(|e| e.to_string())?;
    Ok(changed > 0)
}

pub fn get_run(conn: &Connection, id: &str) -> Result<Option<RunRow>, String> {
    conn.query_row(
        "SELECT id, template_id, template_version, origin_conversation_id, client_run_key,
                state, reason, started_at, updated_at, finished_at
         FROM workflow_runs WHERE id = ?1",
        params![id],
        run_from_row,
    )
    .optional()
    .map_err(|e| e.to_string())
}

/// run 列表：可选按模板 / 发起会话过滤，按发起时间倒序（§3.2）。
///
/// 过滤为 `None` 时不过滤；`limit` 由调用方收敛（本层不设默认）。
pub fn list_runs(
    conn: &Connection,
    template_id: Option<&str>,
    origin_conversation_id: Option<&str>,
    limit: i64,
) -> Result<Vec<RunRow>, String> {
    let mut stmt = conn
        .prepare(
            "SELECT id, template_id, template_version, origin_conversation_id, client_run_key,
                    state, reason, started_at, updated_at, finished_at
             FROM workflow_runs
             WHERE (?1 IS NULL OR template_id = ?1)
               AND (?2 IS NULL OR origin_conversation_id = ?2)
             ORDER BY started_at DESC, id
             LIMIT ?3",
        )
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map(
            params![template_id, origin_conversation_id, limit],
            run_from_row,
        )
        .map_err(|e| e.to_string())?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())
}

/// 节点行整行写入：`(run_id, node_id)` 是主键，重复写即覆盖（编排层每步都写全字段）。
pub fn save_node_run(conn: &Connection, row: &NodeRunRow) -> Result<(), String> {
    conn.execute(
        "INSERT INTO workflow_node_runs
           (run_id, node_id, kind, conversation_id, turn_id, assistant_message_id,
            state, attempt, note, reason, started_at, finished_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)
         ON CONFLICT(run_id, node_id) DO UPDATE SET
           kind = excluded.kind,
           conversation_id = excluded.conversation_id,
           turn_id = excluded.turn_id,
           assistant_message_id = excluded.assistant_message_id,
           state = excluded.state,
           attempt = excluded.attempt,
           note = excluded.note,
           reason = excluded.reason,
           started_at = excluded.started_at,
           finished_at = excluded.finished_at",
        params![
            row.run_id,
            row.node_id,
            row.kind,
            row.conversation_id,
            row.turn_id,
            row.assistant_message_id,
            row.state,
            row.attempt,
            row.note,
            row.reason,
            row.started_at,
            row.finished_at
        ],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

pub fn list_node_runs(conn: &Connection, run_id: &str) -> Result<Vec<NodeRunRow>, String> {
    let mut stmt = conn
        .prepare(
            "SELECT run_id, node_id, kind, conversation_id, turn_id, assistant_message_id,
                    state, attempt, note, reason, started_at, finished_at
             FROM workflow_node_runs WHERE run_id = ?1 ORDER BY node_id",
        )
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map(params![run_id], |row| {
            Ok(NodeRunRow {
                run_id: row.get(0)?,
                node_id: row.get(1)?,
                kind: row.get(2)?,
                conversation_id: row.get(3)?,
                turn_id: row.get(4)?,
                assistant_message_id: row.get(5)?,
                state: row.get(6)?,
                attempt: row.get(7)?,
                note: row.get(8)?,
                reason: row.get(9)?,
                started_at: row.get(10)?,
                finished_at: row.get(11)?,
            })
        })
        .map_err(|e| e.to_string())?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())
}

/// 启动扫描收口（§8.4）：`running` / `waiting` 的 run，若其 `running` 节点的会话全部不活跃，
/// 则 run 置 `orphaned`、在跑节点置 `failed(orphaned)`。活跃判定只来自 `is_busy` 回调
/// （宿主 `TurnTasks::is_busy`），**禁止用时间戳判定**（RD12）。
///
/// 返回被收口的 run id（供调用方记日志）；仍有活跃节点的 run 原样不动。
pub fn recover_orphaned(
    conn: &Connection,
    now_ms: i64,
    is_busy: &dyn Fn(&str) -> bool,
) -> Result<Vec<String>, String> {
    let mut stmt = conn
        .prepare(
            "SELECT id FROM workflow_runs
             WHERE state IN ('running', 'waiting')
             ORDER BY started_at, id",
        )
        .map_err(|e| e.to_string())?;
    let ids: Vec<String> = stmt
        .query_map([], |row| row.get::<_, String>(0))
        .map_err(|e| e.to_string())?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())?;

    let mut orphaned = Vec::new();
    for run_id in ids {
        let active = running_node_conversations(conn, &run_id)?
            .iter()
            .flatten()
            .any(|conversation_id| is_busy(conversation_id));
        if active {
            continue;
        }

        let tx = conn.unchecked_transaction().map_err(|e| e.to_string())?;
        tx.execute(
            "UPDATE workflow_node_runs
             SET state = 'failed', reason = 'orphaned', finished_at = ?2
             WHERE run_id = ?1 AND state = 'running'",
            params![run_id, now_ms],
        )
        .map_err(|e| e.to_string())?;
        tx.execute(
            "UPDATE workflow_runs
             SET state = 'orphaned', updated_at = ?2, finished_at = ?2
             WHERE id = ?1",
            params![run_id, now_ms],
        )
        .map_err(|e| e.to_string())?;
        tx.commit().map_err(|e| e.to_string())?;
        orphaned.push(run_id);
    }
    Ok(orphaned)
}

fn running_node_conversations(
    conn: &Connection,
    run_id: &str,
) -> Result<Vec<Option<String>>, String> {
    let mut stmt = conn
        .prepare(
            "SELECT conversation_id FROM workflow_node_runs
             WHERE run_id = ?1 AND state = 'running'",
        )
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map(params![run_id], |row| row.get::<_, Option<String>>(0))
        .map_err(|e| e.to_string())?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())
}

fn run_from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<RunRow> {
    Ok(RunRow {
        id: row.get(0)?,
        template_id: row.get(1)?,
        template_version: row.get(2)?,
        origin_conversation_id: row.get(3)?,
        client_run_key: row.get(4)?,
        state: row.get(5)?,
        reason: row.get(6)?,
        started_at: row.get(7)?,
        updated_at: row.get(8)?,
        finished_at: row.get(9)?,
    })
}

fn is_constraint_violation(err: &rusqlite::Error) -> bool {
    matches!(
        err,
        rusqlite::Error::SqliteFailure(e, _) if e.code == ErrorCode::ConstraintViolation
    )
}
