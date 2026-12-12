// LiWD - frontend calls for the desktop commands.
//
// Mirrors `start_desktop` and `stop_desktop` in
// `src-tauri/src/desktop.rs`.

import { invoke } from "@tauri-apps/api/core";

/** Connection details for the embedded IronRDP client. */
export interface DesktopConnection {
  proxyUrl: string;
  destination: string;
  proxyToken: string;
}

function generateProxyToken(): string {
  const bytes = new Uint8Array(32);
  crypto.getRandomValues(bytes);
  return Array.from(bytes, (byte) => byte.toString(16).padStart(2, "0")).join("");
}

/**
 * Asks the Rust backend to start the GNOME desktop inside the LiWD
 * distribution and the local RDCleanPath proxy. Resolves with the
 * connection details for the IronRDP client.
 */
export async function startDesktop(
  username: string,
  password: string,
  distroName: string,
): Promise<DesktopConnection> {
  const proxyToken = generateProxyToken();
  const connection = await invoke<Omit<DesktopConnection, "proxyToken">>(
    "start_desktop",
    { username, password, proxyToken, distroName },
  );
  return { ...connection, proxyToken };
}

/** Asks the Rust backend to stop the desktop and terminate the distro. */
export function stopDesktop(): Promise<void> {
  return invoke<void>("stop_desktop");
}
