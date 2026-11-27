mod common;

use std::fs;
use std::path::Path;

use assistant_crypto::error::VaultError;
use assistant_crypto::vault_crypto::types::CipherAlgorithm;
use assistant_vault::audit::{query_log, AuditEvent};
use assistant_vault::biometric::BiometricKeyStore;
use assistant_vault::dto::VaultEntryCreate;
use assistant_vault::security_db::SecurityDbState;
use assistant_vault::types::VaultCategory;
use assistant_vault::vault_file::VaultFileManager;
use common::{cleanup, initialize_at, repo_for, temp_db_path, STRONG_PW};
use sha2::{Digest, Sha256};

const NEW_PW: &str = "N3w#P@ssw0rd!2026";

fn sample_entry() -> VaultEntryCreate {
    VaultEntryCreate {
        category: VaultCategory::Login,
        title: "GitHub".to_string(),
        username: Some("octocat".to_string()),
        url: Some("https://github.com".to_string()),
        password: Some("ghp_supersecret123".to_string()),
        notes: Some("Personal account".to_string()),
        totp: None,
        tags: vec!["dev".to_string()],
        custom_fields: Vec::new(),
        is_favorite: true,
    }
}

fn setup(path: &Path) -> (SecurityDbState, VaultFileManager) {
    let db = SecurityDbState::new(path.to_str().unwrap());
    let repo = repo_for(path);
    assistant_vault::lifecycle::initialize(&db, &repo, STRONG_PW).unwrap();
    db.create_entry(sample_entry(), CipherAlgorithm::Aes256Gcm)
        .unwrap();
    (db, repo)
}

fn db_events(db: &SecurityDbState) -> Vec<String> {
    let guard = db.get_conn().unwrap();
    let conn = guard.as_ref().unwrap();
    query_log(conn, 1000, None, None)
        .unwrap()
        .into_iter()
        .map(|entry| entry.event_type)
        .collect()
}

fn audit_rows(db: &SecurityDbState, event: &str) -> Vec<(Option<String>, i64)> {
    let guard = db.get_conn().unwrap();
    let conn = guard.as_ref().unwrap();
    query_log(conn, 1000, None, Some(&[event.to_string()]))
        .unwrap()
        .into_iter()
        .map(|entry| (entry.detail, entry.timestamp))
        .collect()
}

fn event_details(db: &SecurityDbState, event: &str) -> Vec<Option<String>> {
    audit_rows(db, event)
        .into_iter()
        .map(|(detail, _)| detail)
        .collect()
}

fn db_file_hash(path: &Path) -> String {
    hex::encode(Sha256::digest(fs::read(path).unwrap()))
}

fn legacy_jsonl_rows(db: &SecurityDbState) -> i64 {
    let guard = db.get_conn().unwrap();
    guard
        .as_ref()
        .unwrap()
        .query_row(
            "SELECT COUNT(*) FROM security_audit_log WHERE id LIKE 'jsonl-%'",
            [],
            |row| row.get(0),
        )
        .unwrap()
}

/// T-A1：锁库期事件只进内存 pending，解锁后落库，且时间戳是事件发生时刻（INV3 / V3）。
#[test]
fn t_a1_locked_events_flush_on_unlock_with_event_time() {
    let path = temp_db_path();
    let (db, repo) = setup(&path);

    db.lock().unwrap();
    let before = db_file_hash(&path);

    db.record_locked_event(AuditEvent::RecoveryExportUsed, Some("1"));
    let recorded_at = chrono::Utc::now().timestamp_millis();

    assert_eq!(db_file_hash(&path), before, "锁库期审计不得写 security.db");

    std::thread::sleep(std::time::Duration::from_millis(30));
    assistant_vault::lifecycle::unlock(&db, &repo, STRONG_PW).unwrap();

    let rows = audit_rows(&db, "recovery_export_used");
    assert_eq!(rows.len(), 1, "解锁必须把 pending 落成一条认证行");
    assert_eq!(rows[0].0.as_deref(), Some("1"));
    assert!(
        rows[0].1 <= recorded_at,
        "时间戳必须是事件发生时刻，而不是 flush 时刻: {} > {}",
        rows[0].1,
        recorded_at
    );

    // V2 / INV3：同一场景下磁盘不得出现任何审计产物（目录或文件）。
    let parent = path.parent().unwrap();
    assert!(
        !parent.join("audit").exists(),
        "锁库期事件不得创建 security/audit 目录"
    );
    let jsonl_files: Vec<_> = fs::read_dir(parent)
        .unwrap()
        .filter_map(|e| e.ok())
        .filter(|e| {
            e.file_name()
                .to_str()
                .is_some_and(|n| n.contains("audit") || n.ends_with(".jsonl"))
        })
        .collect();
    assert!(jsonl_files.is_empty(), "磁盘不得残留任何审计文件产物");

    cleanup(&path);
}

/// T-A2：导出恢复纸面 → 库内有 `recovery_key_exported`（L1 即时写）。
#[test]
fn t_a2_export_recovery_key_writes_db_row() {
    let path = temp_db_path();
    let (db, repo) = setup(&path);

    assistant_vault::lifecycle::export_recovery_key(&db, &repo, STRONG_PW).unwrap();

    assert!(db_events(&db).contains(&"recovery_key_exported".to_string()));

    cleanup(&path);
}

