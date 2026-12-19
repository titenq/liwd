//! LiWD - rootfs download with progress and SHA-256 verification.
//!
//! Uses the curl.exe that ships with Windows 11, so no new dependency
//! is needed. Downloads resume from the partial file when possible.

#[cfg(target_os = "windows")]
use std::path::{Path, PathBuf};

#[cfg(target_os = "windows")]
use std::process::{Command, Stdio};
#[cfg(target_os = "windows")]
use std::time::Duration;

use serde::{Deserialize, Serialize};
#[cfg(target_os = "windows")]
use tauri::Emitter;

#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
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
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadPart {
    download_url: String,
    size_bytes: u64,
    sha256: String,
}

#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
fn validate_download(url: &str, sha256: &str, size_bytes: u64) -> Result<String, String> {
    if !url.starts_with("https://github.com/titenq/liwd/releases/download/") {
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
        .filter(|name| {
            name.ends_with(".tar.gz")
                || name
                    .rsplit_once(".tar.gz.part")
                    .is_some_and(|(_, suffix)| {
                        suffix.len() == 2
                            && suffix.chars().all(|ch| ch.is_ascii_digit())
                    })
        })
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

/// Localized message when the rootfs download fails, for example with
/// no internet connection or a connection that drops mid-download. The
/// partial file is kept, so trying again resumes where it stopped.
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
fn download_failed_message(language: &str) -> String {
    match language {
        "pt-BR" => "O download falhou. Verifique sua conexão com a internet e tente de novo. O download continua de onde parou.",
        "es" => "La descarga falló. Comprueba tu conexión a internet e inténtalo de nuevo. La descarga continúa donde se detuvo.",
        _ => "Download failed. Check your internet connection and try again. The download resumes where it stopped.",
    }
    .to_string()
}

/// Localized message when the downloaded rootfs does not match its
/// expected SHA-256.
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
fn download_corrupted_message(language: &str) -> String {
    match language {
        "pt-BR" => "O arquivo baixado está corrompido. Tente de novo.",
        "es" => "El archivo descargado está dañado. Inténtalo de nuevo.",
        _ => "The downloaded file is corrupted. Please try again.",
    }
    .to_string()
}

/// Downloads the chosen rootfs and returns its local path.
///
/// Runs off the main thread: a synchronous command would freeze the
/// window for the whole download (issue #2).
#[tauri::command(async)]
pub fn download_rootfs(
    app: tauri::AppHandle,
    url: String,
    sha256: String,
    size_bytes: u64,
    parts: Vec<DownloadPart>,
    language: String,
) -> Result<String, String> {
    #[cfg(not(target_os = "windows"))]
    {
        let _ = (app, url, sha256, size_bytes, parts, language);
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
        let downloads: Vec<DownloadPart> = if parts.is_empty() {
            vec![DownloadPart {
                download_url: url.clone(),
                size_bytes,
                sha256: sha256.clone(),
            }]
        } else {
            parts
        };
        let mut downloaded_before: u64 = 0;
        let _ = std::fs::remove_file(&partial_path);
        for part in &downloads {
            let part_file = validate_download(
                &part.download_url,
                &part.sha256,
                part.size_bytes,
            )?;
            let part_path = dir.join(&part_file);
            let part_partial = dir.join(format!("{part_file}.part"));
            if !(part_path.exists()
                && sha256_of(&part_path)? == part.sha256.to_ascii_lowercase())
            {
                let mut child = no_window_command("curl.exe")
                    .args([
                        "--location",
                        "--fail",
                        "--continue-at",
                        "-",
                        "--output",
                    ])
                    .arg(&part_partial)
                    .arg(&part.download_url)
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .spawn()
                    .map_err(|err| {
                        format!("Could not start the download: {err}")
                    })?;
                loop {
                    if let Some(status) = child
                        .try_wait()
                        .map_err(|err| format!("Download failed: {err}"))?
                    {
                        if !status.success() {
                            return Err(download_failed_message(&language));
                        }
                        break;
                    }
                    let downloaded = std::fs::metadata(&part_partial)
                        .map(|metadata| metadata.len())
                        .unwrap_or(0);
                    emit_progress(
                        &app,
                        download_percent(
                            downloaded_before + downloaded,
                            size_bytes,
                        ),
                    );
                    std::thread::sleep(Duration::from_millis(500));
                }
                if sha256_of(&part_partial)?
                    != part.sha256.to_ascii_lowercase()
                {
                    let _ = std::fs::remove_file(&part_partial);
                    return Err(download_corrupted_message(&language));
                }
                if part_path.exists() {
                    std::fs::remove_file(&part_path).map_err(|err| {
                        format!("Could not replace the rootfs part: {err}")
                    })?;
                }
                std::fs::rename(&part_partial, &part_path).map_err(|err| {
                    format!("Could not finish the download: {err}")
                })?;
            }
            if downloads.len() == 1 {
                std::fs::rename(&part_path, &partial_path).map_err(|err| {
                    format!("Could not finish the download: {err}")
                })?;
            } else {
                use std::io::Write;
                let mut joined = std::fs::OpenOptions::new()
                    .create(true)
                    .append(true)
                    .open(&partial_path)
                    .map_err(|err| {
                        format!("Could not join the rootfs parts: {err}")
                    })?;
                let mut part_file = std::fs::File::open(&part_path)
                    .map_err(|err| {
                        format!("Could not read a rootfs part: {err}")
                    })?;
                std::io::copy(&mut part_file, &mut joined).map_err(|err| {
                    format!("Could not join the rootfs parts: {err}")
                })?;
                joined.flush().map_err(|err| {
                    format!("Could not join the rootfs parts: {err}")
                })?;
                let _ = std::fs::remove_file(&part_path);
            }
            downloaded_before += part.size_bytes;
            emit_progress(&app, download_percent(downloaded_before, size_bytes));
        }

        if sha256_of(&partial_path)? != expected {
            let _ = std::fs::remove_file(&partial_path);
            return Err(
                download_corrupted_message(&language),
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
    fn download_messages_are_localized() {
        assert!(download_failed_message("en").contains("internet connection"));
        assert!(download_failed_message("pt-BR").contains("conexão com a internet"));
        assert!(download_failed_message("es").contains("conexión a internet"));
        assert!(download_failed_message("fr").contains("internet connection"));
        assert!(download_corrupted_message("pt-BR").contains("corrompido"));
        assert!(download_corrupted_message("es").contains("dañado"));
        assert!(download_corrupted_message("en").contains("corrupted"));
    }

    #[test]
    fn parses_certutil_output() {
        let output = "SHA256 hash of file:\nEF61 EE E6 CA75 CDE2 08D2 816E 5199 560E BECC 6F25 81B7 BA19 E69F 7639 E18B F6D0\nCertUtil: done.";
        assert_eq!(parse_certutil_sha256(output).unwrap(), SHA);
    }
}
