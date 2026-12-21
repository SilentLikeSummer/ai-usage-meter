//! ChatGPT / Codex: the local session logs, credentials, request and parse.

use super::*;

// ------------------------------------------------------------------ Codex

fn codex_home() -> Option<PathBuf> {
    env_nonempty("CODEX_HOME")
        .map(PathBuf::from)
        .or_else(|| home_dir().map(|h| h.join(".codex")))
}

/// A token from the environment. No renewal: there is no login file to keep
/// in step with, and nothing was read from one.
fn codex_env_auth() -> Option<(String, Option<String>)> {
    env_nonempty("CODEX_ACCESS_TOKEN").map(|t| (t, env_nonempty("CHATGPT_ACCOUNT_ID")))
}

/// The ChatGPT row is the one allowance Plus, Pro and Business plans share
/// between ChatGPT and Codex (OpenAI Help Center 20001625, December 2026):
/// token-measured, exposed to us only as percentages per window.
pub(super) const CODEX_LABEL: &str = "ChatGPT";

/// A session snapshot older than this is shown as the "last reading", not as
/// live numbers, and is no longer used at all after a week (the longest
/// window Codex reports).
const SESSION_STALE_SECS: i64 = 30 * 60;
const SESSION_MAX_AGE_SECS: i64 = 7 * 86_400;

pub fn fetch_codex() -> ServiceStatus {
    let base = ServiceStatus::new("codex", CODEX_LABEL, State::NotConnected);
    let api = match codex_env_auth() {
        // An env-provided token has no file to renew against: used as-is.
        Some((token, account)) => fetch_codex_api(base, &token, account),
        None => match codex_home()
            .map(|h| h.join("auth.json"))
            .and_then(CodexSession::load)
        {
            None => base.with_note(
                "Open Codex in the ChatGPT desktop app and sign in, or run `codex login`.",
            ),
            Some(mut session) => {
                // Opt-in renewal: once shortly before expiry, once on a 401.
                if codex_cli_renewal() && session.needs_refresh() {
                    session.refresh();
                }
                let first = fetch_codex_api(
                    ServiceStatus::new("codex", CODEX_LABEL, State::NotConnected),
                    session.token(),
                    session.account(),
                );
                if first.state == State::Expired && codex_cli_renewal() && session.refresh() {
                    fetch_codex_api(
                        ServiceStatus::new("codex", CODEX_LABEL, State::NotConnected),
                        session.token(),
                        session.account(),
                    )
                } else {
                    first
                }
            }
        },
    };
    // A rejected login (Expired) or an answer we cannot read (Changed) is
    // shown as it is: old numbers from a session log must not hide it.
    if !matches!(api.state, State::NotConnected | State::Unavailable) {
        return api;
    }
    // No usable token (e.g. the desktop app keeps it in the OS credential
    // store) or the request could not reach ChatGPT: fall back to the rate
    // limits the app / CLI itself recorded in its newest session log.
    match codex_home().and_then(|h| codex_session_status(&h, now_unix())) {
        Some(session) => session,
        None => api,
    }
}

// ------------------------------------------------- Codex token renewal
//
// Codex CLI / the ChatGPT desktop app sign in with OpenAI's OAuth and keep
// the tokens in `~/.codex/auth.json`. The access token is a short-lived JWT;
// the refresh token renews it. The CLI renews on its own next run — between
// runs the token goes stale and the usage call answers 401 for no reason the
// user can see. Mirroring the Gemini flow: renewing is OFF by default and
// only runs when the user switches it on (Settings → "Renew Codex login", or
// `AI_USAGE_METER_CODEX_RENEW=1`); without it an expired token still just
// says "open Codex once". When it runs: once shortly before expiry, once on
// a 401. The write-back touches only access_token / expiry / refresh_token,
// goes through a temp file renamed over the original, and keeps the file's
// permissions.

/// OpenAI's OAuth token endpoint.
const OPENAI_TOKEN_URL: &str = "https://auth.openai.com/oauth/token";
/// Renew this long before the JWT actually expires, so a request that leaves
/// a moment later still carries a valid token.
const CODEX_REFRESH_MARGIN_MS: i64 = 120_000;

static CODEX_RENEWAL: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn set_codex_cli_renewal(on: bool) {
    CODEX_RENEWAL.store(on, std::sync::atomic::Ordering::Relaxed);
}