/// T-A3：改密 → 库内有 `master_password_change`，且没有 `recovery_key_invalidated`。
#[test]
fn t_a3_change_password_writes_db_without_invalidated() {
    let path = temp_db_path();
    let (db, repo) = setup(&path);

    db.change_master_password(&repo, STRONG_PW, NEW_PW).unwrap();

    let db_log = db_events(&db);
    assert!(db_log.contains(&"master_password_change".to_string()));
    assert!(!db_log.contains(&"recovery_key_invalidated".to_string()));

    cleanup(&path);
}

/// T-A4：轮换数据密钥 → 库内有 `dek_rotated`。
#[test]
fn t_a4_rotate_dek_writes_db_row() {
    let path = temp_db_path();
    let (db, repo) = setup(&path);

    let rotated = assistant_vault::lifecycle::rotate_dek(&db, &repo, &EmptyKeyStore).unwrap();
    assert_eq!(rotated.dek_version, 2);

    assert!(db_events(&db).contains(&"dek_rotated".to_string()));

    db.lock().unwrap();
    cleanup(&path);
}

/// 空 keystore：`rotate_dek` 第 1 步删除 `vault-payload`，不存在即视为成功。
struct EmptyKeyStore;

impl BiometricKeyStore for EmptyKeyStore {
    fn is_available(&self) -> Result<bool, VaultError> {
        Ok(true)
    }
    fn set_key(&self, _key_id: &str, _data: &[u8]) -> Result<(), VaultError> {
        Ok(())
    }
    fn get_key(&self, key_id: &str) -> Result<Vec<u8>, VaultError> {
        Err(VaultError::BiometricFailed(format!("missing {}", key_id)))
    }
    fn delete_key(&self, _key_id: &str) -> Result<(), VaultError> {
        Ok(())
    }
    fn has_key(&self, _key_id: &str) -> Result<bool, VaultError> {
        Ok(false)
    }
    fn request_signature(&self, _key_id: &str) -> Result<Vec<u8>, VaultError> {
        Err(VaultError::BiometricFailed("no signature".to_string()))
    }
    fn acl_satisfied(&self) -> Result<bool, VaultError> {
        Ok(true)
    }
}

/// 生物识别解锁失败 → `biometric_failed{reason}` 进 pending，解锁后按原因聚合成一行。
struct FailingKeyStore {
    sig_hash: Vec<u8>,
}

impl FailingKeyStore {
    fn new() -> Self {
        let stored = Sha256::digest(b"other-signature");
        Self {
            sig_hash: hex::encode(stored).into_bytes(),
        }
    }
}

impl BiometricKeyStore for FailingKeyStore {
    fn is_available(&self) -> Result<bool, VaultError> {
        Ok(true)
    }
    fn set_key(&self, _key_id: &str, _data: &[u8]) -> Result<(), VaultError> {
        Ok(())
    }
    fn get_key(&self, key_id: &str) -> Result<Vec<u8>, VaultError> {
        match key_id {
            "vault-payload" => Ok(b"not-a-valid-blob".to_vec()),
            "vault-sig-hash" => Ok(self.sig_hash.clone()),
            "vault-wrapping-key" => Ok(b"zz".to_vec()),
            _ => Err(VaultError::BiometricFailed("missing".to_string())),
        }
    }
    fn delete_key(&self, _key_id: &str) -> Result<(), VaultError> {
        Ok(())
    }
    fn has_key(&self, _key_id: &str) -> Result<bool, VaultError> {
        Ok(true)
    }
    fn request_signature(&self, _key_id: &str) -> Result<Vec<u8>, VaultError> {
        Ok(b"attacker-signature".to_vec())
    }
}

#[test]
fn t_a5_biometric_failure_is_aggregated_on_unlock() {
    let path = temp_db_path();
    let (db, repo) = setup(&path);
    db.lock().unwrap();

    assert!(db.unlock_biometric(&repo, &FailingKeyStore::new()).is_err());
    assert!(db.is_locked());

    let expected_reason = if cfg!(target_os = "windows") {
        "sig_changed"
    } else {
        "wrapping_key_len"
    };

    assistant_vault::lifecycle::unlock(&db, &repo, STRONG_PW).unwrap();

    let rows = audit_rows(&db, "biometric_failed");
    assert_eq!(rows.len(), 1, "同一失败原因必须聚合成一行");
    assert_eq!(
        rows[0].0.as_deref(),
        Some(format!("{expected_reason}:1").as_str())
    );

    cleanup(&path);
}

/// T-A6：重置仓库 → pending 里的 `vault_repository_reset` 在下一次初始化时落库（V4）。
#[test]
fn t_a6_repository_reset_flushes_on_next_init() {
    let path = temp_db_path();
    let (db, _repo) = setup(&path);
    db.lock().unwrap();

    let vault_dir = path.parent().unwrap().join("vault");
    let targets = vec![
        vault_dir.join(".vault-meta"),
        path.to_path_buf(),
        vault_dir.join("entries"),
    ];
    assistant_vault::lifecycle::reset_repository(&db, &EmptyKeyStore, &targets).unwrap();
    assert!(!path.exists(), "重置必须删除旧库");

    initialize_at(&db, STRONG_PW);

    let rows = audit_rows(&db, "vault_repository_reset");
    assert_eq!(rows.len(), 1, "新库初始化必须消费 pending 里的重置事件");
    assert_eq!(rows[0].0, None);

    cleanup(&path);
}

