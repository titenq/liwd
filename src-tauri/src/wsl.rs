//! LiWD - thin WSL command layer for the Tauri backend (Phases 2 and 4).
//!
//! All decisions live in `wsl_detect` (pure and unit-tested). This module
//! only runs `wsl.exe`, decodes its UTF-16LE output, checks the pending
//! install marker, and returns the assessment to the frontend.

#[cfg(target_os = "windows")]
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;
#[cfg(target_os = "windows")]
use std::process::Stdio;

use serde::Serialize;
#[cfg(target_os = "windows")]
use tauri::{Emitter, Manager};

#[cfg(target_os = "windows")]
use crate::setup::xkb_layout_for_windows_klid;
use crate::setup::{locale_for_language, validate_setup, validate_username};
use crate::wsl_detect::{classify, decode_wsl_output, DistroInfo, WslAssessment};

/// Runs a console program without flashing a terminal window.
#[cfg(target_os = "windows")]
fn no_window_command(program: &str) -> Command {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let mut command = Command::new(program);
    command.creation_flags(CREATE_NO_WINDOW);
    command
}

#[cfg(not(target_os = "windows"))]
#[allow(dead_code)]
fn no_window_command(program: &str) -> Command {
    Command::new(program)
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DistroDto {
    pub name: String,
    pub state: String,
    pub version: u32,
    pub is_default: bool,
}

impl From<&DistroInfo> for DistroDto {
    fn from(distro: &DistroInfo) -> Self {
        Self {
            name: distro.name.clone(),
            state: distro.state.clone(),
            version: distro.version,
            is_default: distro.is_default,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WslAssessmentDto {
    /// One of the `NextAction` variant names, for example "Ready" or
    /// "InstallWsl2Elevated".
    pub next_action: String,
    pub distros: Vec<DistroDto>,
    pub default_version: Option<u32>,
    pub detail: String,
    pub pending_install_marker: bool,
}

impl WslAssessmentDto {
    fn from_assessment(assessment: &WslAssessment, pending_install_marker: bool) -> Self {
        Self {
            next_action: format!("{:?}", assessment.next_action),
            distros: assessment.distros.iter().map(DistroDto::from).collect(),
            default_version: assessment.default_version,
            detail: assessment.detail.clone(),
            pending_install_marker,
        }
    }
}

/// Marker written by `install-wsl2.ps1` before asking for a reboot.
/// On Windows: `%LOCALAPPDATA%\LiWD\wsl-install-pending.json`.
pub fn pending_marker_path() -> PathBuf {
    #[cfg(target_os = "windows")]
    {
        if let Some(local_app_data) = std::env::var_os("LOCALAPPDATA") {
            return PathBuf::from(local_app_data)
                .join("LiWD")
                .join("wsl-install-pending.json");
        }
    }

    // Development fallback (Linux/macOS): same file name under the user's
    // local share directory, so the flow can be exercised before dual boot.
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    home.join(".local")
        .join("share")
        .join("LiWD")
        .join("wsl-install-pending.json")
}

/// Name of the installed WSL distribution, for example
/// `LiWD-Ubuntu-26-04`. Written at import time; older installations
/// without the marker keep the plain `LiWD` name.
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
pub fn installed_distro_name() -> String {
    #[cfg(target_os = "windows")]
    {
        if let Some(local_app_data) = std::env::var_os("LOCALAPPDATA") {
            let marker = PathBuf::from(local_app_data)
                .join("LiWD")
                .join("distro.txt");
            if let Ok(name) = std::fs::read_to_string(marker) {
                let name = name.trim();
                if valid_distro_name(name) {
                    return name.to_string();
                }
            }
        }
    }
    "LiWD".to_string()
}

#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
fn valid_distro_name(name: &str) -> bool {
    name.starts_with("LiWD-")
        && name.len() <= 64
        && name
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '-')
}

fn run_wsl(args: &[&str]) -> Option<String> {
    let program = if cfg!(target_os = "windows") {
        "wsl.exe"
    } else {
        "wsl"
    };

    let output = no_window_command(program).args(args).output().ok()?;

    // Keep the text even when the command fails: messages such as the
    // virtualization error 0x80370102 are exactly what `classify` needs.
    let mut text = decode_wsl_output(&output.stdout);
    if text.trim().is_empty() {
        text = decode_wsl_output(&output.stderr);
    }

    if text.trim().is_empty() {
        None
    } else {
        Some(text)
    }
}

fn assess() -> WslAssessmentDto {
    let pending_install_marker = pending_marker_path().exists();
    let status = run_wsl(&["--status"]);
    let list = run_wsl(&["--list", "--verbose"]);
    let assessment = classify(status.as_deref(), list.as_deref(), pending_install_marker);
    WslAssessmentDto::from_assessment(&assessment, pending_install_marker)
}

/// Tauri command called by the frontend on the welcome/setup screen.
#[tauri::command]
pub fn assess_wsl() -> WslAssessmentDto {
    assess()
}

#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
fn install_script_candidates(resource_dir: Option<&Path>, current_dir: &Path) -> Vec<PathBuf> {
    let relative = Path::new("scripts").join("windows").join("install-wsl2.ps1");
    let mut candidates = Vec::new();

    if let Some(resource_dir) = resource_dir {
        candidates.push(resource_dir.join(&relative));
    }
    candidates.push(current_dir.join(&relative));
    // Development from `src-tauri/`: the script lives one level up.
    candidates.push(current_dir.join("..").join(&relative));

    candidates.dedup();
    candidates
}

/// Tauri command behind the "Install WSL 2" button.
///
/// On Windows it runs `scripts/windows/install-wsl2.ps1`, which relaunches
/// itself elevated through UAC, installs WSL 2 without a Store distribution,
/// and writes the pending marker before asking for a reboot.
#[tauri::command]
pub fn install_wsl2(app: tauri::AppHandle) -> Result<(), String> {
    #[cfg(not(target_os = "windows"))]
    {
        let _ = app;
        Err("WSL 2 installation is only available on Windows.".to_string())
    }

    #[cfg(target_os = "windows")]
    {
        let resource_dir = app.path().resource_dir().ok();
        let current_dir = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
        let script = install_script_candidates(resource_dir.as_deref(), &current_dir)
            .into_iter()
            .find(|candidate| candidate.exists())
            .ok_or_else(|| "install-wsl2.ps1 was not found.".to_string())?;

        let status = no_window_command("powershell.exe")
            .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-File"])
            .arg(&script)
            .status()
            .map_err(|err| format!("Could not start the WSL 2 installer: {err}"))?;

        if status.success() {
            Ok(())
        } else {
            Err(format!(
                "The WSL 2 installer finished with code {}.",
                status.code().unwrap_or(-1)
            ))
        }
    }
}

/// Extracts the KLID from `reg query` output for the first preloaded
/// Windows keyboard layout.
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
fn parse_windows_keyboard_klid(output: &str) -> Option<String> {
    output.split_whitespace().rev().find_map(|token| {
        let token = token.trim();
        (token.len() == 8 && token.chars().all(|ch| ch.is_ascii_hexdigit()))
            .then(|| token.to_ascii_uppercase())
    })
}

#[cfg(target_os = "windows")]
pub(crate) fn windows_keyboard_klid() -> Option<String> {
    let output = no_window_command("reg.exe")
        .args(["query", r"HKCU\Keyboard Layout\Preload", "/v", "1"])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    parse_windows_keyboard_klid(&String::from_utf8_lossy(&output.stdout))
}

/// Extracts language tags from `reg query` output for the Windows user
/// profile languages or locale name.
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
fn parse_windows_languages(output: &str) -> Vec<String> {
    let Some(values) = output.lines().find_map(|line| {
        ["REG_MULTI_SZ", "REG_SZ"]
            .iter()
            .find_map(|kind| line.split_once(kind).map(|(_, values)| values))
    }) else {
        return Vec::new();
    };

    values
        .split(|ch: char| ch.is_whitespace() || ch == '\0')
        .flat_map(|value| value.split(r"\0"))
        .map(str::trim)
        .filter(|value| {
            let mut parts = value.split('-');
            let Some(language) = parts.next() else {
                return false;
            };
            (2..=3).contains(&language.len())
                && language.chars().all(|ch| ch.is_ascii_alphabetic())
                && parts.all(|part| {
                    !part.is_empty() && part.chars().all(|ch| ch.is_ascii_alphanumeric())
                })
        })
        .map(ToOwned::to_owned)
        .collect()
}

#[cfg(target_os = "windows")]
fn detect_windows_languages() -> Vec<String> {
    for (key, value) in [
        (r"HKCU\Control Panel\International\User Profile", "Languages"),
        (r"HKCU\Control Panel\International", "LocaleName"),
    ] {
        let Ok(output) = no_window_command("reg.exe")
            .args(["query", key, "/v", value])
            .output()
        else {
            continue;
        };
        if !output.status.success() {
            continue;
        }
        let languages = parse_windows_languages(&String::from_utf8_lossy(&output.stdout));
        if !languages.is_empty() {
            return languages;
        }
    }
    Vec::new()
}

/// Returns the user's Windows languages in preference order. The WebView
/// language is not reliable for this, so the frontend asks the backend.
#[tauri::command]
pub fn windows_languages() -> Vec<String> {
    #[cfg(target_os = "windows")]
    {
        detect_windows_languages()
    }
    #[cfg(not(target_os = "windows"))]
    {
        Vec::new()
    }
}

/// Quotes a value for safe inclusion in the setup script sent to
/// `bash -s` through stdin. The password therefore never appears in a
/// command-line argument or process listing.
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
pub(crate) fn shell_quote(value: &str) -> String {
    format!("'{}'", value.replace('\'', "'\\''"))
}

/// Shell script run as root inside the imported distribution.
///
/// The whole script is fed to `bash -s` through stdin. Passing a
/// multi-line script and positional arguments through `wsl.exe` proved
/// unreliable in the first real Windows tests: the username arrived
/// empty both as an argument and through separate stdin reads.
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
fn configure_user_script(
    username: &str,
    locale: &str,
    keyboard_layout: &str,
    password: &str,
) -> String {
    format!(
        "set -e\nLIWD_USERNAME={}\nLIWD_LOCALE={}\nLIWD_KEYBOARD_LAYOUT={}\nLIWD_PASSWORD={}\n{}",
        shell_quote(username),
        shell_quote(locale),
        shell_quote(keyboard_layout),
        shell_quote(password),
        r#"
LIWD_GROUPS=""
for LIWD_GROUP in adm cdrom sudo wheel dip plugdev render video; do
  if getent group "$LIWD_GROUP" >/dev/null; then
    LIWD_GROUPS="${LIWD_GROUPS:+$LIWD_GROUPS,}$LIWD_GROUP"
  fi
done
if ! id "$LIWD_USERNAME" >/dev/null 2>&1; then
  useradd -m -s /bin/bash -G "$LIWD_GROUPS" "$LIWD_USERNAME"
else
  usermod -aG "$LIWD_GROUPS" "$LIWD_USERNAME"
fi
LIWD_PASSWORD_HASH=$(printf '%s' "$LIWD_PASSWORD" | openssl passwd -6 -stdin)
printf '%s:%s\n' "$LIWD_USERNAME" "$LIWD_PASSWORD_HASH" | chpasswd -e
case "$LIWD_LOCALE" in
  en_US.UTF-8) LIWD_LANGUAGE=en ;;
  pt_BR.UTF-8) LIWD_LANGUAGE=pt_BR:pt ;;
  es_ES.UTF-8) LIWD_LANGUAGE=es_ES:es ;;
  *) echo "Unsupported locale: $LIWD_LOCALE" >&2; exit 1 ;;
esac
if command -v update-locale >/dev/null; then
  update-locale LANG="$LIWD_LOCALE" LANGUAGE="$LIWD_LANGUAGE"
else
  printf 'LANG=%s\n' "$LIWD_LOCALE" > /etc/locale.conf
fi
install -d -o "$LIWD_USERNAME" -g "$LIWD_USERNAME" "/home/$LIWD_USERNAME/.config/environment.d"
printf 'LANG=%s\nLANGUAGE=%s\n' "$LIWD_LOCALE" "$LIWD_LANGUAGE" > "/home/$LIWD_USERNAME/.config/environment.d/10-liwd-language.conf"
chown "$LIWD_USERNAME:$LIWD_USERNAME" "/home/$LIWD_USERNAME/.config/environment.d/10-liwd-language.conf"
printf 'LANG=%s\nLANGUAGE=%s\n' "$LIWD_LOCALE" "$LIWD_LANGUAGE" > "/home/$LIWD_USERNAME/.pam_environment"
chown "$LIWD_USERNAME:$LIWD_USERNAME" "/home/$LIWD_USERNAME/.pam_environment"
install -d /var/lib/AccountsService/users
printf '[User]\nLanguage=%s\n' "$LIWD_LOCALE" > "/var/lib/AccountsService/users/$LIWD_USERNAME"
case "$LIWD_KEYBOARD_LAYOUT" in
  us|us+intl|us+dvorak|gb|br|br+abnt2|pt|es|es+deadtilde|latam) ;;
  *) echo "Unsupported keyboard layout: $LIWD_KEYBOARD_LAYOUT" >&2; exit 1 ;;
