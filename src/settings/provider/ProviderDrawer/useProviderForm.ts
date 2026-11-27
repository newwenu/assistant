import { useCallback, useEffect, useMemo, useState } from "react";
import { Form } from "antd";
import type { FormInstance } from "antd";

import { translateKey } from "@/i18n";
import { providerService } from "@/services/providerService";
import {
  formatNeedsApiKey,
  getFormatCustomType,
} from "../../core/provider/providerLookup";
import { useSettingMessage } from "../../shared/useSettingMessage";
import type {
  ApiFormat,
  ModelConfig,
  Provider,
  ProviderInput,
  ProviderPreset,
} from "../types";

export interface ProviderFormValues {
  name: string;
  type: string;
  baseUrl: string;
  apiKey: string;
  defaultModel: string;
}

interface UseProviderFormOptions {
  open: boolean;
  provider: Provider | null;
  preset: ProviderPreset | null;
  customFormat: ApiFormat | null;
  onSubmit: (input: ProviderInput) => Promise<void>;
}

export interface ProviderFormApi {
  form: FormInstance<ProviderFormValues>;
  initialValues: ProviderFormValues;
  saving: boolean;
  fetchingModels: boolean;
  error: string | null;
  models: ModelConfig[];
  keyEditing: boolean;
  dirty: boolean;
  startKeyChange: () => void;
  fetchModels: () => Promise<void>;
  handleSave: () => Promise<boolean>;
  refreshDirty: () => void;
  pickModel: (id: string) => void;
}

function modelIds(models: ModelConfig[]): string {
  return models.map((model) => model.id).join("|");
}

export function useProviderForm({
  open,
  provider,
  preset,
  customFormat,
  onSubmit,
}: UseProviderFormOptions): ProviderFormApi {
  const [form] = Form.useForm<ProviderFormValues>();
  const msg = useSettingMessage();
  const [saving, setSaving] = useState(false);
  const [fetchingModels, setFetchingModels] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [fetchedModels, setFetchedModels] = useState<{
    source: string;
    list: ModelConfig[];
  } | null>(null);
  const [keyEditing, setKeyEditing] = useState(false);
  const [dirty, setDirty] = useState(false);

  const sourceKey = provider
    ? `edit:${provider.id}`
    : preset
      ? `preset:${preset.slug}`
      : customFormat
        ? `custom:${customFormat}`
        : "new";

  const initialValues = useMemo<ProviderFormValues>(() => {
    if (provider) {
      return {
        name: provider.name,
        type: provider.type,
        baseUrl: provider.baseUrl,
        apiKey: "",
        defaultModel: provider.defaultModel ?? "",
      };
    }
    return {
      name: preset ? translateKey(preset.label) : "",
      type:
        preset?.slug ?? (customFormat ? getFormatCustomType(customFormat) : ""),
      baseUrl: preset?.defaultBaseUrl ?? "",
      apiKey: "",
      defaultModel: "",
    };
  }, [provider, preset, customFormat]);

  const models = useMemo(
    () =>
      fetchedModels?.source === sourceKey
        ? fetchedModels.list
        : (provider?.models ?? []),
    [fetchedModels, sourceKey, provider],
  );

  useEffect(() => {
    if (!open) return;
    form.resetFields();
    form.setFieldsValue(initialValues);
    setError(null);
    setKeyEditing(false);
    setFetchedModels(null);
    setDirty(false);
  }, [open, sourceKey, form, initialValues]);

  const computeDirty = useCallback(
    (keyEditingOverride?: boolean): boolean => {
      const keyEd = !provider || (keyEditingOverride ?? keyEditing);
      const values = form.getFieldsValue(true) as Partial<ProviderFormValues>;
      const apiKey = keyEd ? (values.apiKey ?? "") : "";
      return (
        (values.name ?? "") !== initialValues.name ||
        (values.type ?? "") !== initialValues.type ||
        (values.baseUrl ?? "") !== initialValues.baseUrl ||
        (values.defaultModel ?? "") !== initialValues.defaultModel ||
        apiKey.length > 0 ||
        modelIds(models) !== modelIds(provider?.models ?? [])
      );
    },
    [form, keyEditing, initialValues, models, provider],
  );

  const refreshDirty = useCallback(() => {
    setDirty(computeDirty());
  }, [computeDirty]);

  const startKeyChange = useCallback(() => {
    setKeyEditing(true);
    setDirty(computeDirty(true));
  }, [computeDirty]);

  const pickModel = useCallback(
    (id: string) => {
      form.setFieldValue("defaultModel", id);
      setDirty(computeDirty());
    },
    [form, computeDirty],
  );

  const fetchModels = useCallback(async () => {
    const values = form.getFieldsValue(true) as Partial<ProviderFormValues>;
    const baseUrl = values.baseUrl || preset?.defaultBaseUrl || "";
    const apiKey = !provider || keyEditing ? (values.apiKey ?? "") : "";
    setFetchingModels(true);
    try {
      let list: ModelConfig[];
      if (provider) {
        list = apiKey
          ? await providerService.previewModels(provider.type, baseUrl, apiKey)
          : await providerService.listModels(provider.id);
      } else {
        const type =
          preset?.slug ??
          (values.type || getFormatCustomType(customFormat ?? "openai"));
        if (formatNeedsApiKey(type) && !apiKey) {
          msg.warning("settings.provider.field.api_key.required_first");
          return;
        }
        list = await providerService.previewModels(type, baseUrl, apiKey);
      }
      setFetchedModels({ source: sourceKey, list });
      if (modelIds(list) !== modelIds(provider?.models ?? [])) {
        setDirty(true);
      }
      msg.success("settings.provider.field.models_fetched", {
        count: list.length,
      });
    } catch (e) {
      msg.error("settings.provider.field.models_fetch_failed", e);
    } finally {
      setFetchingModels(false);
    }
  }, [form, provider, preset, customFormat, keyEditing, msg, sourceKey]);

  const handleSave = useCallback(async (): Promise<boolean> => {
    try {
      await form.validateFields();
    } catch {
      return false;
    }

    const values = form.getFieldsValue(true) as ProviderFormValues;
    const type = provider
      ? provider.type
      : preset
        ? preset.slug
        : values.type || getFormatCustomType(customFormat ?? "openai");
    const baseUrl = values.baseUrl || (preset ? preset.defaultBaseUrl : "");
    const apiKey = !provider || keyEditing ? (values.apiKey ?? "") : "";
    const input: ProviderInput = {
      id: provider?.id ?? "",
      name: values.name || (preset ? translateKey(preset.label) : ""),
      type,
      baseUrl,
      apiKey,
      apiKeyChanged: !provider || apiKey.length > 0,
      models,
      defaultModel: values.defaultModel ?? "",
    };

    setSaving(true);
    setError(null);
    try {
      await onSubmit(input);
      return true;
    } catch (e) {
      setError(
        translateKey("settings.provider.save_failed", {
          error: e instanceof Error ? e.message : String(e),
        }),
      );
      return false;
    } finally {
      setSaving(false);
    }
  }, [form, provider, preset, customFormat, keyEditing, models, onSubmit]);

  return {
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
    handleSave,
    refreshDirty,
    pickModel,
  };
}