/// T-A7：锁库期连续 N 次解锁失败 → 解锁后只有一行 `wrong_password:N`（V1）。
#[test]
fn t_a7_unlock_failures_aggregate_into_one_row() {
    let path = temp_db_path();
    let (db, repo) = setup(&path);
    db.lock().unwrap();

    for _ in 0..3 {
        db.record_locked_event(AuditEvent::VaultUnlockFailed, Some("wrong_password"));
    }

    assistant_vault::lifecycle::unlock(&db, &repo, STRONG_PW).unwrap();

    let rows = audit_rows(&db, "vault_unlock_failed");
    assert_eq!(rows.len(), 1, "N 次失败必须聚合成一条");
    assert_eq!(rows[0].0.as_deref(), Some("wrong_password:3"));

    cleanup(&path);
}

/// T-A8：不同失败原因分别聚合，不同原因不得合并（聚合键是原因）。
#[test]
fn t_a8_biometric_failures_aggregate_per_reason() {
    let path = temp_db_path();
    let (db, repo) = setup(&path);
    db.lock().unwrap();

    db.record_locked_event(AuditEvent::BiometricFailed, Some("sig_changed"));
    db.record_locked_event(AuditEvent::BiometricFailed, Some("sig_changed"));
    db.record_locked_event(AuditEvent::BiometricFailed, Some("payload_len"));

    assistant_vault::lifecycle::unlock(&db, &repo, STRONG_PW).unwrap();

    let details = event_details(&db, "biometric_failed");
    assert_eq!(details.len(), 2, "两个原因各一行");
    assert!(details
        .iter()
        .any(|d| d.as_deref() == Some("sig_changed:2")));
    assert!(details
        .iter()
        .any(|d| d.as_deref() == Some("payload_len:1")));

    cleanup(&path);
}

/// T-A9：SSH 批量移除溢出 → 16 条指纹 + 1 条 `dropped:4`，丢最旧（V6 / INV3）。
#[test]
fn t_a9_ssh_pending_overflow_keeps_newest_and_reports_dropped() {
    let path = temp_db_path();
    let (db, repo) = setup(&path);
    db.lock().unwrap();

    for index in 0..20 {
        db.record_locked_event(
            AuditEvent::SshKeyRemoved,
            Some(&format!("SHA256:fp-{index}")),
        );
    }

    assistant_vault::lifecycle::unlock(&db, &repo, STRONG_PW).unwrap();

    let rows = audit_rows(&db, "ssh_key_removed");
    assert_eq!(rows.len(), 17, "16 条指纹 + 1 条丢弃计数");
    let dropped: Vec<&str> = rows
        .iter()
        .filter_map(|(detail, _)| detail.as_deref())
        .filter(|detail| detail.starts_with("dropped:"))
        .collect();
    assert_eq!(dropped, vec!["dropped:4"], "溢出必须显式写出丢弃数");

    let fingerprints: Vec<&str> = rows
        .iter()
        .filter_map(|(detail, _)| detail.as_deref())
        .filter(|detail| detail.starts_with("SHA256:"))
        .collect();
    assert_eq!(fingerprints.len(), 16);
    assert!(fingerprints.contains(&"SHA256:fp-19"), "最新一条必须保留");
    assert!(!fingerprints.contains(&"SHA256:fp-0"), "溢出必须丢最旧");

    cleanup(&path);
}

/// T-A10：one-shot 队列溢出同样丢最旧并写丢弃计数（上限与 SSH 独立）。
#[test]
fn t_a10_one_shot_pending_overflow_reports_dropped() {
    let path = temp_db_path();
    let (db, repo) = setup(&path);
    db.lock().unwrap();

    for index in 0..20 {
        db.record_locked_event(AuditEvent::RecoveryExportUsed, Some(&index.to_string()));
    }

    assistant_vault::lifecycle::unlock(&db, &repo, STRONG_PW).unwrap();

    let rows = audit_rows(&db, "recovery_export_used");
    assert_eq!(rows.len(), 17, "16 条事件 + 1 条丢弃计数");
    assert!(
        rows.iter()
            .any(|(detail, _)| detail.as_deref() == Some("dropped:4")),
        "丢弃数必须显式落库"
    );
    assert!(
        rows.iter()
            .any(|(detail, _)| detail.as_deref() == Some("19")),
        "最新一条必须保留"
    );

    cleanup(&path);
}

/// T-A11：flush 失败 → 整批回滚、pending 保留，下次解锁重写，表内不出现半批行（V7）。
#[test]
fn t_a11_flush_failure_keeps_pending_for_retry() {
    let path = temp_db_path();
    let (db, repo) = setup(&path);

    {
        let guard = db.get_conn().unwrap();
        guard
            .as_ref()
            .unwrap()
            .execute("DROP TABLE security_audit_log", [])
            .unwrap();
    }

    db.lock().unwrap();
    db.record_locked_event(AuditEvent::RecoveryExportUsed, Some("1"));

    assistant_vault::lifecycle::unlock(&db, &repo, STRONG_PW).unwrap();

    {
        let guard = db.get_conn().unwrap();
        let conn = guard.as_ref().unwrap();
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS security_audit_log (
                 id TEXT PRIMARY KEY,
                 event_type TEXT NOT NULL,
                 detail TEXT,
                 timestamp INTEGER NOT NULL
             );",
        )
        .unwrap();
        let rows: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM security_audit_log WHERE event_type = 'recovery_export_used'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(rows, 0, "flush 失败不得写入半批行");
    }

    db.lock().unwrap();
    assistant_vault::lifecycle::unlock(&db, &repo, STRONG_PW).unwrap();

    let rows = audit_rows(&db, "recovery_export_used");
    assert_eq!(rows.len(), 1, "pending 必须保留到下一次 flush 成功");
    assert_eq!(rows[0].0.as_deref(), Some("1"));

    cleanup(&path);
}

