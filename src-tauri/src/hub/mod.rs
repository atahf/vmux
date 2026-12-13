pub mod commands;
pub mod layout;
mod main_video;
mod menu;
mod overlay_route;
mod pages_left_hidden;
mod picture_in_picture;
pub mod runner;
pub mod taskbar;
mod video_fullscreen;
pub mod window;

use std::collections::{BTreeMap, HashMap, HashSet};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use serde_json::Value;
use specta::Type;
use tauri::{AppHandle, EventTarget, Manager, Webview, WindowEvent};
use tauri_specta::Event as _;

use crate::hub::layout::{Layout, LayoutInput, Rectangle, compute_layout};
use crate::hub::overlay_route::overlay_route;
use crate::hub::pages_left_hidden::{PagesLeftHidden, Ticket, UNLOAD_HIDDEN_PAGES_AFTER};
use crate::hub::picture_in_picture::{Afterwards, PictureInPicture};
use crate::hub::runner::{after, ask_the_hub, on_the_hub};
use crate::hub::video_fullscreen::{MakeTheWindowFullscreen, VideoFullscreen};
use crate::hub::window::{HubWindow, TITLEBAR_HEIGHT};
use crate::pages::hub_pages::{self, HubPage, HubPages};
use crate::pages::native_page::{self, History};
use crate::pages::overlay_page::OverlayPage;
use crate::pages::platform_pages::{self, News};
use crate::platform::favicons::{Favicons, candidates_on, first_image_among};
use crate::platform::platform_list::PlatformList;
use crate::platform::platform_name::name_from_page;
use crate::platform::platform_visibility::{
    Step, hidden_platform_ids_from, neighbour_in_sidebar_order, visible_only, with_platform_shown,
};
use crate::platform::resume::ResumeOffers;
use crate::platform::{
    PageAddress, Platform, address_worth_showing, distinct_platform_name, is_web_address,
};
use crate::shortcuts::shortcut_keys;
use crate::shortcuts::{Action, every_accelerator, position_of_platform_shortcut};
use crate::storage::profile::{self, Profile};
use crate::storage::state::{self, StateStore};
use crate::updates::updater;
use crate::updates::{UpdateEvent, UpdateState, Updates};
use crate::web::web_fetch::{FetchedPage, Fetcher, Reach};

const STATE_FILE: &str = "hub-state.sealed";
const FAVICON_FILE: &str = "favicon-cache.sealed";
const SAVE_AFTER: Duration = Duration::from_millis(500);
const QUITTING_WAITS_FOR_THE_CLEAN_UP_AT_MOST: Duration = Duration::from_secs(4);
const NO_LONGER_PLAYING: bool = false;
const OS: Os = if cfg!(target_os = "macos") {
    Os::Mac
} else {
    Os::Windows
};

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_millis() as u64)
}

#[derive(Serialize, Deserialize, Type, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Os {
    Mac,
    Windows,
}

#[derive(Deserialize, Type, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum NavAction {
    Back,
    Forward,
    Reload,
    Home,
}

#[derive(Deserialize, Type, Clone, Debug, PartialEq, Eq)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum HubAction {
    Select {
        id: String,
    },
    Navigate {
        action: NavAction,
    },
    AnswerResume {
        accept: bool,
    },
    RenamePlatform {
        platform_id: String,
        name: String,
    },
    SetPlatformOrder {
        order: Vec<String>,
    },
    SetPlatformShown {
        platform_id: String,
        shown: bool,
    },
    SetResumeWhereLeftOff {
        resumes: bool,
    },
    SetSignOutOnQuit {
        platform_id: String,
        signs_out: bool,
    },
    SetUpdateAutomatically {
        automatically: bool,
    },
    CheckForUpdates,
    DownloadUpdate,
    RestartToUpdate,
    CloseOverlay,
    TogglePictureInPicture,
    RouteChanged {
        route: String,
    },
}

#[derive(Serialize, Type, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ResumePrompt {
    platform_id: String,
    label: String,
}

#[derive(Serialize, Type, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct WindowFacts {
    os: Os,
    focused: bool,
    maximized: bool,
    titlebar_height: u32,
}

#[derive(Serialize, Type, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct HubState {
    active_id: Option<String>,
    overlay: Option<OverlayPage>,
    can_go_back: bool,
    can_go_forward: bool,
    resume: Option<ResumePrompt>,
    active_platform_shows_a_video: bool,
    active_page_address: Option<PageAddress>,
    picture_in_picture_id: Option<String>,
    platforms: Vec<Platform>,
    hidden_platform_ids: Vec<String>,
    resumes_where_left_off: bool,
    sign_out_on_quit_platform_ids: Vec<String>,
    app_version: String,
    update: UpdateState,
    lock_vmux: bool,
    window: WindowFacts,
}

#[derive(Serialize, Type, Clone, Debug, PartialEq, Eq)]
#[serde(
    tag = "status",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum AddPlatformOutcome {
    Added { platform_id: String },
    Failed { reason: String },
}

#[derive(Serialize, Type, tauri_specta::Event, Clone, Debug)]
#[tauri_specta(event_name = "hub:state")]
pub struct HubStateEvent(pub HubState);

#[derive(Serialize, Type, tauri_specta::Event, Clone, Debug)]
#[tauri_specta(event_name = "hub:icons")]
pub struct HubIconsEvent(pub BTreeMap<String, String>);

#[derive(Serialize, Type, tauri_specta::Event, Clone, Debug)]
#[tauri_specta(event_name = "hub:route")]
pub struct HubRouteEvent(pub String);

struct PlatformPage {
    webview: Webview,
    opened: u64,
    url: String,
    history: History,
    offers_resume_once_loaded: bool,
}

pub struct Hub {
    app: AppHandle,
    window: HubWindow,
    chrome: Webview,
    overlay: Webview,
    prompt: Option<Webview>,
    store: StateStore,
    favicons: Favicons,
    platforms: PlatformList,
    updates: Updates,
    app_version: String,
    overlay_shown: bool,
    open_overlay: Option<OverlayPage>,
    overlay_below: Option<OverlayPage>,
    overlay_route_now: String,
    prompt_shown: bool,
    platform_pages: HashMap<String, PlatformPage>,
    pages_opened: u64,
    platforms_opened_this_session: HashSet<String>,
    platforms_waiting_for_their_sign_out: HashSet<String>,
    resume: ResumeOffers,
    state_last_sent_to: HashMap<HubPage, String>,
    pages_left_hidden: PagesLeftHidden,
    picture_in_picture: PictureInPicture,
    platforms_showing_a_video: HashSet<String>,
    latest_look_for_a_video: HashMap<String, u64>,
    active_id: Option<String>,
    video_fullscreen: VideoFullscreen,
    save_scheduled: bool,
    quitting: bool,
}

