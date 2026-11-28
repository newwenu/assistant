use assistant_storage::ops::permission::{self, AuditRecord, GrantScopeKind};
use assistant_tools::{
    ApprovalKey, AuditEntry, AuditOutcome, GrantScope, PermissionAuditStore, PermissionGrantStore,
};
use async_trait::async_trait;
use rusqlite::Connection;
use tauri::Manager;

fn with_conn<T>(
    app: &tauri::AppHandle,
    f: impl FnOnce(&Connection) -> Result<T, String>,
) -> Result<T, String> {
    let state = app.state::<crate::db_state::DbState>();
    let conn = state.0.lock().map_err(|e| e.to_string())?;
    f(&conn)
}

fn grant_key_json(key: &ApprovalKey) -> Result<String, String> {
    serde_json::to_string(key).map_err(|e| e.to_string())
}

/// `GrantScope`（工具侧契约）→ 存储侧作用域：只做类型翻译，编码规则在 `ops::permission`。
fn scope_kind(scope: GrantScope) -> GrantScopeKind {
    match scope {
        GrantScope::Global => GrantScopeKind::Global,
        GrantScope::Session => GrantScopeKind::Session,
    }
}

fn scope_from_kind(kind: GrantScopeKind) -> GrantScope {
    match kind {
        GrantScopeKind::Global => GrantScope::Global,
        GrantScopeKind::Session => GrantScope::Session,
    }
}

/// 按作用域编码存储主键：编码规则与 SQL 同处 `ops::permission`（G1）。
pub(crate) fn encode_grant_key(
    json: &str,
    scope: GrantScope,
    conversation_id: Option<&str>,
) -> Result<String, String> {
    permission::encode_grant_key(json, scope_kind(scope), conversation_id)
        .map_err(|e| e.to_string())
}

/// 解析存储主键的「作用域前缀 + 键 JSON」。
///
/// 历史无前缀行按 `global` 兼容读取，不迁移、不改写。
pub(crate) fn decode_grant_key(raw: &str) -> (GrantScope, Option<&str>, &str) {
    let (kind, conversation_id, json) = permission::decode_grant_key(raw);
    (scope_from_kind(kind), conversation_id, json)
}

pub(crate) fn outcome_str(outcome: AuditOutcome) -> &'static str {
    match outcome {
        AuditOutcome::Allowed => "allowed",
        AuditOutcome::GrantHit => "grantHit",
        AuditOutcome::Denied => "denied",
        AuditOutcome::Approved => "approved",
        AuditOutcome::SessionApproved => "sessionApproved",
        AuditOutcome::AlwaysApproved => "alwaysApproved",
        AuditOutcome::Rejected => "rejected",
        AuditOutcome::TimedOut => "timedOut",
        AuditOutcome::ValidateRejected => "validateRejected",
        AuditOutcome::IntentError => "intentError",
        AuditOutcome::Bypassed => "bypassed",
    }
}

/// 授权缓存的生产实现：`permission_grants` 主键带作用域前缀（见 [`encode_grant_key`]）。
/// 读失败一律视为「未授权」（fail-closed），交由网关走审批。
pub struct DbPermissionGrantStore {
    app: tauri::AppHandle,
}

impl DbPermissionGrantStore {
    pub fn new(app: tauri::AppHandle) -> Self {
        Self { app }
    }
}

#[async_trait]
impl PermissionGrantStore for DbPermissionGrantStore {
    async fn is_granted(&self, key: &ApprovalKey, conversation_id: Option<&str>) -> bool {
        let json = match grant_key_json(key) {
            Ok(json) => json,
            Err(e) => {
                log::warn!("permission grant key serialize failed: {e}");
                return false;
            }
        };
        let Ok(global) = encode_grant_key(&json, GrantScope::Global, None) else {
            log::warn!("permission global grant key encode failed");
            return false;
        };
        let session = conversation_id
            .and_then(|id| encode_grant_key(&json, GrantScope::Session, Some(id)).ok())
            .unwrap_or_default();
        match with_conn(&self.app, |conn| {
            permission::is_granted(conn, &global, &session).map_err(|e| e.to_string())
        }) {
            Ok(granted) => granted,
            Err(e) => {
                log::warn!("permission grant lookup failed: {e}");
                false
            }
        }
    }

    async fn save_grant(
        &self,
        key: &ApprovalKey,
        scope: GrantScope,
        conversation_id: Option<&str>,
    ) -> Result<(), String> {
        let json = grant_key_json(key)?;
        let grant_key = encode_grant_key(&json, scope, conversation_id)?;
        let tool = key.tool.clone();
        with_conn(&self.app, |conn| {
            permission::save_grant(
                conn,
                &grant_key,
                &tool,
                chrono::Utc::now().timestamp_millis(),
            )
            .map_err(|e| e.to_string())
        })
    }
}

/// 审计的生产实现：`permission_audit` 只追加，不更新；过期行由启动清理按
/// `audit_retention_days` 删除（`0` 表示不清理）。
pub struct DbPermissionAuditStore {
    app: tauri::AppHandle,
}

impl DbPermissionAuditStore {
    pub fn new(app: tauri::AppHandle) -> Self {
        Self { app }
    }
}

#[async_trait]
impl PermissionAuditStore for DbPermissionAuditStore {
    async fn log_decision(&self, entry: AuditEntry) -> Result<(), String> {
        let outcome = outcome_str(entry.outcome);
        let source = entry.source.map(|value| value.as_str());
        let record = AuditRecord {
            tool: entry.tool,
            action: entry.action,
            resource: entry.resource,
            outcome: outcome.to_string(),
            at_millis: entry.at_millis,
            conversation_id: entry.conversation_id,
            turn_id: entry.turn_id,
            iteration: entry.iteration,
            source: source.map(str::to_string),
        };
        with_conn(&self.app, |conn| {
            permission::append_audit(conn, &record).map_err(|e| e.to_string())
        })
    }
}
