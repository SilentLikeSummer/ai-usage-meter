//! The native scheduler must know the selection before the first webview
//! loads. Only public service ids are persisted here, never login data.
use crate::{lock::lock, poller, web, AppState};
use ai_usage_core::providers::{self, agy_accounts};
use std::{
    collections::{BTreeSet, HashMap},
    fs,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};
use tauri::{AppHandle, Manager, State, WebviewWindow};

const FILE: &str = "disabled-services.json";
const STORAGE: &str = "storage";
type Selection = Result<Vec<String>, &'static str>;

fn valid(id: &str) -> bool {
    providers::IDS.contains(&id) || agy_accounts::valid_id(id)
}

#[derive(Default)]
struct Choices {
    disabled: BTreeSet<String>,
    versions: HashMap<String, u64>,
    unreadable: bool,
}

pub(crate) struct Services {
    path: Option<PathBuf>,
    choices: Mutex<Choices>,
    changes: Mutex<()>,
    // Wait for an already issued native request only on the affected
    // service. No preferences lock is held while a provider makes a call.
    active: Mutex<HashMap<String, Arc<Mutex<()>>>>,
}

impl Default for Services {
    fn default() -> Self {
        Self {
            path: None,
            choices: Mutex::default(),
            changes: Mutex::default(),
            active: Mutex::default(),
        }
    }
}

impl Services {
    pub(crate) fn load(directory: Option<&Path>) -> Self {
        let path = directory.map(|dir| dir.join(FILE));
        let mut choices = Choices::default();
        let saved = path.as_ref().and_then(|p| match fs::read(p) {
            Ok(bytes) => serde_json::from_slice::<BTreeSet<String>>(&bytes).ok(),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Some(BTreeSet::new()),
            Err(_) => None,
        });
        match saved {
            Some(values) => choices.disabled = values,
            None => choices.unreadable = true,
        }
        Self {
            path,
            choices: Mutex::new(choices),
            ..Self::default()
        }
    }

    pub(crate) fn generation(&self, id: &str) -> Option<u64> {
        let choices = lock(&self.choices);
        if choices.unreadable || choices.disabled.contains(id) || !valid(id) {
            return None;
        }
        Some(choices.versions.get(id).copied().unwrap_or(0))
    }

    pub(crate) fn enabled(&self, id: &str) -> bool {
        self.generation(id).is_some()
    }

    fn disabled(&self) -> Selection {
        let c = lock(&self.choices);
        if c.unreadable {
            return Err(STORAGE);
        }
        Ok(c.disabled.iter().cloned().collect())
    }

    fn request_lock(&self, id: &str) -> Arc<Mutex<()>> {
        lock(&self.active).entry(id.to_owned()).or_default().clone()
    }

    pub(crate) fn run<T>(&self, id: &str, read: impl FnOnce() -> T) -> Option<(u64, T)> {
        let generation = self.generation(id)?;
        let active = self.request_lock(id);
        let _active = lock(&active);
        if self.generation(id) != Some(generation) {
            return None;
        }
        Some((generation, read()))
    }

    pub(crate) fn set(&self, id: &str, enabled: bool) -> Result<bool, &'static str> {
        if !valid(id) {
            return Err("invalid_service");
        }
        let path = self.path.as_deref().ok_or(STORAGE)?;
        let mut c = lock(&self.choices);
        if c.unreadable {
            return Err(STORAGE);
        }
        let mut next = c.disabled.clone();
        let changed = if enabled {
            next.remove(id)
        } else {
            next.insert(id.to_owned())
        };
        if !changed {
            return Ok(false);
        }
        let dir = path.parent().ok_or(STORAGE)?;
        fs::create_dir_all(dir).map_err(|_| STORAGE)?;
        let mut tmp = tempfile::NamedTempFile::new_in(dir).map_err(|_| STORAGE)?;
        serde_json::to_writer(&mut tmp, &next).map_err(|_| STORAGE)?;
        tmp.as_file().sync_all().map_err(|_| STORAGE)?;
        tmp.persist(path).map_err(|_| STORAGE)?;
        c.disabled = next;
        *c.versions.entry(id.to_owned()).or_default() += 1;
        Ok(true)
    }
}

#[tauri::command]
pub(crate) fn disabled_services(window: WebviewWindow, state: State<'_, AppState>) -> Selection {
    if window.label() != "main" {
        return Err("unavailable");
    }
    state.services.disabled()
}

#[tauri::command]
pub(crate) async fn set_service_enabled(
    app: AppHandle,
    window: WebviewWindow,
    id: String,
    enabled: bool,
) -> Selection {
    if window.label() != "main" {
        return Err("unavailable");
    }
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        let id = id.as_str();
        if !providers::IDS.contains(&id) {
            let root = state.profiles.root.get().ok_or("storage")?;
            if !agy_accounts::valid_id(id)
                || !agy_accounts::connected(root)?.iter().any(|s| s == id)
            {
                return Err("invalid_service");
            }
        }
        let services = &state.services;
        let _change = lock(&services.changes);
        if services.set(id, enabled)? {
            if !enabled {
                web::pause(&app, id);
                drop(lock(&services.request_lock(id)));
            }
            lock(&state.cli).remove(id);
            lock(&state.web).remove(id);
            lock(&state.last_fetch).remove(id);
            lock(&state.alerts).forget(id);
            poller::apply_web_results(&app);
            if enabled {
                let handle = app.clone();
                std::thread::spawn(move || {
                    if !poller::mock_mode() {
                        web::poll_due(&handle, false);
                    }
                    poller::refresh_and_broadcast(&handle, false);
                });
            }
        }
        services.disabled()
    })
    .await
    .map_err(|_| "unavailable")?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saved_choices_gate_the_first_poll_and_can_be_reversed() {
        let home = tempfile::tempdir().unwrap();
        let first = Services::load(Some(home.path()));
        assert!(first.enabled("claude"));
        for id in ["claude", "copilot", "ag2"] {
            first.set(id, false).unwrap();
        }
        let next = Services::load(Some(home.path()));
        for id in ["claude", "copilot", "ag2"] {
            assert!(!next.enabled(id));
            assert!(next.run(id, || panic!("disabled provider ran")).is_none());
        }
        assert!(next.enabled("ag1") && next.enabled("antigravity"));
        assert!(next.set("unknown", true).is_err());
        next.set("ag2", true).unwrap();
        assert!(Services::load(Some(home.path())).enabled("ag2"));
    }

    #[test]
    fn corrupt_storage_does_not_resume_access() {
        let home = tempfile::tempdir().unwrap();
        fs::write(home.path().join(FILE), "{").unwrap();
        let services = Services::load(Some(home.path()));
        assert!(services.disabled().is_err());
        assert!(!services.enabled("codex"));
        assert!(services.set("codex", true).is_err());
        assert!(!Services::load(None).enabled("copilot"));
    }
}