esac
LIWD_XKB_LAYOUT=${LIWD_KEYBOARD_LAYOUT%%+*}
if [ "$LIWD_KEYBOARD_LAYOUT" = "$LIWD_XKB_LAYOUT" ]; then
  LIWD_XKB_VARIANT=""
else
  LIWD_XKB_VARIANT=${LIWD_KEYBOARD_LAYOUT#*+}
fi
printf 'XKBMODEL="pc105"\nXKBLAYOUT="%s"\nXKBVARIANT="%s"\nXKBOPTIONS=""\nBACKSPACE="guess"\n' "$LIWD_XKB_LAYOUT" "$LIWD_XKB_VARIANT" > /etc/default/keyboard
install -d /etc/dconf/db/local.d
printf '[org/gnome/desktop/input-sources]\nsources=[(%s, %s)]\n' "'xkb'" "'$LIWD_KEYBOARD_LAYOUT'" > /etc/dconf/db/local.d/00-liwd-keyboard
dconf update 2>/dev/null || true
chown -R "$LIWD_USERNAME:$LIWD_USERNAME" "/home/$LIWD_USERNAME"
if [ -f /etc/arch-release ] || [ -f /etc/fedora-release ]; then
  locale-gen >/dev/null 2>&1 || true
  su - "$LIWD_USERNAME" -c "XDG_RUNTIME_DIR=/run/user/$(id -u "$LIWD_USERNAME") gsettings set org.gnome.desktop.input-sources sources \"[('xkb', '$LIWD_KEYBOARD_LAYOUT')]\"" >/dev/null 2>&1 || true
  LIWD_UID=$(id -u "$LIWD_USERNAME")
  loginctl enable-linger "$LIWD_USERNAME" >/dev/null 2>&1 || true
  install -d -o "$LIWD_USERNAME" -g "$LIWD_USERNAME" "/home/$LIWD_USERNAME/.local" "/home/$LIWD_USERNAME/.local/share" "/home/$LIWD_USERNAME/.local/share/gnome-remote-desktop"
  if [ ! -f "/home/$LIWD_USERNAME/.local/share/gnome-remote-desktop/tls.crt" ]; then
    openssl req -new -newkey rsa:2048 -days 3650 -nodes -x509 -subj "/CN=LiWD" -out "/home/$LIWD_USERNAME/.local/share/gnome-remote-desktop/tls.crt" -keyout "/home/$LIWD_USERNAME/.local/share/gnome-remote-desktop/tls.key" >/dev/null 2>&1
    chown -R "$LIWD_USERNAME:$LIWD_USERNAME" "/home/$LIWD_USERNAME/.local/share/gnome-remote-desktop"
  fi
  # grdctl writes the headless configuration through the user session
  # bus, so the user manager must be running before configuring it.
  # The documented order is key first, then certificate: setting the
  # certificate first can be rejected and leave it empty, which makes
  # the daemon refuse to listen. Verify and retry instead of
  # discarding the output.
  systemctl start "user@$LIWD_UID.service" >/dev/null 2>&1 || true
  LIWD_ATTEMPT=0
  while [ ! -S "/run/user/$LIWD_UID/bus" ] && [ "$LIWD_ATTEMPT" -lt 50 ]; do
    LIWD_ATTEMPT=$((LIWD_ATTEMPT + 1))
    sleep 0.2
  done
  LIWD_GRD_ENV="XDG_RUNTIME_DIR=/run/user/$LIWD_UID DBUS_SESSION_BUS_ADDRESS=unix:path=/run/user/$LIWD_UID/bus"
  LIWD_TLS_DIR="/home/$LIWD_USERNAME/.local/share/gnome-remote-desktop"
  LIWD_CONFIGURED=0
  LIWD_ATTEMPT=0
  while [ "$LIWD_ATTEMPT" -lt 5 ]; do
    LIWD_ATTEMPT=$((LIWD_ATTEMPT + 1))
    su - "$LIWD_USERNAME" -c "$LIWD_GRD_ENV grdctl --headless rdp set-tls-key $LIWD_TLS_DIR/tls.key" >/dev/null 2>&1 || true
    su - "$LIWD_USERNAME" -c "$LIWD_GRD_ENV grdctl --headless rdp set-tls-cert $LIWD_TLS_DIR/tls.crt" >/dev/null 2>&1 || true
    su - "$LIWD_USERNAME" -c "$LIWD_GRD_ENV grdctl --headless rdp enable" >/dev/null 2>&1 || true
    printf '%s' "$LIWD_PASSWORD" | su - "$LIWD_USERNAME" -c "$LIWD_GRD_ENV grdctl --headless rdp set-credentials $LIWD_USERNAME" >/dev/null 2>&1 || true
    if su - "$LIWD_USERNAME" -c "$LIWD_GRD_ENV grdctl --headless status" 2>/dev/null | grep -q "TLS certificate: $LIWD_TLS_DIR/tls.crt"; then
      LIWD_CONFIGURED=1
      break
    fi
    sleep 1
  done
  if [ "$LIWD_CONFIGURED" -ne 1 ] && [ -f /etc/arch-release ]; then
    echo "Could not configure the Arch remote desktop certificate." >&2
    exit 1
  fi
  systemctl enable "gnome-headless-session@$LIWD_USERNAME" >/dev/null 2>&1 || true
  chown -R "$LIWD_USERNAME:$LIWD_USERNAME" "/home/$LIWD_USERNAME/.local"
fi
sed -i "s/^default=.*/default=$LIWD_USERNAME/" /etc/wsl.conf
userdel -r liwduser 2>/dev/null || true
"#
    )
}

