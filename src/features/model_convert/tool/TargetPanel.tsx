import {
  Alert,
  Button,
  Card,
  Input,
  Select,
  Space,
  Switch,
  Typography,
} from "antd";
import { useTranslation } from "react-i18next";
import { translateKey } from "@/i18n";
import type {
  ModelConvertDirectionDto,
  ModelTargetKindDto,
} from "@/types/protocol.contract";
import { DIRECTION_STATUS_KEYS, TARGET_KIND_KEYS } from "./kindLabels";

const { Text } = Typography;

const TARGET_KIND_OPTIONS: ModelTargetKindDto[] = [
  "safetensors",
  "gguf",
  "hf_dir",
];

const DTYPE_OPTIONS = ["F32", "F16", "BF16"] as const;

/** `null` 表示直通（不重编码），Select 不支持 `null` 取值，用哨兵键承接。 */
const DTYPE_KEEP = "keep";

export interface TargetPanelProps {
  targetKind: ModelTargetKindDto;
  onTargetKindChange: (kind: ModelTargetKindDto) => void;
  outputPath: string;
  onOutputPathChange: (path: string) => void;
  onPickOutput: () => void;
  dtype: string | null;
  onDtypeChange: (dtype: string | null) => void;
  overwrite: boolean;
  onOverwriteChange: (value: boolean) => void;
  direction: ModelConvertDirectionDto | null;
  disabled: boolean;
}

export function TargetPanel({
  targetKind,
  onTargetKindChange,
  outputPath,
  onOutputPathChange,
  onPickOutput,
  dtype,
  onDtypeChange,
  overwrite,
  onOverwriteChange,
  direction,
  disabled,
}: TargetPanelProps) {
  const { t } = useTranslation();

  const status = direction?.status ?? null;

  return (
    <Card title={t("tools.model_convert.targetTitle")} size="small">
      <Space orientation="vertical" size="small" style={{ width: "100%" }}>
        <Space wrap>
          <Text>{t("tools.model_convert.targetFormat")}</Text>
          <Select<ModelTargetKindDto>
            value={targetKind}
            disabled={disabled}
            style={{ width: 200 }}
            onChange={onTargetKindChange}
            options={TARGET_KIND_OPTIONS.map((kind) => ({
              value: kind,
              label: t(TARGET_KIND_KEYS[kind]),
            }))}
          />
          {status ? (
            <Text type={status === "unsupported" ? "danger" : "secondary"}>
              {translateKey(DIRECTION_STATUS_KEYS[status])}
            </Text>
          ) : null}
        </Space>

        {direction?.requires.length ? (
          <Alert
            type="info"
            showIcon
            title={t("tools.model_convert.directionRequires", {
              items: direction.requires.join(" / "),
            })}
          />
        ) : null}

        {direction?.reason ? (
          <Alert type="warning" showIcon title={direction.reason} />
        ) : null}

        <Space.Compact style={{ width: "100%" }}>
          <Input
            value={outputPath}
            disabled={disabled}
            onChange={(event) => onOutputPathChange(event.target.value)}
            placeholder={t("tools.model_convert.targetOutput")}
          />
          <Button onClick={onPickOutput} disabled={disabled}>
            {t("tools.model_convert.targetPickOutput")}
          </Button>
        </Space.Compact>

        <Space wrap>
          <Text>{t("tools.model_convert.targetDtype")}</Text>
          <Select<string>
            value={dtype ?? DTYPE_KEEP}
            disabled={disabled}
            style={{ width: 200 }}
            onChange={(value) =>
              onDtypeChange(value === DTYPE_KEEP ? null : value)
            }
            options={[
              {
                value: DTYPE_KEEP,
                label: t("tools.model_convert.targetDtypeKeep"),
              },
              ...DTYPE_OPTIONS.map((item) => ({ value: item, label: item })),
            ]}
          />
          <Text>{t("tools.model_convert.targetOverwrite")}</Text>
          <Switch
            checked={overwrite}
            disabled={disabled}
            onChange={onOverwriteChange}
          />
        </Space>
      </Space>
    </Card>
  );
}
