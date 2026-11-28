//! 权限域的存储侧（P4b）：`permission_grants` / `permission_audit` 两张表的**唯一** DML 入口。
//!
//! 表的全生命周期按「建表 / 迁移 → 增删改查 → 清理」各归一处：
//! 建表与迁移在 `db.rs`（schema），其余读写与清理全在这里。
//! 应用层（`src-tauri/src/cmd/**`、`src-tauri/src/adapters/**`）只取锁并调用本模块，
//! 不自拼主键前缀、不写 SQL（G8）。
//!
//! 主键编码（`g|<json>` / `s:<conversationId>|<json>`）也只有这一份实现（G1）。

use rusqlite::{params, params_from_iter, Connection, OptionalExtension};

use crate::error::StorageError;

const GLOBAL_PREFIX: &str = "g|";
const SESSION_PREFIX: &str = "s:";

/// 作用域的存储侧视图：只承载主键编码需要的两个取值，不依赖 `assistant-tools`。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GrantScopeKind {
    Global,
    Session,
}

/// 按作用域编码存储主键：全局 `g|<json>`，会话级 `s:<conversationId>|<json>`。
pub fn encode_grant_key(
    json: &str,
    scope: GrantScopeKind,
    conversation_id: Option<&str>,
) -> Result<String, StorageError> {
    match scope {
        GrantScopeKind::Global => Ok(format!("{GLOBAL_PREFIX}{json}")),
        GrantScopeKind::Session => {
            let conversation_id = conversation_id
                .ok_or_else(|| StorageError::other("session grant requires conversation id"))?;
            Ok(format!("{SESSION_PREFIX}{conversation_id}|{json}"))
        }
    }
}

/// 解析存储主键的「作用域前缀 + 键 JSON」。
///
/// 历史无前缀行按 `global` 兼容读取，不迁移、不改写。
pub fn decode_grant_key(raw: &str) -> (GrantScopeKind, Option<&str>, &str) {
    if let Some(rest) = raw.strip_prefix(GLOBAL_PREFIX) {
        (GrantScopeKind::Global, None, rest)
    } else if let Some(rest) = raw.strip_prefix(SESSION_PREFIX) {
        match rest.split_once('|') {
            Some((conversation_id, json)) => (GrantScopeKind::Session, Some(conversation_id), json),
            None => (GrantScopeKind::Global, None, raw),
        }
    } else {
        (GrantScopeKind::Global, None, raw)
    }
}

/// 该会话的会话级主键前缀（`s:<conversationId>|`）。
fn session_prefix(conversation_id: &str) -> String {
    format!("{SESSION_PREFIX}{conversation_id}|")
}

/// `permission_grants` 的一行（读侧只回原始列，展示用摘要由应用层算）。
pub struct GrantRow {
    pub grant_key: String,
    pub tool: String,
    pub created_at: i64,
}

/// `permission_audit` 的一行：写入与读取同形，字段与表列一一对应。
pub struct AuditRecord {
    pub tool: String,
    pub action: String,
    pub resource: String,
    pub outcome: String,
    pub at_millis: i64,
    pub conversation_id: Option<String>,
    pub turn_id: Option<String>,
    pub iteration: Option<u32>,
    pub source: Option<String>,
}

/// 一页审计：`has_more` 由多取一行判定，不让前端猜。
pub struct AuditPage {
    pub entries: Vec<AuditRecord>,
    pub has_more: bool,
}

pub fn list_grants(conn: &Connection) -> Result<Vec<GrantRow>, StorageError> {
    let mut stmt = conn
        .prepare(
            "SELECT grant_key, tool, created_at FROM permission_grants
             ORDER BY created_at DESC",
        )
        .map_err(|e| StorageError::other(e.to_string()))?;
    let rows = stmt
        .query_map([], |row| {
            Ok(GrantRow {
                grant_key: row.get(0)?,
                tool: row.get(1)?,
                created_at: row.get(2)?,
            })
        })
        .map_err(|e| StorageError::other(e.to_string()))?;
    rows.map(|row| row.map_err(|e| StorageError::other(e.to_string())))
        .collect()
}

/// 授权判定：命中全局键或会话键即视为已授权。
pub fn is_granted(
    conn: &Connection,
    global_key: &str,
    session_key: &str,
) -> Result<bool, StorageError> {
    let hits: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM permission_grants WHERE grant_key = ?1 OR grant_key = ?2",
            params![global_key, session_key],
            |row| row.get(0),
        )
        .map_err(|e| StorageError::other(e.to_string()))?;
    Ok(hits > 0)
}

