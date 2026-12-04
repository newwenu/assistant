// 参考: I95-model-convert-spec.md §6.6 / §5.3 — 单作业槽、取消标志、进度节流与速率口径
//
// 本模块是 crate 内唯一持有跨线程状态的地方；事件出口用 trait 抽象，crate 不依赖 tauri，
// 由主 app 的插件层实现 `JobEvents` 把 DTO 推给前端。

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use assistant_protocol::{
    ModelConvertErrorDto, ModelConvertJobDto, ModelConvertPhaseDto, ModelConvertProgressDto,
    ModelConvertStateDto,
};

use crate::error::ConvertError;

/// 进度推送最小间隔（§5.3）。
pub const PROGRESS_MIN_INTERVAL_MS: u64 = 100;
/// 进度推送的累计张量阈值（§5.3）。
pub const PROGRESS_TENSOR_BATCH: u32 = 64;
/// 速率窗口（§5.3）。
pub const RATE_WINDOW_MS: u64 = 3000;
/// 速率窗口最小跨度（§5.3）。
pub const RATE_MIN_SPAN_MS: u64 = 1000;

/// 事件出口。主 app 用 `AppHandle::emit` 实现。
pub trait JobEvents: Send + Sync + 'static {
    fn emit_progress(&self, dto: ModelConvertProgressDto);
    fn emit_state(&self, dto: ModelConvertJobDto);
}

/// 取消标志（命令层与后台线程共享）。
#[derive(Clone, Default)]
pub struct CancelFlag(Arc<AtomicBool>);

impl CancelFlag {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn cancel(&self) {
        self.0.store(true, Ordering::SeqCst);
    }

    pub fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::SeqCst)
    }

    /// 取消检查点：张量边界与块边界都调这里（§6.6）。
    pub fn check(&self) -> Result<(), ConvertError> {
        if self.is_cancelled() {
            Err(ConvertError::Cancelled)
        } else {
            Ok(())
        }
    }
}

/// 无作业快照（`status` 的缺省返回）。
pub fn idle_job(job_id: String) -> ModelConvertJobDto {
    ModelConvertJobDto {
        job_id,
        state: ModelConvertStateDto::Idle,
        phase: None,
        bytes_done: 0,
        bytes_total: 0,
        tensor_done: 0,
        tensor_total: 0,
        current_tensor: None,
        source_kind: None,
        target_kind: None,
        output_path: None,
        error: None,
        started_at_ms: None,
        finished_at_ms: None,
    }
}

fn is_active(state: ModelConvertStateDto) -> bool {
    matches!(
        state,
        ModelConvertStateDto::Running | ModelConvertStateDto::Cancelling
    )
}

/// 单作业槽：`Mutex<Option<Job>>` + 取消标志（§6.6）。
#[derive(Default)]
pub struct JobSlot {
    inner: Mutex<SlotInner>,
}

#[derive(Default)]
struct SlotInner {
    job: Option<ModelConvertJobDto>,
    cancel: Option<CancelFlag>,
}

impl JobSlot {
    pub fn new() -> Self {
        Self::default()
    }

    /// 读快照：无作业或 `job_id` 不匹配都返回 `idle`。
    pub fn snapshot(&self, job_id: Option<&str>) -> ModelConvertJobDto {
        let inner = self.inner.lock().unwrap();
        match (&inner.job, job_id) {
            (Some(job), None) => job.clone(),
            (Some(job), Some(id)) if job.job_id == id => job.clone(),
            (_, Some(id)) => idle_job(id.to_string()),
            (None, None) => idle_job(String::new()),
        }
    }

    /// 占槽：已有运行中作业时 `Busy`（§6.6 单作业槽）。
    pub fn occupy(&self, job: ModelConvertJobDto, cancel: CancelFlag) -> Result<(), ConvertError> {
        let mut inner = self.inner.lock().unwrap();
        if let Some(current) = &inner.job {
            if is_active(current.state) {
                return Err(ConvertError::Busy);
            }
        }
        inner.job = Some(job);
        inner.cancel = Some(cancel);
        Ok(())
    }

