// 受管目录登记表：core 14 条资源监视条目的唯一来源。
//
// 本模块只描述「哪个基根、哪一段、归哪条条目、由谁提供、是否参与对账」，
// 不做路径拼接（拼接在 `roots.rs`）、不读配置、不访问磁盘。
// 新增受管目录 = 加一个 `dir_name` 常量且加一条登记；只做前者由 V19 单测直接判红。
//
// 可选功能条目**不在这里**：它们由功能 crate 自述（见
// `cmd::storage::section`），core 只保留首段事实 [`OPTIONAL_SEGMENTS`]（G16 / G19）。

use assistant_config::conf_group::ConfGroup;
use assistant_config::constant::CONF_SUBDIR;
use assistant_config::ext_conf::EXTS_DIR_NAME;
use assistant_config::{app_conf::AppConf, mascot_conf::MascotConf, orb_conf::OrbConf};

use super::dir_name;

/// 条目风险档（I61 §3.6 硬约束 5–6）：core 据此派生 `confirmation`，**不进 wire**。
///
/// 与 `action` 无关：风险档是「删这个东西有多危险」的登记事实，不是「这个动作需要多强确认」。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RiskTier {
    Low,
    Medium,
    High,
    /// 禁止回收（业务数据 / 插件自持）。
    Forbidden,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RootScope {
    Data,
    Local,
    /// 配置基根：`dirs::config_dir()/APP_IDENTIFIER`，由 `assistant-config` 的
    /// `ConfGroup::get_conf_dir()` 独立实现（I84 §3.1 / D3）。
    Config,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RootCoverage {
    /// 单文件（如 `assistant.db`）。
    SingleFile,
    /// 只统计该目录的第一层文件，不含子目录（如 `attachments`、`tool-index`）。
    SelfFilesOnly,
    /// 递归整棵子树（如 `attachments/derived`）。
    RecursiveTree,
}

/// 采样档：回答「这条在不在响应内算」，不回答「这条大概多慢」（I79 §4.1）。
///
/// 判据是计算形状（结构性上界 + 无重复遍历成本），不是实测耗时估计：
/// 耗时随机器与数据量漂移，无法在登记表里诚实声明。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StatsMode {
    /// 在响应内计算；`SAMPLE_TIMEOUT` 是它的预算，超时即「声明说谎」（I79 §4.4）。
    Inline,
    /// 不在响应内计算：读缓存，缺失 / 过期由后台补算（I79 §5、§6）。
    Deferred,
}

/// core 条目身份（§4.3）：`E*` 的单点定义。
///
/// 登记表与所有「按条目分支」都以本枚举为准，`id()` 是仓库里唯一写出 `E` 字面量的地方
/// （测试除外）。因此 `decl` / `eligibility` / `execute` 的 `match` 是对封闭集合穷尽匹配：
/// 新增 / 删除条目时编译器直接点名漏改的分支，不会退化成「匹配不到就静默继续」。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CoreEntry {
    Attachments,
    AttachmentsDerived,
    ToolResults,
    ToolIndex,
    MascotAssets,
    Database,
    Logs,
    Crashes,
    /// WebView2 profile，Windows 专属
    WebViewProfile,
    /// 主配置 `config.json`
    Config,
    /// 悬浮球配置 `orb-config.json`
    OrbConfig,
    /// 吉祥物配置 `mascot-config.json`
    MascotConfig,
    /// 扩展配置目录 `config/extensions/`，一条目一文件
    ExtConf,
    /// shell 临时区 `tool-scratch`，I73 §3.8
    ToolScratch,
}

impl CoreEntry {
    /// core 14 条全集（自检与测试用；顺序即对外 id 顺序）。
    pub const ALL: &'static [Self] = &[
        Self::Attachments,
        Self::AttachmentsDerived,
        Self::ToolResults,
        Self::ToolIndex,
        Self::MascotAssets,
        Self::Database,
        Self::Logs,
        Self::Crashes,
        Self::WebViewProfile,
        Self::Config,
        Self::OrbConfig,
        Self::MascotConfig,
        Self::ToolScratch,
        Self::ExtConf,
    ];

    /// 对外条目 id：只用于跨 crate 分区自述查重与日志 / panic 文案。
    pub const fn id(self) -> &'static str {
        match self {
            Self::Attachments => "E1",
            Self::AttachmentsDerived => "E2",
            Self::ToolResults => "E3",
            Self::ToolIndex => "E4",
            Self::MascotAssets => "E5",
            Self::Database => "E6",
            Self::Logs => "E12",
            Self::Crashes => "E13",
            Self::WebViewProfile => "E14",
            Self::Config => "E15",
            Self::OrbConfig => "E17",
            Self::MascotConfig => "E18",
            Self::ExtConf => "E20",
            Self::ToolScratch => "E19",
        }
    }
}

