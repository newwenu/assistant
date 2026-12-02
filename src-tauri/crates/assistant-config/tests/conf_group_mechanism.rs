// 参考: docs/store/quicktask-conf-group-mechanism-spec.md §2 O1–O6 / §7 B1–B3

mod common;

use std::path::Path;
use std::sync::mpsc;
use std::sync::{Arc, Barrier};
use std::thread;
use std::time::Duration;

use assistant_config::app_conf::AppConf;
use assistant_config::{
    apply_patch_at, lock_group, update_group_at, ConfGroup, LoadPolicy, UpdateError,
};
use common::conf_path;
use serde::{Deserialize, Serialize};

macro_rules! probe_conf {
    ($name:ident, $group:literal, $file:literal) => {
        #[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Default)]
        struct $name {
            a: i32,
            b: i32,
        }

        impl ConfGroup for $name {
            const GROUP: &'static str = $group;
            const LOG_TAG: &'static str = "ProbeConf";
            const FILE_NAME: &'static str = $file;
            const LOAD_POLICY: LoadPolicy = LoadPolicy::Lenient;
        }
    };
}

probe_conf!(LockProbeA, "probe-lock-a", "probe-a.json");
probe_conf!(LockProbeB, "probe-lock-b", "probe-b.json");
probe_conf!(PlainConf, "probe-plain", "plain.json");

/// 严格策略 + 越界拒绝 + 命令专用键，覆盖 `update_group_at` 的四种失败与剥离逻辑。
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Default)]
struct RangeConf {
    a: i32,
    b: i32,
}

impl ConfGroup for RangeConf {
    const GROUP: &'static str = "probe-range";
    const LOG_TAG: &'static str = "RangeConf";
    const FILE_NAME: &'static str = "range.json";
    const LOAD_POLICY: LoadPolicy = LoadPolicy::Lenient;
    const COMMAND_ONLY_KEYS: &'static [&'static str] = &["b"];

    fn validate(&self) -> Result<(), String> {
        if self.a > 10 {
            return Err(format!("a must be <= 10, got {}", self.a));
        }
        Ok(())
    }
}

/// 严格策略组：损坏即报错，用于覆盖 `UpdateError::Load`。
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Default)]
struct StrictConf {
    a: i32,
}

impl ConfGroup for StrictConf {
    const GROUP: &'static str = "probe-strict";
    const LOG_TAG: &'static str = "StrictConf";
    const FILE_NAME: &'static str = "strict.json";
    const LOAD_POLICY: LoadPolicy = LoadPolicy::Strict;
}

/// 带上界的组：覆盖 `MAX_BYTES` 的加载拒绝与写回拒绝。
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Default)]
struct CapConf {
    blob: String,
}

impl ConfGroup for CapConf {
    const GROUP: &'static str = "probe-cap";
    const LOG_TAG: &'static str = "CapConf";
    const FILE_NAME: &'static str = "cap.json";
    const LOAD_POLICY: LoadPolicy = LoadPolicy::Lenient;
    const MAX_BYTES: Option<u64> = Some(64);
}

fn read(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap()
}

#[test]
fn lock_group_excludes_same_group() {
    let guard = lock_group::<LockProbeA>();
    let (tx, rx) = mpsc::channel();
    let handle = thread::spawn(move || {
        let _g = lock_group::<LockProbeA>();
        tx.send(()).unwrap();
    });
    assert!(
        rx.recv_timeout(Duration::from_millis(100)).is_err(),
        "同组第二次取锁必须等待第一次释放"
    );
    drop(guard);
    rx.recv_timeout(Duration::from_secs(2)).unwrap();
    handle.join().unwrap();
}

#[test]
fn lock_group_allows_other_groups() {
    let guard = lock_group::<LockProbeA>();
    let (tx, rx) = mpsc::channel();
    let handle = thread::spawn(move || {
        let _g = lock_group::<LockProbeB>();
        tx.send(()).unwrap();
    });
    rx.recv_timeout(Duration::from_millis(100))
        .expect("异组取锁不应被阻塞");
    handle.join().unwrap();
    drop(guard);
}

