use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use log::info;
use rusqlite::Connection;

use crate::audit::{log, AuditEvent};
use crate::storage_stats;
pub use crate::storage_stats::DirStats;
use assistant_crypto::error::VaultError;
use assistant_crypto::vault_crypto::types::{CipherAlgorithm, DbKey, Dek, Kek};

use super::schema::{open_connection, probe_read};
use super::{
    meta, schema, Anchor, AnchorExpectation, LockReason, SessionConnGuard, SessionDekGuard,
    VaultSession, BACKUP_PREFIX, BACKUP_SUFFIX, MAX_BACKUPS,
};

/// 锁库期 pending 审计上限（I80 §4.3）。总量 = 1（unlock）+ 8（biometric）
/// + (16+1)（ssh，含丢弃行）+ (16+1)（one-shot，含丢弃行）= 43 行。
///
/// 聚合两类（unlock / biometric）永不溢出；按条两类超限都丢最旧一条并计入 `dropped`。
const PENDING_SSH_LIMIT: usize = 16;
const PENDING_ONE_SHOT_LIMIT: usize = 16;

/// 生物识别失败原因：封闭集合（与 `biometric_ops::audit_failure` 的入参同源）。
const PENDING_BIOMETRIC_LIMIT: usize = 8;

/// 锁库期暂存的审计事件（I80 §4.4）。
///
/// 失败类按原因聚合计数、SSH 移除按指纹入队、其余事件入通用队列；
/// 每类都有显式上限，超限丢最旧并计入 `dropped`。
///
/// 每条记录自带**事件发生时刻**：flush 时逐行写各自的时间戳，而不是统一盖 flush 时刻
/// 或「最后一条事件时刻」——否则批量移除里先发生的那几条会被后发生的事件时间污染。
#[derive(Debug, Default)]
struct PendingAudit {
    unlock_failures: u64,
    unlock_last_at: i64,
    biometric_failures: BTreeMap<String, (u64, i64)>,
    ssh_removed: Vec<(String, i64)>,
    ssh_dropped: u64,
    ssh_dropped_at: i64,
    one_shot: Vec<(AuditEvent, Option<String>, i64)>,
    one_shot_dropped: u64,
    /// 首条被丢弃的 one-shot 事件类型：`dropped:{n}` 行需要一个合法事件名承载。
    one_shot_dropped_event: Option<AuditEvent>,
    one_shot_dropped_at: i64,
}

impl PendingAudit {
    fn is_empty(&self) -> bool {
        self.unlock_failures == 0
            && self.biometric_failures.is_empty()
            && self.ssh_removed.is_empty()
            && self.ssh_dropped == 0
            && self.one_shot.is_empty()
            && self.one_shot_dropped == 0
    }
}

/// `E8` 的裁剪结果：只用于回收结果回报，不参与任何业务判定。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PruneReport {
    pub removed: u64,
    pub removed_bytes: u64,
    pub failed: u64,
}

/// 句柄可克隆：分区适配器要在 `spawn_blocking` 里持有 `'static` 句柄，
/// 因此会话与策略状态全部 `Arc` 共享——克隆出的是**同一份**状态，不是快照。
#[derive(Clone)]
pub struct SecurityDbState {
    pub(super) session: Arc<Mutex<Option<VaultSession>>>,
    db_path: String,
    epoch: Arc<AtomicU64>,
    audit_retention_days: Arc<AtomicU32>,
    pending_audit: Arc<Mutex<PendingAudit>>,
}

impl SecurityDbState {
    pub fn new(db_path: &str) -> Self {
        Self {
            session: Arc::new(Mutex::new(None)),
            db_path: db_path.to_string(),
            epoch: Arc::new(AtomicU64::new(0)),
            // 未注入前不清理：库层不读配置，也不在无显式保留策略时删用户数据。
            audit_retention_days: Arc::new(AtomicU32::new(0)),
            pending_audit: Arc::new(Mutex::new(PendingAudit::default())),
        }
    }

