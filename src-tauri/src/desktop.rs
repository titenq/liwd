//! LiWD - desktop startup and shutdown.
//!
//! Starts the headless GNOME session inside the LiWD WSL distribution
//! (GNOME Shell Wayland + GNOME Remote Desktop on port 3389) and
//! the local RDCleanPath proxy the embedded IronRDP client connects to.

use std::process::Child;
#[cfg(target_os = "windows")]
use std::process::{Command, Stdio};
use std::sync::{Mutex, MutexGuard};
#[cfg(target_os = "windows")]
use std::time::{Duration, Instant};

use serde::Serialize;
#[cfg(target_os = "windows")]
use tauri::Emitter;

use crate::rdp_proxy::RdpProxy;
#[cfg(target_os = "windows")]
use crate::rdp_proxy::RDP_DESTINATION;

/// Connection details returned to the frontend for the IronRDP client.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DesktopConnection {
    pub proxy_url: String,
    pub destination: String,
}

/// Managed Tauri state holding the running desktop and its proxy.
#[derive(Default)]
pub struct DesktopState {
    child: Mutex<Option<Child>>,
    proxy: Mutex<Option<RdpProxy>>,
    connection: Mutex<Option<DesktopConnection>>,
    #[cfg_attr(not(target_os = "windows"), allow(dead_code))]
    distro_name: Mutex<Option<String>>,
}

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
fn no_window_command(program: &str) -> std::process::Command {
    std::process::Command::new(program)
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Script run as root inside the LiWD distribution.
///
/// The whole script goes to `bash -s` through stdin. Passing a command
/// string and separate values through `wsl.exe` proved unreliable in
/// the first real Windows tests, so neither the username nor the
/// password travels as a command-line argument.
///
/// WSLg mounts `/tmp/.X11-unix` read-only, which makes GNOME Shell die
/// while starting XWayland. Unmount it and restore the sticky bit in
/// the same invocation that starts the desktop, then drop to the
/// desktop user.
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
fn start_script_for(distro_id: &str) -> String {
    if distro_id == "fedora" {
        return r#"set -e
umount /tmp/.X11-unix 2>/dev/null || true
chmod 1777 /tmp/.X11-unix
systemctl enable --now xrdp xrdp-sesman >/dev/null 2>&1 || systemctl start xrdp xrdp-sesman
exec sleep infinity
"#
        .to_string();
    }
    if distro_id == "arch" {
        // Arch GNOME through the headless session: the GDM greeter
        // cannot see the WSL virtual GPU, so LiWD collects the
        // credentials and the session opens already signed in.
        return r#"set -e
umount /tmp/.X11-unix 2>/dev/null || true
chmod 1777 /tmp/.X11-unix
systemctl mask ModemManager >/dev/null 2>&1 || true
ln -sf /usr/lib/systemd/system/gdm.service /etc/systemd/system/display-manager.service
systemctl enable --now gdm >/dev/null 2>&1 || systemctl start gdm
exec sleep infinity
"#
        .to_string();
    }
    if distro_id == "kali" || distro_id == "debian" || distro_id == "linuxmint" {
        // Kali (Xfce) and Debian (GNOME) go through xrdp: Debian ships
        // GNOME Remote Desktop 48, whose system login never hands over
        // to the greeter with the Windows client. The xrdp login screen
        // asks for the Linux account created at registration.
        return r#"set -e
umount /tmp/.X11-unix 2>/dev/null || true
chmod 1777 /tmp/.X11-unix
systemctl enable --now xrdp xrdp-sesman >/dev/null 2>&1 || systemctl start xrdp xrdp-sesman
exec sleep infinity
"#
        .to_string();
    }
    start_script(true)
}

#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
fn parse_distro_id(os_release: &str) -> String {
    os_release
        .lines()
        .find_map(|line| line.strip_prefix("ID="))
        .map(|value| value.trim().trim_matches('"').to_string())
        .unwrap_or_default()
}

#[cfg(target_os = "windows")]
fn distro_id(distro_name: &str) -> String {
    // Linux Mint reports ID=ubuntu in os-release, so the installed
    // name is the reliable signal for it.
    if distro_name.to_lowercase().contains("mint") {
        return "linuxmint".to_string();
    }
    let output = no_window_command("wsl.exe")
        .args(["-d", distro_name, "--", "cat", "/etc/os-release"])
        .output();
    if let Ok(output) = output {
        return parse_distro_id(&String::from_utf8_lossy(&output.stdout));
    }
    String::new()
}

fn start_script(_numlock_on: bool) -> String {
    // Full GNOME session through GDM remote login. The system RDP
    // credentials below only open the Ubuntu login screen, where the
    // user signs in with the Linux account created at registration.
    format!(
        r#"set -e
exec >>/tmp/liwd-start.log 2>&1
set -x
umount /tmp/.X11-unix 2>/dev/null || true
chmod 1777 /tmp/.X11-unix
GRD_HOME=$(getent passwd gnome-remote-desktop | cut -d: -f6)
GRD_DIR="$GRD_HOME/.local/share/gnome-remote-desktop"
install -d -o gnome-remote-desktop -g gnome-remote-desktop "$GRD_DIR"
if [ ! -f "$GRD_DIR/tls.crt" ]; then
  openssl req -new -newkey rsa:4096 -days 720 -nodes -x509 -subj /CN=LiWD -out "$GRD_DIR/tls.crt" -keyout "$GRD_DIR/tls.key" >/dev/null 2>&1
  chown gnome-remote-desktop:gnome-remote-desktop "$GRD_DIR/tls.crt" "$GRD_DIR/tls.key"
fi
grdctl --system rdp set-tls-key "$GRD_DIR/tls.key"
grdctl --system rdp set-tls-cert "$GRD_DIR/tls.crt"
grdctl --system rdp set-credentials liwd liwd1234
grdctl --system rdp enable
install -d /etc/dconf/db/gdm.d/locks /etc/dconf/profile
cat > /etc/dconf/profile/gdm <<'EOF'
user-db:user
system-db:gdm
file-db:/usr/share/gdm/greeter-dconf-defaults
EOF
cat > /etc/dconf/db/gdm.d/90-liwd-numlock <<'EOF'
[org/gnome/desktop/peripherals/keyboard]
remember-numlock-state=true
numlock-state=true
EOF
printf '%s\n' '/org/gnome/desktop/peripherals/keyboard/numlock-state' > /etc/dconf/db/gdm.d/locks/numlock
dconf update
systemctl mask ModemManager >/dev/null 2>&1 || true
ln -sf /usr/lib/systemd/system/gdm.service /etc/systemd/system/display-manager.service
systemctl enable --now gdm gnome-remote-desktop >/dev/null 2>&1 || systemctl start gdm gnome-remote-desktop
exec sleep infinity
"#
    )
}

/// Picks the first private IPv4 address from `hostname -I` output.
///
/// Windows localhost forwarding into WSL is not reliable on every
/// machine, so the proxy connects to the distribution address on the
/// WSL virtual network instead of 127.0.0.1.
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
fn parse_distro_ip(output: &str) -> Option<String> {
    output
        .split_whitespace()
        .map(|token| token.trim_matches('\0').split('/').next().unwrap_or(token))
        .filter_map(|token| token.parse::<std::net::Ipv4Addr>().ok())
        .find(|address| address.is_private())
        .map(|address| address.to_string())
}

#[cfg(target_os = "windows")]
fn distro_destination(distro_name: &str) -> String {
    let output = no_window_command("wsl.exe")
        .args(["-d", distro_name, "--", "bash", "-c", "hostname -I 2>/dev/null || ip -4 -o addr show dev eth0"])
        .output();
    if let Ok(output) = output {
        let text = String::from_utf8_lossy(&output.stdout);
        if let Some(ip) = parse_distro_ip(&text) {
            return format!("{ip}:3389");
        }
    }
    RDP_DESTINATION.to_string()
}

#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
fn terminate_args(distro_name: &str) -> [&str; 2] {
    ["--terminate", distro_name]
}

/// Tauri command behind the "Start desktop" button.
///
/// `proxy_token` is generated by the frontend with the Web Crypto API
/// and must be presented by the IronRDP client to the local proxy.
#[tauri::command]
pub async fn start_desktop(
    window: tauri::Window,
    state: tauri::State<'_, DesktopState>,
    username: String,
    password: String,
    proxy_token: String,
    distro_name: String,
) -> Result<DesktopConnection, String> {
    #[cfg(not(target_os = "windows"))]
    {
        let _ = (window, state, username, password, proxy_token, distro_name);
        Err("Starting the Linux desktop is only available on Windows.".to_string())
    }

    #[cfg(target_os = "windows")]
    {
        if let Some(connection) = lock(&state.connection).clone() {
            let running = lock(&state.child)
                .as_mut()
                .map(|child| matches!(child.try_wait(), Ok(None)))
                .unwrap_or(false);
            if running && crate::rdp_client::is_open() {
                return Ok(connection);
            }
        }
        let _ = (&username, &password);
        stop_desktop_inner(&state).ok();

        // Resolve everything that needs a wsl.exe call before starting
        // the desktop: each new WSL session remounts /tmp/.X11-unix
        // read-only, which kills GNOME Shell while it starts XWayland.
        *lock(&state.distro_name) = Some(distro_name.clone());
        let current_distro_id = distro_id(&distro_name);
        let destination = distro_destination(&distro_name);

        let mut child = no_window_command("wsl.exe")
            .args(["-d", &distro_name, "-u", "root", "--", "bash", "-s"])
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|err| format!("Could not start the Linux desktop: {err}"))?;

        if let Some(mut stdin) = child.stdin.take() {
            use std::io::Write;
            let numlock_on = unsafe {
                #[link(name = "user32")]
                unsafe extern "system" {
                    fn GetKeyState(key: i32) -> i16;
                }
                GetKeyState(0x90) & 1 != 0
            };
            let _ = numlock_on;
            let script = format!(
                "LIWD_USERNAME={}\n{}",
                crate::wsl::shell_quote(&username),
                start_script_for(&current_distro_id)
            );
            let _ = write!(stdin, "{}", script);
        }

        let destination_address: std::net::SocketAddr = destination
            .parse()
            .unwrap_or_else(|_| "127.0.0.1:3389".parse().expect("hard-coded address is valid"));
        let deadline = Instant::now() + Duration::from_secs(90);
        loop {
            if std::net::TcpStream::connect_timeout(
                &destination_address,
                Duration::from_millis(250),
            )
            .is_ok()
            {
                break;
            }
            match child.try_wait() {
                Ok(Some(status)) => {
                    return Err(format!(
                        "The Linux desktop stopped while starting (code {}).",
                        status.code().unwrap_or(-1)
                    ));
                }
                Ok(None) if Instant::now() < deadline => {
                    std::thread::sleep(Duration::from_millis(250));
                }
                Ok(None) => {
                    let _ = child.kill();
                    return Err("The Linux desktop did not start in time.".to_string());
                }
                Err(err) => {
                    return Err(format!("Could not check the Linux desktop: {err}"));
                }
            }
        }

        let server = destination
            .rsplit_once(':')
            .map(|(host, _port)| host.to_string())
            .unwrap_or_else(|| destination.clone());
        let parent = window
            .hwnd()
            .map_err(|err| format!("Could not get the LiWD window: {err}"))?;
        // The ActiveX control must live on the main thread, which owns
        // the window message loop. Creating it on this async command
        // thread leaves a white window that crashes on click.
        let parent_value = parent.0 as isize;
        let emit_window = window.clone();
        crate::rdp_client::set_on_disconnect(Box::new(move || {
            let _ = emit_window.emit("desktop-disconnected", ());
        }));
        let (sender, receiver) = std::sync::mpsc::channel::<Result<(), String>>();
        let main_window = window.clone();
        let is_kali = current_distro_id == "kali" || current_distro_id == "debian" || current_distro_id == "fedora" || current_distro_id == "arch" || current_distro_id == "linuxmint";
        // GNOME Remote Desktop only accepts NLA, so CredSSP stays on
        // for every GNOME distro; xrdp on Kali is the exception.
        let credssp = current_distro_id != "kali";
        let open_username = if is_kali {
            username.clone()
        } else {
            "liwd".to_string()
        };
        let keyboard_layout = crate::wsl::windows_keyboard_klid();
        let open_password = if is_kali {
            password.clone()
        } else {
            "liwd1234".to_string()
        };
        main_window
            .run_on_main_thread(move || {
                let result = crate::rdp_client::open(
                    parent_value,
                    &server,
                    &open_username,
                    &open_password,
                    keyboard_layout.as_deref(),
                    credssp,
                );
                if result.is_ok() {
                    crate::rdp_client::resize(parent_value);
                }
                let _ = sender.send(result);
            })
            .map_err(|err| format!("Could not open the RDP control: {err}"))?;
        receiver
            .recv()
            .map_err(|err| format!("Could not open the RDP control: {err}"))??;

        let proxy = RdpProxy::start_with_destination(proxy_token, destination.clone()).await?;
        let connection = DesktopConnection {
            proxy_url: proxy.proxy_url(),
            destination,
        };
        *lock(&state.child) = Some(child);
        *lock(&state.proxy) = Some(proxy);
        *lock(&state.connection) = Some(connection.clone());
        *lock(&state.distro_name) = Some(distro_name);
        Ok(connection)
    }
}

