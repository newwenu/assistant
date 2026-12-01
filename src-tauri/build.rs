// 参考: feature-mount-traversal-spec.md（已归档） §4 S8 — build.rs 从插件真源派生命令清单
// 参考: docs/store/I94-dev-build-traceability-spec.md §5.1 — 编译期 BUILD_TIME 注入

use std::fs;
use std::time::{SystemTime, UNIX_EPOCH};

const PLUGIN_DIR: &str = "src/feature_plugins";
const PLUGIN_SUFFIX: &str = "_plugin.rs";
const HANDLER_OPEN: &str = "generate_handler![";

fn main() {
    println!("cargo:rerun-if-changed={}", PLUGIN_DIR);
    emit_build_time();

    let mut attributes = tauri_build::Attributes::new();
    for id in plugin_ids() {
        attributes = attributes.plugin(
            acl_plugin_name(&id),
            tauri_build::InlinedPlugin::new()
                .commands(plugin_commands(&id))
                .default_permission(tauri_build::DefaultPermissionRule::AllowAllCommands),
        );
    }

    tauri_build::try_build(attributes).expect("failed to run tauri-build");
}

/// 注入构建时刻，并补齐重跑条件。
///
/// 一旦输出任何 `rerun-if-*`，cargo 不再默认监听整包；缺 `src` / `crates` 监听时，
/// 改 Rust 源只会让 crate 重编而本脚本不重跑，`BUILD_TIME` 会停留在旧值（spec R1）。
fn emit_build_time() {
    println!("cargo:rerun-if-env-changed=BUILD_TIME");
    println!("cargo:rerun-if-changed=src");
    println!("cargo:rerun-if-changed=crates");

    let time = std::env::var("BUILD_TIME")
        .ok()
        .filter(|value| !value.is_empty())
        .unwrap_or_else(utc_iso8601);
    println!("cargo:rustc-env=BUILD_TIME={time}");
}

/// UTC ISO8601（秒级）。构建脚本不能依赖业务 crate，日期换算就地实现。
fn utc_iso8601() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_secs())
        .unwrap_or(0);
    let days = (secs / 86_400) as i64;
    let rest = secs % 86_400;
    let (year, month, day) = civil_from_days(days);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z",
        rest / 3_600,
        rest % 3_600 / 60,
        rest % 60
    )
}

/// Howard Hinnant 的 `civil_from_days`：把 Unix 纪元天数换算为公历年月日。
fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let shifted = days + 719_468;
    let era = if shifted >= 0 {
        shifted
    } else {
        shifted - 146_096
    } / 146_097;
    let day_of_era = (shifted - era * 146_097) as u64;
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let year = year_of_era as i64 + era * 400;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_prime = (5 * day_of_year + 2) / 153;
    let day = (day_of_year - (153 * month_prime + 2) / 5 + 1) as u32;
    let month = if month_prime < 10 {
        month_prime + 3
    } else {
        month_prime - 9
    } as u32;
    (if month <= 2 { year + 1 } else { year }, month, day)
}

/// ACL 标识符只允许小写 ASCII 与连字符，下划线非法（`tauri-utils` 的 `Identifier` 校验），
/// 所以插件名里的 `_` 一律转 `-`：运行时 `plugin::Builder::new()`、`capabilities/*.json`
/// 的权限前缀必须用同一个连字符名，而模块路径与文件名仍用下划线。
fn acl_plugin_name(id: &str) -> &'static str {
    Box::leak(id.replace('_', "-").into_boxed_str())
}

fn plugin_ids() -> Vec<String> {
    let entries = fs::read_dir(PLUGIN_DIR).expect("插件目录可读");
    let mut ids: Vec<String> = entries
        .map(|entry| entry.expect("源码条目可读").path())
        .filter(|path| path.extension().and_then(|ext| ext.to_str()) == Some("rs"))
        .filter_map(|path| {
            path.file_stem()
                .and_then(|stem| stem.to_str())
                .and_then(|stem| stem.strip_suffix("_plugin"))
                .map(|id| id.to_string())
        })
        .collect();
    ids.sort();
    ids
}

fn plugin_commands(id: &str) -> &'static [&'static str] {
    let relative = format!("{}/{}{}", PLUGIN_DIR, id, PLUGIN_SUFFIX);
    let prefix = format!("crate::cmd::{}::", id);
    let text = fs::read_to_string(&relative)
        .unwrap_or_else(|e| panic!("无法读取命令真源 {}: {}", relative, e));
    if text.matches(HANDLER_OPEN).count() != 1 {
        panic!(
            "{} 必须恰有 1 个 {} 注册块：多块会让后续命令被静默丢弃",
            relative, HANDLER_OPEN
        );
    }
    let open = text
        .find(HANDLER_OPEN)
        .unwrap_or_else(|| panic!("{} 缺少 {} 注册块", relative, HANDLER_OPEN));
    let body_start = open + HANDLER_OPEN.len();
    let body = &text[body_start..];
    let close = body
        .find(']')
        .unwrap_or_else(|| panic!("{} 的 {} 注册块未闭合", relative, HANDLER_OPEN));

    let mut commands: Vec<&'static str> = Vec::new();
    for entry in body[..close].split(',') {
        let entry = entry.trim();
        let Some(rest) = entry.strip_prefix(&prefix) else {
            continue;
        };
        let name = rest
            .split(|ch: char| !(ch.is_ascii_alphanumeric() || ch == '_'))
            .next()
            .unwrap_or("");
        if name.is_empty() {
            panic!("{} 出现无法解析的注册条目: {:?}", relative, entry);
        }
        if !commands.iter().any(|existing| existing == &name) {
            commands.push(Box::leak(name.to_string().into_boxed_str()));
        }
    }

    if commands.is_empty() {
        panic!(
            "{} 未解析到任何命令，派生规则可能已失效（前缀 {}）",
            relative, prefix
        );
    }

    Box::leak(commands.into_boxed_slice())
}
