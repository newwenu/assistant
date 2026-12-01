import { App, Button, Input, Select, Tag } from "antd";
import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import type { Conversation } from "@/chat/core/chatTypes";
import type {
  WorkflowRunDto,
  WorkflowTemplateSummaryDto,
} from "@/types/protocol.contract";
import {
  RUN_STATE_KEYS,
  budgetInputOf,
  budgetSummaryOf,
  createRunForm,
  duplicateBindingsOf,
  isRunCancellable,
  originWorkspaceOf,
  renewRunFormKey,
  startInputOf,
  withNodeBinding,
  withRunFormFields,
  type BudgetField,
  type RunFormState,
  type RunStartDraft,
} from "./runForm";
import {
  NodeSessionBindingSection,
  type BindableNode,
} from "./NodeSessionBindingSection";
import { RunWorkspacePicker } from "./RunWorkspacePicker";
import styles from "./orchestration.module.css";

/** 等待决策的 HITL 节点：`note` 只读展示，决策表单不代填（§4.5）。 */
export interface GateTarget {
  readonly nodeId: string;
  readonly note: string | null;
}

export interface RunPanelProps {
  /** 当前打开的模板：发起表单默认用它，可改选（§4.5）。 */
  templateId: string;
  templates: readonly WorkflowTemplateSummaryDto[];
  /** `turn` 节点清单（id + 标题）：页面注入，面板不读草稿（I90 §8 U6）。 */
  bindableNodes: readonly BindableNode[];
  /** 既有会话清单（I90 §7 D4）：只列不建。 */
  conversations: readonly Conversation[];
  /** 目录选择回调：页面持有 `workspaceService` 调用（I90 §8 U7）。 */
  onPickWorkspace: () => Promise<string | null>;
  /** 当前选中 run 的台账行；`null` 即未选中，概览与操作区不出现。 */
  run: WorkflowRunDto | null;
  /** 视图与台账不一致：校正入口只在这个状态下出现（K8）。 */
  drifted: boolean;
  /** 命令在途：按钮统一置忙，不并发发两条 run 命令。 */
  busy: boolean;
  gate: GateTarget | null;
  /**
   * 页面负责新建来源会话并派发命令；返回 `true` 表示已受理，失败保留原键可重试。
   * 来源会话工作区随表单一起传出，不进 `RunStartDraft`（I90 §8 U8）。
   */
  onStart: (
    draft: RunStartDraft,
    originWorkspaceRoot: string | null,
  ) => Promise<boolean>;
  onCancel: () => void;
  onReconcile: () => void;
  onResolveGate: (nodeId: string, proceed: boolean) => void;
}

function newRunKey(): string {
  return crypto.randomUUID();
}

/**
 * run 面板（I69c §4.5 / §4.6）：发起表单、run 概览、取消 / 校正、gate 决策。
 * 全部按钮只回调页面，命令一律经 `orchestrationService` 发出；
 * 面板自身不写 run 字段，也不把节点 `state` 反推成 run 状态。
 */
