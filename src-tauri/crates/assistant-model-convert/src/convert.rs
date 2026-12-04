// 参考: I95-model-convert-spec.md §3.3 / §5.1 / §5.2 / §6.4 — 方向矩阵、准入判定与管线编排
//
// 矩阵是 §3.3 的唯一真源：前端渲染的可选方向与后端 `start` 的准入用同一张表。
// 管线只调度 reader / writer，不解析字节布局（`read/*` 与 `write/*` 互不引用）。

use std::fs;
use std::path::{Path, PathBuf};

use assistant_protocol::{
    ModelConvertCapabilitiesDto, ModelConvertDirectionDto, ModelConvertDirectionStatusDto,
    ModelConvertJobDto, ModelConvertPhaseDto, ModelConvertRequestDto, ModelConvertStateDto,
    ModelSourceKindDto, ModelTargetKindDto,
};

use crate::error::ConvertError;
use crate::inspect::MAX_TENSOR_LIMIT;
use crate::job::JobReporter;
use crate::kind;
use crate::meta;
use crate::read::{self, SourceInfo, TensorMeta};
use crate::tensor::{self, Dtype};
use crate::write::{self, TargetTensor};

/// 目录目标默认分片阈值（§4.3，5 GiB）。
pub const SHARD_BYTES_DEFAULT: u64 = 5 * 1024 * 1024 * 1024;

/// 架构白名单（§6.7）。白名单外一律 `UnsupportedArchitecture`，不做架构猜测。
pub const ARCHITECTURES: &[&str] = &[
    "llama",
    "qwen2",
    "qwen3",
    "mistral",
    "gemma3",
    "phi3",
    "deepseek2",
];

const CONFIG_JSON: &str = "config.json";
const TOKENIZER_JSON: &str = "tokenizer.json";
const CHAT_TEMPLATE: &str = "chat_template.jinja";

type MatrixRow = (
    ModelSourceKindDto,
    ModelTargetKindDto,
    ModelConvertDirectionStatusDto,
    &'static [&'static str],
    Option<&'static str>,
);

/// §3.3 矩阵的逐格展开（4 源 × 3 目标 = 12 行）。
const MATRIX: &[MatrixRow] = &[
    (
        ModelSourceKindDto::Safetensors,
        ModelTargetKindDto::Safetensors,
        ModelConvertDirectionStatusDto::Supported,
        &[],
        None,
    ),
    (
        ModelSourceKindDto::Safetensors,
        ModelTargetKindDto::Gguf,
        ModelConvertDirectionStatusDto::Conditional,
        &[CONFIG_JSON, TOKENIZER_JSON],
        None,
    ),
    (
        ModelSourceKindDto::Safetensors,
        ModelTargetKindDto::HfDir,
        ModelConvertDirectionStatusDto::Conditional,
        &[CONFIG_JSON, TOKENIZER_JSON],
        None,
    ),
    (
        ModelSourceKindDto::TorchBin,
        ModelTargetKindDto::Safetensors,
        ModelConvertDirectionStatusDto::Supported,
        &[],
        None,
    ),
    (
        ModelSourceKindDto::TorchBin,
        ModelTargetKindDto::Gguf,
        ModelConvertDirectionStatusDto::Conditional,
        &[CONFIG_JSON, TOKENIZER_JSON],
        None,
    ),
    (
        ModelSourceKindDto::TorchBin,
        ModelTargetKindDto::HfDir,
        ModelConvertDirectionStatusDto::Conditional,
        &[CONFIG_JSON, TOKENIZER_JSON],
        None,
    ),
    (
        ModelSourceKindDto::Gguf,
        ModelTargetKindDto::Safetensors,
        ModelConvertDirectionStatusDto::Supported,
        &[],
        None,
    ),
    (
        ModelSourceKindDto::Gguf,
        ModelTargetKindDto::Gguf,
        ModelConvertDirectionStatusDto::Supported,
        &[],
        None,
    ),
    (
        ModelSourceKindDto::Gguf,
        ModelTargetKindDto::HfDir,
        ModelConvertDirectionStatusDto::Supported,
        &[],
        None,
    ),
    (
        ModelSourceKindDto::HfDir,
        ModelTargetKindDto::Safetensors,
        ModelConvertDirectionStatusDto::Supported,
        &[],
        None,
    ),
    (
        ModelSourceKindDto::HfDir,
        ModelTargetKindDto::Gguf,
        ModelConvertDirectionStatusDto::Conditional,
        &[CONFIG_JSON, TOKENIZER_JSON],
        None,
    ),
    (
        ModelSourceKindDto::HfDir,
        ModelTargetKindDto::HfDir,
        ModelConvertDirectionStatusDto::Supported,
        &[],
        None,
    ),
];

