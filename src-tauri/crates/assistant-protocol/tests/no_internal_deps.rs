// I62 §6 G1/G2/G4：assistant-protocol 的依赖边与源码路径门禁。
// I98 §4 ZG1/ZG3/ZG4：wire（契约区）与 core（非契约区）的归属、方向、外溢闸。

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

const FOREIGN_PREFIX: &str = "assistant_";
const ALLOWED_DEPENDENCIES: [&str; 3] = ["serde", "serde_json", "ts-rs"];
const TS_EXPORT_MARKER: &str = "#[ts(export";

/// I98 §3.4：Z2 的存量豁免，冻结不扩。
const NON_DTO_SUFFIX_ALLOWED: &[&str] = &["AttachmentSummary", "ConversationAttachmentSummary"];

/// I98 §3.1：非契约区（`src/` 去 `wire/`）当前登记的顶层模块名。
/// 新增非契约顶层模块时必须同步加入本常量；未登记的模块名由 ZG4 名字扫描兜底。
const NON_WIRE_TOP_MODULES: &[&str] = &["core"];

/// I98 §4.4：非契约区禁止引用契约区的写法。
const NON_WIRE_FORBIDDEN: &[&str] = &["crate::wire", "super::wire", "use crate::*", "use super::*"];

fn manifest_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).to_path_buf()
}

fn src_root() -> PathBuf {
    manifest_dir().join("src")
}

