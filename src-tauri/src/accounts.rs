//! IPC for opt-in Antigravity profiles. The webview can name a
//! local id for removal, never a filesystem path or executable.
use crate::{lock::lock, poller, AppState};
use ai_usage_core::providers::{agy_accounts, now_unix};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use tauri::{AppHandle, Emitter, Manager, State, WebviewWindow};

type Accounts = Result<Vec<String>, &'static str>;
type Identities = HashMap<String, String>;

#[derive(Default)]
pub(crate) struct Profiles {
    pub(crate) root: OnceLock<PathBuf>,
    pub(crate) gate: Mutex<()>,
    // Verified by the CLI, never part of the persisted quota history.
    pub(crate) identities: Mutex<Identities>,
}

fn root<'a>(state: &'a AppState, window: &WebviewWindow) -> Result<&'a Path, &'static str> {
    if !cfg!(target_os = "macos") {
        return Err("unsupported_platform");
    }
    if window.label() != "main" || poller::mock_mode() {
        return Err("unavailable");
    }
    state
        .profiles
        .root
        .get()
        .map(PathBuf::as_path)
        .ok_or("storage")
}

#[tauri::command]
pub(crate) fn antigravity_accounts(window: WebviewWindow, state: State<'_, AppState>) -> Accounts {
    agy_accounts::connected(root(&state, &window)?)
}

#[tauri::command]
pub(crate) fn antigravity_identities(
    window: WebviewWindow,
    state: State<'_, AppState>,
) -> Result<Identities, &'static str> {
    if window.label() != "main" {
        return Err("unavailable");
    }
    Ok(lock(&state.profiles.identities).clone())
}

pub(crate) fn publish_identities(app: &AppHandle) {
    // Do not broadcast addresses to the sign-in or provider webviews.
    let identities = lock(&app.state::<AppState>().profiles.identities).clone();
    let _ = app.emit_to("main", "antigravity-identities", identities);
}

async fn change(app: AppHandle, window: WebviewWindow, remove: Option<String>) -> Accounts {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        let root = root(&state, &window)?;
        let _gate = state.profiles.gate.try_lock().map_err(|_| "busy")?;
        if let Some(id) = remove {
            if !agy_accounts::valid_id(&id) {
                return Err("invalid_slot");
            }
            agy_accounts::disconnect(root, &id)?;
            poller::forget_profile(&state, &id);
            state.services.set(&id, true)?;
        } else {
            let id = agy_accounts::next_id(root)?;
            // An externally removed profile can leave a disabled preference.
            state.services.set(&id, true)?;
            agy_accounts::login(root, &id)?;
            poller::forget_profile(&state, &id);
            if let Some((version, Some(row))) =
                state.services.run(&id, || agy_accounts::fetch(root, &id))
            {
                poller::store_reading(&state, row, now_unix(), version);
            }
        }
        poller::apply_web_results(&app);
        agy_accounts::connected(root)
    })
    .await
    .map_err(|_| "unavailable")?
}

#[tauri::command]
pub(crate) async fn antigravity_add(app: AppHandle, window: WebviewWindow) -> Accounts {
    change(app, window, None).await
}

#[tauri::command]
pub(crate) async fn antigravity_disconnect(
    app: AppHandle,
    window: WebviewWindow,
    id: String,
) -> Accounts {
    change(app, window, Some(id)).await
}
