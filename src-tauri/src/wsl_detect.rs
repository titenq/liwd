//! LiWD - WSL 2 state detection (Phase 2, product requirement).
//!
//! Requirement: LiWD must be smart enough to check whether WSL 2 is
//! installed and, if it is not, install or enable it for the user instead
//! of only showing manual instructions, as the original plan said.
//!
//! This module is deliberately PURE: it only receives text (`wsl --status`
//! and `wsl --list --verbose`) and returns a verdict plus the next action.
//! No Tauri, no `Command`, no Windows. That gives us two good things:
//!   1. everything can be tested here on Linux, before dual booting;
//!   2. the command-running layer in the Tauri Rust backend stays thin: it
//!      runs `wsl.exe`, decodes the output with `decode_wsl_output`, calls
//!      `classify`, and acts on `next_action`.
//!
//! Where to put it in the project: `src-tauri/src/wsl_detect.rs`, and in
//! `lib.rs`: `mod wsl_detect;`
//!
//! Real Windows gotcha: `wsl.exe` writes UTF-16LE (with BOM). If you read
//! its output as plain UTF-8, you get text full of `\0` and no parsing
//! works. `decode_wsl_output` handles that.

/// True for distributions installed by LiWD: the legacy plain `LiWD`
/// name and the current `LiWD-<distro>-<version>` names.
pub fn is_liwd_distro(name: &str) -> bool {
    name.eq_ignore_ascii_case("LiWD")
        || name
            .get(..5)
            .is_some_and(|prefix| prefix.eq_ignore_ascii_case("LiWD-"))
}

/// One distribution as shown by `wsl --list --verbose`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DistroInfo {
    pub name: String,
    pub state: String,
    pub version: u32,
    pub is_default: bool,
}

/// What the LiWD installer should do next.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NextAction {
    /// The LiWD distribution already exists and runs on WSL 2: go to Phase 3.
    Ready,
    /// WSL 2 works, but the LiWD distribution is not registered yet:
    /// run `wsl --import LiWD <destination> <rootfs.tar.gz>`.
    ImportDistro,
    /// The LiWD distribution exists, but on WSL 1: `wsl --set-version LiWD 2`.
    ConvertDistroToV2,
    /// No distribution on WSL 2 yet (default is 1):
    /// `wsl --set-default-version 2`.
    SetDefaultVersion2,
    /// WSL is not installed (or did not respond): install it elevated, with
    /// UAC, via `wsl --install --no-distribution`, write the pending marker,
    /// and ask for a reboot.
    InstallWsl2Elevated,
    /// The "I installed WSL, reboot still pending" marker exists: ask for
    /// the reboot and resume automatically when the app reopens.
    RebootToFinishWslInstall,
    /// Typical error 0x80370102: virtualization is disabled (BIOS) or the VM
    /// has no nested virtualization. No command fixes this; show the specific
    /// instruction instead of a generic error.
    BlockedVirtualization,
}

/// Classification result, ready to become an event or return value for the
/// frontend.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WslAssessment {
    pub next_action: NextAction,
    pub distros: Vec<DistroInfo>,
    pub default_version: Option<u32>,
    pub detail: String,
}

fn decode_utf16(bytes: &[u8], little_endian: bool) -> String {
    let units: Vec<u16> = bytes
        .chunks_exact(2)
        .map(|chunk| {
            if little_endian {
                u16::from_le_bytes([chunk[0], chunk[1]])
            } else {
                u16::from_be_bytes([chunk[0], chunk[1]])
            }
        })
        .collect();
    String::from_utf16_lossy(&units)
}

/// Decodes `wsl.exe` output: UTF-16LE or UTF-16BE, with or without a BOM,
/// or plain UTF-8, without losing anything along the way.
///
/// When its output is redirected to a pipe, `wsl.exe` can omit the BOM.
/// The NUL bytes in the high half of each UTF-16 code unit identify the
/// byte order for the Latin text WSL prints.
pub fn decode_wsl_output(bytes: &[u8]) -> String {
    if bytes.starts_with(&[0xFF, 0xFE]) {
        return decode_utf16(&bytes[2..], true);
    }
    if bytes.starts_with(&[0xFE, 0xFF]) {
        return decode_utf16(&bytes[2..], false);
    }

    if bytes.len() >= 4 && bytes.len() % 2 == 0 {
        let pairs = bytes.len() / 2;
        let little_endian_nuls = bytes
            .chunks_exact(2)
            .filter(|chunk| chunk[0] != 0 && chunk[1] == 0)
            .count();
        let big_endian_nuls = bytes
            .chunks_exact(2)
            .filter(|chunk| chunk[0] == 0 && chunk[1] != 0)
            .count();

        if little_endian_nuls > pairs / 2 {
            return decode_utf16(bytes, true);
        }
        if big_endian_nuls > pairs / 2 {
            return decode_utf16(bytes, false);
        }
    }

    String::from_utf8_lossy(bytes).into_owned()
}

