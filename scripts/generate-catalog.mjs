import { createHash } from "node:crypto";
import { createReadStream } from "node:fs";
import { stat, writeFile } from "node:fs/promises";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const tag = process.argv[2] ?? "v0.2.0";
const rootfsPath = join(root, "dist", "liwd-rootfs-gnome.tar.gz");
const catalogPath = join(root, "src", "catalog.json");
const assetName = "liwd-rootfs-ubuntu-26.04.tar.gz";

async function sha256(path) {
  const hash = createHash("sha256");

  for await (const chunk of createReadStream(path)) {
    hash.update(chunk);
  }

  return hash.digest("hex");
}

const { size } = await stat(rootfsPath);

const catalog = {
  schemaVersion: 1,
  distros: [
    {
      id: "ubuntu",
      name: "Ubuntu",
      version: "26.04",
      rootfsVersion: "1",
      downloadUrl: `https://github.com/titenq/liwd/releases/download/${tag}/${assetName}`,
      sizeBytes: size,
      sha256: await sha256(rootfsPath),
      architecture: "x86_64",
    },
  ],
};

await writeFile(catalogPath, `${JSON.stringify(catalog, null, 2)}\n`);
console.log(`Wrote ${catalogPath}`);