    /// 设置审计保留天数（`0` = 不清理）。
    ///
    /// 由 app 层从 `AppConf` 注入：库层不读配置文件，避免在库内部做隐式 I/O，
    /// 也避免测试被本机配置污染。**不记录「生效时刻」**：清扫只按当前时间减保留期算截止，
    /// 任何「策略从何时开始算」的下界都会让历史行永远被保护、清扫空转（I80 §4.6）。
    pub fn set_audit_retention_days(&self, days: u32) {
        self.audit_retention_days.store(days, Ordering::SeqCst);
    }

    pub fn audit_retention_days(&self) -> u32 {
        self.audit_retention_days.load(Ordering::SeqCst)
    }

    /// 库不可用（锁库期 / 恢复通道 / 重置后）的审计落点：只入内存 pending，解锁后统一 flush。
    ///
    /// 返回 `()`：审计失败只 `warn`，不阻断业务（规格 §4）。
    pub fn record_locked_event(&self, event: AuditEvent, detail: Option<&str>) {
        let now = crate::types::now_millis();
        let mut pending = self.pending_audit.lock().unwrap_or_else(|e| e.into_inner());
        match event {
            AuditEvent::VaultUnlockFailed => {
                pending.unlock_failures += 1;
                pending.unlock_last_at = now;
            }
            AuditEvent::BiometricFailed => {
                let reason = detail.unwrap_or("unknown").to_string();
                let counter = pending.biometric_failures.entry(reason).or_insert((0, now));
                counter.0 += 1;
                counter.1 = now;
                if pending.biometric_failures.len() > PENDING_BIOMETRIC_LIMIT {
                    let oldest = pending.biometric_failures.keys().next().cloned();
                    if let Some(oldest) = oldest {
                        pending.biometric_failures.remove(&oldest);
                    }
                }
            }
            AuditEvent::SshKeyRemoved => {
                if pending.ssh_removed.len() >= PENDING_SSH_LIMIT {
                    pending.ssh_removed.remove(0);
                    pending.ssh_dropped += 1;
                    pending.ssh_dropped_at = now;
                }
                pending
                    .ssh_removed
                    .push((detail.unwrap_or_default().to_string(), now));
            }
            _ => {
                if pending.one_shot.len() >= PENDING_ONE_SHOT_LIMIT {
                    let dropped = pending.one_shot.remove(0);
                    pending.one_shot_dropped += 1;
                    pending.one_shot_dropped_at = now;
                    if pending.one_shot_dropped_event.is_none() {
                        pending.one_shot_dropped_event = Some(dropped.0);
                    }
                }
                pending
                    .one_shot
                    .push((event, detail.map(|value| value.to_string()), now));
            }
        }
        let dropped = pending.ssh_dropped + pending.one_shot_dropped;
        log::warn!(
            "Audit event '{}' recorded while locked (pending dropped so far: {})",
            event,
            dropped
        );
    }

    /// 连接可用时直接写库，否则退回 pending（生物识别登记/撤销等双态事件用）。
    pub fn audit_or_pending(&self, event: AuditEvent, detail: Option<&str>) {
        let guard = self.get_conn().ok();
        match guard.as_ref().and_then(|guard| guard.as_ref()) {
            Some(conn) => log(conn, event, detail),
            None => self.record_locked_event(event, detail),
        }
    }

    /// 解锁成功后把 pending 审计一次性落库（单事务），并执行保留期清扫。
    ///
    /// 单事务语义：要么全部入库并清空 pending，要么全部回滚、pending 原样保留；
    /// 禁止逐条 `INSERT`，否则中途失败会留下「部分已入库、pending 未清空」的重复写入。
    fn flush_pending_audit(&self, conn: &Connection) {
        if let Err(e) = self.try_flush_pending_audit(conn) {
            log::warn!(
                "Audit pending flush failed, kept {} pending: {}",
                self.pending_len(),
                e
            );
        }
    }