/// core 条目的提供方标签：封闭枚举，展示文本只由 [`Owner::label`] 产出。
///
/// 与 [`crate::cmd::storage::entries::EntryView::owner`]（`&'static str`）的分工：本枚举只覆盖
/// core 14 条（13 个不同标签，`attachments/derived` 与 `attachments` 同为 `AttachmentStore`）；可选分区条目的 owner
/// 由分区自述、是开放集，两者在 `EntryView` 汇合为展示文本。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Owner {
    AttachmentStore,
    FileToolResultStorage,
    SuperIndex,
    MascotAssets,
    DbState,
    LogPlugin,
    CrashPlugin,
    WebView2,
    AppConf,
    OrbConf,
    MascotConf,
    ExtConf,
    ToolScratchStore,
}

impl Owner {
    /// 展示文本：与登记表历史字面量逐字一致（wire `owner` 字段不变）。
    pub const fn label(self) -> &'static str {
        match self {
            Self::AttachmentStore => "AttachmentStore",
            Self::FileToolResultStorage => "FileToolResultStorage",
            Self::SuperIndex => "SuperIndex",
            Self::MascotAssets => "MascotAssets",
            Self::DbState => "DbState",
            Self::LogPlugin => "tauri-plugin-log",
            Self::CrashPlugin => "assistant-crash",
            Self::WebView2 => "WebView2",
            Self::AppConf => "AppConf",
            Self::OrbConf => "OrbConf",
            Self::MascotConf => "MascotConf",
            Self::ExtConf => "ExtConf",
            Self::ToolScratchStore => "ToolScratchStore",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ManagedRoot {
    /// 条目身份（单点定义见 [`CoreEntry`]）。
    pub entry: CoreEntry,
    /// 稳定身份（不是路径；等于 `segments` 用 `/` 连接）。
    pub key: &'static str,
    pub scope: RootScope,
    /// 段序列；首段即对账单位。
    pub segments: &'static [&'static str],
    pub coverage: RootCoverage,
    pub owner: Owner,
    /// 采样档（I79 §4.2）：`Inline` 在响应内算，`Deferred` 读缓存 + 后台补算。
    ///
    /// 与 `coverage` / `inventory` 同层的登记事实，不属于「能不能回收」的静态声明表。
    pub stats_mode: StatsMode,
    /// 风险档（§3.6 硬约束 5–6）：core 只据此派生 `confirmation`，不进 wire。
    pub risk: RiskTier,
    /// 该 scope 是否参与余量对账（`false` = 只分类、不遍历子树，见 OQ11）。
    ///
    /// `logs` 为 `false`：日志由外部组件自持、内容全归本条目（不存在未认领项），
    /// 且对账扫描与条目观测是两次独立遍历，持续写入会让登记值与扫描值来自两个时刻，
    /// 减法必然产生假余量 / 假负数。关闭对账只关掉扫描与减法，不关掉登记与分类。
    pub inventory: bool,
}

pub const MANAGED_ROOTS: &[ManagedRoot] = &[
    ManagedRoot {
        entry: CoreEntry::Attachments,
        key: "attachments",
        scope: RootScope::Data,
        segments: &[dir_name::ATTACHMENTS],
        coverage: RootCoverage::SelfFilesOnly,
        owner: Owner::AttachmentStore,
        // `attachments` 恒 `Inline`（INV1）：账本来源，必须与顶层字段同源；`list_all` 已在命令层付过一次。
        stats_mode: StatsMode::Inline,
        risk: RiskTier::High,
        inventory: true,
    },
    ManagedRoot {
        entry: CoreEntry::AttachmentsDerived,
        key: "attachments/derived",
        scope: RootScope::Data,
        segments: &[dir_name::ATTACHMENTS, "derived"],
        coverage: RootCoverage::RecursiveTree,
        owner: Owner::AttachmentStore,
        // 条数由 `derived/` 自身驱动、无结构上界（侧车随附件与抽取行为增长）。
        stats_mode: StatsMode::Deferred,
        risk: RiskTier::Low,
        inventory: true,
    },
    ManagedRoot {
        entry: CoreEntry::ToolResults,
        key: "tool-results",
        scope: RootScope::Data,
        segments: &[dir_name::TOOL_RESULTS],
        coverage: RootCoverage::RecursiveTree,
        owner: Owner::FileToolResultStorage,
        // 递归整树 + `collect_expired` 二次遍历；规模由会话与工具调用量决定。
        stats_mode: StatsMode::Deferred,
        risk: RiskTier::Medium,
        inventory: true,
    },
    ManagedRoot {
        entry: CoreEntry::ToolIndex,
        key: "tool-index",
        scope: RootScope::Data,
        segments: &[dir_name::TOOL_INDEX],
        coverage: RootCoverage::SelfFilesOnly,
        owner: Owner::SuperIndex,
        // `index_stats` 是**递归**遍历（不是单层枚举）；索引文件数 = 被工具读写过的
        // 源文件数 × 修订数，由用户行为驱动、无结构上界。
        stats_mode: StatsMode::Deferred,
        risk: RiskTier::Low,
        inventory: true,
    },
    ManagedRoot {
        entry: CoreEntry::MascotAssets,
        key: "mascot-assets",
        scope: RootScope::Data,
        segments: &[dir_name::MASCOT_ASSETS],
        coverage: RootCoverage::RecursiveTree,
        owner: Owner::MascotAssets,
        // 素材类型是封闭枚举、单文件有 `MAX_ASSET_BYTES` 上限，递归但结构性有界。
        stats_mode: StatsMode::Inline,
        risk: RiskTier::High,
        inventory: true,
    },
    ManagedRoot {
        entry: CoreEntry::Database,
        key: "assistant.db",
        scope: RootScope::Data,
        segments: &[dir_name::DATABASE],
        coverage: RootCoverage::SingleFile,
        owner: Owner::DbState,
        // 单文件 `metadata`。
        stats_mode: StatsMode::Inline,
        risk: RiskTier::Forbidden,
        inventory: true,
    },
    ManagedRoot {
        entry: CoreEntry::Logs,
        key: "logs",
        scope: RootScope::Local,
        segments: &[dir_name::LOGS],
        coverage: RootCoverage::RecursiveTree,
        owner: Owner::LogPlugin,
        // 递归整树 + 外部插件持续写入。
        stats_mode: StatsMode::Deferred,
        risk: RiskTier::Forbidden,
        inventory: false,
    },
    ManagedRoot {
        entry: CoreEntry::Crashes,
        key: "crashes",
        scope: RootScope::Local,
        segments: &[dir_name::CRASHES],
        coverage: RootCoverage::RecursiveTree,
        owner: Owner::CrashPlugin,
        // 递归但条数按崩溃事件增长，量级极小（弱上界；实测超预算即改档，OQ5）。
        stats_mode: StatsMode::Inline,
        risk: RiskTier::Low,
        inventory: true,
    },
    ManagedRoot {
        entry: CoreEntry::WebViewProfile,
        key: "EBWebView",
        scope: RootScope::Local,
        segments: &[dir_name::WEBVIEW_PROFILE],
        coverage: RootCoverage::RecursiveTree,
        owner: Owner::WebView2,
        // 整棵树由 WebView2 接管，规模无上界且持续写入。
        stats_mode: StatsMode::Deferred,
        risk: RiskTier::Medium,
        inventory: true,
    },
    // 配置文件（T6 / I91）：`config/config.json` / `config/orb-config.json` / `config/mascot-config.json` 统一落配置基根下的 `config/` 子目录，
    // 首段是 owner 子目录常量、次段是 owner 文件常量（零字面量复制）。
    // 三条都是单文件 `metadata`，故恒 `Inline`。
    ManagedRoot {
        entry: CoreEntry::Config,
        key: "config/config.json",
        scope: RootScope::Config,
        segments: &[CONF_SUBDIR, <AppConf as ConfGroup>::FILE_NAME],
        coverage: RootCoverage::SingleFile,
        owner: Owner::AppConf,
        stats_mode: StatsMode::Inline,
        risk: RiskTier::Forbidden,
        inventory: true,
    },
    ManagedRoot {
        entry: CoreEntry::OrbConfig,
        key: "config/orb-config.json",
        scope: RootScope::Config,
        segments: &[CONF_SUBDIR, <OrbConf as ConfGroup>::FILE_NAME],
        coverage: RootCoverage::SingleFile,
        owner: Owner::OrbConf,
        stats_mode: StatsMode::Inline,
        risk: RiskTier::Forbidden,
        inventory: true,
    },
    ManagedRoot {
        entry: CoreEntry::MascotConfig,
        key: "config/mascot-config.json",
        scope: RootScope::Config,
        segments: &[CONF_SUBDIR, <MascotConf as ConfGroup>::FILE_NAME],
        coverage: RootCoverage::SingleFile,
        owner: Owner::MascotConf,
        stats_mode: StatsMode::Inline,
        risk: RiskTier::Forbidden,
        inventory: true,
    },
    // `tool-scratch` shell 临时区（I73 §3.8）：大、易失、机器本地，故 `Local`；
    // `inventory: false` 与 `logs` 同构——长命令运行期文件持续增删，
    // 登记值与扫描值来自两个时刻，减法必然产生假余量 / 假负数。
    ManagedRoot {
        entry: CoreEntry::ToolScratch,
        key: "tool-scratch",
        scope: RootScope::Local,
        segments: &[dir_name::TOOL_SCRATCH],
        coverage: RootCoverage::RecursiveTree,
        owner: Owner::ToolScratchStore,
        // 会话段 + `shared` 段整根，规模无上界（I77）。
        stats_mode: StatsMode::Deferred,
        risk: RiskTier::Low,
        inventory: false,
    },
    // `config/extensions` 扩展配置目录（I27）：一条目一文件，首段仍是 `CONF_SUBDIR`（第二段字面量归
    // `assistant-config`），`SelfFilesOnly` 使统计与对账同范围（目录内无子目录）。
    ManagedRoot {
        entry: CoreEntry::ExtConf,
        key: "config/extensions",
        scope: RootScope::Config,
        segments: &[CONF_SUBDIR, EXTS_DIR_NAME],
        coverage: RootCoverage::SelfFilesOnly,
        owner: Owner::ExtConf,
        // 第一层 `read_dir` + N 次 `metadata`，N 由工具数封顶（I27 §5.3）。
        stats_mode: StatsMode::Inline,
        risk: RiskTier::Forbidden,
        inventory: true,
    },
];

pub const IGNORED_NAMES: &[&str] = &[".DS_Store", "Thumbs.db", "desktop.ini"];

/// 可选功能分区的首段磁盘事实（G19(c)）：core 保留的**唯一**可选功能知识。
///
/// 只声明「该首段可能出现在盘上、归某个可选分区」，**不写条目、不写策略、不写实现**：
/// 条目清单、资格判据、回收入口全在分区自述；分区是否挂载只看
/// `cmd::storage::section::SectionRegistry` 里有没有对应分区，不看 `#[cfg]`。
pub const OPTIONAL_SEGMENTS: &[&str] = &["security"];

/// 首段不由 `dir_name` 提供的条目（`config/config.json` / `config/orb-config.json` / `config/mascot-config.json`）：配置子目录名归 `assistant-config`。
///
/// 三条的首段都是 owner crate 的 `CONF_SUBDIR`（字面量只有一份）。V19 只放行这一项，
/// 其它字面量首段仍判红。
pub const OWNER_DECLARED_SEGMENTS: &[&str] = &[CONF_SUBDIR];

const EXPECTED_ENTRY_COUNT: usize = 14;

/// core 14 条的显式 id 集合（删条即判红，不靠 `for index in 1..=19` 推算）。
const CORE_ENTRY_IDS: &[CoreEntry] = CoreEntry::ALL;

/// 按 `key` 取登记项；未登记返回 `None`（管理器不得为未登记 key 产出条目，G4）。
pub fn find(key: &str) -> Option<&'static ManagedRoot> {
    MANAGED_ROOTS.iter().find(|root| root.key == key)
}

