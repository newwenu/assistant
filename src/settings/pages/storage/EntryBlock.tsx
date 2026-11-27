import React, { useCallback, useMemo, useState } from "react";
import { useTranslation } from "react-i18next";
import type { StorageEntryDto } from "@/types/protocol.contract";
import { entryManageView, entryRowView } from "./entryView";
import { EntryTable } from "./EntryTable";
import { EntryManageDialog } from "./EntryManageDialog";
import { CleanupDialog } from "./CleanupDialog";
import { useCleanup } from "./useCleanup";
import { useOpenDir } from "./useOpenDir";

interface EntryBlockProps {
  entries: StorageEntryDto[];
  onFinished: () => void;
}

export const EntryBlock: React.FC<EntryBlockProps> = ({
  entries,
  onFinished,
}) => {
  const { t } = useTranslation();
  const cleanup = useCleanup(onFinished);
  const { openingKeys, openDir: openDirOf } = useOpenDir();
  const [manageKey, setManageKey] = useState<string | null>(null);

  const rows = useMemo(() => entries.map(entryRowView), [entries]);
  const cleanupBusy =
    cleanup.state.phase === "planning" || cleanup.state.phase === "executing";

  const manageEntry = useMemo(
    () =>
      manageKey === null
        ? null
        : (entries.find((entry) => entry.key === manageKey) ?? null),
    [entries, manageKey],
  );

  const manageView = useMemo(
    () => (manageEntry === null ? null : entryManageView(manageEntry)),
    [manageEntry],
  );

  const openManage = useCallback((key: string) => {
    setManageKey(key);
  }, []);

  const closeManage = useCallback(() => {
    setManageKey(null);
  }, []);

  const handleOpenDir = useCallback(() => {
    if (manageEntry === null) return;
    openDirOf(manageEntry.key);
  }, [manageEntry, openDirOf]);

  const handleCleanup = useCallback(() => {
    if (manageEntry === null) return;
    setManageKey(null);
    cleanup.requestCleanup(manageEntry.key, manageEntry.reclaim.action);
  }, [manageEntry, cleanup]);

  return (
    <section className="storage-section">
      <div className="storage-section-head">
        <div className="storage-section-head-main">
          <span className="storage-section-title">
            {t("settings.storage.entries.title")}
          </span>
          <span className="storage-section-hint">
            {t("settings.storage.entries.hint")}
          </span>
        </div>
      </div>

      <EntryTable rows={rows} entries={entries} onManage={openManage} />

      <EntryManageDialog
        open={manageKey !== null}
        view={manageView}
        cleanupBusy={cleanupBusy}
        opening={manageKey !== null && openingKeys.has(manageKey)}
        onClose={closeManage}
        onOpenDir={handleOpenDir}
        onCleanup={handleCleanup}
      />

      <CleanupDialog
        open={cleanup.dialogOpen}
        state={cleanup.state}
        canExecute={cleanup.canExecute}
        onConfirm={cleanup.confirm}
        onCancel={cleanup.cancel}
        onTypedKey={cleanup.setTypedKey}
      />
    </section>
  );
};
