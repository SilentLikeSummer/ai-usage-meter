//! Google Antigravity: the sign-in Antigravity keeps on this machine, the
//! Cloud Code quota summary it reads itself, and its parse — with Gemini CLI
//! as the fallback source when Antigravity isn't installed or signed in.
//!
//! Antigravity's own Model Quota screen shows two pools — Gemini models, and
//! Claude / GPT models — each with a 5-hour and a weekly allowance, as a
//! remaining fraction (1 = untouched). We read the same numbers.
//!
//! First choice: the official `agy usage --json` (Antigravity CLI 1.5.22+,
//! 2026-12-02). It checks the account quota without starting a conversation
//! or spending any, and prints `command.data.groups[].buckets[]` with an
//! exact `remaining_fraction` and `reset_time` per bucket. It uses the sign-in
//! the CLI shares with the Antigravity app; this app never sees a token.
//!
//! Fallback, when `agy` is missing, older than 1.5.22, signed out or answers
//! something unreadable — the reverse-engineered route:
//!
//! 1. The access token from Antigravity's VS Code-style state database
//!    (`…/Antigravity/User/globalStorage/state.vscdb`, table `ItemTable`),
//!    opened read-only. Nothing is ever written back to it, and the refresh
//!    token stored beside the access token is never used: redeeming it would
//!    need Antigravity's own OAuth client, which is not ours to ship. An
//!    expired token therefore reads as "open Antigravity once".
//! 2. `POST v1internal:loadCodeAssist` for the Cloud project and the tier.
//! 3. `POST v1internal:retrieveUserQuotaSummary` for the four pool windows,
//!    falling back to `v1internal:fetchAvailableModels` (per-model quota).
//!
//! These are internal endpoints, reverse-engineered by other open-source
//! usage meters (usagebar, CodexBar); they can change without notice. A
//! bucket without a remaining fraction is unknown and left out — never shown
//! as full or as empty.
//!
//! Not done: probing Antigravity's local `language_server` over Connect RPC.
//! It needs process discovery and a per-launch CSRF token from the process
//! arguments; the remote summary above carries the same pools.

use super::grpc::{base64_decode, read_varint};
use super::*;
use std::sync::atomic::{AtomicU8, Ordering};

pub(super) const ANTIGRAVITY_LABEL: &str = "Antigravity";

/// Hosts the quota summary is asked on, in order.
const SUMMARY_BASES: [&str; 2] = [
    "https://daily-cloudcode-pa.googleapis.com/v1internal",
    "https://cloudcode-pa.googleapis.com/v1internal",
];

/// The `ItemTable` keys that can hold Antigravity's Google sign-in.
const AUTH_STATUS_KEY: &str = "antigravityAuthStatus";
const PROTO_TOKEN_KEYS: [&str; 2] = [
    "jetskiStateSync.agentManagerInitState",
    "antigravityUnifiedStateSync.oauthToken",
];

/// A token this close to its expiry is treated as expired.
const EXPIRY_MARGIN_SECS: i64 = 60;

// ------------------------------------------------------------ data source
//
// Settings → Antigravity data source: Auto (Antigravity first, Gemini CLI
// when Antigravity isn't installed or signed in), Antigravity only, or Gemini
// CLI only. The UI hands the choice down with `set_antigravity_source`.

static SOURCE: AtomicU8 = AtomicU8::new(0);

/// "auto" (default), "antigravity" or "gemini_cli". Anything else is "auto".
pub fn set_antigravity_source(source: &str) {
    let v = match source {
        "antigravity" => 1,
        "gemini_cli" => 2,
        _ => 0,
    };
    SOURCE.store(v, Ordering::Relaxed);
}

pub fn antigravity_source() -> &'static str {
    match SOURCE.load(Ordering::Relaxed) {
        1 => "antigravity",
        2 => "gemini_cli",
        _ => "auto",
    }
}

pub fn fetch_antigravity() -> ServiceStatus {
    match antigravity_source() {
        "antigravity" => fetch_from_app(),
        "gemini_cli" => fetch_from_gemini_cli(),
        _ => {
            let app = fetch_from_app();
            if app.state != State::NotConnected {
                // Signed in to Antigravity: its answer is the row, good or bad.
                return app;
            }
            // Antigravity isn't installed / signed in: Gemini CLI, if it is.
            let cli = fetch_from_gemini_cli();
            if cli.state == State::NotConnected {
                app
            } else {
                cli
            }
        }
    }
}

/// The Gemini CLI fallback, as the Antigravity row.
fn fetch_from_gemini_cli() -> ServiceStatus {
    let mut st = super::gemini::fetch_gemini();
    st.id = "antigravity".into();
    st.label = ANTIGRAVITY_LABEL;
    st.source = "gemini_cli";
    st
}

// ------------------------------------------------------------ credentials

fn state_db_candidates() -> Vec<PathBuf> {
    let mut out = Vec::new();
    if let Some(p) = env_nonempty("ANTIGRAVITY_STATE_DB") {
        out.push(PathBuf::from(p));
    }
    let tail = ["Antigravity", "User", "globalStorage", "state.vscdb"];
    let join = |base: PathBuf| tail.iter().fold(base, |p, t| p.join(t));
    if let Some(home) = home_dir() {
        out.push(join(home.join("Library").join("Application Support")));
        out.push(join(
            env_nonempty("XDG_CONFIG_HOME")
                .map(PathBuf::from)
                .unwrap_or_else(|| home.join(".config")),
        ));
        out.push(join(home.join("AppData").join("Roaming")));
    }
    if let Some(appdata) = env_nonempty("APPDATA") {
        out.push(join(PathBuf::from(appdata)));
    }
    out
}