pub fn codex_cli_renewal() -> bool {
    CODEX_RENEWAL.load(std::sync::atomic::Ordering::Relaxed)
        || env_nonempty("AI_USAGE_METER_CODEX_RENEW").as_deref() == Some("1")
}

/// Redeeming the refresh token needs the OAuth client id Codex CLI signed in
/// with. Like the Gemini flow, another party's client id is theirs to
/// publish, not ours to embed: `$CODEX_CLI_OAUTH_CLIENT_ID` wins, otherwise
/// the id is read out of the `codex` installation on this machine.
fn codex_cli_client_id() -> Option<&'static String> {
    static CLIENT: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    if let Some(c) = CLIENT.get() {
        return Some(c);
    }
    let found = env_nonempty("CODEX_CLI_OAUTH_CLIENT_ID").or_else(codex_client_id_in_binary)?;
    Some(CLIENT.get_or_init(|| found))
}

/// The installed `codex` binary carries the public client id it signs in
/// with (an `app_...` string); the first plausible match wins.
fn codex_client_id_in_binary() -> Option<String> {
    let path = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path) {
        for name in ["codex", "codex.exe"] {
            let bin = dir.join(name);
            let Ok(bytes) = fs::read(&bin) else {
                continue;
            };
            if let Some(id) = find_app_client_id(&bytes) {
                return Some(id);
            }
        }
    }
    None
}

fn find_app_client_id(bytes: &[u8]) -> Option<String> {
    const PREFIX: &[u8] = b"app_";
    let mut i = 0;
    while i + PREFIX.len() < bytes.len() {
        if &bytes[i..i + PREFIX.len()] == PREFIX {
            let id: String = bytes[i..]
                .iter()
                .take_while(|b| b.is_ascii_alphanumeric() || **b == b'_' || **b == b'-')
                .map(|b| *b as char)
                .collect();
            if id.len() >= 24 {
                return Some(id);
            }
        }
        i += 1;
    }
    None
}

/// The expiry a JWT access token carries, in unix ms. `None` for tokens we
/// cannot read — an unknown expiry is never treated as expired.
fn jwt_expiry_ms(token: &str) -> Option<i64> {
    let payload = token.split('.').nth(1)?;
    let json = base64url_decode(payload)?;
    let v: serde_json::Value = serde_json::from_slice(&json).ok()?;
    v.get("exp").and_then(|e| e.as_i64()).map(|s| s * 1000)
}

/// Minimal base64url (no padding) decoder, for the JWT payload.
fn base64url_decode(s: &str) -> Option<Vec<u8>> {
    let mut table = [0xffu8; 256];
    for (i, b) in b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_"
        .iter()
        .enumerate()
    {
        table[*b as usize] = i as u8;
    }
    let mut out = Vec::with_capacity(s.len() * 3 / 4);
    let mut acc: u32 = 0;
    let mut nbits = 0u32;
    for b in s.bytes() {
        let v = table[b as usize];
        if v == 0xff {
            return None;
        }
        acc = (acc << 6) | v as u32;
        nbits += 6;
        if nbits >= 8 {
            nbits -= 8;
            out.push((acc >> nbits) as u8);
        }
    }
    Some(out)
}

/// A token OpenAI just issued. The new expiry is read from the JWT itself.
struct FreshCodexToken {
    access_token: String,
    /// Present only when OpenAI rotated it.
    refresh_token: Option<String>,
}

/// One Codex CLI login, kept in step with `auth.json`.
struct CodexSession {
    path: PathBuf,
    auth: serde_json::Value,
    token: String,
    account: Option<String>,
    /// Whether this fetch already asked OpenAI for a new token, so a second
    /// 401 is reported instead of triggering another call.
    refreshed: bool,
}

impl CodexSession {
    fn load(path: PathBuf) -> Option<Self> {
        let auth = read_json_file(&path)?;
        let tokens = auth.get("tokens");
        let token = tokens
            .and_then(|t| t.get("access_token"))
            .and_then(|v| v.as_str())
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .or_else(|| find_string(&auth, &["access_token", "accessToken"]).map(str::to_string))?;
        let account = tokens
            .and_then(|t| t.get("account_id"))
            .and_then(|v| v.as_str())
            .filter(|s| !s.is_empty())
            .map(str::to_string);
        Some(CodexSession {
            path,
            auth,
            token,
            account,
            refreshed: false,
        })
    }

    fn token(&self) -> &str {
        &self.token
    }

