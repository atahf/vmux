use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};

use serde::Serialize;
use serde_json::Value;
use tauri::webview::{
    DownloadEvent, NewWindowFeatures, NewWindowResponse, PageLoadEvent, PermissionKind,
    PermissionResponse, WebviewBuilder,
};
use tauri::{
    AppHandle, LogicalPosition, LogicalSize, Manager, Url, Webview, WebviewUrl,
    WebviewWindowBuilder, Window,
};

use crate::hub::layout::Rectangle;
use crate::hub::runner::on_the_hub;
use crate::pages::hub_pages::{
    BACKGROUND, ENGINE_ARGUMENTS_WITH_SMARTSCREEN_ON, MAIN_WINDOW, position_of, size_of,
};
use crate::pages::native_page;
use crate::pages::page_order::keep_hub_pages_in_front;
use crate::pages::user_agent;
use crate::platform::{Platform, is_one_of_vmuxs_own_addresses, popup_title};
use crate::shortcuts::shortcut_keys::take_vmux_shortcuts_before;
use crate::storage::profile::{self, Profile};
use crate::web::web_fetch::{Fetcher, Reach};

const PLATFORM_LABEL_PREFIX: &str = "platform-";
const POPUP_LABEL_PREFIX: &str = "popup-";
const DATA_LABEL_PREFIX: &str = "data-";
const LOGIN_POPUP_WIDTH: f64 = 520.0;
const LOGIN_POPUP_HEIGHT: f64 = 720.0;
const SCRIPT_TELLING_THE_HUB_WHAT_THE_PAGE_DOES: &str = include_str!("platform_page.js");

static POPUPS_OPENED: AtomicU32 = AtomicU32::new(0);
static DATA_PAGES_OPENED: AtomicU64 = AtomicU64::new(0);

pub enum News {
    Loading(String),
    Loaded(String),
    Said(Value),
}

pub fn label_of(platform_id: &str) -> String {
    format!("{PLATFORM_LABEL_PREFIX}{platform_id}")
}

pub fn id_of(label: &str) -> Option<&str> {
    label
        .strip_prefix(PLATFORM_LABEL_PREFIX)
        .filter(|id| profile::is_platform_id(id))
}

fn tell_the_hub(app: &AppHandle, platform_id: &str, news: News) {
    let platform_id = platform_id.to_string();
    on_the_hub(app, move |hub| hub.platform_page_news(&platform_id, news));
}

pub fn web_address(url: &str) -> Result<Url, String> {
    let parsed = Url::parse(url).map_err(|error| error.to_string())?;
    if is_one_of_vmuxs_own_addresses(&parsed) {
        return Err("vmux does not open its own pages as a platform".into());
    }
    match parsed.scheme() {
        "https" | "http" => Ok(parsed),
        other => Err(format!("vmux does not open {other} addresses")),
    }
}

fn only_what_playback_needs(kind: PermissionKind) -> PermissionResponse {
    match kind {
        PermissionKind::Autoplay => PermissionResponse::Allow,
        _ => PermissionResponse::Deny,
    }
}

fn may_be_shown_in_a_platform_page(url: &Url) -> bool {
    matches!(url.scheme(), "https" | "http" | "about" | "blob" | "data")
        && !is_one_of_vmuxs_own_addresses(url)
}

pub fn no_downloads<T>(_: T, _: DownloadEvent<'_>) -> bool {
    false
}

struct PlatformPageData {
    data_directory: std::path::PathBuf,
    additional_browser_args: &'static str,
    profile_identifier: [u8; 16],
    user_agent: Option<String>,
}

impl PlatformPageData {
    fn of(profile: &Profile, id: &str) -> Self {
        Self {
            data_directory: profile.webview_data_folder(),
            additional_browser_args: ENGINE_ARGUMENTS_WITH_SMARTSCREEN_ON,
            profile_identifier: profile.profile_identifier(id),
            user_agent: user_agent::for_platform_pages(),
        }
    }