fn wire_root() -> PathBuf {
    src_root().join("wire")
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

/// 把 `src/` 下的源码文件按区拆分：`(wire 区, 非契约区)`。
fn zone_files() -> (Vec<PathBuf>, Vec<PathBuf>) {
    let mut all = Vec::new();
    collect_rs_files(&src_root(), &mut all);
    let wire = wire_root();
    let mut in_wire = Vec::new();
    let mut outside_wire = Vec::new();
    for file in all {
        if file.strip_prefix(&wire).is_ok() {
            in_wire.push(file);
        } else {
            outside_wire.push(file);
        }
    }
    (in_wire, outside_wire)
}

/// 一个 `pub struct` / `pub enum` 定义及其前置 derive 列表。
#[derive(Debug, Clone, PartialEq, Eq)]
struct TypeDecl {
    name: String,
    derives: Vec<String>,
}

/// 逐行状态机：`#[derive(` 起累积到 `)]`，其间允许 doc / `#[serde]` / `#[ts]` / `#[cfg_attr]`
/// 等属性行；遇 `pub struct` / `pub enum` 取当前 derive 列表。
fn parse_type_decls(text: &str) -> Vec<TypeDecl> {
    let mut decls = Vec::new();
    let mut pending: Vec<String> = Vec::new();
    let mut in_derive = false;
    let mut derive_buf = String::new();

    for line in text.lines() {
        let trimmed = line.trim();
        if in_derive {
            derive_buf.push(' ');
            derive_buf.push_str(trimmed);
            if trimmed.contains(")]") {
                in_derive = false;
                pending.extend(split_derive_tokens(&derive_buf));
            }
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix("#[derive(") {
            derive_buf.clear();
            derive_buf.push_str(rest);
            if trimmed.contains(")]") {
                pending.extend(split_derive_tokens(&derive_buf));
            } else {
                in_derive = true;
            }
            continue;
        }
        if trimmed.starts_with("#[") || trimmed.starts_with("//") || trimmed.is_empty() {
            continue;
        }
        let rest = trimmed
            .strip_prefix("pub struct ")
            .or_else(|| trimmed.strip_prefix("pub enum "));
        if let Some(rest) = rest {
            let name = rest
                .split(|c: char| c.is_whitespace() || c == '{' || c == '(' || c == ';' || c == '<')
                .next()
                .unwrap_or("")
                .to_string();
            if !name.is_empty() {
                decls.push(TypeDecl {
                    name,
                    derives: std::mem::take(&mut pending),
                });
            }
            pending.clear();
            continue;
        }
        pending.clear();
    }

    decls
}

fn split_derive_tokens(buffer: &str) -> Vec<String> {
    buffer
        .trim_end_matches(']')
        .trim_end_matches(')')
        .split(',')
        .map(str::trim)
        .filter(|token| !token.is_empty())
        .map(str::to_string)
        .collect()
}

/// ZG1（wire 侧）：每个 `pub struct` / `pub enum` 的 derive 必须含独立 token `TS`。
fn wire_zone_violations(file: &str, text: &str) -> Vec<String> {
    let mut problems = Vec::new();
    for decl in parse_type_decls(text) {
        if !decl.derives.iter().any(|token| token == "TS") {
            problems.push(format!("{file}: {} 缺 TS derive", decl.name));
        }
    }
    problems
}

/// ZG1（非契约区侧）：禁止 `ts_rs` / `TS` derive / `camelCase` / `deny_unknown_fields` / `Dto` 后缀名。
fn non_wire_zone_violations(file: &str, text: &str) -> Vec<String> {
    let mut problems = Vec::new();
    for (index, line) in text.lines().enumerate() {
        if is_comment_line(line) {
            continue;
        }
        if line.contains("ts_rs") {
            problems.push(format!("{file}:{} 出现 ts_rs", index + 1));
        }
        if line.contains("camelCase") {
            problems.push(format!("{file}:{} 出现 camelCase", index + 1));
        }
        if line.contains("deny_unknown_fields") {
            problems.push(format!("{file}:{} 出现 deny_unknown_fields", index + 1));
        }
    }
    for decl in parse_type_decls(text) {
        if decl.derives.iter().any(|token| token == "TS") {
            problems.push(format!("{file}: {} 出现 TS derive", decl.name));
        }
        if decl.name.ends_with("Dto") && !NON_DTO_SUFFIX_ALLOWED.contains(&decl.name.as_str()) {
            problems.push(format!("{file}: {} 以 Dto 结尾", decl.name));
        }
    }
    problems
}

/// ZG3：按区判定禁用片段（`in_wire = true` 时查 `wire` 侧，否则查非契约区）。
fn zone_reference_violations(in_wire: bool, file: &str, text: &str) -> Vec<String> {
    let mut problems = Vec::new();
    let forbidden: Vec<String> = if in_wire {
        NON_WIRE_TOP_MODULES
            .iter()
            .flat_map(|module| [format!("crate::{module}"), format!("super::{module}")])
            .collect()
    } else {
        NON_WIRE_FORBIDDEN.iter().map(|s| s.to_string()).collect()
    };
    for (index, line) in text.lines().enumerate() {
        if is_comment_line(line) {
            continue;
        }
        for fragment in &forbidden {
            if line.contains(fragment.as_str()) {
                problems.push(format!("{file}:{} 出现 {fragment}", index + 1));
            }
        }
    }
    problems
}

/// 按「标识符边界」判定文本是否出现某名字（避免 `ToolCallDto` 命中 `ToolCall`）。
fn contains_identifier(text: &str, needle: &str) -> bool {
    if needle.is_empty() {
        return false;
    }
    let mut start = 0usize;
    while let Some(offset) = text[start..].find(needle) {
        let pos = start + offset;
        let before_ok = text[..pos]
            .chars()
            .next_back()
            .is_none_or(|c| !(c.is_alphanumeric() || c == '_'));
        let after = &text[pos + needle.len()..];
        let after_ok = after
            .chars()
            .next()
            .is_none_or(|c| !(c.is_alphanumeric() || c == '_'));
        if before_ok && after_ok {
            return true;
        }
        start = pos + needle.len();
    }
    false
}

/// ZG4：`wire` 文本中不得出现非契约区的 `pub struct` / `pub enum` 名。
fn foreign_name_violations(
    file: &str,
    text: &str,
    non_wire_names: &BTreeSet<String>,
) -> Vec<String> {
    let mut problems = Vec::new();
    for name in non_wire_names {
        if contains_identifier(text, name) {
            problems.push(format!("{file}: 出现非契约区类型名 {name}"));
        }
    }
    problems
}

/// ZG4：`wire/mod.rs` 的 `pub use` 只能指向 `wire` 自己的子模块。
fn wire_reexport_violations(file: &str, text: &str) -> Vec<String> {
    let mut problems = Vec::new();
    let modules: BTreeSet<String> = parse_type_decls(text)
        .into_iter()
        .map(|decl| decl.name)
        .collect();
    let declared: BTreeSet<String> = text
        .lines()
        .filter_map(|line| line.trim().strip_prefix("pub mod "))
        .map(|rest| {
            rest.split(|c: char| c.is_whitespace() || c == ';' || c == '{')
                .next()
                .unwrap_or("")
                .to_string()
        })
        .filter(|name| !name.is_empty())
        .collect();
    for (index, line) in text.lines().enumerate() {
        let trimmed = line.trim();
        let Some(rest) = trimmed.strip_prefix("pub use ") else {
            continue;
        };
        let target = rest
            .split(|c: char| c.is_whitespace() || c == ';')
            .next()
            .unwrap_or("");
        let root = target.split("::").next().unwrap_or("");
        if root.is_empty() {
            continue;
        }
        if !declared.contains(root) && !modules.contains(root) {
            problems.push(format!(
                "{file}:{} pub use 指向 wire 之外的模块 {root}",
                index + 1
            ));
        }
    }
    problems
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

/// ZG1：归属闸。wire 侧必须全带 TS；非契约区禁止 TS / serde wire 语义 / Dto 后缀名。
#[test]
fn zg1_zone_ownership() {
    let (wire_files, outside_wire_files) = zone_files();

    // 非空自检：扫描口径漂移（目录改名 / 递归失效）时立即暴露，避免空集合静默通过。
    assert!(!wire_files.is_empty(), "wire 区未扫描到任何 .rs 文件");
    assert!(
        !outside_wire_files.is_empty(),
        "非契约区未扫描到任何 .rs 文件"
    );

    let mut problems = Vec::new();
    let mut wire_decls = 0usize;
    for file in &wire_files {
        let text =
            fs::read_to_string(file).unwrap_or_else(|e| panic!("{} 可读: {}", file.display(), e));
        wire_decls += parse_type_decls(&text).len();
        problems.extend(wire_zone_violations(&relative(file), &text));
    }
    assert!(
        wire_decls > 0,
        "wire 区未解析到任何 pub struct / pub enum，状态机口径可能已漂移"
    );

    for file in &outside_wire_files {
        let text =
            fs::read_to_string(file).unwrap_or_else(|e| panic!("{} 可读: {}", file.display(), e));
        problems.extend(non_wire_zone_violations(&relative(file), &text));
    }

    assert!(problems.is_empty(), "ZG1 归属闸未通过: {problems:#?}");
}

/// ZG3：方向闸。非契约区不得引用 wire，wire 不得引用非契约区顶层模块。
#[test]
fn zg3_zone_direction() {
    let (wire_files, outside_wire_files) = zone_files();
    assert!(!wire_files.is_empty(), "wire 区未扫描到任何 .rs 文件");
    assert!(
        !outside_wire_files.is_empty(),
        "非契约区未扫描到任何 .rs 文件"
    );

    let mut problems = Vec::new();
    for file in &outside_wire_files {
        let text =
            fs::read_to_string(file).unwrap_or_else(|e| panic!("{} 可读: {}", file.display(), e));
        problems.extend(zone_reference_violations(false, &relative(file), &text));
    }
    for file in &wire_files {
        let text =
            fs::read_to_string(file).unwrap_or_else(|e| panic!("{} 可读: {}", file.display(), e));
        problems.extend(zone_reference_violations(true, &relative(file), &text));
    }

    assert!(problems.is_empty(), "ZG3 方向闸未通过: {problems:#?}");
}

/// ZG4：外溢闸。非契约区类型名不得混入 wire 文本；`wire/mod.rs` 不得 re-export 外部模块。
#[test]
fn zg4_zone_overflow() {
    let (wire_files, outside_wire_files) = zone_files();
    assert!(!wire_files.is_empty(), "wire 区未扫描到任何 .rs 文件");
    assert!(
        !outside_wire_files.is_empty(),
        "非契约区未扫描到任何 .rs 文件"
    );

    let mut non_wire_names = BTreeSet::new();
    for file in &outside_wire_files {
        let text =
            fs::read_to_string(file).unwrap_or_else(|e| panic!("{} 可读: {}", file.display(), e));
        for decl in parse_type_decls(&text) {
            non_wire_names.insert(decl.name);
        }
    }

    let mut problems = Vec::new();
    for file in &wire_files {
        let text =
            fs::read_to_string(file).unwrap_or_else(|e| panic!("{} 可读: {}", file.display(), e));
        problems.extend(foreign_name_violations(
            &relative(file),
            &text,
            &non_wire_names,
        ));
        if file.file_name().and_then(|name| name.to_str()) == Some("mod.rs")
            && file.parent() == Some(wire_root().as_path())
        {
            problems.extend(wire_reexport_violations(&relative(file), &text));
        }
    }

    assert!(problems.is_empty(), "ZG4 外溢闸未通过: {problems:#?}");
}

/// ZG1 / ZG3 / ZG4 的表驱动用例：闸门必须能红（§4.7）。
#[test]
fn zg_guards_are_falsifiable() {
    #[derive(Clone, Copy)]
    enum Guard {
        WireOwnership,
        NonWireOwnership,
        DirectionOutsideWire,
        ForeignName,
    }

    struct Case {
        name: &'static str,
        guard: Guard,
        source: &'static str,
        expect_violation: bool,
    }

    let cases = [
        Case {
            name: "非契约区加 #[derive(TS)]",
            guard: Guard::NonWireOwnership,
            source: "#[derive(TS)]\npub struct Foo { }\n",
            expect_violation: true,
        },
        Case {
            name: "wire 缺 TS",
            guard: Guard::WireOwnership,
            source: "pub struct FooDto { }\n",
            expect_violation: true,
        },
        Case {
            name: "非契约区字段名 camelCase",
            guard: Guard::NonWireOwnership,
            source: "#[serde(rename_all = \"camelCase\")]\npub struct Foo { }\n",
            expect_violation: true,
        },
        Case {
            name: "非契约区类型名带 Dto",
            guard: Guard::NonWireOwnership,
            source: "pub struct FooDto;\n",
            expect_violation: true,
        },
        Case {
            name: "两区互引",
            guard: Guard::DirectionOutsideWire,
            source: "use crate::wire::FooDto;\n",
            expect_violation: true,
        },
        Case {
            name: "wire 引用 core 类型名",
            guard: Guard::ForeignName,
            source: "pub struct A { pub x: Message }\n",
            expect_violation: true,
        },
        Case {
            name: "合法 wire",
            guard: Guard::WireOwnership,
            source: "#[derive(TS)]\npub struct FooDto;\n",
            expect_violation: false,
        },
        Case {
            name: "合法 core",
            guard: Guard::NonWireOwnership,
            source: "pub struct Message { }\n",
            expect_violation: false,
        },
    ];

    for case in &cases {
        let violations = match case.guard {
            Guard::WireOwnership => wire_zone_violations("<case>", case.source),
            Guard::NonWireOwnership => non_wire_zone_violations("<case>", case.source),
            Guard::DirectionOutsideWire => zone_reference_violations(false, "<case>", case.source),
            Guard::ForeignName => {
                let mut names = BTreeSet::new();
                names.insert("Message".to_string());
                foreign_name_violations("<case>", case.source, &names)
            }
        };
        assert_eq!(
            !violations.is_empty(),
            case.expect_violation,
            "用例「{}」判定与预期不符: {violations:?}",
            case.name
        );
    }

    // ZG3：wire 引用 core 的显式用例，与合法根别名写法对照。
    assert!(
        !zone_reference_violations(true, "<case>", "use crate::core::llm::Message;\n").is_empty(),
        "用例「wire 引用 core」应判违规"
    );
    assert!(
        !zone_reference_violations(false, "<case>", "use super::*;\n").is_empty(),
        "用例「非契约区 use super::*」应判违规"
    );
    assert!(
        zone_reference_violations(true, "<case>", "use crate::Millis;\n").is_empty(),
        "wire 引用根别名 Millis 属合法写法"
    );

    // ZG4：标识符边界匹配不应把 MessageDto 当成 Message。
    let mut names = BTreeSet::new();
    names.insert("Message".to_string());
    assert!(
        foreign_name_violations("<case>", "pub struct MessageDto;\n", &names).is_empty(),
        "标识符边界匹配不应把 MessageDto 当成 Message"
    );

    // ZG4：wire/mod.rs 的 pub use 指向 wire 之外模块应判违规。
    assert!(
        !wire_reexport_violations("<case>", "pub mod agent;\npub use core::*;\n").is_empty(),
        "用例「wire re-export 外部模块」应判违规"
    );
    assert!(
        wire_reexport_violations("<case>", "pub mod agent;\npub use agent::*;\n").is_empty(),
        "合法 wire re-export 应通过"
    );
}
