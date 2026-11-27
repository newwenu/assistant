mod anchor;
mod session;
mod state;

pub mod biometric_ops;
pub mod crypto_ops;
pub mod entries;
pub mod import_export;
pub mod meta;
pub mod rekey;
pub mod schema;

pub use anchor::AnchorExpectation;
pub use meta::Anchor;
pub use session::{LockReason, SessionConnGuard, SessionDekGuard, VaultSession};
pub use state::{DirStats, PruneReport, SecurityDbState};

pub(crate) use schema::{open_connection, probe_read};

pub const SQLCIPHER_PRAGMAS: &str =
    "PRAGMA cipher_page_size = 4096; PRAGMA kdf_iter=1; PRAGMA cipher_hmac_algorithm = HMAC_SHA512; PRAGMA cipher_kdf_algorithm = PBKDF2_HMAC_SHA512;";

/// 内存加固：密钥材料用后即清、临时表不落盘。必须在 `PRAGMA key` 之前生效。
pub const SQLCIPHER_HARDENING_PRAGMAS: &str =
    "PRAGMA cipher_memory_security = ON; PRAGMA temp_store = MEMORY;";

/// 备份保留份数：owner 自动裁剪与 `E8` 手动裁剪共用同一个上限。
///
/// `pub` 是为了让 provider 侧把 `keep` 传进来时**不必自己硬编码 5**（I61 T3-b）。
pub const MAX_BACKUPS: usize = 5;

const BACKUP_PREFIX: &str = "security-";

const BACKUP_SUFFIX: &str = ".db.bak";
