import { useCallback, useEffect, useMemo, useState } from "react";
import { App, Button, Space } from "antd";
import { open, save } from "@tauri-apps/plugin-dialog";
import { useTranslation } from "react-i18next";
import { translateKey } from "@/i18n";
import { createLogger } from "@/services/system/logger";
import type {
  ModelConvertCapabilitiesDto,
  ModelConvertDirectionDto,
  ModelConvertErrorDto,
  ModelConvertRequestDto,
  ModelInspectDto,
  ModelTargetKindDto,
} from "@/types/protocol.contract";
import {
  directionAllowsStart,
  isJobActive,
  isModelConvertErrorDto,
  mergeProgress,
  MODEL_CONVERT_ERROR_KEYS,
  modelConvertService,
  type ModelConvertJobView,
} from "./modelConvert.service";
import { JobCard } from "./JobCard";
import { SourcePanel } from "./SourcePanel";
import { TargetPanel } from "./TargetPanel";

const log = createLogger("modelConvert");

const SOURCE_FILTERS = [
  { name: "Model", extensions: ["safetensors", "gguf", "bin"] },
];

function toErrorDto(value: unknown): ModelConvertErrorDto {
  if (isModelConvertErrorDto(value)) {
    return {
      code: value.code,
      message: value.message,
      detail: value.detail ?? null,
    };
  }
  return {
    code: "io",
    message: typeof value === "string" ? value : String(value),
    detail: null,
  };
}

function errorText(dto: ModelConvertErrorDto | null): string | null {
  return dto === null ? null : translateKey(MODEL_CONVERT_ERROR_KEYS[dto.code]);
}

