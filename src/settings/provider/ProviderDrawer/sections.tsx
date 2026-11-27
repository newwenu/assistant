import React from "react";
import { Button, Divider, Form, Input, Select, Space, Typography } from "antd";
import { useTranslation } from "react-i18next";

import { translateKey } from "@/i18n";
import type { ModelConfig, Provider, ProviderPreset } from "../types";

export interface ProviderFormFieldsProps {
  provider: Provider | null;
  preset: ProviderPreset | null;
  isLocal: boolean;
  showType: boolean;
  customType: string;
  keyPlaceholder: string | undefined;
  models: ModelConfig[];
  fetchingModels: boolean;
  keyEditing: boolean;
  saving: boolean;
  onStartKeyChange: () => void;
  onFetchModels: () => void;
  onPickModel: (id: string) => void;
}

function capabilityKeys(model: ModelConfig): { key: string; muted: boolean }[] {
  const caps = [
    { key: "vision", support: model.vision?.support },
    { key: "pdf", support: model.pdf?.support },
    { key: "attachment", support: model.attachment?.support },
  ];
  return caps
    .filter((cap) => cap.support && cap.support !== "unsupported")
    .map((cap) => ({ key: cap.key, muted: cap.support === "unknown" }));
}

export const ProviderFormFields: React.FC<ProviderFormFieldsProps> = ({
  provider,
  preset,
  isLocal,
  showType,
  customType,
  keyPlaceholder,
  models,
  fetchingModels,
  keyEditing,
  saving,
  onStartKeyChange,
  onFetchModels,
  onPickModel,
}) => {
  const { t } = useTranslation();
  const isEdit = provider !== null;
  const showApiKey = !isLocal;
  const modelOptions = models.map((model) => ({
    value: model.id,
    label: model.name ? `${model.name} (${model.id})` : model.id,
  }));

  return (
    <>
      <Form.Item
        name="name"
        label={t("settings.provider.field.name.label")}
        rules={[
          {
            required: true,
            whitespace: true,
            message: t("settings.provider.field.name.required"),
          },
        ]}
      >
        <Input
          placeholder={
            preset
              ? translateKey(preset.label)
              : t("settings.provider.field.name.placeholder")
          }
          disabled={saving}
        />
      </Form.Item>

      <Form.Item
        name="baseUrl"
        label={t("settings.provider.field.base_url.label")}
        rules={[
          {
            required: true,
            whitespace: true,
            message: t("settings.provider.field.base_url.required"),
          },
        ]}
        extra={isLocal ? t("settings.provider.description.local") : undefined}
      >
        <Input
          placeholder={
            preset ? preset.defaultBaseUrl : "https://api.example.com/v1"
          }
          disabled={saving}
        />
      </Form.Item>

      {showApiKey && isEdit && !keyEditing && (
        <Form.Item label={t("settings.provider.field.api_key.label")}>
          <Space.Compact style={{ width: "100%" }}>
            <Input
              value={
                provider.apiKeyMasked ||
                t("settings.provider.field.api_key.missing")
              }
              disabled
            />
            <Button onClick={onStartKeyChange} disabled={saving}>
              {t("settings.provider.field.api_key.change")}
            </Button>
          </Space.Compact>
        </Form.Item>
      )}

      {showApiKey && (!isEdit || keyEditing) && (
        <Form.Item
          name="apiKey"
          label={t("settings.provider.field.api_key.label")}
          rules={[
            {
              required: true,
              whitespace: true,
              message: t("settings.provider.field.api_key.required"),
            },
          ]}
          extra={t("settings.provider.field.api_key.encrypted_hint")}
        >
          <Input.Password
            placeholder={keyPlaceholder ?? "sk-..."}
            disabled={saving}
          />
        </Form.Item>
      )}

      <Form.Item
        label={t("settings.provider.field.default_model.label")}
        extra={
          models.length === 0
            ? t("settings.provider.field.models_empty")
            : undefined
        }
      >
        <Space.Compact style={{ width: "100%" }}>
          <Form.Item name="defaultModel" noStyle>
            <Select
              showSearch={{ optionFilterProp: "label" }}
              allowClear
              options={modelOptions}
              placeholder={t(
                "settings.provider.field.default_model.placeholder",
              )}
              disabled={saving}
              style={{ flex: 1, minWidth: 200 }}
            />
          </Form.Item>
          <Button
            loading={fetchingModels}
            onClick={onFetchModels}
            disabled={saving}
          >
            {t("settings.provider.field.fetch_models")}
          </Button>
        </Space.Compact>
      </Form.Item>

      {models.length > 0 && (
        <div className="provider-model-list">
          {models.slice(0, 20).map((model) => (
            <button
              key={model.id}
              type="button"
              className="provider-model-item"
              onClick={() => onPickModel(model.id)}
            >
              <span className="provider-model-name">
                {model.name || model.id}
              </span>
              <span className="provider-model-id">{model.id}</span>
              {capabilityKeys(model).map((cap) => (
                <span
                  key={cap.key}
                  className="provider-model-capability"
                  style={cap.muted ? { opacity: 0.6 } : undefined}
                >
                  {translateKey(
                    `settings.provider.field.capability.${cap.key}`,
                  )}
                </span>
              ))}
            </button>
          ))}
          {models.length > 20 && (
            <Typography.Text
              type="secondary"
              style={{ fontSize: 11, display: "block", padding: "4px 8px" }}
            >
              {t("settings.provider.field.models_more", {
                count: models.length - 20,
              })}
            </Typography.Text>
          )}
        </div>
      )}

      {(showType || isEdit) && (
        <>
          <Divider style={{ margin: "20px 0 12px" }} />
          <Typography.Text
            type="secondary"
            style={{
              display: "block",
              fontSize: 12,
              fontWeight: 500,
              marginBottom: 8,
            }}
          >
            {t("settings.provider.section.advanced")}
          </Typography.Text>
          {showType ? (
            <Form.Item
              name="type"
              label={t("settings.provider.field.type.label")}
              extra={t("settings.provider.field.type.default_hint", {
                type: customType,
              })}
            >
              <Input
                placeholder={t("settings.provider.field.type.placeholder")}
                disabled={saving}
              />
            </Form.Item>
          ) : (
            <Form.Item label={t("settings.provider.field.type.label")}>
              <Input value={provider?.type ?? ""} disabled />
            </Form.Item>
          )}
        </>
      )}
    </>
  );
};
