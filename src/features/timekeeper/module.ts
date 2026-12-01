import { defineFeatureModule } from "../types";
import { timekeeperIpc } from "./ipc";
import timekeeperTool from "./tool/meta";

export const timekeeperModule = defineFeatureModule({
  id: "timekeeper",
  tools: [timekeeperTool],
  ipc: timekeeperIpc,
});
