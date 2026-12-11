use tauri::Manager;

mod desktop;
mod rdp_client;
mod rdp_proxy;
mod setup;
mod wsl;
mod wsl_detect;

#[tauri::command]
fn greet(name: &str) -> String {
    format!("Hello, {}! You've been greeted from Rust!", name)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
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
            greet,
            wsl::assess_wsl,
            wsl::install_wsl2,
            wsl::import_distro,
            wsl::convert_distro_to_v2,
            wsl::set_default_version2,
            desktop::start_desktop,
            desktop::stop_desktop,
            wsl::uninstall_distro,
            wsl::windows_languages,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