/// Parses `wsl --list --verbose`:
///
/// ```text
///   NAME            STATE           VERSION
/// * Ubuntu-26.04    Running         2
///   LiWD            Stopped         2
/// ```
///
/// The leading `*` marks the default distribution. The name may contain
/// spaces, so we parse from the end: last token = VERSION, second to last =
/// STATE, the rest = name. Lines that do not end in a number (the header,
/// etc.) are ignored.
pub fn parse_list_verbose(text: &str) -> Vec<DistroInfo> {
    let mut distros = Vec::new();
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let (is_default, rest) = match trimmed.strip_prefix('*') {
            Some(r) => (true, r.trim_start()),
            None => (false, trimmed),
        };
        let tokens: Vec<&str> = rest.split_whitespace().collect();
        if tokens.len() < 3 {
            continue;
        }
        let version: u32 = match tokens.last().and_then(|t| t.parse().ok()) {
            Some(v) => v,
            None => continue, // header ("VERSION") and similar lines
        };
        let state = tokens[tokens.len() - 2].to_string();
        let name = tokens[..tokens.len() - 2].join(" ");
        distros.push(DistroInfo {
            name,
            state,
            version,
            is_default,
        });
    }
    distros
}

/// Extracts the default version from `wsl --status`, in English or
/// Portuguese:
///
/// ```text
/// Default Version: 2            (EN)
/// Versão padrão: 2              (PT-BR)
/// ```
pub fn parse_default_version(status_text: &str) -> Option<u32> {
    for line in status_text.lines() {
        let lower = line.to_lowercase();
        if lower.contains("default version") || lower.contains("versão padrão") {
            if let Some(last) = line.split_whitespace().last() {
                if let Ok(v) = last.trim_end_matches('.').parse::<u32>() {
                    return Some(v);
                }
            }
        }
    }
    None
}

/// The classic disabled-virtualization / no-nested-virt error.
fn has_virtualization_error(texts: &[Option<&str>]) -> bool {
    texts.iter().flatten().any(|t| {
        let lower = t.to_lowercase();
        lower.contains("0x80370102")
            || (lower.contains("virtual") && lower.contains("not enabled"))
            || (lower.contains("virtualização") && lower.contains("habilitada"))
    })
}

