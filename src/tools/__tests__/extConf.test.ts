import { describe, it, expect, vi, beforeEach } from "vitest";

vi.mock("@/services/extConfService", () => ({
  extConfService: {
    getExtConf: vi.fn(),
    setExtConf: vi.fn(),
    deleteExtConf: vi.fn(),
  },
}));

import { extConfService } from "@/services/extConfService";
import { defineExtConfig } from "../framework/extConf";

const mockService = vi.mocked(extConfService);

const DEFAULTS = { baud: 115200, echo: true };

describe("defineExtConfig.load", () => {
  beforeEach(() => {
    mockService.getExtConf.mockReset();
    mockService.setExtConf.mockReset();
    mockService.deleteExtConf.mockReset();
  });

  it("returns a copy of defaults when nothing is stored", async () => {
    mockService.getExtConf.mockResolvedValue(null);

    const config = defineExtConfig("serial-debug", DEFAULTS);
    const loaded = await config.load();

    expect(loaded).toEqual(DEFAULTS);
    expect(loaded).not.toBe(DEFAULTS);
    expect(mockService.getExtConf).toHaveBeenCalledWith("serial-debug");
  });

  it("merges stored keys over defaults", async () => {
    mockService.getExtConf.mockResolvedValue({ value: { baud: 9600 } });

    const config = defineExtConfig("serial-debug", DEFAULTS);

    expect(await config.load()).toEqual({ baud: 9600, echo: true });
  });

  it("falls back to defaults for a non-object stored value", async () => {
    mockService.getExtConf.mockResolvedValue({ value: [1, 2] });

    const config = defineExtConfig("serial-debug", DEFAULTS);

    expect(await config.load()).toEqual(DEFAULTS);
  });

  it("forwards save and reset to the service", async () => {
    mockService.setExtConf.mockResolvedValue(null);
    mockService.deleteExtConf.mockResolvedValue(true);

    const config = defineExtConfig("serial-debug", DEFAULTS);

    await config.save({ baud: 9600, echo: false });
    expect(mockService.setExtConf).toHaveBeenCalledWith("serial-debug", {
      baud: 9600,
      echo: false,
    });

    expect(await config.reset()).toBe(true);
    expect(mockService.deleteExtConf).toHaveBeenCalledWith("serial-debug");
  });
});