/// T-A12：升级迁移一次性删除 `security/audit` 与 `jsonl-` 历史行，且幂等（V10 / V15）。
#[test]
fn t_a12_legacy_audit_is_migrated_once() {
    let path = temp_db_path();
    let (db, repo) = setup(&path);

    let legacy_dir = path.parent().unwrap().join("audit");
    fs::create_dir_all(&legacy_dir).unwrap();
    fs::write(legacy_dir.join("audit-20200101.jsonl"), "{}\n").unwrap();
    {
        let guard = db.get_conn().unwrap();
        guard
            .as_ref()
            .unwrap()
            .execute(
                "INSERT INTO security_audit_log (id, event_type, detail, timestamp) \
                 VALUES ('jsonl-1-2-3', 'vault_unlock', NULL, 1)",
                [],
            )
            .unwrap();
    }
    assert_eq!(legacy_jsonl_rows(&db), 1);

    db.lock().unwrap();
    assistant_vault::lifecycle::unlock(&db, &repo, STRONG_PW).unwrap();

    assert_eq!(legacy_jsonl_rows(&db), 0, "迁移必须删除 jsonl- 历史行");
    assert!(!legacy_dir.exists(), "迁移必须删除遗留明文目录");

    db.lock().unwrap();
    assistant_vault::lifecycle::unlock(&db, &repo, STRONG_PW).unwrap();

    assert_eq!(legacy_jsonl_rows(&db), 0, "第二次迁移必须无副作用");
    assert!(!legacy_dir.exists(), "迁移不得重建明文目录");

    cleanup(&path);
}

