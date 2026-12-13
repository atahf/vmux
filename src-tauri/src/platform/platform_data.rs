use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use specta::Type;
use tauri::{AppHandle, Manager};
use tauri_plugin_dialog::DialogExt;
use tokio::sync::oneshot;
use zeroize::Zeroizing;

use crate::hub::runner::ask_the_hub;
use crate::pages::platform_pages::{self, SavedCookie};
use crate::platform::sealed_export::{
    self, COST_OF_NEW_EXPORTS, FILE_KIND, ImportProblem, NEWEST_FORMAT_THIS_VERSION_READS,
    SHORTEST_PASSPHRASE,
};
use crate::platform::{Platform, homes_on_the_same_site, is_web_address, site_host_of};
use crate::storage::profile::Profile;

const FILE_EXTENSION: &str = "vmux";

#[derive(Deserialize, Type, Clone, Debug, PartialEq, Eq)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum PlatformDataAction {
    Remove {
        platform_id: String,
    },
    Reset {
        platform_id: String,
    },
    Export {
        platform_id: String,
        passphrase: String,
    },
    Import {
        platform_id: String,
        passphrase: String,
    },
}

#[derive(Serialize, Type, Clone, Debug, PartialEq, Eq)]
#[serde(tag = "status", rename_all = "camelCase")]
pub enum PlatformDataOutcome {
    Done {
        #[serde(skip_serializing_if = "Option::is_none")]
        note: Option<String>,
    },
    Cancelled,
    Failed {
        reason: String,
    },
}

const DONE: PlatformDataOutcome = PlatformDataOutcome::Done { note: None };

