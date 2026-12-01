/// 编译时刻常量，由 `build.rs` 经 `cargo:rustc-env` 注入，UTC ISO8601。
pub const BUILT_AT: &str = env!("BUILD_TIME");

/// 展示版本：debug 构建追加 `-dev`，release 构建原样返回。
///
/// 纯函数，不读环境、不读文件；调用点传入 `CARGO_PKG_VERSION` 与 `cfg!(debug_assertions)`。
pub fn display_version(pkg_version: &str, is_debug: bool) -> String {
    if is_debug {
        format!("{pkg_version}-dev")
    } else {
        pkg_version.to_string()
    }
}

/// 当前二进制的展示版本：以本 crate 的 `CARGO_PKG_VERSION` 与 `debug_assertions` 派生。
pub fn current_display_version() -> String {
    display_version(env!("CARGO_PKG_VERSION"), cfg!(debug_assertions))
}

#[cfg(test)]
mod tests {
    use super::display_version;

    #[test]
    fn display_version_table() {
        let cases = [
            ("0.1.0", true, "0.1.0-dev"),
            ("0.1.0", false, "0.1.0"),
            ("1.2.3", true, "1.2.3-dev"),
            ("1.2.3", false, "1.2.3"),
            ("2.0.0-beta.1", true, "2.0.0-beta.1-dev"),
            ("2.0.0-beta.1", false, "2.0.0-beta.1"),
        ];
        for (pkg_version, is_debug, expected) in cases {
            assert_eq!(
                display_version(pkg_version, is_debug),
                expected,
                "pkg_version={pkg_version} is_debug={is_debug}"
            );
        }
    }
}