/// 已接入管线的方向（§9 `P4`：矩阵全部可执行方向均已落地）。
const IMPLEMENTED: &[(ModelSourceKindDto, ModelTargetKindDto)] = &[
    (
        ModelSourceKindDto::Safetensors,
        ModelTargetKindDto::Safetensors,
    ),
    (ModelSourceKindDto::Safetensors, ModelTargetKindDto::Gguf),
    (ModelSourceKindDto::Safetensors, ModelTargetKindDto::HfDir),
    (
        ModelSourceKindDto::TorchBin,
        ModelTargetKindDto::Safetensors,
    ),
    (ModelSourceKindDto::TorchBin, ModelTargetKindDto::Gguf),
    (ModelSourceKindDto::TorchBin, ModelTargetKindDto::HfDir),
    (ModelSourceKindDto::Gguf, ModelTargetKindDto::Safetensors),
    (ModelSourceKindDto::Gguf, ModelTargetKindDto::Gguf),
    (ModelSourceKindDto::Gguf, ModelTargetKindDto::HfDir),
    (ModelSourceKindDto::HfDir, ModelTargetKindDto::Safetensors),
    (ModelSourceKindDto::HfDir, ModelTargetKindDto::Gguf),
    (ModelSourceKindDto::HfDir, ModelTargetKindDto::HfDir),
];

/// 方向矩阵 + 架构白名单 + 阈值（§5.1）。
pub fn capabilities() -> ModelConvertCapabilitiesDto {
    ModelConvertCapabilitiesDto {
        directions: MATRIX
            .iter()
            .map(
                |(source, target, status, requires, reason)| ModelConvertDirectionDto {
                    source: *source,
                    target: *target,
                    status: *status,
                    requires: requires.iter().map(|item| item.to_string()).collect(),
                    reason: reason.map(str::to_string),
                },
            )
            .collect(),
        architectures: ARCHITECTURES.iter().map(|item| item.to_string()).collect(),
        max_tensors: MAX_TENSOR_LIMIT,
        shard_bytes_default: SHARD_BYTES_DEFAULT,
    }
}

fn matrix_row(
    source: ModelSourceKindDto,
    target: ModelTargetKindDto,
) -> Option<&'static MatrixRow> {
    MATRIX
        .iter()
        .find(|(row_source, row_target, ..)| *row_source == source && *row_target == target)
}

fn is_implemented(source: ModelSourceKindDto, target: ModelTargetKindDto) -> bool {
    IMPLEMENTED
        .iter()
        .any(|(done_source, done_target)| *done_source == source && *done_target == target)
}

fn source_label(kind: ModelSourceKindDto) -> &'static str {
    match kind {
        ModelSourceKindDto::Safetensors => "safetensors",
        ModelSourceKindDto::TorchBin => "torch_bin",
        ModelSourceKindDto::Gguf => "gguf",
        ModelSourceKindDto::HfDir => "hf_dir",
    }
}

fn target_label(kind: ModelTargetKindDto) -> &'static str {
    match kind {
        ModelTargetKindDto::Safetensors => "safetensors",
        ModelTargetKindDto::Gguf => "gguf",
        ModelTargetKindDto::HfDir => "hf_dir",
    }
}

