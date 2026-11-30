import { aggregate } from "./aggregate";
import type { AggregatedFeatures } from "./aggregate";
import type { FeatureModule } from "./types";
import { loadFeatureModules } from "./registry.features.generated";
import { bindExtensionInput } from "@/settings/core/runtime/snapshot";
import { EMPTY_EXTENSION_INPUT } from "@/settings/core/types/snapshot";
import { registerConfSlot } from "@/settings/core/runtime/confRuntime";
import { setFeatureTools } from "@/tools/framework/registry";
import { useToolStore } from "@/stores/toolStore";

let features: AggregatedFeatures = aggregate([]);

bindExtensionInput(EMPTY_EXTENSION_INPUT);

export function getFeatures(): AggregatedFeatures {
  return features;
}

export async function loadFeatures(): Promise<void> {
  const modules: FeatureModule[] = await loadFeatureModules();
  const { observationModule } = await import("./observation/module");
  modules.push(observationModule);
  const { orchestrationModule } = await import("./orchestration/module");
  modules.push(orchestrationModule);
  if (modules.length === 0) return;
  features = aggregate(modules);
  const { tools: featureTools, ...settingsInput } = features;
  setFeatureTools(featureTools);
  useToolStore.getState().refreshTools();
  for (const slot of features.confs) registerConfSlot(slot);
  bindExtensionInput({
    id: modules.map((m) => m.id).join("+"),
    ...settingsInput,
  });
}
