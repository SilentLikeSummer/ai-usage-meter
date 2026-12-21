//! The background poller: which service is due, how a failed poll folds into
//! the numbers already on screen, and the low-quota notifications a fetch can
//! raise. Nothing here touches a window except to redraw the tray icon.

use crate::lock::lock;
use crate::window::update_tray;
use crate::AppState;
use ai_usage_core::providers::agy_accounts;
use ai_usage_core::providers::{ServiceStatus, State as SvcState};
use ai_usage_core::{notify, providers};
use std::sync::atomic::Ordering;
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_notification::NotificationExt;

/// Minimum seconds between automatic fetches, per provider.
///
/// Independent profiles follow the regular five-minute Antigravity interval.
pub(crate) fn poll_interval_secs(id: &str) -> i64 {
    match id {
        "codex" => 60,
        _ => 300,
    }
}
/// Floor for manual refreshes, so hammering ⌘R can't get anyone limited.
const MANUAL_FLOOR_SECS: i64 = 20;

pub(crate) fn mock_mode() -> bool {
    std::env::var("AI_USAGE_METER_MOCK")
        .map(|v| v == "1")
        .unwrap_or(false)
}

pub(crate) fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

// ------------------------------------------------------------- fetching

pub(crate) fn fetch_due(state: &AppState, force: bool) -> Vec<ServiceStatus> {
    if mock_mode() {
        let mut cache = lock(&state.cache);
        *cache = providers::mock_status()
            .into_iter()
            .filter(|row| state.services.enabled(&row.id))
            .collect();
        return cache.clone();
    }

    let now = providers::now_unix();
    let due = due_providers(state, force, now);

    // Network calls happen outside the locks, in parallel.
    let fresh: Vec<_> = std::thread::scope(|s| {
        // A browser sign-in can take minutes. Never wait on it to poll
        // the original providers. Profile polling writes its own rows before
        // releasing the gate, so a disconnect cannot race a late result.
        if state.profiles.root.get().is_some_and(|root| root.exists())
            || lock(&state.cli).keys().any(|id| agy_accounts::valid_id(id))
        {
            s.spawn(|| poll_profiles(state, force, now));
        }
        let handles: Vec<_> = due
            .iter()
            .map(|id| s.spawn(move || state.services.run(id, || providers::fetch_one(id))))
            .collect();
        handles
            .into_iter()
            .filter_map(|h| h.join().ok().flatten())
            .collect()
    });

    for (generation, row) in fresh {
        if let Some(row) = row {
            store_reading(state, row, now, generation);
        }
    }
    rebuild_cache(state)
}

fn due_providers(state: &AppState, force: bool, now: i64) -> Vec<&'static str> {
    let cli = lock(&state.cli);
    let last = lock(&state.last_fetch);
    providers::IDS
        .into_iter()
        .filter(|id| {
            if !state.services.enabled(id) {
                return false;
            }
            let interval = if force {
                MANUAL_FLOOR_SECS
            } else {
                poll_interval_secs(id)
            };
            !cli.contains_key(*id) || now - last.get(*id).copied().unwrap_or(0) >= interval
        })
        .collect()
}

fn poll_profiles(state: &AppState, force: bool, now: i64) {
    let Some(root) = state.profiles.root.get() else {
        return;
    };
    let Ok(_guard) = state.profiles.gate.try_lock() else {
        return;
    };
    let profiles = agy_accounts::connected(root).unwrap_or_default();
    // Remove stale rows even if a profile disappeared outside the app.
    let removed: Vec<_> = lock(&state.cli)
        .keys()
        .filter(|id| agy_accounts::valid_id(id) && !profiles.contains(id))
        .cloned()
        .collect();
    for id in removed {
        forget_profile(state, &id);
    }
    let last = lock(&state.last_fetch);
    let due: Vec<_> = profiles
        .into_iter()
        .filter(|id| {
            let interval = if force {
                MANUAL_FLOOR_SECS
            } else {
                poll_interval_secs(id)
            };
            state.services.enabled(id) && last.get(id).is_none_or(|prev| now - prev >= interval)
        })
        .collect();
    drop(last);
    // Bound the simultaneous CLI processes, not the number of accounts.
    const PARALLEL_QUERIES: usize = 3;
    for batch in due.chunks(PARALLEL_QUERIES) {
        std::thread::scope(|s| {
            for id in batch {
                s.spawn(
                    move || match state.services.run(id, || agy_accounts::fetch(root, id)) {
                        Some((version, Some(row))) => store_reading(state, row, now, version),
                        Some((_, None)) => forget_profile(state, id),
                        None => {}
                    },
                );
            }
        });
    }
}