/// T-A13：保留期清扫边界 —— `0` 不删、边界行保留、只删窗口外（INV8 / V8）。
#[test]
fn t_a13_retention_sweep_boundaries() {
    let path = temp_db_path();
    let (db, _repo) = setup(&path);
    let now = 1_000_000_000_000i64;
    const DAY: i64 = 86_400_000;

    {
        let guard = db.get_conn().unwrap();
        let conn = guard.as_ref().unwrap();
        for (id, timestamp) in [
            ("outside", now - 2 * DAY),
            ("edge", now - DAY),
            ("inside", now - DAY + 1),
        ] {
            conn.execute(
                "INSERT INTO security_audit_log (id, event_type, detail, timestamp) \
                 VALUES (?1, 'vault_lock', 'user', ?2)",
                rusqlite::params![id, timestamp],
            )
            .unwrap();
        }
    }

    let guard = db.get_conn().unwrap();
    let conn = guard.as_ref().unwrap();

    assert_eq!(
        assistant_vault::audit::sweep_audit_retention(conn, now, 0).unwrap(),
        0,
        "retention_days == 0 必须完全禁用清扫"
    );

    assert_eq!(
        assistant_vault::audit::sweep_audit_retention(conn, now, 1).unwrap(),
        1,
        "只删窗口外的 1 行"
    );
    let remaining: Vec<String> = conn
        .prepare("SELECT id FROM security_audit_log ORDER BY id")
        .unwrap()
        .query_map([], |row| row.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    assert!(
        remaining.contains(&"edge".to_string()),
        "边界行（timestamp == cutoff）必须保留"
    );
    assert!(remaining.contains(&"inside".to_string()));
    assert!(!remaining.contains(&"outside".to_string()));

    drop(guard);
    cleanup(&path);
}

/// T-A14：解锁触发的清扫按「当前时间减保留期」判定，不引入策略生效时刻（X7）。
#[test]
fn t_a14_unlock_sweeps_rows_outside_retention_window() {
    let path = temp_db_path();
    let (db, repo) = setup(&path);
    db.set_audit_retention_days(1);

    let old_at = chrono::Utc::now().timestamp_millis() - 2 * 86_400_000;
    {
        let guard = db.get_conn().unwrap();
        guard
            .as_ref()
            .unwrap()
            .execute(
                "INSERT INTO security_audit_log (id, event_type, detail, timestamp) \
                 VALUES ('stale', 'vault_lock', 'user', ?1)",
                rusqlite::params![old_at],
            )
            .unwrap();
    }

    db.lock().unwrap();
    assistant_vault::lifecycle::unlock(&db, &repo, STRONG_PW).unwrap();

    let guard = db.get_conn().unwrap();
    let stale: i64 = guard
        .as_ref()
        .unwrap()
        .query_row(
            "SELECT COUNT(*) FROM security_audit_log WHERE id = 'stale'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(stale, 0, "解锁后必须清扫窗口外的历史行，不得空转");
    drop(guard);

    cleanup(&path);
}

/// T-A15：审计内容不含密钥、口令、恢复码（INV4）。
#[test]
fn t_a15_no_secrets_in_audit() {
    let path = temp_db_path();
    let (db, repo) = setup(&path);

    let exported = assistant_vault::lifecycle::export_recovery_key(&db, &repo, STRONG_PW).unwrap();
    db.change_master_password(&repo, STRONG_PW, NEW_PW).unwrap();

    let guard = db.get_conn().unwrap();
    let mut blob = String::new();
    for entry in query_log(guard.as_ref().unwrap(), 1000, None, None).unwrap() {
        blob.push_str(&entry.event_type);
        blob.push('|');
        blob.push_str(entry.detail.as_deref().unwrap_or(""));
        blob.push('\n');
    }

    assert!(!blob.contains(&exported.paper_key));
    assert!(!blob.contains(STRONG_PW));
    assert!(!blob.contains(NEW_PW));
    assert!(!blob.contains("ghp_supersecret123"));

    drop(guard);
    cleanup(&path);
}

/// T-A16：明文出口审计用路径摘要，不含明文路径。
#[test]
fn t_a16_export_detail_uses_path_digest() {
    use assistant_vault::audit::{parse_detail, path_digest, ParsedDetail};

    let path = "/home/user/Downloads/vault-export.csv";
    let digest = path_digest(path);
    assert_eq!(digest.len(), 64);
    assert!(digest.chars().all(|c| c.is_ascii_hexdigit()));
    assert!(!digest.contains("Downloads"));

    let detail = format!("csv:1:{}", digest);
    assert!(!detail.contains(path));
    assert!(
        matches!(
            parse_detail(&detail),
            ParsedDetail::Export {
                count: 1,
                failed: false,
                ..
            }
        ),
        "导出 detail 必须落在文法形态内"
    );
}

/// 规格 §2.7.2：全部事件变体的 Display 串互不相同（词表唯一）。
#[test]
fn audit_event_names_unique() {
    let names: Vec<String> = assistant_vault::audit::ALL_EVENTS
        .iter()
        .map(|e| e.to_string())
        .collect();
    let mut deduped = names.clone();
    deduped.sort();
    deduped.dedup();
    assert_eq!(
        names.len(),
        deduped.len(),
        "duplicate audit event names: {:?}",
        names
    );
    assert!(
        names.iter().all(|n| !n.is_empty() && n.is_ascii()),
        "event names must be ascii: {:?}",
        names
    );
}

/// 规格 §2.6：查询接口参数化 + 同毫秒稳定次级排序 + limit 夹取。
#[test]
fn t_a20_query_log_filters_and_orders_deterministically() {
    let path = temp_db_path();
    let (db, _repo) = setup(&path);
    let at = chrono::Utc::now().timestamp_millis() + 86_400_000;

    {
        let guard = db.get_conn().unwrap();
        let conn = guard.as_ref().unwrap();
        for id in ["same-1", "same-2", "same-3"] {
            conn.execute(
                "INSERT INTO security_audit_log (id, event_type, detail, timestamp) \
                 VALUES (?1, 'vault_unlock', NULL, ?2)",
                rusqlite::params![id, at],
            )
            .unwrap();
        }
        conn.execute(
            "INSERT INTO security_audit_log (id, event_type, detail, timestamp) \
             VALUES ('older', 'vault_lock', 'manual', ?1)",
            rusqlite::params![at - 1],
        )
        .unwrap();
    }

    let guard = db.get_conn().unwrap();
    let conn = guard.as_ref().unwrap();

    let all = query_log(conn, 100, None, None).unwrap();
    let same_ms: Vec<&str> = all
        .iter()
        .filter(|entry| entry.timestamp == at)
        .map(|entry| entry.id.as_str())
        .collect();
    assert_eq!(
        same_ms,
        vec!["same-3", "same-2", "same-1"],
        "同毫秒多条必须按 id 降序稳定排列，否则翻页会重复或漏项"
    );

    let since = query_log(conn, 100, Some(at), None).unwrap();
    assert_eq!(since.len(), 3, "since 必须为闭区间下界");

    let filtered = query_log(conn, 100, None, Some(&["vault_lock".to_string()])).unwrap();
    assert_eq!(filtered.len(), 1);
    assert_eq!(filtered[0].id, "older");

    let empty = query_log(conn, 100, None, Some(&[])).unwrap();
    assert_eq!(empty.len(), all.len(), "空事件集合必须按不过滤处理");

    let clamped = assistant_vault::audit::clamp_query_limit(Some(-1));
    assert_eq!(clamped, 100, "非正 limit 必须回落到默认值");
    assert_eq!(assistant_vault::audit::clamp_query_limit(Some(9999)), 500);
    assert_eq!(assistant_vault::audit::clamp_query_limit(None), 100);

    drop(guard);
    cleanup(&path);
}

/// 规格 §2.4（F14）：`{label}:{n}` 与 `{entryId}:{n}` 必须按首段是否 UUID 区分。
#[test]
fn t_a31_label_count_is_distinguished_from_entry_count() {
    use assistant_vault::audit::{parse_detail, ParsedDetail};

    let label = parse_detail("wrong_password:3");
    assert!(
        matches!(label, ParsedDetail::LabelCount { ref label, count: 3 } if label == "wrong_password"),
        "聚合计数必须解析为标签 · 计数: {label:?}"
    );
    assert!(
        !matches!(label, ParsedDetail::EntryCount { .. }),
        "标签形态不得复用 entryCount（否则显示成未知条目）"
    );

    let reason = parse_detail("payload_len:2");
    assert!(
        matches!(reason, ParsedDetail::LabelCount { ref label, count: 2 } if label == "payload_len"),
        "生物识别失败原因同样走标签 · 计数: {reason:?}"
    );

    let unknown = parse_detail("unknown:2");
    assert!(
        matches!(unknown, ParsedDetail::LabelCount { ref label, count: 2 } if label == "unknown"),
        "哨兵首段不是 UUID，只能走标签 · 计数: {unknown:?}"
    );

    let entry = parse_detail(&format!("{}:3", SAMPLE_ID));
    assert!(
        matches!(
            entry,
            ParsedDetail::EntryCount {
                entry_id: Some(_),
                count: 3
            }
        ),
        "UUID 首段必须优先走 entryCount: {entry:?}"
    );
}

/// 规格 §2.4 消歧规则：detail → entryId 必须按段数与首段封闭标签有序匹配。
#[test]
fn t_a21_detail_entry_id_follows_disambiguation_rules() {
    use assistant_vault::audit::detail_entry_id;

    let id = "11111111-1111-4111-8111-111111111111";
    assert_eq!(detail_entry_id(id).as_deref(), Some(id));
    assert_eq!(
        detail_entry_id(&format!("{}@remote", id)).as_deref(),
        Some(id)
    );
    assert_eq!(
        detail_entry_id(&format!("{}@HEAD@{{1}}", id)).as_deref(),
        Some(id),
        "suffix 自身含 @ 时必须按首个 @ 切分"
    );
    assert_eq!(
        detail_entry_id(&format!("totp:{}", id)).as_deref(),
        Some(id)
    );
    assert_eq!(detail_entry_id(&format!("{}:3", id)).as_deref(), Some(id));
    assert_eq!(
        detail_entry_id(&format!(
            "conflict:{}:local:password:{}",
            id,
            "0".repeat(64)
        ))
        .as_deref(),
        Some(id)
    );
    assert_eq!(
        detail_entry_id("conflict:a:b:c"),
        None,
        "畸形冲突行不得退化"
    );
    assert_eq!(detail_entry_id("json:3:deadbeef"), None);
    assert_eq!(detail_entry_id("csv:3:deadbeef:failed"), None);
    assert_eq!(detail_entry_id("manual"), None);
    assert_eq!(detail_entry_id("unknown"), None, "哨兵值不对应真实条目");
}

/// 规格 §2.4：冲突揭示 detail 固定 5 段，路径只以摘要出现。
#[test]
fn t_a22_conflict_audit_detail_is_well_formed() {
    use assistant_vault::sync_engine::conflict_audit_detail;

    let id = "11111111-1111-4111-8111-111111111111";
    let path = format!("entries/{}.enc", id);
    let detail = conflict_audit_detail(&path, "local", "password", false);
    let segments: Vec<&str> = detail.split(':').collect();
    assert_eq!(segments.len(), 5, "冲突揭示 detail 必须恰好 5 段: {detail}");
    assert_eq!(segments[0], "conflict");
    assert_eq!(segments[1], id);
    assert_eq!(segments[2], "local");
    assert_eq!(segments[3], "password");
    assert_eq!(segments[4].len(), 64, "摘要固定 64 字符");
    assert!(
        segments[4]
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)),
        "摘要必须是固定 64 字符小写十六进制"
    );
    assert!(!detail.contains("entries/"), "路径原文不得进入 detail");
    assert_eq!(
        assistant_vault::audit::detail_entry_id(&detail).as_deref(),
        Some(id),
        "冲突行必须能被 §2.4 规则解析回 entryId"
    );

    let bad_path = conflict_audit_detail("entries/a:b.enc", "remote", "notes", false);
    let bad_segments: Vec<&str> = bad_path.split(':').collect();
    assert_eq!(bad_segments.len(), 5, "畸形路径也不得改变段数");
    assert_eq!(
        bad_segments[1], "unknown",
        "无法解析的 entryId 必须收敛为 unknown"
    );

    let bad_side = conflict_audit_detail(&path, "a:b", "notes", false);
    assert_eq!(bad_side.split(':').nth(2), Some("unknown"));

    let unresolved = conflict_audit_detail(&path, "local", "weird:name", false);
    assert_eq!(
        unresolved.split(':').nth(3),
        Some("unknown"),
        "限流分支无法证明字段合法，必须收敛为 unknown"
    );
    let resolved = conflict_audit_detail(&path, "local", "weird:name", true);
    assert_eq!(
        resolved.split(':').nth(3),
        Some("customFields"),
        "揭示成功后的非标准字段名即真实自定义字段"
    );
    assert_eq!(
        conflict_audit_detail(&path, "local", "totpSecret", true)
            .split(':')
            .nth(3),
        Some("totp")
    );
}