/// Classifies the WSL state from the two captured outputs.
///
/// - `status_text`: output of `wsl --status` (None if the command failed or
///   does not exist)
/// - `list_text`: output of `wsl --list --verbose` (same)
/// - `pending_install_marker`: true if the marker file
///   `%LOCALAPPDATA%\LiWD\wsl-install-pending.json` exists (we installed WSL
///   in a previous session and asked for a reboot; when the app reopens, we
///   resume from here).
pub fn classify(
    status_text: Option<&str>,
    list_text: Option<&str>,
    pending_install_marker: bool,
) -> WslAssessment {
    let distros = list_text.map(parse_list_verbose).unwrap_or_default();
    let default_version = status_text.and_then(parse_default_version);

    let build = |next_action: NextAction, detail: &str| WslAssessment {
        next_action,
        distros: distros.clone(),
        default_version,
        detail: detail.to_string(),
    };

    if has_virtualization_error(&[status_text, list_text]) {
        return build(
            NextAction::BlockedVirtualization,
            "Virtualization is disabled (error 0x80370102). Enable Intel \
             VT-x/AMD-V in the BIOS (or nested virtualization in the VM) and \
             try again.",
        );
    }

    if let Some(liwd) = distros
        .iter()
        .find(|d| is_liwd_distro(&d.name))
    {
        return if liwd.version == 2 {
            build(NextAction::Ready, "LiWD distribution registered on WSL 2.")
        } else {
            build(
                NextAction::ConvertDistroToV2,
                "The LiWD distribution exists, but on WSL 1; convert it with \
                 `wsl --set-version LiWD 2`.",
            )
        };
    }

    let any_v2 = distros.iter().any(|d| d.version == 2);

    if pending_install_marker && (any_v2 || default_version == Some(2)) {
        return build(
            NextAction::ImportDistro,
            "The reboot already happened and WSL 2 responds: clear the \
             pending marker and register the LiWD distribution with \
             `wsl --import`.",
        );
    }

    if pending_install_marker {
        return build(
            NextAction::RebootToFinishWslInstall,
            "WSL 2 was installed in a previous session. Restart Windows; \
             when LiWD reopens, installation continues automatically.",
        );
    }

    if status_text.is_none() && list_text.is_none() {
        return build(
            NextAction::InstallWsl2Elevated,
            "The `wsl` command did not respond: WSL 2 is probably not \
             installed. Install it elevated (UAC) with \
             `wsl --install --no-distribution`, write the marker, and ask \
             for a reboot.",
        );
    }

    if default_version == Some(1) || (!distros.is_empty() && !any_v2) {
        return build(
            NextAction::SetDefaultVersion2,
            "WSL is present, but nothing runs on WSL 2 yet: run \
             `wsl --set-default-version 2` and then import LiWD.",
        );
    }

    if any_v2 || default_version == Some(2) {
        return build(
            NextAction::ImportDistro,
            "WSL 2 is working; the LiWD distribution still needs to be \
             registered with `wsl --import`.",
        );
    }

    build(
        NextAction::InstallWsl2Elevated,
        "No evidence of WSL 2 (no v2 distributions and no default version \
         2): install it elevated and ask for a reboot.",
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIST_V2: &str = "  NAME                   STATE           VERSION\n\
                           * Ubuntu-26.04           Running         2\n\
                             LiWD                   Stopped         2\n";
    const LIST_WITHOUT_LIWD: &str = "  NAME                   STATE           VERSION\n\
                                     * Ubuntu-26.04           Running         2\n";
    const LIST_V1: &str = "  NAME                   STATE           VERSION\n\
                           * Ubuntu-26.04           Stopped         1\n";
    const STATUS_EN_V2: &str =
        "Default Distribution: Ubuntu-26.04\nDefault Version: 2\n";
    const STATUS_PT_V1: &str =
        "Distribuição padrão: Ubuntu-26.04\nVersão padrão: 1\n";

    #[test]
    fn liwd_on_v2_is_ready() {
        let a = classify(Some(STATUS_EN_V2), Some(LIST_V2), false);
        assert_eq!(a.next_action, NextAction::Ready);
        assert_eq!(a.default_version, Some(2));
        assert_eq!(a.distros.len(), 2);
        assert!(a.distros[0].is_default);
        assert_eq!(a.distros[1].name, "LiWD");
    }

    #[test]
    fn without_liwd_but_with_v2_imports() {
        let a = classify(Some(STATUS_EN_V2), Some(LIST_WITHOUT_LIWD), false);
        assert_eq!(a.next_action, NextAction::ImportDistro);
    }

    #[test]
    fn missing_wsl_installs() {
        let a = classify(None, None, false);
        assert_eq!(a.next_action, NextAction::InstallWsl2Elevated);
    }

    #[test]
    fn default_v1_in_pt_br_gets_fixed() {
        let a = classify(Some(STATUS_PT_V1), Some(LIST_V1), false);
        assert_eq!(a.next_action, NextAction::SetDefaultVersion2);
        assert_eq!(a.default_version, Some(1));
    }

    #[test]
    fn pending_marker_without_wsl2_asks_for_reboot() {
        let a = classify(None, None, true);
        assert_eq!(a.next_action, NextAction::RebootToFinishWslInstall);
    }

    #[test]
    fn pending_marker_after_reboot_with_wsl2_imports() {
        let a = classify(Some(STATUS_EN_V2), Some(LIST_WITHOUT_LIWD), true);
        assert_eq!(a.next_action, NextAction::ImportDistro);
    }

    #[test]
    fn virtualization_error_is_a_specific_blocker() {
        let err = "Error code: 0x80370102\nThe virtual machine could not be started \
                   because a required feature is not installed.";
        let a = classify(Some(err), None, false);
        assert_eq!(a.next_action, NextAction::BlockedVirtualization);
    }

    #[test]
    fn liwd_on_v1_gets_converted() {
        let list = "  NAME                   STATE           VERSION\n\
                    * LiWD                   Stopped         1\n";
        let a = classify(Some(STATUS_EN_V2), Some(list), false);
        assert_eq!(a.next_action, NextAction::ConvertDistroToV2);
    }

    #[test]
    fn parse_ignores_header_and_finds_default() {
        let d = parse_list_verbose(LIST_V2);
        assert_eq!(d.len(), 2);
        assert_eq!(d[0].name, "Ubuntu-26.04");
        assert_eq!(d[0].state, "Running");
        assert_eq!(d[0].version, 2);
        assert!(d[0].is_default);
        assert!(!d[1].is_default);
    }

    #[test]
    fn decodes_utf16le_from_wsl_exe() {
        let original = "  LiWD                   Stopped         2\n";
        let mut bytes: Vec<u8> = vec![0xFF, 0xFE];
        for u in original.encode_utf16() {
            bytes.extend_from_slice(&u.to_le_bytes());
        }
        assert_eq!(decode_wsl_output(&bytes), original);

        // And plain UTF-8 (for example redirected output) still works.
        assert_eq!(decode_wsl_output(original.as_bytes()), original);
    }

    #[test]
    fn decodes_utf16le_without_bom_from_redirected_wsl_exe() {
        let status = "Distribuição Padrão: Ubuntu-24.04\nVersão Padrão: 2\n";
        let list = "  NAME            STATE           VERSION\n\
                    * Ubuntu-24.04    Stopped         2\n";
        let encode = |text: &str| {
            text.encode_utf16()
                .flat_map(u16::to_le_bytes)
                .collect::<Vec<u8>>()
        };

        let decoded_status = decode_wsl_output(&encode(status));
        let decoded_list = decode_wsl_output(&encode(list));
        let assessment = classify(Some(&decoded_status), Some(&decoded_list), false);

        assert_eq!(decoded_status, status);
        assert_eq!(decoded_list, list);
        assert_eq!(assessment.next_action, NextAction::ImportDistro);
        assert_eq!(assessment.default_version, Some(2));
        assert_eq!(assessment.distros[0].name, "Ubuntu-24.04");
    }
}