impl Hub {
    pub fn start(app: &AppHandle, pages: HubPages) -> Self {
        let profile = app.state::<Profile>();
        let saved_state = profile
            .read_sealed(STATE_FILE)
            .or_else(profile::starting_state_for_testing);
        let store = StateStore::read_from(saved_state.as_deref());
        let favicons = Favicons::read_from(profile.read_sealed(FAVICON_FILE).as_deref());
        let platforms = PlatformList::as_saved(store.raw(state::PLATFORMS));
        platform_pages::forget_platforms_left_over_from_earlier_runs(
            app,
            &profile,
            &platforms.ids(),
        );
        let updates_automatically_only_if_the_user_turned_it_on =
            store.flag(state::UPDATE_AUTOMATICALLY).unwrap_or(false);
        let updates = Updates::new(
            updater::of_this_build(app),
            updates_automatically_only_if_the_user_turned_it_on,
            updater::checks_in_the_background(app),
        );
        let resume = if resumes_where_left_off_in(&store) {
            ResumeOffers::new(store.texts_by_platform(state::LAST_URL))
        } else {
            ResumeOffers::default()
        };
        let mut window = HubWindow::new(pages.window);
        window.restore(store.window());
        listen_to_the_window(app, window.native());

        let mut hub = Self {
            app: app.clone(),
            window,
            chrome: pages.chrome,
            overlay: pages.overlay,
            prompt: None,
            store,
            favicons,
            platforms,
            updates,
            app_version: app.package_info().version.to_string(),
            overlay_shown: false,
            open_overlay: None,
            overlay_below: None,
            overlay_route_now: "/overlay".into(),
            prompt_shown: false,
            platform_pages: HashMap::new(),
            pages_opened: 0,
            platforms_opened_this_session: HashSet::new(),
            platforms_waiting_for_their_sign_out: HashSet::new(),
            resume,
            state_last_sent_to: HashMap::new(),
            pages_left_hidden: PagesLeftHidden::default(),
            picture_in_picture: PictureInPicture::default(),
            platforms_showing_a_video: HashSet::new(),
            latest_look_for_a_video: HashMap::new(),
            active_id: None,
            video_fullscreen: VideoFullscreen::default(),
            save_scheduled: false,
            quitting: false,
        };
        hub.layout();
        menu::listen_for_clicks(app);
        hub.list_shown_platforms_in_the_menu();
        shortcut_keys::listen_for(&every_accelerator());
        hub.load_every_icon();
        hub.sign_out_platforms_left_signed_in_by_an_earlier_run();
        hub.show_where_the_user_left_off();
        hub.updates.start();
        hub.push_state();
        hub
    }

    pub fn window_resized(&mut self) {
        self.window.measure();
        self.layout();
        self.push_state();
    }

    pub fn window_focus_changed(&mut self, focused: bool) {
        self.window.focus_changed(focused);
        self.push_state();
    }

    fn show_where_the_user_left_off(&mut self) {
        let shown = self.shown_platform_ids();
        let last = self.store.text(state::ACTIVE_PLATFORM_ID);
        let next = shown
            .iter()
            .find(|id| Some(id.as_str()) == last)
            .or(shown.first())
            .cloned();
        if let Some(next) = next {
            self.show(&next, None);
        }
    }

    pub fn handle(&mut self, action: HubAction) {
        match action {
            HubAction::Select { id } => self.show(&id, None),
            HubAction::Navigate { action } => self.navigate(action),
            HubAction::AnswerResume { accept } => self.answer_resume(accept),
            HubAction::RenamePlatform { platform_id, name } => {
                self.rename_platform(&platform_id, &name);
            }
            HubAction::SetPlatformOrder { order } => self.set_platform_order(&order),
            HubAction::SetPlatformShown { platform_id, shown } => {
                self.set_platform_shown(&platform_id, shown);
            }
            HubAction::SetResumeWhereLeftOff { resumes } => {
                self.set_resume_where_left_off(resumes);
            }
            HubAction::SetSignOutOnQuit {
                platform_id,
                signs_out,
            } => self.set_sign_out_on_quit(&platform_id, signs_out),
            HubAction::SetUpdateAutomatically { automatically } => {
                self.set_update_automatically(automatically);
            }
            HubAction::CheckForUpdates => self.check_for_updates(),
            HubAction::DownloadUpdate => self.download_update(),
            HubAction::RestartToUpdate => self.restart_to_update(),
            HubAction::CloseOverlay => self.close_overlay(),
            HubAction::TogglePictureInPicture => self.toggle_picture_in_picture(),
            HubAction::RouteChanged { route } => self.overlay_route_changed(route),
        }
    }

    pub fn show(&mut self, id: &str, url: Option<String>) {
        match OverlayPage::named(id) {
            Some(page) => self.show_overlay(page),
            None => self.open_platform(id, url, false),
        }
    }

    fn open_platform(&mut self, id: &str, url: Option<String>, keep_the_overlay_open: bool) {
        let Some(platform) = self.platforms.find(id).cloned() else {
            return;
        };
        if !self.is_shown(id) {
            return;
        }
        let address_before_it_was_unloaded = self.pages_left_hidden.shown(id);
        if let Some(page) = self.platform_pages.get(id) {
            if let Some(url) = url {
                platform_pages::navigate(&page.webview, &url);
            }
        } else if !self.platforms_waiting_for_their_sign_out.contains(id) {
            let address = url.or(address_before_it_was_unloaded);
            if address.is_some() {
                self.resume.forget(id);
            }
            let offers_resume_once_loaded = address.is_none();
            let address = address.unwrap_or_else(|| platform.home.clone());
            self.add_platform_page(&platform, &address, offers_resume_once_loaded);
        }
        self.store.set(state::ACTIVE_PLATFORM_ID, id);
        self.save_soon();
        self.switch_to(id, keep_the_overlay_open);
    }

    pub fn navigate(&mut self, action: NavAction) {
        let Some(platform) = self.active_platform() else {
            return;
        };
        let Some(page) = self.platform_pages.get(&platform.id) else {
            return;
        };
        match action {
            NavAction::Back => native_page::step(&page.webview, native_page::Step::Back),
            NavAction::Forward => native_page::step(&page.webview, native_page::Step::Forward),
            NavAction::Reload => {
                let _ = page.webview.reload();
            }
            NavAction::Home => platform_pages::navigate(&page.webview, &platform.home),
        }
    }

    pub fn close_overlay(&mut self) {
        if self.open_overlay.is_none() {
            return;
        }
        if let Some(below) = self.overlay_below.take().filter(|_| self.overlay_shown) {
            self.open_overlay = Some(below);
            self.route_overlay();
            let _ = self.overlay.set_focus();
            self.push_state();
            return;
        }
        self.hide_overlay();
        self.focus_the_active_page();
        self.push_state();
    }

