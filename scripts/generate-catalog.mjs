import { createHash } from "node:crypto";
import { createReadStream, existsSync, readFileSync } from "node:fs";
import { stat, writeFile } from "node:fs/promises";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const tag = process.argv[2] ?? "v0.2.0";
const local = process.env.LIWD_CATALOG_LOCAL === "1";
const catalogPath = join(root, "src", "catalog.json");

const definitions = [
  {
    id: "ubuntu",
    name: "Ubuntu",
    version: "26.04",
    rootfsFile: "liwd-ubuntu-26-04.tar.gz",
    assetName: "liwd-ubuntu-26-04.tar.gz",
  },
  {
    id: "debian",
    name: "Debian",
    version: "13.8",
    rootfsFile: "liwd-debian-13-8.tar.gz",
    assetName: "liwd-debian-13-8.tar.gz",
  },
  {
    id: "fedora",
    name: "Fedora",
    version: "45",
    rootfsFile: "liwd-fedora-45.tar.gz",
    assetName: "liwd-fedora-45.tar.gz",
  },
  {
    id: "kali",
    name: "Kali Linux",
    version: "2026.3",
    rootfsFile: "liwd-kali-2026-3.tar.gz",
    assetName: "liwd-kali-2026-3.tar.gz",
  },
  {
    id: "linux-mint",
    name: "Linux Mint",
    version: "22.3",
    rootfsFile: "liwd-mint-22-3.tar.gz",
    assetName: "liwd-mint-22-3.tar.gz",
  },
  {
    id: "arch",
    name: "Arch Linux",
    version: "Rolling",
    rootfsFile: "liwd-arch-rolling.tar.gz",
    assetName: "liwd-arch-rolling.tar.gz",
  },
];

async function sha256(path) {
  const hash = createHash("sha256");

  for await (const chunk of createReadStream(path)) {
    hash.update(chunk);
  }

  return hash.digest("hex");
}

const distros = [];

for (const definition of definitions) {
  const rootfsPath = join(root, "dist", definition.rootfsFile);
  const hashPath = `${rootfsPath}.sha256`;
  if (!existsSync(rootfsPath) && !existsSync(hashPath)) {
    continue;
  }
  let size = existsSync(rootfsPath) ? (await stat(rootfsPath)).size : 0;
  const parts = [];
  for (let index = 0; ; index += 1) {
    const partName = `${definition.assetName}.part${String(index).padStart(2, "0")}`;
    const partPath = join(root, "dist", partName);
    if (!existsSync(partPath)) {
      break;
    }
    const partStat = await stat(partPath);
    parts.push({
      downloadUrl: local
        ? `http://127.0.0.1:8765/${partName}`
        : `https://github.com/titenq/liwd/releases/download/${tag}/${partName}`,
      sizeBytes: partStat.size,
      sha256: await sha256(partPath),
    });
  }
  if (size === 0) {
    size = parts.reduce((sum, part) => sum + part.sizeBytes, 0);
  }
  if (size === 0) {
    continue;
  }
  const rootfsSha256 = existsSync(rootfsPath)
    ? await sha256(rootfsPath)
    : readFileSync(hashPath, "utf8").trim().split(/\s+/)[0];
  distros.push({
    id: definition.id,
    name: definition.name,
    version: definition.version,
    rootfsVersion: "1",
    downloadUrl: local
      ? `http://127.0.0.1:8765/${definition.assetName}`
      : `https://github.com/titenq/liwd/releases/download/${tag}/${definition.assetName}`,
    sizeBytes: size,
    sha256: rootfsSha256,
    architecture: "x86_64",
    ...(parts.length > 0 ? { parts } : {}),
  });
}

if (distros.length === 0) {
  throw new Error("No rootfs files found in dist/.");
}

const catalog = { schemaVersion: 1, distros };

await writeFile(catalogPath, `${JSON.stringify(catalog, null, 2)}\n`);
console.log(`Wrote ${catalogPath} with ${distros.length} distro(s)`);
