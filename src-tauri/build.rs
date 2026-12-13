const COMMANDS_THE_PAGES_MAY_CALL: &[&str] = &[
    "get_state",
    "get_icons",
    "select",
    "navigate",
    "answer_resume",
    "add_platform",
    "rename_platform",
    "remove_platform",
    "set_platform_order",
    "set_platform_shown",
    "reset_platform_data",
    "export_platform_data",
    "import_platform_data",
    "check_for_updates",
    "download_update",
    "restart_to_update",
    "set_update_automatically",
    "set_resume_where_left_off",
    "set_sign_out_on_quit",
    "set_lock_vmux",
    "close_overlay",
    "toggle_picture_in_picture",
    "route_changed",
    "platform_page_said",
];

fn main() {
    tauri_build::try_build(
        tauri_build::Attributes::new()
            .app_manifest(tauri_build::AppManifest::new().commands(COMMANDS_THE_PAGES_MAY_CALL)),
    )
    .expect("the Tauri build step failed");
}