    pub fn overlay_route_changed(&mut self, route: String) {
        self.overlay_route_now = route;
    }

    pub fn answer_resume(&mut self, accept: bool) {
        let Some(active) = self.active_id.clone() else {
            return;
        };
        let Some(offer) = self.resume.close(&active) else {
            return;
        };
        if accept {
            self.show(&offer.platform_id, Some(offer.url));
        } else {
            self.refresh();
        }
    }

    pub fn find_platform(&self, id: &str) -> Option<Platform> {
        self.platforms.find(id).cloned()
    }

    pub fn add_platform(&mut self, home: &str, id: &str) -> AddPlatformOutcome {
        match self.platforms.add(home, id) {
            Err(reason) => AddPlatformOutcome::Failed { reason },
            Ok(added) => {
                self.tell_everyone_the_platform_list_changed();
                self.learn_name_and_icon_from_the_home_page_of(added.clone());
                AddPlatformOutcome::Added {
                    platform_id: added.id,
                }
            }
        }
    }

    pub fn rename_platform(&mut self, id: &str, name: &str) {
        if self.platforms.rename(id, name) {
            self.tell_everyone_the_platform_list_changed();
        }
    }

    pub fn forget_platform(&mut self, id: &str) {
        let hidden_before = self.hidden_platform_ids();
        if !self.platforms.remove(id) {
            return;
        }
        let still_hidden: Vec<String> = hidden_before
            .into_iter()
            .filter(|hidden| hidden != id)
            .collect();
        self.store.set(state::HIDDEN_PLATFORM_IDS, still_hidden);
        let known = self.platforms.ids();
        for key in [
            state::SIGN_OUT_ON_QUIT_PLATFORM_IDS,
            state::PLATFORM_IDS_STILL_TO_SIGN_OUT,
        ] {
            self.store.list_platform_under(key, id, false, &known);
        }
        if self.favicons.forget(id) {
            self.push_icons();
        }
        self.tell_everyone_the_platform_list_changed();
    }

    pub fn close_page_of(&mut self, platform_id: &str) {
        let is_open = self.platform_pages.contains_key(platform_id);
        self.resume.forget(platform_id);
        self.resume.close(platform_id);
        self.pages_left_hidden.forget(platform_id);
        if !is_open {
            return;
        }
        if self.active_id.as_deref() == Some(platform_id) {
            self.show_another_than(platform_id);
        }
        self.remove_platform_page(platform_id);
        self.pages_left_hidden.forget(platform_id);
        self.refresh();
    }

    pub fn remember_last_page(&mut self, platform_id: &str, url: Option<&str>) {
        let url = url.filter(|_| self.remembers_the_last_page_of(platform_id));
        self.store
            .set_for_platform(state::LAST_URL, platform_id, url);
        self.save_soon();
    }

    pub fn last_page_of(&self, platform_id: &str) -> Option<String> {
        self.store
            .texts_by_platform(state::LAST_URL)
            .remove(platform_id)
    }

    fn remembers_the_last_page_of(&self, platform_id: &str) -> bool {
        resumes_where_left_off_in(&self.store) && !self.signs_out_on_quit(platform_id)
    }

    pub fn set_resume_where_left_off(&mut self, resumes: bool) {
        self.store.set(state::RESUME_WHERE_LEFT_OFF, resumes);
        if !resumes {
            self.store.remove(state::LAST_URL);
            self.resume = ResumeOffers::default();
        }
        self.save_soon();
        self.refresh();
    }

    fn sign_out_on_quit_platform_ids(&self) -> Vec<String> {
        self.store.known_platform_ids_listed_under(
            state::SIGN_OUT_ON_QUIT_PLATFORM_IDS,
            &self.platforms.ids(),
        )
    }

    fn signs_out_on_quit(&self, platform_id: &str) -> bool {
        self.sign_out_on_quit_platform_ids()
            .iter()
            .any(|id| id == platform_id)
    }

    fn platform_ids_still_to_sign_out(&self) -> Vec<String> {
        let signing_out_on_quit = self.sign_out_on_quit_platform_ids();
        self.store
            .known_platform_ids_listed_under(
                state::PLATFORM_IDS_STILL_TO_SIGN_OUT,
                &self.platforms.ids(),
            )
            .into_iter()
            .filter(|id| signing_out_on_quit.contains(id))
            .collect()
    }

    fn mark_still_to_sign_out(&mut self, platform_id: &str, still_to_sign_out: bool) {
        let known = self.platforms.ids();
        self.store.list_platform_under(
            state::PLATFORM_IDS_STILL_TO_SIGN_OUT,
            platform_id,
            still_to_sign_out,
            &known,
        );
    }

    pub fn set_sign_out_on_quit(&mut self, platform_id: &str, signs_out: bool) {
        if self.platforms.find(platform_id).is_none() {
            return;
        }
        let known = self.platforms.ids();
        self.store.list_platform_under(
            state::SIGN_OUT_ON_QUIT_PLATFORM_IDS,
            platform_id,
            signs_out,
            &known,
        );
        self.mark_still_to_sign_out(platform_id, signs_out);
        if signs_out {
            self.store
                .set_for_platform(state::LAST_URL, platform_id, None);
            self.resume.forget(platform_id);
        }
        self.save_now();
        self.push_state();
    }

    fn sign_out_platforms_left_signed_in_by_an_earlier_run(&mut self) {
        let still_to_sign_out = self.platform_ids_still_to_sign_out();
        self.store
            .set(state::PLATFORM_IDS_STILL_TO_SIGN_OUT, &still_to_sign_out);
        for id in still_to_sign_out {
            self.platforms_waiting_for_their_sign_out.insert(id.clone());
            let app = self.app.clone();
            tauri::async_runtime::spawn(async move {
                let signed_out = platform_pages::wipe(&app, &app.state::<Profile>(), &id).await;
                on_the_hub(&app, move |hub| {
                    hub.left_signed_in_platform_signed_out(&id, signed_out.is_ok());
                });
            });
        }
    }

    fn left_signed_in_platform_signed_out(&mut self, platform_id: &str, signed_out: bool) {
        self.platforms_waiting_for_their_sign_out
            .remove(platform_id);
        if signed_out {
            self.finished_signing_out(platform_id);
        } else {
            eprintln!("[hub] could not sign {platform_id} out; trying again when vmux quits");
        }
        if self.active_id.as_deref() == Some(platform_id) {
            self.open_platform(platform_id, None, true);
        }
    }

