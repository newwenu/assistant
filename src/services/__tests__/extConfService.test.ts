import { describe, it, expect, vi, beforeEach } from "vitest";

vi.mock("../system/tauriInvoke", () => ({
  tauriInvoke: vi.fn(),
}));

import { tauriInvoke as invoke } from "../system/tauriInvoke";
import { extConfService } from "../extConfService";

const mockInvoke = vi.mocked(invoke);

describe("extConfService", () => {
  beforeEach(() => {
    mockInvoke.mockReset();
  });

  it("passes extId as camelCase argument for get_ext_conf", async () => {
    mockInvoke.mockResolvedValue({ value: { baud: 115200 } });

    const stored = await extConfService.getExtConf("serial-debug");

    expect(mockInvoke).toHaveBeenCalledWith("get_ext_conf", {
      extId: "serial-debug",
    });
    expect(stored).toEqual({ value: { baud: 115200 } });
  });

  it("keeps a null result as the not-set state", async () => {
    mockInvoke.mockResolvedValue(null);

    expect(await extConfService.getExtConf("serial-debug")).toBeNull();
  });

  it("forwards an opaque value to set_ext_conf untouched", async () => {
    mockInvoke.mockResolvedValue(null);
    const value = { baud: 115200, history: [{ at: 1 }] };

    await extConfService.setExtConf("serial-debug", value);

    expect(mockInvoke).toHaveBeenCalledWith("set_ext_conf", {
      extId: "serial-debug",
      value,
    });
  });

  it("returns the boolean reported by delete_ext_conf", async () => {
    mockInvoke.mockResolvedValue(true);

    expect(await extConfService.deleteExtConf("serial-debug")).toBe(true);
    expect(mockInvoke).toHaveBeenCalledWith("delete_ext_conf", {
      extId: "serial-debug",
    });
  });
});
