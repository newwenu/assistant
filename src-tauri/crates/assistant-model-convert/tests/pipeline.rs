// 参考: I95-model-convert-spec.md §6.3 / §6.4 / §6.6 / §4.4 — 管线往返、精度、负向与作业用例
//
// 覆盖验收 `A12`–`A16`、`A18`。fixture 全部在用例内按格式规范动态生成（不提交二进制）。

use std::fs::{self, File};
use std::io::Write;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use assistant_model_convert::convert::{execute, prepare, ConvertJob};
use assistant_model_convert::job::{CancelFlag, JobEvents, JobReporter, JobSlot, Throttle};
use assistant_model_convert::read;
use assistant_model_convert::tensor::{bf16_to_f32, f16_to_f32, f32_to_bf16, f32_to_f16};
use assistant_model_convert::write::{self, TargetTensor};
use assistant_model_convert::{ConvertError, Dtype, GgufValue, SourceInfo};
use assistant_protocol::{
    ModelConvertErrorCodeDto, ModelConvertJobDto, ModelConvertOptionsDto, ModelConvertProgressDto,
    ModelConvertRequestDto, ModelSourceKindDto, ModelTargetKindDto,
};

// ---------- fixture builders ----------

/// safetensors（§6.2）：8 字节小端头长 + JSON 头 + 数据区；字节内容由调用方给定。
fn safetensors_bytes(entries: &[(String, String, Vec<u64>, Vec<u8>)]) -> Vec<u8> {
    let mut map = serde_json::Map::new();
    let mut offset = 0u64;
    let mut data = Vec::new();
    for (name, dtype, shape, bytes) in entries {
        map.insert(
            name.clone(),
            serde_json::json!({
                "dtype": dtype,
                "shape": shape,
                "data_offsets": [offset, offset + bytes.len() as u64],
            }),
        );
        offset += bytes.len() as u64;
        data.extend_from_slice(bytes);
    }
    let header = serde_json::to_string(&map).unwrap();
    let mut out = Vec::new();
    out.extend_from_slice(&(header.len() as u64).to_le_bytes());
    out.extend_from_slice(header.as_bytes());
    out.extend_from_slice(&data);
    out
}

/// 多张量大文件（A15 用）：逐张量流式落盘，避免在内存里堆整份字节。
fn write_many_tensors(path: &Path, count: usize, tensor_len: u64) {
    let mut map = serde_json::Map::new();
    let mut offset = 0u64;
    for index in 0..count {
        map.insert(
            format!("t{index}"),
            serde_json::json!({
                "dtype": "F32",
                "shape": [tensor_len / 4],
                "data_offsets": [offset, offset + tensor_len],
            }),
        );
        offset += tensor_len;
    }
    let header = serde_json::to_string(&map).unwrap();
    let mut file = File::create(path).unwrap();
    file.write_all(&(header.len() as u64).to_le_bytes())
        .unwrap();
    file.write_all(header.as_bytes()).unwrap();
    let chunk = vec![0u8; 1024 * 1024];
    let mut remaining = offset;
    while remaining > 0 {
        let len = remaining.min(chunk.len() as u64) as usize;
        file.write_all(&chunk[..len]).unwrap();
        remaining -= len as u64;
    }
}

fn f32_bytes(values: &[f32]) -> Vec<u8> {
    values
        .iter()
        .flat_map(|value| value.to_le_bytes())
        .collect()
}

/// 与 safetensors 同目录的 `config.json` / `tokenizer.json`（GGUF 目标必需，§6.7）。
fn write_siblings(dir: &Path) {
    fs::write(
        dir.join("config.json"),
        r#"{"model_type":"llama","architectures":["LlamaForCausalLM"],"hidden_size":8,
            "num_attention_heads":2,"num_key_value_heads":1,"num_hidden_layers":1,
            "intermediate_size":16,"max_position_embeddings":128,"rms_norm_eps":1e-5,
            "rope_theta":10000.0,"_name_or_path":"tiny"}"#,
    )
    .unwrap();
    fs::write(
        dir.join("tokenizer.json"),
        r#"{"model":{"type":"Unigram","vocab":{"<s>":0,"</s>":1,"hello":2}}}"#,
    )
    .unwrap();
}

fn request(
    input: &Path,
    target: ModelTargetKindDto,
    output: &Path,
    dtype: Option<&str>,
    overwrite: bool,
) -> ModelConvertRequestDto {
    ModelConvertRequestDto {
        input_path: input.display().to_string(),
        options: ModelConvertOptionsDto {
            target_kind: target,
            output_path: output.display().to_string(),
            dtype: dtype.map(str::to_string),
            overwrite,
        },
    }
}

fn tempdir() -> tempfile::TempDir {
    tempfile::tempdir().unwrap()
}