/// `start` 的准入判定（§5.2 / §9 `P1`）：路径必填 → 源格式可识别 → 方向在矩阵内
/// 且状态可执行 → 该方向已接入管线。空间、输出覆盖、作业槽留给 B4 管线。
pub fn validate_start(request: &ModelConvertRequestDto) -> Result<(), ConvertError> {
    if request.input_path.trim().is_empty() {
        return Err(ConvertError::InvalidInput("inputPath 为空".to_string()));
    }
    if request.options.output_path.trim().is_empty() {
        return Err(ConvertError::InvalidInput("outputPath 为空".to_string()));
    }

    let source = kind::detect(Path::new(&request.input_path))?;
    let target = request.options.target_kind;

    let row = matrix_row(source, target).ok_or_else(|| {
        ConvertError::UnsupportedDirection(
            source_label(source).to_string(),
            target_label(target).to_string(),
        )
    })?;
    if !matches!(
        row.2,
        ModelConvertDirectionStatusDto::Supported | ModelConvertDirectionStatusDto::Conditional
    ) {
        return Err(ConvertError::UnsupportedDirection(
            source_label(source).to_string(),
            target_label(target).to_string(),
        ));
    }
    if !is_implemented(source, target) {
        return Err(ConvertError::UnsupportedDirection(
            source_label(source).to_string(),
            target_label(target).to_string(),
        ));
    }
    Ok(())
}

/// 已规划的转换作业：`prepare` 只读源并算布局，`execute` 才落盘（§6.4）。
#[derive(Debug)]
pub struct ConvertJob {
    pub job_id: String,
    pub source: SourceInfo,
    pub target: ModelTargetKindDto,
    pub output: PathBuf,
    pub part: PathBuf,
    pub plan: Plan,
}

/// 目标布局：每项是「源张量定位 + 目标张量声明」，名字与形状直通（A12）。
#[derive(Debug)]
pub enum Plan {
    Safetensors {
        tensors: Vec<(TensorMeta, TargetTensor)>,
    },
    Gguf {
        kv: Vec<(String, crate::read::GgufValue)>,
        alignment: u64,
        tensors: Vec<(TensorMeta, TargetTensor)>,
    },
    /// 目录目标：分片分组在第一遍布局时算定，`assets` 是伴随文件来源（拷贝或合成）。
    HfDir {
        tensors: Vec<(TensorMeta, TargetTensor)>,
        shards: Vec<Vec<TargetTensor>>,
        assets: write::hf_dir::Assets,
    },
}

impl ConvertJob {
    pub fn running_dto(&self, started_at_ms: i64) -> ModelConvertJobDto {
        let (tensor_total, bytes_total) = match &self.plan {
            Plan::Safetensors { tensors }
            | Plan::Gguf { tensors, .. }
            | Plan::HfDir { tensors, .. } => (
                tensors.len() as u32,
                tensors.iter().map(|(meta, _)| meta.len).sum::<u64>(),
            ),
        };
        ModelConvertJobDto {
            job_id: self.job_id.clone(),
            state: ModelConvertStateDto::Running,
            phase: Some(ModelConvertPhaseDto::Preparing),
            bytes_done: 0,
            bytes_total,
            tensor_done: 0,
            tensor_total,
            current_tensor: None,
            source_kind: Some(self.source.kind),
            target_kind: Some(self.target),
            output_path: Some(self.output.display().to_string()),
            error: None,
            started_at_ms: Some(started_at_ms),
            finished_at_ms: None,
        }
    }
}

/// 路径规范化：不存在的输出用「父目录规范化 + 文件名」比较（§4.4）。
fn normalized(path: &Path) -> PathBuf {
    if let Ok(canon) = fs::canonicalize(path) {
        return canon;
    }
    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    match (fs::canonicalize(parent), path.file_name()) {
        (Ok(parent), Some(name)) => parent.join(name),
        _ => path.to_path_buf(),
    }
}

fn source_dir(source: &SourceInfo) -> PathBuf {
    match source.kind {
        ModelSourceKindDto::HfDir => source.root.clone(),
        _ => source
            .root
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_else(|| PathBuf::from(".")),
    }
}

