// 参考: docs/store/I83-consistency-gate-elimination-design.md §2.5 / §S2 — 命令真源解析的唯一实现
#![allow(dead_code)]

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use super::scan::{collect_rs_files, manifest_dir, src_root, strip_rust_comments};

const REGISTRATION_OPEN: &str = "generate_handler![";
const COMMAND_ATTRIBUTE: &str = "#[command]";
const TAURI_COMMAND_ATTRIBUTE: &str = "#[tauri::command]";
const DEFINITION_LOOKAHEAD: usize = 8;
const ACL_ALLOW_PREFIX: &str = "allow-";

/// 与 `build.rs` 同一条文件名规则：`src/feature_plugins/<feature>_plugin.rs`。
pub const PLUGIN_DIR: &str = "feature_plugins";
pub const PLUGIN_FILE_SUFFIX: &str = "_plugin.rs";

/// 插件真源文件清单。`build.rs` 用同一条 `read_dir` + 后缀规则发现插件，此处只做文件名发现。
pub fn plugin_files() -> Vec<PathBuf> {
    let mut files = Vec::new();
    let entries = fs::read_dir(src_root().join(PLUGIN_DIR)).expect("plugin dir is readable");
    for entry in entries {
        let path = entry.expect("source entry is readable").path();
        let is_rust = path.extension().and_then(|ext| ext.to_str()) == Some("rs");
        let is_plugin = path
            .file_stem()
            .and_then(|stem| stem.to_str())
            .map(|stem| stem.ends_with("_plugin"))
            .unwrap_or(false);
        if is_rust && is_plugin {
            files.push(path);
        }
    }
    files.sort();
    files
}

/// 插件特性 id（`<feature>_plugin.rs` 的 `<feature>`），与 `config/features.json` 的键同名。
pub fn plugin_features() -> Vec<String> {
    let mut names: Vec<String> = plugin_files()
        .iter()
        .filter_map(|file| {
            file.file_stem()
                .and_then(|stem| stem.to_str())
                .and_then(|stem| stem.strip_suffix("_plugin"))
                .map(|name| name.to_string())
        })
        .collect();
    names.sort();
    names
}

/// `generate_handler![...]` 的括号内文本：注释剥离后按方括号深度配对。
pub fn registration_bodies(text: &str) -> Vec<String> {
    let cleaned = strip_rust_comments(text);
    let mut bodies = Vec::new();
    let mut cursor = 0;
    while let Some(offset) = cleaned[cursor..].find(REGISTRATION_OPEN) {
        let start = cursor + offset + REGISTRATION_OPEN.len();
        let mut depth = 1usize;
        let mut close = None;
        for (index, ch) in cleaned[start..].char_indices() {
            match ch {
                '[' => depth += 1,
                ']' => {
                    depth -= 1;
                    if depth == 0 {
                        close = Some(start + index);
                        break;
                    }
                }
                _ => {}
            }
        }
        let end = close.unwrap_or(cleaned.len());
        bodies.push(cleaned[start..end].to_string());
        if end >= cleaned.len() {
            break;
        }
        cursor = end + 1;
    }
    bodies
}

fn is_valid_entry(entry: &str) -> bool {
    !entry.is_empty()
        && entry
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '_' || ch == ':')
}

/// 注册表条目：`crate::cmd::foo` 这类纯标识符路径，不允许出现宏调用或表达式。
pub fn registration_entries(text: &str) -> Result<Vec<String>, String> {
    let mut entries = Vec::new();
    for body in registration_bodies(text) {
        for entry in body.split(',') {
            let trimmed = entry.trim();
            if trimmed.is_empty() {
                continue;
            }
            if !is_valid_entry(trimmed) {
                return Err(format!("注册表条目不是纯标识符路径: {:?}", trimmed));
            }
            entries.push(trimmed.to_string());
        }
    }
    Ok(entries)
}

/// 注册表里的命令名：取路径最后一段。
pub fn registered_names(text: &str) -> Result<Vec<String>, String> {
    let mut names = Vec::new();
    for entry in registration_entries(text)? {
        let segment = entry.rsplit("::").next().unwrap_or(entry.as_str());
        names.push(segment.to_string());
    }
    Ok(names)
}

