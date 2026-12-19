// LiWD - which installed WSL distribution belongs to a distro card.
//
// Only one Linux per card. When a card moves to a new version, an older
// installed version is still recognized so the user can enter it or
// replace it, instead of the old system becoming invisible on disk.

import type { DistroCard } from "./distroCards";
import type { DistroId } from "./distros";

/** Older versions each card still recognizes, newest first. */
const PREVIOUS_VERSIONS: Partial<Record<DistroId, readonly string[]>> = {
  "linux-mint": ["22.3"],
};

export interface InstalledDistro {
  /** WSL distribution name, for example LiWD-Linux-mint-22-3. */
  name: string;
  /** Version shown to the user, for example 22.3. */
  version: string;
  /** True when this is the version the card currently offers. */
  isCurrent: boolean;
}

/** WSL distribution name LiWD gives a distro version. */
export function wslDistroName(id: DistroId, version: string): string {
  const capitalized = `${id[0].toUpperCase()}${id.slice(1)}`;
  return `LiWD-${capitalized}-${version.replace(/\./g, "-")}`;
}

/**
 * Finds the installed distribution for a card among the WSL names.
 * The current version wins; otherwise the newest recognized older
 * version is returned. The legacy plain "LiWD" name is Ubuntu.
 */
export function installedDistroForCard(
  card: Pick<DistroCard, "id" | "version">,
  wslNames: readonly string[],
): InstalledDistro | null {
  const currentName = wslDistroName(card.id, card.version);
  if (wslNames.includes(currentName)) {
    return { name: currentName, version: card.version, isCurrent: true };
  }
  if (card.id === "ubuntu" && wslNames.includes("LiWD")) {
    return { name: "LiWD", version: card.version, isCurrent: true };
  }
  for (const version of PREVIOUS_VERSIONS[card.id] ?? []) {
    const name = wslDistroName(card.id, version);
    if (wslNames.includes(name)) {
      return { name, version, isCurrent: false };
    }
  }
  return null;
}
