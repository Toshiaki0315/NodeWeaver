pub mod commands;
pub mod domain;
pub mod menu;
pub mod quit_guard;
pub mod xml;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(commands::AppState::default())
        .menu(|app| menu::build(app, menu::Language::default()))
        .on_menu_event(menu::handle_event)
        .setup(|app| {
            quit_guard::install(app.handle());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_app_version,
            commands::open_nodeset,
            commands::create_nodeset,
            commands::apply_edit,
            commands::undo,
            commands::redo,
            commands::save_nodeset,
            commands::save_nodeset_as,
            commands::set_menu_language,
            commands::get_reference_graph,
            commands::load_reference_nodeset,
            commands::remove_reference_nodeset
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