    fn apply_to_webview(self, builder: WebviewBuilder<tauri::Wry>) -> WebviewBuilder<tauri::Wry> {
        let builder = builder
            .data_directory(self.data_directory)
            .additional_browser_args(self.additional_browser_args)
            .profile_identifier(self.profile_identifier);
        match self.user_agent {
            Some(agent) => builder.user_agent(&agent),
            None => builder,
        }
    }

    fn apply_to_popup<'a>(
        self,
        builder: WebviewWindowBuilder<'a, tauri::Wry, AppHandle>,
    ) -> WebviewWindowBuilder<'a, tauri::Wry, AppHandle> {
        let builder = builder
            .data_directory(self.data_directory)
            .additional_browser_args(self.additional_browser_args)
            .profile_identifier(self.profile_identifier);
        match self.user_agent {
            Some(agent) => builder.user_agent(&agent),
            None => builder,
        }
    }
}

fn in_the_platforms_own_data(
    builder: WebviewBuilder<tauri::Wry>,
    profile: &Profile,
    id: &str,
) -> WebviewBuilder<tauri::Wry> {
    PlatformPageData::of(profile, id).apply_to_webview(builder)
}

fn login_popup(
    app: &AppHandle,
    id: &str,
    url: &Url,
    features: NewWindowFeatures,
) -> NewWindowResponse<tauri::Wry> {
    if !may_be_shown_in_a_platform_page(url) {
        return NewWindowResponse::Deny;
    }
    let label = format!(
        "{POPUP_LABEL_PREFIX}{}",
        POPUPS_OPENED.fetch_add(1, Ordering::Relaxed)
    );
    let profile = app.state::<Profile>();
    let builder = PlatformPageData::of(&profile, id).apply_to_popup(
        WebviewWindowBuilder::new(app, label, WebviewUrl::External(url.clone()))
            .title(popup_title(Some(url), ""))
            .inner_size(LOGIN_POPUP_WIDTH, LOGIN_POPUP_HEIGHT)
            .background_color(BACKGROUND)
            .window_features(features)
            .on_navigation(may_be_shown_in_a_platform_page)
            .on_permission_request(|_, kind| only_what_playback_needs(kind))
            .on_download(no_downloads)
            .on_page_load(|popup, load| {
                if let PageLoadEvent::Started = load.event() {
                    let _ = popup.set_title(&popup_title(Some(load.url()), ""));
                }
            })
            .on_document_title_changed(|popup, title| {
                let _ = popup.set_title(&popup_title(popup.url().ok().as_ref(), &title));
            }),
    );
    match builder.build() {
        Ok(window) => {
            let popup: &Webview = window.as_ref();
            native_page::turn_off_autofill(popup);
            let app = app.clone();
            take_vmux_shortcuts_before(popup, move |accelerator| {
                on_the_hub(&app, move |hub| {
                    hub.shortcut_pressed(&accelerator);
                    hub.focus();
                });
            });
            NewWindowResponse::Create { window }
        }
        Err(error) => {
            eprintln!("[popup] could not open {url}: {error}");
            NewWindowResponse::Deny
        }
    }
}

pub fn close_login_popups(app: &AppHandle) {
    for (label, popup) in app.webview_windows() {
        if label.starts_with(POPUP_LABEL_PREFIX) {
            let _ = popup.destroy();
        }
    }
}

pub fn open(
    window: &Window,
    profile: &Profile,
    id: &str,
    url: &str,
    bounds: Rectangle,
) -> Result<Webview, String> {
    let app = window.app_handle().clone();
    let news_of = || {
        let app = app.clone();
        let id = id.to_string();
        move |news| tell_the_hub(&app, &id, news)
    };
    let loads = news_of();
    let popups_from = app.clone();
    let popups_of = id.to_string();
    let builder = WebviewBuilder::new(label_of(id), WebviewUrl::External(web_address(url)?))
        .background_color(BACKGROUND)
        .initialization_script(SCRIPT_TELLING_THE_HUB_WHAT_THE_PAGE_DOES)
        .on_navigation(may_be_shown_in_a_platform_page)
        .on_page_load(move |_, load| {
            let url = load.url().to_string();
            loads(match load.event() {
                PageLoadEvent::Started => News::Loading(url),
                PageLoadEvent::Finished => News::Loaded(url),
            })
        })
        .on_new_window(move |url, features| login_popup(&popups_from, &popups_of, &url, features))
        .on_permission_request(|_, kind| only_what_playback_needs(kind))
        .on_download(no_downloads)
        .disable_drag_drop_handler();
    let page = window
        .add_child(
            in_the_platforms_own_data(builder, profile, id),
            position_of(bounds),
            size_of(bounds),
        )
        .map_err(|error| error.to_string())?;
    native_page::turn_off_autofill(&page);
    let shortcuts_from = app.clone();
    take_vmux_shortcuts_before(&page, move |accelerator| {
        on_the_hub(&shortcuts_from, move |hub| {
            hub.shortcut_pressed(&accelerator)
        });
    });
    keep_hub_pages_in_front(&app);
    Ok(page)
}

