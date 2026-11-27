import React from "react";
import { Button, Empty, Spin } from "antd";
import { useTranslation } from "react-i18next";
import { AttachmentBlock } from "./AttachmentBlock";
import { EntryBlock } from "./EntryBlock";
import { ResidualSection } from "./ResidualSection";
import { SnapshotToolbar } from "./SnapshotToolbar";
import { useStorageSnapshot } from "./useStorageSnapshot";
import "./storage.css";

export const StorageContent: React.FC = () => {
  const { t } = useTranslation();
  const snapshot = useStorageSnapshot();

  const { snapshot: breakdown, phase, error } = snapshot;

  if (breakdown === null) {
    return (
      <>
        {phase === "initial" && error === null ? (
          <div className="resource-loading">
            <Spin />
          </div>
        ) : (
          <Empty
            image={Empty.PRESENTED_IMAGE_SIMPLE}
            description={
              <div className="resource-load-error">
                <span>{t("settings.storage.common.load_failed")}</span>
                {error !== null && (
                  <span className="resource-load-error-detail">{error}</span>
                )}
              </div>
            }
          >
            <Button size="small" onClick={snapshot.retry}>
              {t("settings.storage.common.retry")}
            </Button>
          </Empty>
        )}
      </>
    );
  }

  return (
    <>
      <SnapshotToolbar
        sampledAt={breakdown.sampledAt}
        refreshing={phase === "refreshing"}
        error={error}
        onRefresh={snapshot.refresh}
      />

      <AttachmentBlock
        breakdown={breakdown}
        onDelete={snapshot.deleteAttachments}
      />

      <EntryBlock entries={breakdown.entries} onFinished={snapshot.refresh} />

      <ResidualSection
        inventory={breakdown.inventory}
        onScan={snapshot.scanInventory}
      />
    </>
  );
};
