// LiWD - frontend tests for the desktop commands.

import { beforeEach, describe, expect, it, vi } from "vitest";
import { invoke } from "@tauri-apps/api/core";
import { startDesktop, stopDesktop } from "./desktop";

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(),
}));

const invokeMock = vi.mocked(invoke);

describe("startDesktop", () => {
  beforeEach(() => {
    invokeMock.mockReset();
  });

  it("calls start_desktop with credentials and a generated proxy token", async () => {
    invokeMock.mockResolvedValue({
      proxyUrl: "ws://127.0.0.1:49152",
      destination: "127.0.0.1:3389",
    });

    const connection = await startDesktop("stanley", "secret-password", "LiWD-Ubuntu-26-04");

    expect(invokeMock).toHaveBeenCalledTimes(1);
    expect(invokeMock).toHaveBeenCalledWith("start_desktop", {
      username: "stanley",
      password: "secret-password",
      proxyToken: expect.stringMatching(/^[0-9a-f]{64}$/),
      distroName: "LiWD-Ubuntu-26-04",
    });
    expect(connection.proxyUrl).toBe("ws://127.0.0.1:49152");
    expect(connection.destination).toBe("127.0.0.1:3389");
    expect(connection.proxyToken).toMatch(/^[0-9a-f]{64}$/);
  });
});

describe("stopDesktop", () => {
  beforeEach(() => {
    invokeMock.mockReset();
  });

  it("calls the stop_desktop command", async () => {
    invokeMock.mockResolvedValue(undefined);

    await expect(stopDesktop()).resolves.toBeUndefined();
    expect(invokeMock).toHaveBeenCalledTimes(1);
    expect(invokeMock).toHaveBeenCalledWith("stop_desktop");
  });
});