/// 输出预检（§4.4）：输出等于输入（或等于输入目录）/ 已存在且未允许覆盖都拒绝。
fn preflight(source: &SourceInfo, output: &Path, overwrite: bool) -> Result<(), ConvertError> {
    let output_norm = normalized(output);
    if normalized(&source.root) == output_norm {
        return Err(ConvertError::InvalidInput(
            "输出路径与输入路径相同".to_string(),
        ));
    }
    if output.exists() && !overwrite {
        return Err(ConvertError::OutputExists(output.display().to_string()));
    }
    Ok(())
}

/// 逐张量规划目标 dtype 与字节数（§4.2）。量化源 v1 不做反量化（§6.2）。
fn plan_tensors(
    source: &SourceInfo,
    requested_dtype: Option<&str>,
    target: ModelTargetKindDto,
) -> Result<Vec<(TensorMeta, TargetTensor)>, ConvertError> {
    if source.is_quantized {
        return Err(ConvertError::UnsupportedFormat(format!(
            "源含量化张量（{}），v1 不做反量化",
            source.quant_scheme.as_deref().unwrap_or("未知")
        )));
    }
    let mut out = Vec::with_capacity(source.tensors.len());
    for meta in &source.tensors {
        let dtype = tensor::resolve_target_dtype(meta.dtype, requested_dtype)?;
        if target == ModelTargetKindDto::Gguf && dtype.ggml_type().is_none() {
            return Err(ConvertError::UnsupportedFormat(format!(
                "dtype {} 没有 GGML 类型号，不能写入 GGUF",
                dtype.as_str()
            )));
        }
        let target_tensor = TargetTensor::new(meta.name.clone(), dtype, meta.shape.clone())?;
        out.push((meta.clone(), target_tensor));
    }
    Ok(out)
}

/// 复用源 GGUF 的 KV 时同步改写 `general.file_type`，避免重编码后元数据与实际 dtype 不符。
fn with_file_type(
    mut kv: Vec<(String, crate::read::GgufValue)>,
    all_f32: bool,
) -> Vec<(String, crate::read::GgufValue)> {
    let value = crate::read::GgufValue::U32(if all_f32 {
        meta::config::FILE_TYPE_ALL_F32
    } else {
        meta::config::FILE_TYPE_MOSTLY_F16
    });
    match kv
        .iter_mut()
        .find(|(key, _)| key.as_str() == "general.file_type")
    {
        Some(entry) => entry.1 = value,
        None => kv.push(("general.file_type".to_string(), value)),
    }
    kv
}

/// GGUF → `hf_dir` 的伴随文件合成（`TBR1`）：`config.json` + `tokenizer.json`，
/// chat template 仅当源 GGUF 携带 `tokenizer.ggml.chat_template` 时落盘。
fn synth_assets(
    kv: &[(String, crate::read::GgufValue)],
) -> Result<Vec<(String, Vec<u8>)>, ConvertError> {
    let config = meta::config::hf_config(kv)?;
    let tokenizer = meta::tokenizer::hf_tokenizer(kv)?;
    let mut files = vec![
        (CONFIG_JSON.to_string(), json_bytes(&config, CONFIG_JSON)?),
        (
            TOKENIZER_JSON.to_string(),
            json_bytes(&tokenizer, TOKENIZER_JSON)?,
        ),
    ];
    if let Some(template) = meta::tokenizer::chat_template_from_kv(kv) {
        files.push((CHAT_TEMPLATE.to_string(), template.into_bytes()));
    }
    Ok(files)
}

fn json_bytes(value: &serde_json::Value, name: &str) -> Result<Vec<u8>, ConvertError> {
    serde_json::to_vec_pretty(value)
        .map_err(|err| ConvertError::Io(format!("序列化 {name} 失败：{err}")))
}