    /// 置取消标志，状态转 `cancelling`。
    pub fn request_cancel(&self, job_id: &str) -> Result<ModelConvertJobDto, ConvertError> {
        let mut inner = self.inner.lock().unwrap();
        let cancel = inner.cancel.clone();
        let job = inner
            .job
            .as_mut()
            .ok_or_else(|| ConvertError::NotFound(format!("作业不存在：{job_id}")))?;
        if job.job_id != job_id {
            return Err(ConvertError::NotFound(format!("作业不存在：{job_id}")));
        }
        if !is_active(job.state) {
            return Err(ConvertError::NotFound(format!("作业已结束：{job_id}")));
        }
        if let Some(cancel) = cancel {
            cancel.cancel();
        }
        job.state = ModelConvertStateDto::Cancelling;
        Ok(job.clone())
    }

    /// 更新运行中快照（进度字段随推送更新，`status` 读到的是最新值）。
    pub fn update(&self, job: ModelConvertJobDto) {
        let mut inner = self.inner.lock().unwrap();
        if let Some(current) = inner.job.as_mut() {
            if current.job_id == job.job_id {
                inner.job = Some(job);
            }
        }
    }

    /// 落终态（保留最后一份结果供 `status` 读取，§7.2 页面切回可见）。
    pub fn complete(&self, job: ModelConvertJobDto) {
        let mut inner = self.inner.lock().unwrap();
        inner.job = Some(job);
        inner.cancel = None;
    }
}

/// 推送节流：距上次 ≥ 100 ms 或累计张量 ≥ 64 任一成立即推（§5.3）。
#[derive(Debug, Clone, Default)]
pub struct Throttle {
    last_emit_ms: u64,
    last_emit_tensors: u32,
    emitted: u32,
}

impl Throttle {
    pub fn should_emit(&mut self, now_ms: u64, tensor_done: u32, force: bool) -> bool {
        let elapsed = now_ms.saturating_sub(self.last_emit_ms);
        let tensors = tensor_done.saturating_sub(self.last_emit_tensors);
        let due = force || elapsed >= PROGRESS_MIN_INTERVAL_MS || tensors >= PROGRESS_TENSOR_BATCH;
        if due {
            self.last_emit_ms = now_ms;
            self.last_emit_tensors = tensor_done;
            self.emitted += 1;
        }
        due
    }

    /// 已推送次数（用例断言节流生效）。
    pub fn emitted(&self) -> u32 {
        self.emitted
    }
}

/// 速率：最近 3 s 内样本的字节增量 / 跨度；跨度不足 1 s 或无增长 → `None`。
pub fn rate_per_sec(samples: &[(u64, u64)], now_ms: u64) -> Option<u64> {
    let window_start = now_ms.saturating_sub(RATE_WINDOW_MS);
    let mut first: Option<(u64, u64)> = None;
    let mut last: Option<(u64, u64)> = None;
    for (at, bytes) in samples {
        if *at < window_start {
            continue;
        }
        first.get_or_insert((*at, *bytes));
        last = Some((*at, *bytes));
    }
    let (start_ms, start_bytes) = first?;
    let (end_ms, end_bytes) = last?;
    let span = end_ms.saturating_sub(start_ms);
    if span < RATE_MIN_SPAN_MS || end_bytes <= start_bytes {
        return None;
    }
    Some((end_bytes - start_bytes) / span * 1000)
}

/// 剩余时间：只在 `reading` / `writing` 且速率 > 0 时给出（§5.3）。
pub fn eta_ms(
    rate: Option<u64>,
    bytes_done: u64,
    bytes_total: u64,
    phase: ModelConvertPhaseDto,
) -> Option<u64> {
    if !matches!(
        phase,
        ModelConvertPhaseDto::Reading | ModelConvertPhaseDto::Writing
    ) {
        return None;
    }
    let rate = rate.filter(|value| *value > 0)?;
    let remaining = bytes_total.saturating_sub(bytes_done);
    Some(remaining * 1000 / rate)
}

