// 参考: docs/store/I69-agent-orchestration-roadmap.md R0 退出条件 — crate 无宿主依赖、
// 无第二发射点。此测试把两条约束变成可执行断言，防止后续波次悄悄接线。

use std::fs;
use std::path::{Path, PathBuf};

// I69a §5.2 允许的通用库；`log` 是本仓统一的日志门面（与 `tracing` 同类，二者择一）。
// `assistant-storage` 是通用存储层（自身不依赖 tauri / 内核 / 工具），I69a §8 明确
// 允许编排层的落库实现依赖它；`tempfile` 只出现在 dev-dependencies。
const ALLOWED_DEPENDENCIES: &[&str] = &[
    "serde",
    "serde_json",
    "thiserror",
    "tracing",
    "log",
    "async-trait",
    "tokio",
    "assistant-storage",
    "tempfile",
];
const FORBIDDEN_IN_SRC: &[&str] = &[
    "tauri",
    "assistant_agent",
    "assistant_tools",
    "TurnEvent",
    "UserMessageConfirmed",
];

fn crate_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn dependency_keys() -> Vec<String> {
    let text = fs::read_to_string(crate_dir().join("Cargo.toml")).expect("Cargo.toml 可读");
    let mut keys = Vec::new();
    let mut in_dependencies = false;
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') {
            in_dependencies = matches!(
                trimmed,
                "[dependencies]" | "[dev-dependencies]" | "[build-dependencies]"
            );
            continue;
        }
        if !in_dependencies {
            continue;
        }
        let Some((key, _)) = trimmed.split_once('=') else {
            continue;
        };
        let key = key.trim();
        if !key.is_empty() {
            keys.push(key.to_string());
        }
    }
    keys
}

fn collect_rs_files(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).expect("目录可读") {
        let path = entry.expect("目录项可读").path();
        if path.is_dir() {
            collect_rs_files(&path, out);
        } else if path.extension().and_then(|ext| ext.to_str()) == Some("rs") {
            out.push(path);
        }
    }
}

#[test]
fn declares_only_generic_dependencies() {
    let keys = dependency_keys();
    assert!(!keys.is_empty(), "未解析到任何依赖，解析器可能已失效");
    let unexpected: Vec<&String> = keys
        .iter()
        .filter(|key| !ALLOWED_DEPENDENCIES.contains(&key.as_str()))
        .collect();
    assert!(
        unexpected.is_empty(),
        "编排层只允许通用库依赖，发现宿主 / 内核 / 工具依赖: {unexpected:?}"
    );
}

#[test]
fn src_has_no_host_wiring() {
    let mut files = Vec::new();
    collect_rs_files(&crate_dir().join("src"), &mut files);
    assert!(!files.is_empty(), "未找到源文件，扫描器可能已失效");

    let mut hits = Vec::new();
    for file in &files {
        let text = fs::read_to_string(file).expect("源文件可读");
        for token in FORBIDDEN_IN_SRC {
            if text.contains(token) {
                hits.push(format!("{}: {token}", file.display()));
            }
        }
    }
    assert!(
        hits.is_empty(),
        "编排层不得引用宿主类型，也不得持有第二个 turn 发射点: {hits:?}"
    );
}
