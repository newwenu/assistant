import { defineFeatureModule } from "../types";
import { serialDebugIpc } from "./ipc";
import serialDebugTool from "./tool/meta";

export const serialDebugModule = defineFeatureModule({
  id: "serial_debug",
  tools: [serialDebugTool],
  ipc: serialDebugIpc,
});
