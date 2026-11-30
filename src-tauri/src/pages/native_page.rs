use serde::Serialize;
use tauri::{Runtime, Webview};

#[derive(Serialize, Default, Clone, Copy)]
#[serde(rename_all = "camelCase")]
pub struct History {
    pub can_go_back: bool,
    pub can_go_forward: bool,
}

#[derive(Clone, Copy)]
pub enum Step {
    Back,
    Forward,
}

pub fn read_history<R: Runtime>(page: &Webview<R>, then: impl FnOnce(History) + Send + 'static) {
    let _ = page.with_webview(move |native| then(history_of(&native)));
}

pub fn read_whether_it_shows_something_fullscreen<R: Runtime>(
    page: &Webview<R>,
    then: impl FnOnce(bool) + Send + 'static,
) {
    let _ = page.with_webview(move |native| then(shows_something_fullscreen(&native)));
}

#[cfg(windows)]
fn shows_something_fullscreen(native: &tauri::webview::PlatformWebview) -> bool {
    let read = || -> windows::core::Result<bool> {
        let page = unsafe { native.controller().CoreWebView2()? };
        let mut contains_a_fullscreen_element = windows::core::BOOL::default();
        unsafe { page.ContainsFullScreenElement(&mut contains_a_fullscreen_element)? };
        Ok(contains_a_fullscreen_element.as_bool())
    };
    read().unwrap_or(false)
}

#[cfg(target_os = "macos")]
fn shows_something_fullscreen(native: &tauri::webview::PlatformWebview) -> bool {
    const ENTERING_FULLSCREEN: isize = 1;
    const IN_FULLSCREEN: isize = 2;
    let state: isize = unsafe { objc2::msg_send![web_view_of(native), fullscreenState] };
    matches!(state, ENTERING_FULLSCREEN | IN_FULLSCREEN)
}

pub fn step<R: Runtime>(page: &Webview<R>, step: Step) {
    let _ = page.with_webview(move |native| take_step(&native, step));
}

#[cfg(windows)]
fn history_of(native: &tauri::webview::PlatformWebview) -> History {
    let read = || -> windows::core::Result<History> {
        let page = unsafe { native.controller().CoreWebView2()? };
        let mut can_go_back = windows::core::BOOL::default();
        let mut can_go_forward = windows::core::BOOL::default();
        unsafe {
            page.CanGoBack(&mut can_go_back)?;
            page.CanGoForward(&mut can_go_forward)?;
        }
        Ok(History {
            can_go_back: can_go_back.as_bool(),
            can_go_forward: can_go_forward.as_bool(),
        })
    };
    read().unwrap_or_default()
}

#[cfg(windows)]
fn take_step(native: &tauri::webview::PlatformWebview, step: Step) {
    if let Ok(page) = unsafe { native.controller().CoreWebView2() } {
        let _ = unsafe {
            match step {
                Step::Back => page.GoBack(),
                Step::Forward => page.GoForward(),
            }
        };
    }
}

#[cfg(target_os = "macos")]
fn web_view_of(native: &tauri::webview::PlatformWebview) -> &objc2::runtime::AnyObject {
    unsafe { &*native.inner().cast::<objc2::runtime::AnyObject>() }
}

#[cfg(target_os = "macos")]
fn history_of(native: &tauri::webview::PlatformWebview) -> History {
    let web_view = web_view_of(native);
    let can_go_back: bool = unsafe { objc2::msg_send![web_view, canGoBack] };
    let can_go_forward: bool = unsafe { objc2::msg_send![web_view, canGoForward] };
    History {
        can_go_back,
        can_go_forward,
    }
}

#[cfg(target_os = "macos")]
fn take_step(native: &tauri::webview::PlatformWebview, step: Step) {
    let web_view = web_view_of(native);
    let _: *mut objc2::runtime::AnyObject = unsafe {
        match step {
            Step::Back => objc2::msg_send![web_view, goBack],
            Step::Forward => objc2::msg_send![web_view, goForward],
        }
    };
}

#[cfg(windows)]
#[derive(Clone, Copy)]
enum BrowsingData {
    All,
    OutlastingTheSession,
}

