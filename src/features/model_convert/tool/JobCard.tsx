import { Alert, Button, Card, Progress, Space, Tag, Typography } from "antd";
import { revealItemInDir } from "@tauri-apps/plugin-opener";
import { useTranslation } from "react-i18next";
import { translateKey } from "@/i18n";
import { formatBytes } from "@/utils/formatBytes";
import { PHASE_KEYS, STATE_KEYS } from "./kindLabels";
import {
  etaTier,
  etaValue,
  isDeterminatePhase,
  isJobActive,
  MODEL_CONVERT_ERROR_KEYS,
  progressPercent,
  type EtaTier,
  type ModelConvertJobView,
} from "./modelConvert.service";

const { Text } = Typography;

const ETA_KEYS = {
  seconds: "tools.model_convert.job.eta.seconds",
  minutes: "tools.model_convert.job.eta.minutes",
  hours: "tools.model_convert.job.eta.hours",
} as const satisfies Record<EtaTier, string>;

const STATE_COLORS = {
  idle: "default",
  running: "processing",
  cancelling: "warning",
  succeeded: "success",
  failed: "error",
  cancelled: "default",
} as const;

export interface JobCardProps {
  job: ModelConvertJobView;
  onCancel: () => void;
}

export function JobCard({ job, onCancel }: JobCardProps) {
  const { t } = useTranslation();

  const active = isJobActive(job.state);
  const determinate = active && isDeterminatePhase(job.phase);
  const percent = determinate
    ? progressPercent(job.bytesDone, job.bytesTotal)
    : undefined;

  const speed =
    determinate && job.bytesPerSec != null
      ? t("tools.model_convert.job.speed", {
          value: formatBytes(job.bytesPerSec),
        })
      : null;

  const eta =
    determinate && job.etaMs != null
      ? t(ETA_KEYS[etaTier(job.etaMs)], { value: etaValue(job.etaMs) })
      : null;

  return (
    <Card
      title={t("tools.model_convert.job.title")}
      size="small"
      extra={
        <Tag color={STATE_COLORS[job.state]}>
          {translateKey(STATE_KEYS[job.state])}
        </Tag>
      }
    >
      <Space orientation="vertical" size="small" style={{ width: "100%" }}>
        {active ? (
          <Progress
            percent={percent}
            status={job.state === "cancelling" ? "exception" : "active"}
          />
        ) : null}

        {job.phase ? (
          <Text type="secondary">{translateKey(PHASE_KEYS[job.phase])}</Text>
        ) : null}

        {active ? (
          <Space wrap separator="·">
            <Text>
              {t("tools.model_convert.job.tensors", {
                done: job.tensorDone,
                total: job.tensorTotal,
              })}
            </Text>
            <Text>
              {t("tools.model_convert.job.bytes", {
                done: formatBytes(job.bytesDone),
                total: formatBytes(job.bytesTotal),
              })}
            </Text>
            {speed ? <Text>{speed}</Text> : null}
            {eta ? <Text>{eta}</Text> : null}
          </Space>
        ) : null}

        {active && job.currentTensor ? (
          <Text
            type="secondary"
            ellipsis={{ tooltip: job.currentTensor }}
            style={{ maxWidth: "100%" }}
          >
            {t("tools.model_convert.job.currentTensor", {
              name: job.currentTensor,
            })}
          </Text>
        ) : null}

        {active ? (
          <Button
            danger
            disabled={job.state === "cancelling"}
            onClick={onCancel}
          >
            {job.state === "cancelling"
              ? t("tools.model_convert.job.cancelling")
              : t("tools.model_convert.job.cancel")}
          </Button>
        ) : null}

        {job.state === "succeeded" ? (
          <Alert
            type="success"
            showIcon
            title={t("tools.model_convert.job.result.succeeded")}
            description={
              <Space orientation="vertical" size={4}>
                {job.outputPath ? (
                  <Text copyable>
                    {t("tools.model_convert.job.output", {
                      path: job.outputPath,
                    })}
                  </Text>
                ) : null}
                {job.outputPath ? (
                  <Button
                    size="small"
                    onClick={() => {
                      if (job.outputPath) void revealItemInDir(job.outputPath);
                    }}
                  >
                    {t("tools.model_convert.job.openFolder")}
                  </Button>
                ) : null}
              </Space>
            }
          />
        ) : null}

        {job.state === "failed" ? (
          <Alert
            type="error"
            showIcon
            title={t("tools.model_convert.job.result.failed")}
            description={
              <Space orientation="vertical" size={4}>
                {job.error ? (
                  <Text>
                    {translateKey(MODEL_CONVERT_ERROR_KEYS[job.error.code])}
                  </Text>
                ) : null}
                {job.error?.detail ? (
                  <Text type="secondary" copyable>
                    {job.error.detail}
                  </Text>
                ) : null}
              </Space>
            }
          />
        ) : null}

        {job.state === "cancelled" ? (
          <Alert
            type="info"
            showIcon
            title={t("tools.model_convert.job.result.cancelled")}
          />
        ) : null}
      </Space>
    </Card>
  );
}
