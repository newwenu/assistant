import type { FeatureModule } from "../types";
import timekeeperTool from "./tool/meta";

export const timekeeperModule: FeatureModule = {
  id: "timekeeper",
  tools: [timekeeperTool],
  ipc: { namespace: "timekeeper" },
};
