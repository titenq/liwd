import { createHash } from "node:crypto";
import { createReadStream, existsSync } from "node:fs";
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
    id: "kali",
    name: "Kali Linux",
    version: "2026.3",
    rootfsFile: "liwd-kali-2026-3.tar.gz",
    assetName: "liwd-kali-2026-3.tar.gz",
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
  if (!existsSync(rootfsPath)) {
    continue;
  }
  const { size } = await stat(rootfsPath);
  distros.push({
    id: definition.id,
    name: definition.name,
    version: definition.version,
    rootfsVersion: "1",
    downloadUrl: local
      ? `http://127.0.0.1:8765/${definition.assetName}`
      : `https://github.com/titenq/liwd/releases/download/${tag}/${definition.assetName}`,
    sizeBytes: size,
    sha256: await sha256(rootfsPath),
    architecture: "x86_64",
  });
}

if (distros.length === 0) {
  throw new Error("No rootfs files found in dist/.");
}

const catalog = { schemaVersion: 1, distros };

await writeFile(catalogPath, `${JSON.stringify(catalog, null, 2)}\n`);
console.log(`Wrote ${catalogPath} with ${distros.length} distro(s)`);
