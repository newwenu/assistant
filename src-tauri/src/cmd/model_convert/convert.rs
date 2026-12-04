// 参考: I95-model-convert-spec.md §5.2 / §5.3 / §6.6 — 命令层只做参数解包、DTO 组装与错误映射
//
// 作业槽与事件出口在此装配：`start` 占槽后把管线丢进后台线程，`cancel` 置标志，
// `status` 读快照；业务全部在 `assistant-model-convert` crate 内。

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use assistant_model_convert::{
    capabilities, convert, CancelFlag, ConvertError, JobEvents, JobReporter, JobSlot,
};
use assistant_protocol::{
    ModelConvertCapabilitiesDto, ModelConvertErrorDto, ModelConvertJobDto, ModelConvertProgressDto,
    ModelConvertRequestDto, ModelConvertStateDto,
};
use tauri::{command, AppHandle, State};

use super::{MODEL_CONVERT_PROGRESS, MODEL_CONVERT_STATE};

/// 特性运行时：单作业槽 + 事件出口（§6.6）。
pub struct ModelConvertRuntime {
    app: AppHandle,
    slot: Arc<JobSlot>,
}

impl ModelConvertRuntime {
    pub fn new(app: &AppHandle) -> Self {
        Self {
            app: app.clone(),
            slot: Arc::new(JobSlot::new()),
        }
    }

    fn slot(&self) -> Arc<JobSlot> {
        self.slot.clone()
    }

    fn events(&self) -> Arc<dyn JobEvents> {
        Arc::new(AppEvents(self.app.clone()))
    }

    fn emit_state(&self, dto: ModelConvertJobDto) {
        crate::protocol::events::emit_broadcast(&self.app, MODEL_CONVERT_STATE, dto);
    }

    /// 退出时置取消标志，不发事件（窗口已销毁）。
    pub fn shutdown(&self) {
        let current = self.slot.snapshot(None);
        if matches!(
            current.state,
            ModelConvertStateDto::Running | ModelConvertStateDto::Cancelling
        ) {
            let _ = self.slot.request_cancel(&current.job_id);
        }
    }
}

/// 事件出口实现：广播到所有窗口（§5.3）。
struct AppEvents(AppHandle);

impl JobEvents for AppEvents {
    fn emit_progress(&self, dto: ModelConvertProgressDto) {
        crate::protocol::events::emit_broadcast(&self.0, MODEL_CONVERT_PROGRESS, dto);
    }

    fn emit_state(&self, dto: ModelConvertJobDto) {
        crate::protocol::events::emit_broadcast(&self.0, MODEL_CONVERT_STATE, dto);
    }
}

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_millis() as i64)
        .unwrap_or_default()
}

fn new_job_id(now_ms: i64) -> String {
    static SEQ: AtomicU64 = AtomicU64::new(0);
    format!("mc-{now_ms}-{}", SEQ.fetch_add(1, Ordering::Relaxed))
}

#[command]
pub fn model_convert_capabilities() -> ModelConvertCapabilitiesDto {
    capabilities()
}

#[command]
pub async fn model_convert_start(
    rt: State<'_, Arc<ModelConvertRuntime>>,
    request: ModelConvertRequestDto,
) -> Result<ModelConvertJobDto, ModelConvertErrorDto> {
    let started_at = now_ms();
    let job_id = new_job_id(started_at);

    let prepared = tauri::async_runtime::spawn_blocking(move || {
        convert::prepare(&request, job_id).map_err(|err| {
            log::debug!("model_convert_start rejected: {}", err);
            ModelConvertErrorDto::from(err)
        })
    })
    .await
    .map_err(|err| {
        ModelConvertErrorDto::from(ConvertError::Io(format!(
            "model_convert_start task failed: {err}"
        )))
    })??;

    let running = prepared.running_dto(started_at);
    let cancel = CancelFlag::new();
    rt.slot()
        .occupy(running.clone(), cancel.clone())
        .map_err(ModelConvertErrorDto::from)?;
    rt.emit_state(running.clone());

    let slot = rt.slot();
    let events = rt.events();
    let worker_job = running.clone();
    std::thread::Builder::new()
        .name(format!("model-convert-{}", running.job_id))
        .spawn(move || {
            let mut reporter = JobReporter::new(events, slot, cancel, worker_job);
            let outcome = convert::execute(&prepared, &mut reporter);
            let finished_at = now_ms();
            let (state, error) = match outcome {
                Ok(()) => (ModelConvertStateDto::Succeeded, None),
                Err(ConvertError::Cancelled) => (ModelConvertStateDto::Cancelled, None),
                Err(err) => {
                    log::warn!("model_convert 作业失败: {}", err);
                    (
                        ModelConvertStateDto::Failed,
                        Some(ModelConvertErrorDto::from(err)),
                    )
                }
            };
            reporter.finish(state, error, finished_at);
        })
        .map_err(|err| {
            ModelConvertErrorDto::from(ConvertError::Io(format!("后台线程启动失败: {err}")))
        })?;

    Ok(running)
}

#[command]
pub fn model_convert_cancel(
    rt: State<'_, Arc<ModelConvertRuntime>>,
    job_id: String,
) -> Result<ModelConvertJobDto, ModelConvertErrorDto> {
    let job = rt
        .slot()
        .request_cancel(&job_id)
        .map_err(ModelConvertErrorDto::from)?;
    rt.emit_state(job.clone());
    Ok(job)
}

#[command]
pub fn model_convert_status(
    rt: State<'_, Arc<ModelConvertRuntime>>,
    job_id: Option<String>,
) -> ModelConvertJobDto {
    rt.slot().snapshot(job_id.as_deref())
}
