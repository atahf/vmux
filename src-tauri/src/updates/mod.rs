pub mod updater;

use std::sync::LazyLock;
use std::time::Duration;

use regex::Regex;
use serde::Serialize;
use specta::Type;

pub const BETWEEN_CHECKS_IN_THE_BACKGROUND: Duration = Duration::from_secs(6 * 60 * 60);
const LONGEST_REASON_SHOWN: usize = 160;

static COULD_NOT_REACH_THE_SERVER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)error sending request|dns error|timed out|connection|net::")
        .expect("a valid pattern")
});
static NO_UPDATE_FILE_ON_THE_RELEASE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)valid release JSON|404").expect("a valid pattern"));

#[derive(Serialize, Type, Clone, Debug, PartialEq, Eq)]
#[serde(tag = "status", rename_all = "camelCase")]
pub enum UpdateProgress {
    Unavailable,
    NotCheckedYet,
    Checking,
    UpToDate,
    Available { version: String },
    Downloading { version: String, percent: u32 },
    Ready { version: String },
    Failed { reason: String },
}

#[derive(Serialize, Type, Clone, Debug, PartialEq, Eq)]
pub struct UpdateState {
    #[serde(flatten)]
    pub progress: UpdateProgress,
    pub automatically: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpdateFailure {
    Offline,
    NoReleases,
    Other(String),
}

impl UpdateFailure {
    pub fn of(message: &str) -> Self {
        if COULD_NOT_REACH_THE_SERVER.is_match(message) {
            Self::Offline
        } else if NO_UPDATE_FILE_ON_THE_RELEASE.is_match(message) {
            Self::NoReleases
        } else {
            Self::Other(message.to_string())
        }
    }

