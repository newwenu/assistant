//! 各条目取数：每条只调 owner 的公开入口，不拼路径、不读配置。

use std::collections::HashSet;
use std::path::Path;
use std::sync::Arc;

use assistant_storage::attachment_store::AttachmentEntry;
use assistant_tools::os::index_stats;
use assistant_tools::{ToolResultStorage, ToolScratchStore};

use crate::db_state::DbState;
use crate::protocol::dto::StorageAvailabilityDto;

use super::super::entries::EntrySample;
use super::policy::config_policy;
use super::stats::{from_dir_stats, from_io};

/// `attachments`：与顶层字段同源，直接由调用方给的那份 `list_all` 结果派生。
///
/// 可回收量 = 孤儿（未被任何会话引用）的字节与条数：判据与 `build_base` 同源
/// （同一份 `entries` + 同一份引用集合），因此页面上「孤儿合计」与 `attachments` 的
/// `reclaimableBytes` 恒等。引用集合取不到时留 `null` → 资格按不可算降级（fail-closed）。
///
/// 这里只算数字，不做资格判定：`eligible` / `reason` / 确认档位全在 `entries.rs` 按登记表
/// 与规格派生；执行时删不删由 owner 在附件 ID 锁内重算引用集合决定（§3.3），本函数不参与。
pub(super) fn attachment_sample(
    entries: &[AttachmentEntry],
    referenced: Option<&HashSet<String>>,
) -> EntrySample {
    let bytes = entries.iter().map(|entry| entry.bytes).sum();
    let count = u64::try_from(entries.len()).unwrap_or(u64::MAX);
    let oldest = entries
        .iter()
        .map(|entry| i64::try_from(entry.created_at).unwrap_or(i64::MAX))
        .min();
    let newest = entries
        .iter()
        .map(|entry| i64::try_from(entry.created_at).unwrap_or(i64::MAX))
        .max();
    let mut sample = EntrySample::observed(bytes, count, oldest, newest);
    if let Some(referenced) = referenced {
        let orphans = entries
            .iter()
            .filter(|entry| !referenced.contains(&entry.id));
        let orphan_bytes = orphans.clone().map(|entry| entry.bytes).sum();
        let orphan_count = u64::try_from(orphans.count()).unwrap_or(u64::MAX);
        sample.reclaimable = Some((orphan_bytes, orphan_count));
    }
    sample
}

pub(super) fn sample_tool_results(storage: &Arc<dyn ToolResultStorage>) -> EntrySample {
    let stats = match storage.result_stats() {
        None => return EntrySample::degraded(StorageAvailabilityDto::NotImplemented),
        Some(Ok(stats)) => stats,
        Some(Err(error)) => {
            log::debug!("工具结果统计失败: {error}");
            return EntrySample::degraded(StorageAvailabilityDto::Unreadable);
        }
    };
    let mut sample = from_dir_stats(stats);
    if let Some((days, effective_since)) = storage.result_retention() {
        sample = sample.with_policy(config_policy(days, effective_since));
        // 可回收量 = 过期候选的条数与字节：与执行侧同一判据、同一遍历（`collect_expired`）。
        if days > 0 {
            if let Some(candidates) = storage.collect_expired() {
                let bytes = candidates.iter().map(|candidate| candidate.bytes).sum();
                let count = u64::try_from(candidates.len()).unwrap_or(u64::MAX);
                sample.reclaimable = Some((bytes, count));
            }
        }
    }
    sample
}

/// `tool-results` 判据现算（I79 §5.2）：缓存只存观测，策略每次读向 owner 重取。
///
/// 保留天数来自配置，属「随时可变」的判据输入；缓存若把它一起冻住，改配置后资格要
/// 滞后一个 TTL 才生效，且需要「配置变更通知缓存」的反向依赖。这里只读 owner 的内存值，
/// 不遍历目录，成本可忽略。
pub(super) fn refresh_tool_results_policy(
    storage: &Arc<dyn ToolResultStorage>,
    sample: &mut EntrySample,
) {
    sample.policy = storage
        .result_retention()
        .map(|(days, effective_since)| config_policy(days, effective_since));
}

