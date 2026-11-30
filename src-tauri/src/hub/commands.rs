use std::collections::BTreeMap;

use tauri::{AppHandle, Manager};
use zeroize::Zeroizing;

use crate::hub::runner::{ask_the_hub, on_the_hub};
use crate::hub::{AddPlatformOutcome, HubState, NavAction};
use crate::platform::platform_data::{self, PlatformDataOutcome};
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
pub fn select(app: AppHandle, id: String) {
    on_the_hub(&app, move |hub| hub.show(&id, None));
}

#[tauri::command]
pub fn navigate(app: AppHandle, action: NavAction) {
    on_the_hub(&app, move |hub| hub.navigate(action));
}

#[tauri::command]
pub fn answer_resume(app: AppHandle, accept: bool) {
    on_the_hub(&app, move |hub| hub.answer_resume(accept));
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
pub fn rename_platform(app: AppHandle, platform_id: String, name: String) {
    on_the_hub(&app, move |hub| hub.rename_platform(&platform_id, &name));
}

#[tauri::command]
pub async fn remove_platform(app: AppHandle, platform_id: String) -> Option<PlatformDataOutcome> {
    platform_data::remove(&app, platform_id).await
}

#[tauri::command]
pub fn set_platform_order(app: AppHandle, order: Vec<String>) {
    on_the_hub(&app, move |hub| hub.set_platform_order(&order));
}

#[tauri::command]
pub fn set_platform_shown(app: AppHandle, platform_id: String, shown: bool) {
    on_the_hub(&app, move |hub| hub.set_platform_shown(&platform_id, shown));
}

#[tauri::command]
pub async fn reset_platform_data(
    app: AppHandle,
    platform_id: String,
) -> Option<PlatformDataOutcome> {
    platform_data::reset(&app, platform_id).await
}

#[tauri::command]
pub async fn export_platform_data(
    app: AppHandle,
    platform_id: String,
    passphrase: String,
) -> Option<PlatformDataOutcome> {
    platform_data::export(&app, platform_id, Zeroizing::new(passphrase)).await
}

#[tauri::command]
pub async fn import_platform_data(
    app: AppHandle,
    platform_id: String,
    passphrase: String,
) -> Option<PlatformDataOutcome> {
    platform_data::import(&app, platform_id, Zeroizing::new(passphrase)).await
}

#[tauri::command]
pub fn check_for_updates(app: AppHandle) {
    on_the_hub(&app, |hub| hub.check_for_updates());
}

#[tauri::command]
pub fn download_update(app: AppHandle) {
    on_the_hub(&app, |hub| hub.download_update());
}

#[tauri::command]
pub fn restart_to_update(app: AppHandle) {
    on_the_hub(&app, |hub| hub.restart_to_update());
}

#[tauri::command]
pub fn set_update_automatically(app: AppHandle, automatically: bool) {
    on_the_hub(&app, move |hub| hub.set_update_automatically(automatically));
}

#[tauri::command]
pub fn set_resume_where_left_off(app: AppHandle, resumes: bool) {
    on_the_hub(&app, move |hub| hub.set_resume_where_left_off(resumes));
}

#[tauri::command]
pub fn set_sign_out_on_quit(app: AppHandle, platform_id: String, signs_out: bool) {
    on_the_hub(&app, move |hub| {
        hub.set_sign_out_on_quit(&platform_id, signs_out);
    });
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

#[tauri::command]
pub fn close_overlay(app: AppHandle) {
    on_the_hub(&app, |hub| hub.close_overlay());
}

#[tauri::command]
pub fn toggle_picture_in_picture(app: AppHandle) {
    on_the_hub(&app, |hub| hub.toggle_picture_in_picture());
}

#[tauri::command]
pub fn route_changed(app: AppHandle, route: String) {
    on_the_hub(&app, move |hub| hub.overlay_route_changed(route));
}
