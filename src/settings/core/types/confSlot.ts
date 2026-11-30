import type { SettingsPageId } from "./pageTypes";
import type { ConfGroup } from "./confRegistry";
import type {
  CommandGroup,
  CoreCommandName,
  PluginCommandOf,
} from "@/types/commands.contract";
import type { FeatureId } from "@/types/features.contract";

export type PluginCommandName = PluginCommandOf<Exclude<CommandGroup, "core">>;

export interface ConfSlot<G extends ConfGroup = ConfGroup> {
  group: G;
  invoke: CoreCommandName | PluginCommandName;
  namespace?: FeatureId;
  pageId?: SettingsPageId;
}
