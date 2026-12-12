//! LiWD - rootfs download with progress and SHA-256 verification.
//!
//! Uses the curl.exe that ships with Windows 11, so no new dependency
//! is needed. Downloads resume from the partial file when possible.

use std::path::{Path, PathBuf};

#[cfg(target_os = "windows")]
use std::process::{Command, Stdio};
#[cfg(target_os = "windows")]
use std::time::Duration;

use serde::Serialize;
#[cfg(target_os = "windows")]
use tauri::Emitter;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct InstallProgress {
    percent: u8,
    stage: &'static str,
}

#[cfg(target_os = "windows")]
fn no_window_command(program: &str) -> Command {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let mut command = Command::new(program);
    command.creation_flags(CREATE_NO_WINDOW);
    command
}

#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
fn validate_download(url: &str, sha256: &str, size_bytes: u64) -> Result<String, String> {
    if !url.starts_with("https://github.com/titenq/liwd/releases/download/")
        && !url.starts_with("http://127.0.0.1:")
    {
        return Err("Invalid download address.".to_string());
    }

    if sha256.len() != 64 || !sha256.chars().all(|ch| ch.is_ascii_hexdigit()) {
        return Err("Invalid SHA-256.".to_string());
    }

    if size_bytes == 0 {
        return Err("Invalid download size.".to_string());
    }

    let file_name = url
        .rsplit('/')
        .next()
        .filter(|name| name.ends_with(".tar.gz"))
        .filter(|name| {
            name.chars()
                .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_' | '.'))
        })
        .ok_or_else(|| "Invalid rootfs file name.".to_string())?;

    Ok(file_name.to_string())
}

/// Download progress occupies the first 60 percent of installation.
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
fn download_percent(downloaded_bytes: u64, size_bytes: u64) -> u8 {
    if size_bytes == 0 {
        return 0;
    }

    ((downloaded_bytes.min(size_bytes) as u128 * 60) / size_bytes as u128) as u8
}

#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
fn parse_certutil_sha256(output: &str) -> Option<String> {
    output.lines().find_map(|line| {
        let compact: String = line
            .chars()
            .filter(|ch| !ch.is_whitespace())
            .collect::<String>()
            .to_ascii_lowercase();

        (compact.len() == 64 && compact.chars().all(|ch| ch.is_ascii_hexdigit()))
            .then_some(compact)
    })
}

#[cfg(target_os = "windows")]
fn download_dir() -> Result<PathBuf, String> {
    let local_app_data = std::env::var_os("LOCALAPPDATA")
        .ok_or_else(|| "LOCALAPPDATA was not found.".to_string())?;
    let dir = PathBuf::from(local_app_data).join("LiWD").join("downloads");
    std::fs::create_dir_all(&dir)
        .map_err(|err| format!("Could not create the download folder: {err}"))?;
    Ok(dir)
}

#[cfg(target_os = "windows")]
fn sha256_of(path: &Path) -> Result<String, String> {
    let output = no_window_command("certutil.exe")
        .args(["-hashfile"])
        .arg(path)
        .arg("SHA256")
        .output()
        .map_err(|err| format!("Could not verify the download: {err}"))?;

    let text = String::from_utf8_lossy(&output.stdout);
    parse_certutil_sha256(&text)
        .ok_or_else(|| "Could not verify the download.".to_string())
}

#[cfg(target_os = "windows")]
fn emit_progress(app: &tauri::AppHandle, percent: u8) {
    let _ = app.emit(
        "install-progress",
        InstallProgress {
            percent,
            stage: "downloading",
        },
    );
}

/// Downloads the chosen rootfs and returns its local path.
#[tauri::command]
pub fn download_rootfs(
    app: tauri::AppHandle,
    url: String,
    sha256: String,
    size_bytes: u64,
) -> Result<String, String> {
    #[cfg(not(target_os = "windows"))]
    {
        let _ = (app, url, sha256, size_bytes);
        Err("Rootfs download is only available on Windows.".to_string())
    }

    #[cfg(target_os = "windows")]
    {
        let file_name = validate_download(&url, &sha256, size_bytes)?;
        let dir = download_dir()?;
        let final_path = dir.join(&file_name);
        let partial_path = dir.join(format!("{file_name}.part"));
        let expected = sha256.to_ascii_lowercase();

        if final_path.exists() && sha256_of(&final_path)? == expected {
            emit_progress(&app, 60);
            return Ok(final_path.to_string_lossy().into_owned());
        }

        emit_progress(&app, 0);
        let mut child = no_window_command("curl.exe")
            .args([
                "--location",
                "--fail",
                "--continue-at",
                "-",
                "--output",
            ])
            .arg(&partial_path)
            .arg(&url)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|err| format!("Could not start the download: {err}"))?;

        loop {
            if let Some(status) = child
                .try_wait()
                .map_err(|err| format!("Download failed: {err}"))?
            {
                if !status.success() {
                    return Err(
                        "Download failed. Check your connection and try again."
                            .to_string(),
                    );
                }
                break;
            }

            let downloaded = std::fs::metadata(&partial_path)
                .map(|metadata| metadata.len())
                .unwrap_or(0);
            emit_progress(&app, download_percent(downloaded, size_bytes));
            std::thread::sleep(Duration::from_millis(500));
        }

        if sha256_of(&partial_path)? != expected {
            let _ = std::fs::remove_file(&partial_path);
            return Err(
                "The downloaded file is corrupted. Please try again.".to_string(),
            );
        }

        if final_path.exists() {
            std::fs::remove_file(&final_path)
                .map_err(|err| format!("Could not replace the rootfs: {err}"))?;
        }
        std::fs::rename(&partial_path, &final_path)
            .map_err(|err| format!("Could not finish the download: {err}"))?;
        emit_progress(&app, 60);
        Ok(final_path.to_string_lossy().into_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const URL: &str = "https://github.com/titenq/liwd/releases/download/v0.2.0/liwd-ubuntu-26-04.tar.gz";
    const SHA: &str =
        "ef61eee6ca75cde208d2816e5199560ebecc6f2581b7ba19e69f7639e18bf6d0";

    #[test]
    fn accepts_a_release_rootfs() {
        assert_eq!(
            validate_download(URL, SHA, 1_500_000_000).unwrap(),
            "liwd-ubuntu-26-04.tar.gz"
        );
    }

    #[test]
    fn rejects_other_hosts() {
        assert!(validate_download("https://example.com/rootfs.tar.gz", SHA, 10).is_err());
    }

    #[test]
    fn download_progress_caps_at_sixty() {
        assert_eq!(download_percent(0, 100), 0);
        assert_eq!(download_percent(50, 100), 30);
        assert_eq!(download_percent(200, 100), 60);
    }

    #[test]
    fn parses_certutil_output() {
        let output = "SHA256 hash of file:\nEF61 EE E6 CA75 CDE2 08D2 816E 5199 560E BECC 6F25 81B7 BA19 E69F 7639 E18B F6D0\nCertUtil: done.";
        assert_eq!(parse_certutil_sha256(output).unwrap(), SHA);
    }
}
