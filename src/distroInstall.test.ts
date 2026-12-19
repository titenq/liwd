import { describe, expect, it } from "vitest";
import { installedDistroForCard, wslDistroName } from "./distroInstall";

const mint = { id: "linux-mint", version: "27" } as const;
const ubuntu = { id: "ubuntu", version: "26.04" } as const;

describe("wslDistroName", () => {
  it("builds the versioned WSL name", () => {
    expect(wslDistroName("linux-mint", "27")).toBe("LiWD-Linux-mint-27");
    expect(wslDistroName("linux-mint", "22.3")).toBe(
      "LiWD-Linux-mint-22-3",
    );
    expect(wslDistroName("ubuntu", "26.04")).toBe("LiWD-Ubuntu-26-04");
  });
});

describe("installedDistroForCard", () => {
  it("recognizes the current Mint 27 install", () => {
    expect(installedDistroForCard(mint, ["LiWD-Linux-mint-27"])).toEqual({
      name: "LiWD-Linux-mint-27",
      version: "27",
      isCurrent: true,
    });
  });

  it("recognizes an older Mint 22.3 install as not current", () => {
    expect(installedDistroForCard(mint, ["LiWD-Linux-mint-22-3"])).toEqual({
      name: "LiWD-Linux-mint-22-3",
      version: "22.3",
      isCurrent: false,
    });
  });

  it("prefers the current version when both exist", () => {
    expect(
      installedDistroForCard(mint, [
        "LiWD-Linux-mint-22-3",
        "LiWD-Linux-mint-27",
      ])?.isCurrent,
    ).toBe(true);
  });

  it("returns null when nothing for the card is installed", () => {
    expect(installedDistroForCard(mint, ["LiWD-Ubuntu-26-04"])).toBeNull();
    expect(installedDistroForCard(mint, [])).toBeNull();
  });

  it("keeps recognizing the legacy plain LiWD name as Ubuntu", () => {
    expect(installedDistroForCard(ubuntu, ["LiWD"])).toEqual({
      name: "LiWD",
      version: "26.04",
      isCurrent: true,
    });
  });
});