pub fn save_grant(
    conn: &Connection,
    grant_key: &str,
    tool: &str,
    created_at: i64,
) -> Result<(), StorageError> {
    conn.execute(
        "INSERT OR REPLACE INTO permission_grants (grant_key, tool, created_at)
         VALUES (?1, ?2, ?3)",
        params![grant_key, tool, created_at],
    )
    .map_err(|e| StorageError::other(e.to_string()))?;
    Ok(())
}

/// 追加一条审计行。调用方自行决定写失败是上报还是降级（审计不得阻断业务）。
pub fn append_audit(conn: &Connection, record: &AuditRecord) -> Result<(), StorageError> {
    conn.execute(
        "INSERT INTO permission_audit
           (tool, action, resource, outcome, at_millis, conversation_id, turn_id, iteration, source)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        params![
            record.tool,
            record.action,
            record.resource,
            record.outcome,
            record.at_millis,
            record.conversation_id,
            record.turn_id,
            record.iteration.map(i64::from),
            record.source
        ],
    )
    .map_err(|e| StorageError::other(e.to_string()))?;
    Ok(())
}

/// 事务内写审计：失败只记日志，不回滚业务（审计不得阻断业务）。
fn append_audit_in_tx(conn: &Connection, record: &AuditRecord) {
    if let Err(err) = append_audit(conn, record) {
        log::warn!(
            "permission grant audit write failed ({}): {err}",
            record.action
        );
    }
}

/// 单条撤销：目标不存在时返回 `false` 且不写审计（无变更即无可追溯动作）。
pub fn revoke_grant(
    conn: &Connection,
    grant_key: &str,
    audit: &AuditRecord,
) -> Result<bool, StorageError> {
    let tx = conn
        .unchecked_transaction()
        .map_err(|e| StorageError::other(e.to_string()))?;
    let affected = tx
        .execute(
            "DELETE FROM permission_grants WHERE grant_key = ?1",
            params![grant_key],
        )
        .map_err(|e| StorageError::other(e.to_string()))?;
    if affected > 0 {
        append_audit_in_tx(&tx, audit);
    }
    tx.commit()
        .map_err(|e| StorageError::other(e.to_string()))?;
    Ok(affected > 0)
}

/// 清除全部授权：表本来为空时不写审计。
pub fn clear_grants(conn: &Connection, audit: &AuditRecord) -> Result<usize, StorageError> {
    let tx = conn
        .unchecked_transaction()
        .map_err(|e| StorageError::other(e.to_string()))?;
    let affected = tx
        .execute("DELETE FROM permission_grants", [])
        .map_err(|e| StorageError::other(e.to_string()))?;
    if affected > 0 {
        append_audit_in_tx(&tx, audit);
    }
    tx.commit()
        .map_err(|e| StorageError::other(e.to_string()))?;
    Ok(affected)
}

/// 改作用域（单事务 delete + insert）。
///
/// 源行不存在返回 `false`；升级到全局时顺带删除同键的会话级行（全局已覆盖它们）。
/// `created_at` 随行迁移，设置页按时间排序不因改作用域而跳动。
pub fn move_grant_scope(
    conn: &Connection,
    source_key: &str,
    target_key: &str,
    audit: &AuditRecord,
) -> Result<bool, StorageError> {
    let source = conn
        .query_row(
            "SELECT tool, created_at FROM permission_grants WHERE grant_key = ?1",
            params![source_key],
            |row| Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?)),
        )
        .optional()
        .map_err(|e| StorageError::other(e.to_string()))?;
    let Some((tool, created_at)) = source else {
        return Ok(false);
    };

    let (source_scope, _, source_json) = decode_grant_key(source_key);
    let (target_scope, _, _) = decode_grant_key(target_key);

    let tx = conn
        .unchecked_transaction()
        .map_err(|e| StorageError::other(e.to_string()))?;

    if target_scope == GrantScopeKind::Global && source_scope == GrantScopeKind::Session {
        let session_keys: Vec<String> = {
            let mut stmt = tx
                .prepare("SELECT grant_key FROM permission_grants")
                .map_err(|e| StorageError::other(e.to_string()))?;
            let rows = stmt
                .query_map([], |row| row.get::<_, String>(0))
                .map_err(|e| StorageError::other(e.to_string()))?;
            let mut keys = Vec::new();
            for row in rows {
                let key = row.map_err(|e| StorageError::other(e.to_string()))?;
                let (scope, _, json) = decode_grant_key(&key);
                if scope == GrantScopeKind::Session && json == source_json {
                    keys.push(key);
                }
            }
            keys
        };
        for key in session_keys {
            tx.execute(
                "DELETE FROM permission_grants WHERE grant_key = ?1",
                params![key],
            )
            .map_err(|e| StorageError::other(e.to_string()))?;
        }
    }

    tx.execute(
        "DELETE FROM permission_grants WHERE grant_key = ?1",
        params![source_key],
    )
    .map_err(|e| StorageError::other(e.to_string()))?;
    tx.execute(
        "INSERT OR IGNORE INTO permission_grants (grant_key, tool, created_at)
         VALUES (?1, ?2, ?3)",
        params![target_key, tool, created_at],
    )
    .map_err(|e| StorageError::other(e.to_string()))?;
    append_audit_in_tx(&tx, audit);
    tx.commit()
        .map_err(|e| StorageError::other(e.to_string()))?;

    Ok(true)
}