// ---------- 事件记录与执行辅助 ----------

#[derive(Default)]
struct Recorder {
    progress: Mutex<Vec<ModelConvertProgressDto>>,
}

impl Recorder {
    fn progress_len(&self) -> usize {
        self.progress.lock().unwrap().len()
    }

    fn progress_events(&self) -> Vec<ModelConvertProgressDto> {
        self.progress.lock().unwrap().clone()
    }
}

impl JobEvents for Recorder {
    fn emit_progress(&self, dto: ModelConvertProgressDto) {
        self.progress.lock().unwrap().push(dto);
    }

    fn emit_state(&self, _dto: ModelConvertJobDto) {}
}

fn reporter(job: &ConvertJob, recorder: Arc<Recorder>, cancel: CancelFlag) -> JobReporter {
    JobReporter::new(
        recorder,
        Arc::new(JobSlot::new()),
        cancel,
        job.running_dto(0),
    )
}

fn run_job(job: &ConvertJob, recorder: Arc<Recorder>) -> Result<(), ConvertError> {
    let mut reporter = reporter(job, recorder, CancelFlag::new());
    execute(job, &mut reporter)
}

fn tensor_of<'a>(source: &'a SourceInfo, name: &str) -> &'a assistant_model_convert::TensorMeta {
    source
        .tensors
        .iter()
        .find(|meta| meta.name == name)
        .unwrap_or_else(|| panic!("缺少张量 {name}"))
}

/// 逐张量比对：名字、形状、dtype、字节（A12 的判据）。
fn assert_same_tensors(expected: &SourceInfo, actual: &SourceInfo) {
    assert_eq!(actual.tensors.len(), expected.tensors.len());
    for expected_meta in &expected.tensors {
        let actual_meta = tensor_of(actual, &expected_meta.name);
        assert_eq!(
            actual_meta.dtype, expected_meta.dtype,
            "{} dtype",
            expected_meta.name
        );
        assert_eq!(
            actual_meta.shape, expected_meta.shape,
            "{} 形状",
            expected_meta.name
        );
        assert_eq!(
            actual_meta.len, expected_meta.len,
            "{} 字节数",
            expected_meta.name
        );
        let expected_bytes = expected.read_tensor(expected_meta).unwrap();
        let actual_bytes = actual.read_tensor(actual_meta).unwrap();
        assert_eq!(
            actual_bytes, expected_bytes,
            "张量 {} 的字节在往返后不相等",
            expected_meta.name
        );
    }
}

/// 相邻 f16 的间距（用于 1 ULP 判据）。
fn f16_ulp(value: f32) -> f32 {
    let bits = f32_to_f16(value);
    (f16_to_f32(bits.wrapping_add(1)) - f16_to_f32(bits)).abs()
}

/// 相邻 bf16 的间距。
fn bf16_ulp(value: f32) -> f32 {
    let bits = f32_to_bf16(value);
    (bf16_to_f32(bits.wrapping_add(1)) - bf16_to_f32(bits)).abs()
}

// ---------- A12：safetensors ↔ GGUF 往返无损 ----------

#[test]
fn safetensors_gguf_roundtrip_is_lossless() {
    let dir = tempdir();
    let src = dir.path().join("model.safetensors");
    let entries = vec![
        (
            "w".to_string(),
            "F32".to_string(),
            vec![2, 2],
            f32_bytes(&[1.0, -2.5, 3.25, 0.0]),
        ),
        (
            "b".to_string(),
            "F32".to_string(),
            vec![3],
            f32_bytes(&[0.5, -0.75, 1024.0]),
        ),
    ];
    fs::write(&src, safetensors_bytes(&entries)).unwrap();
    write_siblings(dir.path());

    let gguf = dir.path().join("out.gguf");
    let job = prepare(
        &request(&src, ModelTargetKindDto::Gguf, &gguf, None, false),
        "a12-forward".to_string(),
    )
    .unwrap();
    run_job(&job, Arc::new(Recorder::default())).unwrap();

    let original = read::open(&src).unwrap();
    let forward = read::open(&gguf).unwrap();
    assert_eq!(forward.kind, ModelSourceKindDto::Gguf);
    assert_eq!(forward.tensor_bytes, original.tensor_bytes);
    assert_same_tensors(&original, &forward);

    let back = dir.path().join("back.safetensors");
    let job = prepare(
        &request(&gguf, ModelTargetKindDto::Safetensors, &back, None, false),
        "a12-back".to_string(),
    )
    .unwrap();
    run_job(&job, Arc::new(Recorder::default())).unwrap();

    let round = read::open(&back).unwrap();
    assert_eq!(round.kind, ModelSourceKindDto::Safetensors);
    assert_same_tensors(&original, &round);
}