/// 进度记录器：管线只在阶段切换、张量边界、块边界调用它。
pub struct JobReporter {
    events: Arc<dyn JobEvents>,
    slot: Arc<JobSlot>,
    cancel: CancelFlag,
    job: ModelConvertJobDto,
    throttle: Throttle,
    samples: VecDeque<(u64, u64)>,
    started: Instant,
    last_sample_ms: u64,
}

impl JobReporter {
    pub fn new(
        events: Arc<dyn JobEvents>,
        slot: Arc<JobSlot>,
        cancel: CancelFlag,
        job: ModelConvertJobDto,
    ) -> Self {
        Self {
            events,
            slot,
            cancel,
            job,
            throttle: Throttle::default(),
            samples: VecDeque::new(),
            started: Instant::now(),
            last_sample_ms: 0,
        }
    }

    pub fn cancel_flag(&self) -> &CancelFlag {
        &self.cancel
    }

    fn now_ms(&self) -> u64 {
        self.started.elapsed().as_millis() as u64
    }

    /// 切换阶段：`preparing` / `finalizing` 不推字节速率（§7.2）。
    pub fn set_phase(&mut self, phase: ModelConvertPhaseDto) {
        self.job.phase = Some(phase);
        self.push(true);
    }

    /// 进入下一个张量。
    pub fn begin_tensor(&mut self, name: &str) {
        self.job.current_tensor = Some(name.to_string());
        self.push(false);
    }

    /// 累加已完成字节（源侧口径，§6.4）。
    pub fn add_bytes(&mut self, bytes: u64) {
        self.job.bytes_done += bytes;
        let now = self.now_ms();
        if now != self.last_sample_ms {
            self.samples.push_back((now, self.job.bytes_done));
            self.last_sample_ms = now;
        }
        let window_start = now.saturating_sub(RATE_WINDOW_MS);
        while self
            .samples
            .front()
            .is_some_and(|(at, _)| *at < window_start)
        {
            self.samples.pop_front();
        }
    }

    /// 一个张量完成。
    pub fn tensor_done(&mut self, is_last: bool) {
        self.job.tensor_done += 1;
        self.push(is_last);
    }

    pub fn check_cancel(&self) -> Result<(), ConvertError> {
        self.cancel.check()
    }

    /// 收尾：落终态并推 `state`（`succeeded` / `failed` / `cancelled`）。
    pub fn finish(
        &mut self,
        state: ModelConvertStateDto,
        error: Option<ModelConvertErrorDto>,
        finished_at_ms: i64,
    ) -> ModelConvertJobDto {
        self.job.state = state;
        self.job.phase = None;
        self.job.error = error;
        self.job.finished_at_ms = Some(finished_at_ms);
        self.job.current_tensor = None;
        self.slot.complete(self.job.clone());
        self.events.emit_state(self.job.clone());
        self.job.clone()
    }

    fn progress_dto(&self) -> ModelConvertProgressDto {
        let phase = self.job.phase.unwrap_or(ModelConvertPhaseDto::Preparing);
        let now = self.now_ms();
        let samples: Vec<(u64, u64)> = self.samples.iter().copied().collect();
        let rate = rate_per_sec(&samples, now);
        ModelConvertProgressDto {
            job_id: self.job.job_id.clone(),
            phase,
            bytes_done: self.job.bytes_done,
            bytes_total: self.job.bytes_total,
            tensor_done: self.job.tensor_done,
            tensor_total: self.job.tensor_total,
            current_tensor: self.job.current_tensor.clone(),
            bytes_per_sec: rate,
            eta_ms: eta_ms(rate, self.job.bytes_done, self.job.bytes_total, phase),
        }
    }

