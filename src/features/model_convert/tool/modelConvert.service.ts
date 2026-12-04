import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { featureInvoke } from "@/services/featureIpc";
import { modelConvertIpc } from "@/features/model_convert/ipc";
import type {
  ModelConvertCapabilitiesDto,
  ModelConvertErrorCodeDto,
  ModelConvertJobDto,
  ModelConvertPhaseDto,
  ModelConvertProgressDto,
  ModelConvertRequestDto,
  ModelConvertStateDto,
  ModelInspectDto,
} from "@/types/protocol.contract";

const invoke = featureInvoke(modelConvertIpc);

export const MODEL_CONVERT_PROGRESS_EVENT = "model_convert:progress";
export const MODEL_CONVERT_STATE_EVENT = "model_convert:state";

/** 14 个错误码 → 文案键，穷尽映射（`A17`）。 */
export const MODEL_CONVERT_ERROR_KEYS = {
  invalidInput: "tools.model_convert.errorInvalidInput",
  notFound: "tools.model_convert.errorNotFound",
  unsupportedFormat: "tools.model_convert.errorUnsupportedFormat",
  unsupportedDirection: "tools.model_convert.errorUnsupportedDirection",
  unsupportedArchitecture: "tools.model_convert.errorUnsupportedArchitecture",
  unsupportedTokenizer: "tools.model_convert.errorUnsupportedTokenizer",
  missingConfig: "tools.model_convert.errorMissingConfig",
  missingTokenizer: "tools.model_convert.errorMissingTokenizer",
  corruptFile: "tools.model_convert.errorCorruptFile",
  outputExists: "tools.model_convert.errorOutputExists",
  busy: "tools.model_convert.errorBusy",
  insufficientSpace: "tools.model_convert.errorInsufficientSpace",
  cancelled: "tools.model_convert.errorCancelled",
  io: "tools.model_convert.errorIo",
} as const satisfies Record<ModelConvertErrorCodeDto, string>;

/** 剩余时间档位边界（§7.4：组件内不拼单位，只按档选键）。 */
export const ETA_TIER_MS = {
  minutes: 60_000,
  hours: 3_600_000,
} as const;

export type EtaTier = "seconds" | "minutes" | "hours";

/** 本地 UI 扩展：wire 不承载速率与剩余时间（§5.3 只随进度事件下发）。 */
export type ModelConvertJobView = ModelConvertJobDto & {
  bytesPerSec?: number | null;
  etaMs?: number | null;
};

const ERROR_CODE_FLAGS = {
  invalidInput: true,
  notFound: true,
  unsupportedFormat: true,
  unsupportedDirection: true,
  unsupportedArchitecture: true,
  unsupportedTokenizer: true,
  missingConfig: true,
  missingTokenizer: true,
  corruptFile: true,
  outputExists: true,
  busy: true,
  insufficientSpace: true,
  cancelled: true,
  io: true,
} as const satisfies Record<ModelConvertErrorCodeDto, true>;

export function isModelConvertErrorDto(value: unknown): value is {
  code: ModelConvertErrorCodeDto;
  message: string;
  detail: string | null;
} {
  if (typeof value !== "object" || value === null) return false;
  const obj = value as Record<string, unknown>;
  return (
    typeof obj.code === "string" &&
    Object.prototype.hasOwnProperty.call(ERROR_CODE_FLAGS, obj.code) &&
    typeof obj.message === "string"
  );
}

export function modelConvertErrorCode(
  value: unknown,
): ModelConvertErrorCodeDto | null {
  return isModelConvertErrorDto(value) ? value.code : null;
}

/** 运行中（含取消中）才允许取消、也才接受进度事件。 */
export function isJobActive(state: ModelConvertStateDto): boolean {
  return state === "running" || state === "cancelling";
}

/** 只有 `reading` / `writing` 有稳定字节推进，进度条才用确定态（§7.2）。 */
export function isDeterminatePhase(
  phase: ModelConvertPhaseDto | null,
): boolean {
  return phase === "reading" || phase === "writing";
}

/** 百分比取整并夹在 0..100；总量未知时返回 0。 */
export function progressPercent(bytesDone: number, bytesTotal: number): number {
  if (bytesTotal <= 0) return 0;
  const percent = Math.floor((bytesDone / bytesTotal) * 100);
  return Math.min(100, Math.max(0, percent));
}

export function etaTier(etaMs: number): EtaTier {
  if (etaMs >= ETA_TIER_MS.hours) return "hours";
  if (etaMs >= ETA_TIER_MS.minutes) return "minutes";
  return "seconds";
}

/** 按档换算成整数；向上取整，避免未完成时显示 0。 */
export function etaValue(etaMs: number): number {
  const tier = etaTier(etaMs);
  if (tier === "hours")
    return Math.max(1, Math.ceil(etaMs / ETA_TIER_MS.hours));
  if (tier === "minutes")
    return Math.max(1, Math.ceil(etaMs / ETA_TIER_MS.minutes));
  return Math.max(1, Math.ceil(etaMs / 1000));
}

/** 进度事件并入作业快照：只接受当前作业且仍在运行的事件，其余丢弃。 */
export function mergeProgress(
  job: ModelConvertJobView | null,
  progress: ModelConvertProgressDto,
): ModelConvertJobView | null {
  if (job === null || job.jobId !== progress.jobId) return job;
  if (!isJobActive(job.state)) return job;
  return {
    ...job,
    phase: progress.phase,
    bytesDone: progress.bytesDone,
    bytesTotal: progress.bytesTotal,
    tensorDone: progress.tensorDone,
    tensorTotal: progress.tensorTotal,
    currentTensor: progress.currentTensor,
    bytesPerSec: progress.bytesPerSec,
    etaMs: progress.etaMs,
  };
}

export const modelConvertService = {
  capabilities: (): Promise<ModelConvertCapabilitiesDto> =>
    invoke<ModelConvertCapabilitiesDto>("model_convert_capabilities"),

  inspect: (path: string, tensorLimit?: number): Promise<ModelInspectDto> =>
    invoke<ModelInspectDto>("model_convert_inspect", { path, tensorLimit }),

  start: (request: ModelConvertRequestDto): Promise<ModelConvertJobDto> =>
    invoke<ModelConvertJobDto>("model_convert_start", { request }),

  cancel: (jobId: string): Promise<ModelConvertJobDto> =>
    invoke<ModelConvertJobDto>("model_convert_cancel", { jobId }),

  status: (jobId?: string): Promise<ModelConvertJobDto> =>
    invoke<ModelConvertJobDto>("model_convert_status", { jobId }),

  onProgress: (
    handler: (payload: ModelConvertProgressDto) => void,
  ): Promise<UnlistenFn> =>
    listen<ModelConvertProgressDto>(MODEL_CONVERT_PROGRESS_EVENT, (event) =>
      handler(event.payload),
    ),

  onState: (
    handler: (payload: ModelConvertJobDto) => void,
  ): Promise<UnlistenFn> =>
    listen<ModelConvertJobDto>(MODEL_CONVERT_STATE_EVENT, (event) =>
      handler(event.payload),
    ),
};

/** 方向判定：`supported` / `conditional` 才允许开始（§7.2）。 */
export function directionAllowsStart(status: string): boolean {
  return status === "supported" || status === "conditional";
}
