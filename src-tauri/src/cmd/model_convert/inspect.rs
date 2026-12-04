// 参考: I95-model-convert-spec.md §5.2 — 只读体检命令
//
// 读模型可能耗时（多分片 / 大头部），丢进阻塞线程池，避免占住命令线程。

use std::path::Path;

use assistant_model_convert::inspect;
use assistant_protocol::{ModelConvertErrorDto, ModelInspectDto};
use tauri::command;

#[command]
pub async fn model_convert_inspect(
    path: String,
    tensor_limit: Option<u32>,
) -> Result<ModelInspectDto, ModelConvertErrorDto> {
    tauri::async_runtime::spawn_blocking(move || {
        inspect(Path::new(&path), tensor_limit).map_err(|err| {
            log::debug!("model_convert_inspect failed: {}", err);
            ModelConvertErrorDto::from(err)
        })
    })
    .await
    .map_err(|err| {
        ModelConvertErrorDto::from(assistant_model_convert::ConvertError::Io(format!(
            "model_convert_inspect task failed: {err}"
        )))
    })?
}