/// 删除该会话全部会话级授权（`s:<conversationId>|` 前缀），全局授权不动（I38h §6.2）。
///
/// 与会话删除 / 工作区写入同事务调用；按会话 id 前缀匹配，不按资源路径过滤。
pub fn clear_session_grants(
    conn: &Connection,
    conversation_id: &str,
) -> Result<usize, StorageError> {
    conn.execute(
        "DELETE FROM permission_grants WHERE instr(grant_key, ?1) = 1",
        params![session_prefix(conversation_id)],
    )
    .map_err(|e| StorageError::other(e.to_string()))
}

/// 会话全部清空后删除所有会话级授权（全局授权保留到用户撤销）。
pub fn purge_session_grants(conn: &Connection) -> Result<usize, StorageError> {
    conn.execute(
        "DELETE FROM permission_grants WHERE substr(grant_key, 1, 2) = ?1",
        params![SESSION_PREFIX],
    )
    .map_err(|e| StorageError::other(e.to_string()))
}

/// 按保留期删除 `permission_audit` 的过期行，返回删除行数。
///
/// `retention_days = 0` 表示不清理（与 `result_retention_days` 的「0 = 禁用」一致）。
/// 审计是只追加表，没有删除机制就会随使用时间单调增长；清理只在启动时跑一次，
/// 不做后台定时，避免与工具决策的高频写入争用同一把连接锁。
///
/// `now_millis` 由调用方注入而非内部取时钟：边界行为可在单测里确定性验证。
pub fn cleanup_expired_audit(
    conn: &Connection,
    retention_days: u32,
    now_millis: i64,
) -> Result<usize, StorageError> {
    if retention_days == 0 {
        return Ok(0);
    }
    let cutoff = now_millis.saturating_sub(i64::from(retention_days) * 86_400_000);
    conn.execute(
        "DELETE FROM permission_audit WHERE at_millis < ?1",
        params![cutoff],
    )
    .map_err(|e| StorageError::other(e.to_string()))
}

