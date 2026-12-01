import { describe, expect, it } from "vitest";
import { featureCommand, pluginCommand } from "@/services/featureIpc";
import { serialDebugIpc } from "@/features/serial_debug/ipc";
import { timekeeperIpc } from "@/features/timekeeper/ipc";
import { vaultIpc } from "@/features/vault/ipc";

describe("featureIpc", () => {
  it("pluginCommand 拼接 plugin:<namespace>|<command>", () => {
    expect(pluginCommand("vault", "vault_init")).toBe(
      "plugin:vault|vault_init",
    );
  });

  it("featureCommand 按特性 ipc 命名空间拼命令名", () => {
    expect(featureCommand(vaultIpc, "vault_init")).toBe(
      "plugin:vault|vault_init",
    );
    expect(featureCommand(timekeeperIpc, "timekeeper_set_mode")).toBe(
      "plugin:timekeeper|timekeeper_set_mode",
    );
    expect(featureCommand(serialDebugIpc, "serial_open")).toBe(
      "plugin:serial-debug|serial_open",
    );
  });

  it("特性 ipc 常量的命名空间与契约取值一致", () => {
    expect(vaultIpc.namespace).toBe("vault");
    expect(timekeeperIpc.namespace).toBe("timekeeper");
    expect(serialDebugIpc.namespace).toBe("serial-debug");
  });
});
