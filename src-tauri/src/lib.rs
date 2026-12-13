mod hub;
mod pages;
mod platform;
mod shortcuts;
mod storage;
mod updates;
mod web;

#[cfg(any(debug_assertions, test))]
use std::path::{Path, PathBuf};

#[cfg(any(debug_assertions, test))]
use specta_typescript::Typescript;
use tauri::{AppHandle, Manager, RunEvent};
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons, MessageDialogKind};
use tauri_specta::{Builder as IpcBuilder, collect_commands, collect_events};

use crate::hub::layout;
use crate::hub::runner::{self, HubCell, on_the_hub};
use crate::hub::{HubIconsEvent, HubRouteEvent, HubStateEvent, commands, taskbar};
use crate::pages::{hub_pages, netlog, platform_pages};
use crate::storage::profile::{NotOpened, Profile, Start};

fn ipc_builder() -> IpcBuilder<tauri::Wry> {
    IpcBuilder::<tauri::Wry>::new()
        .disable_serde_phases()
        .commands(collect_commands![
            commands::get_state,
            commands::get_icons,
            commands::select,
            commands::navigate,
            commands::answer_resume,
            commands::add_platform,
            commands::rename_platform,
            commands::remove_platform,
            commands::set_platform_order,
            commands::set_platform_shown,
            commands::reset_platform_data,
            commands::export_platform_data,
            commands::import_platform_data,
            commands::check_for_updates,
            commands::download_update,
            commands::restart_to_update,
            commands::set_update_automatically,
            commands::set_resume_where_left_off,
            commands::set_sign_out_on_quit,
            commands::set_lock_vmux,
            commands::close_overlay,
            commands::toggle_picture_in_picture,
            commands::route_changed,
        ])
        .events(collect_events![HubStateEvent, HubIconsEvent, HubRouteEvent])
        .constant("SIDEBAR_WIDTH", layout::SIDEBAR_WIDTH)
        .constant("SIDEBAR_TILE_SIZE", layout::SIDEBAR_TILE_SIZE)
        .constant(
            "SIDEBAR_TILE_CORNER_RADIUS",
            layout::SIDEBAR_TILE_CORNER_RADIUS,
        )
        .constant("EDGE_GAP", layout::EDGE_GAP)
        .constant(
            "LAST_POSITION_WITH_A_SHORTCUT",
            shortcuts::LAST_POSITION_WITH_A_SHORTCUT,
        )
        .constant("SHORTCUTS", shortcuts::shortcuts_by_os())
}

#[cfg(any(debug_assertions, test))]
fn bindings_path() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../src/lib/bindings.gen.ts")
}

pub fn run() {
    netlog::log_the_network_if_asked();
    let ipc = ipc_builder();
    #[cfg(debug_assertions)]
    {
        let bindings = bindings_path();
        if bindings.parent().is_some_and(Path::exists) {
            ipc.export(Typescript::default(), &bindings)
                .expect("vmux could not write TypeScript bindings");
        }
    }
    let hub_commands = ipc.invoke_handler();
    let platform_commands = for_wry(tauri::generate_handler![platform_pages::platform_page_said]);

    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            on_the_hub(app, |hub| hub.focus());
        }))
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_dialog::init())
        .setup(move |app| {
            ipc.mount_events(app)?;
            taskbar::group_vmux_windows_as(&app.config().identifier);
            app.manage(HubCell::on_this_thread());
            open_vmux(app.handle(), Start::AsSaved);
            Ok(())
        })
        .invoke_handler(move |invoke| {
            if invoke.message.command() == "platform_page_said" {
                platform_commands(invoke)
            } else {
                hub_commands(invoke)
            }
        })
        .build(tauri::generate_context!())
        .expect("vmux could not start")
        .run(|app, event| {
            if let RunEvent::Exit = event
                && let Some(profile) = app.try_state::<Profile>()
            {
                profile.close_after_vmux_exits();
            }
        });
}

fn for_wry<F>(handler: F) -> F
where
    F: Fn(tauri::ipc::Invoke<tauri::Wry>) -> bool + Send + Sync + 'static,
{
    handler
}

fn open_vmux(app: &AppHandle, start: Start) {
    let app = app.clone();
    std::thread::spawn(move || {
        let opened = Profile::open(&app, start);
        let on_the_main_thread = app.clone();
        let _ = app.run_on_main_thread(move || show_vmux(&on_the_main_thread, opened, start));
    });
}

fn show_vmux(app: &AppHandle, opened: Result<Profile, NotOpened>, start: Start) {
    match opened {
        Ok(profile) => {
            if let Err(error) = start_the_hub(app, profile) {
                explain_and_quit(app, format!("vmux could not open its window: {error}"));
            }
        }
        Err(NotOpened::Refused) => app.exit(0),
        Err(NotOpened::Failed(reason)) if start == Start::AsSaved => {
            offer_to_start_afresh(app, reason);
        }
        Err(NotOpened::Failed(reason)) => {
            explain_and_quit(app, format!("vmux could not start: {reason}"));
        }
    }
}

