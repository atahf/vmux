use std::collections::BTreeMap;

use tauri::{AppHandle, Manager};

use crate::hub::runner::{ask_the_hub, on_the_hub};
use crate::hub::{AddPlatformOutcome, HubAction, HubState};
use crate::platform::platform_data::{self, PlatformDataAction, PlatformDataOutcome};
use crate::storage::lock::NotUnlocked;
use crate::storage::profile::Profile;

#[tauri::command]
pub async fn get_state(app: AppHandle) -> Result<HubState, String> {
    ask_the_hub(&app, |hub| hub.snapshot()).await
}

#[tauri::command]
pub async fn get_icons(app: AppHandle) -> Result<BTreeMap<String, String>, String> {
    ask_the_hub(&app, |hub| hub.icons()).await
}

#[tauri::command]
pub fn hub_action(app: AppHandle, action: HubAction) {
    on_the_hub(&app, move |hub| hub.handle(action));
}

#[tauri::command]
pub async fn add_platform(
    app: AppHandle,
    home: String,
    id: String,
) -> Result<AddPlatformOutcome, String> {
    ask_the_hub(&app, move |hub| hub.add_platform(&home, &id)).await
}

#[tauri::command]
pub async fn platform_data(
    app: AppHandle,
    action: PlatformDataAction,
) -> Option<PlatformDataOutcome> {
    platform_data::run(&app, action).await
}

#[tauri::command]
pub async fn set_lock_vmux(app: AppHandle, locked: bool) -> Option<String> {
    let locking = app.clone();
    let changed =
        tauri::async_runtime::spawn_blocking(move || locking.state::<Profile>().set_locked(locked))
            .await;
    on_the_hub(&app, |hub| hub.push_state());
    match changed {
        Ok(Ok(()) | Err(NotUnlocked::Refused)) => None,
        Ok(Err(NotUnlocked::Unavailable(reason))) => Some(reason),
        Err(error) => Some(error.to_string()),
    }
}