#[cfg(windows)]
async fn clear_browsing_data<R: Runtime>(
    page: &Webview<R>,
    cleared: BrowsingData,
) -> Result<(), String> {
    use tokio::sync::oneshot;
    use webview2_com::ClearBrowsingDataCompletedHandler;
    use webview2_com::Microsoft::Web::WebView2::Win32::{
        COREWEBVIEW2_BROWSING_DATA_KINDS_BROWSING_HISTORY,
        COREWEBVIEW2_BROWSING_DATA_KINDS_CACHE_STORAGE,
        COREWEBVIEW2_BROWSING_DATA_KINDS_DISK_CACHE,
        COREWEBVIEW2_BROWSING_DATA_KINDS_DOWNLOAD_HISTORY,
        COREWEBVIEW2_BROWSING_DATA_KINDS_GENERAL_AUTOFILL,
        COREWEBVIEW2_BROWSING_DATA_KINDS_PASSWORD_AUTOSAVE, ICoreWebView2_13,
        ICoreWebView2Profile2,
    };
    use windows::core::Interface;

    let (done, finished_clearing) = oneshot::channel::<Result<(), String>>();
    page.with_webview(move |native| {
        let start = || -> windows::core::Result<()> {
            let profile = unsafe {
                native
                    .controller()
                    .CoreWebView2()?
                    .cast::<ICoreWebView2_13>()?
                    .Profile()?
                    .cast::<ICoreWebView2Profile2>()?
            };
            let mut done = Some(done);
            let finished = ClearBrowsingDataCompletedHandler::create(Box::new(move |outcome| {
                if let Some(done) = done.take() {
                    let _ = done.send(outcome.map_err(|error| error.to_string()));
                }
                Ok(())
            }));
            match cleared {
                BrowsingData::All => unsafe { profile.ClearBrowsingDataAll(&finished) },
                BrowsingData::OutlastingTheSession => unsafe {
                    profile.ClearBrowsingData(
                        COREWEBVIEW2_BROWSING_DATA_KINDS_DISK_CACHE
                            | COREWEBVIEW2_BROWSING_DATA_KINDS_CACHE_STORAGE
                            | COREWEBVIEW2_BROWSING_DATA_KINDS_BROWSING_HISTORY
                            | COREWEBVIEW2_BROWSING_DATA_KINDS_DOWNLOAD_HISTORY
                            | COREWEBVIEW2_BROWSING_DATA_KINDS_GENERAL_AUTOFILL
                            | COREWEBVIEW2_BROWSING_DATA_KINDS_PASSWORD_AUTOSAVE,
                        &finished,
                    )
                },
            }
        };
        if let Err(error) = start() {
            eprintln!("[data] could not start clearing a platform: {error}");
        }
    })
    .map_err(|error| error.to_string())?;
    finished_clearing.await.map_err(|error| error.to_string())?
}

#[cfg(windows)]
pub async fn wipe_data<R: Runtime>(page: &Webview<R>) -> Result<(), String> {
    clear_browsing_data(page, BrowsingData::All).await
}

#[cfg(not(windows))]
pub async fn wipe_data<R: Runtime>(page: &Webview<R>) -> Result<(), String> {
    page.clear_all_browsing_data()
        .map_err(|error| error.to_string())
}

#[cfg(windows)]
pub async fn clear_caches_and_history<R: Runtime>(page: &Webview<R>) -> Result<(), String> {
    clear_browsing_data(page, BrowsingData::OutlastingTheSession).await
}

#[cfg(target_os = "macos")]
pub async fn clear_caches_and_history<R: Runtime>(page: &Webview<R>) -> Result<(), String> {
    use std::sync::Mutex;

    use block2::RcBlock;
    use objc2_foundation::{NSDate, NSSet, NSString};
    use objc2_web_kit::{
        WKWebView, WKWebsiteDataTypeDiskCache, WKWebsiteDataTypeFetchCache,
        WKWebsiteDataTypeMemoryCache, WKWebsiteDataTypeOfflineWebApplicationCache,
    };
    use tokio::sync::oneshot;

    let (done, finished_clearing) = oneshot::channel::<()>();
    page.with_webview(move |native| {
        let web_view = unsafe { &*native.inner().cast::<WKWebView>() };
        let caches: [&NSString; 4] = unsafe {
            [
                WKWebsiteDataTypeDiskCache,
                WKWebsiteDataTypeMemoryCache,
                WKWebsiteDataTypeFetchCache,
                WKWebsiteDataTypeOfflineWebApplicationCache,
            ]
        };
        let done = Mutex::new(Some(done));
        let finished = RcBlock::new(move || {
            if let Some(done) = done.lock().ok().and_then(|mut done| done.take()) {
                let _ = done.send(());
            }
        });
        unsafe {
            web_view
                .configuration()
                .websiteDataStore()
                .removeDataOfTypes_modifiedSince_completionHandler(
                    &NSSet::from_slice(&caches),
                    &NSDate::distantPast(),
                    &finished,
                );
        }
    })
    .map_err(|error| error.to_string())?;
    finished_clearing.await.map_err(|error| error.to_string())
}

#[cfg(windows)]
pub fn turn_off_autofill<R: Runtime>(page: &Webview<R>) {
    use webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2Settings4;
    use windows::core::Interface;

    let _ = page.with_webview(|native| {
        let settings = unsafe {
            native
                .controller()
                .CoreWebView2()
                .and_then(|page| page.Settings())
                .and_then(|settings| settings.cast::<ICoreWebView2Settings4>())
        };
        if let Ok(settings) = settings {
            unsafe {
                let _ = settings.SetIsGeneralAutofillEnabled(false);
                let _ = settings.SetIsPasswordAutosaveEnabled(false);
            }
        }
    });
}

#[cfg(not(windows))]
pub fn turn_off_autofill<R: Runtime>(_page: &Webview<R>) {}