// ---------- A13：F16 / BF16 重编码为 RNE，误差 ≤ 1 ULP ----------

#[test]
fn f16_and_bf16_reencoding_is_rne_within_one_ulp() {
    let f16_half = 2f32.powi(-11);
    assert_eq!(
        f32_to_f16(1.0 + f16_half),
        0x3C00,
        "F16 中点应舍入到偶数尾数"
    );
    assert_eq!(
        f32_to_f16(1.0 + 3.0 * f16_half),
        0x3C02,
        "F16 中点应进位到偶数尾数"
    );

    let bf16_half = 2f32.powi(-8);
    assert_eq!(
        f32_to_bf16(1.0 + bf16_half),
        0x3F80,
        "BF16 中点应舍入到偶数尾数"
    );
    assert_eq!(
        f32_to_bf16(1.0 + 3.0 * bf16_half),
        0x3F82,
        "BF16 中点应进位到偶数尾数"
    );

    for value in [
        1.0f32,
        -2.5,
        std::f32::consts::PI,
        0.0001,
        65504.0,
        -0.000001,
        1e-7,
    ] {
        let f16 = f16_to_f32(f32_to_f16(value));
        let f16_error = (f16 - value).abs();
        assert!(
            f16_error <= f16_ulp(value),
            "F16 {value} 的误差 {f16_error} 超过 1 ULP"
        );

        let bf16 = bf16_to_f32(f32_to_bf16(value));
        let bf16_error = (bf16 - value).abs();
        assert!(
            bf16_error <= bf16_ulp(value),
            "BF16 {value} 的误差 {bf16_error} 超过 1 ULP"
        );
    }
}

#[test]
fn pipeline_reencodes_f32_to_f16_and_bf16() {
    let dir = tempdir();
    let values = [1.0f32, -2.5, std::f32::consts::PI, 0.0];
    let src = dir.path().join("model.safetensors");
    fs::write(
        &src,
        safetensors_bytes(&[(
            "w".to_string(),
            "F32".to_string(),
            vec![4],
            f32_bytes(&values),
        )]),
    )
    .unwrap();
    write_siblings(dir.path());

    let f16_out = dir.path().join("f16.gguf");
    let job = prepare(
        &request(&src, ModelTargetKindDto::Gguf, &f16_out, Some("F16"), false),
        "a13-f16".to_string(),
    )
    .unwrap();
    run_job(&job, Arc::new(Recorder::default())).unwrap();

    let f16_source = read::open(&f16_out).unwrap();
    let f16_meta = tensor_of(&f16_source, "w");
    assert_eq!(f16_meta.dtype, Dtype::F16);
    let expected: Vec<u8> = values
        .iter()
        .flat_map(|value| f32_to_f16(*value).to_le_bytes())
        .collect();
    assert_eq!(f16_source.read_tensor(f16_meta).unwrap(), expected);

    let bf16_out = dir.path().join("bf16.gguf");
    let job = prepare(
        &request(
            &src,
            ModelTargetKindDto::Gguf,
            &bf16_out,
            Some("BF16"),
            false,
        ),
        "a13-bf16".to_string(),
    )
    .unwrap();
    run_job(&job, Arc::new(Recorder::default())).unwrap();

    let bf16_source = read::open(&bf16_out).unwrap();
    let bf16_meta = tensor_of(&bf16_source, "w");
    assert_eq!(bf16_meta.dtype, Dtype::BF16);
    let expected: Vec<u8> = values
        .iter()
        .flat_map(|value| f32_to_bf16(*value).to_le_bytes())
        .collect();
    assert_eq!(bf16_source.read_tensor(bf16_meta).unwrap(), expected);
}

// ---------- A14：损坏输入落到 CorruptFile / UnsupportedFormat，不 panic ----------

#[test]
fn truncated_safetensors_header_is_corrupt() {
    let dir = tempdir();
    let path = dir.path().join("truncated.safetensors");
    let mut bytes = Vec::new();
    bytes.extend_from_slice(&4096u64.to_le_bytes());
    bytes.extend_from_slice(b"{");
    fs::write(&path, bytes).unwrap();

    let err = read::open(&path).unwrap_err();
    assert_eq!(err.code(), ModelConvertErrorCodeDto::CorruptFile);
    assert!(matches!(err, ConvertError::CorruptFile(_)));
}