pub fn navigate(page: &Webview, url: &str) {
    match web_address(url) {
        Ok(url) => {
            let _ = page.navigate(url);
        }
        Err(error) => eprintln!("[page] {error}"),
    }
}

fn data_page_label(platform_id: &str) -> String {
    format!(
        "{DATA_LABEL_PREFIX}{platform_id}-{}",
        DATA_PAGES_OPENED.fetch_add(1, Ordering::Relaxed)
    )
}

struct TemporaryPage(Webview);

impl Drop for TemporaryPage {
    fn drop(&mut self) {
        let _ = self.0.close();
    }
}

async fn with_a_page_on_the_data_of<T>(
    app: &AppHandle,
    profile: &Profile,
    id: &str,
    work: impl AsyncFnOnce(&Webview) -> Result<T, String>,
) -> Result<T, String> {
    let blank = WebviewUrl::External("about:blank".parse().map_err(|_| "about:blank")?);
    let builder =
        in_the_platforms_own_data(WebviewBuilder::new(data_page_label(id), blank), profile, id);
    let window = app
        .get_window(MAIN_WINDOW)
        .ok_or_else(|| "the vmux window is closed".to_string())?;
    let page = TemporaryPage(
        window
            .add_child(
                builder,
                LogicalPosition::new(0.0, 0.0),
                LogicalSize::new(1.0, 1.0),
            )
            .map_err(|error| error.to_string())?,
    );
    let _ = page.0.hide();
    let outcome = work(&page.0).await;
    drop(page);
    outcome
}

pub async fn wipe(app: &AppHandle, profile: &Profile, id: &str) -> Result<(), String> {
    if remove_the_browser_profile_once_no_page_uses_it(app, profile, id).await {
        return Ok(());
    }
    with_a_page_on_the_data_of(app, profile, id, async |page| {
        native_page::wipe_data(page).await
    })
    .await
}

pub async fn clear_caches_and_history(
    app: &AppHandle,
    id: &str,
    open_page: Option<Webview>,
) -> Result<(), String> {
    match open_page {
        Some(page) => native_page::clear_caches_and_history(&page).await,
        None => {
            let profile = app.state::<Profile>();
            with_a_page_on_the_data_of(app, &profile, id, async |page| {
                native_page::clear_caches_and_history(page).await
            })
            .await
        }
    }
}

pub async fn fetcher_signed_in_to(
    app: &AppHandle,
    platform: &Platform,
    open_page: Option<Webview>,
) -> Option<Fetcher> {
    let id = platform.id.as_str();
    let cookies = match open_page {
        Some(page) => cookies_in(page).await,
        None => {
            let profile = app.state::<Profile>();
            with_a_page_on_the_data_of(app, &profile, id, async |page| {
                cookies_in(page.clone()).await
            })
            .await
        }
    };
    Fetcher::carrying(
        &cookies.unwrap_or_default(),
        Reach::for_a_platform_at(&platform.home),
    )
    .ok()
}

async fn cookies_in(page: Webview) -> Result<Vec<tauri::webview::cookie::Cookie<'static>>, String> {
    tauri::async_runtime::spawn_blocking(move || page.cookies())
        .await
        .map_err(|error| error.to_string())?
        .map_err(|error| error.to_string())
}