pub(super) fn sample_index(root: &Path) -> EntrySample {
    match index_stats(root) {
        Ok(stats) => {
            let mut sample = from_dir_stats(stats);
            // `tool-index` 的可回收量就是全部索引文件：owner 判定「可重建」，管理器不自判。
            sample.reclaimable = Some((sample.bytes.unwrap_or(0), sample.count.unwrap_or(0)));
            sample
        }
        Err(error) => {
            log::debug!("索引目录统计失败: {error}");
            EntrySample::degraded(StorageAvailabilityDto::Unreadable)
        }
    }
}

/// `attachments/derived`：`list_derived` 是唯一遍历点，整目录字节即可回收量（侧车全部可重建）。
pub(super) fn derived_sample(
    entries: &[assistant_storage::attachment_store::DerivedEntry],
) -> EntrySample {
    let bytes = entries.iter().map(|entry| entry.bytes).sum();
    let count = u64::try_from(entries.len()).unwrap_or(u64::MAX);
    let oldest = entries.iter().filter_map(|entry| entry.modified_at).min();
    let newest = entries.iter().filter_map(|entry| entry.modified_at).max();
    let mut sample = EntrySample::observed(bytes, count, oldest, newest);
    sample.reclaimable = Some((bytes, count));
    sample
}

pub(super) fn sample_mascot(root: &Path) -> EntrySample {
    from_io(crate::cmd::mascot_asset::asset_stats(root))
}

pub(super) fn sample_crashes(root: &Path) -> EntrySample {
    from_io(assistant_crash::dump_stats(root))
}

/// `logs`：日志目录由 `tauri-plugin-log` 轮转，插件不暴露 stats API。
///
/// 目录本身是应用自有路径（`AppDirs::logs()`），因此走与 `mascot-assets` 相同的
/// [`crate::app_dirs::fs_stats::tree_stats`]（伴生文件同口径计入，见该模块说明）。
/// 回收仍归插件，管理器只观测。
pub(super) fn sample_logs(root: &Path) -> EntrySample {
    from_io(crate::app_dirs::fs_stats::tree_stats(root))
}

/// `tool-scratch`：shell 临时区（I77 §3.8）。观测与清空共用所有者同一份遍历（`dir_tree_stats`），
/// 用户清空是整根全清，故 `reclaimable` 直接等于整根字节与条目数（与 `tool-index` 同档）。
pub(super) fn sample_scratch(store: &Arc<dyn ToolScratchStore>) -> EntrySample {
    let stats = match store.stats() {
        Ok(stats) => stats,
        Err(error) => {
            log::debug!("临时区统计失败: {error}");
            return EntrySample::degraded(StorageAvailabilityDto::Unreadable);
        }
    };
    let mut sample = from_dir_stats(stats);
    sample.reclaimable = Some((sample.bytes.unwrap_or(0), sample.count.unwrap_or(0)));
    sample
}

/// `EBWebView`：WebView2 profile 整棵树由应用接管观测，可回收量只算缓存白名单子目录。
///
/// `bytes` 是整棵树（与扫描同一棵树 ⇒ `residualBytes` 只剩噪声量级）；`reclaimable`
/// 是缓存子目录求和——用户态部分（Cookies / Local Storage / IndexedDB）不删，因此
/// 不塞进 `residualBytes`，而是让「可回收 < 已记录」由两个量表达（§13.3.4）。
pub(super) fn sample_webview(profile: &Path) -> EntrySample {
    match crate::app_dirs::webview_profile::profile_stats(profile) {
        Ok((stats, cache)) => {
            let mut sample = from_dir_stats(stats);
            sample.reclaimable = Some(cache);
            sample
        }
        Err(error) => {
            log::debug!("WebView2 profile 统计失败: {error}");
            EntrySample::degraded(StorageAvailabilityDto::Unreadable)
        }
    }
}

/// `config/config.json` / `config/orb-config.json` / `config/mascot-config.json`：core 侧配置文件，只 `metadata`、不读内容、不开库（与 `assistant.db` 同形）。
///
/// 文件不存在 → `file_stats` 返回全零 → [`from_io`] 折成 `missing` / `0 B`（`missing` 是
/// 合法状态：仅 Linux 上 config 基根与数据基根分离，这些条目恒 `missing`；Windows / macOS
/// 上两基根同值，文件在数据基根的 `config/` 子目录下被读到，§13.4.4）；
/// 其余 IO 失败降级 `unreadable`，绝不把「不知道」写成 `0`。
pub(super) fn sample_config_file(path: &Path) -> EntrySample {
    from_io(crate::app_dirs::fs_stats::file_stats(path))
}

