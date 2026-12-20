use tauri::Manager;

mod desktop;
mod download;
mod rdp_client;
mod rdp_proxy;
mod setup;
mod wsl;
mod wsl_detect;

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .manage(desktop::DesktopState::default())
        .on_window_event(|window, event| {
            if matches!(event, tauri::WindowEvent::CloseRequested { .. }) {
                let state = window.state::<desktop::DesktopState>();
                let _ = desktop::stop_desktop_inner(&state);
            }
        })
        .invoke_handler(tauri::generate_handler![
            desktop::start_desktop,
            desktop::stop_desktop,
            download::download_rootfs,
            wsl::assess_wsl,
            wsl::convert_distro_to_v2,
            wsl::import_distro,
            wsl::is_packaged,
            wsl::install_wsl2,
            wsl::open_distro_home,
            wsl::open_releases_page,
            wsl::set_default_version2,
            wsl::uninstall_distro,
            wsl::windows_languages,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