/// 启动前准备：方向准入 → 打开源 → 预检 → 规划布局 → 清理残留 `.part`。
pub fn prepare(
    request: &ModelConvertRequestDto,
    job_id: String,
) -> Result<ConvertJob, ConvertError> {
    validate_start(request)?;
    let source = read::open(Path::new(&request.input_path))?;
    let target = request.options.target_kind;
    let output = PathBuf::from(request.options.output_path.trim());
    preflight(&source, &output, request.options.overwrite)?;

    let tensors = plan_tensors(&source, request.options.dtype.as_deref(), target)?;
    let all_f32 = tensors.iter().all(|(_, target)| target.dtype == Dtype::F32);
    let plan = match target {
        ModelTargetKindDto::Safetensors => Plan::Safetensors { tensors },
        ModelTargetKindDto::Gguf => match &source.gguf {
            Some(gguf) => Plan::Gguf {
                kv: with_file_type(gguf.kv.clone(), all_f32),
                alignment: gguf.alignment,
                tensors,
            },
            None => {
                let config = source.hf_config.as_ref().ok_or_else(|| {
                    ConvertError::MissingConfig(format!(
                        "{} 同目录缺少 config.json",
                        source_dir(&source).display()
                    ))
                })?;
                let tokenizer = source.tokenizer.as_ref().ok_or_else(|| {
                    ConvertError::MissingTokenizer(format!(
                        "{} 同目录缺少 tokenizer.json",
                        source_dir(&source).display()
                    ))
                })?;
                let mut kv = meta::config::gguf_kv(config, source.name.as_deref(), all_f32)?;
                let chat_template = meta::tokenizer::read_chat_template(&source_dir(&source));
                kv.extend(meta::tokenizer::gguf_kv(
                    tokenizer,
                    chat_template.as_deref(),
                )?);
                Plan::Gguf {
                    kv,
                    alignment: write::gguf::DEFAULT_ALIGNMENT,
                    tensors,
                }
            }
        },
        ModelTargetKindDto::HfDir => {
            let targets: Vec<TargetTensor> =
                tensors.iter().map(|(_, target)| target.clone()).collect();
            let shards = write::hf_dir::plan_shards(&targets, SHARD_BYTES_DEFAULT);
            let assets = match &source.gguf {
                Some(gguf) => write::hf_dir::Assets::Generate(synth_assets(&gguf.kv)?),
                None => {
                    let dir = source_dir(&source);
                    if !dir.join(CONFIG_JSON).is_file() {
                        return Err(ConvertError::MissingConfig(format!(
                            "{} 同目录缺少 config.json",
                            dir.display()
                        )));
                    }
                    if source.kind != ModelSourceKindDto::HfDir && source.tokenizer.is_none() {
                        return Err(ConvertError::MissingTokenizer(format!(
                            "{} 同目录缺少 tokenizer.json",
                            dir.display()
                        )));
                    }
                    write::hf_dir::Assets::Copy(dir)
                }
            };
            Plan::HfDir {
                tensors,
                shards,
                assets,
            }
        }
    };

    let part = write::part_path(&output);
    write::remove_part(&part);
    Ok(ConvertJob {
        job_id,
        source,
        target,
        output,
        part,
        plan,
    })
}

trait ChunkSink {
    fn chunk(&mut self, bytes: &[u8]) -> Result<(), ConvertError>;
    fn end_tensor(&mut self) -> Result<(), ConvertError>;
    fn finish(&mut self) -> Result<(), ConvertError>;
}

struct SafetensorsSink(Option<write::safetensors::Writer>);

impl ChunkSink for SafetensorsSink {
    fn chunk(&mut self, bytes: &[u8]) -> Result<(), ConvertError> {
        self.0.as_mut().unwrap().write_chunk(bytes)
    }

    fn end_tensor(&mut self) -> Result<(), ConvertError> {
        self.0.as_mut().unwrap().advance()
    }

    fn finish(&mut self) -> Result<(), ConvertError> {
        self.0.take().unwrap().finish()
    }
}

struct GgufSink(Option<write::gguf::Writer>);