#[test]
fn gguf_tensor_beyond_file_end_is_corrupt() {
    let dir = tempdir();
    let path = dir.path().join("truncated.gguf");
    let mut bytes = Vec::new();
    bytes.extend_from_slice(b"GGUF");
    bytes.extend_from_slice(&3u32.to_le_bytes());
    bytes.extend_from_slice(&1u64.to_le_bytes());
    bytes.extend_from_slice(&0u64.to_le_bytes());
    bytes.extend_from_slice(&1u64.to_le_bytes());
    bytes.extend_from_slice(b"w");
    bytes.extend_from_slice(&2u32.to_le_bytes());
    bytes.extend_from_slice(&2u64.to_le_bytes());
    bytes.extend_from_slice(&2u64.to_le_bytes());
    bytes.extend_from_slice(&0u32.to_le_bytes());
    bytes.extend_from_slice(&0u64.to_le_bytes());
    while bytes.len() % 32 != 0 {
        bytes.push(0);
    }
    fs::write(&path, bytes).unwrap();

    let err = read::open(&path).unwrap_err();
    assert_eq!(err.code(), ModelConvertErrorCodeDto::CorruptFile);
    assert!(matches!(err, ConvertError::CorruptFile(_)));
}

#[test]
fn torch_bin_unknown_opcode_is_unsupported() {
    let dir = tempdir();
    let path = dir.path().join("bad.bin");
    let mut bytes = vec![0x80, 2, 0x0F];
    bytes.extend_from_slice(b"_rebuild_tensor_v2");
    fs::write(&path, bytes).unwrap();

    let err = read::open(&path).unwrap_err();
    assert_eq!(err.code(), ModelConvertErrorCodeDto::UnsupportedFormat);
    assert!(matches!(err, ConvertError::UnsupportedFormat(_)));
}

// ---------- A15：取消在 200 ms 内进入 cancelled 且不留 .part ----------

#[test]
fn cancel_before_io_returns_cancelled_without_part() {
    let dir = tempdir();
    let src = dir.path().join("model.safetensors");
    fs::write(
        &src,
        safetensors_bytes(&[(
            "w".to_string(),
            "F32".to_string(),
            vec![2],
            f32_bytes(&[1.0, 2.0]),
        )]),
    )
    .unwrap();
    write_siblings(dir.path());

    let out = dir.path().join("out.gguf");
    let job = prepare(
        &request(&src, ModelTargetKindDto::Gguf, &out, None, false),
        "a15-pre".to_string(),
    )
    .unwrap();
    fs::write(&job.part, b"stale").unwrap();

    let cancel = CancelFlag::new();
    cancel.cancel();
    let mut reporter = reporter(&job, Arc::new(Recorder::default()), cancel);

    let started = Instant::now();
    let result = execute(&job, &mut reporter);
    let elapsed = started.elapsed();

    assert_eq!(
        result.unwrap_err().code(),
        ModelConvertErrorCodeDto::Cancelled
    );
    assert!(
        elapsed < Duration::from_millis(200),
        "取消耗时 {elapsed:?} 超过 200 ms"
    );
    assert!(!job.part.exists(), "取消后不应残留 .part");
    assert!(!out.exists(), "取消后不应产出目标文件");
}

#[test]
fn cancel_mid_flight_stops_promptly_and_cleans_part() {
    let dir = tempdir();
    let src = dir.path().join("model.safetensors");
    write_many_tensors(&src, 128, 512 * 1024);
    write_siblings(dir.path());

    let out = dir.path().join("out.gguf");
    let job = prepare(
        &request(&src, ModelTargetKindDto::Gguf, &out, None, false),
        "a15-mid".to_string(),
    )
    .unwrap();
    let part = job.part.clone();
    let output = job.output.clone();

    let cancel = CancelFlag::new();
    let recorder = Arc::new(Recorder::default());
    let mut reporter = reporter(&job, recorder.clone(), cancel.clone());

    let worker = std::thread::spawn(move || execute(&job, &mut reporter));

    let deadline = Instant::now() + Duration::from_secs(5);
    while recorder.progress_len() == 0 && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(1));
    }

    let cancelled_at = Instant::now();
    cancel.cancel();
    let result = worker.join().unwrap();
    let latency = cancelled_at.elapsed();

    assert_eq!(
        result.unwrap_err().code(),
        ModelConvertErrorCodeDto::Cancelled
    );
    assert!(
        latency < Duration::from_millis(200),
        "取消响应 {latency:?} 超过 200 ms"
    );
    assert!(!part.exists(), "取消后不应残留 .part");
    assert!(!output.exists(), "取消后不应产出目标文件");
}

// ---------- A16：进度节流生效，末张量必发一次 ----------

#[test]
fn throttle_limits_emits_by_interval_or_batch() {
    let mut throttle = Throttle::default();
    let mut emitted = 0u32;
    for done in 1..=200u32 {
        if throttle.should_emit(u64::from(done), done, false) {
            emitted += 1;
        }
    }
    assert!(
        emitted <= 6,
        "1 ms 步长下 200 张量推送 {emitted} 次，节流未生效"
    );
    assert!(
        throttle.should_emit(201, 201, true),
        "末张量必须强制推送一次"
    );
}