/// Progress update sent to the setup screen while Linux is installed.
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct InstallProgress {
    percent: u8,
    stage: &'static str,
}

#[cfg(target_os = "windows")]
fn emit_install_progress(app: &tauri::AppHandle, percent: u8, stage: &'static str) {
    let _ = app.emit(
        "install-progress",
        InstallProgress { percent, stage },
    );
}

/// Maps the growing imported filesystem to the import part of the
/// progress bar. WSL does not report import progress, so the estimate
/// uses four times the compressed rootfs size as the expected imported
/// size and caps the import stage at 90 percent. Downloading the
/// rootfs occupies the first 60 percent.
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
fn import_progress_percent(imported_bytes: u64, rootfs_bytes: u64) -> u8 {
    if rootfs_bytes == 0 {
        return 65;
    }
    let expected_bytes = rootfs_bytes.saturating_mul(4);
    let ratio = (imported_bytes as f64 / expected_bytes as f64).clamp(0.0, 1.0);
    65 + (ratio * 25.0).round() as u8
}

#[cfg(target_os = "windows")]
fn directory_size(path: &Path) -> u64 {
    let Ok(entries) = std::fs::read_dir(path) else {
        return 0;
    };
    entries
        .flatten()
        .map(|entry| {
            let entry_path = entry.path();
            if entry_path.is_dir() {
                directory_size(&entry_path)
            } else {
                entry.metadata().map(|metadata| metadata.len()).unwrap_or(0)
            }
        })
        .sum()
}

