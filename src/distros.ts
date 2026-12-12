export type DistroId =
  | "ubuntu"
  | "debian"
  | "linux-mint"
  | "kali"
  | "fedora"
  | "arch";

export interface Distro {
  id: DistroId;
  name: string;
  version: string;
  rootfsVersion: string;
  downloadUrl: string;
  sizeBytes: number;
  sha256: string;
  architecture: "x86_64";
}

export interface DistroCatalog {
  schemaVersion: 1;
  distros: Distro[];
}

const DISTRO_IDS: readonly DistroId[] = [
  "ubuntu",
  "debian",
  "linux-mint",
  "kali",
  "fedora",
  "arch",
];

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null;
}

function isDistroId(value: unknown): value is DistroId {
  return (
    typeof value === "string" &&
    DISTRO_IDS.includes(value as DistroId)
  );
}

function isNonEmptyString(value: unknown): value is string {
  return typeof value === "string" && value.trim().length > 0;
}

function isHttpsUrl(value: unknown): value is string {
  if (!isNonEmptyString(value)) {
    return false;
  }

  try {
    const url = new URL(value);
    return (
      url.protocol === "https:" ||
      (url.protocol === "http:" && url.hostname === "127.0.0.1")
    );
  } catch {
    return false;
  }
}

function isSha256(value: unknown): value is string {
  return typeof value === "string" && /^[0-9a-f]{64}$/.test(value);
}

function parseDistro(value: unknown): Distro | null {
  if (!isRecord(value)) {
    return null;
  }

  const {
    id,
    name,
    version,
    rootfsVersion,
    downloadUrl,
    sizeBytes,
    sha256,
    architecture,
  } = value;

  if (
    !isDistroId(id) ||
    !isNonEmptyString(name) ||
    !isNonEmptyString(version) ||
    !isNonEmptyString(rootfsVersion) ||
    !isHttpsUrl(downloadUrl) ||
    typeof sizeBytes !== "number" ||
    !Number.isSafeInteger(sizeBytes) ||
    sizeBytes <= 0 ||
    !isSha256(sha256) ||
    architecture !== "x86_64"
  ) {
    return null;
  }

  return {
    id,
    name,
    version,
    rootfsVersion,
    downloadUrl,
    sizeBytes,
    sha256,
    architecture,
  };
}

export function parseDistroCatalog(value: unknown): DistroCatalog | null {
  if (!isRecord(value) || value.schemaVersion !== 1) {
    return null;
  }

  if (!Array.isArray(value.distros) || value.distros.length === 0) {
    return null;
  }

  const distros: Distro[] = [];
  const seen = new Set<DistroId>();

  for (const item of value.distros) {
    const distro = parseDistro(item);

    if (distro === null || seen.has(distro.id)) {
      return null;
    }

    seen.add(distro.id);
    distros.push(distro);
  }

  return {
    schemaVersion: 1,
    distros,
  };
}
