use serde::Serialize;
use tauri::utils::config::{LogicalPosition as ConfigPosition, WindowConfig};
use tauri::webview::{NewWindowResponse, WebviewBuilder};
use tauri::window::{Color, WindowBuilder};
use tauri::{AppHandle, LogicalPosition, LogicalSize, Manager, Url, Webview, WebviewUrl, Window};

use crate::hub::layout::Rectangle;
use crate::hub::runner::on_the_hub;
use crate::pages::native_page::leave_shortcuts_to_vmux;
use crate::pages::page_order::keep_hub_pages_in_front;
use crate::pages::platform_pages::no_downloads;
use crate::shortcuts::shortcut_keys::take_vmux_shortcuts_before;
use crate::storage::profile::Profile;

pub const MAIN_WINDOW: &str = "main";

pub const BACKGROUND: Color = Color(0x0e, 0x0e, 0x10, 0xff);
const SEE_THROUGH: Color = Color(0, 0, 0, 0);

const DEFAULT_WIDTH: f64 = 1280.0;
const DEFAULT_HEIGHT: f64 = 800.0;
const MIN_WIDTH: f64 = 720.0;
const MIN_HEIGHT: f64 = 480.0;

#[derive(Serialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[serde(rename_all = "camelCase")]
pub enum HubPage {
    Chrome,
    Overlay,
    Prompt,
}

impl HubPage {
    pub const EVERY: [Self; 3] = [Self::Chrome, Self::Overlay, Self::Prompt];

    pub fn label(self) -> &'static str {
        match self {
            Self::Chrome => "chrome",
            Self::Overlay => "overlay",
            Self::Prompt => "prompt",
        }
    }
}

pub fn position_of(bounds: Rectangle) -> LogicalPosition<f64> {
    LogicalPosition::new(bounds.x, bounds.y)
}

pub fn size_of(bounds: Rectangle) -> LogicalSize<f64> {
    LogicalSize::new(bounds.width.max(0.0), bounds.height.max(0.0))
}

pub struct HubPages {
    pub window: Window,
    pub chrome: Webview,
    pub overlay: Webview,
}

pub const HAVE_DEVTOOLS: bool = cfg!(debug_assertions);

pub const ENGINE_ARGUMENTS_WITH_SMARTSCREEN_ON: &str = "--disable-features=msWebOOUI,msPdfOOUI";

pub fn open_window(app: &AppHandle, profile: &Profile) -> tauri::Result<HubPages> {
    let window = WindowBuilder::from_config(app, &main_window_config())?.build()?;
    let whole_window = window
        .inner_size()?
        .to_logical::<f64>(window.scale_factor()?);
    let at_the_corner = LogicalPosition::new(0.0, 0.0);
    let chrome = window.add_child(
        hub_page(HubPage::Chrome, profile)
            .background_color(BACKGROUND)
            .auto_resize(),
        at_the_corner,
        whole_window,
    )?;
    let overlay = window.add_child(
        hub_page(HubPage::Overlay, profile)
            .transparent(true)
            .background_color(SEE_THROUGH),
        at_the_corner,
        whole_window,
    )?;
    overlay.hide()?;
    for page in [&chrome, &overlay] {
        give_vmux_its_shortcuts_in(app, page);
    }
    Ok(HubPages {
        window,
        chrome,
        overlay,
    })
}

pub fn open_prompt(
    window: &Window,
    profile: &Profile,
    bounds: Rectangle,
) -> tauri::Result<Webview> {
    let prompt = window.add_child(
        hub_page(HubPage::Prompt, profile)
            .transparent(true)
            .background_color(SEE_THROUGH),
        position_of(bounds),
        size_of(bounds),
    )?;
    give_vmux_its_shortcuts_in(window.app_handle(), &prompt);
    keep_hub_pages_in_front(window.app_handle());
    Ok(prompt)
}

pub fn give_vmux_its_shortcuts_in(app: &AppHandle, page: &Webview) {
    leave_shortcuts_to_vmux(page);
    let app = app.clone();
    take_vmux_shortcuts_before(page, move |accelerator| {
        on_the_hub(&app, move |hub| hub.shortcut_pressed(&accelerator));
    });
}

fn main_window_config() -> WindowConfig {
    const TRAFFIC_LIGHTS_CENTRED_IN_THE_TITLEBAR: ConfigPosition =
        ConfigPosition { x: 16.0, y: 19.0 };
    WindowConfig {
        label: MAIN_WINDOW.into(),
        create: false,
        title: "vmux".into(),
        width: DEFAULT_WIDTH,
        height: DEFAULT_HEIGHT,
        min_width: Some(MIN_WIDTH),
        min_height: Some(MIN_HEIGHT),
        visible: false,
        theme: Some(tauri::Theme::Dark),
        background_color: Some(BACKGROUND),
        decorations: cfg!(target_os = "macos"),
        title_bar_style: tauri::TitleBarStyle::Overlay,
        hidden_title: true,
        traffic_light_position: Some(TRAFFIC_LIGHTS_CENTRED_IN_THE_TITLEBAR),
        ..WindowConfig::default()
    }
}

fn is_one_of_our_own_pages(url: &Url) -> bool {
    let is_bundled = url.scheme() == "tauri" || url.host_str() == Some("tauri.localhost");
    let is_from_the_dev_server = cfg!(dev) && url.host_str() == Some("localhost");
    is_bundled || is_from_the_dev_server
}

fn hub_page(page: HubPage, profile: &Profile) -> WebviewBuilder<tauri::Wry> {
    let label = page.label();
    let builder = WebviewBuilder::new(
        label,
        WebviewUrl::App(format!("index.html#/{label}").into()),
    )
    .on_navigation(is_one_of_our_own_pages)
    .on_new_window(|_, _| NewWindowResponse::Deny)
    .on_download(no_downloads)
    .devtools(HAVE_DEVTOOLS)
    .additional_browser_args(ENGINE_ARGUMENTS_WITH_SMARTSCREEN_ON)
    .disable_drag_drop_handler();
    builder.data_directory(profile.webview_data_folder())
}

pub fn place(page: &Webview, bounds: Rectangle) {
    let _ = page.set_position(position_of(bounds));
    let _ = page.set_size(size_of(bounds));
}

pub fn show(page: &Webview, shown: bool) {
    let _ = if shown { page.show() } else { page.hide() };
}

pub fn open_devtools(page: &Webview) {
    page.open_devtools();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn leaves_smartscreen_on_for_every_page() {
        assert!(!ENGINE_ARGUMENTS_WITH_SMARTSCREEN_ON.contains("SmartScreen"));
    }
}