#[test]
fn progress_is_throttled_and_last_tensor_always_emitted() {
    let dir = tempdir();
    let src = dir.path().join("model.safetensors");
    let mut entries = Vec::new();
    for index in 0..200usize {
        entries.push((
            format!("t{index}"),
            "F32".to_string(),
            vec![16],
            vec![0u8; 64],
        ));
    }
    fs::write(&src, safetensors_bytes(&entries)).unwrap();
    write_siblings(dir.path());

    let out = dir.path().join("out.gguf");
    let job = prepare(
        &request(&src, ModelTargetKindDto::Gguf, &out, None, false),
        "a16".to_string(),
    )
    .unwrap();

    let recorder = Arc::new(Recorder::default());
    run_job(&job, recorder.clone()).unwrap();

    let events = recorder.progress_events();
    assert!(!events.is_empty(), "至少要有一次进度推送");
    assert!(
        events.len() <= 8,
        "200 张量推送 {} 次，节流未生效",
        events.len()
    );

    let last = events.last().unwrap();
    assert_eq!(last.tensor_total, 200);
    assert_eq!(last.tensor_done, 200, "末张量必须推送一次");
    assert_eq!(last.bytes_done, last.bytes_total, "末次推送必须到 100%");
}

// ---------- A18：overwrite=false 时不覆盖已存在输出 ----------

#[test]
fn existing_output_without_overwrite_is_not_touched() {
    let dir = tempdir();
    let src = dir.path().join("model.safetensors");
    fs::write(
        &src,
        safetensors_bytes(&[(
            "w".to_string(),
            "F32".to_string(),
            vec![2],
            f32_bytes(&[1.0, 2.0]),
        )]),
    )
    .unwrap();

    let out = dir.path().join("out.safetensors");
    fs::write(&out, b"original").unwrap();

    let err = prepare(
        &request(&src, ModelTargetKindDto::Safetensors, &out, None, false),
        "a18-reject".to_string(),
    )
    .unwrap_err();
    assert_eq!(err.code(), ModelConvertErrorCodeDto::OutputExists);
    assert_eq!(fs::read(&out).unwrap(), b"original", "原文件不得被改动");
    assert!(!out.with_extension("safetensors.part").exists());

    let job = prepare(
        &request(&src, ModelTargetKindDto::Safetensors, &out, None, true),
        "a18-overwrite".to_string(),
    )
    .unwrap();
    run_job(&job, Arc::new(Recorder::default())).unwrap();

    let converted = read::open(&out).unwrap();
    assert_eq!(converted.kind, ModelSourceKindDto::Safetensors);
    assert_eq!(converted.tensors.len(), 1);
}

// ---------- B5 fixture：GGUF / torch_bin / HF 目录源 ----------

/// GGUF v3 最小样本：`general.alignment` + `general.architecture` 两条 KV、单张量 `w`。
fn gguf_bytes() -> Vec<u8> {
    fn push_str(out: &mut Vec<u8>, text: &str) {
        out.extend_from_slice(&(text.len() as u64).to_le_bytes());
        out.extend_from_slice(text.as_bytes());
    }

    let mut out = Vec::new();
    out.extend_from_slice(b"GGUF");
    out.extend_from_slice(&3u32.to_le_bytes());
    out.extend_from_slice(&1u64.to_le_bytes());
    out.extend_from_slice(&2u64.to_le_bytes());
    push_str(&mut out, "general.alignment");
    out.extend_from_slice(&4u32.to_le_bytes());
    out.extend_from_slice(&32u32.to_le_bytes());
    push_str(&mut out, "general.architecture");
    out.extend_from_slice(&8u32.to_le_bytes());
    push_str(&mut out, "llama");
    push_str(&mut out, "w");
    out.extend_from_slice(&2u32.to_le_bytes());
    out.extend_from_slice(&2u64.to_le_bytes());
    out.extend_from_slice(&2u64.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&0u64.to_le_bytes());
    while out.len() % 32 != 0 {
        out.push(0);
    }
    out.extend_from_slice(&[0u8; 16]);
    out
}