fn fn_name(line: &str) -> Option<String> {
    let rest = line.trim_start().strip_prefix("pub ")?;
    let rest = rest.strip_prefix("async ").unwrap_or(rest);
    let rest = rest.strip_prefix("fn ")?;
    let name: String = rest
        .chars()
        .take_while(|ch| ch.is_ascii_alphanumeric() || *ch == '_')
        .collect();
    if name.is_empty() {
        None
    } else {
        Some(name)
    }
}

/// `#[command]` / `#[tauri::command]` 声明的函数名：属性与 `pub [async] fn` 之间允许夹注释与其它属性。
pub fn declared_in_text(text: &str) -> Result<Vec<String>, String> {
    let lines: Vec<&str> = text.lines().collect();
    let mut names = Vec::new();
    for (index, line) in lines.iter().enumerate() {
        let trimmed = line.trim_start();
        if !trimmed.starts_with(COMMAND_ATTRIBUTE) && !trimmed.starts_with(TAURI_COMMAND_ATTRIBUTE)
        {
            continue;
        }
        let window_end = (index + 1 + DEFINITION_LOOKAHEAD).min(lines.len());
        let found = lines[index + 1..window_end]
            .iter()
            .find_map(|candidate| fn_name(candidate));
        match found {
            Some(name) => names.push(name),
            None => {
                return Err(format!(
                    "第 {} 行的 {} 之后 {} 行内未找到 `pub fn` 定义",
                    index + 1,
                    COMMAND_ATTRIBUTE,
                    DEFINITION_LOOKAHEAD
                ));
            }
        }
    }
    Ok(names)
}

/// 目录内全部 `#[command]` 声明；`skip_dirs` 用于从 core 扫描面里剔除特性自有目录。
pub fn declared_commands(dir: &Path, skip_dirs: &[PathBuf]) -> Result<Vec<String>, String> {
    let mut files = Vec::new();
    if !dir.is_dir() {
        return Err(format!("{} 不是目录", dir.display()));
    }
    collect_rs_files(dir, &mut files);
    let mut names = Vec::new();
    for file in files {
        if skip_dirs.iter().any(|skip| file.starts_with(skip)) {
            continue;
        }
        let text = fs::read_to_string(&file)
            .unwrap_or_else(|e| panic!("{} is readable: {}", file.display(), e));
        names.extend(declared_in_text(&text)?);
    }
    Ok(names)
}

/// ACL 标识符禁止下划线（`tauri-utils` 的 `Identifier` 校验），插件名统一把 `_` 转 `-`；
/// 模块路径与文件名仍是特性 id 原样。`build.rs` 的 `acl_plugin_name()` 是唯一真源。
pub fn acl_plugin_name(feature: &str) -> String {
    feature.replace('_', "-")
}

/// 命令名到权限标识符的派生规则：`allow-` + 蛇形转短横线。
pub fn command_to_permission(name: &str) -> String {
    format!("{}{}", ACL_ALLOW_PREFIX, name.replace('_', "-"))
}

pub fn permission_to_command(permission: &str) -> Option<String> {
    permission
        .strip_prefix(ACL_ALLOW_PREFIX)
        .map(|rest| rest.replace('-', "_"))
}

/// 插件组命令名：直接读 `tauri-build` 的派生产物 `acl-manifests.json`，零源码解析。
pub fn acl_command_names(feature: &str) -> Result<BTreeSet<String>, String> {
    let path = manifest_dir()
        .join("gen")
        .join("schemas")
        .join("acl-manifests.json");
    let text = fs::read_to_string(&path).unwrap_or_else(|e| {
        panic!(
            "{} 不可读（先执行一次构建以生成 ACL）: {}",
            path.display(),
            e
        )
    });
    let value: serde_json::Value =
        serde_json::from_str(&text).expect("acl-manifests.json 是合法 JSON");
    let permissions = value
        .get(acl_plugin_name(feature))
        .and_then(|v| v.get("permissions"))
        .and_then(|v| v.as_object())
        .ok_or_else(|| format!("acl-manifests.json 缺少 {} 的 permissions 对象", feature))?;

    let mut names = BTreeSet::new();
    for key in permissions.keys() {
        let Some(command) = permission_to_command(key) else {
            continue;
        };
        names.insert(command);
    }
    if names.is_empty() {
        return Err(format!(
            "acl-manifests.json 的 {} 未包含任何 {}* 权限",
            feature, ACL_ALLOW_PREFIX
        ));
    }
    Ok(names)
}