/// The rows we need from `ItemTable`, read without writing anything. A
/// database Antigravity holds open can refuse even a reader; then a private
/// copy (with its WAL) is read and deleted straight after.
fn read_state_items(path: &std::path::Path) -> Option<Vec<(String, String)>> {
    match query_items(path) {
        Ok(rows) => Some(rows),
        Err(_) => {
            let dir = std::env::temp_dir().join(format!(
                "ai-usage-meter-ag-{}-{}",
                std::process::id(),
                now_ms()
            ));
            fs::create_dir_all(&dir).ok()?;
            let copy = dir.join("state.vscdb");
            let result = (|| {
                fs::copy(path, &copy).ok()?;
                let wal = path.with_extension("vscdb-wal");
                if wal.exists() {
                    let _ = fs::copy(&wal, dir.join("state.vscdb-wal"));
                }
                query_items(&copy).ok()
            })();
            let _ = fs::remove_dir_all(&dir);
            result
        }
    }
}

fn query_items(path: &std::path::Path) -> rusqlite::Result<Vec<(String, String)>> {
    use rusqlite::{types::ValueRef, Connection, OpenFlags};
    let conn = Connection::open_with_flags(
        path,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )?;
    conn.busy_timeout(Duration::from_millis(500))?;
    let mut stmt = conn.prepare("SELECT key, value FROM ItemTable WHERE key IN (?1, ?2, ?3)")?;
    let rows = stmt.query_map(
        [AUTH_STATUS_KEY, PROTO_TOKEN_KEYS[0], PROTO_TOKEN_KEYS[1]],
        |row| {
            let key: String = row.get(0)?;
            let value = match row.get_ref(1)? {
                ValueRef::Text(t) | ValueRef::Blob(t) => String::from_utf8_lossy(t).into_owned(),
                _ => String::new(),
            };
            Ok((key, value))
        },
    )?;
    rows.collect()
}

/// What Antigravity's state database says about its Google sign-in.
#[derive(Debug, Default, PartialEq)]
struct AgCreds {
    /// Access tokens still in date (or of unknown expiry), best first.
    tokens: Vec<String>,
    /// Whether a token was found that has already expired.
    expired: bool,
}

/// One OAuth token found in a protobuf blob.
#[derive(Debug, PartialEq)]
struct ProtoToken {
    access_token: String,
    expiry: Option<i64>,
}

fn creds_from_items(items: &[(String, String)], now: i64) -> AgCreds {
    let mut creds = AgCreds::default();
    let push = |t: String, creds: &mut AgCreds| {
        if !creds.tokens.contains(&t) {
            creds.tokens.push(t);
        }
    };
    // Protobuf tokens carry an expiry, so they go first.
    for key in PROTO_TOKEN_KEYS {
        let Some((_, value)) = items.iter().find(|(k, _)| k == key) else {
            continue;
        };
        let mut found = Vec::new();
        proto_tokens_in_text(value, 0, &mut found);
        for t in found {
            match t.expiry {
                Some(at) if at - now <= EXPIRY_MARGIN_SECS => creds.expired = true,
                _ => push(t.access_token, &mut creds),
            }
        }
    }
    // `antigravityAuthStatus.apiKey` is the same kind of Google access token,
    // without an expiry beside it: last resort.
    if let Some((_, value)) = items.iter().find(|(k, _)| k == AUTH_STATUS_KEY) {
        if let Ok(v) = serde_json::from_str::<serde_json::Value>(value) {
            if let Some(t) = find_string(&v, &["apiKey", "api_key", "accessToken", "access_token"])
            {
                push(t.to_string(), &mut creds);
            }
        }
    }
    creds
}

/// A stored value is base64 text of a protobuf message, whose fields can be
/// further base64 text: look through both for an `OAuthTokenInfo`.
fn proto_tokens_in_text(text: &str, depth: u32, out: &mut Vec<ProtoToken>) {
    let t = text.trim().trim_matches('"');
    if t.len() < 16 || depth > 4 {
        return;
    }
    if let Some(bytes) = base64_decode(t) {
        proto_tokens_in(&bytes, depth + 1, out);
    }
}

/// One protobuf field: a varint, or a length-delimited byte string.
enum Field<'a> {
    Varint(u64),
    Bytes(&'a [u8]),
    Other,
}

/// The fields of one well-formed protobuf message, or `None`.
fn proto_fields(b: &[u8]) -> Option<Vec<(u64, Field<'_>)>> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < b.len() {
        let key = read_varint(b, &mut i)?;
        let (field, wire) = (key >> 3, key & 7);
        if field == 0 {
            return None;
        }
        let value = match wire {
            0 => Field::Varint(read_varint(b, &mut i)?),
            1 => {
                i = i.checked_add(8).filter(|e| *e <= b.len())?;
                Field::Other
            }
            2 => {
                let len = read_varint(b, &mut i)? as usize;
                let end = i.checked_add(len).filter(|e| *e <= b.len())?;
                let v = &b[i..end];
                i = end;
                Field::Bytes(v)
            }
            5 => {
                i = i.checked_add(4).filter(|e| *e <= b.len())?;
                Field::Other
            }
            _ => return None,
        };
        out.push((field, value));
    }
    Some(out)
}

