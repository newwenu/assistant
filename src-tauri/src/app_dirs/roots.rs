use std::fmt;
use std::path::{Path, PathBuf};

use assistant_config::constant::APP_IDENTIFIER;

use super::dir_name;
use super::registry::{self, CoreEntry, RootScope};

/// 基根解析失败：不做任何回退（不落相对路径、不落当前目录、不落默认值）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DirError {
    DataDirUnavailable,
    LocalDataDirUnavailable,
    ConfigDirUnavailable,
}

impl fmt::Display for DirError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DataDirUnavailable => write!(f, "无法解析应用数据根目录"),
            Self::LocalDataDirUnavailable => write!(f, "无法解析应用本地数据根目录"),
            Self::ConfigDirUnavailable => write!(f, "无法解析应用配置根目录"),
        }
    }
}

impl std::error::Error for DirError {}

/// 受管目录的唯一拼串点：基根与第一层目录名只在这里拼接。
///
/// 只在应用层使用；`crates/` 下的库只接收调用方传入的根路径。
/// 可选能力不在此列：它从 `data()` 取根，目录名自持于自己的 `cmd/<feature>/` 模块，
/// 从而保证关闭特性后这些路径知识不进入编译产物。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppDirs {
    data: PathBuf,
    local: PathBuf,
    config: PathBuf,
}

impl AppDirs {
    /// 解析基根：`dirs::data_dir()` / `dirs::data_local_dir()` / `dirs::config_dir()`
    /// 各加 `APP_IDENTIFIER`。
    ///
    /// 幂等、无副作用，可在 Tauri 初始化之前调用（日志插件构建期、崩溃安装期）。
    /// 三者**逐项** `ok_or`：不做任何回退，解析失败即 `DirError`（I84 §3.2 约束 1）。
    pub fn resolve() -> Result<Self, DirError> {
        let data = dirs::data_dir().ok_or(DirError::DataDirUnavailable)?;
        let local = dirs::data_local_dir().ok_or(DirError::LocalDataDirUnavailable)?;
        let config = dirs::config_dir().ok_or(DirError::ConfigDirUnavailable)?;
        Ok(Self::with_bases_and_config(
            data.join(APP_IDENTIFIER),
            local.join(APP_IDENTIFIER),
            config.join(APP_IDENTIFIER),
        ))
    }

    /// 测试注入：直接给出两个已带标识符的基根。
    ///
    /// `config` 取 `data` 同值：与 Windows / macOS 生产语义一致，既有调用点零改动（I84 §3.2 约束 3）。
    pub fn with_bases(data: PathBuf, local: PathBuf) -> Self {
        Self::with_bases_and_config(data.clone(), local, data)
    }

    /// 测试注入：三个基根各自给出，用于「配置基根与数据基根分离」的场景（Linux 语义）。
    pub fn with_bases_and_config(data: PathBuf, local: PathBuf, config: PathBuf) -> Self {
        Self {
            data,
            local,
            config,
        }
    }

    pub fn data(&self) -> &Path {
        &self.data
    }

    pub fn local(&self) -> &Path {
        &self.local
    }

    /// 配置基根：配置类条目（`E15` / `E17` / `E18`）的唯一基根。
    ///
    /// 只供 `join_segments` 使用；不为任何配置条目新增专用 getter（I84 §3.3 / INV4）。
    pub fn config(&self) -> &Path {
        &self.config
    }

    pub fn database(&self) -> PathBuf {
        self.path_for(dir_name::DATABASE)
    }

    pub fn attachments(&self) -> PathBuf {
        self.path_for(dir_name::ATTACHMENTS)
    }

    pub fn tool_results(&self) -> PathBuf {
        self.path_for(dir_name::TOOL_RESULTS)
    }

    /// 行索引缓存根（`super_read` 的 `index_root`，I58 §3.5）。
    /// 与 `tool_results()` 同根：都是可重建的工具产物，删掉只会导致重建。
    pub fn indexes(&self) -> PathBuf {
        self.path_for(dir_name::TOOL_INDEX)
    }

