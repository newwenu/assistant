use serde::{de::DeserializeOwned, Serialize};
use serde_json::Value;
use std::path::{Path, PathBuf};

use super::conf_lock::lock_group;
use super::json_config::{
    amend_json_config, get_conf_dir as conf_dir_root, load_conf, save_json_config_with_limit,
};

/// 配置加载策略（三态）。选择在编译期由 `ConfGroup::LOAD_POLICY` 决定，
/// 运行时不再分派。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoadPolicy {
    /// 损坏即报错，且**不写回**用户配置文件。
    Strict,
    /// 损坏回落默认值并写回。
    Lenient,
    /// 损坏回落默认值并写回；解析成功时执行迁移，迁移结果有变化才写回。
    LenientWithMigrate,
}

/// 一个配置组的完整生命周期契约。
///
/// 只声明「策略」与「特性专属逻辑」，目录解析、临时文件恢复、宽松/严格回退、
/// 原子写入这些机制全部由 [`load_conf`] / [`save_json_config`] 承担。
pub trait ConfGroup: Serialize + DeserializeOwned + Clone + PartialEq + Default + Sized {
    /// 分组短名（门禁与日志用，如 `app`）。
    const GROUP: &'static str;
    /// 日志前缀，与迁移前 `[AppConf]` 等形态保持一致。
    const LOG_TAG: &'static str;
    /// 磁盘文件名，与迁移前保持一致。
    const FILE_NAME: &'static str;
    /// 加载策略。
    const LOAD_POLICY: LoadPolicy;

    /// 单个配置文件的总量上界（字节）；`None` 表示不设上界。
    ///
    /// 检查点由机制层负责（加载解析前后、写回序列化后），组不需要也不应该
    /// 在 `validate()` 里重复检查——覆写 `validate()` 的组会连带丢掉总量检查。
    const MAX_BYTES: Option<u64> = None;

    /// 只允许命令侧写入、不接受补丁传值的顶层键。
    ///
    /// 这些键由命令层从系统状态派生（如悬浮球尺寸来自画板），补丁传入的值
    /// 会与派生值冲突。`apply_patch` 在合并前统一剥离并记日志。
    const COMMAND_ONLY_KEYS: &'static [&'static str] = &[];

    /// 旧配置接管：主文件不存在时从旧位置读取；`None` 表示无旧配置可用。
    fn adopt_legacy(_path: &Path) -> Option<Self> {
        None
    }

    /// 字段迁移。仅 `LoadPolicy::LenientWithMigrate` 会调用。
    fn migrate(self) -> Self {
        self
    }

    /// 字段级校验。`Strict` 在加载期调用，[`apply_patch`] 在写回前调用。
    fn validate(&self) -> Result<(), String> {
        Ok(())
    }

    fn get_conf_dir() -> Result<PathBuf, Box<dyn std::error::Error>> {
        conf_dir_root()
    }

    fn get_conf_path() -> Result<PathBuf, Box<dyn std::error::Error>> {
        Ok(Self::get_conf_dir()?.join(Self::FILE_NAME))
    }

    fn load() -> Result<Self, Box<dyn std::error::Error>> {
        Self::load_from(&Self::get_conf_path()?)
    }

    fn load_from(path: &Path) -> Result<Self, Box<dyn std::error::Error>> {
        load_conf::<Self>(path)
    }

    fn save(&self) -> Result<(), Box<dyn std::error::Error>> {
        self.save_to(&Self::get_conf_path()?)
    }

    fn save_to(&self, path: &Path) -> Result<(), Box<dyn std::error::Error>> {
        save_json_config_with_limit(path, self, Self::MAX_BYTES)
    }

    fn amend(self, patch: Value) -> Result<Self, String> {
        amend_json_config(&self, patch)
    }
}

/// 组级写路径的失败分类。
///
/// 只区分调用方能作出不同处置的三类：加载失败（多为损坏）、补丁或校验被拒
/// （内容问题、文件不动）、写盘失败（IO）。`Display` 直接输出内层文案，
/// 因此 `apply_patch` 对外的错误字符串与改造前逐字一致。
#[derive(Debug)]
pub enum UpdateError {
    /// 读取或解析当前配置失败。
    Load(String),
    /// 闭包拒绝、字段校验失败，或补丁含未知键。
    Rejected(String),
    /// 写回磁盘失败。
    Write(String),
}

impl std::fmt::Display for UpdateError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Load(m) | Self::Rejected(m) | Self::Write(m) => f.write_str(m),
        }
    }
}

impl std::error::Error for UpdateError {}