/// 规格 §2.4「入参校验前置」：限流分支写未校验前端 ID 前必须收敛为 UUID 或 `unknown`。
#[test]
fn t_a23_rate_limited_id_is_sanitized() {
    use assistant_vault::audit::sanitized_entry_id;

    let id = "11111111-1111-4111-8111-111111111111";
    assert_eq!(sanitized_entry_id(id), id);
    for bad in ["a:b", "123", "x\ny", "", "not-a-uuid"] {
        assert_eq!(
            sanitized_entry_id(bad),
            "unknown",
            "非 UUID 入参不得原样进入 detail: {bad:?}"
        );
    }
}

/// 规格 §2.4（R14）：`dek_rotated` 的 detail 必须是 `{old}:{new}:{count}` 三段纯数字。
#[test]
fn t_a24_dek_rotated_detail_is_three_numeric_segments() {
    use assistant_vault::audit::{parse_detail, ParsedDetail};

    let path = temp_db_path();
    let (db, repo) = setup(&path);
    assistant_vault::lifecycle::rotate_dek(&db, &repo, &EmptyKeyStore).unwrap();

    let details = event_details(&db, "dek_rotated");
    assert_eq!(details.len(), 1, "DEK 轮换必须恰好写一行");
    let detail = details[0].as_deref().expect("dek_rotated detail 不得为空");

    let segments: Vec<&str> = detail.split(':').collect();
    assert_eq!(
        segments.len(),
        3,
        "dek_rotated detail 必须恰好 3 段: {detail}"
    );
    for segment in &segments {
        assert!(
            !segment.is_empty() && segment.bytes().all(|b| b.is_ascii_digit()),
            "dek_rotated 每段都必须是纯数字: {detail}"
        );
    }
    assert!(
        matches!(parse_detail(detail), ParsedDetail::DekRotated { .. }),
        "dek_rotated 必须解析为三元组: {detail}"
    );

    db.lock().unwrap();
    cleanup(&path);
}

