//! LiWD - setup input validation (Phase 2).
//!
//! Pure validation for the Linux username, password, and language chosen on
//! the setup screen. Keeping this separate from the WSL commands means every
//! rule can be unit-tested on Linux, long before the Windows dual boot.

const RESERVED_USERNAMES: &[&str] = &["root", "liwduser", "nobody", "daemon", "systemd-network"];

/// Validates a Linux username for the LiWD distribution.
///
/// Rules: 1 to 32 characters, starts with a lowercase letter or underscore,
/// then lowercase letters, digits, underscores, or hyphens. Reserved system
/// names and the temporary build user are rejected.
pub fn validate_username(username: &str) -> Result<(), String> {
    if username.is_empty() || username.len() > 32 {
        return Err("Username must be between 1 and 32 characters.".to_string());
    }

    let mut chars = username.chars();
    let first = chars.next().expect("username is not empty");
    if !(first.is_ascii_lowercase() || first == '_') {
        return Err(
            "Username must start with a lowercase letter or underscore.".to_string(),
        );
    }

    if !chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '-') {
        return Err(
            "Username may only contain lowercase letters, digits, underscores, and hyphens."
                .to_string(),
        );
    }

    if RESERVED_USERNAMES.contains(&username) {
        return Err("That username is reserved. Choose another one.".to_string());
    }

    Ok(())
}

/// Validates the Linux password chosen on the setup screen.
///
/// The password must have between 8 and 32 characters. Spaces and special
/// characters are allowed. Control characters are rejected because the
/// password is later fed to tools such as `chpasswd` and `grdctl` through
/// standard input.
pub fn validate_password(password: &str) -> Result<(), String> {
    if !(8..=32).contains(&password.chars().count()) {
        return Err("Password must be between 8 and 32 characters.".to_string());
    }

    if password.chars().any(|c| c.is_control()) {
        return Err("Password must not contain control characters.".to_string());
    }

    Ok(())
}

/// Maps a LiWD interface language to the Ubuntu locale installed in the
/// rootfs. Unknown languages are rejected instead of being interpolated
/// into a shell command.
#[cfg_attr(not(test), allow(dead_code))]
pub fn locale_for_language(language: &str) -> Result<&'static str, String> {
    match language {
        "en" => Ok("en_US.UTF-8"),
        "pt-BR" => Ok("pt_BR.UTF-8"),
        "es" => Ok("es_ES.UTF-8"),
        _ => Err("Unsupported language.".to_string()),
    }
}

/// Maps a Windows keyboard layout identifier (KLID) to the equivalent
/// GNOME/XKB input source. Unknown layouts fall back to a safe layout for
/// the selected interface language, so keyboard detection never blocks
/// registration.
#[cfg_attr(not(test), allow(dead_code))]
pub fn xkb_layout_for_windows_klid(
    klid: Option<&str>,
    language: &str,
) -> &'static str {
    match klid.map(|value| value.trim().to_ascii_uppercase()).as_deref() {
        Some("00000409") => "us",
        Some("00020409") => "us+intl",
        Some("00010409") => "us+dvorak",
        Some("00000809") => "gb",
        Some("00000416") => "br",
        Some("00010416") => "br",
        Some("00000816") => "pt",
        Some("0000040A") => "es",
        Some("0001040A") => "es+deadtilde",
        Some("0000080A") => "latam",
        _ => match language {
            "pt-BR" => "br",
            "es" => "es",
            _ => "us",
        },
    }
}

/// Validates the whole setup form in one call.
pub fn validate_setup(username: &str, password: &str) -> Result<(), String> {
    validate_username(username)?;
    validate_password(password)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_a_normal_username() {
        assert!(validate_username("stanley").is_ok());
        assert!(validate_username("stanley_dev-1").is_ok());
        assert!(validate_username("_dev").is_ok());
    }

    #[test]
    fn rejects_invalid_usernames() {
        assert!(validate_username("").is_err());
        assert!(validate_username("Stanley").is_err());
        assert!(validate_username("1stanley").is_err());
        assert!(validate_username("stanley dev").is_err());
        assert!(validate_username("stanley!").is_err());
        assert!(validate_username(&"a".repeat(33)).is_err());
    }

    #[test]
    fn rejects_reserved_usernames() {
        assert!(validate_username("root").is_err());
        assert!(validate_username("liwduser").is_err());
    }

    #[test]
    fn accepts_a_long_enough_password() {
        assert!(validate_password("12345678").is_ok());
        assert!(validate_password("a much longer passphrase").is_ok());
        assert!(validate_password("letters 123 -_ !@#").is_ok());
    }

    #[test]
    fn rejects_short_or_control_passwords() {
        assert!(validate_password("short").is_err());
        assert!(validate_password(&"a".repeat(33)).is_err());
        assert!(validate_password("long enough\nbut with newline").is_err());
    }

    #[test]
    fn maps_supported_languages_to_ubuntu_locales() {
        assert_eq!(locale_for_language("en"), Ok("en_US.UTF-8"));
        assert_eq!(locale_for_language("pt-BR"), Ok("pt_BR.UTF-8"));
        assert_eq!(locale_for_language("es"), Ok("es_ES.UTF-8"));
    }

    #[test]
    fn rejects_unsupported_languages() {
        assert!(locale_for_language("").is_err());
        assert!(locale_for_language("fr").is_err());
        assert!(locale_for_language("pt_BR.UTF-8").is_err());
    }

    #[test]
    fn maps_windows_keyboard_layouts_to_xkb() {
        assert_eq!(xkb_layout_for_windows_klid(Some("00000409"), "en"), "us");
        assert_eq!(
            xkb_layout_for_windows_klid(Some("00020409"), "en"),
            "us+intl"
        );
        assert_eq!(
            xkb_layout_for_windows_klid(Some("00010416"), "pt-BR"),
            "br"
        );
        assert_eq!(xkb_layout_for_windows_klid(Some("0000040a"), "es"), "es");
    }

    #[test]
    fn unknown_keyboard_layout_falls_back_to_the_language() {
        assert_eq!(xkb_layout_for_windows_klid(None, "pt-BR"), "br");
        assert_eq!(
            xkb_layout_for_windows_klid(Some("00000407"), "es"),
            "es"
        );
        assert_eq!(xkb_layout_for_windows_klid(Some("invalid"), "en"), "us");
    }

    #[test]
    fn validates_the_whole_setup_form() {
        assert!(validate_setup("stanley", "12345678").is_ok());
        assert!(validate_setup("Stanley", "12345678").is_err());
        assert!(validate_setup("stanley", "short").is_err());
    }
}