/// torch 旧式 `torch.save`（protocol 2 + `_rebuild_tensor_v2`）：单张量 `w`，FloatStorage × 4。
fn torch_bin_bytes() -> Vec<u8> {
    fn binunicode(out: &mut Vec<u8>, text: &str) {
        out.push(b'X');
        out.extend_from_slice(&(text.len() as u32).to_le_bytes());
        out.extend_from_slice(text.as_bytes());
    }
    fn global(out: &mut Vec<u8>, module: &str, name: &str) {
        out.push(b'c');
        out.extend_from_slice(module.as_bytes());
        out.push(b'\n');
        out.extend_from_slice(name.as_bytes());
        out.push(b'\n');
    }

    let mut out = Vec::new();
    out.extend_from_slice(&[0x80, 2]);
    out.push(b'}');
    out.push(b'q');
    out.push(0);
    out.push(b'(');
    binunicode(&mut out, "w");
    global(&mut out, "torch._utils", "_rebuild_tensor_v2");
    out.push(b'(');
    out.push(b'(');
    binunicode(&mut out, "storage");
    global(&mut out, "torch", "FloatStorage");
    binunicode(&mut out, "0");
    binunicode(&mut out, "cpu");
    out.push(b'J');
    out.extend_from_slice(&4i32.to_le_bytes());
    out.push(b't');
    out.push(b'Q');
    out.push(b'K');
    out.push(0);
    out.extend_from_slice(&[b'K', 2, b'K', 2, 0x86]);
    out.extend_from_slice(&[b'K', 2, b'K', 1, 0x86]);
    out.push(0x89);
    global(&mut out, "collections", "OrderedDict");
    out.push(b')');
    out.push(b'R');
    out.push(b't');
    out.push(b'R');
    out.push(b'u');
    out.push(b'.');
    out.extend_from_slice(&4i64.to_le_bytes());
    out.extend_from_slice(&[0u8; 16]);
    out
}

/// `index.json` 与目录内分片必须互相印证（`A19` 的判据）。
fn assert_index_matches_shards(dir: &Path, info: &SourceInfo) {
    let text = fs::read_to_string(dir.join("model.safetensors.index.json")).unwrap();
    let index: serde_json::Value = serde_json::from_str(&text).unwrap();
    let weight_map = index
        .get("weight_map")
        .and_then(|value| value.as_object())
        .expect("index.json 必须含 weight_map");
    assert_eq!(
        weight_map.len(),
        info.tensors.len(),
        "weight_map 必须登记全部张量"
    );

    let mut referenced = std::collections::BTreeSet::new();
    for tensor in &info.tensors {
        let file = weight_map
            .get(&tensor.name)
            .and_then(|value| value.as_str())
            .unwrap_or_else(|| panic!("weight_map 缺少张量 {}", tensor.name));
        let shard_path = dir.join(file);
        let shard = read::open(&shard_path).unwrap();
        assert!(
            shard.tensors.iter().any(|item| item.name == tensor.name),
            "{} 未登记在 {}",
            tensor.name,
            file
        );
        referenced.insert(file.to_string());
    }
    assert_eq!(
        referenced.len(),
        info.shard_count as usize,
        "weight_map 引用的分片数必须与目录内分片数一致"
    );

    let total_size = index
        .pointer("/metadata/total_size")
        .and_then(|value| value.as_u64())
        .expect("metadata.total_size 必须存在");
    assert_eq!(
        total_size, info.tensor_bytes,
        "total_size 必须等于数据区字节"
    );
}

// ---------- B5：目录目标端到端 ----------

#[test]
fn safetensors_to_hf_dir_writes_index_config_and_siblings() {
    let dir = tempdir();
    let src = dir.path().join("model.safetensors");
    fs::write(
        &src,
        safetensors_bytes(&[
            (
                "w".to_string(),
                "F32".to_string(),
                vec![2, 2],
                f32_bytes(&[1.0, -2.5, 3.25, 0.0]),
            ),
            (
                "b".to_string(),
                "F32".to_string(),
                vec![3],
                f32_bytes(&[0.5, -0.75, 1024.0]),
            ),
        ]),
    )
    .unwrap();
    write_siblings(dir.path());
    fs::write(dir.path().join("trainer_state.json"), b"{}").unwrap();

    let out = dir.path().join("out");
    let job = prepare(
        &request(&src, ModelTargetKindDto::HfDir, &out, None, false),
        "b5-hfdir".to_string(),
    )
    .unwrap();
    run_job(&job, Arc::new(Recorder::default())).unwrap();

    assert!(out.is_dir(), "目录目标必须产出目录");
    let info = read::open(&out).unwrap();
    assert_eq!(info.kind, ModelSourceKindDto::HfDir);
    assert_eq!(info.tensors.len(), 2);
    assert!(out.join("config.json").is_file(), "config.json 必须随行");
    assert!(
        out.join("tokenizer.json").is_file(),
        "白名单伴随文件必须拷贝"
    );
    assert!(
        !out.join("trainer_state.json").exists(),
        "白名单外文件不得拷贝"
    );
    assert_index_matches_shards(&out, &info);
    assert_same_tensors(&read::open(&src).unwrap(), &info);
}

