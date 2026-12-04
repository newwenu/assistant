import { defineFeatureModule } from "../types";
import { modelConvertIpc } from "./ipc";
import modelConvertTool from "./tool/meta";

export const modelConvertModule = defineFeatureModule({
  id: "model_convert",
  tools: [modelConvertTool],
  ipc: modelConvertIpc,
});