async fn remove_the_browser_profile_once_no_page_uses_it(
    app: &AppHandle,
    profile: &Profile,
    id: &str,
) -> bool {
    const TRIES_WHILE_THE_CLOSED_PAGE_LETS_GO: u32 = 10;
    const BETWEEN_TRIES: std::time::Duration = std::time::Duration::from_millis(200);
    let browser_profile = profile.profile_identifier(id);
    for _ in 0..TRIES_WHILE_THE_CLOSED_PAGE_LETS_GO {
        if app.remove_profile(browser_profile).await.is_ok() {
            return true;
        }
        tokio::time::sleep(BETWEEN_TRIES).await;
    }
    false
}

#[derive(Serialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SavedCookie {
    name: String,
    value: String,
    domain: Option<String>,
    path: Option<String>,
    secure: bool,
    http_only: bool,
    same_site: Option<String>,
    expires: Option<i64>,
}

impl SavedCookie {
    fn of(cookie: &tauri::webview::Cookie<'_>) -> Self {
        Self {
            name: cookie.name().to_string(),
            value: cookie.value().to_string(),
            domain: cookie.domain().map(str::to_string),
            path: cookie.path().map(str::to_string),
            secure: cookie.secure().unwrap_or(false),
            http_only: cookie.http_only().unwrap_or(false),
            same_site: cookie.same_site().map(|same_site| same_site.to_string()),
            expires: cookie
                .expires_datetime()
                .map(|expires| expires.unix_timestamp()),
        }
    }

    pub fn from_saved(saved: &Value) -> Option<Self> {
        let text = |key: &str| saved.get(key).and_then(Value::as_str).map(str::to_string);
        let flag = |key: &str| saved.get(key).and_then(Value::as_bool).unwrap_or(false);
        Some(Self {
            name: text("name")?,
            value: text("value")?,
            domain: text("domain"),
            path: Some(text("path").unwrap_or_else(|| "/".into())),
            secure: flag("secure"),
            http_only: flag("httpOnly"),
            same_site: text("sameSite"),
            expires: saved
                .get("expires")
                .and_then(Value::as_f64)
                .map(|expires| expires as i64),
        })
    }

    fn as_cookie(&self) -> Option<tauri::webview::Cookie<'static>> {
        use tauri::webview::cookie::{Cookie, SameSite, time::OffsetDateTime};
        let mut cookie = Cookie::new(self.name.clone(), self.value.clone());
        if let Some(domain) = &self.domain {
            cookie.set_domain(domain.clone());
        }
        cookie.set_path(self.path.clone().unwrap_or_else(|| "/".into()));
        cookie.set_secure(self.secure);
        cookie.set_http_only(self.http_only);
        cookie.set_same_site(match self.same_site.as_deref() {
            Some("Strict") => Some(SameSite::Strict),
            Some("Lax") => Some(SameSite::Lax),
            Some("None") => Some(SameSite::None),
            _ => None,
        });
        if let Some(expires) = self.expires {
            cookie.set_expires(OffsetDateTime::from_unix_timestamp(expires).ok()?);
        }
        Some(cookie)
    }
}

pub async fn cookies(
    app: &AppHandle,
    profile: &Profile,
    id: &str,
) -> Result<Vec<SavedCookie>, String> {
    with_a_page_on_the_data_of(app, profile, id, async |page| {
        let cookies = page.cookies().map_err(|error| error.to_string())?;
        Ok(cookies.iter().map(SavedCookie::of).collect())
    })
    .await
}

pub async fn set_cookies(
    app: &AppHandle,
    profile: &Profile,
    id: &str,
    cookies: Vec<SavedCookie>,
) -> Result<usize, String> {
    with_a_page_on_the_data_of(app, profile, id, async |page| {
        let refused = cookies
            .iter()
            .filter(|saved| {
                saved
                    .as_cookie()
                    .is_none_or(|cookie| page.set_cookie(cookie).is_err())
            })
            .count();
        Ok(refused)
    })
    .await
}

