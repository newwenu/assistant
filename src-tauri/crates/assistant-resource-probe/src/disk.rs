//! 磁盘余量事实（I93b）：回答「这条路径所在的盘还剩多少可用字节」。
//!
//! 只给事实：不缓存（J4）、不做阈值判定（J7）、不新增命令（J3）。
//! 不可得返回 `None`，不返回 `0`——`0` 是「盘已满」，语义相反（T3）。

use std::path::Path;

use sysinfo::{Disk, Disks};

/// `path` 所在盘的可用字节（T1）。
///
/// `path` 不存在时沿父目录上溯到第一个存在者再取（J5）：消费方的目标通常是
/// 「将要创建的目录」，它此刻必然不存在。无可枚举盘时 `None`（J6）。
///
/// 不缓存（J4）、不 panic：枚举失败与无匹配都落到 `None`，事实缺失不是错误。
pub fn available_space(path: &Path) -> Option<u64> {
    let anchor = existing_ancestor(path)?;
    let disks = Disks::new_with_refreshed_list().ok()?;

    let mut matched: Option<(&Disk, usize)> = None;
    for disk in &disks {
        let mount = disk.mount_point();
        if !mount_is_prefix(anchor, mount) {
            continue;
        }
        // 挂载点重叠时取最深者（如 `/` 与 `/home` 同时挂载），否则会答错盘（K3）
        let depth = mount.components().count();
        if matched.is_none_or(|(_, best)| depth > best) {
            matched = Some((disk, depth));
        }
    }

    matched.map(|(disk, _)| disk.available_space())
}

/// 上溯到第一个存在的祖先；一路不存在（含盘符本身不存在）返回 `None`。
fn existing_ancestor(path: &Path) -> Option<&Path> {
    let mut current = path;
    loop {
        if current.exists() {
            return Some(current);
        }
        current = current.parent()?;
    }
}

/// 盘符大小写不敏感是 Windows 独有的比较规则，`Path::starts_with` 只做精确组件比较。
#[cfg(windows)]
fn mount_is_prefix(path: &Path, mount: &Path) -> bool {
    let path_text = path.to_string_lossy().to_lowercase();
    let mount_root = mount.to_string_lossy().to_lowercase();
    let mount_root = mount_root.trim_end_matches('\\');
    path_text == mount_root
        || path_text
            .strip_prefix(mount_root)
            .is_some_and(|rest| rest.starts_with('\\'))
}

#[cfg(not(windows))]
fn mount_is_prefix(path: &Path, mount: &Path) -> bool {
    path.starts_with(mount)
}