    /// shell 临时区基根（`scratch://` 域，I73 §3.8）：会话段由应用层
    /// `scratch_root_for` 派生，故这里只给基根，与 `tool_results()` 同形态。
    pub fn tool_scratch(&self) -> PathBuf {
        self.path_for(dir_name::TOOL_SCRATCH)
    }

    pub fn mascot_assets(&self) -> PathBuf {
        self.path_for(dir_name::MASCOT_ASSETS)
    }

    /// 诊断产物落在 local 根：不进漫游、不进持久引用。
    pub fn logs(&self) -> PathBuf {
        self.path_for(dir_name::LOGS)
    }

    /// 与 `logs()` 同根，诊断数据集中在一处。
    pub fn crashes(&self) -> PathBuf {
        self.path_for(dir_name::CRASHES)
    }

    /// WebView2 的 user data folder（`E14`）：与 Tauri 在 Windows / Linux 未指定
    /// `data_directory` 时强制的 `app_local_data_dir()` 同值，故直接取 `local()`。
    ///
    /// 应用接管的是「落点声明」：编程创建窗口显式传入该值，不再依赖 Tauri 内部默认；
    /// 值不变，因此不迁移、不产生第二份 profile。
    pub fn webview_data_directory(&self) -> PathBuf {
        self.local().to_path_buf()
    }

    /// WebView2 在 user data folder 下固定创建的 profile 子目录（`E14` 的观测 / 创建 / 清理落点）。
    pub fn webview_profile(&self) -> PathBuf {
        self.path_for(dir_name::WEBVIEW_PROFILE)
    }

    /// 建窗前保证 profile 目录存在：不依赖 WebView2 首次启动的副作用。
    ///
    /// 非 Windows 直接返回——`EBWebView` 是 WebView2 专属目录，别处不建空目录，
    /// 避免把「不存在的落点」造成 0 B 假条目（§13.3.7）。
    pub fn ensure_webview_profile(&self) -> std::io::Result<()> {
        if !cfg!(windows) {
            return Ok(());
        }
        std::fs::create_dir_all(self.webview_profile())
    }

    /// 受管条目的唯一拼串点：段序列与基根来自登记表（V19 / G4）。
    ///
    /// `T5`（`E14`）与 `T6`（`E15` / `E17` / `E18`）共用：调用方只给条目身份，不复制任何段字面量，
    /// 也不新增配置专用 getter（§13.4.3 第 5 条）。条目未登记时直接 panic——登记表是
    /// 编译期常量，未登记即代码错误。
    pub fn managed_path_of(&self, entry: CoreEntry) -> PathBuf {
        let root = registry::find_by_entry(entry.id())
            .unwrap_or_else(|| panic!("managed entry `{}` missing from registry", entry.id()));
        self.join_segments(root)
    }

    /// 按首段拼路径（目录名型条目专用；首段在登记表中唯一）。
    ///
    /// `E2` 与 `E1` 共享 `attachments`，`find_by_first_segment` 返回先登记的 `E1`，
    /// 因此 `attachments()` 只到首层。
    fn path_for(&self, first_segment: &str) -> PathBuf {
        let root = registry::find_by_first_segment(first_segment)
            .unwrap_or_else(|| panic!("managed root `{first_segment}` missing from registry"));
        self.join_segments(root)
    }

    fn join_segments(&self, root: &registry::ManagedRoot) -> PathBuf {
        let base = match root.scope {
            RootScope::Data => &self.data,
            RootScope::Local => &self.local,
            RootScope::Config => &self.config,
        };
        let mut path = base.clone();
        for segment in root.segments {
            path.push(segment);
        }
        path
    }