/// 按 `at_millis` 倒序查询一页审计行。
///
/// `since` 闭区间下界、`until` 闭区间上界；`id DESC` 次级键保证同毫秒多行顺序稳定。
/// `has_more` 靠多取一行判定：`limit` 恰好等于窗口内总数时，前端无法用条数区分。
pub fn query_audit(
    conn: &Connection,
    limit: i64,
    since: Option<i64>,
    until: Option<i64>,
    offset: i64,
) -> Result<AuditPage, StorageError> {
    let mut sql = String::from(
        "SELECT tool, action, resource, outcome, at_millis, conversation_id, turn_id, iteration, source \
         FROM permission_audit",
    );
    let mut bounds: Vec<&str> = Vec::new();
    if since.is_some() {
        bounds.push("at_millis >= ?");
    }
    if until.is_some() {
        bounds.push("at_millis <= ?");
    }
    if !bounds.is_empty() {
        sql.push_str(" WHERE ");
        sql.push_str(&bounds.join(" AND "));
    }
    sql.push_str(" ORDER BY at_millis DESC, id DESC LIMIT ? OFFSET ?");

    let mut args: Vec<i64> = Vec::new();
    if let Some(since_ms) = since {
        args.push(since_ms);
    }
    if let Some(until_ms) = until {
        args.push(until_ms);
    }
    args.push(limit.max(0).saturating_add(1));
    args.push(offset.max(0));

    let mut stmt = conn
        .prepare(&sql)
        .map_err(|e| StorageError::other(e.to_string()))?;
    let rows = stmt
        .query_map(params_from_iter(args.iter()), |row| {
            Ok(AuditRecord {
                tool: row.get(0)?,
                action: row.get(1)?,
                resource: row.get(2)?,
                outcome: row.get(3)?,
                at_millis: row.get(4)?,
                conversation_id: row.get(5)?,
                turn_id: row.get(6)?,
                iteration: row.get(7)?,
                source: row.get(8)?,
            })
        })
        .map_err(|e| StorageError::other(e.to_string()))?;

    let mut entries = Vec::new();
    for row in rows {
        entries.push(row.map_err(|e| StorageError::other(e.to_string()))?);
    }

    let keep = limit.max(0) as usize;
    let has_more = entries.len() > keep;
    entries.truncate(keep);
    Ok(AuditPage { entries, has_more })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::init_db;

    fn temp_conn() -> (Connection, tempfile::TempDir) {
        let dir = tempfile::tempdir().unwrap();
        let conn = init_db(&dir.path().join("audit.db")).unwrap();
        (conn, dir)
    }

    fn insert_grant(conn: &Connection, grant_key: &str) {
        conn.execute(
            "INSERT INTO permission_grants (grant_key, tool, created_at)
             VALUES (?1, 'agent_write', 1)",
            params![grant_key],
        )
        .unwrap();
    }

    fn grant_count(conn: &Connection) -> i64 {
        conn.query_row("SELECT COUNT(*) FROM permission_grants", [], |row| {
            row.get(0)
        })
        .unwrap()
    }

    fn insert_audit(conn: &Connection, at_millis: i64) {
        conn.execute(
            "INSERT INTO permission_audit (tool, action, resource, outcome, at_millis)
             VALUES ('agent_write', 'write', '…/a.txt', 'allowed', ?1)",
            params![at_millis],
        )
        .unwrap();
    }

    fn audit_count(conn: &Connection) -> i64 {
        conn.query_row("SELECT COUNT(*) FROM permission_audit", [], |row| {
            row.get(0)
        })
        .unwrap()
    }

    fn audit(action: &str, resource: &str) -> AuditRecord {
        AuditRecord {
            tool: "grant".to_string(),
            action: action.to_string(),
            resource: resource.to_string(),
            outcome: "allowed".to_string(),
            at_millis: 1,
            conversation_id: None,
            turn_id: None,
            iteration: None,
            source: None,
        }
    }

    /// 撤销单条：删行 + 1 条审计；目标不存在时既不删也不审计。
    #[test]
    fn revoke_writes_audit_only_when_row_was_removed() {
        let (conn, _dir) = temp_conn();
        let key = encode_grant_key("{}", GrantScopeKind::Global, None).unwrap();
        insert_grant(&conn, &key);

        assert!(revoke_grant(&conn, &key, &audit("grant:revoke", "…/a.txt")).unwrap());
        assert_eq!(grant_count(&conn), 0);
        assert_eq!(audit_count(&conn), 1);

        assert!(!revoke_grant(&conn, &key, &audit("grant:revoke", "…/a.txt")).unwrap());
        assert_eq!(audit_count(&conn), 1, "无变更不得再写审计");
    }

    /// 清除全部：空表再清一次不得再写审计。
    #[test]
    fn clear_writes_audit_only_when_rows_were_removed() {
        let (conn, _dir) = temp_conn();
        insert_grant(&conn, "g|{}");
        insert_grant(&conn, "s:conv-1|{}");

        assert_eq!(
            clear_grants(&conn, &audit("grant:clear", "none")).unwrap(),
            2
        );
        assert_eq!(grant_count(&conn), 0);
        assert_eq!(audit_count(&conn), 1);

        assert_eq!(
            clear_grants(&conn, &audit("grant:clear", "none")).unwrap(),
            0
        );
        assert_eq!(audit_count(&conn), 1);
    }

    /// 改作用域：行真的迁到目标键，`created_at` 随行迁移，源行不存在返回 `false`。
    #[test]
    fn scope_change_moves_row_and_keeps_timestamp() {
        let (conn, _dir) = temp_conn();
        insert_grant(&conn, "g|{}");

        let target = encode_grant_key("{}", GrantScopeKind::Session, Some("conv-1")).unwrap();
        assert!(
            move_grant_scope(&conn, "g|{}", &target, &audit("grant:scope", "…/a.txt")).unwrap()
        );

        let stored: (String, i64) = conn
            .query_row(
                "SELECT grant_key, created_at FROM permission_grants",
                [],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .unwrap();
        assert_eq!(stored, (target, 1));
        assert_eq!(audit_count(&conn), 1);

        assert!(
            !move_grant_scope(&conn, "g|{}", "s:x|{}", &audit("grant:scope", "…/a.txt")).unwrap()
        );
        assert_eq!(audit_count(&conn), 1);
    }

    /// 会话级 → 全局：同键的其它会话行被一并删除，避免同键多行。
    #[test]
    fn upgrading_to_global_drops_sibling_session_rows() {
        let (conn, _dir) = temp_conn();
        insert_grant(&conn, "s:c1|{}");
        insert_grant(&conn, "s:c2|{}");

        assert!(
            move_grant_scope(&conn, "s:c1|{}", "g|{}", &audit("grant:scope", "…/a.txt")).unwrap()
        );

        let keys: Vec<String> = {
            let mut stmt = conn
                .prepare("SELECT grant_key FROM permission_grants")
                .unwrap();
            stmt.query_map([], |row| row.get(0))
                .unwrap()
                .map(|row| row.unwrap())
                .collect()
        };
        assert_eq!(keys, vec!["g|{}".to_string()]);
    }

    /// 会话级前缀必须带 `|` 边界，不能误删 `c10`。
    #[test]
    fn clear_session_grants_respects_id_boundary() {
        let (conn, _dir) = temp_conn();
        insert_grant(&conn, "s:c1|{}");
        insert_grant(&conn, "s:c10|{}");
        insert_grant(&conn, "g|{}");

        assert_eq!(clear_session_grants(&conn, "c1").unwrap(), 1);
        let remaining: Vec<String> = {
            let mut stmt = conn
                .prepare("SELECT grant_key FROM permission_grants ORDER BY grant_key")
                .unwrap();
            stmt.query_map([], |row| row.get(0))
                .unwrap()
                .map(|row| row.unwrap())
                .collect()
        };
        assert_eq!(remaining, vec!["g|{}".to_string(), "s:c10|{}".to_string()]);
    }

    /// 全量清空会话后只删会话级授权，全局授权保留。
    #[test]
    fn purge_session_grants_keeps_global_rows() {
        let (conn, _dir) = temp_conn();
        insert_grant(&conn, "s:c1|{}");
        insert_grant(&conn, "g|{}");

        assert_eq!(purge_session_grants(&conn).unwrap(), 1);
        assert_eq!(grant_count(&conn), 1);
    }

    /// `0` 是「不清理」而不是「删光」：与 `result_retention_days` 的约定一致。
    #[test]
    fn zero_retention_keeps_everything() {
        let (conn, _dir) = temp_conn();
        insert_audit(&conn, 0);
        assert_eq!(
            cleanup_expired_audit(&conn, 0, 10_000_000_000_000).unwrap(),
            0
        );
        assert_eq!(audit_count(&conn), 1);
    }

    /// 边界行（恰好 `retention_days` 天前）必须保留：判据是严格早于截断点。
    #[test]
    fn deletes_rows_older_than_cutoff_and_keeps_boundary() {
        let (conn, _dir) = temp_conn();
        let day = 86_400_000i64;
        let now = 100 * day;
        insert_audit(&conn, now - 91 * day);
        insert_audit(&conn, now - 90 * day);
        insert_audit(&conn, now);

        assert_eq!(cleanup_expired_audit(&conn, 90, now).unwrap(), 1);
        assert_eq!(audit_count(&conn), 2);
    }

    /// 分页：多取一行判 `has_more`，`since` / `until` 为闭区间。
    #[test]
    fn query_audit_reports_has_more_and_bounds() {
        let (conn, _dir) = temp_conn();
        for at in 100..=104 {
            insert_audit(&conn, at);
        }

        let page = query_audit(&conn, 2, None, None, 0).unwrap();
        assert_eq!(page.entries.len(), 2);
        assert!(page.has_more);
        assert_eq!(page.entries[0].at_millis, 104);

        let bounded = query_audit(&conn, 10, Some(101), Some(103), 0).unwrap();
        assert_eq!(bounded.entries.len(), 3);
        assert!(!bounded.has_more);

        let tail = query_audit(&conn, 10, None, None, 3).unwrap();
        assert_eq!(tail.entries.len(), 2);
        assert!(!tail.has_more);
    }
}