#[cfg(target_os = "windows")]
fn run_wsl_checked(args: &[&std::ffi::OsStr], action: &str) -> Result<(), String> {
    let output = no_window_command("wsl.exe")
        .args(args)
        .output()
        .map_err(|err| format!("Could not {action}: {err}"))?;

    if output.status.success() {
        Ok(())
    } else {
        let mut detail = decode_wsl_output(&output.stdout);
        if detail.trim().is_empty() {
            detail = decode_wsl_output(&output.stderr);
        }
        Err(format!("Could not {action}. {}", detail.trim()))
    }
}

/// Free space required before importing the rootfs.
///
/// The compressed rootfs is about 1.5 GB and the imported WSL filesystem
/// grows as the user installs packages and creates files. Requiring 8 GiB
/// avoids starting an installation that is likely to fail midway.
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
const REQUIRED_FREE_BYTES: u64 = 8 * 1024 * 1024 * 1024;

#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
fn has_enough_free_space(available_bytes: u64) -> bool {
    available_bytes >= REQUIRED_FREE_BYTES
}

#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
fn format_gib(bytes: u64) -> String {
    format!("{:.1}", bytes as f64 / 1024.0 / 1024.0 / 1024.0)
}

#[cfg(target_os = "windows")]
fn ensure_enough_free_space(path: &Path, language: &str) -> Result<(), String> {
    let available_bytes = fs2::available_space(path)
        .map_err(|err| format!("Could not check free disk space: {err}"))?;

    if has_enough_free_space(available_bytes) {
        Ok(())
    } else {
        let required = format_gib(REQUIRED_FREE_BYTES);
        let available = format_gib(available_bytes);
        Err(match language {
            "pt-BR" => format!(
                "Espaço livre insuficiente no disco. O LiWD precisa de pelo menos {required} GiB livres, mas só há {available} GiB disponíveis. Libere espaço e tente de novo."
            ),
            "es" => format!(
                "Espacio libre insuficiente en el disco. LiWD necesita al menos {required} GiB libres, pero solo hay {available} GiB disponibles. Libera espacio e inténtalo de nuevo."
            ),
            _ => format!(
                "Not enough free disk space. LiWD needs at least {required} GiB free, but only {available} GiB is available. Free up some space and try again."
            ),
        })
    }
}