/// 规格 §2.4（R15）：批量删除必须逐条写 `{entryId}@{source}`，不得只写来源标签。
#[test]
fn t_a25_batch_delete_detail_is_entry_id_at_source() {
    use assistant_vault::audit::{parse_detail, ParsedDetail};

    let path = temp_db_path();
    let (db, _repo) = setup(&path);

    let ids: Vec<String> = (0..3)
        .map(|index| {
            let mut entry = sample_entry();
            entry.title = format!("bulk-{index}");
            db.create_entry(entry, CipherAlgorithm::Aes256Gcm).unwrap()
        })
        .collect();

    assert_eq!(db.delete_entries_tx(&ids, Some("remote")).unwrap(), 3);

    let mut expected: Vec<String> = ids.iter().map(|id| format!("{}@remote", id)).collect();
    let mut actual: Vec<String> = event_details(&db, "vault_entry_deleted")
        .into_iter()
        .flatten()
        .collect();
    expected.sort();
    actual.sort();
    assert_eq!(
        actual, expected,
        "每条删除必须写各自的 {{entryId}}@{{source}}"
    );

    for detail in &actual {
        match parse_detail(detail) {
            ParsedDetail::EntryWithSuffix {
                entry_id: Some(_),
                suffix,
            } => assert_eq!(suffix, "remote"),
            other => panic!("批量删除 detail 必须解析为 {{entryId}}@{{source}}: {other:?}"),
        }
    }

    cleanup(&path);
}

/// 规格 §2.4：导出成功（3 段）与失败（4 段 `:failed`）不得互串，畸形段数原样兜底。
#[test]
fn t_a26_export_detail_forms_do_not_mix() {
    use assistant_vault::audit::{parse_detail, ParsedDetail};

    let ok = parse_detail("json:3:deadbeef");
    assert!(
        matches!(ok, ParsedDetail::Export { ref format, count: 3, failed: false, .. } if format == "json"),
        "3 段必须解析为导出成功: {ok:?}"
    );

    let failed = parse_detail("csv:3:deadbeef:failed");
    assert!(
        matches!(
            failed,
            ParsedDetail::Export {
                count: 3,
                failed: true,
                ..
            }
        ),
        "4 段且末段为 failed 必须解析为导出失败: {failed:?}"
    );

    assert!(matches!(parse_detail("json:3"), ParsedDetail::Raw(_)));
    assert!(matches!(
        parse_detail("json:3:deadbeef:oops"),
        ParsedDetail::Raw(_)
    ));
    assert!(matches!(
        parse_detail("json:x:deadbeef"),
        ParsedDetail::Raw(_)
    ));
}

/// 规格 §2.4（R13）：`{entryId}:{count}` 与 `{tag}:{entryId}` 必须按首段封闭标签区分。
#[test]
fn t_a27_hibp_and_tagged_details_disambiguate() {
    use assistant_vault::audit::{parse_detail, ParsedDetail};

    let hibp = parse_detail(&format!("{}:3", SAMPLE_ID));
    assert!(
        matches!(
            hibp,
            ParsedDetail::EntryCount {
                entry_id: Some(_),
                count: 3
            }
        ),
        "hibp_leak_found 必须解析为 {{entryId}}:{{count}}: {hibp:?}"
    );
    assert!(
        !matches!(hibp, ParsedDetail::TaggedEntry { .. }),
        "hibp_leak_found 不得被解析成 tag:entryId"
    );

    let tagged = parse_detail(&format!("totp:{}", SAMPLE_ID));
    assert!(
        matches!(tagged, ParsedDetail::TaggedEntry { ref tag, entry_id: Some(_) } if tag == "totp"),
        "vault_copy_field 必须解析为 {{tag}}:{{entryId}}: {tagged:?}"
    );

    let with_reflog = parse_detail(&format!("{}@HEAD@{{1}}", SAMPLE_ID));
    assert!(
        matches!(with_reflog, ParsedDetail::EntryWithSuffix { entry_id: Some(_), ref suffix } if suffix == "HEAD@{1}"),
        "含 @ 的 suffix 必须按首个 @ 切分: {with_reflog:?}"
    );
}

