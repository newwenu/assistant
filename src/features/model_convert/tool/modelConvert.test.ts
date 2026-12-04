import { describe, expect, it } from "vitest";
import { readRepoFile } from "@/test-utils/paths";
import type {
  ModelConvertJobDto,
  ModelConvertProgressDto,
} from "@/types/protocol.contract";
import {
  directionAllowsStart,
  ETA_TIER_MS,
  etaTier,
  etaValue,
  isDeterminatePhase,
  isJobActive,
  mergeProgress,
  MODEL_CONVERT_ERROR_KEYS,
  progressPercent,
} from "./modelConvert.service";

const JOB_CARD = readRepoFile("src/features/model_convert/tool/JobCard.tsx");
const ZH = JSON.parse(
  readRepoFile("src/i18n/locales/zh-CN/tools.json"),
) as Record<string, unknown>;
const EN = JSON.parse(
  readRepoFile("src/i18n/locales/en-US/tools.json"),
) as Record<string, unknown>;

/** 代码里的键带 `tools.` 命名空间前缀，落盘 JSON 里没有这一层。 */
function lookup(json: Record<string, unknown>, key: string): unknown {
  const parts = key.replace(/^tools\./, "").split(".");
  return parts.reduce<unknown>((acc, part) => {
    if (typeof acc !== "object" || acc === null) return undefined;
    return (acc as Record<string, unknown>)[part];
  }, json);
}

function jobOf(patch: Partial<ModelConvertJobDto> = {}): ModelConvertJobDto {
  return {
    jobId: "mc-1",
    state: "running",
    phase: "writing",
    bytesDone: 0,
    bytesTotal: 1000,
    tensorDone: 0,
    tensorTotal: 10,
    currentTensor: null,
    sourceKind: "safetensors",
    targetKind: "gguf",
    outputPath: "out.gguf",
    error: null,
    startedAtMs: 1,
    finishedAtMs: null,
    ...patch,
  };
}

function progressOf(
  patch: Partial<ModelConvertProgressDto> = {},
): ModelConvertProgressDto {
  return {
    jobId: "mc-1",
    phase: "writing",
    bytesDone: 400,
    bytesTotal: 1000,
    tensorDone: 4,
    tensorTotal: 10,
    currentTensor: "blk.4",
    bytesPerSec: 2_000_000,
    etaMs: 3_000,
    ...patch,
  };
}

describe("A17 — 14 个错误码两侧文案齐全", () => {
  it("映射恰好覆盖 14 个封闭取值", () => {
    expect(Object.keys(MODEL_CONVERT_ERROR_KEYS)).toHaveLength(14);
  });

  it("每个键在 zh-CN 与 en-US 都能取到非空文案", () => {
    for (const key of Object.values(MODEL_CONVERT_ERROR_KEYS)) {
      expect(lookup(ZH, key), `zh-CN 缺 ${key}`).toEqual(expect.any(String));
      expect(lookup(EN, key), `en-US 缺 ${key}`).toEqual(expect.any(String));
    }
  });
});

describe("A22 — 阶段决定进度条形态", () => {
  it("只有 reading / writing 是确定态", () => {
    expect(isDeterminatePhase("preparing")).toBe(false);
    expect(isDeterminatePhase("finalizing")).toBe(false);
    expect(isDeterminatePhase("reading")).toBe(true);
    expect(isDeterminatePhase("writing")).toBe(true);
    expect(isDeterminatePhase(null)).toBe(false);
  });

  it("不确定态时组件不传百分比，交由 Progress 自走", () => {
    expect(JOB_CARD).toContain("percent={percent}");
    expect(JOB_CARD).toContain("isDeterminatePhase(job.phase)");
  });

  it("速率与剩余时间整块隐藏，不填 0 占位", () => {
    expect(JOB_CARD).toContain("job.bytesPerSec != null");
    expect(JOB_CARD).toContain("job.etaMs != null");
    expect(JOB_CARD).not.toMatch(/bytesPerSec\s*\?\?\s*0/);
    expect(JOB_CARD).not.toMatch(/etaMs\s*\?\?\s*0/);
  });
});

