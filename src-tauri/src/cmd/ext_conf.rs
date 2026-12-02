//! 扩展（工具）配置的 IPC 命令（I27 §6.1 / §6.3）。
//!
//! 三条命令是 `ExtStore` 的唯一外部入口（I27 §6.4）：不并入 `patch_conf`，
//! 也不注册 conf applier（`ExtStore` 不是 `ConfGroup`，I27 D15）。
//!
//! 命令层只做三件事：解析落点、把阻塞 IO 丢进 `spawn_blocking`、把
//! `ExtConfError` 映射成带固定前缀的 `String`（I27 §4.7）。字段语义、限额与
//! 损坏判定全部在 `assistant-config::ext_conf` 内。

use std::path::{Path, PathBuf};

use serde_json::Value;
use tauri::command;

use crate::app_dirs::registry::CoreEntry;
use crate::protocol::dto::ExtConfValueDto;
use assistant_config::ext_conf::{ExtConfError, ExtStore};

/// 落点由登记表给出，命令层不拼路径（I27 INV1）。
fn ext_dir() -> Result<PathBuf, String> {
    let dirs = crate::app_dirs::AppDirs::resolve().map_err(|e| e.to_string())?;
    Ok(dirs.managed_path_of(CoreEntry::ExtConf))
}

/// `ExtConfError` → `Err(String)` 的唯一映射点（I27 §4.7）：前缀即分类，
/// 前端按前缀分流，无需扩 `CommandErrorCodeDto`。
fn wire_error(e: ExtConfError) -> String {
    let prefix = match e {
        ExtConfError::InvalidExtId => "invalid_id",
        ExtConfError::ValueNotObject => "not_object",
        ExtConfError::ValueTooLarge { .. } => "too_large",
        ExtConfError::Corrupt(_) => "corrupt",
        ExtConfError::Io(_) => "io",
    };
    format!("{prefix}: {e}")
}

/// 读一个扩展的配置；文件不存在 → `Ok(None)`（wire 上的 `null`），**不写盘**。
#[command]
pub async fn get_ext_conf(ext_id: String) -> Result<Option<ExtConfValueDto>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let dir = ext_dir()?;
        get_ext_conf_at(&dir, &ext_id)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// 整份覆盖写该扩展的配置文件（原子替换，只碰这一个文件）。
#[command]
pub async fn set_ext_conf(ext_id: String, value: Value) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        let dir = ext_dir()?;
        set_ext_conf_at(&dir, &ext_id, value)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// 删除该扩展的配置文件（含残留 `.tmp`）；原本不存在 → `Ok(false)`。
#[command]
pub async fn delete_ext_conf(ext_id: String) -> Result<bool, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let dir = ext_dir()?;
        delete_ext_conf_at(&dir, &ext_id)
    })
    .await
    .map_err(|e| e.to_string())?
}

fn get_ext_conf_at(dir: &Path, ext_id: &str) -> Result<Option<ExtConfValueDto>, String> {
    match ExtStore::new(dir.to_path_buf()).get(ext_id) {
        Ok(Some(value)) => Ok(Some(ExtConfValueDto { value })),
        Ok(None) => Ok(None),
        Err(e) => Err(wire_error(e)),
    }
}

fn set_ext_conf_at(dir: &Path, ext_id: &str, value: Value) -> Result<(), String> {
    ExtStore::new(dir.to_path_buf())
        .set(ext_id, value)
        .map_err(wire_error)
}

fn delete_ext_conf_at(dir: &Path, ext_id: &str) -> Result<bool, String> {
    ExtStore::new(dir.to_path_buf())
        .delete(ext_id)
        .map_err(wire_error)
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;

    use serde_json::json;
    use tempfile::TempDir;

    use assistant_config::ext_conf::MAX_ENTRY_BYTES;

    use super::{delete_ext_conf_at, get_ext_conf_at, set_ext_conf_at};

    fn dir() -> (TempDir, PathBuf) {
        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path().join("extensions");
        (temp, dir)
    }

    #[test]
    fn get_missing_returns_null_and_creates_nothing() {
        let (_temp, dir) = dir();
        assert_eq!(get_ext_conf_at(&dir, "serial-debug").unwrap(), None);
        assert!(!dir.exists(), "空态读取不得创建目录");
    }

    #[test]
    fn set_then_get_round_trips() {
        let (_temp, dir) = dir();
        set_ext_conf_at(&dir, "serial-debug", json!({ "baud": 115200 })).unwrap();
        let stored = get_ext_conf_at(&dir, "serial-debug").unwrap().unwrap();
        assert_eq!(stored.value, json!({ "baud": 115200 }));
    }

    #[test]
    fn delete_reports_whether_anything_was_removed() {
        let (_temp, dir) = dir();
        set_ext_conf_at(&dir, "serial-debug", json!({})).unwrap();
        assert!(delete_ext_conf_at(&dir, "serial-debug").unwrap());
        assert!(!delete_ext_conf_at(&dir, "serial-debug").unwrap());
    }

    #[test]
    fn invalid_id_is_rejected_with_prefix_and_no_disk_touch() {
        let (_temp, dir) = dir();
        let errors = [
            get_ext_conf_at(&dir, "../x").unwrap_err(),
            set_ext_conf_at(&dir, "Serial-Debug", json!({})).unwrap_err(),
            delete_ext_conf_at(&dir, "serial_debug").unwrap_err(),
        ];
        for err in errors {
            assert!(err.starts_with("invalid_id: "), "unexpected error: {err}");
        }
        assert!(!dir.exists(), "非法入参不得产生任何磁盘访问");
    }

    #[test]
    fn non_object_value_is_rejected_with_prefix_and_no_disk_touch() {
        let (_temp, dir) = dir();
        let err = set_ext_conf_at(&dir, "serial-debug", json!([1, 2])).unwrap_err();
        assert!(err.starts_with("not_object: "), "unexpected error: {err}");
        assert!(!dir.exists(), "非法值不得产生任何磁盘访问");
    }

    #[test]
    fn oversized_value_is_rejected_with_prefix_and_no_file() {
        let (_temp, dir) = dir();
        let padding = "x".repeat(MAX_ENTRY_BYTES as usize);
        let err = set_ext_conf_at(&dir, "serial-debug", json!({ "pad": padding })).unwrap_err();
        assert!(err.starts_with("too_large: "), "unexpected error: {err}");
        let path = dir.join("ext-serial-debug.json");
        assert!(!path.exists(), "超限值不得落盘");
    }

    #[test]
    fn corrupt_file_is_rejected_with_prefix() {
        let (_temp, dir) = dir();
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("ext-serial-debug.json"), b"{ not json").unwrap();
        let err = get_ext_conf_at(&dir, "serial-debug").unwrap_err();
        assert!(err.starts_with("corrupt: "), "unexpected error: {err}");
    }
}