impl ChunkSink for GgufSink {
    fn chunk(&mut self, bytes: &[u8]) -> Result<(), ConvertError> {
        self.0.as_mut().unwrap().write_chunk(bytes)
    }

    fn end_tensor(&mut self) -> Result<(), ConvertError> {
        self.0.as_mut().unwrap().advance()
    }

    fn finish(&mut self) -> Result<(), ConvertError> {
        self.0.take().unwrap().finish()
    }
}

struct HfDirSink(Option<write::hf_dir::Writer>);

impl ChunkSink for HfDirSink {
    fn chunk(&mut self, bytes: &[u8]) -> Result<(), ConvertError> {
        self.0.as_mut().unwrap().write_chunk(bytes)
    }

    fn end_tensor(&mut self) -> Result<(), ConvertError> {
        self.0.as_mut().unwrap().advance()
    }

    fn finish(&mut self) -> Result<(), ConvertError> {
        self.0.take().unwrap().finish()
    }
}

/// 逐张量搬运：读块 → 可选 dtype 重编码 → 写块；取消检查点落在张量与块边界（§6.6）。
fn stream_all(
    source: &SourceInfo,
    tensors: &[(TensorMeta, TargetTensor)],
    reporter: &mut JobReporter,
    sink: &mut dyn ChunkSink,
) -> Result<(), ConvertError> {
    let total = tensors.len();
    for (index, (meta, target)) in tensors.iter().enumerate() {
        reporter.check_cancel()?;
        reporter.begin_tensor(&meta.name);
        let mut start = 0u64;
        while start < meta.len {
            reporter.check_cancel()?;
            let len = write::CHUNK_BYTES.min(meta.len - start);
            let raw = source.read_block(meta, start, len)?;
            let bytes = if target.dtype == meta.dtype {
                raw
            } else {
                tensor::convert_block(&raw, meta.dtype, target.dtype)?
            };
            sink.chunk(&bytes)?;
            start += len;
            reporter.add_bytes(len);
        }
        sink.end_tensor()?;
        reporter.tensor_done(index + 1 == total);
    }
    Ok(())
}

/// 执行：失败或取消一律删除 `.part`（§4.4），成功才原子改名。
pub fn execute(job: &ConvertJob, reporter: &mut JobReporter) -> Result<(), ConvertError> {
    let result = run_plan(job, reporter);
    if result.is_err() {
        write::remove_part(&job.part);
    }
    result
}