/// `OAuthTokenInfo { access_token = 1; token_type = 2; refresh_token = 3;
/// Timestamp expiry = 4 { seconds = 1 } }`, wherever it is nested.
fn proto_tokens_in(b: &[u8], depth: u32, out: &mut Vec<ProtoToken>) {
    if depth > 8 {
        return;
    }
    let Some(fields) = proto_fields(b) else {
        return;
    };
    let access = fields.iter().find_map(|(f, v)| match (f, v) {
        (1, Field::Bytes(s)) => std::str::from_utf8(s)
            .ok()
            .filter(|s| s.starts_with("ya29."))
            .map(str::to_string),
        _ => None,
    });
    if let Some(access_token) = access {
        let expiry = fields.iter().find_map(|(f, v)| match (f, v) {
            (4, Field::Bytes(ts)) => proto_fields(ts)?.iter().find_map(|(f, v)| match (f, v) {
                (1, Field::Varint(s)) => Some(*s as i64),
                _ => None,
            }),
            _ => None,
        });
        out.push(ProtoToken {
            access_token,
            expiry,
        });
        return;
    }
    for (_, v) in &fields {
        let Field::Bytes(sub) = v else { continue };
        let before = out.len();
        proto_tokens_in(sub, depth + 1, out);
        if out.len() == before {
            // Sync state nests messages as base64 strings, too.
            if let Ok(text) = std::str::from_utf8(sub) {
                if text.len() >= 16
                    && text
                        .bytes()
                        .all(|c| c.is_ascii_alphanumeric() || b"+/=_-\r\n".contains(&c))
                {
                    proto_tokens_in_text(text, depth + 1, out);
                }
            }
        }
    }
}

/// `None`: Antigravity isn't installed, or holds no Google sign-in.
fn load_creds(now: i64) -> Option<AgCreds> {
    for path in state_db_candidates() {
        if !path.is_file() {
            continue;
        }
        let Some(items) = read_state_items(&path) else {
            continue;
        };
        let creds = creds_from_items(&items, now);
        if !creds.tokens.is_empty() || creds.expired {
            return Some(creds);
        }
    }
    None
}

// ---------------------------------------------------------------- fetch

const NOT_SIGNED_IN: &str = "Open Antigravity and sign in with your Google account.";
const SIGN_IN_AGAIN: &str = "Antigravity sign-in expired — open Antigravity once to refresh it.";

fn fetch_from_app() -> ServiceStatus {
    let base = ServiceStatus::new("antigravity", ANTIGRAVITY_LABEL, State::NotConnected);
    // The official CLI first; the internal endpoints below only when it
    // can't answer.
    if let Some(st) = fetch_from_agy(base.clone()) {
        return st;
    }
    let Some(creds) = load_creds(now_unix()) else {
        return base.with_note(NOT_SIGNED_IN);
    };
    for token in &creds.tokens {
        match fetch_with_token(base.clone(), token) {
            Err(()) => continue, // 401/403: try the next stored token
            Ok(st) => return st,
        }
    }
    ServiceStatus {
        state: State::Expired,
        ..base
    }
    .with_note(SIGN_IN_AGAIN)
}

/// `Err(())` when Google refused the token itself.
fn fetch_with_token(base: ServiceStatus, token: &str) -> Result<ServiceStatus, ()> {
    let headers = [("Authorization", format!("Bearer {token}"))];
    let assist = http_post_json(
        &format!("{}:loadCodeAssist", super::gemini::GEMINI_API),
        &headers,
        &serde_json::json!({"metadata": {"ideType": "ANTIGRAVITY"}}),
    );
    let (project, plan) = match assist {
        Ok(v) => super::gemini::parse_gemini_assist(&v),
        Err(HttpError::Auth(_)) => return Err(()),
        Err(e) => {
            return Ok(ServiceStatus {
                state: State::Unavailable,
                ..base
            }
            .with_note(format!("Couldn't reach Antigravity ({}).", e.describe())))
        }
    };
    // Without the account's own project the quota calls can answer "100 %
    // left" for anyone: better no number than that one.
    let Some(project) = project else {
        return Ok(ServiceStatus {
            state: State::Unavailable,
            plan,
            ..base
        }
        .with_note(
            "Antigravity didn't name a Cloud project for this account, so its quota can't be read.",
        ));
    };
    let body = serde_json::json!({ "project": project });
    let mut last_err: Option<String> = None;
    let mut answered = false;
    for (endpoint, parse) in [
        (
            "retrieveUserQuotaSummary",
            parse_quota_summary as fn(&serde_json::Value) -> Vec<UsageWindow>,
        ),
        ("fetchAvailableModels", parse_available_models),
    ] {
        for host in SUMMARY_BASES {
            match http_post_json(&format!("{host}:{endpoint}"), &headers, &body) {
                Ok(v) => {
                    answered = true;
                    let windows = parse(&v);
                    if !windows.is_empty() {
                        return Ok(ServiceStatus {
                            state: State::Connected,
                            plan,
                            windows,
                            ..base
                        });
                    }
                }
                Err(HttpError::Auth(_)) => return Err(()),
                Err(e) => last_err = Some(e.describe()),
            }
        }
    }
    Ok(if answered {
        ServiceStatus {
            state: State::Changed,
            plan,
            ..base
        }
        .with_note("Antigravity answered in a format this app doesn't recognise — its API has probably changed.")
    } else {
        ServiceStatus {
            state: State::Unavailable,
            plan,
            ..base
        }
        .with_note(format!(
            "Couldn't reach Antigravity ({}).",
            last_err.unwrap_or_else(|| "network error".into())
        ))
    })
}

// ------------------------------------------------------- agy usage --json

/// How long `agy usage --json` may take. It answered in about 1.5 s in
/// published tests; a hung CLI must not stall the poll.
const AGY_TIMEOUT: Duration = Duration::from_secs(8);