    fn pending_len(&self) -> usize {
        let pending = self.pending_audit.lock().unwrap_or_else(|e| e.into_inner());
        let unlock = usize::try_from(pending.unlock_failures).unwrap_or(usize::MAX);
        unlock
            + pending.biometric_failures.len()
            + pending.ssh_removed.len()
            + pending.one_shot.len()
            + usize::from(pending.ssh_dropped > 0)
            + usize::from(pending.one_shot_dropped > 0)
    }

    fn try_flush_pending_audit(&self, conn: &Connection) -> Result<(), VaultError> {
        let mut pending = self.pending_audit.lock().unwrap_or_else(|e| e.into_inner());
        if pending.is_empty() {
            return Ok(());
        }

        let mut rows: Vec<(AuditEvent, Option<String>, i64)> = Vec::new();
        if pending.unlock_failures > 0 {
            rows.push((
                AuditEvent::VaultUnlockFailed,
                Some(format!("wrong_password:{}", pending.unlock_failures)),
                pending.unlock_last_at,
            ));
        }
        for (reason, (count, last_at)) in pending.biometric_failures.iter() {
            rows.push((
                AuditEvent::BiometricFailed,
                Some(format!("{reason}:{count}")),
                *last_at,
            ));
        }
        for (fingerprint, occurred_at) in pending.ssh_removed.iter() {
            rows.push((
                AuditEvent::SshKeyRemoved,
                Some(fingerprint.clone()),
                *occurred_at,
            ));
        }
        for (event, detail, occurred_at) in pending.one_shot.iter() {
            rows.push((*event, detail.clone(), *occurred_at));
        }
        // 丢弃计数显式落库，禁止静默丢弃（I80 §4.3）。
        if pending.ssh_dropped > 0 {
            rows.push((
                AuditEvent::SshKeyRemoved,
                Some(format!("dropped:{}", pending.ssh_dropped)),
                pending.ssh_dropped_at,
            ));
        }
        if pending.one_shot_dropped > 0 {
            if let Some(event) = pending.one_shot_dropped_event {
                rows.push((
                    event,
                    Some(format!("dropped:{}", pending.one_shot_dropped)),
                    pending.one_shot_dropped_at,
                ));
            }
        }

        let tx = conn
            .unchecked_transaction()
            .map_err(|e| VaultError::Database(e.to_string()))?;
        for (event, detail, timestamp) in rows.iter() {
            crate::audit::write_db_at(&tx, *event, detail.as_deref(), *timestamp)
                .map_err(|e| VaultError::Database(e.to_string()))?;
        }
        tx.commit()
            .map_err(|e| VaultError::Database(e.to_string()))?;

        *pending = PendingAudit::default();
        Ok(())
    }

    /// 保留期清扫：只删 `security_audit_log` 里超过保留天数的行。
    fn sweep_audit(&self, conn: &Connection) {
        let days = self.audit_retention_days();
        match crate::audit::sweep_audit_retention(conn, crate::types::now_millis(), days) {
            Ok(0) => {}
            Ok(removed) => info!("Audit retention sweep removed {} row(s)", removed),
            Err(e) => log::warn!("Audit retention sweep failed: {}", e),
        }
    }

