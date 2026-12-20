// LiWD - frontend types for the WSL assessment command (Phase 2).
//
// Mirrors `WslAssessmentDto` in `src-tauri/src/wsl.rs`. Keep both sides in
// sync when a field or a `NextAction` variant changes.

import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

import type { Distro } from "./distros";
import type { SupportedLanguage } from "./i18n";

export type NextAction =
  | "Ready"
  | "ImportDistro"
  | "ConvertDistroToV2"
  | "SetDefaultVersion2"
  | "InstallWsl2Elevated"
  | "RebootToFinishWslInstall"
  | "BlockedVirtualization";

export interface DistroInfo {
  name: string;
  state: string;
  version: number;
  isDefault: boolean;
}

export interface WslAssessment {
  nextAction: NextAction;
  distros: DistroInfo[];
  defaultVersion: number | null;
  detail: string;
  pendingInstallMarker: boolean;
}

/** Asks the Rust backend to assess the current WSL 2 state. */
export function assessWsl(): Promise<WslAssessment> {
  return invoke<WslAssessment>("assess_wsl");
}

/**
 * Asks the Rust backend for the user's Windows languages, in preference
 * order. The WebView language is not reliable for the initial language.
 */
export function windowsLanguages(): Promise<string[]> {
  return invoke<string[]>("windows_languages");
}

/**
 * Asks the Rust backend to install WSL 2 for the user.
 *
 * On Windows this triggers the UAC prompt and, after installation, the
 * pending marker tells LiWD to resume setup after the reboot.
 */
export function installWsl2(): Promise<void> {
  return invoke<void>("install_wsl2");
}

/**
 * Asks the Rust backend to import the LiWD rootfs into WSL 2 and create the
 * Linux user chosen on the setup screen.
 *
 * The password and language are validated again in Rust. The language is
 * applied to Ubuntu during registration.
 */
export function importDistro(
  username: string,
  password: string,
  language: SupportedLanguage,
  rootfsPath: string,
  distroName: string,
): Promise<void> {
  return invoke<void>("import_distro", {
    username,
    password,
    language,
    rootfsPath,
    distroName,
  });
}

/**
 * Downloads the chosen rootfs with progress and SHA-256 verification.
 * Returns the local path of the verified file.
 */
export function downloadRootfs(
  distro: Distro,
  language: SupportedLanguage,
): Promise<string> {
  return invoke<string>("download_rootfs", {
    url: distro.downloadUrl,
    sha256: distro.sha256,
    sizeBytes: distro.sizeBytes,
    parts: distro.parts ?? [],
    language,
  });
}

/** Asks the Rust backend to convert the LiWD distribution to WSL 2. */
export function convertDistroToV2(): Promise<void> {
  return invoke<void>("convert_distro_to_v2");
}

/** Asks the Rust backend to make WSL 2 the default version. */
export function setDefaultVersion2(): Promise<void> {
  return invoke<void>("set_default_version2");
}

/**
 * Asks the Rust backend to uninstall the LiWD distribution and remove
 * LiWD's application data. This deletes the Linux filesystem, so the UI
 * must ask the user to confirm first.
 */
export function uninstallDistro(distroName: string): Promise<void> {
  return invoke<void>("uninstall_distro", { distroName });
}

/**
 * Opens the user's home folder in Windows Explorer, so the user can
 * copy files out before an older version is replaced. Without a known
 * username the backend opens the distribution home folder instead.
 */
export function openDistroHome(
  distroName: string,
  username?: string,
): Promise<void> {
  return invoke<void>("open_distro_home", {
    distroName,
    username: username ?? null,
  });
}

/** Progress update emitted by the backend while Linux is installed. */
export interface InstallProgress {
  percent: number;
  stage: string;
}

/** Clamps a progress value reported by the backend to the 0 to 100 range. */
export function clampInstallPercent(value: number): number {
  if (!Number.isFinite(value)) {
    return 0;
  }
  return Math.min(100, Math.max(0, Math.round(value)));
}

/**
 * Listens for install progress updates from the backend. The returned
 * function stops listening; call it when the installation ends.
 */
export function onInstallProgress(
  handler: (progress: InstallProgress) => void,
): Promise<UnlistenFn> {
  return listen<InstallProgress>("install-progress", (event) => {
    handler({
      percent: clampInstallPercent(event.payload.percent),
      stage: event.payload.stage,
    });
  });
}

/** Opens the LiWD releases page in the default browser. */
export function isPackaged(): Promise<boolean> {
  return invoke<boolean>("is_packaged");
}

export function openReleasesPage(): Promise<void> {
  return invoke<void>("open_releases_page");
}