    fn finished_signing_out(&mut self, platform_id: &str) {
        self.mark_still_to_sign_out(platform_id, false);
        self.store
            .set_for_platform(state::LAST_URL, platform_id, None);
        self.save_now();
    }

    fn shown_platforms(&self) -> Vec<Platform> {
        visible_only(self.platforms.all(), &self.hidden_platform_ids())
            .into_iter()
            .cloned()
            .collect()
    }

    fn shown_platform_ids(&self) -> Vec<String> {
        self.shown_platforms()
            .into_iter()
            .map(|platform| platform.id)
            .collect()
    }

    fn is_shown(&self, platform_id: &str) -> bool {
        !self
            .hidden_platform_ids()
            .iter()
            .any(|hidden| hidden == platform_id)
    }

    pub fn set_platform_order(&mut self, order: &[String]) {
        self.platforms.reorder(order);
        self.tell_everyone_the_platform_list_changed();
    }

    pub fn set_platform_shown(&mut self, platform_id: &str, shown: bool) {
        if self.platforms.find(platform_id).is_none() || self.is_shown(platform_id) == shown {
            return;
        }
        let hidden = with_platform_shown(
            &self.hidden_platform_ids(),
            platform_id,
            shown,
            &self.platforms.ids(),
        );
        self.store.set(state::HIDDEN_PLATFORM_IDS, hidden);
        if !shown {
            self.put_away_hidden(platform_id);
        }
        self.tell_everyone_the_platform_list_changed();
    }

    pub fn snapshot(&self) -> HubState {
        let active_page = self
            .active_id
            .as_ref()
            .and_then(|active| self.platform_pages.get(active));
        let history = active_page.map(|page| page.history).unwrap_or_default();
        let offer = self
            .active_id
            .as_ref()
            .and_then(|active| self.resume.get(active));
        HubState {
            active_id: self.active_id.clone(),
            overlay: self.open_overlay,
            can_go_back: history.can_go_back,
            can_go_forward: history.can_go_forward,
            resume: offer.map(|offer| ResumePrompt {
                platform_id: offer.platform_id.clone(),
                label: offer.label.clone(),
            }),
            active_platform_shows_a_video: self
                .active_id
                .as_ref()
                .is_some_and(|active| self.platforms_showing_a_video.contains(active)),
            active_page_address: self.active_platform().and_then(|platform| {
                let page = self.platform_pages.get(&platform.id)?;
                address_worth_showing(&platform.home, &page.url)
            }),
            picture_in_picture_id: self.picture_in_picture.platform_id().map(str::to_string),
            platforms: self.platforms.all().to_vec(),
            hidden_platform_ids: self.hidden_platform_ids(),
            resumes_where_left_off: resumes_where_left_off_in(&self.store),
            sign_out_on_quit_platform_ids: self.sign_out_on_quit_platform_ids(),
            app_version: self.app_version.clone(),
            update: self.updates.current(),
            lock_vmux: self.app.state::<Profile>().is_locked(),
            window: WindowFacts {
                os: OS,
                focused: self.window.is_focused(),
                maximized: self.window.is_maximized(),
                titlebar_height: if self.window.is_fullscreen() {
                    0
                } else {
                    TITLEBAR_HEIGHT as u32
                },
            },
        }
    }

    pub fn push_state(&mut self) {
        let state = HubStateEvent(self.snapshot());
        let as_sent = serde_json::to_string(&state).unwrap_or_default();
        for page in self.shown_hub_pages() {
            self.tell_unless_it_already_knows(page, &state, &as_sent);
        }
        self.show_the_active_platform_in_the_title();
    }

    fn show_the_active_platform_in_the_title(&self) {
        let title = match self.active_platform() {
            Some(active) => format!(
                "{} – vmux",
                distinct_platform_name(&active, self.platforms.all())
            ),
            None => "vmux".into(),
        };
        self.window.set_title(&title);
    }

    fn tell_unless_it_already_knows(
        &mut self,
        page: HubPage,
        state: &HubStateEvent,
        as_sent: &str,
    ) {
        if self.state_last_sent_to.get(&page).map(String::as_str) == Some(as_sent) {
            return;
        }
        let _ = state.emit_to(&self.app, EventTarget::webview(page.label()));
        self.state_last_sent_to.insert(page, as_sent.to_string());
    }

    pub fn icons(&self) -> BTreeMap<String, String> {
        self.favicons.all()
    }

    fn push_icons(&self) {
        let icons = HubIconsEvent(self.icons());
        for page in HubPage::EVERY {
            let _ = icons.emit_to(&self.app, EventTarget::webview(page.label()));
        }
    }

    pub fn focus(&self) {
        self.window.focus();
    }

    pub fn shortcut_pressed(&mut self, accelerator: &str) {
        if let Some(action) = Action::with_accelerator(accelerator) {
            self.run(action);
            return;
        }
        let platform = position_of_platform_shortcut(accelerator)
            .and_then(|position| self.shown_platform_ids().into_iter().nth(position - 1));
        if let Some(platform) = platform {
            self.show(&platform, None);
        }
    }

    pub fn menu_clicked(&mut self, id: &str) {
        if let Some(action) = Action::with_menu_id(id) {
            self.run(action);
        } else if let Some(platform) = menu::platform_of(id) {
            self.show(platform, None);
        }
    }

    fn run(&mut self, action: Action) {
        match action {
            Action::AddPlatform => self.show(OverlayPage::AddPlatform.id(), None),
            Action::Launchpad => self.show(OverlayPage::Launchpad.id(), None),
            Action::Settings => self.show(OverlayPage::Settings.id(), None),
            Action::PlatformBelow => self.show_neighbour(Step::Down),
            Action::PlatformAbove => self.show_neighbour(Step::Up),
            Action::Back => self.navigate(NavAction::Back),
            Action::Forward => self.navigate(NavAction::Forward),
            Action::Reload => self.navigate(NavAction::Reload),
            Action::Home => self.navigate(NavAction::Home),
            Action::Fullscreen => self.toggle_fullscreen(),
            Action::PictureInPicture => self.toggle_picture_in_picture(),
            Action::DevTools => self.open_dev_tools(),
            Action::Quit => self.quit(),
        }
    }

