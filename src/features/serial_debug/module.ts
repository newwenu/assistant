import { defineFeatureModule } from "../types";
import serialDebugTool from "./tool/meta";

export const serialDebugModule = defineFeatureModule({
  id: "serial_debug",
  tools: [serialDebugTool],
  ipc: { namespace: "serial-debug" },
});
