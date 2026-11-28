// 参考: docs/store/I69a-agent-orchestration-base-spec.md §5.5 — `ChannelTap` 与 `TurnTap` 实现。
// 事件广播接线不属本文件（那属 `event.rs` + 宿主侧适配层）。

use std::sync::Mutex;

use tokio::sync::oneshot;

use crate::port::{TurnStatusTap, TurnTap};

pub(crate) struct TerminatedNotice {
    pub(crate) status: TurnStatusTap,
    pub(crate) error: Option<String>,
}

/// tap 的实现：非阻塞、只发射一次、不 panic（失败不回灌 turn 终态）。
pub(crate) struct ChannelTap {
    tx: Mutex<Option<oneshot::Sender<TerminatedNotice>>>,
}

impl ChannelTap {
    pub(crate) fn new(tx: oneshot::Sender<TerminatedNotice>) -> Self {
        Self {
            tx: Mutex::new(Some(tx)),
        }
    }
}

impl TurnTap for ChannelTap {
    fn on_terminated(&self, _turn_id: &str, status: TurnStatusTap, error: Option<&str>) {
        let sender = self.tx.lock().unwrap_or_else(|e| e.into_inner()).take();
        if let Some(sender) = sender {
            let _ = sender.send(TerminatedNotice {
                status,
                error: error.map(str::to_string),
            });
        }
    }
}