describe("§7.2 — 进度百分比", () => {
  it("向下取整并夹在 0..100", () => {
    expect(progressPercent(0, 1000)).toBe(0);
    expect(progressPercent(999, 1000)).toBe(99);
    expect(progressPercent(1000, 1000)).toBe(100);
    expect(progressPercent(2000, 1000)).toBe(100);
  });

  it("总量未知时返回 0", () => {
    expect(progressPercent(10, 0)).toBe(0);
  });
});

describe("§7.4 — 剩余时间档位", () => {
  it("按前端常量切档，边界含下限", () => {
    expect(etaTier(ETA_TIER_MS.minutes - 1)).toBe("seconds");
    expect(etaTier(ETA_TIER_MS.minutes)).toBe("minutes");
    expect(etaTier(ETA_TIER_MS.hours - 1)).toBe("minutes");
    expect(etaTier(ETA_TIER_MS.hours)).toBe("hours");
  });

  it("向上取整且不为 0", () => {
    expect(etaValue(1)).toBe(1);
    expect(etaValue(1_500)).toBe(2);
    expect(etaValue(ETA_TIER_MS.minutes)).toBe(1);
    expect(etaValue(ETA_TIER_MS.minutes + 1)).toBe(2);
    expect(etaValue(ETA_TIER_MS.hours)).toBe(1);
  });

  it("三档文案键两侧齐全", () => {
    const keys = [
      "tools.model_convert.job.eta.seconds",
      "tools.model_convert.job.eta.minutes",
      "tools.model_convert.job.eta.hours",
    ];
    for (const key of keys) {
      expect(lookup(ZH, key)).toEqual(expect.any(String));
      expect(lookup(EN, key)).toEqual(expect.any(String));
    }
    expect(lookup(ZH, "tools.model_convert.job.speed")).toEqual(
      expect.any(String),
    );
    expect(lookup(EN, "tools.model_convert.job.speed")).toEqual(
      expect.any(String),
    );
  });
});

describe("§7.2 — 状态机", () => {
  it("运行中与取消中才算活动态", () => {
    expect(isJobActive("running")).toBe(true);
    expect(isJobActive("cancelling")).toBe(true);
    expect(isJobActive("idle")).toBe(false);
    expect(isJobActive("succeeded")).toBe(false);
    expect(isJobActive("failed")).toBe(false);
    expect(isJobActive("cancelled")).toBe(false);
  });

  it("进度事件并入当前运行作业", () => {
    const merged = mergeProgress(jobOf(), progressOf());
    expect(merged).not.toBeNull();
    expect(merged?.bytesDone).toBe(400);
    expect(merged?.tensorDone).toBe(4);
    expect(merged?.currentTensor).toBe("blk.4");
    expect(merged?.bytesPerSec).toBe(2_000_000);
    expect(merged?.etaMs).toBe(3_000);
  });

  it("别的作业的进度事件丢弃", () => {
    const merged = mergeProgress(jobOf(), progressOf({ jobId: "mc-2" }));
    expect(merged?.bytesDone).toBe(0);
  });

  it("终态之后不再接受进度事件", () => {
    const merged = mergeProgress(
      jobOf({ state: "succeeded", finishedAtMs: 9 }),
      progressOf(),
    );
    expect(merged?.bytesDone).toBe(0);
    expect(merged?.state).toBe("succeeded");
  });

  it("无作业时不凭空造作业", () => {
    expect(mergeProgress(null, progressOf())).toBeNull();
  });
});

describe("§7.2 — 开始按钮准入", () => {
  it("只有 supported / conditional 允许开始", () => {
    expect(directionAllowsStart("supported")).toBe(true);
    expect(directionAllowsStart("conditional")).toBe(true);
    expect(directionAllowsStart("pending")).toBe(false);
    expect(directionAllowsStart("unsupported")).toBe(false);
  });
});