#[test]
fn hf_dir_resharding_index_matches_shards() {
    let dir = tempdir();
    let src = dir.path().join("model.safetensors");
    let mut entries = Vec::new();
    for index in 0..4usize {
        entries.push((
            format!("t{index}"),
            "F32".to_string(),
            vec![1024],
            f32_bytes(&[index as f32; 1024]),
        ));
    }
    fs::write(&src, safetensors_bytes(&entries)).unwrap();
    write_siblings(dir.path());

    let source = read::open(&src).unwrap();
    let targets: Vec<TargetTensor> = source
        .tensors
        .iter()
        .map(|meta| TargetTensor::new(meta.name.clone(), meta.dtype, meta.shape.clone()).unwrap())
        .collect();
    let groups = write::hf_dir::plan_shards(&targets, 8 * 1024);
    assert_eq!(groups.len(), 2, "8 KiB 阈值下 4×4 KiB 应分两片");

    let out = dir.path().join("sharded");
    let part = write::part_path(&out);
    write::remove_part(&part);
    let mut writer = write::hf_dir::create(
        &part,
        groups,
        write::hf_dir::Assets::Copy(dir.path().to_path_buf()),
    )
    .unwrap();
    for meta in &source.tensors {
        writer
            .write_chunk(&source.read_tensor(meta).unwrap())
            .unwrap();
        writer.advance().unwrap();
    }
    writer.finish().unwrap();
    write::atomic_replace(&part, &out).unwrap();

    let info = read::open(&out).unwrap();
    assert_eq!(info.kind, ModelSourceKindDto::HfDir);
    assert_eq!(info.shard_count, 2);
    assert_eq!(info.tensors.len(), 4);
    assert_index_matches_shards(&out, &info);
    assert_same_tensors(&source, &info);
}

#[test]
fn hf_dir_source_merges_shards_into_single_file() {
    let dir = tempdir();
    let src_dir = dir.path().join("hf");
    fs::create_dir_all(&src_dir).unwrap();
    write_siblings(&src_dir);

    let shard_one = "model-00001-of-00002.safetensors";
    let shard_two = "model-00002-of-00002.safetensors";
    fs::write(
        src_dir.join(shard_one),
        safetensors_bytes(&[(
            "a".to_string(),
            "F32".to_string(),
            vec![2],
            f32_bytes(&[1.0, 2.0]),
        )]),
    )
    .unwrap();
    fs::write(
        src_dir.join(shard_two),
        safetensors_bytes(&[(
            "b".to_string(),
            "F32".to_string(),
            vec![2],
            f32_bytes(&[3.0, 4.0]),
        )]),
    )
    .unwrap();
    fs::write(
        src_dir.join("model.safetensors.index.json"),
        format!(
            r#"{{"metadata":{{"total_size":16}},"weight_map":{{"a":"{shard_one}","b":"{shard_two}"}}}}"#
        ),
    )
    .unwrap();

    let source = read::open(&src_dir).unwrap();
    assert_eq!(source.kind, ModelSourceKindDto::HfDir);
    assert_eq!(source.shard_count, 2);

    let out = dir.path().join("merged.safetensors");
    let job = prepare(
        &request(&src_dir, ModelTargetKindDto::Safetensors, &out, None, false),
        "b5-merge".to_string(),
    )
    .unwrap();
    run_job(&job, Arc::new(Recorder::default())).unwrap();

    let merged = read::open(&out).unwrap();
    assert_eq!(merged.kind, ModelSourceKindDto::Safetensors);
    assert_eq!(merged.tensors.len(), 2);
    assert_same_tensors(&source, &merged);
}

#[test]
fn torch_bin_source_converts_to_safetensors_and_hf_dir() {
    let dir = tempdir();
    let src = dir.path().join("pytorch_model.bin");
    fs::write(&src, torch_bin_bytes()).unwrap();
    write_siblings(dir.path());

    let single = dir.path().join("single.safetensors");
    let job = prepare(
        &request(&src, ModelTargetKindDto::Safetensors, &single, None, false),
        "b5-bin-st".to_string(),
    )
    .unwrap();
    run_job(&job, Arc::new(Recorder::default())).unwrap();
    let converted = read::open(&single).unwrap();
    assert_eq!(converted.kind, ModelSourceKindDto::Safetensors);
    assert_same_tensors(&read::open(&src).unwrap(), &converted);

    let out = dir.path().join("bin_dir");
    let job = prepare(
        &request(&src, ModelTargetKindDto::HfDir, &out, None, false),
        "b5-bin-hfdir".to_string(),
    )
    .unwrap();
    run_job(&job, Arc::new(Recorder::default())).unwrap();
    let info = read::open(&out).unwrap();
    assert_eq!(info.kind, ModelSourceKindDto::HfDir);
    assert_index_matches_shards(&out, &info);
}

