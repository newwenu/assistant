import { Badge, Button, Dropdown, Input, Select } from "antd";
import type { MenuProps } from "antd";
import { useTranslation } from "react-i18next";
import type { I18nPath } from "@/i18n";
import type {
  WorkflowRunDto,
  WorkflowTemplateSummaryDto,
} from "@/types/protocol.contract";
import type { DraftStatus } from "./draft";
import { RUN_STATE_KEYS } from "./runForm";
import styles from "./orchestration.module.css";

const STATUS_KEYS: Record<DraftStatus, I18nPath> = {
  loading: "orch.toolbar.status.loading",
  clean: "orch.toolbar.status.clean",
  dirty: "orch.toolbar.status.dirty",
  saving: "orch.toolbar.status.saving",
  invalid: "orch.toolbar.status.invalid",
};

/** 工具栏：全 props 进出、不读 store（§15 K4）；保存 / 丢弃 / 视图菜单都只派发回调。 */
export interface OrchestrationToolbarProps {
  name: string;
  draftId: string;
  locked: boolean;
  /** 只含 `compatible` 行（§10 M8）：下拉是「打开」入口，不列不可打开的行。 */
  templates: WorkflowTemplateSummaryDto[] | null;
  /** 不兼容行数量：管理入口的角标，保证旧模板不在下拉里也不会「看不见」。 */
  incompatibleCount: number;
  runs: WorkflowRunDto[] | null;
  selectedRunId: string | null;
  status: DraftStatus;
  issueCount: number;
  saveError: string | null;
  viewMenu: MenuProps;
  onNameChange: (name: string) => void;
  onSwitchTemplate: (id: string) => void;
  onSelectRun: (id: string | null) => void;
  onOpenManager: () => void;
  onSave: () => void;
  onDiscard: () => void;
}

export function OrchestrationToolbar({
  name,
  draftId,
  locked,
  templates,
  incompatibleCount,
  runs,
  selectedRunId,
  status,
  issueCount,
  saveError,
  viewMenu,
  onNameChange,
  onSwitchTemplate,
  onSelectRun,
  onOpenManager,
  onSave,
  onDiscard,
}: OrchestrationToolbarProps) {
  const { t } = useTranslation();
  return (
    <div className={styles.toolbar}>
      <Input
        size="small"
        className={styles.templateName}
        value={name}
        disabled={locked}
        aria-label={t("orch.toolbar.name")}
        placeholder={t("orch.toolbar.namePlaceholder")}
        onChange={(event) => onNameChange(event.target.value)}
        onPressEnter={(event) => event.currentTarget.blur()}
      />
      <span className={styles.toolbarLabel}>{t("orch.toolbar.templates")}</span>
      <Select
        size="small"
        value={draftId}
        className={styles.templateSelect}
        disabled={templates === null}
        aria-label={t("orch.toolbar.templates")}
        placeholder={t("orch.toolbar.noTemplate")}
        options={(templates ?? []).map((template) => ({
          value: template.id,
          label:
            template.name.trim() === ""
              ? t("orch.template.unnamed")
              : template.name,
        }))}
        onChange={(value: string) => onSwitchTemplate(value)}
      />
      <Badge
        count={incompatibleCount}
        size="small"
        className={styles.managerBadge}
      >
        <Button
          size="small"
          className={styles.managerEntry}
          onClick={onOpenManager}
        >
          {t("orch.manager.entry")}
        </Button>
      </Badge>
      <span className={styles.toolbarLabel}>{t("orch.toolbar.runs")}</span>
      <Select
        size="small"
        allowClear
        value={selectedRunId ?? undefined}
        className={styles.runSelect}
        disabled={runs === null}
        aria-label={t("orch.toolbar.runs")}
        placeholder={t("orch.toolbar.noRun")}
        options={(runs ?? []).map((run) => ({
          value: run.id,
          label: `${t(RUN_STATE_KEYS[run.state])} · ${run.id.slice(0, 8)}`,
        }))}
        onChange={(value: string | undefined) => onSelectRun(value ?? null)}
      />
      <span className={styles.status} data-status={status}>
        {t(STATUS_KEYS[status])}
      </span>
      {status === "invalid" && (
        <span className={styles.issueCount}>
          {t("orch.toolbar.issueCount", { count: issueCount })}
        </span>
      )}
      {saveError !== null && (
        <span className={styles.saveError} role="alert">
          {`${t("orch.toolbar.saveFailed")}: ${saveError}`}
        </span>
      )}
      <Button
        size="small"
        type="primary"
        loading={status === "saving"}
        disabled={locked || (status !== "dirty" && status !== "invalid")}
        onClick={onSave}
      >
        {t("orch.toolbar.save")}
      </Button>
      <Button
        size="small"
        disabled={locked || (status !== "dirty" && status !== "invalid")}
        onClick={onDiscard}
      >
        {t("orch.toolbar.discard")}
      </Button>
      <Dropdown menu={viewMenu} trigger={["click"]} placement="bottomRight">
        <Button size="small" aria-haspopup="menu">
          {t("orch.view.menu")}
        </Button>
      </Dropdown>
    </div>
  );
}
