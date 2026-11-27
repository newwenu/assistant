import type { FeatureModule } from "../types";
import serialDebugTool from "./tool/meta";

export const serialDebugModule: FeatureModule = {
  id: "serial_debug",
  tools: [serialDebugTool],
  ipc: { namespace: "serial-debug" },
};