    /// 升级迁移（I80 §4.5 D8）：一次性、不可逆。
    ///
    /// 两件事：删掉遗留的 `security/audit` 明文目录；删掉由明文补录而来、带 `jsonl-` 前缀的
    /// 历史行（它们不满足「每行都由持有 `db_key` 的连接写入」，留着就把明文血统带进权威表）。
    /// 幂等：目录不存在、无匹配行时什么都不做；失败只 `warn`，不阻断解锁。
    fn migrate_legacy_audit(&self, conn: &Connection) {
        let legacy_dir = Path::new(&self.db_path)
            .parent()
            .map(|parent| parent.join("audit"));
        if let Some(dir) = legacy_dir {
            if dir.exists() {
                match std::fs::remove_dir_all(&dir) {
                    Ok(()) => info!("Removed legacy audit dir {}", dir.display()),
                    Err(e) => log::warn!("Failed to remove legacy audit dir: {}", e),
                }
            }
        }
        match conn.execute("DELETE FROM security_audit_log WHERE id LIKE 'jsonl-%'", []) {
            Ok(0) => {}
            Ok(removed) => info!("Removed {} legacy jsonl- audit row(s)", removed),
            Err(e) => log::warn!("Failed to purge legacy jsonl- audit rows: {}", e),
        }
    }

    pub fn init(
        &self,
        dek: Dek,
        db_key: DbKey,
        dek_version: u32,
        vault_id: &str,
        anchor: &Anchor,
        kek: Option<Kek>,
    ) -> Result<(), VaultError> {
        let path = Path::new(&self.db_path);
        if path.exists() {
            return Err(VaultError::AlreadyExists);
        }
        if self
            .session
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .is_some()
        {
            return Err(VaultError::AlreadyUnlocked);
        }

        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }

        let conn = open_connection(path, &db_key)?;
        conn.execute_batch(schema::INIT_SQL)
            .map_err(|e| VaultError::Database(e.to_string()))?;
        meta::ensure_schema_version(&conn).map_err(VaultError::Database)?;
        meta::set_vault_id(&conn, vault_id).map_err(VaultError::Database)?;
        meta::set_anchor(&conn, anchor).map_err(VaultError::Database)?;

        // 新建库同样要消费 pending：重置仓库后的事件只能在此时落库（I80 §4.5）。
        self.flush_pending_audit(&conn);
        self.sweep_audit(&conn);

        let epoch = self.epoch.load(Ordering::SeqCst);
        let mut session = VaultSession::new(conn, dek, db_key, dek_version);
        session.kek = kek;
        session.epoch = epoch;
        *self.session.lock().unwrap_or_else(|e| e.into_inner()) = Some(session);

