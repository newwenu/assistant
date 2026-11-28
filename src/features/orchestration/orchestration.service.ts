import { tauriInvoke } from "@/services/system/tauriInvoke";
import type {
  ConversationDto,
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
 * `listConversations` 是发起表单的来源会话候选（§4.5 必填选择）：复用的是 chat 域
 * 既有只读命令，不新增命令、不改 DTO，也不把 chat 侧的发送 / 取消路径引进来（K1）。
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

  /** 来源会话候选：只读查询，参数与 chat 侧同形（`providerId: null` = 全部）。 */
  listConversations: (): Promise<ConversationDto[]> =>
    tauriInvoke<ConversationDto[]>("list_conversations", { providerId: null }),
};
