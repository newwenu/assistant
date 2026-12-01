import type {
  BuildInfoDto,
  InstallMascotAssetResultDto,
  RiveManifestDto,
} from "@/types/protocol.contract";
import { tauriInvoke as invoke } from "./system/tauriInvoke";

function toSnakeCaseKey(key: string): string {
  return key.replace(/[A-Z]/g, (ch) => `_${ch.toLowerCase()}`);
}

function patchToSnakeCase(
  patch: Record<string, unknown>,
): Record<string, unknown> {
  const result: Record<string, unknown> = {};
  for (const [key, value] of Object.entries(patch)) {
    result[toSnakeCaseKey(key)] = value;
  }
  return result;
}

export const settingService = {
  getAppVersion: (): Promise<string> => invoke<string>("get_app_version"),

  getBuildInfo: (): Promise<BuildInfoDto> =>
    invoke<BuildInfoDto>("get_build_info"),

  getRustcVersion: (): Promise<string> => invoke<string>("get_rustc_version"),

  installMascotAsset: (
    assetType: string,
    filePath: string,
  ): Promise<InstallMascotAssetResultDto> =>
    invoke<InstallMascotAssetResultDto>("install_mascot_asset", {
      assetType,
      filePath,
    }),

  uninstallMascotAsset: (assetType: string): Promise<void> =>
    invoke("uninstall_mascot_asset", { assetType }),

  getMascotManifest: (assetType: string): Promise<RiveManifestDto | null> =>
    invoke<RiveManifestDto | null>("get_mascot_manifest", { assetType }),

  setMascotManifest: (
    assetType: string,
    manifest: RiveManifestDto,
  ): Promise<void> => invoke("set_mascot_manifest", { assetType, manifest }),

  patchConf: (group: string, patch: Record<string, unknown>): Promise<void> =>
    invoke("patch_conf", { group, patch: patchToSnakeCase(patch) }),

  appQuit: (): Promise<void> => invoke("app_quit"),
};