pub(crate) fn store_reading(state: &AppState, mut row: ServiceStatus, now: i64, version: u64) {
    let mut cli = lock(&state.cli);
    if state.services.generation(&row.id) != Some(version) {
        return;
    }
    // Keep the identity out of cached usage events, notifications and history.
    if row.id == "antigravity" || agy_accounts::valid_id(&row.id) {
        let mut names = lock(&state.profiles.identities);
        if let Some(email) = row.google_email.take() {
            names.insert(row.id.clone(), email);
        } else if row.state != SvcState::Unavailable {
            names.remove(&row.id);
        }
    }
    lock(&state.last_fetch).insert(row.id.clone(), now);
    let previous = cli.get(&row.id);
    let merged = fold_status(row, previous, now);
    cli.insert(merged.id.clone(), merged);
}

/// Unbinding a profile must also clear its old notification and display choices.
pub(crate) fn forget_profile(state: &AppState, id: &str) {
    lock(&state.cli).remove(id);
    lock(&state.last_fetch).remove(id);
    lock(&state.window_picks).remove(id);
    lock(&state.profiles.identities).remove(id);
    lock(&state.alerts).forget(id);
}

/// How long a failed poll may keep showing the numbers from before it.
const STALE_GRACE_SECS: i64 = 30 * 60;

/// Folds a fresh answer into the one already shown for that service.
///
/// One failed request shouldn't blank a row that was fine a minute ago: an
/// `Unavailable` answer keeps the last good numbers, clearly marked stale, with
/// the failure's reason as the note. A `Changed` answer is not a failure — the
/// service did answer, and what it said no longer fits what this app reads —
/// so it passes straight through. Held back as stale `Connected` it would keep
/// the rings and the dock showing numbers the service has already moved past,
/// for up to half an hour after the app knew.
pub(crate) fn fold_status(
    fresh: ServiceStatus,
    previous: Option<&ServiceStatus>,
    now: i64,
) -> ServiceStatus {
    match previous {
        Some(old)
            if fresh.state == SvcState::Unavailable
                && old.state == SvcState::Connected
                && now - old.fetched_at < STALE_GRACE_SECS =>
        {
            ServiceStatus {
                stale: true,
                note: fresh.note.clone(),
                ..old.clone()
            }
        }
        _ => fresh,
    }
}

/// Pick what a row shows when both a CLI login and an in-app web sign-in
/// can answer. They read the same usage pool, so any live answer will do.
pub(crate) fn pick(
    cli: Option<&ServiceStatus>,
    web: Option<&ServiceStatus>,
) -> Option<ServiceStatus> {
    let live = |s: &&ServiceStatus| s.state == SvcState::Connected && !s.stale;
    if let Some(c) = cli.filter(live) {
        return Some(c.clone());
    }
    if let Some(w) = web.filter(live) {
        return Some(w.clone());
    }
    if let Some(c) = cli.filter(|c| c.state == SvcState::Connected) {
        return Some(c.clone());
    }
    match (cli, web) {
        (Some(c), Some(w)) if c.state == SvcState::NotConnected => Some(w.clone()),
        (None, Some(w)) => Some(w.clone()),
        (Some(c), _) => Some(c.clone()),
        (None, None) => None,
    }
}

pub(crate) fn rebuild_cache(state: &AppState) -> Vec<ServiceStatus> {
    let cli = lock(&state.cli);
    let web = lock(&state.web);
    let mut profiles: Vec<_> = cli
        .keys()
        .map(String::as_str)
        .filter(|id| agy_accounts::valid_id(id))
        .collect();
    profiles.sort_unstable_by(|a, b| a.len().cmp(&b.len()).then_with(|| a.cmp(b)));
    let merged: Vec<ServiceStatus> = providers::IDS
        .into_iter()
        .chain(profiles)
        .filter(|id| state.services.enabled(id))
        .filter_map(|id| pick(cli.get(id), web.get(id)))
        .collect();
    let mut cache = lock(&state.cache);
    *cache = merged;
    cache.clone()
}

/// A web report or profile binding changed. Rebuild from the latest rows.
pub(crate) fn apply_web_results(app: &AppHandle) {
    let state: State<AppState> = app.state();
    let status = rebuild_cache(&state);
    update_tray(app, &status);
    crate::accounts::publish_identities(app);
    let _ = app.emit("usage", &status);
}