/// Where `agy` can be. A GUI app doesn't inherit the shell's PATH (macOS
/// especially), so the official installer's own directories are tried too:
/// `~/.local/bin/agy` (macOS / Linux), `%LOCALAPPDATA%\agy\bin\agy.exe`
/// (Windows), and the Homebrew cask's links. `$AGY_PATH` overrides all.
pub(super) fn agy_candidates() -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    if let Some(p) = env_nonempty("AGY_PATH") {
        out.push(p);
    }
    out.push("agy".into());
    if cfg!(target_os = "windows") {
        if let Some(local) = env_nonempty("LOCALAPPDATA") {
            out.push(
                PathBuf::from(local)
                    .join("agy")
                    .join("bin")
                    .join("agy.exe")
                    .to_string_lossy()
                    .into_owned(),
            );
        }
    } else {
        if let Some(home) = home_dir() {
            out.push(
                home.join(".local")
                    .join("bin")
                    .join("agy")
                    .to_string_lossy()
                    .into_owned(),
            );
        }
        out.push("/opt/homebrew/bin/agy".into());
        out.push("/usr/local/bin/agy".into());
    }
    out
}

/// `Some` only when `agy usage --json` gave readable quota numbers. Anything
/// else (no `agy`, an older one without `usage`, signed out, a non-success
/// status, a new shape) is `None`, and the caller falls back.
fn fetch_from_agy(base: ServiceStatus) -> Option<ServiceStatus> {
    for program in agy_candidates() {
        if program.contains(std::path::MAIN_SEPARATOR) && !std::path::Path::new(&program).is_file()
        {
            continue;
        }
        // A manual account switch may occur during the host query. Associate
        // an address only if the same CLI confirms it on both sides.
        let identity = || {
            let output = run_with_timeout(&program, &["login", "--status"], AGY_TIMEOUT)?;
            agy_accounts::parse_email(&output).ok()
        };
        let before = run_with_timeout(&program, &["--version"], AGY_TIMEOUT)
            .filter(|version| agy_accounts::supports_status(version))
            .and_then(|_| identity());
        let Some(out) = run_with_timeout(&program, &["usage", "--json"], AGY_TIMEOUT) else {
            continue;
        };
        let google_email = if let Some(email) = before {
            if identity().as_deref() != Some(email.as_str()) {
                return Some(ServiceStatus::new(
                    "antigravity",
                    ANTIGRAVITY_LABEL,
                    State::Expired,
                ));
            }
            Some(email)
        } else {
            None
        };
        return parse_agy_usage(&out).map(|(windows, plan)| ServiceStatus {
            google_email,
            state: State::Connected,
            plan,
            windows,
            source: "agy",
            ..base
        });
    }
    None
}

/// `agy usage --json` stdout → the pool windows and, when it names one, the
/// plan. Tolerates stray lines around the JSON object.
pub(super) fn parse_agy_usage(stdout: &str) -> Option<(Vec<UsageWindow>, Option<String>)> {
    let v: serde_json::Value = serde_json::from_str(stdout.trim()).ok().or_else(|| {
        let start = stdout.find('{')?;
        let end = stdout.rfind('}')?;
        serde_json::from_str(stdout.get(start..=end)?).ok()
    })?;
    if let Some(status) = v.get("status").and_then(|s| s.as_str()) {
        if !status.eq_ignore_ascii_case("success") {
            return None;
        }
    }
    let data = v
        .get("command")
        .and_then(|c| c.get("data"))
        .filter(|d| d.is_object())
        .unwrap_or(&v);
    let windows = parse_quota_summary(data);
    if windows.is_empty() {
        return None;
    }
    let plan = find_string(
        data,
        &[
            "planName",
            "plan_name",
            "tierName",
            "tier_name",
            "subscriptionTier",
            "subscription_tier",
        ],
    )
    .map(str::to_string);
    Some((windows, plan))
}

// ---------------------------------------------------------------- parse

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Pool {
    Gemini,
    ThirdParty,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Cadence {
    FiveHour,
    Weekly,
}

fn get_any<'a>(v: &'a serde_json::Value, keys: &[&str]) -> Option<&'a serde_json::Value> {
    keys.iter().find_map(|k| v.get(*k).filter(|x| !x.is_null()))
}

fn str_any(v: &serde_json::Value, keys: &[&str]) -> String {
    get_any(v, keys)
        .and_then(|x| x.as_str())
        .unwrap_or("")
        .to_ascii_lowercase()
}

fn pool_of(text: &str) -> Option<Pool> {
    if ["claude", "gpt", "3p", "third"]
        .iter()
        .any(|n| text.contains(n))
    {
        Some(Pool::ThirdParty)
    } else if text.contains("gemini") {
        Some(Pool::Gemini)
    } else {
        None
    }
}

fn cadence_of(text: &str) -> Option<Cadence> {
    if text.contains("week") || text.contains("7d") || text.contains("604800") {
        Some(Cadence::Weekly)
    } else if ["5h", "5-hour", "5_hour", "five", "session", "hour", "18000"]
        .iter()
        .any(|n| text.contains(n))
    {
        Some(Cadence::FiveHour)
    } else {
        None
    }
}