fn start_the_hub(app: &AppHandle, profile: Profile) -> tauri::Result<()> {
    let pages = hub_pages::open_window(app, &profile)?;
    app.manage(profile);
    let hub = hub::Hub::start(app, pages);
    runner::start(app, hub);
    Ok(())
}

fn offer_to_start_afresh(app: &AppHandle, reason: String) {
    let answering = app.clone();
    app.dialog()
        .message(format!(
            "vmux could not open your saved data: {reason}\n\nStart fresh to open vmux without your platforms and sign-ins, or quit and try again later."
        ))
        .title("vmux")
        .kind(MessageDialogKind::Warning)
        .buttons(MessageDialogButtons::OkCancelCustom(
            "Start fresh".into(),
            "Quit".into(),
        ))
        .show(move |starts_afresh| {
            if starts_afresh {
                open_vmux(&answering, Start::Afresh);
            } else {
                answering.exit(0);
            }
        });
}

fn explain_and_quit(app: &AppHandle, reason: String) {
    let answering = app.clone();
    app.dialog()
        .message(reason)
        .title("vmux")
        .kind(MessageDialogKind::Error)
        .show(move |_| answering.exit(1));
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use std::fs;

    use serde_json::Value;
    use specta_typescript::Typescript;

    use super::{bindings_path, ipc_builder};

    fn commands_in(source: &str, marker: &str) -> BTreeSet<String> {
        let (_, handler) = source.split_once(marker).expect("command list starts");
        let (listed, _) = handler.split_once(']').expect("the list ends");
        listed
            .split(',')
            .filter_map(|path| path.trim().rsplit("::").next())
            .filter(|name| !name.is_empty())
            .map(str::to_string)
            .collect()
    }

    fn commands_handled() -> BTreeSet<String> {
        let source = include_str!("lib.rs");
        let mut commands = commands_in(source, "collect_commands![");
        commands.extend(commands_in(source, "generate_handler!["));
        commands
    }

    fn commands_the_pages_may_call() -> BTreeSet<String> {
        let source = include_str!("../build.rs");
        let (_, listed) = source.split_once("= &[").expect("build.rs lists commands");
        let (listed, _) = listed.split_once("];").expect("the list ends");
        listed
            .split(',')
            .map(|name| name.trim().trim_matches('"'))
            .filter(|name| !name.is_empty())
            .map(str::to_string)
            .collect()
    }

    fn commands_granted() -> BTreeSet<String> {
        [
            include_str!("../capabilities/hub-pages.json"),
            include_str!("../capabilities/platform-pages.json"),
        ]
        .iter()
        .flat_map(|text| {
            let capability: Value = serde_json::from_str(text).expect("a capability");
            capability["permissions"]
                .as_array()
                .expect("permissions")
                .iter()
                .filter_map(Value::as_str)
                .filter_map(|permission| permission.strip_prefix("allow-"))
                .map(|command| command.replace('-', "_"))
                .collect::<Vec<_>>()
        })
        .collect()
    }

    #[test]
    fn every_command_vmux_handles_is_one_a_page_may_be_granted() {
        assert_eq!(commands_handled(), commands_the_pages_may_call());
    }

    #[test]
    fn every_command_vmux_handles_is_granted_to_the_pages_that_call_it() {
        let ungranted: Vec<String> = commands_handled()
            .difference(&commands_granted())
            .cloned()
            .collect();
        assert!(ungranted.is_empty(), "not granted: {ungranted:?}");
    }

    #[test]
    fn grants_permissions_by_webview_and_never_by_window() {
        for text in [
            include_str!("../capabilities/hub-pages.json"),
            include_str!("../capabilities/platform-pages.json"),
        ] {
            let capability: Value = serde_json::from_str(text).expect("a capability");
            assert!(capability.get("windows").is_none());
            assert!(
                capability["webviews"]
                    .as_array()
                    .is_some_and(|webviews| !webviews.is_empty())
            );
        }
    }

    #[test]
    fn typescript_bindings_are_up_to_date() {
        let target = bindings_path();
        if std::env::var_os("UPDATE_BINDINGS").is_some() {
            ipc_builder()
                .export(Typescript::default(), &target)
                .expect("write TypeScript bindings");
            return;
        }
        let generated_file =
            std::env::temp_dir().join(format!("vmux-bindings-test-{}.ts", std::process::id()));
        ipc_builder()
            .export(Typescript::default(), &generated_file)
            .expect("export TypeScript bindings");
        let expected = fs::read_to_string(&generated_file).expect("read generated bindings");
        let _ = fs::remove_file(&generated_file);
        let actual = fs::read_to_string(&target).unwrap_or_default();
        assert_eq!(
            actual, expected,
            "src/lib/bindings.gen.ts is out of date; run `bun run bindings` to regenerate it"
        );
    }
}
