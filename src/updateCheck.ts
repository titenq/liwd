// LiWD - new version check against the GitHub releases of the project.
//
// Runs once on startup and never blocks the app: any failure, offline
// included, simply means no notice is shown.

const LATEST_RELEASE_API =
  "https://api.github.com/repos/titenq/liwd/releases/latest";
export const RELEASES_PAGE =
  "https://github.com/titenq/liwd/releases/latest";

/** Parses "0.3.0" or "v0.3.0" into numeric parts, or null. */
export function parseVersion(value: string): number[] | null {
  const match = /^v?(\d+)\.(\d+)\.(\d+)$/.exec(value.trim());
  if (!match) {
    return null;
  }
  return [Number(match[1]), Number(match[2]), Number(match[3])];
}

/** True when latest is a newer release than current. */
export function isNewerVersion(current: string, latest: string): boolean {
  const currentParts = parseVersion(current);
  const latestParts = parseVersion(latest);
  if (!currentParts || !latestParts) {
    return false;
  }
  for (let index = 0; index < 3; index += 1) {
    if (latestParts[index] !== currentParts[index]) {
      return latestParts[index] > currentParts[index];
    }
  }
  return false;
}

/**
 * Latest released version from GitHub, without the leading v, or null
 * when the check fails for any reason.
 */
export async function fetchLatestVersion(
  fetchFn: typeof fetch = fetch,
): Promise<string | null> {
  try {
    const response = await fetchFn(LATEST_RELEASE_API, {
      headers: { Accept: "application/vnd.github+json" },
    });
    if (!response.ok) {
      return null;
    }
    const data = (await response.json()) as { tag_name?: unknown };
    if (typeof data.tag_name !== "string") {
      return null;
    }
    const version = data.tag_name.replace(/^v/, "");
    return parseVersion(version) ? version : null;
  } catch {
    return null;
  }
}
