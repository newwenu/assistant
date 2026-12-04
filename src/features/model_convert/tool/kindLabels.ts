import type {
  ModelConvertPhaseDto,
  ModelConvertStateDto,
  ModelSourceKindDto,
  ModelTargetKindDto,
} from "@/types/protocol.contract";

export const SOURCE_KIND_KEYS = {
  safetensors: "tools.model_convert.formatSafetensors",
  torch_bin: "tools.model_convert.formatTorchBin",
  gguf: "tools.model_convert.formatGguf",
  hf_dir: "tools.model_convert.formatHfDir",
} as const satisfies Record<ModelSourceKindDto, string>;

export const TARGET_KIND_KEYS = {
  safetensors: "tools.model_convert.formatSafetensors",
  gguf: "tools.model_convert.formatGguf",
  hf_dir: "tools.model_convert.formatHfDir",
} as const satisfies Record<ModelTargetKindDto, string>;

export const DIRECTION_STATUS_KEYS = {
  supported: "tools.model_convert.directionSupported",
  conditional: "tools.model_convert.directionConditional",
  pending: "tools.model_convert.directionPending",
  unsupported: "tools.model_convert.directionUnsupported",
} as const;

export const PHASE_KEYS = {
  preparing: "tools.model_convert.job.phase.preparing",
  reading: "tools.model_convert.job.phase.reading",
  writing: "tools.model_convert.job.phase.writing",
  finalizing: "tools.model_convert.job.phase.finalizing",
} as const satisfies Record<ModelConvertPhaseDto, string>;

export const STATE_KEYS = {
  idle: "tools.model_convert.job.state.idle",
  running: "tools.model_convert.job.state.running",
  cancelling: "tools.model_convert.job.state.cancelling",
  succeeded: "tools.model_convert.job.state.succeeded",
  failed: "tools.model_convert.job.state.failed",
  cancelled: "tools.model_convert.job.state.cancelled",
} as const satisfies Record<ModelConvertStateDto, string>;
