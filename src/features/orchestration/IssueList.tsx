import { useTranslation } from "react-i18next";
import type { IssueEntry } from "./issues";
import styles from "./orchestration.module.css";

export interface IssueListProps {
  entries: readonly IssueEntry[];
  /** 点击列表项：平移视口到对应元素并选中（I69c §3.6）。 */
  onLocate: (entry: IssueEntry) => void;
}

/**
 * 校验汇总列表（I69c §3.6）：逐条「`kind` 文案 + `message` 补充」。
 * 只呈现待修项，不做已修进度；无待修项即整块不渲染。
 */
export function IssueList({ entries, onLocate }: IssueListProps) {
  const { t } = useTranslation();
  if (entries.length === 0) return null;

  return (
    <section className={styles.issuePanel} aria-label={t("orch.issue.title")}>
      <header className={styles.issueHead}>{t("orch.issue.title")}</header>
      <ul className={styles.issueList}>
        {entries.map((entry) => (
          <li key={entry.key}>
            <button
              type="button"
              className={styles.issueItem}
              data-target={entry.target}
              onClick={() => onLocate(entry)}
            >
              <span className={styles.issueKind}>{t(entry.kindKey)}</span>
              <span className={styles.issueMessage}>{entry.message}</span>
            </button>
          </li>
        ))}
      </ul>
    </section>
  );
}
