import { Select } from "antd";
import { useTranslation } from "react-i18next";
import type { Conversation } from "@/chat/core/chatTypes";
import type { DuplicateBinding } from "./runForm";
import styles from "./orchestration.module.css";

/** 可绑定节点：页面注入 `turn` 节点的 id 与标题，区块不读草稿（I90 §8 U6）。 */
export interface BindableNode {
  readonly id: string;
  readonly title: string;
}

export interface NodeSessionBindingSectionProps {
  nodes: readonly BindableNode[];
  /** 既有会话清单（D4）：只列不建，不提供「新建并绑定」入口。 */
  conversations: readonly Conversation[];
  /** 绑定映射：键为节点 id、值为会话 id；缺失即回落到来源会话（D2）。 */
  value: Readonly<Record<string, string>>;
  /** 重复绑定分组（D5）：同一会话被 ≥ 2 个节点绑定时给出警告，仍允许提交。 */
  duplicates: readonly DuplicateBinding[];
  disabled: boolean;
  onChange: (nodeId: string, conversationId: string | null) => void;
}

/**
 * 节点会话绑定区（I90 §7 D1–D5 / §8 U6）：绑定是 run 级事实，只写表单状态。
 *
 * 未绑定的节点回落到来源会话；绑定值必须是既有会话 id，未知值由后端
 * `UnknownNodeBinding` 拒绝（D2），本区不做额外校验、不臆造会话。
 */
export function NodeSessionBindingSection({
  nodes,
  conversations,
  value,
  duplicates,
  disabled,
  onChange,
}: NodeSessionBindingSectionProps) {
  const { t } = useTranslation();

  if (nodes.length === 0) {
    return (
      <div className={styles.bindingSection}>
        <span className={styles.panelLabel}>{t("orch.nodeBinding.title")}</span>
        <span className={styles.panelEmpty}>
          {t("orch.nodeBinding.noNodes")}
        </span>
      </div>
    );
  }

  const conversationLabel = (conversation: Conversation): string =>
    conversation.title.trim() === ""
      ? t("orch.nodeBinding.untitled")
      : conversation.title;

  /** 会话可能在建表单之后被删除（D4）：查不到就按未命名展示，提交仍由后端判定。 */
  const labelOfId = (conversationId: string): string => {
    const conversation = conversations.find(
      (item) => item.id === conversationId,
    );
    return conversation === undefined
      ? t("orch.nodeBinding.untitled")
      : conversationLabel(conversation);
  };

  return (
    <div className={styles.bindingSection}>
      <span className={styles.panelLabel}>{t("orch.nodeBinding.title")}</span>
      <span className={styles.runHint}>{t("orch.nodeBinding.hint")}</span>
      {nodes.map((node) => (
        <div key={node.id} className={styles.bindingRow}>
          <span className={styles.bindingNodeTitle}>{node.title}</span>
          <Select
            size="small"
            allowClear
            value={value[node.id] ?? undefined}
            disabled={disabled}
            placeholder={t("orch.nodeBinding.fallback")}
            aria-label={node.title}
            options={conversations.map((conversation) => ({
              value: conversation.id,
              label: conversationLabel(conversation),
            }))}
            onChange={(conversationId?: string) =>
              onChange(node.id, conversationId ?? null)
            }
          />
        </div>
      ))}
      {duplicates.map((duplicate) => (
        <span key={duplicate.conversationId} className={styles.bindingWarning}>
          {t("orch.nodeBinding.duplicate", {
            count: duplicate.nodeIds.length,
            title: labelOfId(duplicate.conversationId),
          })}
        </span>
      ))}
    </div>
  );
}
