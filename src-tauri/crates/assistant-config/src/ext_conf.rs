//! 扩展（工具）配置的落盘实现（I27 §4）。
//!
//! 一条目一文件：`<dir>/ext-<ext_id>.json`，内容是不透明 JSON 对象，应用不解析
//! 字段语义。本模块只复用 `atomic_write` / `recover_temp` /
//! `load_json_config_strict` / `save_json_config_with_limit` 四个原语，不实现
//! `ConfGroup`（I27 §4.6）。

use std::path::{Path, PathBuf};

use serde_json::Value;

use super::atomic_write::{atomic_write, recover_temp};
use super::conf_lock::lock_named;
use super::json_config::{get_conf_dir, load_json_config_strict, save_json_config_with_limit};

/// 受管目录名（首段由 `CONF_SUBDIR` 提供，本常量是第二段）。
pub const EXTS_DIR_NAME: &str = "extensions";
/// 文件名前缀：使平台保留名 / 尾点 / 大小写折叠 / 隐藏文件结构不可达（I27 §3.7）。
pub const EXT_FILE_PREFIX: &str = "ext-";
pub const EXT_FILE_SUFFIX: &str = ".json";
/// 单条目文件上界（序列化后字节）。
pub const MAX_ENTRY_BYTES: u64 = 64 * 1024;
/// 目录级写锁键（不用 `ConfGroup::GROUP`：本条目不是配置组，I27 §4.6）。
///
/// 私有：串行化由 `ExtStore` 自己承担，调用方永远不需要这把锁。导出会让「写 +
/// 读回」在外面再包一层同键锁成为可能，而 `lock_named` 不可重入（I27 §4.6）。
const EXT_LOCK_KEY: &str = "ext";

const LOG_TAG: &str = "ExtConf";

/// `ext_id` → 文件名。唯一的「id 参与路径」的构造点，且是拼接而非解析。
pub fn ext_file_name(ext_id: &str) -> String {
    format!("{EXT_FILE_PREFIX}{ext_id}{EXT_FILE_SUFFIX}")
}

fn validate_ext_id(ext_id: &str) -> Result<(), ExtConfError> {
    let valid_len = (1..=32).contains(&ext_id.len());
    let valid_chars = ext_id
        .bytes()
        .all(|b| matches!(b, b'a'..=b'z' | b'0'..=b'9' | b'-'));
    let valid_edges = !ext_id.starts_with('-') && !ext_id.ends_with('-');
    if valid_len && valid_chars && valid_edges {
        Ok(())
    } else {
        Err(ExtConfError::InvalidExtId)
    }
}

#[derive(Debug)]
pub enum ExtConfError {
    InvalidExtId,
    ValueNotObject,
    ValueTooLarge { bytes: u64 },
    Corrupt(String),
    Io(std::io::Error),
}

impl std::fmt::Display for ExtConfError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidExtId => {
                f.write_str("ext id must match [a-z0-9-]{1,32} and not start or end with '-'")
            }
            Self::ValueNotObject => f.write_str("ext config value must be a JSON object"),
            Self::ValueTooLarge { bytes } => write!(
                f,
                "ext config is {bytes} bytes, exceeds limit of {MAX_ENTRY_BYTES} bytes"
            ),
            Self::Corrupt(msg) => f.write_str(msg),
            Self::Io(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for ExtConfError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io(e) => Some(e),
            _ => None,
        }
    }
}

/// 目录由调用方给（生产 = `AppDirs::managed_path_of(CoreEntry::ExtConf)`；
/// 不依赖 `AppDirs` 的装配期点查用 [`ExtStore::for_default_dir`]；单测 = 临时目录）。
pub struct ExtStore {
    dir: PathBuf,
}

impl ExtStore {
    pub fn new(dir: PathBuf) -> Self {
        Self { dir }
    }

    /// 生产构造器：目录固定为配置基根下的 `extensions/`。
    ///
    /// 刻意只走 `json_config::get_conf_dir()`（纯路径推导，不读任何配置），使
    /// 「读声明要先知道根」这条链在依赖图上封死：`assistant-config` 不依赖任何
    /// 可迁移根，调用方无从把它换成 `LocalModelConf::get_conf_dir()`（那会回指
    /// `available_root()` 并重入 `OnceLock`，见 I93e §1 约束 2 / INV24）。
    pub fn for_default_dir() -> Result<Self, ExtConfError> {
        let dir = get_conf_dir()
            .map_err(|e| ExtConfError::Io(std::io::Error::other(e.to_string())))?
            .join(EXTS_DIR_NAME);
        Ok(Self::new(dir))
    }

