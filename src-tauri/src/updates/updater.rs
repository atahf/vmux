use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use tauri::async_runtime::JoinHandle;
use tauri::{AppHandle, Manager};
use tauri_plugin_updater::{Update, UpdaterExt};

use crate::hub::runner::on_the_hub;
use crate::storage::profile::Profile;
use crate::updates::{Background, UpdateEvent, UpdateFailure, Updater};

#[derive(Default)]
struct Found {
    update: Option<Update>,
    downloaded: Option<Vec<u8>>,
}

struct TauriUpdater {
    app: AppHandle,
    found: Arc<Mutex<Found>>,
    install_on_quit: bool,
    opens_again_after_quitting: bool,
}

fn tell_the_hub(app: &AppHandle, event: UpdateEvent) {
    on_the_hub(app, move |hub| hub.update_heard(event));
}

fn failure_of(error: &tauri_plugin_updater::Error) -> UpdateFailure {
    UpdateFailure::of(&error.to_string())
}

impl TauriUpdater {
    fn found(&self) -> std::sync::MutexGuard<'_, Found> {
        self.found.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn install(&self, opens_again_after_installing: bool) -> bool {
        let found = self.found();
        let (Some(update), Some(bytes)) = (&found.update, &found.downloaded) else {
            return false;
        };
        let installing = update
            .clone()
            .restart_after_install(opens_again_after_installing);
        match installing.install(bytes) {
            Ok(()) => true,
            Err(error) => {
                tell_the_hub(&self.app, UpdateEvent::Failed(failure_of(&error)));
                false
            }
        }
    }
}

impl Updater for TauriUpdater {
    fn check(&mut self) {
        let app = self.app.clone();
        let found = self.found.clone();
        tauri::async_runtime::spawn(async move {
            let checked = match app.updater() {
                Ok(updater) => updater.check().await.map_err(|error| error.to_string()),
                Err(error) => Err(error.to_string()),
            };
            let event = match checked {
                Ok(Some(update)) => {
                    let version = update.version.clone();
                    *found.lock().unwrap_or_else(PoisonError::into_inner) = Found {
                        update: Some(update),
                        downloaded: None,
                    };
                    UpdateEvent::Found(version)
                }
                Ok(None) => UpdateEvent::UpToDate,
                Err(error) => UpdateEvent::Failed(UpdateFailure::of(&error)),
            };
            tell_the_hub(&app, event);
        });
    }

    fn download(&mut self) {
        let Some(update) = self.found().update.clone() else {
            return;
        };
        let app = self.app.clone();
        let found = self.found.clone();
        tauri::async_runtime::spawn(async move {
            let mut received = 0usize;
            let mut last_told = None;
            let progress_from = app.clone();
            let downloaded = update
                .download(
                    move |chunk, total| {
                        received += chunk;
                        let Some(total) = total.filter(|total| *total > 0) else {
                            return;
                        };
                        let percent = (received as f64 / total as f64 * 100.0).min(100.0);
                        if last_told != Some(percent.floor()) {
                            last_told = Some(percent.floor());
                            tell_the_hub(&progress_from, UpdateEvent::Downloaded(percent));
                        }
                    },
                    || {},
                )
                .await;
            let event = match downloaded {
                Ok(bytes) => {
                    found
                        .lock()
                        .unwrap_or_else(PoisonError::into_inner)
                        .downloaded = Some(bytes);
                    UpdateEvent::ReadyToInstall(update.version.clone())
                }
                Err(error) => UpdateEvent::Failed(failure_of(&error)),
            };
            tell_the_hub(&app, event);
        });
    }

    fn install_when_the_app_quits(&mut self, install: bool) {
        self.install_on_quit = install;
    }

    fn restart_and_install(&mut self) {
        self.install_on_quit = true;
        self.opens_again_after_quitting = true;
        on_the_hub(&self.app, |hub| hub.quit());
    }

    fn install_if_asked_before_quitting(&mut self) {
        let installed = self.install_on_quit && self.install(self.opens_again_after_quitting);
        if !self.opens_again_after_quitting {
            return;
        }
        if cfg!(target_os = "macos") {
            self.app.state::<Profile>().open_again_after_vmux_exits();
        } else if !installed {
            self.app.restart();
        }
    }
}

pub fn of_this_build(app: &AppHandle) -> Option<Box<dyn Updater>> {
    let is_built_from_source_for_development = cfg!(debug_assertions);
    if is_built_from_source_for_development {
        return None;
    }
    Some(Box::new(TauriUpdater {
        app: app.clone(),
        found: Arc::default(),
        install_on_quit: false,
        opens_again_after_quitting: false,
    }))
}

struct ChecksInTheBackground {
    app: AppHandle,
    task: Option<JoinHandle<()>>,
}

impl Background for ChecksInTheBackground {
    fn check_every(&mut self, period: Duration) {
        let app = self.app.clone();
        self.task = Some(tauri::async_runtime::spawn(async move {
            loop {
                tokio::time::sleep(period).await;
                on_the_hub(&app, |hub| hub.check_for_updates());
            }
        }));
    }

    fn stop(&mut self) {
        if let Some(task) = self.task.take() {
            task.abort();
        }
    }

    fn is_running(&self) -> bool {
        self.task.is_some()
    }
}

pub fn checks_in_the_background(app: &AppHandle) -> Box<dyn Background> {
    Box::new(ChecksInTheBackground {
        app: app.clone(),
        task: None,
    })
}
