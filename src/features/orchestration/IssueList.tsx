import { AimOutlined, CloseOutlined, CopyOutlined } from "@ant-design/icons";
import { App, Button, Tooltip } from "antd";
import { useCallback } from "react";
import { useTranslation } from "react-i18next";
import { createLogger } from "@/services/system/logger";
import { ISSUE_HINT_KEYS, type IssueEntry, type IssueRow } from "./issues";
import styles from "./orchestration.module.css";

const log = createLogger("orchestrationIssueList");

export interface IssueListProps {
  rows: readonly IssueRow[];
  /** 当前已定位的列表项：再点一次同一项即取消选中。 */
  activeKey: string | null;
  /** 点击列表项：平移视口到对应元素并选中；点已选中项则取消（I69c §3.6）。 */
  onLocate: (entry: IssueEntry) => void;
}

/**
 * 校验汇总列表（I69c §3.6）：逐条「`kind` 文案 + 目标名 + 可执行提示 + 原文详情」。
 * 目标名与画布卡片同源，解决「只说缺参数、看不出是哪张卡」；原文可选中、可复制。
 * 只呈现待修项，不做已修进度；无待修项即整块不渲染。
 */
export function IssueList({ rows, activeKey, onLocate }: IssueListProps) {
  const { t } = useTranslation();
  const { message } = App.useApp();

  const handleCopy = useCallback(
    (row: IssueRow) => {
      const lines = [
        t(row.entry.kindKey),
        row.targetLabel,
        row.entry.targetId,
        row.entry.message,
      ].filter((line): line is string => line !== null && line !== "");
      navigator.clipboard
        .writeText(lines.join("\n"))
        .then(() => message.success(t("common.actions.copied")))
        .catch((error: unknown) => {
          log.warn("copy issue failed", { key: row.entry.key, error });
          message.error(t("common.actions.copy_failed"));
        });
    },
    [message, t],
  );

  if (rows.length === 0) return null;

  return (
    <section className={styles.issuePanel} aria-label={t("orch.issue.title")}>
      <header className={styles.issueHead}>{t("orch.issue.title")}</header>
      <ul className={styles.issueList}>
        {rows.map((row) => {
          const active = row.entry.key === activeKey;
          return (
            <li
              key={row.entry.key}
              className={styles.issueItem}
              data-active={active}
            >
              <button
                type="button"
                className={styles.issueLocate}
                data-target={row.entry.target}
                aria-pressed={active}
                aria-label={t(
                  active ? "orch.issue.deselect" : "orch.issue.locate",
                )}
                title={t(active ? "orch.issue.deselect" : "orch.issue.locate")}
                onClick={() => onLocate(row.entry)}
              >
                <span className={styles.issueKind}>{t(row.entry.kindKey)}</span>
                {row.targetLabel === null ? null : (
                  <span className={styles.issueTarget}>{row.targetLabel}</span>
                )}
                {active ? (
                  <CloseOutlined className={styles.issueIcon} />
                ) : (
                  <AimOutlined className={styles.issueIcon} />
                )}
              </button>
              <div className={styles.issueBody}>
                <span className={styles.issueHint}>
                  {t(ISSUE_HINT_KEYS[row.entry.kind])}
                </span>
                <Tooltip title={t("common.actions.copy")}>
                  <Button
                    type="text"
                    size="small"
                    className={styles.issueCopy}
                    icon={<CopyOutlined />}
                    aria-label={t("common.actions.copy")}
                    onClick={() => handleCopy(row)}
                  />
                </Tooltip>
              </div>
              <span className={styles.issueMessage}>{row.entry.message}</span>
            </li>
          );
        })}
      </ul>
    </section>
  );
}
