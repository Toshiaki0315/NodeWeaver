pub mod atomic_file;
pub mod commands;
pub mod domain;
pub mod menu;
pub mod network_window;
pub mod quit_guard;
pub mod reference_store;
pub mod sample;
#[cfg(test)]
mod test_support;
pub mod xml;

use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(commands::AppState::default())
        .manage(commands::cloud::CloudState::default())
        .manage(menu::MenuState::default())
        .menu(|app| menu::build(app, menu::Language::default()))
        .on_menu_event(menu::handle_event)
        .on_window_event(network_window::handle_window_event)
        .setup(|app| {
            if let Ok(dir) = app.path().app_config_dir() {
                let state = app.state::<commands::AppState>();
                state.set_reference_store(dir.join("reference-nodesets.json"));
                state.set_recent_store(dir.join("recent-files.json"));
                state.set_validation_store(dir.join("validation-options.json"));
            }
            if let Ok(dir) = app.path().app_data_dir() {
                let cloud = app.state::<commands::cloud::CloudState>();
                cloud.set_download_dir(dir.join("cloud-library"));
            }
            app.state::<commands::AppState>().load_bundled_references();
            quit_guard::install(app.handle());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_app_version,
            commands::open_nodeset,
            commands::create_nodeset,
            commands::open_sample_nodeset,
            commands::open_model_design,
            commands::apply_edit,
            commands::undo,
            commands::redo,
            commands::save_nodeset,
            commands::save_nodeset_as,
            commands::set_menu_language,
            commands::set_menu_state,
            commands::get_recent_files,
            commands::clear_recent_files,
            commands::get_reference_graph,
            commands::get_network_graph,
            commands::open_network_window,
            commands::save_image,
            commands::get_inherited_members,
            commands::get_available_members,
            commands::get_type_hierarchy,
            commands::get_type_details,
            commands::get_units,
            commands::get_validation_options,
            commands::has_cloud_api_key,
            commands::set_cloud_api_key,
            commands::search_cloud_library,
            commands::download_cloud_nodeset,
            commands::set_validation_options,
            commands::restore_reference_nodesets,
            commands::load_reference_nodeset,
            commands::remove_reference_nodeset,
            commands::open_import_source,
            commands::import_nodes,
            commands::copy_nodes,
            commands::paste_nodes,
            commands::export_nodes_table,
            commands::preview_csv_nodes,
            commands::add_csv_nodes,
            commands::export_node_id_csv_file,
            commands::preview_node_id_assignment,
            commands::assign_node_ids,
            commands::compare_nodeset
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

#[cfg(test)]
mod tests {
    /// webview の CSP（tauri.conf.json の app.security.csp）
    fn csp() -> String {
        let config: serde_json::Value =
            serde_json::from_str(include_str!("../tauri.conf.json")).unwrap();
        config["app"]["security"]["csp"]
            .as_str()
            .unwrap_or_default()
            .to_string()
    }

    #[test]
    fn the_webview_runs_only_the_bundled_scripts() {
        let csp = csp();
        for directive in [
            "default-src 'self'",
            "script-src 'self'",
            "object-src 'none'",
            "base-uri 'none'",
        ] {
            assert!(csp.contains(directive), "{directive} is missing: {csp}");
        }
        for unsafe_source in ["'unsafe-inline'", "'unsafe-eval'", "*"] {
            assert!(
                !csp.contains(unsafe_source),
                "{unsafe_source} is allowed: {csp}"
            );
        }
    }
}
