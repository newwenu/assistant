import { Alert, App, Button, Modal, Space, Table, Tag } from "antd";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import type { WorkflowTemplateSummaryDto } from "@/types/protocol.contract";
import styles from "./orchestration.module.css";

/**
 * 模板管理弹窗（I90 §10 M9–M11）：全 props 进出、不读 store、不直接调服务。
 * 表格与删除确认都在本文件内；列表数据与命令派发由页面持有，删除后由页面刷新列表。
 */
export interface TemplateManagerModalProps {
  open: boolean;
  templates: WorkflowTemplateSummaryDto[] | null;
  currentId: string | null;
  onClose: () => void;
  onOpen: (id: string) => void;
  /** 回 `null` 表示删除成功；回错误文案表示失败（弹窗保持打开并就地提示）。 */
  onDelete: (id: string) => Promise<string | null>;
}

export function TemplateManagerModal({
  open,
  templates,
  currentId,
  onClose,
  onOpen,
  onDelete,
}: TemplateManagerModalProps) {
  const { t } = useTranslation();
  const { modal } = App.useApp();
  /** 删除失败就地提示（§10 M11）：不关闭弹窗，也不把失败升级为页面级错误。 */
  const [deleteError, setDeleteError] = useState<string | null>(null);

  /** 计数为 `null` 显示占位符，绝不用 `0` 冒充（§10 M3 / M10）。 */
  const countTextOf = (value: number | null): string =>
    value === null ? t("orch.manager.unset") : String(value);

  const nameTextOf = (name: string): string =>
    name.trim() === "" ? t("orch.template.unnamed") : name;

  const statusTagOf = (row: WorkflowTemplateSummaryDto) => {
    if (row.compatible) {
      return <Tag color="green">{t("orch.manager.compatible")}</Tag>;
    }
    return (
      <Tag color={row.incompatibleReason === "malformed" ? "red" : "orange"}>
        {row.incompatibleReason === "malformed"
          ? t("orch.manager.malformed")
          : t("orch.manager.versionMismatch")}
      </Tag>
    );
  };

  /** 删除确认（§10 M11 / R7）：文案必须含模板名、「不可恢复」与「不提供备份」。 */
  const confirmDelete = (row: WorkflowTemplateSummaryDto) => {
    modal.confirm({
      title: t("orch.manager.deleteConfirmTitle", {
        name: nameTextOf(row.name),
      }),
      content: t("orch.manager.deleteConfirmBody"),
      okText: t("orch.manager.deleteOk"),
      cancelText: t("orch.manager.deleteCancel"),
      okButtonProps: { danger: true },
      onOk: async () => {
        const error = await onDelete(row.id);
        setDeleteError(error);
      },
    });
  };

  return (
    <Modal
      open={open}
      title={t("orch.manager.title")}
      footer={null}
      width={760}
      onCancel={onClose}
      afterOpenChange={(visible) => {
        if (!visible) setDeleteError(null);
      }}
    >
      {deleteError !== null && (
        <Alert
          type="error"
          showIcon
          className={styles.managerError}
          title={`${t("orch.manager.deleteFailed")}: ${deleteError}`}
          closable={{ onClose: () => setDeleteError(null) }}
        />
      )}
      <Table<WorkflowTemplateSummaryDto>
        size="small"
        bordered
        pagination={false}
        rowKey="id"
        dataSource={templates ?? []}
        locale={{ emptyText: t("orch.manager.empty") }}
        columns={[
          {
            title: t("orch.manager.columnName"),
            dataIndex: "name",
            render: (_: unknown, row: WorkflowTemplateSummaryDto) =>
              nameTextOf(row.name),
          },
          {
            title: t("orch.manager.columnVersion"),
            dataIndex: "version",
            width: 80,
          },
          {
            title: t("orch.manager.columnNodes"),
            dataIndex: "nodeCount",
            width: 90,
            render: (_: unknown, row: WorkflowTemplateSummaryDto) =>
              countTextOf(row.nodeCount),
          },
          {
            title: t("orch.manager.columnEdges"),
            dataIndex: "edgeCount",
            width: 90,
            render: (_: unknown, row: WorkflowTemplateSummaryDto) =>
              countTextOf(row.edgeCount),
          },
          {
            title: t("orch.manager.columnStatus"),
            dataIndex: "compatible",
            width: 150,
            render: (_: unknown, row: WorkflowTemplateSummaryDto) =>
              statusTagOf(row),
          },
          {
            title: t("orch.manager.columnActions"),
            key: "actions",
            width: 170,
            render: (_: unknown, row: WorkflowTemplateSummaryDto) => (
              <Space size={4}>
                {row.compatible && (
                  <Button
                    size="small"
                    disabled={row.id === currentId}
                    onClick={() => onOpen(row.id)}
                  >
                    {t("orch.manager.open")}
                  </Button>
                )}
                <Button size="small" danger onClick={() => confirmDelete(row)}>
                  {t("orch.manager.delete")}
                </Button>
              </Space>
            ),
          },
        ]}
      />
    </Modal>
  );
}