#[test]
fn gguf_rewrite_uses_source_kv_without_siblings() {
    let dir = tempdir();
    let src = dir.path().join("model.gguf");
    fs::write(&src, gguf_bytes()).unwrap();

    let out = dir.path().join("out.gguf");
    let job = prepare(
        &request(&src, ModelTargetKindDto::Gguf, &out, None, false),
        "b5-gguf".to_string(),
    )
    .unwrap();
    run_job(&job, Arc::new(Recorder::default())).unwrap();

    let info = read::open(&out).unwrap();
    let kv = info.gguf.as_ref().expect("重写后必须仍是 GGUF");
    assert_eq!(
        kv.get("general.architecture")
            .and_then(|value| value.as_str()),
        Some("llama"),
        "KV 必须复用源 GGUF"
    );
    assert_eq!(
        kv.get("general.file_type").and_then(|value| value.as_u64()),
        Some(0),
        "全 F32 重写必须回填 general.file_type"
    );
    assert_same_tensors(&read::open(&src).unwrap(), &info);
}

/// 直接用 KV + 单张量落一个 GGUF（B6 负向用例构造非法分词器时用）。
fn write_gguf_with_kv(path: &Path, kv: &[(String, GgufValue)]) {
    let targets = vec![TargetTensor::new("w".to_string(), Dtype::F32, vec![4]).unwrap()];
    let part = write::part_path(path);
    write::remove_part(&part);
    let mut writer = write::gguf::create(&part, kv, 32, &targets).unwrap();
    writer
        .write_chunk(&f32_bytes(&[0.0, 1.0, 2.0, 3.0]))
        .unwrap();
    writer.advance().unwrap();
    writer.finish().unwrap();
    write::atomic_replace(&part, path).unwrap();
}

#[test]
fn gguf_source_converts_to_hf_dir_with_synthesized_siblings() {
    let dir = tempdir();
    let src = dir.path().join("model.safetensors");
    let entries = vec![
        (
            "w".to_string(),
            "F32".to_string(),
            vec![2, 2],
            f32_bytes(&[1.0, -2.5, 3.25, 0.0]),
        ),
        (
            "b".to_string(),
            "F32".to_string(),
            vec![3],
            f32_bytes(&[0.5, -0.75, 1024.0]),
        ),
    ];
    fs::write(&src, safetensors_bytes(&entries)).unwrap();
    write_siblings(dir.path());

    let gguf = dir.path().join("mid.gguf");
    let job = prepare(
        &request(&src, ModelTargetKindDto::Gguf, &gguf, None, false),
        "b6-hf-to-gguf".to_string(),
    )
    .unwrap();
    run_job(&job, Arc::new(Recorder::default())).unwrap();

    let out = dir.path().join("hf_out");
    let job = prepare(
        &request(&gguf, ModelTargetKindDto::HfDir, &out, None, false),
        "b6-gguf-to-hf-dir".to_string(),
    )
    .unwrap();
    run_job(&job, Arc::new(Recorder::default())).unwrap();

    let info = read::open(&out).unwrap();
    assert_eq!(info.kind, ModelSourceKindDto::HfDir);
    assert_index_matches_shards(&out, &info);
    assert_same_tensors(&read::open(&src).unwrap(), &info);

    let config: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(out.join("config.json")).unwrap()).unwrap();
    assert_eq!(config["model_type"], "llama", "合成 config 保留架构");
    assert_eq!(config["hidden_size"], 8);
    assert_eq!(config["num_attention_heads"], 2);
    assert_eq!(config["num_key_value_heads"], 1);

    let tokenizer: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(out.join("tokenizer.json")).unwrap()).unwrap();
    assert_eq!(
        tokenizer["model"]["type"], "Unigram",
        "llama（SPM）GGUF 合成 Unigram"
    );
    assert_eq!(tokenizer["model"]["vocab"].as_array().unwrap().len(), 3);
}

#[test]
fn gguf_to_hf_dir_rejects_unsupported_tokenizer() {
    let dir = tempdir();
    write_siblings(dir.path());
    let config: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(dir.path().join("config.json")).unwrap()).unwrap();
    let mut kv =
        assistant_model_convert::meta::config::gguf_kv(&config, Some("tiny"), true).unwrap();
    kv.push((
        "tokenizer.ggml.model".to_string(),
        GgufValue::Str("bert".to_string()),
    ));
    let src = dir.path().join("bad.gguf");
    write_gguf_with_kv(&src, &kv);

    let err = prepare(
        &request(
            &src,
            ModelTargetKindDto::HfDir,
            &dir.path().join("out"),
            None,
            false,
        ),
        "b6-bad-tokenizer".to_string(),
    )
    .unwrap_err();
    assert_eq!(
        err.code(),
        ModelConvertErrorCodeDto::UnsupportedTokenizer,
        "gpt2 / llama 之外的分词器必须拒绝，不做词表猜测"
    );
}
