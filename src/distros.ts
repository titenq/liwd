export type DistroId =
  | "ubuntu"
  | "debian"
  | "linux-mint"
  | "kali"
  | "fedora"
  | "arch";

export interface DistroPart {
  downloadUrl: string;
  sizeBytes: number;
  sha256: string;
}

export interface Distro {
  id: DistroId;
  name: string;
  version: string;
  rootfsVersion: string;
  downloadUrl: string;
  sizeBytes: number;
  sha256: string;
  architecture: "x86_64";
  parts?: DistroPart[];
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
    parts,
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

  let parsedParts: DistroPart[] | undefined;
  if (parts !== undefined) {
    if (!Array.isArray(parts) || parts.length === 0) {
      return null;
    }
    parsedParts = [];
    for (const part of parts) {
      if (
        !isRecord(part) ||
        !isHttpsUrl(part.downloadUrl) ||
        typeof part.sizeBytes !== "number" ||
        !Number.isSafeInteger(part.sizeBytes) ||
        part.sizeBytes <= 0 ||
        !isSha256(part.sha256)
      ) {
        return null;
      }
      parsedParts.push({
        downloadUrl: part.downloadUrl,
        sizeBytes: part.sizeBytes,
        sha256: part.sha256,
      });
    }
    if (
      parsedParts.reduce((sum, part) => sum + part.sizeBytes, 0) !==
      sizeBytes
    ) {
      return null;
    }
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
    ...(parsedParts ? { parts: parsedParts } : {}),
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