    pub fn reason_in_one_line(&self) -> String {
        match self {
            Self::Offline => {
                "The update server could not be reached. Check your connection.".into()
            }
            Self::NoReleases => "vmux couldn't find its releases.".into(),
            Self::Other(message) => {
                let first_line: String = message
                    .lines()
                    .next()
                    .unwrap_or_default()
                    .trim()
                    .chars()
                    .take(LONGEST_REASON_SHOWN)
                    .collect();
                if first_line.is_empty() {
                    "The update did not work.".into()
                } else {
                    first_line
                }
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum UpdateEvent {
    UpToDate,
    Found(String),
    Downloaded(f64),
    ReadyToInstall(String),
    Failed(UpdateFailure),
}

pub trait Updater: Send {
    fn check(&mut self);
    fn download(&mut self);
    fn install_when_the_app_quits(&mut self, install: bool);
    fn restart_and_install(&mut self);
    fn install_if_asked_before_quitting(&mut self);
}

pub trait Background: Send {
    fn check_every(&mut self, period: Duration);
    fn stop(&mut self);
    fn is_running(&self) -> bool;
}

pub struct Updates {
    updater: Option<Box<dyn Updater>>,
    background: Box<dyn Background>,
    progress: UpdateProgress,
    automatically: bool,
}

impl Updates {
    pub fn new(
        mut updater: Option<Box<dyn Updater>>,
        automatically: bool,
        background: Box<dyn Background>,
    ) -> Self {
        let progress = match updater.as_mut() {
            Some(updater) => {
                updater.install_when_the_app_quits(automatically);
                UpdateProgress::NotCheckedYet
            }
            None => UpdateProgress::Unavailable,
        };
        Self {
            updater,
            background,
            progress,
            automatically,
        }
    }

    pub fn current(&self) -> UpdateState {
        UpdateState {
            progress: self.progress.clone(),
            automatically: self.automatically,
        }
    }

    pub fn start(&mut self) {
        if self.automatically {
            self.check_now_and_every_so_often();
        }
    }

    pub fn check(&mut self) {
        let is_busy_or_done = matches!(
            self.progress,
            UpdateProgress::Unavailable
                | UpdateProgress::Checking
                | UpdateProgress::Available { .. }
                | UpdateProgress::Downloading { .. }
                | UpdateProgress::Ready { .. }
        );
        let Some(updater) = self.updater.as_mut().filter(|_| !is_busy_or_done) else {
            return;
        };
        self.progress = UpdateProgress::Checking;
        updater.check();
    }

    pub fn download(&mut self) {
        let UpdateProgress::Available { version } = &self.progress else {
            return;
        };
        let Some(updater) = self.updater.as_mut() else {
            return;
        };
        self.progress = UpdateProgress::Downloading {
            version: version.clone(),
            percent: 0,
        };
        updater.download();
    }

    pub fn set_automatically(&mut self, automatically: bool) -> bool {
        if automatically == self.automatically {
            return false;
        }
        self.automatically = automatically;
        if let Some(updater) = self.updater.as_mut() {
            updater.install_when_the_app_quits(automatically);
        }
        if automatically {
            self.download();
            self.check_now_and_every_so_often();
        } else {
            self.background.stop();
        }
        true
    }

    pub fn is_ready_to_install(&self) -> bool {
        self.updater.is_some() && matches!(self.progress, UpdateProgress::Ready { .. })
    }

    pub fn restart_and_install(&mut self) {
        if !self.is_ready_to_install() {
            return;
        }
        if let Some(updater) = self.updater.as_mut() {
            updater.restart_and_install();
        }
    }

    pub fn install_if_asked_before_quitting(&mut self) {
        if let Some(updater) = self.updater.as_mut() {
            updater.install_if_asked_before_quitting();
        }
    }

    pub fn heard(&mut self, event: UpdateEvent) {
        match event {
            UpdateEvent::UpToDate => self.up_to_date(),
            UpdateEvent::Found(version) => self.found(version),
            UpdateEvent::Downloaded(percent) => self.downloaded(percent),
            UpdateEvent::ReadyToInstall(version) => self.ready_to_install(version),
            UpdateEvent::Failed(failure) => self.failed(&failure),
        }
    }

    pub fn up_to_date(&mut self) {
        self.progress = UpdateProgress::UpToDate;
    }

    pub fn found(&mut self, version: String) {
        self.progress = UpdateProgress::Available { version };
        if self.automatically {
            self.download();
        }
    }

    pub fn downloaded(&mut self, percent: f64) {
        let percent = percent.clamp(0.0, 100.0).floor() as u32;
        if let UpdateProgress::Downloading { percent: shown, .. } = &mut self.progress {
            *shown = percent;
        }
    }

    pub fn ready_to_install(&mut self, version: String) {
        self.progress = UpdateProgress::Ready { version };
    }

    pub fn failed(&mut self, failure: &UpdateFailure) {
        self.progress = UpdateProgress::Failed {
            reason: failure.reason_in_one_line(),
        };
    }

    fn check_now_and_every_so_often(&mut self) {
        if self.updater.is_none() {
            return;
        }
        self.check();
        if !self.background.is_running() {
            self.background
                .check_every(BETWEEN_CHECKS_IN_THE_BACKGROUND);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use super::*;

    #[derive(Default)]
    struct Calls {
        checks: u32,
        downloads: u32,
        restarts: u32,
        install_on_quit: Vec<bool>,
    }

    struct FakeUpdater(Arc<Mutex<Calls>>);

    impl Updater for FakeUpdater {
        fn check(&mut self) {
            self.0.lock().unwrap().checks += 1;
        }
        fn download(&mut self) {
            self.0.lock().unwrap().downloads += 1;
        }
        fn install_when_the_app_quits(&mut self, install: bool) {
            self.0.lock().unwrap().install_on_quit.push(install);
        }
        fn restart_and_install(&mut self) {
            self.0.lock().unwrap().restarts += 1;
        }
        fn install_if_asked_before_quitting(&mut self) {}
    }

    struct FakeClock(Arc<Mutex<bool>>);

    impl Background for FakeClock {
        fn check_every(&mut self, _period: Duration) {
            *self.0.lock().unwrap() = true;
        }
        fn stop(&mut self) {
            *self.0.lock().unwrap() = false;
        }
        fn is_running(&self) -> bool {
            *self.0.lock().unwrap()
        }
    }

    struct Setup {
        updates: Updates,
        calls: Arc<Mutex<Calls>>,
        clock: Arc<Mutex<bool>>,
    }

    impl Setup {
        fn new(automatically: bool) -> Self {
            Self::with(automatically, true)
        }

        fn with(automatically: bool, can_update: bool) -> Self {
            let calls = Arc::new(Mutex::new(Calls::default()));
            let clock = Arc::new(Mutex::new(false));
            let updater =
                can_update.then(|| Box::new(FakeUpdater(calls.clone())) as Box<dyn Updater>);
            let updates = Updates::new(updater, automatically, Box::new(FakeClock(clock.clone())));
            Self {
                updates,
                calls,
                clock,
            }
        }

        fn six_hours_pass(&mut self) {
            if *self.clock.lock().unwrap() {
                self.updates.check();
            }
        }

        fn checks(&self) -> u32 {
            self.calls.lock().unwrap().checks
        }

        fn downloads(&self) -> u32 {
            self.calls.lock().unwrap().downloads
        }

        fn install_on_quit(&self) -> Vec<bool> {
            self.calls.lock().unwrap().install_on_quit.clone()
        }

        fn clock_is_running(&self) -> bool {
            *self.clock.lock().unwrap()
        }

        fn progress(&self) -> UpdateProgress {
            self.updates.current().progress
        }
    }

    fn version() -> String {
        "1.2.0".into()
    }

    #[test]
    fn updating_automatically_checks_at_start_and_every_few_hours_and_installs_on_quit() {
        let mut setup = Setup::new(true);
        setup.updates.start();
        assert_eq!(setup.checks(), 1);
        assert_eq!(setup.install_on_quit(), vec![true]);

        setup.updates.up_to_date();
        setup.six_hours_pass();
        assert_eq!(setup.checks(), 2);
    }

    #[test]
    fn updating_automatically_downloads_a_new_version_as_soon_as_it_is_found() {
        let mut setup = Setup::new(true);
        setup.updates.start();
        setup.updates.found(version());
        assert_eq!(setup.downloads(), 1);
        assert_eq!(
            setup.updates.current(),
            UpdateState {
                progress: UpdateProgress::Downloading {
                    version: version(),
                    percent: 0
                },
                automatically: true,
            }
        );

        setup.updates.downloaded(41.7);
        assert_eq!(
            setup.progress(),
            UpdateProgress::Downloading {
                version: version(),
                percent: 41
            }
        );

        setup.updates.ready_to_install(version());
        assert_eq!(
            setup.progress(),
            UpdateProgress::Ready { version: version() }
        );
    }

    #[test]
    fn updating_automatically_does_not_check_again_while_a_version_downloads_or_waits() {
        let mut setup = Setup::new(true);
        setup.updates.start();
        setup.updates.found(version());
        setup.six_hours_pass();
        setup.updates.ready_to_install(version());
        setup.six_hours_pass();
        assert_eq!(setup.checks(), 1);
    }

    #[test]
    fn updating_when_asked_never_checks_on_its_own_and_does_not_install_on_quit() {
        let mut setup = Setup::new(false);
        setup.updates.start();
        assert!(!setup.clock_is_running());
        assert_eq!(setup.checks(), 0);
        assert_eq!(setup.install_on_quit(), vec![false]);
    }

    #[test]
    fn updating_when_asked_waits_for_the_user_before_downloading_a_version_it_found() {
        let mut setup = Setup::new(false);
        setup.updates.check();
        assert_eq!(setup.progress(), UpdateProgress::Checking);
        setup.updates.found(version());
        assert_eq!(setup.downloads(), 0);
        assert_eq!(
            setup.updates.current(),
            UpdateState {
                progress: UpdateProgress::Available { version: version() },
                automatically: false,
            }
        );

        setup.updates.download();
        assert_eq!(setup.downloads(), 1);
        assert!(matches!(
            setup.progress(),
            UpdateProgress::Downloading { .. }
        ));
    }

    #[test]
    fn restarts_into_the_new_version_only_once_it_is_ready() {
        let mut setup = Setup::new(false);
        setup.updates.restart_and_install();
        assert_eq!(setup.calls.lock().unwrap().restarts, 0);
        assert!(!setup.updates.is_ready_to_install());

        setup.updates.found(version());
        setup.updates.download();
        setup.updates.ready_to_install(version());
        assert!(setup.updates.is_ready_to_install());
        setup.updates.restart_and_install();
        assert_eq!(setup.calls.lock().unwrap().restarts, 1);
    }

    #[test]
    fn turning_it_on_checks_now_and_downloads_what_was_already_found() {
        let mut setup = Setup::new(false);
        setup.updates.check();
        setup.updates.found(version());
        assert!(setup.updates.set_automatically(true));

        assert_eq!(setup.install_on_quit(), vec![false, true]);
        assert_eq!(setup.downloads(), 1);
        assert!(setup.clock_is_running());
        assert!(setup.updates.current().automatically);
    }

    #[test]
    fn turning_it_off_stops_the_background_checks_and_installing_on_quit() {
        let mut setup = Setup::new(true);
        setup.updates.start();
        setup.updates.up_to_date();
        assert!(setup.updates.set_automatically(false));
        setup.six_hours_pass();

        assert_eq!(setup.install_on_quit(), vec![true, false]);
        assert!(!setup.clock_is_running());
        assert_eq!(setup.checks(), 1);
    }

    #[test]
    fn setting_it_to_what_it_already_is_changes_nothing() {
        let mut setup = Setup::new(true);
        assert!(!setup.updates.set_automatically(true));
    }

    #[test]
    fn a_build_that_cannot_update_itself_says_so_and_never_checks() {
        let mut setup = Setup::with(true, false);
        setup.updates.start();
        setup.updates.check();
        assert!(setup.updates.set_automatically(false));

        assert_eq!(
            setup.updates.current(),
            UpdateState {
                progress: UpdateProgress::Unavailable,
                automatically: false,
            }
        );
        assert!(!setup.clock_is_running());
    }

    #[test]
    fn shows_a_failure_in_one_line_and_lets_the_user_check_again() {
        let mut setup = Setup::new(false);
        setup.updates.check();
        setup
            .updates
            .failed(&UpdateFailure::of("net::ERR_INTERNET_DISCONNECTED"));
        assert_eq!(
            setup.progress(),
            UpdateProgress::Failed {
                reason: "The update server could not be reached. Check your connection.".into()
            }
        );

        setup.updates.check();
        assert_eq!(setup.checks(), 2);
    }

    #[test]
    fn explains_what_the_tauri_updater_says() {
        let reason = |message: &str| UpdateFailure::of(message).reason_in_one_line();
        assert_eq!(
            reason("error sending request for url (https://github.com/)"),
            "The update server could not be reached. Check your connection."
        );
        assert_eq!(
            reason("Could not fetch a valid release JSON from the remote"),
            "vmux couldn't find its releases."
        );
        assert_eq!(
            reason("signature verification failed\nmore"),
            "signature verification failed"
        );
        assert_eq!(reason(""), "The update did not work.");
    }

    #[test]
    fn sends_the_state_the_renderer_reads() {
        let state = UpdateState {
            progress: UpdateProgress::Downloading {
                version: version(),
                percent: 3,
            },
            automatically: true,
        };
        assert_eq!(
            serde_json::to_value(state).unwrap(),
            serde_json::json!({
                "status": "downloading",
                "version": "1.2.0",
                "percent": 3,
                "automatically": true
            })
        );
        let not_checked = UpdateState {
            progress: UpdateProgress::NotCheckedYet,
            automatically: false,
        };
        assert_eq!(
            serde_json::to_value(not_checked).unwrap()["status"],
            "notCheckedYet"
        );
    }
}
