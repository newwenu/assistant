import React, { useEffect, useState } from "react";
import { Button, Empty, Input, Modal, Typography } from "antd";
import { PlusOutlined, SearchOutlined } from "@ant-design/icons";
import { useTranslation } from "react-i18next";

import { translateKey } from "@/i18n";
import type { ApiFormat, ProviderPreset } from "./types";
import { getAllProviderFormats } from "../core/provider/providerFormatRegistry";
import {
  getPresetsByFormat,
  type ProviderPresetDef,
} from "../core/provider/providerPresetRegistry";

interface AddProviderDialogProps {
  open: boolean;
  onClose: () => void;
  onPickPreset: (preset: ProviderPreset) => void;
  onAddCustom: (format: ApiFormat) => void;
}

interface FormatGroup {
  format: ApiFormat;
  label: string;
  description: string;
  presets: ProviderPresetDef[];
  customLabel: string;
  customDetail: string;
  showCustom: boolean;
}

function hostOf(baseUrl: string): string {
  return baseUrl.replace(/^https?:\/\//, "").split("/")[0];
}

function includesQuery(values: string[], query: string): boolean {
  return values.some((value) => value.toLowerCase().includes(query));
}

function buildGroups(query: string): FormatGroup[] {
  const built = getAllProviderFormats().map((fmt) => {
    const label = translateKey(fmt.label);
    const description = translateKey(fmt.description);
    const customLabel = translateKey("settings.provider.custom_format", {
      format: label,
    });
    const customDetail = translateKey(
      "settings.provider.custom_format_detail",
      { format: label },
    );
    const presets = getPresetsByFormat(fmt.id);
    if (!query) {
      return {
        format: fmt.id as ApiFormat,
        label,
        description,
        presets,
        customLabel,
        customDetail,
        showCustom: true,
      };
    }
    return {
      format: fmt.id as ApiFormat,
      label,
      description,
      presets: presets.filter((preset) =>
        includesQuery(
          [
            translateKey(preset.label),
            preset.slug,
            preset.defaultBaseUrl,
            hostOf(preset.defaultBaseUrl),
            label,
          ],
          query,
        ),
      ),
      customLabel,
      customDetail,
      showCustom: includesQuery([customLabel, customDetail, label], query),
    };
  });
  return built.filter((group) => group.presets.length > 0 || group.showCustom);
}

export const AddProviderDialog: React.FC<AddProviderDialogProps> = ({
  open,
  onClose,
  onPickPreset,
  onAddCustom,
}) => {
  const { t } = useTranslation();
  const [searchQuery, setSearchQuery] = useState("");

  useEffect(() => {
    if (!open) setSearchQuery("");
  }, [open]);

  const groups = buildGroups(searchQuery.trim().toLowerCase());

  return (
    <Modal
      title={t("settings.provider.add_title")}
      open={open}
      onCancel={onClose}
      footer={null}
      width="var(--modal-width-select)"
      className="add-provider-dialog"
      styles={{
        body: {
          padding: 0,
          height: "min(60vh, 520px)",
          display: "flex",
          flexDirection: "column",
        },
      }}
    >
      <div className="add-provider-search">
        <Input
          autoFocus
          allowClear
          value={searchQuery}
          onChange={(e) => setSearchQuery(e.target.value)}
          prefix={<SearchOutlined />}
          placeholder={t("settings.provider.select_search_placeholder")}
        />
      </div>

      <div className="add-provider-scroll">
        {groups.length === 0 ? (
          <Empty
            image={Empty.PRESENTED_IMAGE_SIMPLE}
            description={t("settings.provider.select_empty_search", {
              query: searchQuery,
            })}
            style={{ marginTop: 48 }}
          >
            <Button onClick={() => setSearchQuery("")}>
              {t("settings.provider.clear_search")}
            </Button>
          </Empty>
        ) : (
          groups.map((group) => (
            <div key={group.format} className="add-provider-section">
              <Typography.Text
                type="secondary"
                className="add-provider-section-title"
              >
                {group.label}
                <span className="add-provider-section-desc">
                  {group.description}
                </span>
              </Typography.Text>
              <div className="add-provider-grid">
                {group.presets.map((preset) => (
                  <button
                    key={preset.slug}
                    type="button"
                    className="provider-tile"
                    onClick={() =>
                      onPickPreset({
                        slug: preset.slug,
                        label: translateKey(preset.label),
                        format: preset.format as ApiFormat,
                        defaultBaseUrl: preset.defaultBaseUrl,
                      })
                    }
                  >
                    <div className="provider-tile-info">
                      <span className="provider-tile-name">
                        {translateKey(preset.label)}
                      </span>
                      <span className="provider-tile-detail">
                        {hostOf(preset.defaultBaseUrl)}
                      </span>
                    </div>
                    <PlusOutlined className="provider-tile-icon" />
                  </button>
                ))}
                {group.showCustom && (
                  <button
                    type="button"
                    className="provider-tile provider-tile-custom"
                    onClick={() => onAddCustom(group.format)}
                  >
                    <div className="provider-tile-info">
                      <span className="provider-tile-name">
                        {group.customLabel}
                      </span>
                      <span className="provider-tile-detail">
                        {group.customDetail}
                      </span>
                    </div>
                    <PlusOutlined className="provider-tile-icon" />
                  </button>
                )}
              </div>
            </div>
          ))
        )}
      </div>
    </Modal>
  );
};