        info!(
            "Vault initialized successfully (dek session, anchor revision {})",
            anchor.revision
        );
        Ok(())
    }

    pub fn unlock(
        &self,
        session: VaultSession,
        expected: &AnchorExpectation,
    ) -> Result<(), VaultError> {
        if self
            .session
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .is_some()
        {
            return Err(VaultError::AlreadyUnlocked);
        }

        probe_read(&session.conn)?;

        let anchor = meta::get_anchor(&session.conn).map_err(VaultError::Database)?;
        let anchor = anchor.ok_or(VaultError::VaultRollbackDetected)?;
        if anchor.meta_hash != expected.meta_hash || anchor.dek_version != expected.dek_version {
            log(
                &session.conn,
                AuditEvent::AnchorRollbackRejected,
                Some("meta_or_dek_version"),
            );
            return Err(VaultError::VaultRollbackDetected);
        }

        log(&session.conn, AuditEvent::VaultUnlock, None);
        self.migrate_legacy_audit(&session.conn);
        self.flush_pending_audit(&session.conn);
        self.sweep_audit(&session.conn);

        let epoch = self.epoch.load(Ordering::SeqCst);
        let mut session = session;
        session.epoch = epoch;
        *self.session.lock().unwrap_or_else(|e| e.into_inner()) = Some(session);

        info!("Vault unlocked successfully (epoch {})", epoch);
        Ok(())
    }

    pub fn set_session(&self, mut session: VaultSession) -> Result<(), VaultError> {
        let mut guard = self.session.lock().unwrap_or_else(|e| e.into_inner());
        if guard.is_some() {
            return Err(VaultError::AlreadyUnlocked);
        }
        session.epoch = self.epoch.load(Ordering::SeqCst);
        *guard = Some(session);
        Ok(())
    }

    pub fn lock_session(&self, reason: LockReason) -> Result<(), VaultError> {
        let epoch = self.epoch.fetch_add(1, Ordering::SeqCst) + 1;

        let taken = {
            let mut guard = self.session.lock().unwrap_or_else(|e| e.into_inner());
            guard.take()
        };

        let Some(session) = taken else {
            info!("Vault already locked ({:?})", reason);
            return Ok(());
        };

        log(&session.conn, AuditEvent::VaultLock, Some(reason.as_str()));

        let VaultSession {
            conn,
            dek,
            db_key,
            meta_key,
            dek_version: _,
            epoch: _,
            kek,
        } = session;

        if let Err((returned, err)) = conn.close() {
            log::warn!("Failed to close SQLCipher connection: {}", err);
            drop(returned);
        }
        drop(dek);
        drop(db_key);
        drop(meta_key);
        drop(kek);

        info!("Vault locked ({:?}, epoch {})", reason, epoch);
        Ok(())
    }

    pub fn lock(&self) -> Result<(), VaultError> {
        self.lock_session(LockReason::User)
    }

    pub fn is_locked(&self) -> bool {
        self.session
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .is_none()
    }

    pub fn current_epoch(&self) -> u64 {
        self.epoch.load(Ordering::SeqCst)
    }

    pub fn with_session<T, F>(&self, f: F) -> Result<T, VaultError>
    where
        F: FnOnce(&VaultSession) -> Result<T, VaultError>,
    {
        let guard = self.session.lock().unwrap_or_else(|e| e.into_inner());
        let session = guard.as_ref().ok_or(VaultError::Locked)?;
        let epoch = session.epoch;
        let result = f(session)?;
        if self.epoch.load(Ordering::SeqCst) != epoch {
            return Err(VaultError::Locked);
        }
        Ok(result)
    }

    pub fn with_session_mut<T, F>(&self, f: F) -> Result<T, VaultError>
    where
        F: FnOnce(&mut VaultSession) -> Result<T, VaultError>,
    {
        let mut guard = self.session.lock().unwrap_or_else(|e| e.into_inner());
        let session = guard.as_mut().ok_or(VaultError::Locked)?;
        let epoch = session.epoch;
        let result = f(session)?;
        if self.epoch.load(Ordering::SeqCst) != epoch {
            return Err(VaultError::Locked);
        }
        Ok(result)
    }

    pub fn with_conn<T, F>(&self, f: F) -> Result<T, VaultError>
    where
        F: FnOnce(&Connection) -> Result<T, VaultError>,
    {
        self.with_session(|session| f(&session.conn))
    }

    pub(crate) fn with_conn_and_dek<T, F>(&self, f: F) -> Result<T, VaultError>
    where
        F: FnOnce(&Connection, &Dek, u32) -> Result<T, VaultError>,
    {
        self.with_session(|session| f(&session.conn, &session.dek, session.dek_version))
    }

    pub fn get_conn(&self) -> Result<SessionConnGuard<'_>, VaultError> {
        let guard = self.session.lock().unwrap_or_else(|e| e.into_inner());
        if guard.is_none() {
            return Err(VaultError::Locked);
        }
        Ok(SessionConnGuard { guard })
    }

    pub fn get_dek(&self) -> Result<SessionDekGuard<'_>, VaultError> {
        let guard = self.session.lock().unwrap_or_else(|e| e.into_inner());
        if guard.is_none() {
            return Err(VaultError::Locked);
        }
        Ok(SessionDekGuard { guard })
    }

    pub fn vault_id(&self) -> Result<Option<String>, VaultError> {
        self.with_conn(|conn| meta::get_vault_id(conn).map_err(VaultError::Database))
    }

    pub fn set_vault_id(&self, vault_id: &str) -> Result<(), VaultError> {
        self.with_conn(|conn| meta::set_vault_id(conn, vault_id).map_err(VaultError::Database))
    }

    pub fn refresh_anchor(&self, meta_hash: &str, dek_version: u32) -> Result<(), VaultError> {
        self.with_conn(|conn| {
            let revision = meta::get_anchor(conn)
                .map_err(VaultError::Database)?
                .map(|anchor| anchor.revision)
                .unwrap_or(0)
                .saturating_add(1);
            let anchor = Anchor {
                meta_hash: meta_hash.to_string(),
                dek_version,
                revision,
            };
            meta::set_anchor(conn, &anchor).map_err(VaultError::Database)
        })
    }

    pub fn backup(&self, db_path: &Path) -> Result<PathBuf, VaultError> {
        self.with_session(|session| Self::backup_conn(&session.conn, db_path))
    }

    fn backup_conn(conn: &Connection, db_path: &Path) -> Result<PathBuf, VaultError> {
        let backup_dir = Self::backup_dir_for(db_path)?;
        std::fs::create_dir_all(&backup_dir)?;

        let timestamp = chrono::Utc::now().format("%Y%m%d-%H%M%S-%3f");
        let mut seq = 0u32;
        let mut backup_path = backup_dir.join(format!(
            "{}{}-{:03}{}",
            BACKUP_PREFIX, timestamp, seq, BACKUP_SUFFIX
        ));
        while backup_path.exists() {
            seq += 1;
            backup_path = backup_dir.join(format!(
                "{}{}-{:03}{}",
                BACKUP_PREFIX, timestamp, seq, BACKUP_SUFFIX
            ));
        }

        conn.execute_batch(&format!(
            "VACUUM INTO '{}'",
            backup_path.to_str().ok_or_else(|| {
                VaultError::Io(std::io::Error::new(
                    std::io::ErrorKind::InvalidInput,
                    "Invalid backup path",
                ))
            })?
        ))
        .map_err(|e| VaultError::Database(e.to_string()))?;

        Self::prune_backups(&backup_dir, MAX_BACKUPS)?;

        Ok(backup_path)
    }

    pub(super) fn backup_dir_for(db_path: &Path) -> Result<PathBuf, VaultError> {
        // 备份目录以安全库所在目录为根：路径必须是绝对路径且父目录非空，
        // 否则 `backups/` 会落到进程 cwd，产生调用方不可见的副本。
        let parent = db_path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .ok_or_else(|| {
                VaultError::Io(std::io::Error::new(
                    std::io::ErrorKind::InvalidInput,
                    "Security db path has no parent directory",
                ))
            })?;
        if !parent.is_absolute() {
            return Err(VaultError::Io(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "Security db path must be absolute",
            )));
        }
        Ok(parent.join("backups"))
    }

    pub(crate) fn purge_backups(db_path: &Path) -> Result<usize, VaultError> {
        let backup_dir = Self::backup_dir_for(db_path)?;
        if !backup_dir.exists() {
            return Ok(0);
        }

        let mut removed = 0usize;
        for entry in std::fs::read_dir(&backup_dir)? {
            let entry = entry?;
            let path = entry.path();
            if is_backup_file(&path) {
                std::fs::remove_file(&path)?;
                removed += 1;
            }
        }
        Ok(removed)
    }

    /// `E8` 的对外裁剪入口（T3）：按备份目录重新计数后裁到 `keep` 份。
    ///
    /// 三条纪律：①`keep` 至少 1，任何情况下都保留最新一份（§5.5 `E8` 行「不得删最新一份」）；
    /// ②只按 `BACKUP_PREFIX` / `BACKUP_SUFFIX` 匹配，跳符号链接与非常规文件；
    /// ③目录不存在是正常空态（全零），单份删除失败只计数不中断（`partial` 语义）。
    pub fn prune_backups_to(db_path: &Path, keep: usize) -> Result<PruneReport, VaultError> {
        let backup_dir = Self::backup_dir_for(db_path)?;
        let keep = keep.max(1);
        let entries = match std::fs::read_dir(&backup_dir) {
            Ok(entries) => entries,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                return Ok(PruneReport::default())
            }
            Err(error) => return Err(VaultError::Io(error)),
        };

        let mut files: Vec<(PathBuf, u64)> = Vec::new();
        for entry in entries {
            let entry = entry?;
            let path = entry.path();
            // `symlink_metadata` 不跟随链接：符号链接按「非常规文件」跳过，绝不删目标。
            let meta = match std::fs::symlink_metadata(&path) {
                Ok(meta) => meta,
                Err(_) => continue,
            };
            if meta.file_type().is_symlink() || !meta.is_file() || !is_backup_file(&path) {
                continue;
            }
            files.push((path, meta.len()));
        }

        let mut report = PruneReport::default();
        if files.len() <= keep {
            return Ok(report);
        }
        // 文件名前缀是 `%Y%m%d-%H%M%S-%3f`：升序即「最旧在前」，裁掉最旧的超限部分。
        files.sort_by(|left, right| left.0.cmp(&right.0));
        let excess = files.len() - keep;
        for (path, bytes) in files.into_iter().take(excess) {
            match std::fs::remove_file(&path) {
                Ok(()) => {
                    report.removed = report.removed.saturating_add(1);
                    report.removed_bytes = report.removed_bytes.saturating_add(bytes);
                }
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                Err(error) => {
                    log::warn!("Failed to prune backup {}: {}", path.display(), error);
                    report.failed = report.failed.saturating_add(1);
                }
            }
        }
        Ok(report)
    }

    pub(super) fn prune_backups(dir: &Path, keep: usize) -> Result<(), VaultError> {
        let mut files: Vec<PathBuf> = std::fs::read_dir(dir)?
            .filter_map(|entry| entry.ok())
            .map(|entry| entry.path())
            .filter(|path| is_backup_file(path))
            .collect();

        if files.len() <= keep {
            return Ok(());
        }

        files.sort();
        let excess = files.len() - keep;
        for path in files.into_iter().take(excess) {
            if let Err(err) = std::fs::remove_file(&path) {
                log::warn!("Failed to prune old backup {}: {}", path.display(), err);
            }
        }
        Ok(())
    }

    pub fn is_initialized(&self) -> Result<bool, VaultError> {
        Ok(Path::new(&self.db_path).exists())
    }

    pub fn cipher_algorithm_from_conf(conf_val: &str) -> CipherAlgorithm {
        match conf_val.to_ascii_lowercase().as_str() {
            "chacha20poly1305" => CipherAlgorithm::ChaCha20Poly1305,
            _ => CipherAlgorithm::Aes256Gcm,
        }
    }

    pub fn db_path(&self) -> &str {
        &self.db_path
    }

    /// `E7`：安全库文件观测（只 `metadata`，不解锁、不开库、不复制）。
    pub fn db_file_stats(&self) -> std::io::Result<DirStats> {
        storage_stats::file_stats(Path::new(&self.db_path))
    }

    /// `E8`：备份目录观测；口径与 `prune_backups` / `purge_backups` 一致（只认备份文件名）。
    pub fn backup_stats(&self) -> std::io::Result<DirStats> {
        let backup_dir = Self::backup_dir_for(Path::new(&self.db_path))
            .map_err(|error| std::io::Error::other(error.to_string()))?;
        storage_stats::dir_stats(&backup_dir, is_backup_file)
    }
}

/// 备份文件名判据：`prune_backups` 与 `backup_stats` 共用，避免「统计多少」与「能删多少」漂移。
fn is_backup_file(path: &Path) -> bool {
    path.file_name()
        .and_then(|name| name.to_str())
        .map(|name| name.starts_with(BACKUP_PREFIX) && name.ends_with(BACKUP_SUFFIX))
        .unwrap_or(false)
}
