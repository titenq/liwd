import { describe, expect, it } from "vitest";
import {
  fetchLatestVersion,
  isNewerVersion,
  parseVersion,
} from "./updateCheck";

describe("parseVersion", () => {
  it("parses plain and v-prefixed versions", () => {
    expect(parseVersion("0.3.0")).toEqual([0, 3, 0]);
    expect(parseVersion("v0.3.0")).toEqual([0, 3, 0]);
  });

  it("rejects anything else", () => {
    expect(parseVersion("0.3")).toBeNull();
    expect(parseVersion("latest")).toBeNull();
    expect(parseVersion("")).toBeNull();
  });
});

describe("isNewerVersion", () => {
  it("detects a newer release", () => {
    expect(isNewerVersion("0.2.0", "0.3.0")).toBe(true);
    expect(isNewerVersion("0.2.0", "v1.0.0")).toBe(true);
    expect(isNewerVersion("0.2.9", "0.2.10")).toBe(true);
  });

  it("does not flag the same or an older release", () => {
    expect(isNewerVersion("0.3.0", "0.3.0")).toBe(false);
    expect(isNewerVersion("0.3.0", "0.2.0")).toBe(false);
    expect(isNewerVersion("0.3.0", "garbage")).toBe(false);
  });
});

describe("fetchLatestVersion", () => {
  it("returns the tag without the v", async () => {
    const fetchFn = async () =>
      ({
        ok: true,
        json: async () => ({ tag_name: "v0.3.0" }),
      }) as Response;
    await expect(fetchLatestVersion(fetchFn)).resolves.toBe("0.3.0");
  });

  it("returns null on HTTP or network failure", async () => {
    const httpFail = async () => ({ ok: false }) as Response;
    await expect(fetchLatestVersion(httpFail)).resolves.toBeNull();
    const networkFail = async () => {
      throw new Error("offline");
    };
    await expect(
      fetchLatestVersion(networkFail as typeof fetch),
    ).resolves.toBeNull();
  });
});