/// 读-改-校验-写的唯一入口，返回 `(旧值, 新值, 闭包产出)`。
///
/// 固定动作：取组锁 → 从 `path` 加载 → 闭包改值 → `need_write` 为真时校验并写回。
/// 锁覆盖整个「读-改-写」，因此同组并发写不会互相覆盖；`need_write` 为假时
/// 连 `validate` 都不执行，文件 mtime 保持不变。
pub fn update_group_at<C, R>(
    path: &Path,
    mutate: impl FnOnce(&mut C) -> Result<(R, bool), String>,
) -> Result<(C, C, R), UpdateError>
where
    C: ConfGroup,
{
    let _guard = lock_group::<C>();
    let prev = C::load_from(path).map_err(|e| UpdateError::Load(e.to_string()))?;
    let mut next = prev.clone();
    let (out, need_write) = mutate(&mut next).map_err(UpdateError::Rejected)?;
    if need_write {
        next.validate().map_err(UpdateError::Rejected)?;
        next.save_to(path)
            .map_err(|e| UpdateError::Write(e.to_string()))?;
    }
    Ok((prev, next, out))
}

/// [`update_group_at`] 的默认落点版本：路径取 [`ConfGroup::get_conf_path`]。
pub fn update_group<C, R>(
    mutate: impl FnOnce(&mut C) -> Result<(R, bool), String>,
) -> Result<(C, C, R), UpdateError>
where
    C: ConfGroup,
{
    let path = C::get_conf_path().map_err(|e| UpdateError::Load(e.to_string()))?;
    update_group_at(&path, mutate)
}

/// 剥离补丁里由命令侧独占的顶层键，返回剥离后的补丁。
fn strip_command_only_keys<C: ConfGroup>(mut patch: Value) -> Value {
    if C::COMMAND_ONLY_KEYS.is_empty() {
        return patch;
    }
    if let Some(map) = patch.as_object_mut() {
        let dropped: Vec<&'static str> = C::COMMAND_ONLY_KEYS
            .iter()
            .copied()
            .filter(|key| map.remove(*key).is_some())
            .collect();
        if !dropped.is_empty() {
            log::warn!(
                "[{}] command-only keys ignored in patch: {}",
                C::LOG_TAG,
                dropped.join(", ")
            );
        }
    }
    patch
}

/// 补丁写回的唯一入口（可注入路径，供测试使用）。
///
/// 闭包恒返回 `need_write = true`：与改造前一致，空补丁也会写盘。
pub fn apply_patch_at<C: ConfGroup>(path: &Path, patch: Value) -> Result<(C, C), String> {
    let patch = strip_command_only_keys::<C>(patch);
    update_group_at::<C, ()>(path, |conf| {
        *conf = conf.clone().amend(patch)?;
        Ok(((), true))
    })
    .map(|(prev, next, ())| (prev, next))
    .map_err(|e| e.to_string())
}

/// [`apply_patch_at`] 的默认落点版本，返回 `(旧值, 新值)` 供调用方计算副作用差异。
///
/// 写回发生在返回之前，因此调用方拿到的 `next` 一定已落盘。
pub fn apply_patch<C: ConfGroup>(patch: Value) -> Result<(C, C), String> {
    let path = C::get_conf_path().map_err(|e| e.to_string())?;
    apply_patch_at(&path, patch)
}

/// 为配置组生成与迁移前同名的固有方法，保持既有调用点零改动。
///
/// 委托目标一律写全限定形式 `<$t as ConfGroup>::method`，避免固有方法与
/// trait 方法同名时在 trait 实现体内形成自递归。
#[macro_export]
macro_rules! conf_group_shims {
    ($t:ty) => {
        impl $t {
            pub fn get_conf_dir() -> Result<std::path::PathBuf, Box<dyn std::error::Error>> {
                <$t as $crate::ConfGroup>::get_conf_dir()
            }

            pub fn get_conf_path() -> Result<std::path::PathBuf, Box<dyn std::error::Error>> {
                <$t as $crate::ConfGroup>::get_conf_path()
            }

            pub fn load() -> Result<Self, Box<dyn std::error::Error>> {
                <$t as $crate::ConfGroup>::load()
            }

            pub fn load_from(path: &std::path::Path) -> Result<Self, Box<dyn std::error::Error>> {
                <$t as $crate::ConfGroup>::load_from(path)
            }

            pub fn save(&self) -> Result<(), Box<dyn std::error::Error>> {
                <$t as $crate::ConfGroup>::save(self)
            }

            pub fn save_to(
                &self,
                path: &std::path::Path,
            ) -> Result<(), Box<dyn std::error::Error>> {
                <$t as $crate::ConfGroup>::save_to(self, path)
            }

            pub fn validate(&self) -> Result<(), String> {
                <$t as $crate::ConfGroup>::validate(self)
            }

            pub fn amend(self, patch: serde_json::Value) -> Result<Self, String> {
                <$t as $crate::ConfGroup>::amend(self, patch)
            }
        }
    };
}