    /// asset 协议作用域：`["$APPDATA/mascot-assets/**", "$APPDATA/attachments/*"]`。
    ///
    /// 唯一用途是与 `tauri.conf.json` 的 `assetProtocol.scope.allow` 做相等断言。
    /// `attachments` 用 `*` 而非 `**`：`derived/` 侧车只供后端读取，不经 asset 协议暴露。
    pub fn asset_scopes() -> Vec<String> {
        vec![
            format!("$APPDATA/{}/**", dir_name::MASCOT_ASSETS),
            format!("$APPDATA/{}/*", dir_name::ATTACHMENTS),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn injected() -> AppDirs {
        AppDirs::with_bases(PathBuf::from("/data/root"), PathBuf::from("/local/root"))
    }

    #[test]
    fn maps_every_managed_entry() {
        let dirs = injected();
        assert_eq!(dirs.data(), Path::new("/data/root"));
        assert_eq!(dirs.local(), Path::new("/local/root"));
        assert_eq!(dirs.database(), PathBuf::from("/data/root/assistant.db"));
        assert_eq!(dirs.attachments(), PathBuf::from("/data/root/attachments"));
        assert_eq!(
            dirs.tool_results(),
            PathBuf::from("/data/root/tool-results")
        );
        assert_eq!(dirs.indexes(), PathBuf::from("/data/root/tool-index"));
        assert_eq!(
            dirs.mascot_assets(),
            PathBuf::from("/data/root/mascot-assets")
        );
    }

    #[test]
    fn diagnostics_live_under_local_root() {
        let dirs = injected();
        assert_eq!(dirs.logs(), PathBuf::from("/local/root/logs"));
        assert_eq!(dirs.crashes(), PathBuf::from("/local/root/crashes"));
        assert_ne!(dirs.logs(), dirs.data().join(dir_name::LOGS));
        assert_ne!(dirs.crashes(), dirs.data().join(dir_name::CRASHES));
    }

    #[test]
    fn asset_scopes_cover_previews_but_not_derived() {
        assert_eq!(
            AppDirs::asset_scopes(),
            vec![
                "$APPDATA/mascot-assets/**".to_string(),
                "$APPDATA/attachments/*".to_string(),
            ]
        );
    }

    #[test]
    fn resolve_is_idempotent() {
        let first = AppDirs::resolve().expect("system data dirs are resolvable in tests");
        let second = AppDirs::resolve().expect("system data dirs are resolvable in tests");
        assert_eq!(first, second);
        assert!(first.data().ends_with(APP_IDENTIFIER));
        assert!(first.local().ends_with(APP_IDENTIFIER));
        assert!(first.config().ends_with(APP_IDENTIFIER));
        assert_eq!(
            first.config(),
            dirs::config_dir()
                .expect("system config dir is resolvable in tests")
                .join(APP_IDENTIFIER)
        );
    }

    /// V4：两参构造令 `config == data`，配置条目落在数据基根的 `config/` 子目录（同基根平台生产语义）。
    #[test]
    fn with_bases_places_config_entries_on_data_base() {
        let dirs = injected();
        assert_eq!(dirs.config(), dirs.data());
        for (entry, name) in [
            (CoreEntry::Config, "config.json"),
            (CoreEntry::OrbConfig, "orb-config.json"),
            (CoreEntry::MascotConfig, "mascot-config.json"),
        ] {
            assert_eq!(
                dirs.managed_path_of(entry),
                PathBuf::from("/data/root/config").join(name),
                "{}",
                entry.id()
            );
        }
    }

    /// V4：三基根分离时配置条目跟随 `config` 基根，数据条目仍跟随 `data` 基根。
    #[test]
    fn with_bases_and_config_places_config_entries_on_config_base() {
        let dirs = AppDirs::with_bases_and_config(
            PathBuf::from("/data/root"),
            PathBuf::from("/local/root"),
            PathBuf::from("/config/root"),
        );
        for (entry, name) in [
            (CoreEntry::Config, "config.json"),
            (CoreEntry::OrbConfig, "orb-config.json"),
            (CoreEntry::MascotConfig, "mascot-config.json"),
        ] {
            assert_eq!(
                dirs.managed_path_of(entry),
                PathBuf::from("/config/root/config").join(name),
                "{}",
                entry.id()
            );
        }
        assert_eq!(
            dirs.managed_path_of(CoreEntry::Attachments),
            PathBuf::from("/data/root/attachments")
        );
    }
}
