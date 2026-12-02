use log::{error, warn};
use serde::{de::DeserializeOwned, Serialize};
use std::{
    fs::File,
    io::Read,
    path::{Path, PathBuf},
};

use super::atomic_write::{atomic_write, recover_temp};
use super::conf_group::{ConfGroup, LoadPolicy};
use super::constant::{APP_IDENTIFIER, CONF_SUBDIR};

pub fn get_conf_dir() -> Result<std::path::PathBuf, Box<dyn std::error::Error>> {
    let config_dir = dirs::config_dir()
        .ok_or("Cannot determine config directory")?
        .join(APP_IDENTIFIER)
        .join(CONF_SUBDIR);
    Ok(config_dir)
}

/// 按 [`ConfGroup::LOAD_POLICY`] 加载配置的唯一入口。
///
/// 分支顺序固定为「临时文件 → 主文件缺失（旧配置接管 / 默认值）→ 主文件」，
/// 每个分支的写回时机由策略决定：`Strict` 只在接管旧配置时写回，主文件损坏
/// 直接报错且不覆盖用户数据；`Lenient` 在缺失或损坏时写回默认值；
/// `LenientWithMigrate` 额外在解析成功后执行迁移，仅在内容变化时写回。
///
/// 三个策略共用的前置检查：文件总量超过 [`ConfGroup::MAX_BYTES`] 时直接报错，
/// 不解析、不写回（避免超大文件拖垮启动）。
///
/// `Lenient` 只在「解析失败」时回退默认值：解析成功即原样采用，不跑字段校验。
/// 越界但类型合法的字段值由使用方兜底、由前端展示并修正，加载期不因单个字段
/// 越界而丢弃整份配置（那才是更大的负影响）。
pub fn load_conf<C: ConfGroup>(path: &Path) -> Result<C, Box<dyn std::error::Error>> {
    if let Some(tmp_bytes) = recover_temp(path) {
        check_max_bytes::<C>(tmp_bytes.len() as u64, path)?;
        if let Ok(mut config) = serde_json::from_slice::<C>(&tmp_bytes) {
            if C::LOAD_POLICY == LoadPolicy::LenientWithMigrate {
                config = config.migrate();
            }
            if C::LOAD_POLICY == LoadPolicy::Strict {
                config.validate()?;
                save_json_config_with_limit(path, &config, C::MAX_BYTES)?;
                return Ok(config);
            }
            save_json_config_with_limit(path, &config, C::MAX_BYTES)?;
            return Ok(config);
        } else {
            error!("[{}] temp file invalid, discarding", C::LOG_TAG);
        }
    }

    if !path.exists() {
        let config = match C::adopt_legacy(path) {
            Some(legacy) => {
                if C::LOAD_POLICY == LoadPolicy::Strict {
                    legacy.validate()?;
                }
                legacy
            }
            None => C::default(),
        };
        save_json_config_with_limit(path, &config, C::MAX_BYTES)?;
        return Ok(config);
    }

    check_max_bytes::<C>(std::fs::metadata(path)?.len(), path)?;

    if C::LOAD_POLICY == LoadPolicy::Strict {
        let config: C = load_json_config_strict(path, C::LOG_TAG)?;
        config.validate()?;
        return Ok(config);
    }

    let mut file = File::open(path)?;
    let mut contents = String::new();
    file.read_to_string(&mut contents)?;

    let mut config = match serde_json::from_str::<C>(&contents) {
        Ok(config) => config,
        Err(e) => {
            error!(
                "[{}] parse error: {}, falling back to defaults",
                C::LOG_TAG,
                e
            );
            return fallback_to_defaults::<C>(path, &contents);
        }
    };

    if C::LOAD_POLICY == LoadPolicy::LenientWithMigrate {
        let migrated = config.migrate();
        if !json_structurally_equal(&contents, &migrated)? {
            save_json_config_with_limit(path, &migrated, C::MAX_BYTES)?;
        }
        config = migrated;
    }

    Ok(config)
}

/// 文件总量检查；超限报错且不写回。
fn check_max_bytes<C: ConfGroup>(len: u64, path: &Path) -> Result<(), Box<dyn std::error::Error>> {
    match C::MAX_BYTES {
        Some(max) if len > max => {
            error!(
                "[{}] config {} is {} bytes, exceeds limit of {} bytes",
                C::LOG_TAG,
                path.display(),
                len,
                max
            );
            Err(format!("[{}] config exceeds {} bytes", C::LOG_TAG, max).into())
        }
        _ => Ok(()),
    }
}