    /// 文件不存在返回 `None`，且**不创建目录、不写盘**；唯一写盘点是接管残留
    /// `.tmp` 后的写回（I27 §4.2）。
    pub fn get(&self, ext_id: &str) -> Result<Option<Value>, ExtConfError> {
        validate_ext_id(ext_id)?;
        let path = self.dir.join(ext_file_name(ext_id));

        let temp = path.with_extension("tmp");
        if temp.exists() {
            let _guard = lock_named(EXT_LOCK_KEY);
            if let Some(bytes) = recover_temp(&path) {
                if bytes.len() as u64 > MAX_ENTRY_BYTES {
                    return Err(ExtConfError::Corrupt(format!(
                        "ext config {} is {} bytes, exceeds limit of {} bytes",
                        path.display(),
                        bytes.len(),
                        MAX_ENTRY_BYTES
                    )));
                }
                let value: Value = serde_json::from_slice(&bytes)
                    .map_err(|e| ExtConfError::Corrupt(format!("ext config is corrupt: {e}")))?;
                if !value.is_object() {
                    return Err(ExtConfError::Corrupt(
                        "ext config is not a JSON object".into(),
                    ));
                }
                atomic_write(&path, &bytes).map_err(map_write_error)?;
                return Ok(Some(value));
            }
        }

        let meta = match std::fs::metadata(&path) {
            Ok(meta) => meta,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(ExtConfError::Io(e)),
        };
        if meta.len() > MAX_ENTRY_BYTES {
            return Err(ExtConfError::Corrupt(format!(
                "ext config {} is {} bytes, exceeds limit of {} bytes",
                path.display(),
                meta.len(),
                MAX_ENTRY_BYTES
            )));
        }

        let value: Value = load_json_config_strict(&path, LOG_TAG).map_err(map_load_error)?;
        if !value.is_object() {
            return Err(ExtConfError::Corrupt(
                "ext config is not a JSON object".into(),
            ));
        }
        Ok(Some(value))
    }

    /// 预检必须与 `save_json_config_with_limit` 的落盘口径一致（pretty，
    /// I27 §4.5），否则临界值会被内部以 IO 类错误拒绝。
    pub fn set(&self, ext_id: &str, value: Value) -> Result<(), ExtConfError> {
        validate_ext_id(ext_id)?;
        if !value.is_object() {
            return Err(ExtConfError::ValueNotObject);
        }
        let bytes = serde_json::to_string_pretty(&value)
            .map_err(|e| ExtConfError::Io(std::io::Error::other(e.to_string())))?;
        if bytes.len() as u64 > MAX_ENTRY_BYTES {
            return Err(ExtConfError::ValueTooLarge {
                bytes: bytes.len() as u64,
            });
        }

        let path = self.dir.join(ext_file_name(ext_id));
        let _guard = lock_named(EXT_LOCK_KEY);
        save_json_config_with_limit(&path, &value, Some(MAX_ENTRY_BYTES)).map_err(map_write_error)
    }

    /// 必须同时删除同名 `.tmp`：否则下一次 `get` 的 `recover_temp` 会把残留
    /// 临时文件恢复成主文件，已删配置复活（I27 §4.2 / INV17）。
    pub fn delete(&self, ext_id: &str) -> Result<bool, ExtConfError> {
        validate_ext_id(ext_id)?;
        let path = self.dir.join(ext_file_name(ext_id));
        let temp = path.with_extension("tmp");

        let _guard = lock_named(EXT_LOCK_KEY);
        let removed_main = remove_file_if_exists(&path)?;
        let removed_temp = remove_file_if_exists(&temp)?;
        Ok(removed_main || removed_temp)
    }
}

fn remove_file_if_exists(path: &Path) -> Result<bool, ExtConfError> {
    match std::fs::remove_file(path) {
        Ok(()) => Ok(true),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(ExtConfError::Io(e)),
    }
}