/// Best-effort cleanup after a failed import or user configuration, so the
/// user can retry setup instead of being left with a half-installed distro.
#[cfg(target_os = "windows")]
fn cleanup_failed_import(install_dir: &Path, distro_name: &str) {
    let _ = no_window_command("wsl.exe")
        .args(["--unregister", distro_name])
        .output();
    let _ = std::fs::remove_dir_all(install_dir);
}

/// Localized guidance when WSL refuses to start because its kernel
/// component is outdated (issue #2), or None for any other failure.
///
/// The Windows message itself is localized, so detection uses the
/// stable parts: the error code and the aka.ms link Microsoft prints.
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
fn wsl_kernel_update_message(detail: &str, language: &str) -> Option<String> {
    let lower = detail.to_ascii_lowercase();
    let outdated = lower.contains("0x800701bc")
        || lower.contains("0x1bc")
        || lower.contains("aka.ms/wsl2kernel")
        || lower.contains("kernel component");
    if !outdated {
        return None;
    }
    Some(
        match language {
            "pt-BR" => "O kernel do WSL 2 está desatualizado. Abra o PowerShell como administrador, rode wsl --update, reinicie o Windows e tente de novo.",
            "es" => "El kernel de WSL 2 está desactualizado. Abre PowerShell como administrador, ejecuta wsl --update, reinicia Windows e inténtalo de nuevo.",
            _ => "The WSL 2 kernel is outdated. Open PowerShell as administrator, run wsl --update, restart Windows, and try again.",
        }
        .to_string(),
    )
}

