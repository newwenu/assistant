import React, { useMemo, useState } from "react";
import { Button, Tag, Tooltip } from "antd";
import {
  DownOutlined,
  InfoCircleOutlined,
  RightOutlined,
} from "@ant-design/icons";
import { useTranslation } from "react-i18next";
import type { StorageEntryDto } from "@/types/protocol.contract";
import {
  ENTRY_COLUMN_LABEL_KEYS,
  ENTRY_COLUMN_ORDER,
  ENTRY_GRID_TEMPLATE,
  ENTRY_ROW_GAP_PX,
  ENTRY_ROW_PADDING_X_PX,
  buildBlocks,
} from "./entryColumns";
import type { EntryRowView } from "./entryView";
import { countText, type TagTone } from "./format";
import { groupNameText } from "./lexicon";

interface EntryTableProps {
  rows: EntryRowView[];
  entries: StorageEntryDto[];
  onManage: (key: string) => void;
}

type EntryTableVars = React.CSSProperties &
  Record<"--storage-entry-gap" | "--storage-entry-pad-x", string>;

const ENTRY_TABLE_VARS: EntryTableVars = {
  "--storage-entry-gap": `${ENTRY_ROW_GAP_PX}px`,
  "--storage-entry-pad-x": `${ENTRY_ROW_PADDING_X_PX}px`,
};

export const EntryTable: React.FC<EntryTableProps> = ({
  rows,
  entries,
  onManage,
}) => {
  const { t } = useTranslation();
  const [collapsedGroups, setCollapsedGroups] = useState<Set<string>>(
    new Set(),
  );

  const blocks = useMemo(() => buildBlocks(rows), [rows]);

  const entryByKey = useMemo((): Map<string, StorageEntryDto> => {
    const map = new Map<string, StorageEntryDto>();
    for (const entry of entries) map.set(entry.key, entry);
    return map;
  }, [entries]);

  const toggleGroup = (group: string): void => {
    setCollapsedGroups((prev) => {
      const next = new Set(prev);
      if (next.has(group)) next.delete(group);
      else next.add(group);
      return next;
    });
  };

  const renderRow = (row: EntryRowView): React.ReactNode => {
    const missing = entryByKey.get(row.key) === undefined;

    return (
      <div key={row.key} className="storage-entry-item">
        <div className="storage-entry-row">
          <span className="storage-entry-name">
            <span className="storage-entry-title">{row.name}</span>
          </span>

          <div className="storage-entry-cell is-num">
            <span className="storage-entry-size-line">
              <span className="storage-entry-size">{row.sizeText}</span>
              {row.availabilityBadge !== null && (
                <Tooltip
                  title={row.availabilityBadge.reason}
                  mouseEnterDelay={0.4}
                >
                  <InfoCircleOutlined
                    className="storage-entry-reason-icon"
                    style={{ color: badgeColor(row.availabilityBadge.tone) }}
                  />
                </Tooltip>
              )}
            </span>
            {row.countText !== null && (
              <span className="storage-entry-meta">{row.countText}</span>
            )}
          </div>

          <div className="storage-entry-cell">
            {row.policyChips.length > 2 ? (
              <Tooltip
                title={row.policyChips.join(" · ")}
                mouseEnterDelay={0.4}
              >
                <span className="storage-entry-chips">
                  {row.policyChips.slice(0, 2).map((chip) => (
                    <Tag key={chip}>{chip}</Tag>
                  ))}
                  <Tag>+{row.policyChips.length - 2}</Tag>
                </span>
              </Tooltip>
            ) : (
              <span className="storage-entry-chips">
                {row.policyChips.map((chip) => (
                  <Tag key={chip}>{chip}</Tag>
                ))}
              </span>
            )}
          </div>

          <div className="storage-entry-cleanup">
            <Button
              type="text"
              size="small"
              disabled={missing}
              onClick={() => onManage(row.key)}
            >
              {t("settings.storage.entries.manage_button")}
            </Button>
          </div>
        </div>
      </div>
    );
  };

  return (
    <div
      className="storage-entry-table"
      style={{
        ...ENTRY_TABLE_VARS,
        gridTemplateColumns: ENTRY_GRID_TEMPLATE,
      }}
    >
      <div className="storage-entry-header">
        {ENTRY_COLUMN_ORDER.map((column) => (
          <div
            key={column}
            className={
              column === "size"
                ? "storage-entry-col is-num"
                : "storage-entry-col"
            }
          >
            {t(ENTRY_COLUMN_LABEL_KEYS[column])}
          </div>
        ))}
      </div>

      {blocks.map((block) => {
        const group = block.group;
        if (group === null) {
          return renderRow(block.rows[0]);
        }

        const collapsed = collapsedGroups.has(group);
        return (
          <div key={group} className="storage-entry-group-wrap">
            <div
              className="storage-entry-group"
              onClick={() => toggleGroup(group)}
            >
              <span className="storage-entry-group-arrow">
                {collapsed ? <RightOutlined /> : <DownOutlined />}
              </span>
              <span className="storage-entry-group-label">
                {groupNameText(group)}
              </span>
              <span className="storage-entry-group-count">
                {countText(block.rows.length)}
              </span>
            </div>

            {!collapsed && block.rows.map(renderRow)}
          </div>
        );
      })}
    </div>
  );
};

function badgeColor(tone: TagTone) {
  switch (tone) {
    case "warning":
      return "var(--color-warning)";
    case "error":
      return "var(--color-error)";
    default:
      return "var(--color-text-tertiary)";
  }
}