fn failed(reason: String) -> PlatformDataOutcome {
    PlatformDataOutcome::Failed { reason }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ExportedData {
    kind: &'static str,
    format: u64,
    platform_id: String,
    home: String,
    exported_at: String,
    cookies: Vec<SavedCookie>,
    #[serde(skip_serializing_if = "Option::is_none")]
    last_url: Option<String>,
}

pub struct Imported {
    pub home: String,
    pub cookies: Vec<SavedCookie>,
    pub refused_while_reading: usize,
    pub last_url: Option<String>,
}

pub fn read_exported(text: &str) -> Result<Imported, ImportProblem> {
    let exported: Value = serde_json::from_str(text).map_err(|_| ImportProblem::NotAVmuxFile)?;
    if exported.get("kind").and_then(Value::as_str) != Some(FILE_KIND) {
        return Err(ImportProblem::NotAVmuxFile);
    }
    let is_from_a_newer_version = exported
        .get("format")
        .and_then(Value::as_u64)
        .is_none_or(|format| format > NEWEST_FORMAT_THIS_VERSION_READS);
    if is_from_a_newer_version {
        return Err(ImportProblem::FromANewerVersion);
    }
    let home = exported
        .get("home")
        .and_then(Value::as_str)
        .filter(|home| is_web_address(home))
        .ok_or(ImportProblem::NotAVmuxFile)?
        .to_string();
    let saved_cookies = exported
        .get("cookies")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let cookies: Vec<SavedCookie> = saved_cookies
        .iter()
        .filter_map(SavedCookie::from_saved)
        .collect();
    Ok(Imported {
        home,
        refused_while_reading: saved_cookies.len() - cookies.len(),
        cookies,
        last_url: exported
            .get("lastUrl")
            .and_then(Value::as_str)
            .filter(|url| is_web_address(url))
            .map(str::to_string),
    })
}

async fn platform_named(app: &AppHandle, id: String) -> Option<Platform> {
    ask_the_hub(app, move |hub| hub.find_platform(&id))
        .await
        .ok()
        .flatten()
}

async fn wipe(app: &AppHandle, platform: &Platform) -> Result<(), String> {
    let id = platform.id.clone();
    ask_the_hub(app, move |hub| hub.close_page_of(&id)).await?;
    platform_pages::wipe(app, &app.state::<Profile>(), &platform.id).await?;
    let id = platform.id.clone();
    ask_the_hub(app, move |hub| hub.remember_last_page(&id, None)).await
}

pub async fn run(app: &AppHandle, action: PlatformDataAction) -> Option<PlatformDataOutcome> {
    match action {
        PlatformDataAction::Remove { platform_id } => remove(app, platform_id).await,
        PlatformDataAction::Reset { platform_id } => reset(app, platform_id).await,
        PlatformDataAction::Export {
            platform_id,
            passphrase,
        } => export(app, platform_id, Zeroizing::new(passphrase)).await,
        PlatformDataAction::Import {
            platform_id,
            passphrase,
        } => import(app, platform_id, Zeroizing::new(passphrase)).await,
    }
}

pub async fn remove(app: &AppHandle, id: String) -> Option<PlatformDataOutcome> {
    let platform = platform_named(app, id).await?;
    if let Err(error) = wipe(app, &platform).await {
        return Some(failed(format!(
            "{} could not be removed ({error}).",
            platform.name
        )));
    }
    let id = platform.id.clone();
    let _ = ask_the_hub(app, move |hub| hub.forget_platform(&id)).await;
    Some(DONE)
}

pub async fn reset(app: &AppHandle, id: String) -> Option<PlatformDataOutcome> {
    let platform = platform_named(app, id).await?;
    Some(match wipe(app, &platform).await {
        Ok(()) => DONE,
        Err(error) => failed(format!(
            "{} data could not be reset ({error}).",
            platform.name
        )),
    })
}

async fn path_the_user_picks(
    app: &AppHandle,
    title: String,
    file_name: Option<String>,
) -> Option<PathBuf> {
    let (picked, chosen) = oneshot::channel();
    let mut dialog = app
        .dialog()
        .file()
        .set_title(title)
        .add_filter("vmux data", &[FILE_EXTENSION]);
    if let Ok(documents) = app.path().document_dir() {
        dialog = dialog.set_directory(documents);
    }
    match file_name {
        Some(file_name) => dialog.set_file_name(file_name).save_file(move |path| {
            let _ = picked.send(path);
        }),
        None => dialog.pick_file(move |path| {
            let _ = picked.send(path);
        }),
    }
    chosen.await.ok().flatten()?.into_path().ok()
}

fn exported_at() -> String {
    time::OffsetDateTime::now_utc()
        .format(&time::format_description::well_known::Rfc3339)
        .unwrap_or_default()
}

async fn off_the_hub<T: Send + 'static>(
    work: impl FnOnce() -> T + Send + 'static,
) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(work)
        .await
        .map_err(|error| error.to_string())
}

pub async fn export(
    app: &AppHandle,
    id: String,
    passphrase: Zeroizing<String>,
) -> Option<PlatformDataOutcome> {
    let platform = platform_named(app, id).await?;
    if passphrase.chars().count() < SHORTEST_PASSPHRASE {
        return Some(failed(format!(
            "The passphrase needs at least {SHORTEST_PASSPHRASE} characters."
        )));
    }
    let title = format!("Export {} data", platform.name);
    let file_name = format!("vmux-{}-data.{FILE_EXTENSION}", platform.id);
    let Some(file) = path_the_user_picks(app, title, Some(file_name)).await else {
        return Some(PlatformDataOutcome::Cancelled);
    };
    let written = async {
        let cookies = platform_pages::cookies(app, &app.state::<Profile>(), &platform.id).await?;
        let id = platform.id.clone();
        let last_url = ask_the_hub(app, move |hub| hub.last_page_of(&id)).await?;
        let exported = ExportedData {
            kind: FILE_KIND,
            format: NEWEST_FORMAT_THIS_VERSION_READS,
            platform_id: platform.id.clone(),
            home: platform.home.clone(),
            exported_at: exported_at(),
            cookies,
            last_url,
        };
        let payload =
            Zeroizing::new(serde_json::to_string(&exported).map_err(|error| error.to_string())?);
        let platform_id = platform.id.clone();
        let text = off_the_hub(move || {
            sealed_export::seal_with_passphrase(
                payload.as_bytes(),
                &platform_id,
                &passphrase,
                COST_OF_NEW_EXPORTS,
            )
        })
        .await??;
        std::fs::write(&file, text).map_err(|error| error.to_string())
    };
    Some(match written.await {
        Ok(()) => DONE,
        Err(error) => failed(format!("The file could not be written ({error}).")),
    })
}

