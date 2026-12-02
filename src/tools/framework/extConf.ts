import { extConfService } from "@/services/extConfService";

type JsonObject = Record<string, unknown>;

export interface ExtConfig<T extends JsonObject> {
  extId: string;
  load: () => Promise<T>;
  save: (value: T) => Promise<null>;
  reset: () => Promise<boolean>;
}

export function defineExtConfig<T extends JsonObject>(
  extId: string,
  defaults: T,
): ExtConfig<T> {
  return {
    extId,
    load: async () => {
      const stored = await extConfService.getExtConf(extId);
      return stored ? mergeDefaults(defaults, stored.value) : { ...defaults };
    },
    save: (value) => extConfService.setExtConf(extId, value),
    reset: () => extConfService.deleteExtConf(extId),
  };
}

function mergeDefaults<T extends JsonObject>(defaults: T, stored: unknown): T {
  if (stored === null || typeof stored !== "object" || Array.isArray(stored)) {
    return { ...defaults };
  }
  return Object.assign({ ...defaults }, stored);
}