    fn push(&mut self, force: bool) {
        let now = self.now_ms();
        let tensor_done = self.job.tensor_done;
        if !self.throttle.should_emit(now, tensor_done, force) {
            return;
        }
        let dto = self.progress_dto();
        self.slot.update(self.job.clone());
        self.events.emit_progress(dto);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn throttle_emits_on_interval_or_batch() {
        let mut throttle = Throttle::default();
        assert!(!throttle.should_emit(0, 0, false));
        assert!(throttle.should_emit(PROGRESS_MIN_INTERVAL_MS, 1, false));
        assert!(!throttle.should_emit(PROGRESS_MIN_INTERVAL_MS + 10, 2, false));
        assert!(throttle.should_emit(
            PROGRESS_MIN_INTERVAL_MS + 20,
            1 + PROGRESS_TENSOR_BATCH,
            false
        ));
        assert!(throttle.should_emit(PROGRESS_MIN_INTERVAL_MS + 30, 2, true));
    }

    #[test]
    fn rate_needs_span_and_growth() {
        assert_eq!(rate_per_sec(&[], 5000), None);
        assert_eq!(rate_per_sec(&[(0, 0), (500, 1000)], 500), None);
        assert_eq!(rate_per_sec(&[(0, 0), (1000, 0)], 1000), None);
        assert_eq!(rate_per_sec(&[(0, 0), (1000, 1000)], 1000), Some(1000));
        assert_eq!(rate_per_sec(&[(0, 0), (2000, 2000)], 2000), Some(1000));
    }

    #[test]
    fn rate_uses_only_recent_window() {
        assert_eq!(
            rate_per_sec(&[(0, 0), (1000, 5000), (4000, 7000), (5000, 8000)], 5000),
            Some(1000)
        );
    }

    #[test]
    fn eta_only_in_byte_phases() {
        assert_eq!(
            eta_ms(Some(1000), 0, 2000, ModelConvertPhaseDto::Preparing),
            None
        );
        assert_eq!(
            eta_ms(Some(1000), 0, 2000, ModelConvertPhaseDto::Finalizing),
            None
        );
        assert_eq!(eta_ms(None, 0, 2000, ModelConvertPhaseDto::Writing), None);
        assert_eq!(
            eta_ms(Some(1000), 1000, 2000, ModelConvertPhaseDto::Reading),
            Some(1000)
        );
        assert_eq!(
            eta_ms(Some(0), 1000, 2000, ModelConvertPhaseDto::Writing),
            None
        );
    }

    #[test]
    fn slot_rejects_second_active_job() {
        let slot = JobSlot::new();
        let mut job = idle_job("a".into());
        job.state = ModelConvertStateDto::Running;
        slot.occupy(job, CancelFlag::new()).unwrap();
        let other = idle_job("b".into());
        assert_eq!(
            slot.occupy(other, CancelFlag::new()).unwrap_err().code(),
            assistant_protocol::ModelConvertErrorCodeDto::Busy
        );
    }

    #[test]
    fn slot_allows_new_job_after_terminal() {
        let slot = JobSlot::new();
        let mut job = idle_job("a".into());
        job.state = ModelConvertStateDto::Running;
        slot.occupy(job, CancelFlag::new()).unwrap();
        let mut done = idle_job("a".into());
        done.state = ModelConvertStateDto::Succeeded;
        slot.complete(done);
        assert!(slot.occupy(idle_job("b".into()), CancelFlag::new()).is_ok());
    }

    #[test]
    fn cancel_flag_is_shared() {
        let flag = CancelFlag::new();
        let clone = flag.clone();
        assert!(clone.check().is_ok());
        flag.cancel();
        assert_eq!(
            clone.check().unwrap_err().code(),
            assistant_protocol::ModelConvertErrorCodeDto::Cancelled
        );
    }
}