    fn account(&self) -> Option<String> {
        self.account.clone()
    }

    /// True when the JWT is past (or within two minutes of) its expiry.
    fn needs_refresh(&self) -> bool {
        jwt_expiry_ms(&self.token).map_or(false, |at| at - now_ms() <= CODEX_REFRESH_MARGIN_MS)
    }

    /// Ask OpenAI for a new access token once. Returns false when there is no
    /// refresh token, no client to redeem it with, the request fails, or it
    /// was already tried.
    fn refresh(&mut self) -> bool {
        if self.refreshed {
            return false;
        }
        self.refreshed = true;
        let Some(fresh) = renew_codex_token(&self.auth) else {
            return false;
        };
        // The new token is usable either way; the file is only updated when
        // it can be written cleanly.
        if let Ok(updated) = update_codex_auth(&self.path, &fresh) {
            self.auth = updated;
        }
        self.token = fresh.access_token;
        true
    }
}

/// Exchange the refresh token for a new access token. `None` when there is
/// nothing to redeem it with or OpenAI refuses — never an error to the UI.
fn renew_codex_token(auth: &serde_json::Value) -> Option<FreshCodexToken> {
    let refresh_token = auth
        .get("tokens")
        .and_then(|t| t.get("refresh_token"))
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .or_else(|| find_string(auth, &["refresh_token", "refreshToken"]).map(str::to_string))?;
    let client_id = find_string(auth, &["client_id", "clientId"])
        .map(str::to_string)
        .or_else(|| codex_cli_client_id().cloned())?;
    let form = [
        ("client_id", client_id),
        ("grant_type", "refresh_token".to_string()),
        ("refresh_token", refresh_token),
    ];
    let v = http_post_form(OPENAI_TOKEN_URL, &form).ok()?;
    let access_token = v
        .get("access_token")
        .and_then(|t| t.as_str())
        .filter(|s| !s.is_empty())?
        .to_string();
    let refresh_token = v
        .get("refresh_token")
        .and_then(|t| t.as_str())
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    Some(FreshCodexToken {
        access_token,
        refresh_token,
    })
}

/// Write a renewed token back into `auth.json`, changing only access_token,
/// refresh_token (when rotated) and any expiry fields already present —
/// every other field stays exactly as the CLI left it. The write goes to a
/// sibling temp file renamed over the original, so an interrupted run cannot
/// leave a half-written login behind, and the file keeps its permissions.
fn update_codex_auth(
    path: &std::path::Path,
    fresh: &FreshCodexToken,
) -> Result<serde_json::Value, String> {
    let text = fs::read_to_string(path).map_err(|e| e.to_string())?;
    let mut auth: serde_json::Value = serde_json::from_str(&text).map_err(|e| e.to_string())?;
    let new_expiry = jwt_expiry_ms(&fresh.access_token);
    {
        let root = auth
            .as_object_mut()
            .ok_or("auth.json is not a JSON object")?;
        // The usual layout nests the tokens; a flat file is accepted too.
        let obj = match root.get_mut("tokens").and_then(|t| t.as_object_mut()) {
            Some(tokens) => tokens,
            None => root,
        };
        obj.insert(
            "access_token".into(),
            serde_json::Value::String(fresh.access_token.clone()),
        );
        if let Some(token) = &fresh.refresh_token {
            obj.insert(
                "refresh_token".into(),
                serde_json::Value::String(token.clone()),
            );
        }
        // Expiry fields are only updated where the file already keeps them;
        // none is invented.
        if let Some(ms) = new_expiry {
            for key in ["expires_at", "expiry_date", "expiryDate"] {
                if let Some(slot) = obj.get_mut(key) {
                    let was_ms = slot.as_f64().map_or(true, |n| n as i64 > 100_000_000_000);
                    *slot = serde_json::json!(if was_ms { ms } else { ms / 1000 });
                }
            }
        }
    }
    let body = serde_json::to_string_pretty(&auth).map_err(|e| e.to_string())?;
    // A name of its own, so two renewals at once cannot write the same file.
    let tmp = path.with_extension(format!(
        "json.tmp.{}.{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0)
    ));
    fs::write(&tmp, format!("{body}\n")).map_err(|e| e.to_string())?;
    // The login file is private to the user; a fresh temp file would not be.
    if let Ok(meta) = fs::metadata(path) {
        let _ = fs::set_permissions(&tmp, meta.permissions());
    }
    fs::rename(&tmp, path).map_err(|e| {
        let _ = fs::remove_file(&tmp);
        e.to_string()
    })?;
    Ok(auth)
}

