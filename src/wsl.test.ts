// LiWD - frontend test for the WSL assessment command (Phase 2).

import { beforeEach, describe, expect, it, vi } from "vitest";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import {
  assessWsl,
  clampInstallPercent,
  convertDistroToV2,
  importDistro,
  installWsl2,
  onInstallProgress,
  setDefaultVersion2,
  uninstallDistro,
  windowsLanguages,
  type InstallProgress,
  type WslAssessment,
} from "./wsl";

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(),
}));

vi.mock("@tauri-apps/api/event", () => ({
  listen: vi.fn(),
}));

const invokeMock = vi.mocked(invoke);
const listenMock = vi.mocked(listen);

describe("assessWsl", () => {
  beforeEach(() => {
    invokeMock.mockReset();
  });

  it("calls the assess_wsl command and returns its assessment", async () => {
    const assessment: WslAssessment = {
      nextAction: "InstallWsl2Elevated",
      distros: [],
      defaultVersion: null,
      detail: "WSL 2 is probably not installed.",
      pendingInstallMarker: false,
    };
    invokeMock.mockResolvedValue(assessment);

    await expect(assessWsl()).resolves.toEqual(assessment);
    expect(invokeMock).toHaveBeenCalledTimes(1);
    expect(invokeMock).toHaveBeenCalledWith("assess_wsl");
  });
});

describe("windowsLanguages", () => {
  beforeEach(() => {
    invokeMock.mockReset();
  });

  it("calls the windows_languages command and returns the languages", async () => {
    invokeMock.mockResolvedValue(["pt-BR", "en-US"]);

    await expect(windowsLanguages()).resolves.toEqual(["pt-BR", "en-US"]);
    expect(invokeMock).toHaveBeenCalledTimes(1);
    expect(invokeMock).toHaveBeenCalledWith("windows_languages");
  });
});

describe("installWsl2", () => {
  beforeEach(() => {
    invokeMock.mockReset();
  });

  it("calls the install_wsl2 command", async () => {
    invokeMock.mockResolvedValue(undefined);

    await expect(installWsl2()).resolves.toBeUndefined();
    expect(invokeMock).toHaveBeenCalledTimes(1);
    expect(invokeMock).toHaveBeenCalledWith("install_wsl2");
  });
});

describe("importDistro", () => {
  beforeEach(() => {
    invokeMock.mockReset();
  });

  it("calls the import_distro command with the chosen user and language", async () => {
    invokeMock.mockResolvedValue(undefined);

    await expect(
      importDistro(
        "stanley",
        "correct horse battery staple",
        "pt-BR",
        "C:\\LiWD\\downloads\\rootfs.tar.gz",
        "LiWD-Ubuntu-26-04",
      ),
    ).resolves.toBeUndefined();
    expect(invokeMock).toHaveBeenCalledTimes(1);
    expect(invokeMock).toHaveBeenCalledWith("import_distro", {
      username: "stanley",
      password: "correct horse battery staple",
      language: "pt-BR",
      rootfsPath: "C:\\LiWD\\downloads\\rootfs.tar.gz",
      distroName: "LiWD-Ubuntu-26-04",
    });
  });
});

describe("convertDistroToV2", () => {
  beforeEach(() => {
    invokeMock.mockReset();
  });

  it("calls the convert_distro_to_v2 command", async () => {
    invokeMock.mockResolvedValue(undefined);

    await expect(convertDistroToV2()).resolves.toBeUndefined();
    expect(invokeMock).toHaveBeenCalledTimes(1);
    expect(invokeMock).toHaveBeenCalledWith("convert_distro_to_v2");
  });
});

describe("setDefaultVersion2", () => {
  beforeEach(() => {
    invokeMock.mockReset();
  });

  it("calls the set_default_version2 command", async () => {
    invokeMock.mockResolvedValue(undefined);

    await expect(setDefaultVersion2()).resolves.toBeUndefined();
    expect(invokeMock).toHaveBeenCalledTimes(1);
    expect(invokeMock).toHaveBeenCalledWith("set_default_version2");
  });
});

describe("uninstallDistro", () => {
  beforeEach(() => {
    invokeMock.mockReset();
  });

  it("calls the uninstall_distro command", async () => {
    invokeMock.mockResolvedValue(undefined);

    await expect(uninstallDistro("LiWD-Ubuntu-26-04")).resolves.toBeUndefined();
    expect(invokeMock).toHaveBeenCalledTimes(1);
    expect(invokeMock).toHaveBeenCalledWith("uninstall_distro", {
      distroName: "LiWD-Ubuntu-26-04",
    });
  });
});

describe("clampInstallPercent", () => {
  it("rounds and clamps progress values to the 0 to 100 range", () => {
    expect(clampInstallPercent(42.4)).toBe(42);
    expect(clampInstallPercent(42.6)).toBe(43);
    expect(clampInstallPercent(-5)).toBe(0);
    expect(clampInstallPercent(150)).toBe(100);
    expect(clampInstallPercent(Number.NaN)).toBe(0);
  });
});

describe("onInstallProgress", () => {
  beforeEach(() => {
    listenMock.mockReset();
  });

  it("listens for install-progress events and forwards clamped updates", async () => {
    const unlisten = vi.fn();
    let listener: ((event: { payload: InstallProgress }) => void) | undefined;
    listenMock.mockImplementation(async (_event, handler) => {
      listener = handler as typeof listener;
      return unlisten;
    });
    const seen: InstallProgress[] = [];

    const stop = await onInstallProgress((progress) => seen.push(progress));
    expect(stop).toBe(unlisten);
    expect(listenMock).toHaveBeenCalledTimes(1);
    expect(listenMock).toHaveBeenCalledWith(
      "install-progress",
      expect.any(Function),
    );

    listener?.({ payload: { percent: 137, stage: "importing" } });
    listener?.({ payload: { percent: 42, stage: "configuring" } });
    expect(seen).toEqual([
      { percent: 100, stage: "importing" },
      { percent: 42, stage: "configuring" },
    ]);
  });
});