fn run_plan(job: &ConvertJob, reporter: &mut JobReporter) -> Result<(), ConvertError> {
    reporter.check_cancel()?;
    reporter.set_phase(ModelConvertPhaseDto::Writing);
    match &job.plan {
        Plan::Safetensors { tensors } => {
            let targets: Vec<TargetTensor> =
                tensors.iter().map(|(_, target)| target.clone()).collect();
            let writer = write::safetensors::create(&job.part, &targets, None)?;
            let mut sink = SafetensorsSink(Some(writer));
            stream_all(&job.source, tensors, reporter, &mut sink)?;
            sink.finish()?;
        }
        Plan::Gguf {
            kv,
            alignment,
            tensors,
        } => {
            let targets: Vec<TargetTensor> =
                tensors.iter().map(|(_, target)| target.clone()).collect();
            let writer = write::gguf::create(&job.part, kv, *alignment, &targets)?;
            let mut sink = GgufSink(Some(writer));
            stream_all(&job.source, tensors, reporter, &mut sink)?;
            sink.finish()?;
        }
        Plan::HfDir {
            tensors,
            shards,
            assets,
        } => {
            let writer = write::hf_dir::create(&job.part, shards.clone(), assets.clone())?;
            let mut sink = HfDirSink(Some(writer));
            stream_all(&job.source, tensors, reporter, &mut sink)?;
            sink.finish()?;
        }
    }
    reporter.set_phase(ModelConvertPhaseDto::Finalizing);
    reporter.check_cancel()?;
    write::atomic_replace(&job.part, &job.output)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matrix_covers_all_combinations_once() {
        assert_eq!(MATRIX.len(), 12, "4 源 × 3 目标应为 12 行");
        for (index, (source, target, ..)) in MATRIX.iter().enumerate() {
            let duplicates = MATRIX[index + 1..]
                .iter()
                .filter(|(other_source, other_target, ..)| {
                    *other_source == *source && *other_target == *target
                })
                .count();
            assert_eq!(duplicates, 0, "{:?} → {:?} 重复登记", source, target);
        }
        assert_eq!(capabilities().directions.len(), 12);
    }

    #[test]
    fn gguf_to_hf_dir_is_supported_after_p4() {
        let row =
            matrix_row(ModelSourceKindDto::Gguf, ModelTargetKindDto::HfDir).expect("矩阵行恒在");
        assert_eq!(row.2, ModelConvertDirectionStatusDto::Supported);
        assert!(row.3.is_empty(), "P4 落地后不再需要伴随文件前置条件");
        assert!(row.4.is_none(), "可执行方向不带 reason");
    }

    #[test]
    fn implemented_covers_every_executable_row() {
        let executable: Vec<(ModelSourceKindDto, ModelTargetKindDto)> = MATRIX
            .iter()
            .filter(|(_, _, status, ..)| {
                matches!(
                    *status,
                    ModelConvertDirectionStatusDto::Supported
                        | ModelConvertDirectionStatusDto::Conditional
                )
            })
            .map(|(source, target, ..)| (*source, *target))
            .collect();
        assert_eq!(
            IMPLEMENTED.len(),
            executable.len(),
            "矩阵中除 Pending 外的方向都必须接入管线"
        );
        for (source, target) in &executable {
            assert!(
                is_implemented(*source, *target),
                "{source:?} → {target:?} 在矩阵中可执行，但未接入管线"
            );
        }
    }

    #[test]
    fn every_matrix_row_is_executable() {
        let non_executable: Vec<_> = MATRIX
            .iter()
            .filter(|(_, _, status, ..)| {
                !matches!(
                    *status,
                    ModelConvertDirectionStatusDto::Supported
                        | ModelConvertDirectionStatusDto::Conditional
                )
            })
            .map(|(source, target, ..)| (*source, *target))
            .collect();
        assert!(
            non_executable.is_empty(),
            "P4 收尾后矩阵不应再有 Pending 行"
        );
    }

    #[test]
    fn unimplemented_directions_still_rejected() {
        let request = ModelConvertRequestDto {
            input_path: "Z:/definitely/not/here.safetensors".to_string(),
            options: assistant_protocol::ModelConvertOptionsDto {
                target_kind: ModelTargetKindDto::HfDir,
                output_path: "out".to_string(),
                dtype: None,
                overwrite: false,
            },
        };
        assert_eq!(
            validate_start(&request).unwrap_err().code(),
            assistant_protocol::ModelConvertErrorCodeDto::NotFound,
            "源不可读时先报 NotFound，而非方向不支持"
        );
    }

    #[test]
    fn missing_input_is_not_found() {
        let request = ModelConvertRequestDto {
            input_path: "Z:/definitely/not/here.safetensors".to_string(),
            options: assistant_protocol::ModelConvertOptionsDto {
                target_kind: ModelTargetKindDto::Safetensors,
                output_path: "out".to_string(),
                dtype: None,
                overwrite: false,
            },
        };
        assert_eq!(
            validate_start(&request).unwrap_err().code(),
            assistant_protocol::ModelConvertErrorCodeDto::NotFound
        );
    }

    #[test]
    fn empty_paths_are_invalid_input() {
        let request = ModelConvertRequestDto {
            input_path: "  ".to_string(),
            options: assistant_protocol::ModelConvertOptionsDto {
                target_kind: ModelTargetKindDto::Safetensors,
                output_path: "out".to_string(),
                dtype: None,
                overwrite: false,
            },
        };
        assert_eq!(
            validate_start(&request).unwrap_err().code(),
            assistant_protocol::ModelConvertErrorCodeDto::InvalidInput
        );
    }
}
