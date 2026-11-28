import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { createLogger } from "@/services/system/logger";
import type { WorkflowRunEventDto } from "@/types/protocol.contract";

const log = createLogger("orchestrationEvents");

/** 事件名（I69b §1.1）：Rust `emit` → 前端 `listen`，与 `agent-node-event` 不复用。 */
export const WORKFLOW_RUN_EVENT = "workflow-run-event";

export type WorkflowRunEventHandler = (event: WorkflowRunEventDto) => void;

const handlers = new Set<WorkflowRunEventHandler>();
let unlisten: UnlistenFn | null = null;
let starting: Promise<void> | null = null;

/**
 * payload 形状守卫：事件是广播、无回执，坏 payload 只能就地丢弃并留日志，
 * 不能让一个字段缺失把整条订阅打挂。
 */
export function isWorkflowRunEventDto(
  value: unknown,
): value is WorkflowRunEventDto {
  if (typeof value !== "object" || value === null) return false;
  const obj = value as Record<string, unknown>;
  return (
    typeof obj.runId === "string" &&
    typeof obj.at === "number" &&
    (obj.nodeId === null || typeof obj.nodeId === "string") &&
    (obj.state === null || typeof obj.state === "string") &&
    (obj.runState === null || typeof obj.runState === "string")
  );
}

function ensureListening(): Promise<void> {
  if (starting !== null) return starting;
  starting = listen<WorkflowRunEventDto>(WORKFLOW_RUN_EVENT, ({ payload }) => {
    if (!isWorkflowRunEventDto(payload)) {
      log.warn("丢弃形态非法的工作流 run 事件", { payload });
      return;
    }
    for (const handler of Array.from(handlers)) {
      try {
        handler(payload);
      } catch (err) {
        log.error("工作流 run 事件回调抛出异常", err);
      }
    }
  })
    .then((off) => {
      unlisten = off;
    })
    .catch((err: unknown) => {
      starting = null;
      throw err;
    });
  return starting;
}

function stopListening(): void {
  const off = unlisten;
  unlisten = null;
  starting = null;
  if (off !== null) off();
}

/**
 * 全仓唯一 run 事件订阅入口（I69b §3.3 / R5 退出条件②）：组件只注册回调，
 * 不直接 `listen`。多条回调共享同一条 Tauri 订阅，退订后最后一个回调离开才断开；
 * 订阅失败不留半状态（`starting` 复位，可重试）。
 */
export async function subscribeWorkflowRunEvents(
  handler: WorkflowRunEventHandler,
): Promise<() => void> {
  handlers.add(handler);
  try {
    await ensureListening();
  } catch (err) {
    handlers.delete(handler);
    log.error("订阅 workflow-run-event 失败", err);
    throw err;
  }
  let active = true;
  return () => {
    if (!active) return;
    active = false;
    handlers.delete(handler);
    if (handlers.size === 0) stopListening();
  };
}

/** 测试与热重载用的强制收尾：清空回调并断开订阅。 */
export function resetWorkflowRunEvents(): void {
  handlers.clear();
  stopListening();
}
