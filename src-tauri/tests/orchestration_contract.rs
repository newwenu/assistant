// 参考: docs/store/I69-agent-orchestration-tasklist.md R0 门禁 — 唯一发射点（A2）
// 与 tap panic 不回灌（A5）。两项都用可执行断言表达，避免只靠人工 review。

use std::fs;
use std::panic::AssertUnwindSafe;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use assistant_agent::kernel::{EventSink, TurnEvent, TurnStatus};
use assistant_app::adapters::TappedSink;
use assistant_orchestrator::{TurnStatusTap, TurnTap};

fn manifest_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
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
fn a2_turn_spec_is_constructed_only_in_cmd_layer() {
    let root = manifest_dir();
    let mut files = Vec::new();
    collect_rs_files(&root.join("src"), &mut files);
    assert!(!files.is_empty(), "未找到源文件，扫描器可能已失效");

    let mut problems = Vec::new();
    for file in &files {
        let text = fs::read_to_string(file).expect("源文件可读");
        if text.contains("TurnSpec::agent()") || text.contains("TurnSpec::chat()") {
            let relative = file
                .strip_prefix(&root)
                .map(|path| path.to_string_lossy().replace('\\', "/"))
                .unwrap_or_default();
            if !relative.starts_with("src/cmd/") {
                problems.push(relative);
            }
        }
    }
    assert!(
        problems.is_empty(),
        "turn 发射点必须唯一在命令层，发现其他构造点: {problems:?}"
    );

    let mut crate_files = Vec::new();
    collect_rs_files(
        &root.join("crates/assistant-orchestrator/src"),
        &mut crate_files,
    );
    for file in &crate_files {
        let text = fs::read_to_string(file).expect("编排层源文件可读");
        assert!(
            !text.contains("TurnSpec::"),
            "编排层不得构造 turn 规格: {}",
            file.display()
        );
    }
}

struct RecordingSink {
    events: Mutex<Vec<TurnEvent>>,
}

impl RecordingSink {
    fn new() -> Self {
        Self {
            events: Mutex::new(Vec::new()),
        }
    }

    fn events(&self) -> Vec<TurnEvent> {
        self.events
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }
}

impl EventSink for RecordingSink {
    fn emit(&self, event: TurnEvent) {
        self.events
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push(event);
    }
}

struct PanickingTap;

impl TurnTap for PanickingTap {
    fn on_terminated(&self, _turn_id: &str, _status: TurnStatusTap, _error: Option<&str>) {
        panic!("tap 故意 panic");
    }
}

#[test]
fn a5_tap_panic_keeps_event_stream_intact() {
    let inner = Arc::new(RecordingSink::new());
    let sink: Arc<dyn EventSink> = inner.clone();
    let tapped = TappedSink::new(sink, Arc::new(PanickingTap));

    let emit = std::panic::catch_unwind(AssertUnwindSafe(|| {
        tapped.emit(TurnEvent::Terminated {
            turn_id: "conv:1".to_string(),
            status: TurnStatus::Completed,
            last_seq: 3,
            error: None,
        });
    }));

    assert!(emit.is_ok(), "tap panic 不得向事件流传播");
    let events = inner.events();
    assert_eq!(events.len(), 1, "宿主 sink 必须照常收到终态事件");
    assert!(matches!(
        events[0],
        TurnEvent::Terminated {
            status: TurnStatus::Completed,
            ..
        }
    ));
}
