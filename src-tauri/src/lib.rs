mod cache;
mod commands;
mod error;
mod family_import;
mod models;
mod service;
mod session;
mod state;
mod steam;

use state::AppState;
use tauri::Manager;

pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            let dir = app.path().app_data_dir()?;
            let state = AppState::new(dir)?;
            app.manage(state);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::bootstrap,
            commands::save_api_key,
            commands::steam_login,
            commands::cancel_login,
            commands::logout,
            commands::me,
            commands::my_library_count,
            commands::friends,
            commands::compare,
            commands::random_pick,
            commands::game_detail,
            commands::launch_game,
            commands::open_shop,
            commands::open_external,
            commands::import_family,
            commands::refresh_family_on_startup,
            commands::clear_family_library,
            commands::clear_cache,
        ])
        .run(tauri::generate_context!())
        .expect("Steam Random Picker could not start");
}
