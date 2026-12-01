import { Input, Select } from "antd";
import { useTranslation } from "react-i18next";
import type { I18nPath } from "@/i18n";
import type {
  ToolDescriptorDto,
  TurnNodeParamsDto,
  WorkflowEdgeConditionDto,
  WorkflowEdgeDto,
  WorkflowNodeDto,
  WorkflowNodeKindDto,
} from "@/types/protocol.contract";
import { allowedConditionsOf } from "./draftOps";
import { NodeToolOverrideSection } from "./NodeToolOverrideSection";
import styles from "./orchestration.module.css";

const { TextArea } = Input;

/** 下拉项：页面把模式 / 供应商 / 模型表映射成纯数据，面板不接触任何 store。 */
export interface ParamOption {
  readonly value: string;
  readonly label: string;
}

export interface ParamPanelProps {
  /** 选中节点（草稿里的节点对象；未选中即 `null`）。 */
  node: WorkflowNodeDto | null;
  /** 选中边；与节点互斥（画布一次只选中一个 id）。 */
  edge: WorkflowEdgeDto | null;
  edgeSourceKind: WorkflowNodeKindDto | null;
  modeOptions: readonly ParamOption[];
  providerOptions: readonly ParamOption[];
  modelOptions: readonly ParamOption[];
  /** 工具目录：由页面注入，面板只透传给覆盖区（U1 / U4）。 */
  toolOptions: readonly ToolDescriptorDto[];
  disabled: boolean;
  onTitle: (title: string) => void;
  onParams: (patch: Partial<TurnNodeParamsDto>) => void;
  onCondition: (condition: WorkflowEdgeConditionDto) => void;
}

const CONDITION_KEYS: Record<WorkflowEdgeConditionDto, I18nPath> = {
  always: "orch.edge.cond.always",
  onSuccess: "orch.edge.cond.onSuccess",
  onFailure: "orch.edge.cond.onFailure",
};

/**
 * 参数面板（I69c §3.5）：卡片主体恒为只读摘要，全部编辑集中在此侧栏。
 * `turn` 卡片给三个可留空下拉；`hitl` 卡片只有标题；选中边时给条件闭集下拉。
 */
export function ParamPanel({
  node,
  edge,
  edgeSourceKind,
  modeOptions,
  providerOptions,
  modelOptions,
  toolOptions,
  disabled,
  onTitle,
  onParams,
  onCondition,
}: ParamPanelProps) {
  const { t } = useTranslation();

  if (edge !== null) {
    const conditions = allowedConditionsOf(edgeSourceKind);
    return (
      <aside className={styles.panel}>
        <span className={styles.panelLabel}>{t("orch.panel.condition")}</span>
        <Select
          size="small"
          value={edge.condition}
          disabled={disabled}
          aria-label={t("orch.panel.condition")}
          options={conditions.map((condition) => ({
            value: condition,
            label: t(CONDITION_KEYS[condition]),
          }))}
          onChange={(value: WorkflowEdgeConditionDto) => onCondition(value)}
        />
        <span className={styles.panelLabel}>{t("orch.panel.from")}</span>
        <span className={styles.panelValue}>{edge.from}</span>
        <span className={styles.panelLabel}>{t("orch.panel.to")}</span>
        <span className={styles.panelValue}>{edge.to}</span>
      </aside>
    );
  }

  if (node === null) {
    return (
      <aside className={styles.panel}>
        <span className={styles.panelEmpty}>{t("orch.panel.empty")}</span>
      </aside>
    );
  }

  const params = node.params;
  return (
    <aside className={styles.panel}>
      <span className={styles.panelLabel}>{t("orch.panel.title")}</span>
      <Input
        size="small"
        value={node.title}
        disabled={disabled}
        placeholder={t("orch.panel.titlePlaceholder")}
        aria-label={t("orch.panel.title")}
        onChange={(event) => onTitle(event.target.value)}
      />

      {node.kind === "hitl" && (
        <span className={styles.panelHint}>{t("orch.panel.hitlHint")}</span>
      )}

      {node.kind === "unknown" && (
        <span className={styles.panelHint}>{t("orch.panel.unknownKind")}</span>
      )}

      {node.kind === "turn" && params !== null && (
        <>
          <span className={styles.panelLabel}>{t("orch.panel.content")}</span>
          <TextArea
            rows={4}
            value={params.content}
            disabled={disabled}
            placeholder={t("orch.panel.contentPlaceholder")}
            aria-label={t("orch.panel.content")}
            onChange={(event) => onParams({ content: event.target.value })}
          />

          <span className={styles.panelLabel}>{t("orch.panel.mode")}</span>
          <Select
            size="small"
            allowClear
            value={params.modeId ?? undefined}
            disabled={disabled}
            placeholder={t("orch.panel.inherit")}
            aria-label={t("orch.panel.mode")}
            options={[...modeOptions]}
            onChange={(value?: string) => onParams({ modeId: value ?? null })}
          />

          <span className={styles.panelLabel}>{t("orch.panel.provider")}</span>
          <Select
            size="small"
            allowClear
            value={params.providerId ?? undefined}
            disabled={disabled}
            placeholder={t("orch.panel.inherit")}
            aria-label={t("orch.panel.provider")}
            options={[...providerOptions]}
            onChange={(value?: string) =>
              onParams({ providerId: value ?? null, modelId: null })
            }
          />

          <span className={styles.panelLabel}>{t("orch.panel.model")}</span>
          <Select
            size="small"
            allowClear
            value={params.modelId ?? undefined}
            disabled={disabled}
            placeholder={t("orch.panel.inherit")}
            aria-label={t("orch.panel.model")}
            options={[...modelOptions]}
            onChange={(value?: string) => onParams({ modelId: value ?? null })}
          />

          <NodeToolOverrideSection
            value={params.toolOverride ?? null}
            tools={toolOptions}
            disabled={disabled}
            onChange={(toolOverride) => onParams({ toolOverride })}
          />
        </>
      )}
    </aside>
  );
}