/// Tauri command behind the setup form: import the LiWD rootfs into WSL 2
/// and create the Linux user chosen by the user.
///
/// Runs off the main thread: a synchronous command would freeze the
/// window for the whole import (issue #2).
#[tauri::command(async)]
pub fn import_distro(
    app: tauri::AppHandle,
    username: String,
    password: String,
    language: String,
    rootfs_path: String,
    distro_name: String,
) -> Result<(), String> {
    validate_setup(&username, &password)?;
    let locale = locale_for_language(&language)?;

    #[cfg(not(target_os = "windows"))]
    {
        let _ = app;
        let _ = locale;
        let _ = rootfs_path;
        let _ = distro_name;
        Err("Importing the LiWD distribution is only available on Windows.".to_string())
    }

    #[cfg(target_os = "windows")]
    {
        emit_install_progress(&app, 62, "checking");
        let keyboard_layout =
            xkb_layout_for_windows_klid(windows_keyboard_klid().as_deref(), &language);
        let rootfs = PathBuf::from(&rootfs_path);
        if !rootfs.exists() || !rootfs_path.ends_with(".tar.gz") {
            return Err("The downloaded rootfs was not found.".to_string());
        }

        let local_app_data = std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .ok_or_else(|| "LOCALAPPDATA is not set.".to_string())?;
        ensure_enough_free_space(&local_app_data, &language)?;

        if !valid_distro_name(&distro_name) {
            return Err("Invalid distribution name.".to_string());
        }
        let install_dir = local_app_data
            .join("LiWD")
            .join("wsl")
            .join(&distro_name);
        std::fs::create_dir_all(&install_dir)
            .map_err(|err| format!("Could not create the install directory: {err}"))?;

        emit_install_progress(&app, 65, "importing");
        let rootfs_bytes = std::fs::metadata(&rootfs)
            .map(|metadata| metadata.len())
            .unwrap_or(0);
        let import_result = (|| -> Result<(), String> {
            let mut child = no_window_command("wsl.exe")
                .arg("--import")
                .arg(&distro_name)
                .arg(&install_dir)
                .arg(&rootfs)
                .arg("--version")
                .arg("2")
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .spawn()
                .map_err(|err| {
                    format!("Could not import the LiWD distribution: {err}")
                })?;

            loop {
                match child.try_wait() {
                    Ok(Some(_)) => break,
                    Ok(None) => {
                        let percent = import_progress_percent(
                            directory_size(&install_dir),
                            rootfs_bytes,
                        );
                        emit_install_progress(&app, percent, "importing");
                        std::thread::sleep(std::time::Duration::from_millis(500));
                    }
                    Err(err) => {
                        return Err(format!(
                            "Could not import the LiWD distribution: {err}"
                        ));
                    }
                }
            }

            let output = child.wait_with_output().map_err(|err| {
                format!("Could not import the LiWD distribution: {err}")
            })?;
            if output.status.success() {
                Ok(())
            } else {
                let mut detail = decode_wsl_output(&output.stdout);
                if detail.trim().is_empty() {
                    detail = decode_wsl_output(&output.stderr);
                }
                Err(wsl_kernel_update_message(&detail, &language).unwrap_or_else(
                    || {
                        format!(
                            "Could not import the LiWD distribution. {}",
                            detail.trim()
                        )
                    },
                ))
            }
        })();
        if let Err(err) = import_result {
            cleanup_failed_import(&install_dir, &distro_name);
            return Err(err);
        }

        emit_install_progress(&app, 92, "configuring");
        let configure_result = (|| -> Result<(), String> {
            let mut child = no_window_command("wsl.exe")
                .args(["-d", &distro_name, "-u", "root", "--", "bash", "-s"])
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .spawn()
                .map_err(|err| format!("Could not configure the Linux user: {err}"))?;

            if let Some(mut stdin) = child.stdin.take() {
                write!(
                    stdin,
                    "{}",
                    configure_user_script(
                        &username,
                        locale,
                        keyboard_layout,
                        &password,
                    )
                )
                .map_err(|err| format!("Could not configure the Linux user: {err}"))?;
            }

            let output = child
                .wait_with_output()
                .map_err(|err| format!("Could not configure the Linux user: {err}"))?;
            if !output.status.success() {
                let mut detail = decode_wsl_output(&output.stdout);
                if detail.trim().is_empty() {
                    detail = decode_wsl_output(&output.stderr);
                }
                return Err(wsl_kernel_update_message(&detail, &language)
                    .unwrap_or_else(|| {
                        format!(
                            "Could not configure the Linux user. {}",
                            detail.trim()
                        )
                    }));
            }

            Ok(())
        })();
        if let Err(err) = configure_result {
            cleanup_failed_import(&install_dir, &distro_name);
            return Err(err);
        }

        emit_install_progress(&app, 97, "restarting");
        // Restart the distribution so the new default user takes effect.
        run_wsl_checked(
            &[
                std::ffi::OsStr::new("--terminate"),
                std::ffi::OsStr::new(&distro_name),
            ],
            "restart the LiWD distribution",
        )?;

        let _ = std::fs::write(
            local_app_data.join("LiWD").join("distro.txt"),
            &distro_name,
        );
        let _ = std::fs::remove_file(pending_marker_path());
        // The imported distribution is its own copy, so the downloaded
        // rootfs only wastes disk space from here on.
        let _ = std::fs::remove_file(&rootfs);
        emit_install_progress(&app, 100, "done");
        Ok(())
    }
}

#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
fn set_default_version_args() -> [&'static str; 2] {
    ["--set-default-version", "2"]
}

/// Tauri command used when the LiWD distribution exists but runs on WSL 1.
#[tauri::command]
pub fn convert_distro_to_v2() -> Result<(), String> {
    #[cfg(not(target_os = "windows"))]
    {
        Err("Converting the LiWD distribution is only available on Windows.".to_string())
    }

    #[cfg(target_os = "windows")]
    {
        let distro_name = installed_distro_name();
        let args = ["--set-version", distro_name.as_str(), "2"];
        let os_args: Vec<&std::ffi::OsStr> =
            args.iter().map(|arg| std::ffi::OsStr::new(arg)).collect();
        run_wsl_checked(&os_args, "convert the LiWD distribution to WSL 2")
    }
}

/// Tauri command used when WSL works but still defaults to version 1.
#[tauri::command]
pub fn set_default_version2() -> Result<(), String> {
    #[cfg(not(target_os = "windows"))]
    {
        Err("Setting the default WSL version is only available on Windows.".to_string())
    }

    #[cfg(target_os = "windows")]
    {
        let args = set_default_version_args();
        let os_args: Vec<&std::ffi::OsStr> =
            args.iter().map(|arg| std::ffi::OsStr::new(arg)).collect();
        run_wsl_checked(&os_args, "set WSL 2 as the default version")
    }
}

/// Tauri command behind the uninstall button.
///
/// Unregisters the LiWD distribution (deleting its Linux filesystem) and
/// removes LiWD's local and roaming application data. The frontend must
/// ask the user to confirm before calling this.
#[tauri::command]
pub fn uninstall_distro(distro_name: String) -> Result<(), String> {
    #[cfg(not(target_os = "windows"))]
    {
        let _ = distro_name;
        Err("Uninstalling the LiWD distribution is only available on Windows.".to_string())
    }

    #[cfg(target_os = "windows")]
    {
        let assessment = assess();
        if assessment
            .distros
            .iter()
            .any(|distro| distro.name == distro_name)
        {
            let _ = no_window_command("wsl.exe")
                .args(["--terminate", distro_name.as_str()])
                .output();

            let args = ["--unregister", distro_name.as_str()];
            let os_args: Vec<&std::ffi::OsStr> =
                args.iter().map(|arg| std::ffi::OsStr::new(arg)).collect();
            run_wsl_checked(&os_args, "uninstall the LiWD distribution")?;
        }

        let local_app_data = std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .ok_or_else(|| "LOCALAPPDATA is not set.".to_string())?;
        let dirs = [local_app_data
            .join("LiWD")
            .join("wsl")
            .join(&distro_name)];
        for dir in dirs {
            if dir.exists() {
                std::fs::remove_dir_all(&dir).map_err(|err| {
                    format!("Could not remove {}: {err}", dir.display())
                })?;
            }
        }

        Ok(())
    }
}