    pub fn quit(&mut self) {
        if std::mem::replace(&mut self.quitting, true) {
            return;
        }
        let signing_out = self.platform_ids_still_to_sign_out();
        platform_pages::close_login_popups(&self.app);
        for id in &signing_out {
            self.remove_platform_page(id);
            self.store.set_for_platform(state::LAST_URL, id, None);
        }
        self.store.set(state::WINDOW, self.window.state());
        self.save_now();
        let _ = self.window.native().hide();
        let staying_signed_in: Vec<(String, Option<Webview>)> = self
            .platforms_opened_this_session
            .iter()
            .filter(|id| !signing_out.contains(id) && self.platforms.find(id).is_some())
            .map(|id| (id.clone(), self.open_page_of(id)))
            .collect();
        let app = self.app.clone();
        tauri::async_runtime::spawn(async move {
            let mut clean_up = Vec::new();
            let open_pages: Vec<Webview> = staying_signed_in
                .iter()
                .filter_map(|(_, page)| page.clone())
                .collect();
            clean_up.push(tauri::async_runtime::spawn_blocking(move || {
                platform_pages::make_session_cookies_last(&open_pages);
            }));
            for (id, page) in staying_signed_in {
                let app = app.clone();
                clean_up.push(tauri::async_runtime::spawn(async move {
                    if let Err(error) =
                        platform_pages::clear_caches_and_history(&app, &id, page).await
                    {
                        eprintln!("[hub] could not clear the caches of {id}: {error}");
                    }
                }));
            }
            for id in signing_out {
                let app = app.clone();
                clean_up.push(tauri::async_runtime::spawn(async move {
                    match platform_pages::wipe(&app, &app.state::<Profile>(), &id).await {
                        Ok(()) => {
                            let _ =
                                ask_the_hub(&app, move |hub| hub.finished_signing_out(&id)).await;
                        }
                        Err(error) => eprintln!("[hub] could not sign {id} out: {error}"),
                    }
                }));
            }
            let every_step = async {
                for step in clean_up {
                    let _ = step.await;
                }
            };
            let _ = tokio::time::timeout(QUITTING_WAITS_FOR_THE_CLEAN_UP_AT_MOST, every_step).await;
            on_the_hub(&app, Hub::finish_quitting);
        });
    }

    fn finish_quitting(&mut self) {
        self.updates.install_if_asked_before_quitting();
        self.app.exit(0);
    }

    fn show_neighbour(&mut self, step: Step) {
        let next =
            neighbour_in_sidebar_order(&self.shown_platform_ids(), self.active_id.as_deref(), step);
        if let Some(next) = next {
            self.show(&next, None);
        }
    }

    fn hidden_platform_ids(&self) -> Vec<String> {
        hidden_platform_ids_from(
            self.store.raw(state::HIDDEN_PLATFORM_IDS),
            &self.platforms.ids(),
        )
    }

    fn open_page_of(&self, platform_id: &str) -> Option<Webview> {
        self.platform_pages
            .get(platform_id)
            .map(|page| page.webview.clone())
    }

    fn learn_name_and_icon_from_the_home_page_of(&self, platform: Platform) {
        let app = self.app.clone();
        let open_page = self.open_page_of(&platform.id);
        tauri::async_runtime::spawn(async move {
            let fetcher = platform_pages::fetcher_signed_in_to(&app, &platform, open_page).await;
            let page = match &fetcher {
                Some(fetcher) => fetcher.text(&platform.home).await.ok(),
                None => None,
            };
            on_the_hub(&app, move |hub| {
                hub.home_page_fetched(&platform, page, fetcher)
            });
        });
    }

    fn home_page_fetched(
        &mut self,
        platform: &Platform,
        page: Option<FetchedPage>,
        fetcher: Option<Fetcher>,
    ) {
        let Some(still_added) = self.platforms.find(&platform.id).cloned() else {
            return;
        };
        let was_replaced_meanwhile = still_added.home != platform.home;
        if was_replaced_meanwhile {
            return;
        }
        let candidates = candidates_on(&platform.home, page.as_ref());
        self.fetch_icon(&platform.id, candidates, fetcher);
        let name = page.and_then(|page| name_from_page(&page.text, &page.url));
        let is_still_the_name_given_until_the_page_told = still_added.name == platform.name;
        if let Some(name) = name.filter(|_| is_still_the_name_given_until_the_page_told) {
            self.rename_platform(&platform.id, &name);
        }
    }

    fn load_every_icon(&mut self) {
        let now = now();
        let needing_a_fresh_icon: Vec<Platform> = self
            .platforms
            .all()
            .iter()
            .filter(|platform| self.favicons.needs_refresh(&platform.id, now))
            .cloned()
            .collect();
        for platform in needing_a_fresh_icon {
            if !self.favicons.start(&platform.id) {
                continue;
            }
            let app = self.app.clone();
            let open_page = self.open_page_of(&platform.id);
            tauri::async_runtime::spawn(async move {
                let fetcher =
                    platform_pages::fetcher_signed_in_to(&app, &platform, open_page).await;
                let found = match fetcher {
                    Some(fetcher) => {
                        let page = fetcher.text(&platform.home).await.ok();
                        let candidates = candidates_on(&platform.home, page.as_ref());
                        first_image_among(&fetcher, candidates).await
                    }
                    None => None,
                };
                on_the_hub(&app, move |hub| hub.icon_fetched(&platform.id, found));
            });
        }
    }

    fn fetch_icon(&mut self, platform_id: &str, candidates: Vec<String>, fetcher: Option<Fetcher>) {
        let Some(platform) = self.platforms.find(platform_id).cloned() else {
            return;
        };
        if !self.favicons.start(platform_id) {
            return;
        }
        let app = self.app.clone();
        let open_page = self.open_page_of(platform_id);
        tauri::async_runtime::spawn(async move {
            let fetcher = match fetcher {
                Some(fetcher) => Some(fetcher),
                None => platform_pages::fetcher_signed_in_to(&app, &platform, open_page).await,
            };
            let found = match fetcher {
                Some(fetcher) => first_image_among(&fetcher, candidates).await,
                None => None,
            };
            on_the_hub(&app, move |hub| hub.icon_fetched(&platform.id, found));
        });
    }

    fn icon_fetched(&mut self, platform_id: &str, data_url: Option<String>) {
        if self.favicons.finished(platform_id, data_url, now()) {
            self.save_soon();
            self.push_icons();
        }
    }

    fn tell_everyone_the_platform_list_changed(&mut self) {
        self.store.set(state::PLATFORMS, self.platforms.all());
        self.save_soon();
        self.list_shown_platforms_in_the_menu();
        self.push_state();
    }

    fn list_shown_platforms_in_the_menu(&self) {
        menu::show(&self.app, &self.shown_platforms());
    }

    fn show_another_than(&mut self, platform_id: &str) {
        let order = self.platforms.ids();
        let here = order.iter().position(|id| id == platform_id).unwrap_or(0);
        let is_another_on_show = |id: &&String| id.as_str() != platform_id && self.is_shown(id);
        let next = order[here + 1..]
            .iter()
            .find(is_another_on_show)
            .or_else(|| order[..here].iter().rev().find(is_another_on_show))
            .cloned();
        if let Some(next) = next {
            self.open_platform(&next, None, true);
            return;
        }
        self.hide_active_and_unload_it_if_left_hidden();
        self.active_id = None;
        if self.open_overlay.is_some() {
            let _ = self.overlay.set_focus();
        } else {
            let _ = self.chrome.set_focus();
        }
        self.layout();
        self.refresh();
    }

