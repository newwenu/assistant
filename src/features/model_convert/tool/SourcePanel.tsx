import { useEffect, useState } from "react";
import {
  Alert,
  Button,
  Card,
  Descriptions,
  Input,
  Space,
  Tag,
  Typography,
} from "antd";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import type { DragDropEvent } from "@tauri-apps/api/webview";
import type { Event } from "@tauri-apps/api/event";
import { useTranslation } from "react-i18next";
import type { ModelInspectDto } from "@/types/protocol.contract";
import { formatBytes } from "@/utils/formatBytes";
import { SOURCE_KIND_KEYS } from "./kindLabels";

const { Text, Paragraph } = Typography;

export interface SourcePanelProps {
  path: string;
  onPathChange: (path: string) => void;
  onPickFile: () => void;
  onPickDir: () => void;
  onInspect: () => void;
  inspecting: boolean;
  report: ModelInspectDto | null;
  errorText: string | null;
  errorDetail: string | null;
  onMultipleDrop: () => void;
}

export function SourcePanel({
  path,
  onPathChange,
  onPickFile,
  onPickDir,
  onInspect,
  inspecting,
  report,
  errorText,
  errorDetail,
  onMultipleDrop,
}: SourcePanelProps) {
  const { t } = useTranslation();
  const [dragOver, setDragOver] = useState(false);

  useEffect(() => {
    const webview = getCurrentWebview();
    let disposed = false;
    let unlisten: (() => void) | undefined;

    void webview
      .onDragDropEvent((event: Event<DragDropEvent>) => {
        if (disposed) return;
        const payload = event.payload;
        if (payload.type === "enter") {
          setDragOver(true);
          return;
        }
        if (payload.type === "leave") {
          setDragOver(false);
          return;
        }
        if (payload.type === "drop") {
          setDragOver(false);
          if (payload.paths.length > 1) onMultipleDrop();
          const first = payload.paths[0];
          if (first) onPathChange(first);
        }
      })
      .then((fn) => {
        if (disposed) fn();
        else unlisten = fn;
      });

    return () => {
      disposed = true;
      unlisten?.();
    };
  }, [onPathChange, onMultipleDrop]);

  return (
    <Space orientation="vertical" size="middle" style={{ width: "100%" }}>
      <Card
        title={t("tools.model_convert.sourceTitle")}
        size="small"
        style={dragOver ? { borderColor: "#1677ff" } : undefined}
      >
        <Space.Compact style={{ width: "100%" }}>
          <Input
            value={path}
            onChange={(event) => onPathChange(event.target.value)}
            placeholder={t("tools.model_convert.sourcePath")}
          />
          <Button onClick={onPickFile}>
            {t("tools.model_convert.sourcePickFile")}
          </Button>
          <Button onClick={onPickDir}>
            {t("tools.model_convert.sourcePickDir")}
          </Button>
          <Button type="primary" loading={inspecting} onClick={onInspect}>
            {t("tools.model_convert.sourceInspect")}
          </Button>
        </Space.Compact>
        <Paragraph type="secondary" style={{ marginTop: 8, marginBottom: 0 }}>
          {t("tools.model_convert.sourceDropHint")}
        </Paragraph>
      </Card>

      {errorText ? (
        <Alert
          type="error"
          showIcon
          title={errorText}
          description={
            errorDetail ? <Text copyable>{errorDetail}</Text> : undefined
          }
        />
      ) : null}

      {report ? (
        <Card title={t("tools.model_convert.reportTitle")} size="small">
          <Descriptions column={2} size="small" bordered>
            <Descriptions.Item label={t("tools.model_convert.reportKind")}>
              <Tag color="blue">{t(SOURCE_KIND_KEYS[report.kind])}</Tag>
            </Descriptions.Item>
            <Descriptions.Item label={t("tools.model_convert.reportFileSize")}>
              {formatBytes(report.fileSizeBytes)}
            </Descriptions.Item>
            <Descriptions.Item
              label={t("tools.model_convert.reportTensorCount")}
            >
              {report.tensorCount}
            </Descriptions.Item>
            <Descriptions.Item
              label={t("tools.model_convert.reportTensorBytes")}
            >
              {formatBytes(report.tensorBytes)}
            </Descriptions.Item>
            <Descriptions.Item label={t("tools.model_convert.reportShards")}>
              {report.shardCount}
            </Descriptions.Item>
            <Descriptions.Item label={t("tools.model_convert.reportQuantized")}>
              {report.isQuantized
                ? t("tools.model_convert.yes")
                : t("tools.model_convert.no")}
            </Descriptions.Item>
            <Descriptions.Item label={t("tools.model_convert.reportArch")}>
              {report.arch ?? t("tools.model_convert.none")}
            </Descriptions.Item>
            <Descriptions.Item label={t("tools.model_convert.reportName")}>
              {report.name ?? t("tools.model_convert.none")}
            </Descriptions.Item>
            <Descriptions.Item label={t("tools.model_convert.reportConfig")}>
              {report.hasConfig
                ? t("tools.model_convert.yes")
                : t("tools.model_convert.no")}
            </Descriptions.Item>
            <Descriptions.Item label={t("tools.model_convert.reportTokenizer")}>
              {report.hasTokenizer
                ? t("tools.model_convert.yes")
                : t("tools.model_convert.no")}
            </Descriptions.Item>
            <Descriptions.Item
              label={t("tools.model_convert.reportChatTemplate")}
            >
              {report.hasChatTemplate
                ? t("tools.model_convert.yes")
                : t("tools.model_convert.no")}
            </Descriptions.Item>
            <Descriptions.Item label={t("tools.model_convert.reportDtype")}>
              {report.dtypeBreakdown.map((item) => (
                <Tag key={item.dtype}>
                  {item.dtype} × {item.tensorCount}
                </Tag>
              ))}
            </Descriptions.Item>
          </Descriptions>
          {report.tensorsTruncated ? (
            <Paragraph
              type="secondary"
              style={{ marginTop: 8, marginBottom: 0 }}
            >
              {t("tools.model_convert.reportTruncated", {
                shown: report.tensors.length,
                total: report.tensorCount,
              })}
            </Paragraph>
          ) : null}
          {report.warnings.length > 0 ? (
            <Alert
              type="warning"
              showIcon
              style={{ marginTop: 8 }}
              title={t("tools.model_convert.reportWarnings")}
              description={report.warnings.join("；")}
            />
          ) : null}
        </Card>
      ) : null}
    </Space>
  );
}