/// 内容损坏（解析失败）时的统一回退：留证 → 写默认值。
///
/// 留证是「先复制原文再覆盖」，保证用户原始内容可人工恢复；复制失败只告警，
/// 不阻断回退（配置能起来比留证更重要）。
fn fallback_to_defaults<C: ConfGroup>(
    path: &Path,
    original: &str,
) -> Result<C, Box<dyn std::error::Error>> {
    let mut name = path.as_os_str().to_os_string();
    name.push(".corrupt");
    let corrupt_path = PathBuf::from(name);
    if let Err(e) = std::fs::write(&corrupt_path, original.as_bytes()) {
        warn!(
            "[{}] failed to keep corrupt copy {}: {}",
            C::LOG_TAG,
            corrupt_path.display(),
            e
        );
    }
    let fallback = C::default();
    save_json_config_with_limit(path, &fallback, C::MAX_BYTES)?;
    Ok(fallback)
}

/// 迁移判据：比较磁盘原文的 JSON 结构与迁移后实例的 JSON 结构。
///
/// 用结构相等而非字符串相等，避免 `serde_json` 的字段顺序、缩进、
/// 数字写法差异造成「其实没变却每次启动都写盘」。
fn json_structurally_equal<C: ConfGroup>(
    contents: &str,
    migrated: &C,
) -> Result<bool, Box<dyn std::error::Error>> {
    let original: serde_json::Value = serde_json::from_str(contents)?;
    let rewritten = serde_json::to_value(migrated)?;
    Ok(original == rewritten)
}

/// 写回配置文件（无总量上界），保留给不绑定配置组的一般调用。
pub fn save_json_config<T: Serialize>(
    path: &Path,
    config: &T,
) -> Result<(), Box<dyn std::error::Error>> {
    save_json_config_with_limit(path, config, None)
}

/// 写回配置文件，序列化后按上界校验；超限直接报错，不留半写文件。
pub(crate) fn save_json_config_with_limit<T: Serialize>(
    path: &Path,
    config: &T,
    max_bytes: Option<u64>,
) -> Result<(), Box<dyn std::error::Error>> {
    let json = serde_json::to_string_pretty(config)?;
    if let Some(max) = max_bytes {
        if json.len() as u64 > max {
            error!(
                "refusing to write {} ({} bytes exceeds limit of {} bytes)",
                path.display(),
                json.len(),
                max
            );
            return Err(format!("config exceeds {} bytes", max).into());
        }
    }
    atomic_write(path, json.as_bytes())?;
    Ok(())
}

/// 严格加载：文件损坏时返回错误，且**不写回**用户配置文件。
///
/// 与 `load_json_config_with_migrate` 的宽松回退不同，本函数用于「配置损坏必须
/// 显式报错、不得静默覆盖用户数据」的场景（capability-gating-spec §2.2.3 / T-C12）。
pub fn load_json_config_strict<T>(path: &Path, tag: &str) -> Result<T, Box<dyn std::error::Error>>
where
    T: DeserializeOwned,
{
    let mut file = File::open(path)?;
    let mut contents = String::new();
    file.read_to_string(&mut contents)?;

    serde_json::from_str::<T>(&contents).map_err(|e| {
        error!(
            "[{}] parse error: {}, refusing to overwrite user config",
            tag, e
        );
        format!("[{}] config is corrupt: {}", tag, e).into()
    })
}

/// 把 patch 合并进当前配置，并拒绝任何 patch 里未被结构体字段消费的键。
///
/// 配置结构体故意不加 `deny_unknown_fields`（读文件必须向前兼容，旧版本读到新版本
/// 写出的配置不能加载失败），所以这里的严格性只能放在 `amend()` 这一侧：
/// 用 `serde_ignored` 在反序列化时收集被忽略的键路径，只要有就整体报错。
///
/// 不写字段白名单，避免与结构体字段清单形成第二份需要同步维护的副本；也避免
/// 从实例序列化结果推导白名单——那会随 `skip_serializing_if` 与 `Option` 状态漂移。
pub fn amend_json_config<T>(current: &T, patch: serde_json::Value) -> Result<T, String>
where
    T: Serialize + DeserializeOwned,
{
    let current_val = serde_json::to_value(current).map_err(|e| e.to_string())?;
    let mut merged = match current_val {
        serde_json::Value::Object(map) => map,
        other => return Err(format!("current config must be an object: {}", other)),
    };
    let patch_map = match patch {
        serde_json::Value::Object(map) => map,
        other => return Err(format!("patch must be an object: {}", other)),
    };
    merged.extend(patch_map);

    let json = serde_json::to_string_pretty(&serde_json::Value::Object(merged))
        .map_err(|e| e.to_string())?;
    let mut de = serde_json::Deserializer::from_str(&json);
    let mut ignored: Vec<String> = Vec::new();
    let conf: T = serde_ignored::deserialize(&mut de, |path: serde_ignored::Path<'_>| {
        ignored.push(path.to_string())
    })
    .map_err(|e| format!("amend deserialization failed: {}", e))?;

    if ignored.is_empty() {
        return Ok(conf);
    }

    ignored.sort();
    ignored.dedup();
    Err(format!("unknown config key: {}", ignored.join(", ")))
}