export function RunPanel({
  templateId,
  templates,
  bindableNodes,
  conversations,
  onPickWorkspace,
  run,
  drifted,
  busy,
  gate,
  onStart,
  onCancel,
  onReconcile,
  onResolveGate,
}: RunPanelProps) {
  const { t } = useTranslation();
  const { modal } = App.useApp();
  const [form, setForm] = useState<RunFormState>(() =>
    createRunForm(templateId, newRunKey()),
  );
  const [submitting, setSubmitting] = useState(false);

  /** 换模板即换一张表单：旧表单的模板与键都不再适用。 */
  useEffect(() => {
    setForm(createRunForm(templateId, newRunKey()));
  }, [templateId]);

  const budgetCheck = budgetInputOf(form);
  const invalidField: BudgetField | null = budgetCheck.ok
    ? null
    : budgetCheck.field;
  const attempt = startInputOf(form);
  const submitDisabled = busy || submitting || !attempt.ok;
  const summary = run === null ? null : budgetSummaryOf(run.budgets);
  const duplicates = duplicateBindingsOf(form);

  const submit = async () => {
    if (!attempt.ok) return;
    setSubmitting(true);
    try {
      const accepted = await onStart(attempt.input, originWorkspaceOf(form));
      if (accepted) setForm((prev) => renewRunFormKey(prev, newRunKey()));
    } finally {
      setSubmitting(false);
    }
  };

  /** 目录选择只经页面回调；返回 `null` 即用户取消，保持原值不变（D6）。 */
  const pickWorkspace = async () => {
    const picked = await onPickWorkspace();
    if (picked === null || picked.trim() === "") return;
    setForm((prev) => withRunFormFields(prev, { originWorkspaceRoot: picked }));
  };

  const confirmCancel = () => {
    modal.confirm({
      title: t("orch.runPanel.cancelConfirm"),
      okText: t("orch.runPanel.cancelOk"),
      cancelText: t("orch.runPanel.cancelDismiss"),
      onOk: onCancel,
    });
  };

  const budgetErrorOf = (field: BudgetField) =>
    invalidField === field ? (
      <span className={styles.runError}>
        {t("orch.runPanel.budgetInvalid")}
      </span>
    ) : null;

  /** 未配置显示「未配置」，绝不显示 `0`（§4.5）。 */
  const budgetTextOf = (value: number | null): string =>
    value === null ? t("orch.runPanel.unset") : String(value);

  const wallClockText =
    summary === null || summary.wallClockMinutes === null
      ? t("orch.runPanel.unset")
      : t("orch.runPanel.wallClockValue", { value: summary.wallClockMinutes });

  return (
    <aside className={styles.runPanel}>
      <span className={styles.panelLabel}>{t("orch.runPanel.formTitle")}</span>
      <span className={styles.panelLabel}>{t("orch.runPanel.template")}</span>
      <Select
        size="small"
        value={form.templateId}
        aria-label={t("orch.runPanel.template")}
        options={templates.map((template) => ({
          value: template.id,
          label:
            template.name.trim() === ""
              ? t("orch.template.unnamed")
              : template.name,
        }))}
        onChange={(value: string) =>
          setForm((prev) => withRunFormFields(prev, { templateId: value }))
        }
      />
      <span className={styles.panelLabel}>{t("orch.runPanel.origin")}</span>
      <span className={styles.runHint}>{t("orch.runPanel.originHint")}</span>
      <RunWorkspacePicker
        value={form.originWorkspaceRoot}
        disabled={busy || submitting}
        onPick={() => void pickWorkspace()}
        onClear={() =>
          setForm((prev) =>
            withRunFormFields(prev, { originWorkspaceRoot: null }),
          )
        }
      />
      <NodeSessionBindingSection
        nodes={bindableNodes}
        conversations={conversations}
        value={form.nodeConversations}
        duplicates={duplicates}
        disabled={busy || submitting}
        onChange={(nodeId, conversationId) =>
          setForm((prev) => withNodeBinding(prev, nodeId, conversationId))
        }
      />
      <span className={styles.panelLabel}>{t("orch.runPanel.wallClock")}</span>
      <Input
        size="small"
        inputMode="numeric"
        value={form.wallClockMinutes}
        aria-label={t("orch.runPanel.wallClock")}
        placeholder={t("orch.runPanel.budgetPlaceholder")}
        onChange={(event) =>
          setForm((prev) =>
            withRunFormFields(prev, { wallClockMinutes: event.target.value }),
          )
        }
      />
      {budgetErrorOf("wallClockMinutes")}
      <span className={styles.runHint}>{t("orch.runPanel.wallClockHint")}</span>
      <span className={styles.panelLabel}>{t("orch.runPanel.maxNodes")}</span>
      <Input
        size="small"
        inputMode="numeric"
        value={form.maxNodes}
        aria-label={t("orch.runPanel.maxNodes")}
        placeholder={t("orch.runPanel.budgetPlaceholder")}
        onChange={(event) =>
          setForm((prev) =>
            withRunFormFields(prev, { maxNodes: event.target.value }),
          )
        }
      />
      {budgetErrorOf("maxNodes")}
      <span className={styles.runHint}>{t("orch.runPanel.maxNodesHint")}</span>
      <span className={styles.panelLabel}>
        {t("orch.runPanel.maxParallel")}
      </span>
      <Input
        size="small"
        inputMode="numeric"
        value={form.maxParallel}
        aria-label={t("orch.runPanel.maxParallel")}
        placeholder={t("orch.runPanel.budgetPlaceholder")}
        onChange={(event) =>
          setForm((prev) =>
            withRunFormFields(prev, { maxParallel: event.target.value }),
          )
        }
      />
      {budgetErrorOf("maxParallel")}
      <span className={styles.runHint}>
        {t("orch.runPanel.maxParallelHint")}
      </span>
      <Button
        size="small"
        type="primary"
        loading={submitting}
        disabled={submitDisabled}
        onClick={() => void submit()}
      >
        {t("orch.runPanel.start")}
      </Button>

      <span className={styles.panelLabel}>
        {t("orch.runPanel.overviewTitle")}
      </span>
      {run === null || summary === null ? (
        <span className={styles.panelEmpty}>{t("orch.runPanel.noRun")}</span>
      ) : (
        <>
          <div className={styles.runStateRow}>
            <Tag>{t(RUN_STATE_KEYS[run.state])}</Tag>
            <span className={styles.panelValue}>
              {t("orch.runPanel.nodesProgress", {
                finished: run.nodeCounts.finished,
                total: run.nodeCounts.total,
              })}
            </span>
          </div>
          <span className={styles.panelValue}>
            {t("orch.runPanel.budgetsLine", {
              wallClock: wallClockText,
              maxNodes: budgetTextOf(summary.maxNodes),
              maxParallel: budgetTextOf(summary.maxParallel),
            })}
          </span>
        </>
      )}
      {run !== null && isRunCancellable(run.state) ? (
        <Button size="small" danger disabled={busy} onClick={confirmCancel}>
          {t("orch.runPanel.cancel")}
        </Button>
      ) : null}
      {run !== null && drifted ? (
        <>
          <span className={styles.runHint}>
            {t("orch.runPanel.reconcileHint")}
          </span>
          <Button size="small" disabled={busy} onClick={onReconcile}>
            {t("orch.runPanel.reconcile")}
          </Button>
        </>
      ) : null}

      {gate !== null ? (
        <>
          <span className={styles.panelLabel}>
            {t("orch.runPanel.gateTitle")}
          </span>
          <span className={styles.panelValue}>{gate.nodeId}</span>
          <span className={styles.panelValue}>
            {gate.note === null || gate.note.trim() === ""
              ? t("orch.runPanel.gateNoNote")
              : gate.note}
          </span>
          <div className={styles.runActions}>
            <Button
              size="small"
              type="primary"
              disabled={busy}
              onClick={() => onResolveGate(gate.nodeId, true)}
            >
              {t("orch.runPanel.gateApprove")}
            </Button>
            <Button
              size="small"
              disabled={busy}
              onClick={() => onResolveGate(gate.nodeId, false)}
            >
              {t("orch.runPanel.gateReject")}
            </Button>
          </div>
        </>
      ) : null}
    </aside>
  );
}