/// The remaining fraction, 0..=1, from any of the spellings seen — or `None`
/// (unknown), never a guess.
fn remaining_fraction(b: &serde_json::Value) -> Option<f64> {
    const KEYS: [&str; 2] = ["remainingFraction", "remaining_fraction"];
    let direct = as_f64(get_any(b, &KEYS));
    let nested = || {
        ["remaining", "quota", "quotaInfo", "quota_info"]
            .iter()
            .filter_map(|k| b.get(*k).filter(|x| x.is_object()))
            .find_map(|o| {
                as_f64(get_any(
                    o,
                    &[
                        "remainingFraction",
                        "remaining_fraction",
                        "fraction",
                        "value",
                    ],
                ))
            })
    };
    direct
        .or_else(nested)
        .filter(|f| f.is_finite() && (0.0..=1.0).contains(f))
}

fn reset_of(b: &serde_json::Value) -> Option<i64> {
    const KEYS: [&str; 4] = ["resetTime", "reset_time", "resetAt", "reset_at"];
    as_timestamp(get_any(b, &KEYS))
        .or_else(|| {
            ["remaining", "quota", "quotaInfo", "quota_info"]
                .iter()
                .filter_map(|k| b.get(*k))
                .find_map(|o| as_timestamp(get_any(o, &KEYS)))
        })
        // An untouched pool reports 1970-01-01T00:00:00Z: no window running yet.
        .filter(|t| *t > 0)
}

fn disabled(b: &serde_json::Value) -> bool {
    b.get("enabled").and_then(|e| e.as_bool()) == Some(false)
        || b.get("disabled").and_then(|e| e.as_bool()) == Some(true)
}

const KINDS: [(Pool, Cadence, &str, i64); 4] = [
    (Pool::Gemini, Cadence::FiveHour, "ag_gemini_5h", 5 * 3600),
    (
        Pool::Gemini,
        Cadence::Weekly,
        "ag_gemini_weekly",
        7 * 86_400,
    ),
    (Pool::ThirdParty, Cadence::FiveHour, "ag_3p_5h", 5 * 3600),
    (
        Pool::ThirdParty,
        Cadence::Weekly,
        "ag_3p_weekly",
        7 * 86_400,
    ),
];

/// One measured bucket: (remaining, reset, is the pool's own canonical bucket).
type Measured = (f64, Option<i64>, bool);

/// `retrieveUserQuotaSummary` → the four pool windows that were measured, in
/// the order Gemini 5h, Gemini weekly, Claude/GPT 5h, Claude/GPT weekly.
///
/// Tolerant of wrapping (`response`, `quotaSummary`…), camelCase and
/// snake_case: every `buckets` array anywhere is read, each bucket placed by
/// its id / name (falling back to its group's name) and its window cadence.
fn parse_quota_summary(v: &serde_json::Value) -> Vec<UsageWindow> {
    let mut slots: [Option<Measured>; 4] = [None; 4];
    collect_buckets(v, "", &mut slots, 0);
    KINDS
        .iter()
        .zip(slots)
        .filter_map(|((_, _, kind, secs), slot)| {
            let (remaining, reset, _) = slot?;
            Some(UsageWindow {
                kind,
                used_percent: ((1.0 - remaining) * 100.0).clamp(0.0, 100.0),
                resets_at: reset,
                window_seconds: Some(*secs),
            })
        })
        .collect()
}

fn collect_buckets(
    v: &serde_json::Value,
    group: &str,
    slots: &mut [Option<Measured>; 4],
    depth: u32,
) {
    if depth > 8 {
        return;
    }
    match v {
        serde_json::Value::Object(map) => {
            let name = {
                let own = str_any(
                    v,
                    &["displayName", "display_name", "groupId", "group_id", "name"],
                );
                if own.is_empty() {
                    group.to_string()
                } else {
                    own
                }
            };
            for (k, child) in map {
                let is_buckets = matches!(k.as_str(), "buckets" | "quotaBuckets" | "quota_buckets");
                match (is_buckets, child.as_array()) {
                    (true, Some(items)) => {
                        for b in items {
                            place_bucket(b, &name, slots);
                        }
                    }
                    _ => collect_buckets(child, &name, slots, depth + 1),
                }
            }
        }
        serde_json::Value::Array(items) => {
            for i in items {
                collect_buckets(i, group, slots, depth + 1);
            }
        }
        _ => {}
    }
}

fn place_bucket(b: &serde_json::Value, group: &str, slots: &mut [Option<Measured>; 4]) {
    if !b.is_object() || disabled(b) {
        return;
    }
    let id = str_any(b, &["bucketId", "bucket_id", "id"]);
    let label = format!(
        "{id} {}",
        str_any(b, &["displayName", "display_name", "name"])
    );
    let Some(pool) = pool_of(&label).or_else(|| pool_of(group)) else {
        return;
    };
    let window = str_any(
        b,
        &["window", "cadence", "period", "windowType", "window_type"],
    );
    let secs = as_f64(get_any(
        b,
        &[
            "windowSeconds",
            "window_seconds",
            "durationSeconds",
            "duration_seconds",
        ],
    ));
    let cadence = cadence_of(&window)
        .or_else(|| match secs {
            Some(s) if s > 0.0 && s <= 6.0 * 3600.0 => Some(Cadence::FiveHour),
            Some(s) if (6.0 * 86_400.0..=8.0 * 86_400.0).contains(&s) => Some(Cadence::Weekly),
            _ => None,
        })
        .or_else(|| cadence_of(&label));
    let Some(cadence) = cadence else { return };
    // Missing fraction: unknown. Left out rather than drawn full or empty.
    let Some(remaining) = remaining_fraction(b) else {
        return;
    };
    let canonical = {
        let id = id.replace('_', "-");
        matches!(
            id.as_str(),
            "gemini-5h" | "gemini-weekly" | "3p-5h" | "3p-weekly"
        )
    };
    let Some(i) = KINDS
        .iter()
        .position(|(p, c, _, _)| *p == pool && *c == cadence)
    else {
        return;
    };
    let entry = (remaining, reset_of(b), canonical);
    // The pool's own bucket wins over a model-specific allowance; among
    // equals, the one with the least left.
    let replace = match slots[i] {
        None => true,
        Some((r, _, c)) => (canonical && !c) || (canonical == c && remaining < r),
    };
    if replace {
        slots[i] = Some(entry);
    }
}

