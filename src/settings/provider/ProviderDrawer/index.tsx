import React, { useCallback } from "react";
import { Alert, App, Button, Drawer, Form } from "antd";
import { useTranslation } from "react-i18next";

import { translateKey } from "@/i18n";
import { getProviderFormatLabel } from "../../core/provider/providerFormatRegistry";
import {
  getApiFormatByType,
  getFormatCustomType,
  getFormatInfo,
} from "../../core/provider/providerLookup";
import { useSettingMessage } from "../../shared/useSettingMessage";
import type {
  ApiFormat,
  Provider,
  ProviderInput,
  ProviderPreset,
} from "../types";
import { FormatTag } from "../FormatTag";
import { ProviderFormFields } from "./sections";
import { useProviderForm } from "./useProviderForm";

interface ProviderDrawerProps {
  open: boolean;
  provider: Provider | null;
  preset: ProviderPreset | null;
  customFormat: ApiFormat | null;
  onClose: () => void;
  onSubmit: (input: ProviderInput) => Promise<void>;
}

export const ProviderDrawer: React.FC<ProviderDrawerProps> = ({
  open,
  provider,
  preset,
  customFormat,
  onClose,
  onSubmit,
}) => {
  const { t } = useTranslation();
  const msg = useSettingMessage();
  const { modal } = App.useApp();

  const effectiveFormat: ApiFormat = provider
    ? getApiFormatByType(provider.type)
    : (preset?.format ?? customFormat ?? "openai");
  const formatInfo = getFormatInfo(effectiveFormat);
  const isLocal = effectiveFormat === "local";
  const customType = getFormatCustomType(effectiveFormat);
  const showType = !provider && !preset;
  const tagType = provider ? provider.type : preset ? preset.slug : customType;

  const {
    form,
    initialValues,
    saving,
    fetchingModels,
    error,
    models,
    keyEditing,
    dirty,
    startKeyChange,
    fetchModels,
    handleSave: saveForm,
    refreshDirty,
    pickModel,
  } = useProviderForm({ open, provider, preset, customFormat, onSubmit });

  const handleSave = useCallback(async () => {
    if (await saveForm()) {
      msg.success("settings.provider.saved");
      onClose();
    }
  }, [saveForm, msg, onClose]);

  const handleClose = useCallback(() => {
    if (saving) return;
    if (dirty) {
      modal.confirm({
        title: t("settings.provider.unsaved.title"),
        content: t("settings.provider.unsaved.content"),
        okText: t("settings.provider.unsaved.ok"),
        okButtonProps: { danger: true },
        onOk: onClose,
      });
      return;
    }
    onClose();
  }, [saving, dirty, modal, t, onClose]);

  const title = provider
    ? t("settings.provider.edit_title", { name: provider.name })
    : preset
      ? t("settings.provider.connect_title", {
          name: translateKey(preset.label),
        })
      : t("settings.provider.add_custom_title", {
          format: translateKey(getProviderFormatLabel(effectiveFormat)),
        });

  return (
    <Drawer
      open={open}
      size={520}
      destroyOnHidden
      onClose={handleClose}
      mask={{ closable: !saving }}
      keyboard={!saving}
      title={
        <span style={{ display: "inline-flex", alignItems: "center", gap: 8 }}>
          <FormatTag type={tagType} size="small" />
          {title}
          {dirty && (
            <span className="provider-unsaved">
              {t("settings.provider.unsaved.badge")}
            </span>
          )}
        </span>
      }
      extra={
        <Button
          type="primary"
          loading={saving}
          onClick={() => void handleSave()}
        >
          {t("common.actions.save")}
        </Button>
      }
    >
      {error && (
        <Alert
          type="error"
          showIcon
          title={error}
          style={{ marginBottom: 16 }}
        />
      )}
      <Form
        form={form}
        layout="vertical"
        initialValues={initialValues}
        onValuesChange={refreshDirty}
      >
        <ProviderFormFields
          provider={provider}
          preset={preset}
          isLocal={isLocal}
          showType={showType}
          customType={customType}
          keyPlaceholder={formatInfo?.keyPlaceholder}
          models={models}
          fetchingModels={fetchingModels}
          keyEditing={keyEditing}
          saving={saving}
          onStartKeyChange={startKeyChange}
          onFetchModels={() => void fetchModels()}
          onPickModel={pickModel}
        />
      </Form>
    </Drawer>
  );
};
