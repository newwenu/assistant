import type { ExtConfValueDto } from "@/types/protocol.contract";
import { tauriInvoke as invoke } from "./system/tauriInvoke";

export const extConfService = {
  getExtConf: (extId: string): Promise<ExtConfValueDto | null> =>
    invoke<ExtConfValueDto | null>("get_ext_conf", { extId }),

  setExtConf: (extId: string, value: unknown): Promise<null> =>
    invoke<null>("set_ext_conf", { extId, value }),

  deleteExtConf: (extId: string): Promise<boolean> =>
    invoke<boolean>("delete_ext_conf", { extId }),
};
