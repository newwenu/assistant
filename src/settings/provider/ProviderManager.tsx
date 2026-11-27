import React, {
  useCallback,
  useEffect,
  useMemo,
  useRef,
  useState,
} from "react";
import { Alert, Button, Empty, Modal, Skeleton } from "antd";
import { useTranslation } from "react-i18next";

import { translateKey } from "@/i18n";
import { useProviderStore } from "@/stores/providerStore";
import {
  API_FORMATS,
  getApiFormatByType,
} from "@/settings/core/provider/providerLookup";
import type {
  ApiFormat,
  Provider,
  ProviderInput,
  ProviderPreset,
} from "./types";
import { AddProviderDialog } from "./AddProviderDialog";
import { ProviderDrawer } from "./ProviderDrawer";
import { ProviderRow } from "./ProviderRow";
import { SettingsPageShell } from "../shared/layout/SettingsPageShell";
import {
  EntityListContent,
  ListHeaderActions,
  type SectionConfig,
} from "../shared/EntityListContent";
import { getProviderFormatLabel } from "../core/provider/providerFormatRegistry";
import { useSettingMessage } from "../shared/useSettingMessage";
import "./provider.css";

export const ProviderManager: React.FC = () => {
  const { t } = useTranslation();
  const msg = useSettingMessage();
  const [modal, modalContextHolder] = Modal.useModal();
  const providers = useProviderStore((s) => s.providers);
  const loading = useProviderStore((s) => s.loading);
  const providersError = useProviderStore((s) => s.providersError);
  const loadProviders = useProviderStore((s) => s.loadProviders);
  const saveProvider = useProviderStore((s) => s.saveProvider);
  const deleteProvider = useProviderStore((s) => s.deleteProvider);

  const [addDialogOpen, setAddDialogOpen] = useState(false);
  const [connectPreset, setConnectPreset] = useState<ProviderPreset | null>(
    null,
  );
  const [connectCustomFormat, setConnectCustomFormat] =
    useState<ApiFormat | null>(null);
  const [editProvider, setEditProvider] = useState<Provider | null>(null);
  const [drawerOpen, setDrawerOpen] = useState(false);
  const [searchQuery, setSearchQuery] = useState("");
  const [dismissedError, setDismissedError] = useState<string | null>(null);
  const triggerRef = useRef<HTMLElement | null>(null);

  useEffect(() => {
    void loadProviders();
  }, [loadProviders]);

  const query = searchQuery.trim().toLowerCase();

  const closeDrawer = useCallback(() => {
    setDrawerOpen(false);
    const trigger = triggerRef.current;
    triggerRef.current = null;
    if (trigger) window.setTimeout(() => trigger.focus(), 0);
  }, []);

  const handleAdd = useCallback(() => {
    setAddDialogOpen(true);
  }, []);

  const handlePickPreset = useCallback((preset: ProviderPreset) => {
    triggerRef.current = null;
    setAddDialogOpen(false);
    setConnectPreset(preset);
    setConnectCustomFormat(null);
    setEditProvider(null);
    setDrawerOpen(true);
  }, []);

  const handleAddCustom = useCallback((format: ApiFormat) => {
    triggerRef.current = null;
    setAddDialogOpen(false);
    setConnectPreset(null);
    setConnectCustomFormat(format);
    setEditProvider(null);
    setDrawerOpen(true);
  }, []);

  const handleEdit = useCallback((provider: Provider) => {
    const active = document.activeElement;
    triggerRef.current = active instanceof HTMLElement ? active : null;
    setConnectPreset(null);
    setConnectCustomFormat(null);
    setEditProvider(provider);
    setDrawerOpen(true);
  }, []);

  const handleDelete = useCallback(
    (provider: Provider) => {
      modal.confirm({
        title: t("settings.provider.confirm_delete.title", {
          name: provider.name,
        }),
        content: t("settings.provider.confirm_delete.content"),
        okButtonProps: { danger: true },
        onOk: async () => {
          try {
            await deleteProvider(provider.id);
          } catch (e) {
            msg.error("settings.provider.delete_failed", e);
          }
        },
      });
    },
    [modal, deleteProvider, t, msg],
  );

  const filtered = useMemo(() => {
    if (!query) return providers;
    return providers.filter((provider) => {
      const formatLabel = translateKey(
        getProviderFormatLabel(getApiFormatByType(provider.type)),
      ).toLowerCase();
      return (
        provider.name.toLowerCase().includes(query) ||
        provider.baseUrl.toLowerCase().includes(query) ||
        (provider.defaultModel ?? "").toLowerCase().includes(query) ||
        formatLabel.includes(query)
      );
    });
  }, [providers, query]);

  const sections: SectionConfig<Provider>[] = useMemo(() => {
    const byFormat = new Map<ApiFormat, Provider[]>();
    for (const provider of filtered) {
      const format = getApiFormatByType(provider.type);
      const list = byFormat.get(format) ?? [];
      list.push(provider);
      byFormat.set(format, list);
    }
    return API_FORMATS.filter(
      (format) => (byFormat.get(format.format)?.length ?? 0) > 0,
    ).map((format) => ({
      label: translateKey(getProviderFormatLabel(format.format)),
      items: byFormat.get(format.format)!,
      renderRow: (provider: Provider) => (
        <ProviderRow
          key={provider.id}
          provider={provider}
          onEdit={handleEdit}
          onDelete={handleDelete}
        />
      ),
    }));
  }, [filtered, handleEdit, handleDelete]);

  const reloadError =
    providers.length > 0 && providersError && dismissedError !== providersError;

  const renderList = () => {
    if (providers.length === 0 && loading) {
      return <Skeleton active title={false} paragraph={{ rows: 4 }} />;
    }
    if (providers.length === 0) {
      if (providersError) {
        return (
          <Alert
            type="error"
            showIcon
            title={providersError}
            action={
              <Button size="small" onClick={() => void loadProviders()}>
                {t("common.actions.retry")}
              </Button>
            }
          />
        );
      }
      return (
        <Empty description={t("settings.provider.empty")}>
          <Button type="primary" onClick={handleAdd}>
            {t("settings.provider.add")}
          </Button>
        </Empty>
      );
    }
    if (filtered.length === 0) {
      return (
        <Empty
          image={Empty.PRESENTED_IMAGE_SIMPLE}
          description={t("settings.provider.empty_search", {
            query: searchQuery,
          })}
        >
          <Button onClick={() => setSearchQuery("")}>
            {t("settings.provider.clear_search")}
          </Button>
        </Empty>
      );
    }
    return (
      <EntityListContent
        items={filtered}
        sections={sections}
        emptyDescription={t("settings.provider.empty")}
      />
    );
  };

  return (
    <>
      {modalContextHolder}
      <SettingsPageShell
        wide
        extra={
          <ListHeaderActions
            searchQuery={searchQuery}
            onSearchChange={setSearchQuery}
            addLabel={t("settings.provider.add")}
            onAdd={handleAdd}
          />
        }
      >
        {reloadError && (
          <Alert
            type="warning"
            showIcon
            closable={{ onClose: () => setDismissedError(providersError) }}
            title={providersError}
            style={{ marginBottom: 16 }}
            action={
              <Button
                size="small"
                onClick={() => {
                  setDismissedError(null);
                  void loadProviders();
                }}
              >
                {t("common.actions.retry")}
              </Button>
            }
          />
        )}
        {renderList()}

        <AddProviderDialog
          open={addDialogOpen}
          onClose={() => setAddDialogOpen(false)}
          onPickPreset={handlePickPreset}
          onAddCustom={handleAddCustom}
        />

        <ProviderDrawer
          open={drawerOpen}
          provider={editProvider}
          preset={connectPreset}
          customFormat={connectCustomFormat}
          onClose={closeDrawer}
          onSubmit={async (input: ProviderInput) => {
            await saveProvider(input);
          }}
        />
      </SettingsPageShell>
    </>
  );
};