/// Stops the proxy, the desktop process, and the LiWD distribution.
///
/// Also used when the application window closes.
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
pub fn stop_desktop_inner(state: &DesktopState) -> Result<(), String> {
    crate::rdp_client::close();
    if let Some(proxy) = lock(&state.proxy).take() {
        proxy.abort();
    }
    *lock(&state.connection) = None;
    if let Some(mut child) = lock(&state.child).take() {
        let _ = child.kill();
        let _ = child.wait();
    }

    #[cfg(target_os = "windows")]
    {
        let status = no_window_command("wsl.exe")
            .args(terminate_args(
                &lock(&state.distro_name)
                    .clone()
                    .unwrap_or_else(|| "LiWD".to_string()),
            ))
            .status()
            .map_err(|err| format!("Could not stop the Linux desktop: {err}"))?;

        if !status.success() {
            return Err(format!(
                "Could not stop the Linux desktop (code {}).",
                status.code().unwrap_or(-1)
            ));
        }
    }

    Ok(())
}

/// Tauri command behind the "Stop desktop" button.
#[tauri::command]
pub fn stop_desktop(state: tauri::State<'_, DesktopState>) -> Result<(), String> {
    #[cfg(not(target_os = "windows"))]
    {
        let _ = state;
        Err("Stopping the Linux desktop is only available on Windows.".to_string())
    }

    #[cfg(target_os = "windows")]
    {
        stop_desktop_inner(&state)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn start_script_uses_gdm_remote_login() {
        let script = start_script(true);
        assert!(script.contains("grdctl --system rdp enable"));
        assert!(script.contains("ln -sf /usr/lib/systemd/system/gdm.service /etc/systemd/system/display-manager.service
systemctl enable --now gdm gnome-remote-desktop"));
        assert!(script.contains("umount /tmp/.X11-unix"));
        assert!(script.contains("exec sleep infinity"));
    }

    #[test]
    fn kali_script_uses_xrdp() {
        let script = start_script_for("kali");
        assert!(script.contains("systemctl enable --now xrdp xrdp-sesman"));
        assert!(!script.contains("grdctl"));
        assert_eq!(parse_distro_id("ID=kali\n"), "kali");
        assert_eq!(parse_distro_id("ID=\"ubuntu\"\n"), "ubuntu");
    }

    #[test]
    fn parses_private_distro_ip() {
        assert_eq!(
            parse_distro_ip("172.18.115.4 10.0.0.2\n").as_deref(),
            Some("172.18.115.4")
        );
        assert_eq!(parse_distro_ip("8.8.8.8\n"), None);
        assert_eq!(parse_distro_ip(""), None);
        assert_eq!(
            parse_distro_ip("2: eth0    inet 172.18.115.4/20 brd 172.18.127.255 scope global eth0\\       valid_lft forever preferred_lft forever\n").as_deref(),
            Some("172.18.115.4")
        );
    }

    #[test]
    fn stop_terminates_the_liwd_distribution() {
        assert_eq!(
            terminate_args("LiWD-Ubuntu-26-04"),
            ["--terminate", "LiWD-Ubuntu-26-04"]
        );
    }
}
