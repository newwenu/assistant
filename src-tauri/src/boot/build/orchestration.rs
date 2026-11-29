// 参考: docs/store/I69a-agent-orchestration-base-spec.md §8.4 — 台账装配与启动孤儿收口

use std::sync::Arc;

use assistant_orchestrator::{Orchestrator, RunEventSink, RunHost, StorageLedger};
use tauri::Manager;

use crate::adapters::orchestration::{TauriRunEventSink, TauriRunHost};
use crate::boot::ctx::StartupCtx;
use crate::boot::resources::{CapErr, CapValue};
use crate::db_state::DbState;

/// 台账装配：与 `storage` 共用同一份连接句柄，不另开库、不建第二套连接。
///
/// 装配末尾只跑一次孤儿收口（§8.4）：活跃判定**只**取 `TurnTasks::is_busy`，
/// 禁止按时间戳判定（RD12）。扫描失败只降级台账，不影响启动。
pub fn build(ctx: &StartupCtx<'_>) -> Result<CapValue, CapErr> {
    let storage = ctx.get::<DbState>("storage")?;
    let ledger = Arc::new(StorageLedger::new(Arc::clone(&storage.0)));
    let tasks = ctx
        .app
        .state::<Arc<assistant_agent::kernel::TurnTasks>>()
        .inner()
        .clone();

    match ledger.recover_orphaned(&|conversation_id| tasks.is_busy(conversation_id)) {
        Ok(ids) if !ids.is_empty() => {
            log::warn!("启动收口孤儿 run {} 条: {ids:?}", ids.len());
        }
        Ok(_) => {}
        Err(err) => log::warn!("孤儿 run 扫描失败，本轮跳过: {err}"),
    }

    Ok(ledger)
}

/// 编排器装配：宿主端口与事件出口都绑本进程 `AppHandle`，控制块因此只在本进程有效。
///
/// 台账从槽取同一份实例（`orchestration_ledger`），命令层不得另建第二套。
pub fn build_orchestrator(ctx: &StartupCtx<'_>) -> Result<CapValue, CapErr> {
    let ledger = ctx.get::<StorageLedger>("orchestration_ledger")?;
    let host: Arc<dyn RunHost> = Arc::new(TauriRunHost::new(ctx.app.clone()));
    let events: Arc<dyn RunEventSink> = Arc::new(TauriRunEventSink::new(ctx.app.clone()));
    Ok(Arc::new(
        Orchestrator::new(host, ledger).with_events(events),
    ))
}