/// Fetch, then push the result to the tray and the popover.
pub(crate) fn refresh_and_broadcast(app: &AppHandle, force: bool) -> Vec<ServiceStatus> {
    use std::sync::atomic::AtomicBool;
    static IN_FLIGHT: AtomicBool = AtomicBool::new(false);
    let state: State<AppState> = app.state();
    // The timer and a manual refresh can arrive together: one fetch at a
    // time, the second caller gets what is on screen.
    if IN_FLIGHT.swap(true, Ordering::AcqRel) {
        return lock(&state.cache).clone();
    }
    struct Reset;
    impl Drop for Reset {
        fn drop(&mut self) {
            IN_FLIGHT.store(false, Ordering::Release);
        }
    }
    let _reset = Reset;
    let status = fetch_due(&state, force);
    update_tray(app, &status);
    crate::accounts::publish_identities(app);
    let _ = app.emit("usage", &status);
    low_quota_alerts(app, &status);
    status
}

/// One native notification when a quota runs low. Only live numbers count:
/// demo data, stale readings and services that aren't connected never notify.
pub(crate) fn low_quota_alerts(app: &AppHandle, status: &[ServiceStatus]) {
    if mock_mode() {
        return;
    }
    let state: State<AppState> = app.state();
    if !state.notify_enabled.load(Ordering::Relaxed) {
        return;
    }
    // Every window on its own, whichever one the row is showing: a 5-hour
    // window running dry deserves a word even while the weekly one is pinned.
    let readings: Vec<notify::Reading> = status
        .iter()
        .filter(|s| state.services.enabled(&s.id) && s.state == SvcState::Connected && !s.stale)
        .flat_map(|s| {
            s.windows.iter().map(move |w| notify::Reading {
                id: &s.id,
                label: s.label,
                window: w.kind,
                left: (100.0 - w.used_percent).clamp(0.0, 100.0),
                resets_at: w.resets_at,
            })
        })
        .collect();
    let due = {
        let lang = lock(&state.notify_lang).clone();
        lock(&state.alerts).due(providers::now_unix(), &readings, &lang)
    };
    for alert in due {
        let _ = app
            .notification()
            .builder()
            .title(alert.title)
            .body(alert.body)
            .show();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A status with just the fields these tests look at.
    fn status(state: SvcState, note: Option<&str>, fetched_at: i64) -> ServiceStatus {
        ServiceStatus {
            id: "claude".into(),
            google_email: None,
            label: "Claude",
            state,
            plan: None,
            windows: Vec::new(),
            note: note.map(str::to_string),
            fetched_at,
            stale: false,
            source: "api",
            limit_reached: false,
        }
    }

    #[test]
    fn disabled_services_are_excluded_before_io_and_late_results_are_ignored() {
        let dir = tempfile::tempdir().unwrap();
        let state = AppState {
            services: crate::services::Services::load(Some(dir.path())),
            ..Default::default()
        };
        let (old, pending) = state
            .services
            .run("claude", || status(SvcState::Connected, None, 1))
            .unwrap();
        state.services.set("claude", false).unwrap();
        state.services.set("copilot", false).unwrap();
        assert_eq!(
            due_providers(&state, false, 1000),
            ["codex", "grok", "antigravity"]
        );
        assert_eq!(
            due_providers(&state, true, 1000),
            ["codex", "grok", "antigravity"]
        );
        state.services.set("claude", true).unwrap();
        store_reading(&state, pending, 1000, old);
        assert!(rebuild_cache(&state).is_empty());
        for id in providers::IDS
            .into_iter()
            .chain(["ag1", "ag2", "ag3", "ag17"])
        {
            state.services.set(id, false).unwrap();
        }
        assert!(due_providers(&state, true, 1100).is_empty());
        assert!(fetch_due(&state, true).is_empty());
        assert!(rebuild_cache(&state).is_empty());
    }

    #[test]
    fn a_failed_poll_keeps_the_last_good_numbers_for_half_an_hour() {
        let good = status(SvcState::Connected, None, 1_000);
        let failed = status(SvcState::Unavailable, Some("claude.ai: timed out"), 1_300);
        let merged = fold_status(failed, Some(&good), 1_300);
        assert_eq!(merged.state, SvcState::Connected, "a hiccup is not news");
        assert!(merged.stale, "and it is marked stale");
        assert_eq!(merged.fetched_at, 1_000, "the readings are the old ones");
        assert_eq!(
            merged.note.as_deref(),
            Some("claude.ai: timed out"),
            "the row still says why it could not be checked"
        );

        // The grace window is 30 minutes: at its edge the failure is the news.
        let at_edge = 1_000 + STALE_GRACE_SECS;
        let failed = status(SvcState::Unavailable, None, at_edge);
        let merged = fold_status(failed, Some(&good), at_edge);
        assert_eq!(merged.state, SvcState::Unavailable);
        assert!(!merged.stale, "past the window nothing is held back");
        assert_eq!(merged.fetched_at, at_edge);
    }

    #[test]
    fn a_changed_api_shows_at_once_instead_of_a_stale_connected_row() {
        let good = status(SvcState::Connected, None, 1_000);
        let changed = status(SvcState::Changed, Some("API has probably changed."), 1_100);
        let merged = fold_status(changed, Some(&good), 1_100);
        assert_eq!(
            merged.state,
            SvcState::Changed,
            "the service answered that it moved: show that now"
        );
        assert!(!merged.stale, "a changed API is not a stale reading");
        assert_eq!(merged.fetched_at, 1_100);
        assert_eq!(merged.note.as_deref(), Some("API has probably changed."));

        // With nothing to fold into, and with a previous failure, it is the answer.
        assert_eq!(
            fold_status(status(SvcState::Changed, None, 5), None, 5).state,
            SvcState::Changed
        );
        let expired = status(SvcState::Expired, None, 100);
        assert_eq!(
            fold_status(status(SvcState::Changed, None, 200), Some(&expired), 200).state,
            SvcState::Changed
        );
    }

    #[test]
    fn verified_identity_is_only_in_the_main_windows_memory() {
        let state = AppState::default();
        let mut row = status(SvcState::Connected, None, 100);
        row.id = "ag25".into();
        let email = ["synthetic", "example.invalid"].join("@");
        row.google_email = Some(email.clone());
        store_reading(&state, row, 100, 0);
        assert!(lock(&state.profiles.identities).get("ag25") == Some(&email));
        let report = rebuild_cache(&state);
        assert!(report[0].google_email.is_none());
        assert!(!serde_json::to_string(&report).unwrap().contains(&email));
        forget_profile(&state, "ag25");
        assert!(lock(&state.profiles.identities).is_empty());
    }

    #[test]
    fn extra_profiles_keep_separate_snapshots_and_bindings() {
        let state = AppState::default();
        for id in ["ag23", "ag3", "ag1", "antigravity", "ag2", "codex", "ag4"] {
            let mut sample = status(SvcState::Connected, None, 100);
            sample.id = id.into();
            lock(&state.cli).insert(id.into(), sample);
            lock(&state.last_fetch).insert(id.into(), 100);
            lock(&state.window_picks).insert(id.into(), "ag_gemini_weekly".into());
        }
        let ids = || {
            rebuild_cache(&state)
                .iter()
                .map(|s| s.id.clone())
                .collect::<Vec<_>>()
        };
        assert_eq!(
            ids(),
            ["codex", "antigravity", "ag1", "ag2", "ag3", "ag4", "ag23"]
        );
        let mut offline = status(SvcState::Unavailable, None, 120);
        offline.id = "ag2".into();
        store_reading(&state, offline, 120, 0);
        let cached = rebuild_cache(&state);
        assert_eq!(
            cached
                .iter()
                .filter(|s| s.stale)
                .map(|s| s.id.clone())
                .collect::<Vec<_>>(),
            ["ag2"]
        );
        assert!(crate::window::tooltip(&cached, &Default::default()).contains("stale"));
        forget_profile(&state, "ag2");
        assert_eq!(ids(), ["codex", "antigravity", "ag1", "ag3", "ag4", "ag23"]);
        assert!(!lock(&state.last_fetch).contains_key("ag2"));
        assert!(lock(&state.last_fetch).contains_key("ag1"));
        assert!(!lock(&state.window_picks).contains_key("ag2"));
        assert!(lock(&state.window_picks).contains_key("ag3"));

        // A removed login must not leave a live-looking reading in the tray.
        let absent = std::env::temp_dir()
            .canonicalize()
            .unwrap()
            .join(format!("meter-missing-{}", std::process::id()));
        assert!(!absent.exists());
        state.profiles.root.set(absent).unwrap();
        poll_profiles(&state, false, 500);
        assert_eq!(ids(), ["codex", "antigravity"]);
    }
}