/// Explorer path of a distribution home folder, or None for a name
/// LiWD would never have created. The name comes from the frontend,
/// so it is validated before it reaches a command argument.
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
fn distro_home_unc(distro_name: &str, username: Option<&str>) -> Option<String> {
    let valid = distro_name == "LiWD"
        || (distro_name.starts_with("LiWD-")
            && distro_name
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '.'));
    if !valid {
        return None;
    }
    // A known username opens that user's folder directly. An unknown or
    // invalid one falls back to the distribution home folder.
    match username {
        Some(username) if validate_username(username).is_ok() => Some(format!(
            r"\\wsl.localhost\{distro_name}\home\{username}"
        )),
        _ => Some(format!(r"\\wsl.localhost\{distro_name}\home")),
    }
}

/// Tauri command behind "Open my files" in the replace flow.
///
/// Opens the distribution home folder in Windows Explorer so the user
/// can copy files out before an older version is replaced.
#[tauri::command]
pub fn open_distro_home(
    distro_name: String,
    username: Option<String>,
) -> Result<(), String> {
    #[cfg(not(target_os = "windows"))]
    {
        let _ = (distro_name, username);
        Err("Opening Linux files is only available on Windows.".to_string())
    }

    #[cfg(target_os = "windows")]
    {
        let path = distro_home_unc(&distro_name, username.as_deref())
            .ok_or_else(|| "Unknown LiWD distribution.".to_string())?;
        Command::new("explorer.exe")
            .arg(&path)
            .spawn()
            .map_err(|err| format!("Could not open {path}: {err}"))?;
        Ok(())
    }
}

/// Tauri command behind the update notice download button.
///
/// True when LiWD runs as a packaged (Microsoft Store) app. The Store
/// updates the app itself, so the GitHub update check must not run.
#[tauri::command]
pub fn is_packaged() -> bool {
    #[cfg(not(target_os = "windows"))]
    {
        false
    }

    #[cfg(target_os = "windows")]
    {
        // GetCurrentPackageFullName returns APPMODEL_ERROR_NO_PACKAGE
        // (15700) for unpackaged processes and ERROR_INSUFFICIENT_BUFFER
        // (122) when a package identity exists but the buffer is empty.
        unsafe extern "system" {
            fn GetCurrentPackageFullName(
                package_full_name_length: *mut u32,
                package_full_name: *mut u16,
            ) -> i32;
        }
        let mut length: u32 = 0;
        let result = unsafe {
            GetCurrentPackageFullName(&mut length, std::ptr::null_mut())
        };
        result != 15700
    }
}