/// 该条目能否「打开落点目录」：唯一判据是 `coverage != SingleFile`。
///
/// 只读既有登记事实、不接收登记表参数：新增条目改 `coverage` 即自动生效，
/// 不存在第二份「可开」声明（INV9）。`EntryView.open_dir` / wire `canOpenDir`
/// 都只是本函数的投影（INV3）。
pub fn openable(root: &ManagedRoot) -> bool {
    root.coverage != RootCoverage::SingleFile
}

/// 按 core 条目身份取登记项：身份是封闭枚举，槽位由登记表现算，不经过 `id()` 字符串。
pub fn find_by_core(entry: CoreEntry) -> Option<&'static ManagedRoot> {
    MANAGED_ROOTS.iter().find(|root| root.entry == entry)
}

/// 按首段取登记项；首段唯一（`attachments/derived` 与 `attachments` 共享首段，返回先登记的 `attachments`）。
///
/// 只覆盖 core 14 条：可选首段（`OPTIONAL_SEGMENTS`）不命中登记表，由分区声明判定。
pub fn find_by_first_segment(segment: &str) -> Option<&'static ManagedRoot> {
    MANAGED_ROOTS
        .iter()
        .find(|root| root.segments.first() == Some(&segment))
}

/// 登记表自检（V19 三条）：纯函数、接受切片，测试可传缺项负例。
///
/// 1. core 14 条 `entry` 集合完整且 `key == segments.join("/")`，`key` 不重复；
/// 2. `dir_name` 每个常量都必须有对应登记（首段命中）；
/// 3. 每条登记首段必须来自 `dir_name` 常量，或由 owner crate 自述
///    （`OWNER_DECLARED_SEGMENTS` 只放行配置子目录首段）。
///
/// 可选条目的 `key` / `entry` 校验归 `SectionRegistry::register`，这里不重复。
pub fn validate_registry(roots: &[ManagedRoot], dir_names: &[&str]) -> Result<(), String> {
    if roots.len() != EXPECTED_ENTRY_COUNT {
        return Err(format!(
            "registered roots count {} != {}",
            roots.len(),
            EXPECTED_ENTRY_COUNT
        ));
    }

    for entry in CORE_ENTRY_IDS {
        if !roots.iter().any(|root| root.entry == *entry) {
            return Err(format!("missing entry {}", entry.id()));
        }
    }
    if roots.len() != CORE_ENTRY_IDS.len() {
        return Err("core entry id set has duplicates".to_string());
    }

    let mut keys = std::collections::HashSet::new();
    for root in roots {
        if root.segments.is_empty() {
            return Err(format!("entry {} has empty segments", root.entry.id()));
        }
        let joined = root.segments.join("/");
        if joined != root.key {
            return Err(format!(
                "entry {} key `{}` != segments `{}`",
                root.entry.id(),
                root.key,
                joined
            ));
        }
        if !keys.insert(root.key) {
            return Err(format!("duplicate key {}", root.key));
        }
    }

    let first_segments: std::collections::HashSet<&str> = roots
        .iter()
        .filter_map(|root| root.segments.first().copied())
        .collect();
    for name in dir_names {
        if !first_segments.contains(name) {
            return Err(format!("dir_name `{name}` has no registered root"));
        }
    }

    for root in roots {
        let first = root.segments[0];
        if !dir_names.contains(&first) && !OWNER_DECLARED_SEGMENTS.contains(&first) {
            return Err(format!(
                "entry {} first segment `{}` has no dir_name constant or owner declaration",
                root.entry.id(),
                first
            ));
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app_dirs::AppDirs;
    use std::path::{Path, PathBuf};

    fn injected() -> AppDirs {
        AppDirs::with_bases(PathBuf::from("/data/root"), PathBuf::from("/local/root"))
    }

    #[test]
    fn registry_is_consistent() {
        validate_registry(MANAGED_ROOTS, dir_name::ALL).expect("registry must be consistent");
    }

    #[test]
    fn missing_registration_is_rejected() {
        let partial = &MANAGED_ROOTS[..MANAGED_ROOTS.len() - 1];
        assert!(validate_registry(partial, dir_name::ALL).is_err());
    }

    #[test]
    fn missing_dir_name_constant_is_rejected() {
        let without_logs: Vec<&str> = dir_name::ALL
            .iter()
            .copied()
            .filter(|name| *name != dir_name::LOGS)
            .collect();
        assert!(validate_registry(MANAGED_ROOTS, &without_logs).is_err());
    }

    #[test]
    fn duplicate_key_is_rejected() {
        let mut roots: Vec<ManagedRoot> = MANAGED_ROOTS.to_vec();
        roots[1].key = roots[0].key;
        roots[1].segments = roots[0].segments;
        assert!(validate_registry(&roots, dir_name::ALL).is_err());
    }

    /// V1 / V26：`attachments` 恒 `Inline`（账本来源必须与顶层字段同源），`attachments/derived` / `tool-index` 恒 `Deferred`。
    ///
    /// 改档即测试红：`attachments` 转异步会破坏 `total = once + shared + orphan` 的闭合，
    /// `attachments/derived` / `tool-index` 转同步则会在响应内重付一遍已有遍历。
    #[test]
    fn stats_mode_keeps_ledger_inline_and_derived_index_deferred() {
        let mode = |entry: CoreEntry| {
            MANAGED_ROOTS
                .iter()
                .find(|root| root.entry == entry)
                .expect("registered entry")
                .stats_mode
        };
        assert_eq!(mode(CoreEntry::Attachments), StatsMode::Inline);
        assert_eq!(mode(CoreEntry::AttachmentsDerived), StatsMode::Deferred);
        assert_eq!(mode(CoreEntry::ToolIndex), StatsMode::Deferred);
    }

    #[test]
    fn segments_first_matches_roots_getters() {
        let dirs = injected();
        let expected: &[(&str, &Path)] = &[
            ("attachments", Path::new("/data/root/attachments")),
            (
                "attachments/derived",
                Path::new("/data/root/attachments/derived"),
            ),
            ("tool-results", Path::new("/data/root/tool-results")),
            ("tool-index", Path::new("/data/root/tool-index")),
            ("mascot-assets", Path::new("/data/root/mascot-assets")),
            ("assistant.db", Path::new("/data/root/assistant.db")),
            ("logs", Path::new("/local/root/logs")),
            ("crashes", Path::new("/local/root/crashes")),
            ("EBWebView", Path::new("/local/root/EBWebView")),
            ("tool-scratch", Path::new("/local/root/tool-scratch")),
            (
                "config/config.json",
                Path::new("/data/root/config/config.json"),
            ),
            (
                "config/orb-config.json",
                Path::new("/data/root/config/orb-config.json"),
            ),
            (
                "config/mascot-config.json",
                Path::new("/data/root/config/mascot-config.json"),
            ),
        ];

        for (key, path) in expected.iter().copied() {
            let root = find(key).expect("registered key must exist");
            let actual = match key {
                "attachments" => dirs.attachments(),
                "attachments/derived" => dirs.managed_path_of(CoreEntry::AttachmentsDerived),
                "tool-results" => dirs.tool_results(),
                "tool-index" => dirs.indexes(),
                "mascot-assets" => dirs.mascot_assets(),
                "assistant.db" => dirs.database(),
                "logs" => dirs.logs(),
                "crashes" => dirs.crashes(),
                "EBWebView" => dirs.webview_profile(),
                "tool-scratch" => dirs.tool_scratch(),
                "config/config.json" => dirs.managed_path_of(CoreEntry::Config),
                "config/orb-config.json" => dirs.managed_path_of(CoreEntry::OrbConfig),
                "config/mascot-config.json" => dirs.managed_path_of(CoreEntry::MascotConfig),
                other => panic!("unexpected key {other}"),
            };
            assert_eq!(actual, path);
            assert_eq!(
                root.segments.first().copied(),
                Some(root.key.split('/').next().unwrap())
            );
        }
    }

    /// V10 / B 组：以 `assistant-config` 的 `get_conf_path()` 为独立 oracle。
    ///
    /// 两份路径由互不调用的代码各自算出（`AppDirs` 拼 `config_dir() + APP_IDENTIFIER`，
    /// `assistant-config` 同义但独立），任一侧改基根都会红；只比对路径、不写文件。
    #[test]
    fn config_entries_match_owner_conf_paths() {
        let dirs = AppDirs::resolve().expect("配置基根可解析");
        for (entry, oracle) in [
            (CoreEntry::Config, <AppConf as ConfGroup>::get_conf_path()),
            (
                CoreEntry::OrbConfig,
                <OrbConf as ConfGroup>::get_conf_path(),
            ),
            (
                CoreEntry::MascotConfig,
                <MascotConf as ConfGroup>::get_conf_path(),
            ),
        ] {
            let expected = oracle.expect("配置基根可解析");
            assert_eq!(dirs.managed_path_of(entry), expected, "{}", entry.id());
        }
    }

    fn collect_rs_files(dir: &Path, out: &mut Vec<PathBuf>) {
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                collect_rs_files(&path, out);
            } else if path.extension().and_then(|ext| ext.to_str()) == Some("rs") {
                out.push(path);
            }
        }
    }

    /// G17(b) / V24：core 源码不感知具体可选功能——可选首段拼成路径字面量与旧能力名零命中。
    #[test]
    fn core_sources_have_no_optional_entry_knowledge() {
        let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
        let mut files = vec![manifest.join("src/app_dirs/registry.rs")];
        for sub in [
            "src/cmd/storage/sample",
            "src/cmd/storage/entries",
            "src/cmd/storage/inventory",
            "src/cmd/storage/reclaim",
        ] {
            collect_rs_files(&manifest.join(sub), &mut files);
        }
        // 扫描范围包含本文件：命中串必须拼接构造，不能在源码里逐字出现。
        let optional_path = ["security", "/"].concat();
        let legacy_name = ["SECURITY", "_OBSERVABILITY"].concat();
        let offenders: Vec<String> = files
            .iter()
            .filter(|path| {
                std::fs::read_to_string(path)
                    .map(|text| text.contains(&optional_path) || text.contains(&legacy_name))
                    .unwrap_or(false)
            })
            .map(|path| path.display().to_string())
            .collect();
        assert!(
            offenders.is_empty(),
            "core 不得感知可选条目（可选首段路径 / 旧能力名），违规文件: {offenders:?}"
        );
    }

    /// V1 / V2 / V3：可开集合锁 —— 10 条目录型逐条为真、4 条单文件逐条为假。
    ///
    /// 改判据或增删条目即判红：可开集合只能由 `coverage` 派生（INV2 / INV3）。
    #[test]
    fn openable_set_is_locked() {
        const OPENABLE: &[&str] = &[
            "attachments",
            "attachments/derived",
            "tool-results",
            "tool-index",
            "mascot-assets",
            "logs",
            "crashes",
            "EBWebView",
            "config/extensions",
            "tool-scratch",
        ];
        const NOT_OPENABLE: &[&str] = &[
            "assistant.db",
            "config/config.json",
            "config/orb-config.json",
            "config/mascot-config.json",
        ];

        for key in OPENABLE {
            let root = find(key).expect("registered key must exist");
            assert!(openable(root), "{key} 应可开");
        }
        for key in NOT_OPENABLE {
            let root = find(key).expect("registered key must exist");
            assert!(!openable(root), "{key} 应不可开");
        }
        assert_eq!(
            OPENABLE.len() + NOT_OPENABLE.len(),
            MANAGED_ROOTS.len(),
            "可开 + 不可开必须恰好覆盖全部登记条目"
        );
    }

    /// V4 / INV8：父与子各自可开、各开自己的落点（不存在「祖先条款」）。
    #[test]
    fn parent_and_child_are_both_openable() {
        let parent = find("attachments").expect("registered key must exist");
        let child = find("attachments/derived").expect("registered key must exist");
        assert!(openable(parent));
        assert!(openable(child));
        assert_ne!(parent.segments, child.segments, "父子落点必须不同");
    }

    /// V3：目录名形态但登记为 `SingleFile` 的条目恒不可开（判据只看 `coverage`）。
    #[test]
    fn directory_name_with_single_file_coverage_is_not_openable() {
        let fake = ManagedRoot {
            coverage: RootCoverage::SingleFile,
            ..MANAGED_ROOTS[0]
        };
        assert!(!openable(&fake), "{} 登记为单文件即不可开", fake.key);
    }
}