fn fetch_codex_api(base: ServiceStatus, token: &str, account: Option<String>) -> ServiceStatus {
    let mut headers: Vec<(&str, String)> = vec![("Authorization", format!("Bearer {token}"))];
    if let Some(a) = account {
        headers.push(("chatgpt-account-id", a));
    }
    let v = match http_get_json("https://chatgpt.com/backend-api/wham/usage", &headers) {
        Ok(v) => v,
        Err(HttpError::Auth(_)) => return ServiceStatus {
            state: State::Expired,
            ..base
        }
        .with_note(
            "Login expired — open Codex in the ChatGPT app (or run `codex`) once to refresh it.",
        ),
        Err(e) => {
            return ServiceStatus {
                state: State::Unavailable,
                ..base
            }
            .with_note(format!("Couldn't reach ChatGPT ({}).", e.describe()))
        }
    };
    let plan = v
        .get("plan_type")
        .and_then(|p| p.as_str())
        .filter(|p| !p.is_empty())
        .map(title_case);
    let windows = parse_codex(&v, now_unix());
    let rl = codex_rate_limit(&v);
    let limit_reached = codex_limit_reached(rl);
    if windows.is_empty() {
        return ServiceStatus {
            state: State::Changed,
            plan,
            ..base
        }
        .with_note("ChatGPT answered in a format this app doesn't recognise — its API has probably changed.");
    }
    ServiceStatus {
        state: State::Connected,
        plan,
        windows,
        limit_reached,
        ..base
    }
}

/// `rate_limit.limit_reached: true` or `allowed: false`: the shared allowance
/// is used up right now, whatever a rounded percentage says.
fn codex_limit_reached(rl: &serde_json::Value) -> bool {
    rl.get("limit_reached").and_then(as_bool) == Some(true)
        || rl.get("allowed").and_then(as_bool) == Some(false)
}

