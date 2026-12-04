# B2 读取器 fixture 说明

本目录不提交二进制样本：四类源的 fixture 全部在 [`tests/readers.rs`](../readers.rs) 内按格式规范
逐字节构造，来源与布局写在各自的 builder 注释里，避免仓库里出现无法审查的二进制文件。

| fixture builder | 对应源 | 来源与布局 |
|---|---|---|
| `safetensors_bytes` | `.safetensors` 单文件 / `hf_dir` 分片 | 按 `I95-model-convert-spec.md` §6.2：8 字节小端 JSON 头长 + JSON 头 + 数据区 |
| `gguf_bytes` | `.gguf` 单文件 | 按 §6.2：`GGUF` magic + version 3 + `tensor_count` / `kv_count` + 2 条 KV + 1 条张量信息 + 32 字节对齐数据区 |
| `torch_bin_bytes` | `.bin` / `.pt` 旧式权重 | 按 §6.2：pickle 协议 2 + `_rebuild_tensor_v2` / `collections.OrderedDict` 白名单，STOP 后接 `numel(i64)` 与 FloatStorage 数据 |

负向用例在同一文件中就地拼装损坏字节（越界 `data_offsets`、白名单外 dtype / 全局符号、
错 magic、index.json 指向缺失分片），不另存样本。