#[cfg(windows)]
pub fn leave_shortcuts_to_vmux<R: Runtime>(page: &Webview<R>) {
    use webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2Settings3;
    use windows::core::Interface;

    let _ = page.with_webview(|native| {
        let settings = unsafe {
            native
                .controller()
                .CoreWebView2()
                .and_then(|page| page.Settings())
        };
        if let Ok(settings) =
            settings.and_then(|settings| settings.cast::<ICoreWebView2Settings3>())
        {
            let _ = unsafe { settings.SetAreBrowserAcceleratorKeysEnabled(false) };
        }
    });
}

#[cfg(not(windows))]
pub fn leave_shortcuts_to_vmux<R: Runtime>(_page: &Webview<R>) {}

pub fn set_muted<R: Runtime>(page: &Webview<R>, muted: bool) {
    #[cfg(windows)]
    let _ = page.with_webview(move |native| {
        use webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2_8;
        use windows::core::Interface;
        let page = unsafe { native.controller().CoreWebView2() };
        if let Ok(page) = page.and_then(|page| page.cast::<ICoreWebView2_8>()) {
            let _ = unsafe { page.SetIsMuted(muted) };
        }
    });
    #[cfg(not(windows))]
    let _ = page.eval(if muted {
        MUTE_EVERY_PLAYER
    } else {
        UNMUTE_THE_PLAYERS_VMUX_MUTED
    });
}

#[cfg(not(windows))]
const MUTE_EVERY_PLAYER: &str = r#"(() => {
  const state = (window[Symbol.for("vmux.muting")] ??= {
    muted: new Set(),
    hidden: false,
    mute(media) {
      if (media.muted) return;
      media.muted = true;
      this.muted.add(media);
    },
  });
  if (!state.listening) {
    state.listening = true;
    document.addEventListener("play", (event) => {
      if (state.hidden && event.target instanceof HTMLMediaElement) state.mute(event.target);
    }, true);
  }
  state.hidden = true;
  document.querySelectorAll("video,audio").forEach((media) => state.mute(media));
})();"#;

#[cfg(not(windows))]
const UNMUTE_THE_PLAYERS_VMUX_MUTED: &str = r#"(() => {
  const state = window[Symbol.for("vmux.muting")];
  if (!state) return;
  state.hidden = false;
  state.muted.forEach((media) => { media.muted = false; });
  state.muted.clear();
})();"#;

pub fn rest<R: Runtime>(page: &Webview<R>, resting: bool) {
    #[cfg(windows)]
    let _ = page.with_webview(move |native| {
        use webview2_com::Microsoft::Web::WebView2::Win32::{
            COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW,
            COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL, ICoreWebView2_3, ICoreWebView2_19,
        };
        use webview2_com::TrySuspendCompletedHandler;
        use windows::core::Interface;
        let Ok(page) = (unsafe { native.controller().CoreWebView2() }) else {
            return;
        };
        if let Ok(page) = page.cast::<ICoreWebView2_19>() {
            let level = if resting {
                COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW
            } else {
                COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL
            };
            let _ = unsafe { page.SetMemoryUsageTargetLevel(level) };
        }
        if resting && let Ok(page) = page.cast::<ICoreWebView2_3>() {
            let finished = TrySuspendCompletedHandler::create(Box::new(|_, _| Ok(())));
            let _ = unsafe { page.TrySuspend(&finished) };
        }
    });
    #[cfg(not(windows))]
    let _ = (page, resting);
}

pub fn round_corners<R: Runtime>(page: &Webview<R>, radius: f64) {
    #[cfg(windows)]
    let _ = page.with_webview(move |native| {
        use windows::Win32::Foundation::{HWND, RECT};
        use windows::Win32::Graphics::Gdi::{CreateRoundRectRgn, SetWindowRgn};
        use windows::Win32::UI::HiDpi::GetDpiForWindow;
        use windows::Win32::UI::WindowsAndMessaging::GetClientRect;
        const DPI_AT_100_PERCENT: f64 = 96.0;
        let mut host = HWND::default();
        if unsafe { native.controller().ParentWindow(&mut host) }.is_err() {
            return;
        }
        let mut area = RECT::default();
        if unsafe { GetClientRect(host, &mut area) }.is_err() {
            return;
        }
        let scale = f64::from(unsafe { GetDpiForWindow(host) }) / DPI_AT_100_PERCENT;
        let diameter = (2.0 * radius * scale).round() as i32;
        let region = (diameter > 0).then(|| unsafe {
            CreateRoundRectRgn(0, 0, area.right + 1, area.bottom + 1, diameter, diameter)
        });
        unsafe { SetWindowRgn(host, region, true) };
    });
    #[cfg(target_os = "macos")]
    let _ = page.with_webview(move |native| {
        let web_view = web_view_of(&native);
        unsafe {
            let _: () = objc2::msg_send![web_view, setWantsLayer: true];
            let layer: *mut objc2::runtime::AnyObject = objc2::msg_send![web_view, layer];
            if let Some(layer) = layer.as_ref() {
                let _: () = objc2::msg_send![layer, setCornerRadius: radius];
                let _: () = objc2::msg_send![layer, setMasksToBounds: true];
            }
        }
    });
}