/// Which window this is, by its length — never by whether the service put it
/// first or second: a Pro plan has no 5-hour window, so its `primary` can be
/// the weekly one. Without a length, a reset more than five and a half hours
/// away cannot belong to a 5-hour window either.
fn codex_kind(secs: Option<i64>, reset_in: Option<i64>, fallback: &'static str) -> &'static str {
    if secs.is_some() {
        return kind_for_seconds(secs, fallback);
    }
    match reset_in {
        Some(r) if r > 5 * 3600 + 1800 => match kind_for_seconds(Some(r), fallback) {
            // A reset under a week away: the weekly window.
            "period" if r < 8 * 86_400 => "weekly",
            "session" => fallback,
            k => k,
        },
        _ => fallback,
    }
}

/// Shortest window first, so a 5-hour window always reads before the weekly
/// one however the service ordered them.
fn sort_codex_windows(windows: &mut [UsageWindow]) {
    windows.sort_by_key(|w| w.window_seconds.unwrap_or(i64::MAX));
}

/// Newest Codex rate-limit snapshot from `<codex_home>/sessions/YYYY/MM/DD/rollout-*.jsonl`.
fn codex_session_status(codex_home: &std::path::Path, now: i64) -> Option<ServiceStatus> {
    let files = newest_rollouts(&codex_home.join("sessions"), 6);
    for f in files {
        let Some(tail) = read_tail(&f, 768 * 1024) else {
            continue;
        };
        for line in tail.lines().rev() {
            if !line.contains("\"token_count\"") || !line.contains("rate_limits") {
                continue;
            }
            let Ok(v) = serde_json::from_str::<serde_json::Value>(line) else {
                continue;
            };
            if let Some(st) = parse_codex_session_line(&v, now) {
                return Some(st);
            }
        }
    }
    None
}

fn parse_codex_session_line(v: &serde_json::Value, now: i64) -> Option<ServiceStatus> {
    let payload = v.get("payload").unwrap_or(v);
    if payload.get("type").and_then(|t| t.as_str()) != Some("token_count") {
        return None;
    }
    let rl = payload.get("rate_limits").filter(|r| r.is_object())?;
    // Only the main Codex limit (other limit ids are per-model extras).
    if let Some(id) = rl.get("limit_id").and_then(|i| i.as_str()) {
        if id != "codex" {
            return None;
        }
    }
    // No readable timestamp means no way to tell how old the line is; skip it
    // (the caller moves on to an earlier line) rather than call it fresh.
    let at = v
        .get("timestamp")
        .and_then(|t| t.as_str())
        .and_then(parse_rfc3339)?;
    let age = now - at;
    if age > SESSION_MAX_AGE_SECS {
        return None;
    }
    let mut windows = Vec::new();
    let mut rolled_over = false;
    for (key, fallback) in [("primary", "session"), ("secondary", "weekly")] {
        let Some(w) = rl.get(key).filter(|w| w.is_object()) else {
            continue;
        };
        let Some(used) = as_f64(w.get("used_percent")) else {
            continue;
        };
        let secs = as_f64(w.get("window_minutes")).map(|m| (m * 60.0) as i64);
        let resets_at = as_timestamp(w.get("resets_at"))
            .or_else(|| as_f64(w.get("resets_in_seconds")).map(|s| at + s as i64));
        // A session log describes the previous window. It cannot confirm
        // how much has been spent since the reset, even on another device.
        if resets_at.is_some_and(|r| r <= now) {
            rolled_over = true;
        }
        windows.push(UsageWindow {
            kind: codex_kind(secs, resets_at.map(|r| r - now), fallback),
            used_percent: used.clamp(0.0, 100.0),
            resets_at,
            window_seconds: secs,
        });
    }
    if windows.is_empty() {
        return None;
    }
    sort_codex_windows(&mut windows);
    let plan = rl
        .get("plan_type")
        .and_then(|p| p.as_str())
        .filter(|p| !p.is_empty())
        .map(title_case);
    Some(ServiceStatus {
        id: "codex".into(),
        label: CODEX_LABEL,
        google_email: None,
        state: State::Connected,
        plan,
        windows,
        note: Some("From your latest Codex session.".into()),
        fetched_at: at,
        stale: rolled_over || age > SESSION_STALE_SECS,
        source: "session",
        limit_reached: codex_limit_reached(rl),
    })
}

/// Plain `.jsonl` rollouts from the newest day folders, newest first.
fn newest_rollouts(root: &std::path::Path, max: usize) -> Vec<PathBuf> {
    fn sorted_dirs(p: &std::path::Path) -> Vec<PathBuf> {
        let mut v: Vec<PathBuf> = fs::read_dir(p)
            .map(|rd| {
                rd.flatten()
                    .map(|e| e.path())
                    .filter(|p| p.is_dir())
                    .collect()
            })
            .unwrap_or_default();
        v.sort();
        v.reverse();
        v
    }
    let mut files: Vec<(SystemTime, PathBuf)> = Vec::new();
    let mut days = 0;
    'outer: for y in sorted_dirs(root) {
        for m in sorted_dirs(&y) {
            for d in sorted_dirs(&m) {
                if let Ok(rd) = fs::read_dir(&d) {
                    for e in rd.flatten() {
                        let p = e.path();
                        if p.extension().and_then(|x| x.to_str()) == Some("jsonl") {
                            let t = e
                                .metadata()
                                .and_then(|m| m.modified())
                                .unwrap_or(UNIX_EPOCH);
                            files.push((t, p));
                        }
                    }
                }
                days += 1;
                if days >= 3 {
                    break 'outer;
                }
            }
        }
    }
    files.sort_by(|a, b| b.0.cmp(&a.0));
    files.into_iter().take(max).map(|(_, p)| p).collect()
}

fn read_tail(path: &std::path::Path, max: u64) -> Option<String> {
    use std::io::{Read, Seek, SeekFrom};
    let mut f = fs::File::open(path).ok()?;
    let len = f.metadata().ok()?.len();
    let start = len.saturating_sub(max);
    f.seek(SeekFrom::Start(start)).ok()?;
    let mut buf = Vec::new();
    f.read_to_end(&mut buf).ok()?;
    let mut s = String::from_utf8_lossy(&buf).into_owned();
    if start > 0 {
        // Drop the partial first line.
        if let Some(i) = s.find('\n') {
            s.drain(..=i);
        }
    }
    Some(s)
}

/// The object holding the windows: `rate_limit` when it is one, otherwise the
/// payload itself. One place, so the windows and the limit flag always read
/// the same object.
fn codex_rate_limit(v: &serde_json::Value) -> &serde_json::Value {
    v.get("rate_limit").filter(|r| r.is_object()).unwrap_or(v)
}

