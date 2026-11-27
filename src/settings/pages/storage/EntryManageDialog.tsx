import React, { useEffect, useRef } from "react";
import { Button, Modal } from "antd";
import {
  DeleteOutlined,
  FolderOpenOutlined,
  SafetyOutlined,
} from "@ant-design/icons";
import { useTranslation } from "react-i18next";
import type { EntryManageView } from "./entryView";
import { EntryDetail } from "./EntryDetail";

interface EntryManageDialogProps {
  open: boolean;
  view: EntryManageView | null;
  cleanupBusy: boolean;
  opening: boolean;
  onClose: () => void;
  onOpenDir: () => void;
  onCleanup: () => void;
}

const DETAIL_ID = "storage-entry-manage-detail";

export const EntryManageDialog: React.FC<EntryManageDialogProps> = ({
  open,
  view,
  cleanupBusy,
  opening,
  onClose,
  onOpenDir,
  onCleanup,
}) => {
  const { t } = useTranslation();

  const triggerRef = useRef<HTMLElement | null>(null);
  const wasOpenRef = useRef(false);

  useEffect(() => {
    if (open && !wasOpenRef.current) {
      const active = document.activeElement;
      triggerRef.current = active instanceof HTMLElement ? active : null;
    }
    if (!open && wasOpenRef.current) {
      triggerRef.current?.focus();
      triggerRef.current = null;
    }
    wasOpenRef.current = open;
  }, [open]);

  const cleanup = view === null ? null : view.cleanup;
  const reason =
    cleanup !== null && cleanup.kind === "button" ? cleanup.reason : null;

  return (
    <Modal
      open={open}
      title={view?.name}
      width={520}
      onCancel={onClose}
      footer={null}
      destroyOnHidden
    >
      {view !== null && (
        <div className="storage-entry-manage">
          <EntryDetail id={DETAIL_ID} detail={view.detail} />

          <div className="storage-entry-manage-actions">
            {view.canOpenDir && (
              <Button
                icon={<FolderOpenOutlined />}
                loading={opening}
                onClick={onOpenDir}
              >
                {t("settings.storage.entries.open_dir_button")}
              </Button>
            )}
            {cleanup !== null && cleanup.kind === "button" && (
              <Button
                danger
                disabled={cleanup.disabled || cleanupBusy}
                icon={
                  cleanup.strongConfirm ? (
                    <SafetyOutlined />
                  ) : (
                    <DeleteOutlined />
                  )
                }
                onClick={onCleanup}
              >
                {t("settings.storage.entries.cleanup_button")}
              </Button>
            )}
          </div>

          {reason !== null && (
            <p className="storage-entry-manage-hint">{reason}</p>
          )}
          {view.cleanupHint !== null && (
            <p className="storage-entry-manage-hint">{view.cleanupHint}</p>
          )}
        </div>
      )}
    </Modal>
  );
};