    fn put_away_hidden(&mut self, platform_id: &str) {
        if self.active_id.as_deref() == Some(platform_id) {
            self.show_another_than(platform_id);
        }
        let address = self.unload_and_tell_where_it_was(platform_id);
        self.pages_left_hidden.unloaded(platform_id, address);
        self.refresh();
    }

    fn toggle_fullscreen(&self) {
        self.window.set_fullscreen(!self.window.is_fullscreen());
    }

    pub fn toggle_picture_in_picture(&mut self) {
        let in_picture_in_picture = self
            .picture_in_picture
            .platform_id()
            .and_then(|id| self.platform_pages.get(id));
        if let Some(page) = in_picture_in_picture {
            let _ = page.webview.eval(main_video::LEAVE_PICTURE_IN_PICTURE);
            return;
        }
        let active_page = self
            .active_id
            .as_ref()
            .and_then(|active| self.platform_pages.get(active));
        if let Some(page) = active_page {
            let _ = page
                .webview
                .eval(main_video::show_the_main_video_in_picture_in_picture());
        }
    }

    pub fn platform_page_news(&mut self, id: &str, news: News) {
        let Some(platform) = self.platforms.find(id).cloned() else {
            return;
        };
        let Some(page) = self.platform_pages.get_mut(id) else {
            return;
        };
        match news {
            News::Loading(url) => {
                page.url = url;
                let afterwards = self.picture_in_picture.left(id, NO_LONGER_PLAYING, |id| {
                    self.active_id.as_deref() == Some(id)
                });
                self.apply(afterwards);
            }
            News::Loaded(url) => {
                let webview = page.webview.clone();
                let offers_resume = std::mem::take(&mut page.offers_resume_once_loaded);
                if !self.signs_out_on_quit(id) {
                    platform_pages::make_session_cookies_last_soon(vec![webview]);
                }
                self.navigated(&platform, &url);
                if offers_resume {
                    self.resume.landed(&platform, &url, now());
                    self.refresh();
                }
            }
            News::Said(message) => self.platform_page_said(&platform, &message),
        }
    }