pub fn make_session_cookies_last(pages: &[Webview]) {
    use tauri::webview::cookie::time::{Duration, OffsetDateTime};
    const KEPT_FOR_DAYS: i64 = 365;
    let until = OffsetDateTime::now_utc() + Duration::days(KEPT_FOR_DAYS);
    for page in pages {
        let Ok(cookies) = page.cookies() else {
            continue;
        };
        for cookie in cookies {
            let ends_with_the_session = cookie.expires().is_none_or(|expires| expires.is_session());
            if ends_with_the_session {
                let mut lasting = cookie.into_owned();
                lasting.set_expires(until);
                let _ = page.set_cookie(lasting);
            }
        }
    }
}

pub fn make_session_cookies_last_soon(pages: Vec<Webview>) {
    tauri::async_runtime::spawn_blocking(move || make_session_cookies_last(&pages));
}

#[tauri::command]
pub fn platform_page_said(app: AppHandle, webview: Webview, message: Value) -> Result<(), String> {
    let id = id_of(webview.label()).ok_or("only platform pages say what they do")?;
    tell_the_hub(&app, id, News::Said(message));
    Ok(())
}

pub fn forget_platforms_left_over_from_earlier_runs(
    app: &AppHandle,
    profile: &Profile,
    known: &[String],
) {
    let app = app.clone();
    let in_use: Vec<[u8; 16]> = known
        .iter()
        .map(|id| profile.profile_identifier(id))
        .collect();
    tauri::async_runtime::spawn(async move {
        let Ok(browser_profiles) = app.fetch_profile_identifiers().await else {
            return;
        };
        for left_over in browser_profiles
            .into_iter()
            .filter(|browser_profile| !in_use.contains(browser_profile))
        {
            let _ = app.remove_profile(left_over).await;
        }
    });
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn reads_saved_cookies_and_refuses_ones_without_a_name_or_value() {
        let saved =
            json!({ "name": "session", "value": "abc", "httpOnly": true, "expires": 1.9e9 });
        let cookie = SavedCookie::from_saved(&saved).expect("a cookie");
        assert_eq!(cookie.path.as_deref(), Some("/"));
        assert!(cookie.http_only);
        assert!(!cookie.secure);
        assert_eq!(cookie.expires, Some(1_900_000_000));
        assert_eq!(SavedCookie::from_saved(&json!({ "name": "session" })), None);
        assert_eq!(SavedCookie::from_saved(&json!("junk")), None);
    }

    #[test]
    fn knows_platform_pages_by_their_label() {
        assert_eq!(id_of(&label_of("netflix-work")), Some("netflix-work"));
        assert_eq!(id_of("platform-../hub"), None);
        assert_eq!(id_of("chrome"), None);
    }

    #[test]
    fn gives_each_hidden_data_page_its_own_label() {
        let first = data_page_label("alpha");
        let second = data_page_label("alpha");
        assert_ne!(first, second);
        assert!(first.starts_with("data-alpha-"));
        assert!(second.starts_with("data-alpha-"));
        assert_eq!(id_of(&first), None);
    }

    #[test]
    fn keeps_platform_pages_off_vmuxs_own_pages() {
        let own = Url::parse("http://tauri.localhost/index.html#/chrome").expect("a url");
        assert!(!may_be_shown_in_a_platform_page(&own));
        assert!(web_address(own.as_str()).is_err());
        let site = Url::parse("https://www.netflix.com/").expect("a url");
        assert!(may_be_shown_in_a_platform_page(&site));
        assert!(web_address(site.as_str()).is_ok());
    }

    #[test]
    fn keeps_platform_pages_and_popups_in_the_profiles_webview_folder() {
        let profile = Profile::in_folder_for_testing(std::path::PathBuf::from("vmux-test-profile"));
        let data = PlatformPageData::of(&profile, "alpha");
        assert_eq!(data.data_directory, profile.webview_data_folder());
        assert_eq!(
            data.additional_browser_args,
            ENGINE_ARGUMENTS_WITH_SMARTSCREEN_ON
        );
        assert_eq!(data.profile_identifier, profile.profile_identifier("alpha"));
        assert_eq!(data.user_agent, user_agent::for_platform_pages());
    }
}