/// `fetchAvailableModels` → one window per pool (the most depleted model in
/// it), cadence unknown. A response where every model reads untouched may be
/// availability, not measurement, so it is not taken as a quota.
fn parse_available_models(v: &serde_json::Value) -> Vec<UsageWindow> {
    let models: Vec<(String, &serde_json::Value)> = match v.get("models") {
        Some(serde_json::Value::Object(m)) => {
            m.iter().map(|(k, x)| (k.to_ascii_lowercase(), x)).collect()
        }
        Some(serde_json::Value::Array(a)) => a.iter().map(|x| (String::new(), x)).collect(),
        _ => return Vec::new(),
    };
    let mut pools: [Option<(f64, Option<i64>)>; 2] = [None, None];
    let mut any_used = false;
    for (key, m) in models {
        if m.get("isInternal").and_then(|b| b.as_bool()) == Some(true) {
            continue;
        }
        let label = format!(
            "{key} {} {}",
            str_any(m, &["model", "modelId", "model_id", "id"]),
            str_any(m, &["displayName", "display_name", "label"])
        );
        let Some(pool) = pool_of(&label) else {
            continue;
        };
        let Some(remaining) = remaining_fraction(m) else {
            continue;
        };
        if remaining < 1.0 {
            any_used = true;
        }
        let slot = &mut pools[if pool == Pool::Gemini { 0 } else { 1 }];
        if slot.map_or(true, |(r, _)| remaining < r) {
            *slot = Some((remaining, reset_of(m)));
        }
    }
    if !any_used {
        return Vec::new();
    }
    [("ag_gemini", pools[0]), ("ag_3p", pools[1])]
        .into_iter()
        .filter_map(|(kind, p)| {
            let (remaining, reset) = p?;
            Some(UsageWindow {
                kind,
                used_percent: ((1.0 - remaining) * 100.0).clamp(0.0, 100.0),
                resets_at: reset,
                window_seconds: None,
            })
        })
        .collect()
}