export default function ModelConvert() {
  const { t } = useTranslation();
  const { message } = App.useApp();

  const [capabilities, setCapabilities] =
    useState<ModelConvertCapabilitiesDto | null>(null);
  const [sourcePath, setSourcePath] = useState("");
  const [report, setReport] = useState<ModelInspectDto | null>(null);
  const [inspecting, setInspecting] = useState(false);
  const [error, setError] = useState<ModelConvertErrorDto | null>(null);
  const [targetKind, setTargetKind] =
    useState<ModelTargetKindDto>("safetensors");
  const [outputPath, setOutputPath] = useState("");
  const [dtype, setDtype] = useState<string | null>(null);
  const [overwrite, setOverwrite] = useState(false);
  const [starting, setStarting] = useState(false);
  const [job, setJob] = useState<ModelConvertJobView | null>(null);

  useEffect(() => {
    let disposed = false;
    void modelConvertService
      .capabilities()
      .then((value) => {
        if (!disposed) setCapabilities(value);
      })
      .catch((err: unknown) => {
        log.debug("capabilities failed", String(err));
      });
    return () => {
      disposed = true;
    };
  }, []);

  useEffect(() => {
    let disposed = false;
    const unlisteners: Array<() => void> = [];

    void modelConvertService
      .onProgress((payload) => {
        if (disposed) return;
        setJob((prev) => mergeProgress(prev, payload));
      })
      .then((fn) => {
        if (disposed) fn();
        else unlisteners.push(fn);
      });

    void modelConvertService
      .onState((payload) => {
        if (disposed) return;
        setJob((prev) =>
          prev === null || prev.jobId !== payload.jobId ? prev : payload,
        );
      })
      .then((fn) => {
        if (disposed) fn();
        else unlisteners.push(fn);
      });

    void modelConvertService
      .status()
      .then((snapshot) => {
        if (disposed || snapshot.state === "idle") return;
        setJob(snapshot);
      })
      .catch((err: unknown) => {
        log.debug("status failed", String(err));
      });

    return () => {
      disposed = true;
      for (const fn of unlisteners) fn();
    };
  }, []);

  const jobActive = job !== null && isJobActive(job.state);

  const direction: ModelConvertDirectionDto | null = useMemo(() => {
    if (!capabilities || !report) return null;
    return (
      capabilities.directions.find(
        (item) => item.source === report.kind && item.target === targetKind,
      ) ?? null
    );
  }, [capabilities, report, targetKind]);

  const ready =
    report !== null &&
    direction !== null &&
    directionAllowsStart(direction.status) &&
    outputPath.trim().length > 0;

  const handleSourceChange = useCallback((path: string) => {
    setSourcePath(path);
    setReport(null);
    setError(null);
  }, []);

  const handleMultipleDrop = useCallback(() => {
    message.warning(t("tools.model_convert.sourceSingleFile"));
  }, [message, t]);

  const handlePickFile = useCallback(async () => {
    const selected = await open({ multiple: false, filters: SOURCE_FILTERS });
    if (typeof selected === "string") handleSourceChange(selected);
  }, [handleSourceChange]);

  const handlePickDir = useCallback(async () => {
    const selected = await open({ directory: true, multiple: false });
    if (typeof selected === "string") handleSourceChange(selected);
  }, [handleSourceChange]);

  const handleInspect = useCallback(async () => {
    if (sourcePath.trim().length === 0) return;
    setInspecting(true);
    setError(null);
    try {
      const result = await modelConvertService.inspect(sourcePath.trim());
      setReport(result);
    } catch (err) {
      log.debug("inspect failed", String(err));
      setReport(null);
      setError(toErrorDto(err));
    } finally {
      setInspecting(false);
    }
  }, [sourcePath]);

  const handlePickOutput = useCallback(async () => {
    if (targetKind === "hf_dir") {
      const selected = await open({ directory: true, multiple: false });
      if (typeof selected === "string") setOutputPath(selected);
      return;
    }
    const selected = await save({
      defaultPath: "converted",
      filters: [{ name: targetKind, extensions: [targetKind] }],
    });
    if (typeof selected === "string") setOutputPath(selected);
  }, [targetKind]);

  const handleStart = useCallback(async () => {
    if (!ready) return;
    const request: ModelConvertRequestDto = {
      inputPath: sourcePath.trim(),
      options: {
        targetKind,
        outputPath: outputPath.trim(),
        dtype,
        overwrite,
      },
    };
    setStarting(true);
    setError(null);
    try {
      const started = await modelConvertService.start(request);
      setJob(started);
    } catch (err) {
      log.debug("start failed", String(err));
      setError(toErrorDto(err));
    } finally {
      setStarting(false);
    }
  }, [ready, sourcePath, targetKind, outputPath, dtype, overwrite]);

  const handleCancel = useCallback(async () => {
    if (job === null || !isJobActive(job.state)) return;
    try {
      const updated = await modelConvertService.cancel(job.jobId);
      setJob(updated);
    } catch (err) {
      log.debug("cancel failed", String(err));
      setError(toErrorDto(err));
    }
  }, [job]);

  return (
    <Space orientation="vertical" size="middle" style={{ width: "100%" }}>
      <SourcePanel
        path={sourcePath}
        onPathChange={handleSourceChange}
        onPickFile={() => void handlePickFile()}
        onPickDir={() => void handlePickDir()}
        onInspect={() => void handleInspect()}
        inspecting={inspecting}
        report={report}
        errorText={errorText(error)}
        errorDetail={error?.detail ?? null}
        onMultipleDrop={handleMultipleDrop}
      />

      {report ? (
        <>
          <TargetPanel
            targetKind={targetKind}
            onTargetKindChange={setTargetKind}
            outputPath={outputPath}
            onOutputPathChange={setOutputPath}
            onPickOutput={() => void handlePickOutput()}
            dtype={dtype}
            onDtypeChange={setDtype}
            overwrite={overwrite}
            onOverwriteChange={setOverwrite}
            direction={direction}
            disabled={starting}
          />
          <Button
            type="primary"
            disabled={!ready || starting || jobActive}
            loading={starting}
            onClick={() => void handleStart()}
          >
            {t("tools.model_convert.start")}
          </Button>
        </>
      ) : null}

      {job ? <JobCard job={job} onCancel={() => void handleCancel()} /> : null}
    </Space>
  );
}
