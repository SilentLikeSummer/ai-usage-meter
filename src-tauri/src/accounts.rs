//! IPC for the three opt-in Antigravity profiles. The webview can name a
//! slot, never a directory, account identifier or executable.
use crate::{poller, AppState};
use ai_usage_core::providers::{agy_accounts, now_unix};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use tauri::{AppHandle, Manager, State, WebviewWindow};

type Accounts = Result<Vec<String>, &'static str>;

#[derive(Default)]
pub(crate) struct Profiles {
    pub(crate) root: OnceLock<PathBuf>,
    pub(crate) gate: Mutex<()>,
}

pub(crate) fn profile_ids() -> impl Iterator<Item = &'static str> {
    agy_accounts::IDS.into_iter()
}

fn profile_id(id: &str) -> Result<&'static str, &'static str> {
    profile_ids().find(|slot| *slot == id).ok_or("invalid_slot")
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

enum Action {
    Login,
    Disconnect,
}

async fn change(app: AppHandle, window: WebviewWindow, id: String, action: Action) -> Accounts {
    let id = profile_id(&id)?;
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        let root = root(&state, &window)?;
        // This is intentionally independent of the locks that the main
        // window needs for rendering. Never hold a cache lock over OAuth.
        let _gate = state.profiles.gate.try_lock().map_err(|_| "busy")?;
        match action {
            Action::Login => {
                if !state.services.enabled(id) {
                    return Err("unavailable");
                }
                agy_accounts::login(root, id)?;
            }
            Action::Disconnect => {
                agy_accounts::disconnect(root, id)?;
                // A future binding gets a clean, enabled slot.
                state.services.set(id, true)?;
            }
        }
        poller::forget_profile(&state, id);
        if matches!(action, Action::Login) {
            if let Some((version, Some(row))) =
                state.services.run(id, || agy_accounts::fetch(root, id))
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
pub(crate) async fn antigravity_login(
    app: AppHandle,
    window: WebviewWindow,
    id: String,
) -> Accounts {
    change(app, window, id, Action::Login).await
}

#[tauri::command]
pub(crate) async fn antigravity_disconnect(
    app: AppHandle,
    window: WebviewWindow,
    id: String,
) -> Accounts {
    change(app, window, id, Action::Disconnect).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_named_profiles_are_addressable() {
        for id in [
            "",
            "ag4",
            "codex",
            "antigravity",
            "../ag2",
            "ag1/tmp",
            "AG1",
        ] {
            assert_eq!(profile_id(id), Err("invalid_slot"));
        }
        for id in ["ag1", "ag2", "ag3"] {
            assert_eq!(profile_id(id), Ok(id));
        }
    }
}
