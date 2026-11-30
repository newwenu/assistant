// I62 §6 G1/G2/G4：assistant-protocol 的依赖边与源码路径门禁。

use std::fs;
use std::path::{Path, PathBuf};

const FOREIGN_PREFIX: &str = "assistant_";
const ALLOWED_DEPENDENCIES: [&str; 3] = ["serde", "serde_json", "ts-rs"];
const TS_EXPORT_MARKER: &str = "#[ts(export";

fn manifest_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).to_path_buf()
}

fn src_root() -> PathBuf {
    manifest_dir().join("src")
}

fn collect_rs_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let entries = fs::read_dir(dir).expect("source directory is readable");
    for entry in entries {
        let path = entry.expect("source entry is readable").path();
        if path.is_dir() {
            collect_rs_files(&path, out);
        } else if path.extension().and_then(|ext| ext.to_str()) == Some("rs") {
            out.push(path);
        }
    }
}

fn relative(path: &Path) -> String {
    path.strip_prefix(manifest_dir())
        .unwrap_or(path)
        .display()
        .to_string()
}

fn is_comment_line(line: &str) -> bool {
    line.trim_start().starts_with("//")
}

/// 判断某行是否真的引用了 `assistant_*` crate 路径。
///
/// 只按子串找 `assistant_` 会把字段名（如 `assistant_message_id`）误判成 crate 路径，
/// 故要求命中项满足其一：后面紧跟 `::`（路径写法），或该行是 `use` / `extern crate`
/// 语句（`use assistant_x as y` 这类无 `::` 的写法）。`assistant_protocol` 是本 crate 自身。
fn references_foreign_crate(line: &str, start: usize, ident_end: usize) -> bool {
    let ident = &line[start + FOREIGN_PREFIX.len()..ident_end];
    if ident == "protocol" {
        return false;
    }
    let rest = &line[ident_end..];
    if rest.starts_with("::") {
        return true;
    }
    let trimmed = line.trim_start();
    trimmed.starts_with("use ")
        || trimmed.starts_with("pub use ")
        || trimmed.starts_with("extern crate ")
}

/// G1：源码零 `assistant_*` 路径（唯一例外是本 crate 自身 `assistant_protocol`）。
#[test]
fn g1_no_internal_crate_paths() {
    let mut files = Vec::new();
    collect_rs_files(&src_root(), &mut files);

    let mut problems = Vec::new();
    for file in files {
        let text =
            fs::read_to_string(&file).unwrap_or_else(|e| panic!("{} 可读: {}", file.display(), e));
        for (index, line) in text.lines().enumerate() {
            if is_comment_line(line) {
                continue;
            }
            let mut cursor = 0usize;
            while let Some(offset) = line[cursor..].find(FOREIGN_PREFIX) {
                let start = cursor + offset;
                let prev = line[..start].chars().next_back();
                let ident_end = line[start..]
                    .find(|c: char| !(c.is_alphanumeric() || c == '_'))
                    .map_or(line.len(), |len| start + len);
                let boundary_ok = !matches!(prev, Some(c) if c.is_alphanumeric() || c == '_');
                if boundary_ok && references_foreign_crate(line, start, ident_end) {
                    problems.push(format!("{}:{} {}", relative(&file), index + 1, line.trim()));
                }
                cursor = start + FOREIGN_PREFIX.len();
            }
        }
    }

    assert!(
        problems.is_empty(),
        "assistant-protocol 源码出现内部 crate 路径（依赖边未断开）: {problems:#?}"
    );
}

/// G2：依赖白名单（`serde` / `serde_json` / `ts-rs`），读 Cargo 自身的解析结果。
///
/// 手写 `Cargo.toml` 段落解析会漏 `[dependencies.foo]` 表形式与重命名依赖，故改用
/// `cargo metadata --no-deps`（只列 workspace 成员、不拉依赖图），再按包名取本 crate：
/// 精度同为 Cargo 解析，作用域仍限本 crate。
#[test]
fn g2_dependency_whitelist() {
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".to_string());
    let output = std::process::Command::new(&cargo)
        .args(["metadata", "--no-deps", "--format-version", "1"])
        .current_dir(manifest_dir())
        .output()
        .unwrap_or_else(|e| panic!("`{cargo} metadata` 可执行: {e}"));

    assert!(
        output.status.success(),
        "`{cargo} metadata` 失败: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    let metadata: serde_json::Value = serde_json::from_slice(&output.stdout)
        .unwrap_or_else(|e| panic!("cargo metadata 输出可解析: {e}"));

    let packages = metadata["packages"]
        .as_array()
        .expect("cargo metadata 输出含 packages");
    let package = packages
        .iter()
        .find(|p| p["name"].as_str() == Some("assistant-protocol"))
        .expect("cargo metadata 含 assistant-protocol");

    let dependencies = package["dependencies"]
        .as_array()
        .expect("cargo metadata 含 dependencies");

    // 非空自检：解析口径漂移（如 cargo 改字段）时立即暴露，避免空集合静默通过。
    assert!(
        !dependencies.is_empty(),
        "cargo metadata 未返回 assistant-protocol 的依赖，解析口径可能已漂移"
    );

    let mut problems = Vec::new();
    for dependency in dependencies {
        let name = dependency["name"]
            .as_str()
            .expect("cargo metadata 依赖含 name");
        if ALLOWED_DEPENDENCIES.contains(&name) {
            continue;
        }
        let rename = dependency["rename"].as_str().unwrap_or(name);
        let kind = dependency["kind"].as_str().unwrap_or("normal");
        problems.push(format!("[{kind}] {rename} (package = {name})"));
    }

    assert!(
        problems.is_empty(),
        "assistant-protocol 依赖白名单外的 crate: {problems:#?}"
    );
}

/// G4：DTO crate 不自行导出 TS 文件（导出统一由 tests/protocol_bindings.rs 负责）。
#[test]
fn g4_no_ts_export_attribute() {
    let mut files = Vec::new();
    collect_rs_files(&src_root(), &mut files);

    let mut problems = Vec::new();
    for file in files {
        let text =
            fs::read_to_string(&file).unwrap_or_else(|e| panic!("{} 可读: {}", file.display(), e));
        for (index, line) in text.lines().enumerate() {
            if line.contains(TS_EXPORT_MARKER) {
                problems.push(format!("{}:{}", relative(&file), index + 1));
            }
        }
    }

    assert!(
        problems.is_empty(),
        "assistant-protocol 源码出现 #[ts(export)]（导出应集中在 tests/protocol_bindings.rs）: {problems:#?}"
    );
}
