import { Button, Checkbox, Select } from "antd";
import { useMemo } from "react";
import { useTranslation } from "react-i18next";
import type { I18nPath } from "@/i18n";
import {
  APPROVAL_LEVELS,
  APPROVAL_OPTIONS,
  groupToolsByTier,
  TOOL_TIERS,
} from "@/chat/core/toolConfig";
import type {
  ApprovalLevelDto,
  ToolDescriptorDto,
  ToolTierDto,
  TurnNodeToolOverrideDto,
} from "@/types/protocol.contract";
import {
  clearOverrideTools,
  DEFAULT_APPROVAL_LEVEL,
  inferredTierOf,
  withOverrideLevel,
  withOverrideTools,
} from "./draftOps";
import styles from "./orchestration.module.css";

/** 层级文案复用 chat 侧既有键，节点覆盖不另立一套措辞（U10）。 */
const TIER_LABEL_KEYS: Record<ToolTierDto, I18nPath> = {
  sandbox: "chat.tool.approval.tier.sandbox",
  os: "chat.tool.approval.tier.os",
  external: "chat.tool.approval.tier.external",
};

export interface NodeToolOverrideSectionProps {
  /** 当前节点的覆盖值；`null` 表示三段全继承（T6 / U3）。 */
  value: TurnNodeToolOverrideDto | null;
  /** 白名单候选集：页面注入的工具目录，区块不读 store（U4）。 */
  tools: readonly ToolDescriptorDto[];
  disabled: boolean;
  onChange: (value: TurnNodeToolOverrideDto | null) => void;
}

/**
 * 节点工具装配区（I90 §8 U1–U4）：只表达「相对节点所在模式的配置收紧哪些维度」。
 *
 * 三个维度都不设「先开开关」这一步（U2）：
 * - 层级上限不手填，由所选工具的最高层级自动推出（只读展示，不写进模板）；
 * - 审批级别默认填充最宽档，选它即回到继承（与继承在合成上等价）；
 * - 白名单列表默认不勾选：勾选即把本节点限制为所选工具，全部不勾选即本节点没有工具（C4 空交集），
 *   回到继承只能走「改为跟随模式」这个显式动作，两种状态不互相折叠。
 *
 * 本区不解析模式配置、不判断工具是否启用：交集与越界丢弃由装配层在运行期完成（C4 / C7），
 * 界面只负责「把用户的收紧意图写成模板字段」。
 */
export function NodeToolOverrideSection({
  value,
  tools,
  disabled,
  onChange,
}: NodeToolOverrideSectionProps) {
  const { t } = useTranslation();
  const grouped = useMemo(() => groupToolsByTier([...tools]), [tools]);
  const flat = useMemo(() => [...grouped.values()].flat(), [grouped]);

  const explicit = value?.enabledTools ?? null;
  const selected = explicit ?? [];
  const whitelistEmpty = explicit !== null && explicit.length === 0;

  const inferred = useMemo(
    () => inferredTierOf(explicit, flat),
    [explicit, flat],
  );
  const tierText =
    explicit === null
      ? t("orch.nodeOverride.tierFollow")
      : inferred === null
        ? t("orch.nodeOverride.tierNone")
        : t("orch.nodeOverride.tierAuto", {
            tier: t(TIER_LABEL_KEYS[inferred]),
          });

  const toggle = (toolId: string, checked: boolean): void => {
    const next = checked
      ? [...selected, toolId]
      : selected.filter((id) => id !== toolId);
    onChange(withOverrideTools(value, next));
  };

  return (
    <div className={styles.overrideSection}>
      <span className={styles.overrideTitle}>
        {t("orch.nodeOverride.title")}
      </span>
      <span className={styles.runHint}>{t("orch.nodeOverride.hint")}</span>

      <div className={styles.overrideSwitchRow}>
        <span className={styles.panelLabel}>{t("orch.nodeOverride.tier")}</span>
        <span
          className={whitelistEmpty ? styles.overrideWarning : styles.panelHint}
        >
          {tierText}
        </span>
      </div>

      <span className={styles.panelLabel}>{t("orch.nodeOverride.level")}</span>
      <Select
        size="small"
        value={value?.approvalLevel ?? DEFAULT_APPROVAL_LEVEL}
        disabled={disabled}
        aria-label={t("orch.nodeOverride.level")}
        options={APPROVAL_LEVELS.map((level) => ({
          value: level,
          label: t(APPROVAL_OPTIONS[level].chat.label),
        }))}
        onChange={(level: ApprovalLevelDto) =>
          onChange(withOverrideLevel(value, level))
        }
      />

      <div className={styles.overrideSwitchRow}>
        <span className={styles.panelLabel}>
          {t("orch.nodeOverride.whitelist")}
        </span>
        {explicit === null ? (
          <span className={styles.panelHint}>
            {t("orch.nodeOverride.whitelistFollow")}
          </span>
        ) : (
          <Button
            type="link"
            size="small"
            disabled={disabled}
            onClick={() => onChange(clearOverrideTools(value))}
          >
            {t("orch.nodeOverride.whitelistReset")}
          </Button>
        )}
      </div>
      <span className={styles.runHint}>
        {t("orch.nodeOverride.whitelistHint")}
      </span>

      {explicit === null && (
        <Button
          type="link"
          size="small"
          disabled={disabled}
          onClick={() => onChange(withOverrideTools(value, []))}
        >
          {t("orch.nodeOverride.whitelistNoTools")}
        </Button>
      )}

      {TOOL_TIERS.map((tier) => {
        const items = grouped.get(tier) ?? [];
        if (items.length === 0) return null;
        return (
          <div key={tier} className={styles.overrideGroup}>
            <span className={styles.panelHint}>{t(TIER_LABEL_KEYS[tier])}</span>
            {items.map((tool) => (
              <Checkbox
                key={tool.id}
                checked={selected.includes(tool.id)}
                disabled={disabled}
                onChange={(event) => toggle(tool.id, event.target.checked)}
              >
                {tool.name}
              </Checkbox>
            ))}
          </div>
        );
      })}
    </div>
  );
}