// ------------------------------------------------------------------ tests

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// A protobuf length-delimited field.
    fn ld(field: u64, bytes: &[u8]) -> Vec<u8> {
        let mut out = vec![((field << 3) | 2) as u8];
        let mut len = bytes.len();
        loop {
            let mut b = (len & 0x7f) as u8;
            len >>= 7;
            if len > 0 {
                b |= 0x80;
            }
            out.push(b);
            if len == 0 {
                break;
            }
        }
        out.extend_from_slice(bytes);
        out
    }
    fn varint_field(field: u64, mut v: u64) -> Vec<u8> {
        let mut out = vec![(field << 3) as u8];
        loop {
            let mut b = (v & 0x7f) as u8;
            v >>= 7;
            if v > 0 {
                b |= 0x80;
            }
            out.push(b);
            if v == 0 {
                break;
            }
        }
        out
    }
    fn b64(bytes: &[u8]) -> String {
        const T: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let mut s = String::new();
        for c in bytes.chunks(3) {
            let n = (c[0] as u32) << 16
                | (*c.get(1).unwrap_or(&0) as u32) << 8
                | *c.get(2).unwrap_or(&0) as u32;
            for i in 0..4 {
                if i <= c.len() {
                    s.push(T[(n >> (18 - 6 * i) & 63) as usize] as char);
                } else {
                    s.push('=');
                }
            }
        }
        s
    }
    /// `AgentManagerInitState { oauth_token = 6: OAuthTokenInfo }`.
    fn init_state(token: &str, expiry: u64) -> String {
        let mut info = ld(1, token.as_bytes());
        info.extend(ld(2, b"Bearer"));
        info.extend(ld(3, b"1//refresh-never-used"));
        info.extend(ld(4, &varint_field(1, expiry)));
        let mut msg = varint_field(1, 3);
        msg.extend(ld(6, &info));
        b64(&msg)
    }

    #[test]
    fn reads_the_access_token_and_expiry_from_the_protobuf_blob() {
        let now = 1_800_000_000;
        let items = vec![(
            PROTO_TOKEN_KEYS[0].to_string(),
            init_state("ya29.fresh", now as u64 + 3600),
        )];
        let creds = creds_from_items(&items, now);
        assert_eq!(creds.tokens, vec!["ya29.fresh".to_string()]);
        assert!(!creds.expired);
        assert!(
            !creds.tokens.iter().any(|t| t.contains("refresh")),
            "the refresh token is never picked up"
        );

        // Expired: no usable token, and the row says "sign in again".
        let items = vec![(
            PROTO_TOKEN_KEYS[0].to_string(),
            init_state("ya29.old", now as u64 - 10),
        )];
        let creds = creds_from_items(&items, now);
        assert!(creds.tokens.is_empty());
        assert!(creds.expired);
    }

    #[test]
    fn finds_a_token_nested_as_base64_inside_another_message() {
        let now = 1_800_000_000;
        // antigravityUnifiedStateSync.oauthToken: a message whose field holds
        // the base64 text of the token message.
        let inner = init_state("ya29.unified", now as u64 + 600);
        let outer = b64(&ld(2, &ld(1, inner.as_bytes())));
        let items = vec![
            (PROTO_TOKEN_KEYS[1].to_string(), outer),
            (
                AUTH_STATUS_KEY.to_string(),
                json!({"apiKey": "ya29.authstatus", "email": "a@b.c"}).to_string(),
            ),
        ];
        let creds = creds_from_items(&items, now);
        assert_eq!(
            creds.tokens,
            vec!["ya29.unified".to_string(), "ya29.authstatus".to_string()]
        );
    }

    #[test]
    fn auth_status_alone_is_a_last_resort_token() {
        let items = vec![(
            AUTH_STATUS_KEY.to_string(),
            r#"{"apiKey":"ya29.k","name":"X"}"#.to_string(),
        )];
        let creds = creds_from_items(&items, 0);
        assert_eq!(creds.tokens, vec!["ya29.k".to_string()]);
        assert_eq!(creds_from_items(&[], 0), AgCreds::default());
        // Garbage is ignored, not a crash.
        let items = vec![(
            PROTO_TOKEN_KEYS[0].to_string(),
            "not base64 at all!".to_string(),
        )];
        assert_eq!(creds_from_items(&items, 0), AgCreds::default());
    }

    #[test]
    fn quota_summary_four_pool_windows() {
        let v = json!({
            "groups": [
                {"displayName": "Gemini Models", "buckets": [
                    {"bucketId": "gemini-5h", "displayName": "Five-hour limit", "remaining": {"remainingFraction": 0.75}, "resetTime": "2026-12-01T10:00:00Z"},
                    {"bucketId": "gemini-weekly", "displayName": "Weekly limit", "remaining": {"remainingFraction": 0.9}, "resetTime": "2026-12-05T00:00:00Z"}
                ]},
                {"displayName": "Claude and GPT models", "buckets": [
                    {"bucketId": "3p-5h", "remainingFraction": 0.2, "resetTime": "2026-12-01T09:00:00Z"},
                    {"bucketId": "3p-weekly", "remaining_fraction": "0.5", "reset_time": "2026-12-05T00:00:00Z"}
                ]}
            ]
        });
        let w = parse_quota_summary(&v);
        assert_eq!(
            w.iter().map(|w| w.kind).collect::<Vec<_>>(),
            [
                "ag_gemini_5h",
                "ag_gemini_weekly",
                "ag_3p_5h",
                "ag_3p_weekly"
            ]
        );
        let used: Vec<f64> = w
            .iter()
            .map(|w| (w.used_percent * 1000.0).round() / 1000.0)
            .collect();
        assert_eq!(used, [25.0, 10.0, 80.0, 50.0]);
        assert_eq!(w[0].resets_at, parse_rfc3339("2026-12-01T10:00:00Z"));
        assert_eq!(w[0].window_seconds, Some(18_000));
        assert_eq!(w[1].window_seconds, Some(604_800));
    }

    #[test]
    fn quota_summary_is_tolerant_and_never_invents() {
        // Wrapped, snake_case, cadence in its own field, ids that only name
        // the group — and one bucket with no fraction, which stays unknown.
        let v = json!({"response": {"quota_summary": {"groups": [
            {"display_name": "Gemini", "buckets": [
                {"bucket_id": "a", "window": "WINDOW_FIVE_HOURS", "remaining": {"remaining_fraction": 0.5}},
                {"bucket_id": "b", "window": "WEEKLY", "reset_time": "2026-12-05T00:00:00Z"}
            ]},
            {"display_name": "Claude + GPT", "buckets": [
                {"bucket_id": "c", "window_seconds": 604800, "remaining": {"remaining_fraction": 0.0}},
                {"bucket_id": "d", "window": "5h", "enabled": false, "remaining": {"remaining_fraction": 0.1}}
            ]}
        ]}}});
        let w = parse_quota_summary(&v);
        assert_eq!(
            w.iter().map(|w| w.kind).collect::<Vec<_>>(),
            ["ag_gemini_5h", "ag_3p_weekly"]
        );
        assert_eq!(w[0].used_percent, 50.0);
        assert_eq!(w[1].used_percent, 100.0, "a real zero is shown as used up");

        // Out-of-range or non-numeric fractions are unknown too.
        let v = json!({"buckets": [
            {"bucketId": "gemini-5h", "remainingFraction": 1.7},
            {"bucketId": "gemini-weekly", "remainingFraction": "n/a"}
        ]});
        assert!(parse_quota_summary(&v).is_empty());
        assert!(parse_quota_summary(&json!({})).is_empty());
    }

    #[test]
    fn the_pools_own_bucket_beats_a_model_specific_one() {
        let v = json!({"groups": [{"displayName": "Gemini models", "buckets": [
            {"bucketId": "gemini-4-argon-weekly", "remainingFraction": 0.1},
            {"bucketId": "gemini-weekly", "remainingFraction": 0.8},
            {"bucketId": "gemini-3-pro-5h", "remainingFraction": 0.6},
            {"bucketId": "gemini-3-flash-5h", "remainingFraction": 0.4}
        ]}]});
        let w = parse_quota_summary(&v);
        assert_eq!(w[0].kind, "ag_gemini_5h");
        assert!(
            (w[0].used_percent - 60.0).abs() < 1e-9,
            "least left without a canonical bucket"
        );
        assert_eq!(w[1].kind, "ag_gemini_weekly");
        assert!(
            (w[1].used_percent - 20.0).abs() < 1e-9,
            "the pool's own weekly bucket"
        );
    }

    #[test]
    fn available_models_fallback() {
        let v = json!({"models": {
            "gemini-3-pro": {"displayName": "Gemini 3 Pro", "quotaInfo": {"remainingFraction": 0.8, "resetTime": "2026-12-01T10:00:00Z"}},
            "gemini-3-flash": {"displayName": "Gemini 3 Flash", "quotaInfo": {"remainingFraction": 0.6}},
            "claude-sonnet-4-5": {"displayName": "Claude Sonnet 4.5", "quotaInfo": {"remainingFraction": 0.3}},
            "internal-thing": {"isInternal": true, "quotaInfo": {"remainingFraction": 0.0}},
            "gpt-oss-120b": {"displayName": "GPT-OSS 120B", "quotaInfo": {}}
        }});
        let w = parse_available_models(&v);
        assert_eq!(
            w.iter().map(|w| w.kind).collect::<Vec<_>>(),
            ["ag_gemini", "ag_3p"]
        );
        assert!((w[0].used_percent - 40.0).abs() < 1e-9);
        assert!((w[1].used_percent - 70.0).abs() < 1e-9);
        // Everything untouched may be availability, not quota: no numbers.
        let v = json!({"models": {"gemini-3-pro": {"quotaInfo": {"remainingFraction": 1.0}}}});
        assert!(parse_available_models(&v).is_empty());
    }

    #[test]
    fn source_setting_round_trips() {
        set_antigravity_source("gemini_cli");
        assert_eq!(antigravity_source(), "gemini_cli");
        set_antigravity_source("antigravity");
        assert_eq!(antigravity_source(), "antigravity");
        set_antigravity_source("nonsense");
        assert_eq!(antigravity_source(), "auto");
    }

    #[test]
    fn reads_items_from_a_real_sqlite_file_read_only() {
        let dir = std::env::temp_dir().join(format!("aum-ag-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("state.vscdb");
        {
            let conn = rusqlite::Connection::open(&path).unwrap();
            conn.execute_batch(
                "CREATE TABLE ItemTable (key TEXT UNIQUE ON CONFLICT REPLACE, value BLOB);",
            )
            .unwrap();
            conn.execute(
                "INSERT INTO ItemTable (key, value) VALUES (?1, ?2), ('other', 'x')",
                [AUTH_STATUS_KEY, r#"{"apiKey":"ya29.db"}"#],
            )
            .unwrap();
        }
        let before = fs::read(&path).unwrap();
        let items = read_state_items(&path).unwrap();
        assert_eq!(items.len(), 1);
        assert_eq!(
            creds_from_items(&items, 0).tokens,
            vec!["ya29.db".to_string()]
        );
        assert_eq!(
            fs::read(&path).unwrap(),
            before,
            "the database is left byte-for-byte as it was"
        );
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn agy_usage_json_reads_the_four_pools() {
        // Shape of `agy usage --json` (Antigravity CLI 1.5.22).
        let out = r#"{"status":"SUCCESS","duration_seconds":0,"num_turns":0,
            "usage":{"input_tokens":0,"output_tokens":0,"total_tokens":0},
            "response":"gemini-weekly\t74%",
            "command":{"data":{"groups":[
              {"id":"gemini","description":"Gemini 4 Neon, Carbon, Hydrogen","buckets":[
                {"id":"gemini-weekly","remaining_fraction":0.74606931,"reset_time":"2026-12-08T07:15:31Z"},
                {"id":"gemini-5h","remaining_fraction":0.95359617,"reset_time":"2026-12-02T18:11:05Z"}]},
              {"id":"3p","description":"Claude and GPT models","buckets":[
                {"id":"3p-weekly","remaining_fraction":1,"reset_time":"1970-01-01T00:00:00Z"},
                {"id":"3p-5h","remaining_fraction":1,"reset_time":"1970-01-01T00:00:00Z"}]}]}}}"#;
        let (w, plan) = parse_agy_usage(out).unwrap();
        assert_eq!(plan, None);
        let kinds: Vec<_> = w.iter().map(|w| w.kind).collect();
        assert_eq!(
            kinds,
            [
                "ag_gemini_5h",
                "ag_gemini_weekly",
                "ag_3p_5h",
                "ag_3p_weekly"
            ]
        );
        assert!((w[1].used_percent - 25.393069).abs() < 1e-4);
        assert!(w[1].resets_at.is_some());
        // An untouched pool: 0 % used, no reset time (not 1970).
        assert_eq!(w[3].used_percent, 0.0);
        assert_eq!(w[3].resets_at, None);
    }

    #[test]
    fn agy_usage_claude_bucket_names_and_stray_lines() {
        let out = "note: update available\n{\"status\":\"SUCCESS\",\"command\":{\"data\":{\"groups\":[{\"buckets\":[{\"id\":\"claude-weekly\",\"remaining_fraction\":0.947,\"reset_time\":\"2026-12-09T16:17:41Z\"},{\"id\":\"claude-5h\",\"remaining_fraction\":0.8946,\"reset_time\":\"2026-12-02T21:17:41Z\"}]}]}}}\n";
        let (w, _) = parse_agy_usage(out).unwrap();
        let kinds: Vec<_> = w.iter().map(|w| w.kind).collect();
        assert_eq!(kinds, ["ag_3p_5h", "ag_3p_weekly"]);
    }

    #[test]
    fn agy_usage_failure_falls_back() {
        assert!(parse_agy_usage(r#"{"status":"ERROR","response":"not signed in"}"#).is_none());
        assert!(parse_agy_usage(r#"{"status":"SUCCESS","command":{"data":{}}}"#).is_none());
        assert!(parse_agy_usage("Unknown command: usage").is_none());
    }
}
