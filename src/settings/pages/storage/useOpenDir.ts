import { useCallback, useRef, useState } from "react";
import { App } from "antd";
import { translateKey } from "@/i18n";
import { storageService } from "@/services/desktop/storageService";
import { errorDetailOf } from "./cleanupFlow";

export interface OpenDirHandle {
  openingKeys: ReadonlySet<string>;
  openDir: (key: string) => void;
}

export function useOpenDir(): OpenDirHandle {
  const { message } = App.useApp();
  const [openingKeys, setOpeningKeys] = useState<ReadonlySet<string>>(
    new Set(),
  );
  const activeRef = useRef<Set<string>>(new Set());

  const openDir = useCallback(
    (key: string): void => {
      if (activeRef.current.has(key)) return;
      activeRef.current.add(key);
      setOpeningKeys(new Set(activeRef.current));

      void (async (): Promise<void> => {
        try {
          const opened = await storageService.openStorageEntryDir(key);
          if (!opened) {
            message.warning(
              translateKey("settings.storage.entries.open_dir_unavailable"),
              4,
            );
          }
        } catch (raw) {
          const detail = errorDetailOf(raw);
          message.error(
            detail === null
              ? translateKey("settings.storage.entries.open_dir_failed_generic")
              : translateKey("settings.storage.entries.open_dir_failed", {
                  error: detail,
                }),
            4,
          );
        } finally {
          activeRef.current.delete(key);
          setOpeningKeys(new Set(activeRef.current));
        }
      })();
    },
    [message],
  );

  return { openingKeys, openDir };
}
