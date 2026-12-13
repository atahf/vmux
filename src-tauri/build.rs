const COMMANDS_THE_PAGES_MAY_CALL: &[&str] = &[
    "get_state",
    "get_icons",
    "hub_action",
    "add_platform",
    "platform_data",
    "set_lock_vmux",
    "platform_page_said",
];

fn main() {
    tauri_build::try_build(
        tauri_build::Attributes::new()
            .app_manifest(tauri_build::AppManifest::new().commands(COMMANDS_THE_PAGES_MAY_CALL)),
    )
    .expect("the Tauri build step failed");
}
