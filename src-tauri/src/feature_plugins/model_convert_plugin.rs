// 参考: I95-model-convert-spec.md §8 步 5 — 一对互斥块，与既有插件同形
//
// 运行时只有「单作业槽 + 事件出口」，`on_setup` 装配，`on_exit` 只置取消标志不发事件；
// 两个块必须同时存在，关闭态签名不符是编译错误（`b4_feature_cfg_budget_and_mutual_blocks`）。

use tauri::plugin::TauriPlugin;

#[cfg(feature = "model_convert")]
mod mounted {
    use super::TauriPlugin;

    use std::sync::Arc;

    use tauri::Manager;

    use crate::cmd::model_convert::ModelConvertRuntime;

    pub(crate) fn init() -> TauriPlugin<tauri::Wry> {
        tauri::plugin::Builder::<tauri::Wry>::new("model-convert")
            .invoke_handler(tauri::generate_handler![
                crate::cmd::model_convert::model_convert_capabilities,
                crate::cmd::model_convert::model_convert_inspect,
                crate::cmd::model_convert::model_convert_start,
                crate::cmd::model_convert::model_convert_cancel,
                crate::cmd::model_convert::model_convert_status,
            ])
            .build()
    }

    pub(crate) fn on_setup(ctx: &crate::boot::StartupCtx<'_>) -> Result<(), String> {
        ctx.app.manage(Arc::new(ModelConvertRuntime::new(ctx.app)));
        Ok(())
    }

    pub(crate) fn on_exit(app: &tauri::AppHandle) {
        let Some(rt) = app.try_state::<Arc<ModelConvertRuntime>>() else {
            return;
        };
        rt.shutdown();
    }
}

#[cfg(not(feature = "model_convert"))]
mod mounted {
    use super::TauriPlugin;

    pub(crate) fn init() -> TauriPlugin<tauri::Wry> {
        tauri::plugin::Builder::<tauri::Wry>::new("model-convert").build()
    }

    pub(crate) fn on_setup(_ctx: &crate::boot::StartupCtx<'_>) -> Result<(), String> {
        Ok(())
    }

    pub(crate) fn on_exit(_app: &tauri::AppHandle) {}
}

pub(crate) use mounted::{init, on_exit, on_setup};