#[test]
fn need_write_false_keeps_file_untouched() {
    let (_dir, path) = conf_path("plain.json");
    let conf = PlainConf {
        a: 3,
        ..Default::default()
    };
    conf.save_to(&path).unwrap();
    let before = read(&path);

    let (prev, next, out) = update_group_at::<PlainConf, i32>(&path, |c| {
        c.a = 9;
        Ok((c.b, false))
    })
    .unwrap();

    assert_eq!(out, 0);
    assert_eq!(prev.a, 3);
    assert_eq!(next.a, 9, "闭包的内存改动仍应体现在新值上");
    assert_eq!(read(&path), before, "need_write = false 时文件内容必须不变");
}

#[test]
fn update_group_load_error_is_classified() {
    let (_dir, path) = conf_path("strict.json");
    std::fs::write(&path, b"not json at all").unwrap();
    let err = update_group_at::<StrictConf, ()>(&path, |_c| Ok(((), true))).unwrap_err();
    assert!(matches!(err, UpdateError::Load(_)), "unexpected: {err:?}");
}

#[test]
fn update_group_closure_rejection_is_classified() {
    let (_dir, path) = conf_path("range.json");
    std::fs::write(&path, r#"{"a":1,"b":1}"#).unwrap();
    let err =
        update_group_at::<RangeConf, ()>(&path, |_c| Err("refused by closure".into())).unwrap_err();
    assert!(
        matches!(err, UpdateError::Rejected(_)),
        "unexpected: {err:?}"
    );
    assert_eq!(read(&path), r#"{"a":1,"b":1}"#, "被拒时文件必须原样");
}

#[test]
fn update_group_validate_rejection_is_classified() {
    let (_dir, path) = conf_path("range-validate.json");
    std::fs::write(&path, r#"{"a":1,"b":1}"#).unwrap();
    let err = update_group_at::<RangeConf, ()>(&path, |c| {
        c.a = 99;
        Ok(((), true))
    })
    .unwrap_err();
    assert!(
        matches!(err, UpdateError::Rejected(_)),
        "unexpected: {err:?}"
    );
    assert_eq!(read(&path), r#"{"a":1,"b":1}"#, "校验失败时文件必须原样");
}

#[test]
fn update_group_write_failure_is_classified() {
    let (dir, path) = conf_path("range-write.json");
    std::fs::write(&path, r#"{"a":1,"b":1}"#).unwrap();
    std::fs::create_dir_all(dir.path().join("range-write.tmp")).unwrap();

    let err = update_group_at::<RangeConf, ()>(&path, |c| {
        c.a = 2;
        Ok(((), true))
    })
    .unwrap_err();
    assert!(matches!(err, UpdateError::Write(_)), "unexpected: {err:?}");
    assert_eq!(read(&path), r#"{"a":1,"b":1}"#, "写盘失败时文件必须原样");
}

#[test]
fn apply_patch_at_strips_command_only_keys() {
    let (_dir, path) = conf_path("range-patch.json");
    std::fs::write(&path, r#"{"a":1,"b":7}"#).unwrap();

    let (prev, next) =
        apply_patch_at::<RangeConf>(&path, serde_json::json!({ "a": 2, "b": 9 })).unwrap();

    assert_eq!(prev.a, 1);
    assert_eq!(next.a, 2);
    assert_eq!(next.b, 7, "命令专用键必须被忽略");
    assert_eq!(RangeConf::load_from(&path).unwrap(), next);
}

#[test]
fn max_bytes_rejects_oversized_load() {
    let (_dir, path) = conf_path("cap.json");
    let oversized = format!(r#"{{"blob":"{}"}}"#, "x".repeat(100));
    std::fs::write(&path, &oversized).unwrap();

    let err = CapConf::load_from(&path).unwrap_err();
    assert!(err.to_string().contains("exceeds"), "unexpected: {err}");
    assert_eq!(read(&path), oversized, "超限加载不得覆盖原文件");
}

#[test]
fn max_bytes_rejects_oversized_write() {
    let (_dir, path) = conf_path("cap-write.json");
    let small = r#"{"blob":"ok"}"#;
    std::fs::write(&path, small).unwrap();

    let err = update_group_at::<CapConf, ()>(&path, |c| {
        c.blob = "x".repeat(100);
        Ok(((), true))
    })
    .unwrap_err();
    assert!(matches!(err, UpdateError::Write(_)), "unexpected: {err:?}");
    assert_eq!(read(&path), small, "超限写回必须被拒且文件原样");
    assert!(!path.with_extension("tmp").exists(), "不得留半写临时文件");
}

#[test]
fn lenient_load_keeps_corrupt_copy() {
    let (_dir, path) = conf_path("range-corrupt.json");
    let broken = "not json at all";
    std::fs::write(&path, broken).unwrap();

    let loaded = RangeConf::load_from(&path).unwrap();
    assert_eq!(loaded, RangeConf::default(), "损坏必须回落默认值");

    let corrupt = path.with_extension("json.corrupt");
    assert_eq!(read(&corrupt), broken, ".corrupt 必须保留原始字节");
    assert!(!read(&path).contains("not json"), "主文件必须被默认值覆盖");
}

#[test]
fn lenient_load_tolerates_out_of_range_values() {
    let (_dir, path) = conf_path("range-oob.json");
    let raw = r#"{"a":99,"b":1}"#;
    std::fs::write(&path, raw).unwrap();

    let loaded = RangeConf::load_from(&path).unwrap();
    assert_eq!(loaded.a, 99, "越界但类型合法的值必须原样采用，由前端修正");
    assert_eq!(read(&path), raw, "加载期不得因单字段越界重写或丢弃整份配置");
    assert!(
        !path.with_extension("json.corrupt").exists(),
        "越界不是损坏，不得留 .corrupt"
    );
}

#[test]
fn migrate_noop_does_not_rewrite() {
    let (_dir, path) = conf_path("config.json");
    let compact = serde_json::to_string(&AppConf::new()).unwrap();
    std::fs::write(&path, &compact).unwrap();

    let loaded = AppConf::load_from(&path).unwrap();
    assert_eq!(loaded, AppConf::new());
    assert_eq!(
        read(&path),
        compact,
        "结构未变的迁移不得重写盘（缩进差异不算变化）"
    );
}

#[test]
fn update_group_prevents_lost_update() {
    let (_dir, path) = conf_path("plain-locked.json");
    PlainConf::default().save_to(&path).unwrap();
    let barrier = Arc::new(Barrier::new(2));

    let handles: Vec<_> = [true, false]
        .into_iter()
        .map(|write_a| {
            let path = path.clone();
            let barrier = barrier.clone();
            thread::spawn(move || {
                barrier.wait();
                update_group_at::<PlainConf, ()>(&path, |c| {
                    thread::sleep(Duration::from_millis(50));
                    if write_a {
                        c.a = 1;
                    } else {
                        c.b = 2;
                    }
                    Ok(((), true))
                })
                .unwrap();
            })
        })
        .collect();

    for handle in handles {
        handle.join().unwrap();
    }
    let merged = PlainConf::load_from(&path).unwrap();
    assert_eq!(
        (merged.a, merged.b),
        (1, 2),
        "同组并发写必须两个字段都在（锁覆盖读-改-写）"
    );
}

/// 反向对照：同一份快照上的两次读-改-写，后写者必然抹掉先写者的字段。
///
/// 本用例替代「临时把 `lock_group` 改成独立锁」的变异验证：它确定性地复现
/// lost update，证明上面的并发用例确实有判别力，而不是靠时序巧合通过。
#[test]
fn lost_update_is_reproducible_without_lock() {
    let (_dir, path) = conf_path("plain-control.json");
    PlainConf::default().save_to(&path).unwrap();

    let mut stale_a = PlainConf::load_from(&path).unwrap();
    let mut stale_b = PlainConf::load_from(&path).unwrap();
    stale_a.a = 1;
    stale_a.save_to(&path).unwrap();
    stale_b.b = 2;
    stale_b.save_to(&path).unwrap();

    let merged = PlainConf::load_from(&path).unwrap();
    assert_eq!(merged.a, 0, "后写者基于旧快照，先写者的字段被抹掉");
    assert_eq!(merged.b, 2);
}
