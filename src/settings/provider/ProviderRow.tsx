import React from "react";
import { Button, Typography } from "antd";
import { DeleteOutlined, EditOutlined } from "@ant-design/icons";
import { useTranslation } from "react-i18next";

import type { Provider } from "./types";
import { FormatTag } from "./FormatTag";

interface ProviderRowProps {
  provider: Provider;
  onEdit: (provider: Provider) => void;
  onDelete: (provider: Provider) => void;
}

function endpointHost(baseUrl: string): string {
  const host = baseUrl.replace(/^https?:\/\//i, "").split("/")[0];
  return host || "—";
}

export const ProviderRow: React.FC<ProviderRowProps> = ({
  provider,
  onEdit,
  onDelete,
}) => {
  const { t } = useTranslation();
  const keyState = provider.apiKeyMasked
    ? t("settings.provider.row.key_configured")
    : t("settings.provider.row.key_missing");

  return (
    <div className="entity-list-row">
      <button
        type="button"
        className="entity-list-row-main"
        onClick={() => onEdit(provider)}
      >
        <Typography.Text strong className="entity-list-row-name">
          {provider.name}
        </Typography.Text>
        <FormatTag type={provider.type} size="small" />
        <span className="entity-list-row-detail">
          {endpointHost(provider.baseUrl)}
        </span>
        <span className="entity-list-row-detail">
          {provider.defaultModel || "—"}
        </span>
        <span className="provider-row-key">{keyState}</span>
        <span className="entity-list-row-model">
          {t("settings.provider.row.models_count", {
            count: provider.models.length,
          })}
        </span>
      </button>
      <div className="provider-row-actions">
        <Button
          type="text"
          size="small"
          icon={<EditOutlined />}
          aria-label={t("common.actions.edit")}
          onClick={() => onEdit(provider)}
        />
        <Button
          type="text"
          size="small"
          danger
          icon={<DeleteOutlined />}
          aria-label={t("common.actions.delete")}
          onClick={() => onDelete(provider)}
        />
      </div>
    </div>
  );
};
