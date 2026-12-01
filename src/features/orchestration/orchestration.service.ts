import { tauriInvoke } from "@/services/system/tauriInvoke";
import type {
  WorkflowGateInputDto,
  WorkflowNodeRunDto,
  WorkflowRunDto,
  WorkflowRunStartInputDto,
  WorkflowTemplateDto,
  WorkflowTemplateSaveInputDto,
  WorkflowTemplateSaveResultDto,
  WorkflowTemplateSummaryDto,
} from "@/types/protocol.contract";

/** `list_workflow_runs` 的检索条件：三项都是过滤而非断言，未命中回空表（I69b §2.3）。 */
export interface WorkflowRunListFilter {
  templateId?: string;
  originConversationId?: string;
  /** 缺省 20、上限 100 由宿主收口，前端不重复裁剪。 */
  limit?: number;
}

function listRunArgs(filter: WorkflowRunListFilter): Record<string, unknown> {
  const args: Record<string, unknown> = {};
  if (filter.templateId !== undefined) args.templateId = filter.templateId;
  if (filter.originConversationId !== undefined) {
    args.originConversationId = filter.originConversationId;
  }
  if (filter.limit !== undefined) args.limit = filter.limit;
  return args;
}

/**
 * 编排命令封装（I69b §2.1 的 10 条命令，R5 唯一调用入口）。
 * 组件只经本对象读写台账，不直接 `invoke`（R5 退出条件②）；命令名写错由
 * `commands.contract.ts` 的单测拦下。一个文件即可：变化原因只有「命令面变更」。
 *
 * `createOriginConversation` 给发起表单造来源会话（§4.5）：这是编排域自己的创建入口，
 * 标题（模板名 · 发起时刻）与命名来源都由编排语义决定，不复用 chat 的
 * `create_conversation`——后者的占位标题要等首条用户消息才改写，而编排节点不经过
 * `sendMessage`（K9），占位会永久留在历史里。
 */
export const orchestrationService = {
  listTemplates: (): Promise<WorkflowTemplateSummaryDto[]> =>
    tauriInvoke<WorkflowTemplateSummaryDto[]>("list_workflow_templates"),

  getTemplate: (id: string): Promise<WorkflowTemplateDto> =>
    tauriInvoke<WorkflowTemplateDto>("get_workflow_template", { id }),

  saveTemplate: (
    input: WorkflowTemplateSaveInputDto,
  ): Promise<WorkflowTemplateSaveResultDto> =>
    tauriInvoke<WorkflowTemplateSaveResultDto>("save_workflow_template", {
      input,
    }),

  /**
   * 硬删模板（§10 M5）：只删模板行，不级联 run / node-run 台账；
   * 删除是终态处置，没有导出 / 备份出口（§10 J17）。
   */
  deleteTemplate: (id: string): Promise<void> =>
    tauriInvoke<void>("delete_workflow_template", { id }),

  startRun: (input: WorkflowRunStartInputDto): Promise<WorkflowRunDto> =>
    tauriInvoke<WorkflowRunDto>("start_workflow_run", { input }),

  cancelRun: (runId: string): Promise<void> =>
    tauriInvoke<void>("cancel_workflow_run", { runId }),

  getRun: (runId: string): Promise<WorkflowRunDto> =>
    tauriInvoke<WorkflowRunDto>("get_workflow_run", { runId }),

  listRuns: (filter: WorkflowRunListFilter = {}): Promise<WorkflowRunDto[]> =>
    tauriInvoke<WorkflowRunDto[]>("list_workflow_runs", listRunArgs(filter)),

  listNodeRuns: (runId: string): Promise<WorkflowNodeRunDto[]> =>
    tauriInvoke<WorkflowNodeRunDto[]>("list_workflow_node_runs", { runId }),

  reconcileRun: (runId: string): Promise<WorkflowRunDto> =>
    tauriInvoke<WorkflowRunDto>("reconcile_workflow_run", { runId }),

  resolveGate: (input: WorkflowGateInputDto): Promise<WorkflowNodeRunDto> =>
    tauriInvoke<WorkflowNodeRunDto>("resolve_workflow_gate", { input }),

  /**
   * 建来源会话（发起表单的「新建会话」）：编排域自己的创建入口，
   * 只负责建一个空会话作为 run 的来源容器，不发送任何消息。
   *
   * `workspaceRoot` 是可选工作区（I90 §7 D6）：`null` 即未配置，命令按「不传」处理；
   * 有值时由宿主 `validate_workspace_root` 校验后按 canonical 值落库（D7）。
   */
  createOriginConversation: (
    templateId: string,
    providerId: string,
    modelId: string,
    modeId: string | null,
    workspaceRoot: string | null,
  ): Promise<string> =>
    tauriInvoke<string>("create_workflow_origin_conversation", {
      templateId,
      providerId,
      modelId,
      modeId,
      workspaceRoot: workspaceRoot ?? null,
    }),
};