fn map_load_error(e: Box<dyn std::error::Error>) -> ExtConfError {
    match e.downcast::<std::io::Error>() {
        Ok(io) => ExtConfError::Io(*io),
        Err(other) => ExtConfError::Corrupt(other.to_string()),
    }
}

fn map_write_error(e: Box<dyn std::error::Error>) -> ExtConfError {
    match e.downcast::<std::io::Error>() {
        Ok(io) => ExtConfError::Io(*io),
        Err(other) => ExtConfError::Io(std::io::Error::other(other.to_string())),
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::{Path, PathBuf};

    use serde_json::json;
    use tempfile::TempDir;

    use super::{
        ext_file_name, lock_named, validate_ext_id, ExtConfError, ExtStore, EXTS_DIR_NAME,
        EXT_FILE_PREFIX, EXT_FILE_SUFFIX, EXT_LOCK_KEY, MAX_ENTRY_BYTES,
    };

    fn store() -> (TempDir, PathBuf, ExtStore) {
        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path().join(EXTS_DIR_NAME);
        let store = ExtStore::new(dir.clone());
        (temp, dir, store)
    }

    fn write(dir: &Path, name: &str, bytes: &[u8]) {
        fs::create_dir_all(dir).unwrap();
        fs::write(dir.join(name), bytes).unwrap();
    }

    #[test]
    fn validate_ext_id_accepts_and_rejects() {
        for id in ["serial-debug", "a", "a1-b2"] {
            assert!(validate_ext_id(id).is_ok(), "{id} 应合法");
        }
        assert!(validate_ext_id(&"x".repeat(32)).is_ok(), "32 字符应合法");

        for id in [
            "",
            "Serial-Debug",
            "serial.debug",
            "../x",
            "-a",
            "a-",
            "con ",
            "has space",
            "a/b",
            "a\\b",
        ] {
            assert!(validate_ext_id(id).is_err(), "{id:?} 应被拒绝");
        }
        assert!(
            validate_ext_id(&["serial", "debug"].join("_")).is_err(),
            "下划线形式的 id 应被拒绝"
        );
        assert!(validate_ext_id(&"x".repeat(33)).is_err(), "33 字符应被拒绝");
    }

    #[test]
    fn ext_file_name_is_structural() {
        assert_eq!(ext_file_name("serial-debug"), "ext-serial-debug.json");
        let long_id = "x".repeat(32);
        for id in ["a", "serial-debug", long_id.as_str()] {
            let name = ext_file_name(id);
            assert!(name.starts_with(EXT_FILE_PREFIX));
            assert!(name.ends_with(EXT_FILE_SUFFIX));
            let body = &name[EXT_FILE_PREFIX.len()..name.len() - EXT_FILE_SUFFIX.len()];
            assert!(!body.contains('.'));
            assert!(!body.contains('/'));
            assert!(!body.contains('\\'));
            assert!(!body.contains(' '));
            assert!(!name.starts_with('.'));
        }
    }

    #[test]
    fn set_then_get_round_trips() {
        let (_temp, dir, store) = store();
        let value = json!({
            "baudRate": 115200,
            "autoConnect": true,
            "lineEnding": "LF"
        });

        store.set("serial-debug", value.clone()).unwrap();
        assert_eq!(store.get("serial-debug").unwrap(), Some(value));

        let names: Vec<String> = fs::read_dir(&dir)
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        assert_eq!(names, vec![ext_file_name("serial-debug")]);
    }

    #[test]
    fn oversized_value_is_rejected_without_disk_writes() {
        let (_temp, dir, store) = store();
        let value = json!({ "blob": "x".repeat(MAX_ENTRY_BYTES as usize) });

        let err = store.set("big", value).unwrap_err();
        match err {
            ExtConfError::ValueTooLarge { bytes } => {
                assert!(bytes > MAX_ENTRY_BYTES);
            }
            other => panic!("unexpected: {other:?}"),
        }
        assert!(!dir.exists(), "超限时不得建目录或落盘");
    }

    #[test]
    fn get_missing_returns_none_without_creating_dir() {
        let (_temp, dir, store) = store();
        assert_eq!(store.get("absent").unwrap(), None);
        assert!(!dir.exists(), "空态不得创建目录");
    }

    #[test]
    fn corrupt_json_is_reported_and_left_untouched() {
        let (_temp, dir, store) = store();
        let broken = b"not json at all";
        write(&dir, &ext_file_name("a"), broken);

        let err = store.get("a").unwrap_err();
        assert!(
            matches!(err, ExtConfError::Corrupt(_)),
            "unexpected: {err:?}"
        );
        assert_eq!(fs::read(dir.join(ext_file_name("a"))).unwrap(), broken);
    }

    #[test]
    fn non_object_is_reported_as_corrupt() {
        let (_temp, dir, store) = store();
        for raw in ["[]", "\"text\"", "42", "null"] {
            write(&dir, &ext_file_name("a"), raw.as_bytes());
            let err = store.get("a").unwrap_err();
            assert!(
                matches!(err, ExtConfError::Corrupt(_)),
                "{raw} 应判损坏: {err:?}"
            );
        }
    }

    #[test]
    fn corrupt_entry_does_not_affect_others() {
        let (_temp, dir, store) = store();
        store.set("b", json!({ "n": 1 })).unwrap();
        let broken = b"{broken";
        write(&dir, &ext_file_name("a"), broken);

        assert_eq!(store.get("b").unwrap(), Some(json!({ "n": 1 })));
        store.set("b", json!({ "n": 2 })).unwrap();
        assert_eq!(store.get("b").unwrap(), Some(json!({ "n": 2 })));
        assert_eq!(fs::read(dir.join(ext_file_name("a"))).unwrap(), broken);
    }

    #[test]
    fn delete_reports_existence_and_is_idempotent() {
        let (_temp, _dir, s) = store();
        s.set("a", json!({ "n": 1 })).unwrap();

        assert!(s.delete("a").unwrap());
        assert!(!s.delete("a").unwrap());

        let (_temp2, dir2, store2) = store();
        assert!(!store2.delete("absent").unwrap());
        assert!(!dir2.exists(), "删除不存在的条目不得创建目录");
    }

    #[test]
    fn delete_removes_temp_so_config_stays_deleted() {
        let (_temp, dir, store) = store();
        write(&dir, "ext-a.tmp", br#"{"n":1}"#);

        assert!(store.delete("a").unwrap());
        assert_eq!(store.get("a").unwrap(), None, "已删配置不得被 .tmp 复活");
        assert!(!dir.join("ext-a.tmp").exists());
        assert!(!dir.join(ext_file_name("a")).exists());
    }

    #[test]
    fn get_adopts_valid_temp_and_writes_back() {
        let (_temp, dir, store) = store();
        let bytes = br#"{"n":1}"#.to_vec();
        write(&dir, "ext-a.tmp", &bytes);

        assert_eq!(store.get("a").unwrap(), Some(json!({ "n": 1 })));
        assert_eq!(fs::read(dir.join(ext_file_name("a"))).unwrap(), bytes);
        assert!(!dir.join("ext-a.tmp").exists());
    }

    #[test]
    fn get_discards_invalid_temp_without_writing_back() {
        let (_temp, dir, store) = store();
        write(&dir, "ext-a.tmp", b"not json at all");

        let err = store.get("a").unwrap_err();
        assert!(
            matches!(err, ExtConfError::Corrupt(_)),
            "unexpected: {err:?}"
        );
        assert!(!dir.join(ext_file_name("a")).exists(), "非法 .tmp 不得写回");
        assert!(!dir.join("ext-a.tmp").exists(), "非法 .tmp 应已被删除");
    }

    #[test]
    fn for_default_dir_is_the_config_root_extensions() {
        let Ok(conf_dir) = super::get_conf_dir() else {
            return;
        };
        let store = ExtStore::for_default_dir().unwrap();
        assert_eq!(store.dir, conf_dir.join(EXTS_DIR_NAME));
    }

    #[test]
    fn get_without_temp_does_not_wait_for_write_lock() {
        let (_temp, _dir, store) = store();
        let _guard = lock_named(EXT_LOCK_KEY);

        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(store.get("absent"));
        });

        let result = rx
            .recv_timeout(std::time::Duration::from_secs(2))
            .expect("常规读路径不得等待目录级写锁");
        assert_eq!(result.unwrap(), None);
    }
}
