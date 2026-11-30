import { defineFeatureModule } from "../types";
import timekeeperTool from "./tool/meta";

export const timekeeperModule = defineFeatureModule({
  id: "timekeeper",
  tools: [timekeeperTool],
  ipc: { namespace: "timekeeper" },
});