fn reason_for(problem: ImportProblem) -> String {
    match problem {
        ImportProblem::NotAVmuxFile => "That file is not a vmux data file.".into(),
        ImportProblem::FromANewerVersion => {
            "That file was made by a newer vmux. Update first.".into()
        }
        ImportProblem::WrongPassphrase => "That passphrase doesn't open this file.".into(),
    }
}

fn problem_restoring_into(platform: &Platform, imported: &Imported) -> Option<String> {
    if homes_on_the_same_site(&platform.home, &imported.home) {
        return None;
    }
    let site = site_host_of(&imported.home).unwrap_or_else(|| imported.home.clone());
    Some(format!(
        "That file holds a sign-in to {site}, so it can't be imported into {}.",
        platform.name
    ))
}

fn read_sealed_export(text: &str, passphrase: &str) -> Result<Imported, ImportProblem> {
    let payload = sealed_export::open_with_passphrase(text, passphrase)?;
    read_exported(&payload)
}

pub async fn import(
    app: &AppHandle,
    id: String,
    passphrase: Zeroizing<String>,
) -> Option<PlatformDataOutcome> {
    let platform = platform_named(app, id).await?;
    let title = format!("Import {} data", platform.name);
    let Some(file) = path_the_user_picks(app, title, None).await else {
        return Some(PlatformDataOutcome::Cancelled);
    };
    let text = std::fs::read_to_string(&file).unwrap_or_default();
    let imported = match off_the_hub(move || read_sealed_export(&text, &passphrase)).await {
        Ok(Ok(imported)) => imported,
        Ok(Err(problem)) => return Some(failed(reason_for(problem))),
        Err(error) => return Some(failed(format!("The file could not be read ({error})."))),
    };
    if let Some(problem) = problem_restoring_into(&platform, &imported) {
        return Some(failed(problem));
    }
    let last_url = imported
        .last_url
        .filter(|url| homes_on_the_same_site(&platform.home, url));
    let restored = async {
        wipe(app, &platform).await?;
        let refused_by_setting = platform_pages::set_cookies(
            app,
            &app.state::<Profile>(),
            &platform.id,
            imported.cookies,
        )
        .await?;
        if let Some(url) = last_url {
            let id = platform.id.clone();
            ask_the_hub(app, move |hub| hub.remember_last_page(&id, Some(&url))).await?;
        }
        Ok::<_, String>(imported.refused_while_reading + refused_by_setting)
    };
    Some(match restored.await {
        Ok(0) => DONE,
        Ok(refused) => PlatformDataOutcome::Done {
            note: Some(format!("Imported, but {refused} cookies were refused.")),
        },
        Err(error) => failed(format!(
            "{} data could not be imported ({error}).",
            platform.name
        )),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_back_an_exported_file() {
        let text = r#"{
            "kind": "vmux platform data",
            "format": 1,
            "platformId": "netflix",
            "home": "https://www.netflix.com/",
            "cookies": [{ "name": "session", "value": "abc" }, { "name": "broken" }],
            "lastUrl": "https://www.netflix.com/watch/1"
        }"#;
        let Ok(imported) = read_exported(text) else {
            panic!("a vmux data file");
        };
        assert_eq!(imported.cookies.len(), 1);
        assert_eq!(imported.refused_while_reading, 1);
        assert_eq!(
            imported.last_url.as_deref(),
            Some("https://www.netflix.com/watch/1")
        );
    }

    #[test]
    fn refuses_other_files_and_files_from_a_newer_vmux() {
        assert!(matches!(
            read_exported("not json"),
            Err(ImportProblem::NotAVmuxFile)
        ));
        assert!(matches!(
            read_exported(r#"{"kind":"other"}"#),
            Err(ImportProblem::NotAVmuxFile)
        ));
        assert!(matches!(
            read_exported(r#"{"kind":"vmux platform data","format":2}"#),
            Err(ImportProblem::FromANewerVersion)
        ));
    }

    #[test]
    fn refuses_a_file_that_names_no_site() {
        assert!(matches!(
            read_exported(r#"{"kind":"vmux platform data","format":1,"cookies":[]}"#),
            Err(ImportProblem::NotAVmuxFile)
        ));
        assert!(matches!(
            read_exported(r#"{"kind":"vmux platform data","format":1,"home":"file:///etc"}"#),
            Err(ImportProblem::NotAVmuxFile)
        ));
    }

    fn platform_at(home: &str) -> Platform {
        Platform {
            id: "netflix".into(),
            name: "Netflix".into(),
            home: home.into(),
        }
    }

    fn imported_from(home: &str) -> Imported {
        Imported {
            home: home.into(),
            cookies: Vec::new(),
            refused_while_reading: 0,
            last_url: None,
        }
    }

    #[test]
    fn restores_a_sign_in_only_into_a_platform_on_its_site() {
        let netflix = platform_at("https://www.netflix.com/");
        assert_eq!(
            problem_restoring_into(&netflix, &imported_from("https://netflix.com/")),
            None
        );
        assert_eq!(
            problem_restoring_into(&netflix, &imported_from("https://www.hulu.com/")),
            Some(
                "That file holds a sign-in to hulu.com, so it can't be imported into Netflix."
                    .into()
            )
        );
    }

    #[test]
    fn ignores_a_last_page_that_is_not_a_web_address() {
        let text = r#"{"kind":"vmux platform data","format":1,"home":"https://www.netflix.com/","lastUrl":"javascript:alert(1)"}"#;
        let Ok(imported) = read_exported(text) else {
            panic!("a vmux data file");
        };
        assert_eq!(imported.last_url, None);
    }

    #[test]
    fn reads_back_an_export_sealed_with_its_passphrase() {
        let payload = r#"{"kind":"vmux platform data","format":1,"home":"https://www.netflix.com/","cookies":[{"name":"session","value":"abc"}],"lastUrl":"https://www.netflix.com/watch/1"}"#;
        let cheap_for_tests = sealed_export::Argon2idCost {
            memory_kib: 8,
            iterations: 1,
            parallelism: 1,
        };
        let text = sealed_export::seal_with_passphrase(
            payload.as_bytes(),
            "netflix",
            "correct horse",
            cheap_for_tests,
        )
        .unwrap();
        let Ok(imported) = read_sealed_export(&text, "correct horse") else {
            panic!("a sealed vmux data file");
        };
        assert_eq!(imported.cookies.len(), 1);
        assert_eq!(
            imported.last_url.as_deref(),
            Some("https://www.netflix.com/watch/1")
        );
        assert!(matches!(
            read_sealed_export(&text, "wrong horse"),
            Err(ImportProblem::WrongPassphrase)
        ));
        assert!(matches!(
            read_sealed_export(payload, "correct horse"),
            Err(ImportProblem::NotAVmuxFile)
        ));
    }

    #[test]
    fn says_so_when_the_passphrase_does_not_open_the_file() {
        assert_eq!(
            reason_for(ImportProblem::WrongPassphrase),
            "That passphrase doesn't open this file."
        );
    }

    #[test]
    fn sends_outcomes_the_renderer_reads() {
        assert_eq!(
            serde_json::to_value(DONE).unwrap(),
            serde_json::json!({ "status": "done" })
        );
        assert_eq!(
            serde_json::to_value(failed("no".into())).unwrap(),
            serde_json::json!({ "status": "failed", "reason": "no" })
        );
    }
}
