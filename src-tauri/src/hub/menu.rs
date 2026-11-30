use tauri::AppHandle;

use crate::hub::runner::on_the_hub;
use crate::platform::Platform;

const PLATFORM_MENU_PREFIX: &str = "platform:";

pub fn platform_of(menu_id: &str) -> Option<&str> {
    menu_id.strip_prefix(PLATFORM_MENU_PREFIX)
}

pub fn listen_for_clicks(app: &AppHandle) {
    app.on_menu_event(|app, event| {
        let id = event.id().0.clone();
        on_the_hub(app, move |hub| hub.menu_clicked(&id));
    });
}

#[cfg(target_os = "macos")]
pub fn show(app: &AppHandle, shown_platforms: &[Platform]) {
    if let Err(error) = build(app, shown_platforms).and_then(|menu| app.set_menu(menu).map(|_| ()))
    {
        eprintln!("[menu] could not show the menu: {error}");
    }
}

#[cfg(not(target_os = "macos"))]
pub fn show(_app: &AppHandle, _shown_platforms: &[Platform]) {}

#[cfg(target_os = "macos")]
fn build(
    app: &AppHandle,
    shown_platforms: &[Platform],
) -> tauri::Result<tauri::menu::Menu<tauri::Wry>> {
    use tauri::menu::{MenuBuilder, MenuItem, SubmenuBuilder};

    use crate::shortcuts::{Action, platform_shortcut};

    let item = |text: &str, action: Action| {
        MenuItem::with_id(
            app,
            action.menu_id(),
            text,
            true,
            Some(action.accelerator()),
        )
    };
    let vmux = SubmenuBuilder::new(app, "vmux")
        .hide()
        .hide_others()
        .show_all()
        .separator()
        .item(&item("Quit vmux", Action::Quit)?)
        .build()?;
    let edit = SubmenuBuilder::new(app, "Edit")
        .undo()
        .redo()
        .separator()
        .cut()
        .copy()
        .paste()
        .select_all()
        .build()?;
    let mut platforms = SubmenuBuilder::new(app, "Platforms")
        .item(&item("Add Platform…", Action::AddPlatform)?)
        .item(&item("Launchpad", Action::Launchpad)?)
        .item(&item("Settings", Action::Settings)?)
        .separator()
        .item(&item("Platform Above", Action::PlatformAbove)?)
        .item(&item("Platform Below", Action::PlatformBelow)?)
        .separator();
    for (index, platform) in shown_platforms.iter().enumerate() {
        let shortcut = platform_shortcut(index + 1);
        platforms = platforms.item(&MenuItem::with_id(
            app,
            format!("{PLATFORM_MENU_PREFIX}{}", platform.id),
            &platform.name,
            true,
            shortcut.as_deref(),
        )?);
    }
    let navigate = SubmenuBuilder::new(app, "Navigate")
        .item(&item("Toggle Full Screen", Action::Fullscreen)?)
        .item(&item("Picture in Picture", Action::PictureInPicture)?)
        .item(&item("Back", Action::Back)?)
        .item(&item("Forward", Action::Forward)?)
        .item(&item("Reload", Action::Reload)?)
        .item(&item("Platform Home", Action::Home)?)
        .separator()
        .item(&item("Developer Tools", Action::DevTools)?)
        .build()?;
    let window = SubmenuBuilder::new(app, "Window")
        .minimize()
        .maximize()
        .build()?;
    MenuBuilder::new(app)
        .items(&[&vmux, &edit, &platforms.build()?, &navigate, &window])
        .build()
}