fn parse_codex(v: &serde_json::Value, now: i64) -> Vec<UsageWindow> {
    let rl = codex_rate_limit(v);
    let mut out = Vec::new();
    for (key, fallback) in [
        ("primary_window", "session"),
        ("secondary_window", "weekly"),
    ] {
        let Some(w) = rl.get(key).filter(|w| !w.is_null()) else {
            continue;
        };
        let Some(used) = as_f64(w.get("used_percent")) else {
            continue;
        };
        let secs = as_f64(w.get("limit_window_seconds"))
            .map(|s| s as i64)
            .or_else(|| as_f64(w.get("window_minutes")).map(|m| (m * 60.0) as i64))
            .filter(|s| *s > 0);
        let resets_at = as_timestamp(w.get("reset_at"))
            .or_else(|| as_f64(w.get("reset_after_seconds")).map(|s| now + s as i64));
        out.push(UsageWindow {
            kind: codex_kind(secs, resets_at.map(|r| r - now), fallback),
            used_percent: used.clamp(0.0, 100.0),
            resets_at,
            window_seconds: secs,
        });
    }
    sort_codex_windows(&mut out);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn codex_session_line() {
        let line = r#"{"timestamp":"2026-11-20T06:00:00.000Z","type":"event_msg","payload":{"type":"token_count","info":null,"rate_limits":{"limit_id":"codex","primary":{"used_percent":37.0,"window_minutes":300,"resets_at":1795672800},"secondary":{"used_percent":12.5,"window_minutes":10080,"resets_at":1000},"plan_type":"plus"}}}"#;
        let v: serde_json::Value = serde_json::from_str(line).unwrap();
        let now = parse_rfc3339("2026-11-20T06:05:00Z").unwrap();
        let st = parse_codex_session_line(&v, now).unwrap();
        assert_eq!(st.source, "session");
        assert_eq!(st.plan.as_deref(), Some("Plus"));
        assert_eq!(st.windows[0].kind, "session");
        assert_eq!(st.windows[0].used_percent, 37.0);
        // Preserve the last observation without claiming a fresh allowance.
        assert!(st.stale);
        assert_eq!(st.windows[1].kind, "weekly");
        assert_eq!(st.windows[1].used_percent, 12.5);
        assert_eq!(st.windows[1].resets_at, Some(1000));
        assert_eq!(
            st.fetched_at,
            parse_rfc3339("2026-11-20T06:00:00Z").unwrap()
        );
        // other limit ids are ignored
        let other = line.replace("\"limit_id\":\"codex\"", "\"limit_id\":\"codex_other\"");
        let v: serde_json::Value = serde_json::from_str(&other).unwrap();
        assert!(parse_codex_session_line(&v, now).is_none());
    }

    #[test]
    fn codex_session_line_without_timestamp_is_skipped() {
        let line = r#"{"type":"event_msg","payload":{"type":"token_count","rate_limits":{"limit_id":"codex","primary":{"used_percent":37.0,"window_minutes":300,"resets_at":1795672800}}}}"#;
        let v: serde_json::Value = serde_json::from_str(line).unwrap();
        assert!(parse_codex_session_line(&v, 1_795_000_000).is_none());
    }

    #[test]
    fn codex_session_age_is_checked() {
        let line = r#"{"timestamp":"2026-11-20T06:00:00.000Z","type":"event_msg","payload":{"type":"token_count","rate_limits":{"limit_id":"codex","primary":{"used_percent":37.0,"window_minutes":300,"resets_at":1795672800}}}}"#;
        let v: serde_json::Value = serde_json::from_str(line).unwrap();
        let at = parse_rfc3339("2026-11-20T06:00:00Z").unwrap();
        // Fresh: live numbers.
        assert!(!parse_codex_session_line(&v, at + 60).unwrap().stale);
        // Hours old: still shown, but marked as the last reading.
        assert!(parse_codex_session_line(&v, at + 3 * 3600).unwrap().stale);
        // More than a week old: not used at all.
        assert!(parse_codex_session_line(&v, at + 8 * 86_400).is_none());
    }

    #[test]
    fn codex_session_files() {
        let root = std::env::temp_dir().join(format!("aum-test-{}", std::process::id()));
        let day = root.join("sessions/2026/11/20");
        fs::create_dir_all(&day).unwrap();
        let mut body = String::from("{\"type\":\"session_meta\"}\n");
        body.push_str(r#"{"timestamp":"2026-11-20T06:00:00Z","type":"event_msg","payload":{"type":"token_count","rate_limits":{"primary":{"used_percent":50.0,"window_minutes":300,"resets_in_seconds":600}}}}"#);
        body.push('\n');
        fs::write(day.join("rollout-2026-11-20T06-00-00-x.jsonl"), body).unwrap();
        let now = parse_rfc3339("2026-11-20T06:01:00Z").unwrap();
        let st = codex_session_status(&root, now).unwrap();
        assert_eq!(st.windows[0].used_percent, 50.0);
        assert_eq!(st.windows[0].resets_at, Some(now - 60 + 600));
        fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn codex_classifies_windows_by_length_not_position() {
        // Pro: no 5-hour window, the weekly one arrives as `primary`.
        let v = json!({
            "plan_type": "pro",
            "rate_limit": {
                "allowed": true, "limit_reached": false,
                "primary_window": {"used_percent": 12, "limit_window_seconds": 604800, "reset_after_seconds": 86400},
                "secondary_window": null
            }
        });
        let w = parse_codex(&v, 1000);
        assert_eq!(w.len(), 1);
        assert_eq!(w[0].kind, "weekly");
        assert!(!codex_limit_reached(&v["rate_limit"]));

        // Swapped order and a 30-day window: sorted shortest first, named by length.
        let v = json!({"rate_limit": {
            "primary_window": {"used_percent": 40, "limit_window_seconds": 2592000, "reset_after_seconds": 9},
            "secondary_window": {"used_percent": 70, "limit_window_seconds": 18000, "reset_after_seconds": 9}
        }});
        let w = parse_codex(&v, 1000);
        assert_eq!(
            w.iter().map(|w| w.kind).collect::<Vec<_>>(),
            ["session", "monthly"]
        );
        assert_eq!(w[0].used_percent, 70.0);

        // No length at all: a reset days away is not a 5-hour window.
        let v = json!({"rate_limit": {
            "primary_window": {"used_percent": 5, "reset_after_seconds": 3 * 86400}
        }});
        assert_eq!(parse_codex(&v, 1000)[0].kind, "weekly");
        let v = json!({"rate_limit": {
            "primary_window": {"used_percent": 5, "reset_after_seconds": 3600}
        }});
        assert_eq!(parse_codex(&v, 1000)[0].kind, "session");
    }

    #[test]
    fn codex_limit_reached_flags() {
        assert!(codex_limit_reached(&json!({"limit_reached": true})));
        assert!(codex_limit_reached(&json!({"allowed": false})));
        assert!(!codex_limit_reached(&json!({"allowed": true})));
        assert!(!codex_limit_reached(&json!({})));
        let line = r#"{"timestamp":"1970-01-01T00:16:40Z","type":"event_msg","payload":{"type":"token_count","rate_limits":{"limit_id":"codex","limit_reached":true,"primary":{"used_percent":100.0,"window_minutes":10080,"resets_in_seconds":7200}}}}"#;
        let v: serde_json::Value = serde_json::from_str(line).unwrap();
        let st = parse_codex_session_line(&v, 1000).unwrap();
        assert!(st.limit_reached);
        assert_eq!(
            st.windows[0].kind, "weekly",
            "a weekly-only plan's primary window"
        );
    }

    #[test]
    fn codex_payload() {
        let v = json!({
            "plan_type": "plus",
            "rate_limit": {
                "primary_window": {"used_percent": 37, "limit_window_seconds": 18000, "reset_after_seconds": 600},
                "secondary_window": {"used_percent": 18, "limit_window_seconds": 604800, "reset_at": 1770526799}
            }
        });
        let w = parse_codex(&v, 1000);
        assert_eq!(w.len(), 2);
        assert_eq!(w[0].kind, "session");
        assert_eq!(w[0].resets_at, Some(1600));
        assert_eq!(w[1].kind, "weekly");
        assert_eq!(w[1].resets_at, Some(1_770_526_799));
    }

    fn jwt(exp_secs: i64) -> String {
        // header.payload.signature with a base64url payload carrying exp.
        let payload = format!("{{\"exp\":{exp_secs}}}");
        let b64 = base64url_encode_test(payload.as_bytes());
        format!("header.{b64}.signature")
    }

    fn base64url_encode_test(bytes: &[u8]) -> String {
        const T: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
        let mut out = String::new();
        for chunk in bytes.chunks(3) {
            let b = [
                chunk[0],
                *chunk.get(1).unwrap_or(&0),
                *chunk.get(2).unwrap_or(&0),
            ];
            let n = ((b[0] as u32) << 16) | ((b[1] as u32) << 8) | b[2] as u32;
            out.push(T[(n >> 18) as usize & 63] as char);
            out.push(T[(n >> 12) as usize & 63] as char);
            if chunk.len() > 1 {
                out.push(T[(n >> 6) as usize & 63] as char);
            }
            if chunk.len() > 2 {
                out.push(T[n as usize & 63] as char);
            }
        }
        out
    }

    #[test]
    fn jwt_expiry_is_read_from_the_payload() {
        let token = jwt(1_800_000_000);
        assert_eq!(jwt_expiry_ms(&token), Some(1_800_000_000_000));
        assert_eq!(jwt_expiry_ms("not-a-jwt"), None);
        assert_eq!(jwt_expiry_ms("a.@@.c"), None);
    }

    #[test]
    fn renewal_is_off_by_default() {
        // No env override in tests: the flag starts false.
        assert_eq!(
            CODEX_RENEWAL.load(std::sync::atomic::Ordering::Relaxed),
            false
        );
    }

    #[test]
    fn session_needs_refresh_near_expiry_only() {
        let dir = std::env::temp_dir().join(format!("aum-codex-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("auth.json");
        let soon = now_ms() / 1000 + 30; // expires in 30s: inside the margin
        let later = now_ms() / 1000 + 86_400; // a day out: fine
        for (exp, want) in [(soon, true), (later, false)] {
            std::fs::write(
                &path,
                serde_json::json!({"tokens": {"access_token": jwt(exp), "refresh_token": "r", "account_id": "acct"}})
                    .to_string(),
            )
            .unwrap();
            let session = CodexSession::load(path.clone()).unwrap();
            assert_eq!(session.needs_refresh(), want, "exp={exp}");
            assert_eq!(session.account(), Some("acct".to_string()));
        }
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn write_back_changes_only_token_fields_and_keeps_the_rest() {
        let dir = std::env::temp_dir().join(format!("aum-codex-wb-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("auth.json");
        let old = jwt(now_ms() / 1000 - 10);
        let new = jwt(1_900_000_000);
        std::fs::write(
            &path,
            serde_json::json!({
                "OPENAI_API_KEY": null,
                "tokens": {
                    "id_token": "leave-me",
                    "access_token": old,
                    "refresh_token": "old-refresh",
                    "account_id": "acct-1"
                },
                "last_refresh": "2026-01-01T00:00:00Z"
            })
            .to_string(),
        )
        .unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)).unwrap();
        }
        let fresh = FreshCodexToken {
            access_token: new.clone(),
            refresh_token: Some("new-refresh".to_string()),
        };
        let returned = update_codex_auth(&path, &fresh).unwrap();
        let tokens = returned.get("tokens").unwrap();
        assert_eq!(tokens.get("access_token").unwrap(), &new);
        assert_eq!(tokens.get("refresh_token").unwrap(), "new-refresh");
        assert_eq!(tokens.get("id_token").unwrap(), "leave-me");
        assert_eq!(tokens.get("account_id").unwrap(), "acct-1");
        assert_eq!(
            returned.get("last_refresh").unwrap(),
            "2026-01-01T00:00:00Z",
            "fields outside the token set stay untouched"
        );
        // On-disk matches, with the original permissions.
        let on_disk: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(on_disk, returned);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(
                std::fs::metadata(&path).unwrap().permissions().mode() & 0o777,
                0o600
            );
        }
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn write_back_without_rotation_keeps_the_refresh_token() {
        let dir = std::env::temp_dir().join(format!("aum-codex-wb2-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("auth.json");
        std::fs::write(
            &path,
            serde_json::json!({"tokens": {"access_token": "a", "refresh_token": "keep"}})
                .to_string(),
        )
        .unwrap();
        let fresh = FreshCodexToken {
            access_token: jwt(1_900_000_000),
            refresh_token: None,
        };
        let returned = update_codex_auth(&path, &fresh).unwrap();
        assert_eq!(returned["tokens"]["refresh_token"], "keep");
        std::fs::remove_dir_all(&dir).ok();
    }
}