    fn platform_page_said(&mut self, platform: &Platform, said: &Value) {
        let id = platform.id.as_str();
        let is_on = said.get("on").and_then(Value::as_bool) == Some(true);
        match said.get("type").and_then(Value::as_str) {
            Some("moved") => {
                let where_the_engine_says_it_is = self
                    .platform_pages
                    .get(id)
                    .and_then(|page| page.webview.url().ok())
                    .map(String::from)
                    .filter(|url| is_web_address(url));
                if let Some(url) = where_the_engine_says_it_is {
                    self.navigated(platform, &url);
                }
            }
            Some("icons") => {
                let urls: Vec<String> = said
                    .get("urls")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str)
                    .map(str::to_string)
                    .collect();
                if self.favicons.has(id) || urls.is_empty() {
                    return;
                }
                let carries_no_sign_in_for_a_page_to_aim =
                    Fetcher::without_cookies(Reach::for_a_platform_at(&platform.home));
                if let Ok(fetcher) = carries_no_sign_in_for_a_page_to_aim {
                    self.fetch_icon(id, urls, Some(fetcher));
                }
            }
            Some("fullscreen") => self.look_whether_it_shows_something_fullscreen(id),
            Some("pictureInPicture") => {
                let is_on_screen =
                    |platform_id: &str| self.active_id.as_deref() == Some(platform_id);
                let only_a_page_on_screen_can_have_been_asked_for_it = is_on_screen(id);
                if is_on && !only_a_page_on_screen_can_have_been_asked_for_it {
                    return;
                }
                if is_on && let Some(page) = self.platform_pages.get(id) {
                    taskbar::group_the_engines_windows_with_vmux(
                        &page.webview,
                        self.app.config().identifier.clone(),
                    );
                }
                let afterwards = if is_on {
                    self.picture_in_picture.entered(id, is_on_screen)
                } else {
                    let playing = said.get("playing").and_then(Value::as_bool) == Some(true);
                    self.picture_in_picture.left(id, playing, is_on_screen)
                };
                self.apply(afterwards);
                self.refresh();
            }
            Some("videosChanged") => self.look_whether_it_shows_a_video(id),
            _ => {}
        }
    }

    fn apply(&mut self, afterwards: Option<Afterwards>) {
        match afterwards {
            Some(Afterwards::Show(id)) => {
                self.show(&id, None);
                self.focus();
            }
            Some(Afterwards::PutBehindTheScreen(id)) => self.put_behind_the_screen(&id),
            None => {}
        }
    }

    fn look_whether_it_shows_something_fullscreen(&self, id: &str) {
        let Some(page) = self.platform_pages.get(id) else {
            return;
        };
        let app = self.app.clone();
        let id = id.to_string();
        let opened = page.opened;
        native_page::read_whether_it_shows_something_fullscreen(&page.webview, move |shows| {
            on_the_hub(&app, move |hub| hub.fullscreen_looked(&id, opened, shows));
        });
    }

    fn fullscreen_looked(&mut self, id: &str, opened: u64, shows_something_fullscreen: bool) {
        let is_the_same_page = self
            .platform_pages
            .get(id)
            .is_some_and(|page| page.opened == opened);
        if !is_the_same_page {
            return;
        }
        let change = if shows_something_fullscreen {
            self.video_fullscreen
                .entered(id, self.window.is_fullscreen())
        } else {
            self.video_fullscreen.left(id)
        };
        self.fullscreen_changed_for_a_video(change);
    }

    fn fullscreen_changed_for_a_video(&mut self, change: MakeTheWindowFullscreen) {
        if let Some(fullscreen) = change {
            self.window.set_fullscreen(fullscreen);
        }
        self.layout();
    }

    fn navigated(&mut self, platform: &Platform, url: &str) {
        let Some(page) = self.platform_pages.get_mut(&platform.id) else {
            return;
        };
        page.url = url.to_string();
        self.look_whether_it_shows_a_video(&platform.id);
        self.learn_the_history_of(&platform.id);
        self.remember_the_last_page_for_next_launch(&platform.id, url);
        self.resume.moved(&platform.id, url, now());
        self.refresh();
    }

    fn learn_the_history_of(&self, id: &str) {
        let Some(page) = self.platform_pages.get(id) else {
            return;
        };
        let app = self.app.clone();
        let id = id.to_string();
        let opened = page.opened;
        native_page::read_history(&page.webview, move |history| {
            on_the_hub(&app, move |hub| hub.history_learned(&id, opened, history));
        });
    }

    fn history_learned(&mut self, id: &str, opened: u64, history: History) {
        let Some(page) = self
            .platform_pages
            .get_mut(id)
            .filter(|page| page.opened == opened)
        else {
            return;
        };
        page.history = history;
        self.push_state();
    }

    fn look_whether_it_shows_a_video(&mut self, id: &str) {
        let Some(page) = self.platform_pages.get(id) else {
            return;
        };
        let look = self.latest_look_for_a_video.get(id).copied().unwrap_or(0) + 1;
        self.latest_look_for_a_video.insert(id.to_string(), look);
        let app = self.app.clone();
        let id = id.to_string();
        let _ =
            page.webview
                .eval_with_callback(main_video::size_of_the_main_video(), move |answer| {
                    let size = serde_json::from_str::<f64>(&answer).unwrap_or(0.0);
                    let id = id.clone();
                    on_the_hub(&app, move |hub| hub.video_looked(&id, look, size > 0.0));
                });
    }

    fn video_looked(&mut self, id: &str, look: u64, shows: bool) {
        let was_overtaken_by_a_later_look = self.latest_look_for_a_video.get(id) != Some(&look);
        let already_known = shows == self.platforms_showing_a_video.contains(id);
        if was_overtaken_by_a_later_look || already_known || !self.platform_pages.contains_key(id) {
            return;
        }
        if shows {
            self.platforms_showing_a_video.insert(id.to_string());
        } else {
            self.platforms_showing_a_video.remove(id);
        }
        self.push_state();
    }

    fn open_dev_tools(&self) {
        let active_page = self
            .active_id
            .as_ref()
            .and_then(|active| self.platform_pages.get(active));
        let page = match (self.open_overlay, active_page) {
            (None, Some(platform_page)) => Some(&platform_page.webview),
            (Some(_), _) => hub_pages::HAVE_DEVTOOLS.then_some(&self.overlay),
            (None, None) => hub_pages::HAVE_DEVTOOLS.then_some(&self.chrome),
        };
        if let Some(page) = page {
            hub_pages::open_devtools(page);
        }
    }

    fn active_platform(&self) -> Option<Platform> {
        self.active_id
            .as_ref()
            .and_then(|active| self.platforms.find(active))
            .cloned()
    }

    fn focus_the_active_page(&self) {
        let active_page = self
            .active_id
            .as_ref()
            .and_then(|active| self.platform_pages.get(active));
        let _ = match active_page {
            Some(page) => page.webview.set_focus(),
            None => self.chrome.set_focus(),
        };
    }

    fn show_overlay(&mut self, page: OverlayPage) {
        let opens_as_a_modal_over_settings =
            page == OverlayPage::AddPlatform && self.open_overlay == Some(OverlayPage::Settings);
        if opens_as_a_modal_over_settings {
            self.overlay_below = self.open_overlay;
        } else if Some(page) != self.open_overlay {
            self.overlay_below = None;
        }
        self.open_overlay = Some(page);
        self.route_overlay();
        self.overlay_shown = true;
        hub_pages::show(&self.overlay, true);
        let _ = self.overlay.set_focus();
        self.push_state();
    }

    fn hide_overlay(&mut self) {
        let was_open = self.open_overlay.take().is_some();
        self.overlay_below = None;
        if !was_open {
            return;
        }
        self.overlay_shown = false;
        hub_pages::show(&self.overlay, false);
        self.route_overlay();
        let closed = HubStateEvent(self.snapshot());
        let as_sent = serde_json::to_string(&closed).unwrap_or_default();
        self.tell_unless_it_already_knows(HubPage::Overlay, &closed, &as_sent);
    }

    fn route_overlay(&mut self) {
        let route = overlay_route(
            self.open_overlay,
            self.overlay_below,
            &self.overlay_route_now,
        );
        if route == self.overlay_route_now {
            return;
        }
        self.overlay_route_now.clone_from(&route);
        let _ =
            HubRouteEvent(route).emit_to(&self.app, EventTarget::webview(HubPage::Overlay.label()));
    }

    fn has_something_to_prompt(&self) -> bool {
        self.active_id
            .as_ref()
            .is_some_and(|active| self.resume.get(active).is_some())
    }

    fn shown_hub_pages(&self) -> Vec<HubPage> {
        let mut pages = vec![HubPage::Chrome];
        if self.prompt_shown {
            pages.push(HubPage::Prompt);
        }
        if self.overlay_shown {
            pages.push(HubPage::Overlay);
        }
        pages
    }

    fn add_platform_page(
        &mut self,
        platform: &Platform,
        url: &str,
        offers_resume_once_loaded: bool,
    ) {
        let content = self.areas().content;
        let profile = self.app.state::<Profile>();
        match platform_pages::open(self.window.native(), &profile, &platform.id, url, content) {
            Ok(webview) => {
                self.pages_opened += 1;
                self.platform_pages.insert(
                    platform.id.clone(),
                    PlatformPage {
                        webview,
                        opened: self.pages_opened,
                        url: url.to_string(),
                        history: History::default(),
                        offers_resume_once_loaded,
                    },
                );
                self.opened_this_session(platform);
            }
            Err(error) => eprintln!("[hub] could not open {}: {error}", platform.id),
        }
    }

    fn opened_this_session(&mut self, platform: &Platform) {
        if self.signs_out_on_quit(&platform.id) {
            self.mark_still_to_sign_out(&platform.id, true);
            self.save_now();
        }
        if !self
            .platforms_opened_this_session
            .insert(platform.id.clone())
        {
            return;
        }
        let Some(page) = self.open_page_of(&platform.id) else {
            return;
        };
        let app = self.app.clone();
        let id = platform.id.clone();
        tauri::async_runtime::spawn(async move {
            if let Err(error) =
                platform_pages::clear_caches_and_history(&app, &id, Some(page)).await
            {
                eprintln!("[hub] could not clear the caches of {id}: {error}");
            }
        });
    }

    fn remember_the_last_page_for_next_launch(&mut self, platform_id: &str, url: &str) {
        if !is_web_address(url) || !self.remembers_the_last_page_of(platform_id) {
            return;
        }
        self.store
            .set_for_platform(state::LAST_URL, platform_id, Some(url));
        self.save_soon();
    }

    fn switch_to(&mut self, id: &str, keep_the_overlay_open: bool) {
        let overlay_stays_in_front = keep_the_overlay_open && self.open_overlay.is_some();
        if !overlay_stays_in_front {
            self.hide_overlay();
        }
        if self.active_id.as_deref() != Some(id) {
            self.hide_active_and_unload_it_if_left_hidden();
        }
        self.active_id = Some(id.to_string());
        if let Some(page) = self.platform_pages.get(id) {
            hub_pages::show(&page.webview, true);
            native_page::rest(&page.webview, false);
            native_page::set_muted(&page.webview, false);
            let _ = if overlay_stays_in_front {
                self.overlay.set_focus()
            } else {
                page.webview.set_focus()
            };
        }
        self.layout();
        self.refresh();
    }

    fn hide_active_and_unload_it_if_left_hidden(&mut self) {
        let Some(id) = self.active_id.clone() else {
            return;
        };
        let change = self.video_fullscreen.left(&id);
        self.fullscreen_changed_for_a_video(change);
        if self.picture_in_picture.is_showing(&id) {
            self.hide_platform_page(&id);
        } else {
            self.put_behind_the_screen(&id);
        }
    }

    fn hide_platform_page(&self, id: &str) {
        if let Some(page) = self.platform_pages.get(id) {
            hub_pages::show(&page.webview, false);
        }
    }

    fn put_behind_the_screen(&mut self, id: &str) {
        let Some(page) = self.platform_pages.get(id) else {
            return;
        };
        hub_pages::show(&page.webview, false);
        let _ = page
            .webview
            .eval(main_video::PAUSE_MEDIA_AND_EXIT_FULLSCREEN);
        native_page::set_muted(&page.webview, true);
        native_page::rest(&page.webview, true);
        let ticket = self.pages_left_hidden.hidden(id);
        let id = id.to_string();
        after(&self.app, UNLOAD_HIDDEN_PAGES_AFTER, move |hub| {
            hub.hidden_page_waited_long_enough(&id, ticket);
        });
    }

    fn hidden_page_waited_long_enough(&mut self, id: &str, ticket: Ticket) {
        if !self.pages_left_hidden.is_due(id, ticket) {
            return;
        }
        let address = self.unload_and_tell_where_it_was(id);
        self.pages_left_hidden.unloaded(id, address);
    }

    fn unload_and_tell_where_it_was(&mut self, id: &str) -> Option<String> {
        if self.active_id.as_deref() == Some(id) || self.platforms.find(id).is_none() {
            return None;
        }
        let address = self.platform_pages.get(id)?.url.clone();
        self.remove_platform_page(id);
        is_web_address(&address).then_some(address)
    }

    fn remove_platform_page(&mut self, id: &str) {
        self.picture_in_picture.forget(id);
        self.platforms_showing_a_video.remove(id);
        self.latest_look_for_a_video.remove(id);
        if let Some(page) = self.platform_pages.remove(id) {
            let _ = page.webview.close();
        }
    }

    fn refresh(&mut self) {
        if self.has_something_to_prompt() && self.prompt.is_none() {
            self.open_the_prompt();
        }
        self.place_prompt();
        self.push_state();
    }

    fn open_the_prompt(&mut self) {
        let area = self.areas().prompt.unwrap_or_default();
        let profile = self.app.state::<Profile>();
        match hub_pages::open_prompt(self.window.native(), &profile, area) {
            Ok(prompt) => self.prompt = Some(prompt),
            Err(error) => eprintln!("[hub] could not open the prompt: {error}"),
        }
    }

    fn areas(&self) -> Layout {
        let (width, height) = self.window.content_size();
        compute_layout(LayoutInput {
            width,
            height,
            titlebar_height: TITLEBAR_HEIGHT,
            window_fullscreen: self.window.is_fullscreen(),
            video_fullscreen: self
                .active_id
                .as_ref()
                .is_some_and(|active| self.video_fullscreen.is_showing(active)),
        })
    }

    fn place_prompt(&mut self) {
        let Some(prompt) = &self.prompt else {
            return;
        };
        let area: Option<Rectangle> = if self.has_something_to_prompt() {
            self.areas().prompt
        } else {
            None
        };
        let was_shown = self.prompt_shown;
        self.prompt_shown = area.is_some();
        if let Some(area) = area {
            hub_pages::place(prompt, area);
        }
        hub_pages::show(prompt, area.is_some());
        if self.prompt_shown && !was_shown {
            self.state_last_sent_to.remove(&HubPage::Prompt);
        }
    }

    fn layout(&mut self) {
        let areas = self.areas();
        hub_pages::place(&self.overlay, areas.window);
        for page in self.platform_pages.values() {
            hub_pages::place(&page.webview, areas.content);
            native_page::round_corners(&page.webview, areas.content_corner_radius);
        }
        self.place_prompt();
    }

    pub fn check_for_updates(&mut self) {
        self.updates.check();
        self.push_state();
    }

    pub fn download_update(&mut self) {
        self.updates.download();
        self.push_state();
    }

    pub fn restart_to_update(&mut self) {
        if !self.updates.is_ready_to_install() {
            return;
        }
        self.store.set(state::WINDOW, self.window.state());
        self.save_now();
        self.updates.restart_and_install();
    }

    pub fn set_update_automatically(&mut self, automatically: bool) {
        if self.updates.set_automatically(automatically) {
            self.store.set(state::UPDATE_AUTOMATICALLY, automatically);
            self.save_soon();
        }
        self.push_state();
    }

    pub fn update_heard(&mut self, event: UpdateEvent) {
        self.updates.heard(event);
        self.push_state();
    }

    fn save_soon(&mut self) {
        if std::mem::replace(&mut self.save_scheduled, true) {
            return;
        }
        after(&self.app, SAVE_AFTER, Self::save_now);
    }

    fn save_now(&mut self) {
        self.save_scheduled = false;
        let profile = self.app.state::<Profile>();
        let unsaved = [
            (STATE_FILE, self.store.take_unsaved_text()),
            (FAVICON_FILE, self.favicons.take_unsaved_text()),
        ];
        for (name, text) in unsaved {
            let Some(text) = text else {
                continue;
            };
            if let Err(error) = profile.write_sealed(name, &text) {
                eprintln!("[hub] could not save {name}: {error}");
            }
        }
    }
}

fn resumes_where_left_off_in(store: &StateStore) -> bool {
    store.flag(state::RESUME_WHERE_LEFT_OFF).unwrap_or(true)
}

fn listen_to_the_window(app: &AppHandle, window: &tauri::Window) {
    let app = app.clone();
    window.on_window_event(move |event| match event {
        WindowEvent::Resized(_)
        | WindowEvent::Moved(_)
        | WindowEvent::ScaleFactorChanged { .. } => {
            on_the_hub(&app, Hub::window_resized);
        }
        WindowEvent::Focused(focused) => {
            let focused = *focused;
            on_the_hub(&app, move |hub| hub.window_focus_changed(focused));
        }
        WindowEvent::CloseRequested { api, .. } => {
            api.prevent_close();
            on_the_hub(&app, Hub::quit);
        }
        _ => {}
    });
}
