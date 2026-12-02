//! `available_space` 的行为面（I93b §5 V1–V4）。

use std::path::PathBuf;

use assistant_resource_probe::disk::available_space;

#[test]
fn existing_dir_reports_some_positive_value() {
    let dir = tempfile::tempdir().expect("tempdir");
    let value = available_space(dir.path()).expect("existing dir must resolve");
    assert!(value > 0, "available bytes must be positive, got {value}");
}

#[test]
fn missing_deep_path_follows_existing_ancestor() {
    let dir = tempfile::tempdir().expect("tempdir");
    let deep = dir.path().join("a").join("b").join("c");
    assert!(
        !deep.exists(),
        "the deep path must not exist before the call"
    );

    // 两次调用之间盘余量可变化（J4 不缓存），逐次成对读取，任一次成对相等即成立
    let mut matched = false;
    for _ in 0..3 {
        let deep_value = available_space(&deep).expect("deep path must resolve via ancestor");
        let parent_value = available_space(dir.path()).expect("tempdir must resolve");
        if deep_value == parent_value {
            matched = true;
            break;
        }
    }
    assert!(
        matched,
        "deep path must report its existing ancestor's value"
    );
}

#[test]
fn consecutive_calls_are_independent() {
    let dir = tempfile::tempdir().expect("tempdir");
    for _ in 0..2 {
        assert!(
            available_space(dir.path()).is_some(),
            "each call must answer on its own"
        );
    }
}

#[cfg(windows)]
#[test]
fn unavailable_path_returns_none() {
    let missing_root = ('D'..='Z')
        .map(|letter| PathBuf::from(format!("{letter}:\\")))
        .find(|root| !root.exists());
    let Some(root) = missing_root else {
        eprintln!("skip: every drive letter D–Z exists on this machine");
        return;
    };
    let target = root.join("deep").join("dir");
    assert!(
        available_space(&target).is_none(),
        "unresolvable root must report unavailable, got {:?}",
        available_space(&target)
    );
}

#[cfg(unix)]
#[test]
fn root_path_resolves() {
    assert!(available_space(std::path::Path::new("/")).is_some());
}
