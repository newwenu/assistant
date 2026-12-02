//! 打开受管条目的落点目录（I81）。
//!
//! 与「采样 / 对账 / 回收」互不相关的变化原因，故独立成文件（`CODE-SPLIT-PRINCIPLE` §1）。
//!
//! 三段分离是硬要求（I81 §5.3）：`open_target` 只做身份判定、`managed_path_of` 只拼串、
//! [`probe_openable`] 只判落点，唯一副作用 `open_path` 只留在命令体——
//! 这样「不存在 / 不是目录 / IO 错误」三种结果都能用任意路径直接单测（V10–V12）。

use std::path::Path;

use tauri::command;

use crate::app_dirs::registry::{self, ManagedRoot};

/// 身份判定：`None` = 未登记、不可开，或属可选分区（I81 D5 / D10）。
///
/// 纯函数：不碰磁盘、不碰 Tauri 状态。分区条目不在 `registry::MANAGED_ROOTS` 里，
/// 因此 `find` 即落空，core 侧不需要（也不允许）写任何分区 `key` 字面量（INV7）。
fn open_target(key: &str) -> Option<&'static ManagedRoot> {
    let root = registry::find(key)?;
    registry::openable(root).then_some(root)
}

/// 落点判定：`Ok(false)` = 不存在或不是目录；`Err` = 其它 IO 错误（I81 D6 / D7）。
///
/// 路径由调用方给（生产 = `managed_path_of`，单测 = 临时目录），因此可直接驱动。
/// **不调 `open_path`**（调了单测就会真的开窗），**也不创建目录**（INV4 / X9）。
fn probe_openable(path: &Path) -> Result<bool, String> {
    match std::fs::metadata(path) {
        Ok(meta) => Ok(meta.is_dir()),
        // 不存在与「不是目录」同为不可打开（`open_attachment` 同形）。
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(e.to_string()),
    }
}

/// 打开条目的落点目录：入参只有 `key`，落点由后端从登记表拼出（INV1 / X1）。
///
/// 返回语义见 I81 §5.4：`Ok(true)` 已交给系统文件管理器；`Ok(false)` 正常不可开；
/// `Err` 读取 / 打开失败。
#[command]
pub async fn open_storage_entry_dir(key: String) -> Result<bool, String> {
    tauri::async_runtime::spawn_blocking(move || {
        // 先判 key，再解析基根：未知 key 不该因基根失败而变成 Err。
        let Some(root) = open_target(&key) else {
            return Ok(false);
        };

        let dirs = crate::app_dirs::AppDirs::resolve().map_err(|e| e.to_string())?;
        let path = dirs.managed_path_of(root.entry);
        if !probe_openable(&path)? {
            return Ok(false);
        }

        tauri_plugin_opener::open_path(path.as_path(), None::<&str>).map_err(|e| e.to_string())?;
        Ok(true)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app_dirs::AppDirs;
    use std::path::PathBuf;

    fn dirs() -> AppDirs {
        AppDirs::with_bases(PathBuf::from("/data/root"), PathBuf::from("/local/root"))
    }

    /// V6：未登记 key 恒 `None`，且判定过程不碰磁盘。
    #[test]
    fn unregistered_key_has_no_target() {
        assert!(open_target("not-registered").is_none());
        assert!(open_target("").is_none());
        assert!(open_target("attachments/derived/deeper").is_none());
    }

    /// V7 / INV7：可选分区 key 恒 `None`——core 不感知任何分区条目。
    ///
    /// 用例用可选首段 + 自造子段，不写真实分区 `key` 字面量。
    #[test]
    fn optional_section_keys_have_no_target() {
        let optional = format!("{}/db", registry::OPTIONAL_SEGMENTS[0]);
        assert!(open_target(&optional).is_none());
        assert!(registry::find(&optional).is_none());
    }

    /// V8：可开判据为假的核心条目（单文件）恒 `None`。
    #[test]
    fn single_file_entries_have_no_target() {
        for key in [
            "assistant.db",
            "config/config.json",
            "config/orb-config.json",
            "config/mascot-config.json",
        ] {
            assert!(open_target(key).is_none(), "{key} 不该有打开入口");
        }
    }

    /// V9：可开 key 有落点，落点与登记段序列在对应基根下展开一致（显式期望，不由实现自证）。
    #[test]
    fn openable_keys_resolve_to_segment_paths() {
        let dirs = dirs();
        let expected: &[(&str, &str)] = &[
            ("attachments", "/data/root/attachments"),
            ("attachments/derived", "/data/root/attachments/derived"),
            ("tool-results", "/data/root/tool-results"),
            ("tool-index", "/data/root/tool-index"),
            ("mascot-assets", "/data/root/mascot-assets"),
            ("logs", "/local/root/logs"),
            ("crashes", "/local/root/crashes"),
            ("EBWebView", "/local/root/EBWebView"),
            ("config/extensions", "/data/root/config/extensions"),
            ("tool-scratch", "/local/root/tool-scratch"),
        ];
        for (key, path) in expected {
            let root = open_target(key).expect("可开 key 必须有落点");
            assert_eq!(
                dirs.managed_path_of(root.entry),
                PathBuf::from(*path),
                "{key}"
            );
        }
    }

    /// V10：落点不存在时 `Ok(false)`，且探测前后都不创建目录（INV4 / X9）。
    #[test]
    fn missing_path_is_not_openable_and_is_not_created() {
        let dir = tempfile::tempdir().expect("临时目录应可创建");
        let missing = dir.path().join("never-created");
        assert!(!missing.exists());
        assert_eq!(probe_openable(&missing), Ok(false));
        assert!(!missing.exists(), "探测不得创建目录");
    }

    /// V11：落点是普通文件时 `Ok(false)`（只判 `is_dir`）。
    #[test]
    fn regular_file_is_not_openable() {
        let dir = tempfile::tempdir().expect("临时目录应可创建");
        let file = dir.path().join("plain.txt");
        std::fs::write(&file, b"x").expect("临时文件应可写");
        assert_eq!(probe_openable(&file), Ok(false));
        assert_eq!(probe_openable(dir.path()), Ok(true));
    }

    /// V12：非 `NotFound` 的 IO 错误升格为 `Err`（路径含 NUL：两平台均在路径转换阶段报错）。
    #[test]
    fn non_not_found_error_is_reported() {
        let result = probe_openable(Path::new("\0"));
        assert!(result.is_err(), "非 NotFound 的 IO 错误必须升格为 Err");
    }
}
