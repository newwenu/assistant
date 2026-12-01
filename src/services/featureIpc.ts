import { tauriInvoke } from "./system/tauriInvoke";
import type { FeatureIpc } from "@/features/types";
import type { FeatureId } from "@/types/features.contract";

export function pluginCommand(namespace: FeatureId, command: string): string {
  return `plugin:${namespace}|${command}`;
}

export function featureCommand(ipc: FeatureIpc, command: string): string {
  return pluginCommand(ipc.namespace, command);
}

export function featureInvoke(ipc: FeatureIpc) {
  return <T = void>(command: string, args?: Record<string, unknown>) =>
    tauriInvoke<T>(featureCommand(ipc, command), args);
}