/// `config/extensions`：扩展配置目录（I27 §5.5）。目录条目走单层统计——递归会走进 `extensions/`
/// 之外的任何东西，而 `SelfFilesOnly` 的语义就是「只看第一层」（伴生 `.tmp` 同口径计入）。
pub(super) fn sample_ext_dir(root: &Path) -> EntrySample {
    from_io(crate::app_dirs::fs_stats::self_files_stats(root))
}

/// `assistant.db`：主库只读 `metadata`；失败按 `unavailable`（文件正在替换 / 迁移，§7.1 特例 2）。
pub(super) fn sample_database(db: &DbState) -> EntrySample {
    match db.db_file_stats() {
        Ok(stats) => from_dir_stats(stats),
        Err(error) => {
            log::debug!("主库文件统计失败: {error}");
            EntrySample::degraded(StorageAvailabilityDto::Unavailable)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(id: &str, bytes: u64, created_at: u64) -> AttachmentEntry {
        AttachmentEntry {
            id: id.to_string(),
            bytes,
            created_at,
        }
    }

    #[test]
    fn attachment_sample_matches_list_all() {
        let entries = vec![entry("a.png", 10, 100), entry("b.pdf", 20, 200)];
        let sample = attachment_sample(&entries, None);
        assert_eq!(sample.bytes, Some(30));
        assert_eq!(sample.count, Some(2));
        assert_eq!(sample.oldest_at, Some(100));
        assert_eq!(sample.newest_at, Some(200));
        assert_eq!(sample.availability, StorageAvailabilityDto::Available);
    }

    /// `attachments` 的可回收量只算孤儿：引用集合里的 ID 不计入。
    #[test]
    fn attachment_sample_reclaimable_counts_only_orphans() {
        let entries = vec![entry("a.png", 10, 100), entry("b.pdf", 20, 200)];
        let referenced: HashSet<String> = ["a.png".to_string()].into_iter().collect();
        let sample = attachment_sample(&entries, Some(&referenced));
        assert_eq!(sample.reclaimable, Some((20, 1)), "只算未被引用的那份");
        let none: HashSet<String> = HashSet::new();
        let sample = attachment_sample(&entries, Some(&none));
        assert_eq!(sample.reclaimable, Some((30, 2)), "全无引用时全部可回收");
    }

    #[test]
    fn empty_attachments_are_missing_not_degraded() {
        let sample = attachment_sample(&[], None);
        assert_eq!(sample.bytes, Some(0));
        assert_eq!(sample.count, Some(0));
        assert_eq!(sample.availability, StorageAvailabilityDto::Missing);
    }

    /// V6：基根分离时 `sample_config_file` 只读配置基根下的文件，不被数据基根同名文件误导。
    #[test]
    fn config_sample_follows_config_base_not_data_base() {
        use crate::app_dirs::registry::{find_by_core, CoreEntry};

        let dir = tempfile::tempdir().expect("tempdir");
        let data = dir.path().join("data");
        let local = dir.path().join("local");
        let config = dir.path().join("config");
        std::fs::create_dir_all(&data).expect("建 data");
        std::fs::create_dir_all(&config).expect("建 config");
        let dirs = crate::app_dirs::AppDirs::with_bases_and_config(data.clone(), local, config);
        let path = dirs.managed_path_of(CoreEntry::Config);

        let key = find_by_core(CoreEntry::Config).expect("已登记").key;
        let decoy = data.join(key);
        std::fs::create_dir_all(decoy.parent().expect("陷阱父目录")).expect("建陷阱父目录");
        std::fs::write(&decoy, b"xxxx").expect("写数据基根同名文件");
        std::fs::create_dir_all(path.parent().expect("配置父目录")).expect("建配置父目录");
        std::fs::write(&path, b"yy").expect("写配置基根文件");

        let sample = sample_config_file(&path);
        assert_eq!(sample.availability, StorageAvailabilityDto::Available);
        assert_eq!(sample.bytes, Some(2), "只读配置基根下的那份");
        assert_eq!(sample.count, Some(1));
    }
}