/// 规格 §2.4：SSH 指纹入参必须收敛到 `SHA256:{digest}`，其余一律 `unknown`。
#[test]
fn t_a28_fingerprint_detail_is_sanitized_and_parsed() {
    use assistant_vault::audit::{parse_detail, sanitized_fingerprint, ParsedDetail};

    let good = "SHA256:abcDEF1234567890+/=";
    assert_eq!(sanitized_fingerprint(good), good);
    for bad in [
        "",
        "MD5:aa:bb:cc",
        "ssh-rsa",
        "SHA256:",
        "SHA256:has space",
        "a:b",
    ] {
        assert_eq!(
            sanitized_fingerprint(bad),
            "unknown",
            "非 SHA256:{{base64}} 的指纹不得原样进入 detail: {bad:?}"
        );
    }

    let parsed = parse_detail(good);
    assert!(
        matches!(parsed, ParsedDetail::Fingerprint { ref key_type, .. } if key_type == "SHA256"),
        "指纹 detail 必须解析为 Fingerprint: {parsed:?}"
    );
    assert!(matches!(parse_detail("unknown"), ParsedDetail::Label(_)));
}

const SAMPLE_ID: &str = "11111111-1111-4111-8111-111111111111";

/// 每个事件的样本 detail（规格 §2.4 五形态 + 非条目形态）。
///
/// 穷尽 match：新增事件漏补样本会直接编译失败，强于运行期测试失败（§2.7.2 三张表一致性）。
fn sample_detail(event: AuditEvent) -> Option<&'static str> {
    match event {
        AuditEvent::VaultUnlock => None,
        AuditEvent::VaultUnlockFailed => Some("wrong_password:1"),
        AuditEvent::VaultLock => Some("user"),
        AuditEvent::VaultReveal => Some(SAMPLE_ID),
        AuditEvent::VaultRevealRateLimited => Some(SAMPLE_ID),
        AuditEvent::VaultEntryCreated => Some(SAMPLE_ID),
        AuditEvent::VaultEntryUpdated => Some(SAMPLE_ID),
        AuditEvent::VaultEntryDeleted => Some("11111111-1111-4111-8111-111111111111@remote"),
        AuditEvent::VaultEntryRestored => Some("11111111-1111-4111-8111-111111111111@HEAD@{1}"),
        AuditEvent::VaultEntryPurged => Some("3"),
        AuditEvent::VaultCopyPassword => Some(SAMPLE_ID),
        AuditEvent::VaultCopyField => Some("totp:11111111-1111-4111-8111-111111111111"),
        AuditEvent::HibpAudit => None,
        AuditEvent::HibpLeakFound => Some("11111111-1111-4111-8111-111111111111:3"),
        AuditEvent::MasterPasswordChange => None,
        AuditEvent::RecoveryKeyExported => Some("2"),
        AuditEvent::RecoveryExportUsed => Some("1"),
        AuditEvent::DekRotated => Some("1:2:5"),
        AuditEvent::LocalDbRebuilt => Some("5"),
        AuditEvent::AnchorRollbackRejected => Some("meta_or_dek_version"),
        AuditEvent::BiometricEnrolled => None,
        AuditEvent::BiometricUnlocked => None,
        AuditEvent::BiometricFailed => Some("sig_changed:1"),
        AuditEvent::BiometricRevoked => None,
        AuditEvent::SshKeyLoaded => Some(SAMPLE_ID),
        AuditEvent::SshKeyRemoved => Some("SHA256:abcDEF1234567890+/="),
        AuditEvent::VaultRepositoryReset => None,
        AuditEvent::VaultUnsupportedVersion => Some("unsupported_version"),
        AuditEvent::VaultEntriesExported => Some("json:3:deadbeef"),
        AuditEvent::VaultEntriesImported => Some("csv:3:deadbeef"),
    }
}

/// 规格 §2.4 / §2.7.2：每个事件的样本 detail 必须落在文法形态集合内，且含条目 ID 者必须可解析。
#[test]
fn t_a29_detail_grammar_samples_fall_in_spec_forms() {
    use assistant_vault::audit::{detail_entry_id, parse_detail, ParsedDetail};

    for event in assistant_vault::audit::ALL_EVENTS {
        let Some(detail) = sample_detail(*event) else {
            continue;
        };
        let parsed = parse_detail(detail);
        assert!(
            !matches!(parsed, ParsedDetail::Raw(_)),
            "事件 {} 的样本 detail 不在 §2.4 形态集合内: {detail} -> {parsed:?}",
            event
        );
        if detail.contains(SAMPLE_ID) {
            assert_eq!(
                detail_entry_id(detail).as_deref(),
                Some(SAMPLE_ID),
                "含条目 ID 的 detail 必须能解析出 entryId: {} / {detail}",
                event
            );
        }
    }
}

/// 规格 §4（INV6）：审计写入失败只 `warn`，既 panic 也不阻断业务。
#[test]
fn t_a30_audit_write_failure_does_not_block() {
    let conn = rusqlite::Connection::open_in_memory().unwrap();

    assistant_vault::audit::log(&conn, AuditEvent::VaultLock, Some("user"));

    conn.execute("CREATE TABLE still_usable (x INTEGER)", [])
        .unwrap();
}
