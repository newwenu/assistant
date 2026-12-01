import { Button, Tooltip } from "antd";
import { useTranslation } from "react-i18next";
import styles from "./orchestration.module.css";

export interface RunWorkspacePickerProps {
  /** 已选目录；`null` 即未配置（D6）。 */
  value: string | null;
  disabled: boolean;
  /** 目录选择由页面注入（U7）：面板不直接调服务，与「命令只经页面」一致。 */
  onPick: () => void;
  onClear: () => void;
}

/**
 * 来源会话工作区（I90 §7 D6–D8 / §8 U7）：可选值，未配置即不下发。
 *
 * 选择只弹目录对话框、不自动登记目录簿（D8）；展示侧剥离 Windows `\\?\`
 * 前缀的既有规则不在本区另立一份，这里原样显示落库值。
 */
export function RunWorkspacePicker({
  value,
  disabled,
  onPick,
  onClear,
}: RunWorkspacePickerProps) {
  const { t } = useTranslation();
  const configured = value !== null && value.trim() !== "";

  return (
    <div className={styles.workspaceSection}>
      <span className={styles.panelLabel}>{t("orch.runWorkspace.title")}</span>
      <span className={styles.runHint}>{t("orch.runWorkspace.hint")}</span>
      {configured ? (
        <Tooltip title={value}>
          <span className={styles.workspacePath}>{value}</span>
        </Tooltip>
      ) : (
        <span className={styles.panelEmpty}>
          {t("orch.runWorkspace.unset")}
        </span>
      )}
      <div className={styles.runActions}>
        <Button size="small" disabled={disabled} onClick={onPick}>
          {configured
            ? t("orch.runWorkspace.change")
            : t("orch.runWorkspace.choose")}
        </Button>
        {configured && (
          <Button size="small" disabled={disabled} onClick={onClear}>
            {t("orch.runWorkspace.clear")}
          </Button>
        )}
      </div>
    </div>
  );
}