/// Opens the fixed LiWD releases page in the default browser. The URL
/// is not taken from the frontend.
#[tauri::command]
pub fn open_releases_page() -> Result<(), String> {
    #[cfg(not(target_os = "windows"))]
    {
        Err("Opening the releases page is only available on Windows.".to_string())
    }

    #[cfg(target_os = "windows")]
    {
        Command::new("explorer.exe")
            .arg("https://github.com/titenq/liwd/releases/latest")
            .spawn()
            .map_err(|err| format!("Could not open the releases page: {err}"))?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wsl_detect::NextAction;

    #[test]
    fn dto_keeps_action_distros_and_marker() {
        let assessment = WslAssessment {
            next_action: NextAction::ImportDistro,
            distros: vec![DistroInfo {
                name: "Ubuntu-26.04".to_string(),
                state: "Running".to_string(),
                version: 2,
                is_default: true,
            }],
            default_version: Some(2),
            detail: "WSL 2 is working.".to_string(),
        };

        let dto = WslAssessmentDto::from_assessment(&assessment, true);

        assert_eq!(dto.next_action, "ImportDistro");
        assert_eq!(dto.distros.len(), 1);
        assert_eq!(dto.distros[0].name, "Ubuntu-26.04");
        assert!(dto.distros[0].is_default);
        assert_eq!(dto.default_version, Some(2));
        assert!(dto.pending_install_marker);
    }

    #[test]
    fn install_script_candidates_cover_bundle_and_development() {
        let candidates = install_script_candidates(
            Some(Path::new("/bundle")),
            Path::new("/project/src-tauri"),
        );

        assert_eq!(
            candidates[0],
            PathBuf::from("/bundle/scripts/windows/install-wsl2.ps1")
        );
        assert!(candidates.contains(&PathBuf::from(
            "/project/src-tauri/../scripts/windows/install-wsl2.ps1"
        )));
    }

    #[test]
    fn configure_script_sets_passwords_and_default_user() {
        let script = configure_user_script(
            "stanley",
            "pt_BR.UTF-8",
            "br+abnt2",
            "correct horse ' battery",
        );

        assert!(script.contains("openssl passwd -6 -stdin"));
        assert!(script.contains("chpasswd -e"));
        assert!(!script.contains("vncpasswd"));
        assert!(script.contains("default=$LIWD_USERNAME"));
        assert!(script.contains("update-locale LANG=\"$LIWD_LOCALE\""));
        assert!(script.contains("10-liwd-language.conf"));
        assert!(script.contains("AccountsService/users/$LIWD_USERNAME"));
        assert!(script.contains("/etc/default/keyboard"));
        assert!(script.contains("org/gnome/desktop/input-sources"));
        assert!(script.contains("00-liwd-keyboard"));
        assert!(!script.contains("\\'xkb\\'"));
        // The whole script goes to bash -s through stdin. WSL mangled
        // the multi-line script and its arguments in real Windows tests.
        assert!(script.contains("LIWD_USERNAME='stanley'"));
        assert!(script.contains("LIWD_LOCALE='pt_BR.UTF-8'"));
        assert!(script.contains("LIWD_KEYBOARD_LAYOUT='br+abnt2'"));
        assert!(script.contains("LIWD_PASSWORD='correct horse '\\'' battery'"));
        assert!(!script.contains("$1"));
        assert!(!script.contains("$2"));
        assert!(!script.contains("$3"));
    }

    #[test]
    fn import_progress_is_capped_during_import() {
        assert_eq!(import_progress_percent(0, 100), 65);
        assert_eq!(import_progress_percent(200, 100), 78);
        assert_eq!(import_progress_percent(400, 100), 90);
        assert_eq!(import_progress_percent(800, 100), 90);
        assert_eq!(import_progress_percent(10, 0), 65);
    }

    #[test]
    fn parses_the_windows_keyboard_klid_from_reg_output() {
        let output = "HKEY_CURRENT_USER\\Keyboard Layout\\Preload\n    1    REG_SZ    00010416\n";

        assert_eq!(
            parse_windows_keyboard_klid(output).as_deref(),
            Some("00010416")
        );
        assert_eq!(parse_windows_keyboard_klid("not found"), None);
    }

    #[test]
    fn parses_windows_languages_from_reg_output() {
        let languages = "HKEY_CURRENT_USER\\Control Panel\\International\\User Profile\n    Languages    REG_MULTI_SZ    pt-BR\\0en-US\n";
        let locale = "HKEY_CURRENT_USER\\Control Panel\\International\n    LocaleName    REG_SZ    pt-BR\n";

        assert_eq!(parse_windows_languages(languages), ["pt-BR", "en-US"]);
        assert_eq!(parse_windows_languages(locale), ["pt-BR"]);
        assert!(parse_windows_languages("not found").is_empty());
    }

    #[test]
    fn repair_commands_target_wsl2() {
        assert_eq!(set_default_version_args(), ["--set-default-version", "2"]);
    }

    #[test]
    fn free_space_check_uses_the_required_threshold() {
        assert!(!has_enough_free_space(REQUIRED_FREE_BYTES - 1));
        assert!(has_enough_free_space(REQUIRED_FREE_BYTES));
        assert!(has_enough_free_space(REQUIRED_FREE_BYTES + 1));
    }

    #[test]
    fn gib_formatting_uses_one_decimal_place() {
        assert_eq!(format_gib(REQUIRED_FREE_BYTES), "8.0");
        assert_eq!(format_gib(512 * 1024 * 1024), "0.5");
    }

    #[test]
    fn marker_path_uses_the_expected_file_name() {
        let path = pending_marker_path();
        assert_eq!(
            path.file_name().and_then(|name| name.to_str()),
            Some("wsl-install-pending.json")
        );
        assert!(path
            .parent()
            .and_then(|parent| parent.file_name())
            .and_then(|name| name.to_str())
            == Some("LiWD"));
    }

    #[test]
    fn distro_home_unc_accepts_only_liwd_names() {
        assert_eq!(
            distro_home_unc("LiWD-Linux-mint-22-3", None).as_deref(),
            Some(r"\\wsl.localhost\LiWD-Linux-mint-22-3\home")
        );
        assert_eq!(
            distro_home_unc("LiWD-Linux-mint-22-3", Some("titenq")).as_deref(),
            Some(r"\\wsl.localhost\LiWD-Linux-mint-22-3\home\titenq")
        );
        assert_eq!(
            distro_home_unc("LiWD", None).as_deref(),
            Some(r"\\wsl.localhost\LiWD\home")
        );
        // Invalid usernames fall back to the home folder, never escape it.
        assert_eq!(
            distro_home_unc("LiWD", Some("..\\evil")).as_deref(),
            Some(r"\\wsl.localhost\LiWD\home")
        );
        assert_eq!(
            distro_home_unc("LiWD", Some("root")).as_deref(),
            Some(r"\\wsl.localhost\LiWD\home")
        );
        assert_eq!(distro_home_unc("Ubuntu", Some("titenq")), None);
        assert_eq!(distro_home_unc("LiWD-..\\evil", None), None);
        assert_eq!(distro_home_unc("LiWD x", None), None);
    }

    #[test]
    fn kernel_update_message_matches_code_and_link() {
        let detail = "WSL 2 requires an update to its kernel component. \
                      For information please visit https://aka.ms/wsl2kernel";
        assert!(wsl_kernel_update_message(detail, "en")
            .unwrap()
            .contains("wsl --update"));
        assert!(wsl_kernel_update_message("Error: 0x800701bc", "pt-BR")
            .unwrap()
            .contains("desatualizado"));
        assert!(wsl_kernel_update_message("Error: 0x1bc", "es")
            .unwrap()
            .contains("desactualizado"));
        assert_eq!(wsl_kernel_update_message("Access is denied.", "en"), None);
    }
}
