import { describe, expect, it } from "vitest";
import { parseDistroCatalog } from "./distros";

const ubuntu = {
  id: "ubuntu",
  name: "Ubuntu",
  version: "26.04",
  rootfsVersion: "1",
  downloadUrl:
    "https://github.com/titenq/liwd/releases/download/v0.2.0/liwd-rootfs-ubuntu-26.04.tar.gz",
  sizeBytes: 1500000000,
  sha256:
    "ef61eee6ca75cde208d2816e5199560ebecc6f2581b7ba19e69f7639e18bf6d0",
  architecture: "x86_64",
};

describe("parseDistroCatalog", () => {
  it("accepts a valid catalog", () => {
    expect(
      parseDistroCatalog({ schemaVersion: 1, distros: [ubuntu] }),
    ).toEqual({ schemaVersion: 1, distros: [ubuntu] });
  });

  it("rejects an unknown schema version", () => {
    expect(
      parseDistroCatalog({ schemaVersion: 2, distros: [ubuntu] }),
    ).toBeNull();
  });

  it("rejects a non-HTTPS download URL", () => {
    expect(
      parseDistroCatalog({
        schemaVersion: 1,
        distros: [
          { ...ubuntu, downloadUrl: "http://example.com/rootfs.tar.gz" },
        ],
      }),
    ).toBeNull();
  });

  it("rejects an invalid SHA-256", () => {
    expect(
      parseDistroCatalog({
        schemaVersion: 1,
        distros: [{ ...ubuntu, sha256: "invalid" }],
      }),
    ).toBeNull();
  });

  it("rejects duplicate distro ids", () => {
    expect(
      parseDistroCatalog({
        schemaVersion: 1,
        distros: [ubuntu, ubuntu],
      }),
    ).toBeNull();
  });
});
