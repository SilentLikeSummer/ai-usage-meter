//! Optional, independent Antigravity CLI sessions. Only agy handles
//! credentials. A slot is published only after an isolated Google sign-in.

use super::ServiceStatus;
use std::path::Path;

const ISOLATION: &str = "isolation_failed";

pub(super) fn supports_status(output: &str) -> bool {
    output.split_whitespace().any(|word| {
        let mut parts = word.trim_start_matches('v').split('.');
        let mut number = || parts.next()?.parse::<u32>().ok();
        matches!((number(), number(), number()), (Some(1), Some(m), Some(p)) if (m, p) >= (5, 28))
    })
}

// Some builds color even redirected status output. Allow SGR styling
// only, never cursor movement, hyperlinks or other escape sequences.
fn unstyled(text: &str) -> Result<String, &'static str> {
    let mut parts = text.split('\x1b');
    let mut plain = parts.next().unwrap_or_default().to_owned();
    for part in parts {
        let (style, rest) = part
            .strip_prefix('[')
            .and_then(|s| s.split_once('m'))
            .ok_or(ISOLATION)?;
        if !style.bytes().all(|b| b.is_ascii_digit() || b == b';') {
            return Err(ISOLATION);
        }
        plain.push_str(rest);
    }
    Ok(plain)
}

fn signed_out(line: &str) -> bool {
    let line = line.trim().to_ascii_lowercase();
    let diagnostic = line.strip_prefix("error: ").unwrap_or(&line);
    matches!(diagnostic, "not signed in" | "not signed in.")
        || diagnostic.starts_with("not signed in;")
}

/// Only a single, unambiguous Google OAuth status line identifies a login.
/// A caller must verify that the command itself exited successfully.
pub(super) fn parse_email(output: &str) -> Result<String, &'static str> {
    let output = unstyled(output)?;
    if output.lines().any(signed_out) {
        return Err(ISOLATION);
    }
    let mut results = output
        .lines()
        .map(str::trim)
        .filter(|l| l.starts_with("Signed in"));
    let email = results
        .next()
        .and_then(|s| s.strip_prefix("Signed in as "))
        .and_then(|s| {
            s.strip_suffix('.')
                .unwrap_or(s)
                .strip_suffix(" (Google OAuth)")
        })
        .ok_or(ISOLATION)?;
    let (user, domain) = email.split_once('@').ok_or(ISOLATION)?;
    if user.is_empty()
        || domain.is_empty()
        || domain.contains('@')
        || email.len() > 254
        || email.chars().any(|c| c.is_whitespace() || c.is_control())
        || results.next().is_some()
    {
        return Err(ISOLATION);
    }
    Ok(email.to_owned())
}

/// IDs are also directory names. Accept only canonical positive decimal IDs.
pub fn valid_id(id: &str) -> bool {
    id.strip_prefix("ag").is_some_and(|n| {
        !n.is_empty()
            && !n.starts_with('0')
            && n.bytes().all(|b| b.is_ascii_digit())
            && n.parse::<u64>().is_ok()
    })
}

#[cfg(target_os = "macos")]
pub use mac::{connected, disconnect, email, fetch, login, next_id};

// Isolation has only been checked for the macOS CLI. In particular, don't
// substitute the host's signed-in account for a slot on another platform.
#[cfg(not(target_os = "macos"))]
pub fn connected(_: &Path) -> Result<Vec<String>, &'static str> {
    Ok(vec![])
}
#[cfg(not(target_os = "macos"))]
pub fn next_id(_: &Path) -> Result<String, &'static str> {
    Err("unavailable")
}
#[cfg(not(target_os = "macos"))]
pub fn email(_: &Path, _: &str) -> Result<String, &'static str> {
    Err("unavailable")
}
#[cfg(not(target_os = "macos"))]
pub fn login(_: &Path, _: &str) -> Result<(), &'static str> {
    Err("unavailable")
}
#[cfg(not(target_os = "macos"))]
pub fn disconnect(_: &Path, _: &str) -> Result<(), &'static str> {
    Err("unavailable")
}
#[cfg(not(target_os = "macos"))]
pub fn fetch(_: &Path, _: &str) -> Option<ServiceStatus> {
    None
}

#[cfg(target_os = "macos")]
mod mac {
    use super::{parse_email, signed_out, unstyled, valid_id, Path, ServiceStatus, ISOLATION};
    use crate::providers::{
        antigravity::{agy_candidates, parse_agy_usage},
        State,
    };
    use sha2::{Digest, Sha256};
    use std::{
        env, fs,
        io::{ErrorKind, Read, Write},
        os::{
            fd::OwnedFd,
            unix::{
                fs::{DirBuilderExt, MetadataExt, OpenOptionsExt, PermissionsExt},
                net::UnixStream,
                process::CommandExt,
            },
        },
        path::{Component, PathBuf},
        process::{Command, ExitStatus, Stdio},
        time::{Duration, Instant},
    };

    type Result<T> = std::result::Result<T, &'static str>;
    type Identity = [u8; 32];
    const BINDING: &str = ".meter-identity-v1";
    const STORAGE: &str = "storage";
    const UNAVAILABLE: &str = "unavailable";
    const CHECK: Duration = Duration::from_secs(15);
    const QUERY: Duration = Duration::from_secs(30);
    const SIGN_IN: Duration = Duration::from_secs(180);

    fn check_root(root: &Path) -> Result<bool> {
        if !root.is_absolute() || root.components().any(|c| c == Component::ParentDir) {
            return Err(STORAGE);
        }
        // Check ancestors before creating anything, including a missing root.
        for path in root.ancestors() {
            match path.symlink_metadata() {
                Ok(m) if m.is_dir() => {}
                Err(e) if e.kind() == ErrorKind::NotFound => {}
                _ => return Err(STORAGE),
            }
        }
        private_dir(root)
    }

    fn slot(root: &Path, id: &str) -> Result<PathBuf> {
        if !valid_id(id) {
            return Err("invalid_slot");
        }
        check_root(root)?;
        Ok(root.join(id))
    }

    fn owned(m: &fs::Metadata) -> bool {
        // SAFETY: geteuid has no preconditions.
        m.uid() == unsafe { libc::geteuid() }
    }

    fn owned_and_private(m: &fs::Metadata) -> bool {
        owned(m) && m.mode() & 0o077 == 0
    }

    fn private_file(m: &fs::Metadata) -> bool {
        m.is_file() && m.nlink() == 1 && owned_and_private(m)
    }

    fn private_dir(path: &Path) -> Result<bool> {
        match path.symlink_metadata() {
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(false),
            Ok(m) if m.is_dir() && owned_and_private(&m) => Ok(true),
            _ => Err(STORAGE),
        }
    }

    // Only a digest goes into our binding. The CLI owns its own private files.
    fn binding(home: &Path) -> Result<Option<Identity>> {
        if !private_dir(home.parent().ok_or(STORAGE)?)? || !private_dir(home)? {
            return Ok(None);
        }
        let path = home.join(BINDING);
        let m = path.symlink_metadata().map_err(|_| STORAGE)?;
        if !private_file(&m) || m.len() != 32 {
            return Err(STORAGE);
        }
        let mut digest = [0; 32];
        fs::OpenOptions::new()
            .read(true)
            .custom_flags(libc::O_NOFOLLOW)
            .open(path)
            .and_then(|mut f| f.read_exact(&mut digest))
            .map_err(|_| STORAGE)?;
        Ok(Some(digest))
    }

    fn bindings(root: &Path) -> Result<Vec<(String, Identity)>> {
        let mut entries = Vec::new();
        if !check_root(root)? {
            return Ok(entries);
        }
        for entry in root.read_dir().map_err(|_| STORAGE)? {
            let entry = entry.map_err(|_| STORAGE)?;
            let Ok(id) = entry.file_name().into_string() else {
                continue;
            };
            if !valid_id(&id) {
                continue;
            }
            // A damaged binding is never eligible for destructive actions,
            // but must not hide the other, independently managed accounts.
            if let Ok(Some(digest)) = binding(&entry.path()) {
                entries.push((id, digest));
            }
        }
        Ok(entries)
    }

    pub fn connected(root: &Path) -> Result<Vec<String>> {
        let mut ids: Vec<_> = bindings(root)?.into_iter().map(|(id, _)| id).collect();
        // Canonical decimal digits sort numerically by length, then lexically.
        ids.sort_unstable_by(|a, b| a.len().cmp(&b.len()).then_with(|| a.cmp(b)));
        Ok(ids)
    }

    pub fn next_id(root: &Path) -> Result<String> {
        check_root(root)?;
        for n in 1..=u64::MAX {
            let id = format!("ag{n}");
            // Reserve damaged slots and even dangling links. Never repair or
            // overwrite an unrecognised directory on behalf of a new login.
            match root.join(&id).symlink_metadata() {
                Ok(_) => continue,
                Err(e) if e.kind() == ErrorKind::NotFound => return Ok(id),
                Err(_) => return Err(STORAGE),
            }
        }
        Err(STORAGE)
    }

    pub fn disconnect(root: &Path, id: &str) -> Result<()> {
        let home = slot(root, id)?;
        if binding(&home)?.is_some() {
            // agy logout can purge the shared macOS Keychain. Forget just
            // this app's private home instead. remove_dir_all skips symlinks.
            fs::remove_dir_all(home).map_err(|_| STORAGE)?;
        }
        Ok(())
    }

    // agy 1.6.1 rotates its own log after a usage query. Only allow that
    // exact relative link to a private regular file inside this profile.
    fn check_log_link(store: &Path, link: &Path, metadata: &fs::Metadata) -> Result<()> {
        if link != store.join("cli.log") || !owned(metadata) || metadata.nlink() != 1 {
            return Err(ISOLATION);
        }
        let target = fs::read_link(link).map_err(|_| ISOLATION)?;
        let (stamp, sequence) = target
            .to_str()
            .and_then(|s| s.strip_prefix("log/cli-"))
            .and_then(|s| s.strip_suffix(".log"))
            .and_then(|s| s.split_once('_'))
            .ok_or(ISOLATION)?;
        let numeric = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
        if !numeric(stamp) || !numeric(sequence) || !private_dir(&store.join("log"))? {
            return Err(ISOLATION);
        }
        let file = store
            .join(target)
            .symlink_metadata()
            .map_err(|_| ISOLATION)?;
        if !private_file(&file) || file.mode() & 0o7777 != 0o600 {
            return Err(ISOLATION);
        }
        Ok(())
    }

    fn check_cli_home(home: &Path) -> Result<()> {
        // Reject a redirected CLI store before handing it to agy. Inspect
        // only directory entries and metadata, never credential contents.
        let base = home.join(".gemini");
        let store = base.join("antigravity-cli");
        for dir in [&base, &store] {
            if !private_dir(dir)? {
                return Err(ISOLATION);
            }
            for entry in dir.read_dir().map_err(|_| STORAGE)? {
                let path = entry.map_err(|_| STORAGE)?.path();
                let m = path.symlink_metadata().map_err(|_| STORAGE)?;
                if m.is_symlink() {
                    check_log_link(&store, &path, &m)?;
                } else if m.is_file() && m.nlink() != 1 {
                    return Err(ISOLATION);
                }
            }
        }
        // A unified session takes precedence even if a legacy login also
        // exists. Never accept the inactive file as proof of isolation.
        let unified = store
            .join("antigravity-oauth-token-unified-session")
            .try_exists()
            .map_err(|_| STORAGE)?
            || base
                .join("antigravity-unified-session")
                .try_exists()
                .map_err(|_| STORAGE)?;
        let active = if unified {
            "antigravity-oauth-token-unified"
        } else {
            "antigravity-oauth-token"
        };
        let m = store
            .join(active)
            .symlink_metadata()
            .map_err(|_| ISOLATION)?;
        if !private_file(&m) || m.len() == 0 {
            return Err(ISOLATION);
        }
        Ok(())
    }

    fn executable() -> Result<PathBuf> {
        let paths = if let Some(explicit) = env::var_os("AGY_PATH").filter(|p| !p.is_empty()) {
            vec![PathBuf::from(explicit)]
        } else {
            let mut paths: Vec<_> = agy_candidates().into_iter().map(PathBuf::from).collect();
            if let Some(search) = env::var_os("PATH") {
                paths.extend(env::split_paths(&search).map(|p| p.join("agy")));
            }
            paths
        };
        paths
            .into_iter()
            .filter(|p| p.is_absolute())
            .filter_map(|p| p.canonicalize().ok())
            .find(|p| {
                p.metadata()
                    .is_ok_and(|m| m.is_file() && m.mode() & 0o111 != 0 && m.mode() & 0o002 == 0)
            })
            .ok_or("missing_cli")
    }

    // One private HOME for all subcommands. GEMINI_HOME alone is ignored by
    // usage, and HOME alone leaves the shared macOS Keychain accessible.
    fn run(
        cli: &Path,
        home: &Path,
        args: &[&str],
        timeout: Duration,
    ) -> Result<(ExitStatus, String)> {
        const CAP: usize = 256 * 1024;
        let (mut rx, tx) = UnixStream::pair().map_err(|_| UNAVAILABLE)?;
        rx.set_nonblocking(true).map_err(|_| UNAVAILABLE)?;
        let mut cmd = Command::new(cli);
        cmd.args(args)
            .current_dir(home)
            .env_clear()
            .env("HOME", home)
            .env("PATH", "/usr/bin:/bin:/usr/sbin:/sbin")
            .env("LANG", "en_US.UTF-8")
            .env("NO_COLOR", "1")
            .env("AGY_CLI_FORCE_FILE_TOKEN_STORAGE", "1")
            .env("AGY_CLI_DISABLE_AUTO_UPDATE", "true")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .process_group(0);
        // Browser sign-in is owned by agy. Discard URLs, codes and diagnostics.
        if args != ["login"] {
            if args == ["login", "--status"] || args == ["--version"] {
                cmd.stderr(OwnedFd::from(tx.try_clone().map_err(|_| UNAVAILABLE)?));
            }
            cmd.stdout(OwnedFd::from(tx));
        }
        // SAFETY: umask is async-signal-safe and runs only in the child.
        unsafe {
            cmd.pre_exec(|| {
                libc::umask(0o077);
                Ok(())
            });
        }
        let mut child = cmd.spawn().map_err(|_| UNAVAILABLE)?;
        drop(cmd);
        let deadline = Instant::now() + timeout;
        let mut bytes = Vec::new();
        loop {
            let status = child.try_wait().map_err(|_| UNAVAILABLE)?;
            let read = (&mut rx)
                .take((CAP + 1 - bytes.len()) as u64)
                .read_to_end(&mut bytes);
            let invalid =
                bytes.len() > CAP || read.is_err_and(|e| e.kind() != ErrorKind::WouldBlock);
            if let Some(status) = status {
                if invalid {
                    return Err(UNAVAILABLE);
                }
                return Ok((status, String::from_utf8(bytes).map_err(|_| UNAVAILABLE)?));
            }
            if invalid || Instant::now() >= deadline {
                // SAFETY: the child leads a new process group, has not been
                // reaped, and the OS-supplied pid cannot be reassigned yet.
                let pid = child.id() as libc::pid_t;
                if pid > 1 {
                    unsafe {
                        libc::killpg(pid, libc::SIGKILL);
                    }
                }
                let _ = child.kill();
                let _ = child.wait();
                return Err(if invalid { UNAVAILABLE } else { "timeout" });
            }
            std::thread::sleep(Duration::from_millis(35));
        }
    }

    fn temporary_home(root: &Path) -> Result<tempfile::TempDir> {
        tempfile::Builder::new()
            .permissions(fs::Permissions::from_mode(0o700))
            .tempdir_in(root)
            .map_err(|_| STORAGE)
    }

    // The storage flag is not a public stability guarantee. Check both
    // commands in an empty home before trusting this installation.
    fn check_isolation(cli: &Path, root: &Path) -> Result<()> {
        let empty = temporary_home(root)?;
        let home = empty.path();
        let (status, version) = run(cli, home, &["--version"], CHECK)?;
        if !status.success() || !super::supports_status(&unstyled(&version)?) {
            return Err("unsupported_cli");
        }
        let (status, output) = run(cli, home, &["login", "--status"], CHECK)?;
        let message = unstyled(&output)?;
        if status.code() != Some(1)
            || !message.lines().any(signed_out)
            || message.lines().any(|l| l.trim().starts_with("Signed in"))
            || run(cli, home, &["usage", "--json"], CHECK)?.0.code() != Some(1)
        {
            return Err(ISOLATION);
        }
        Ok(())
    }

    // Opening agy can be expensive. Share the empty-home check across
    // refreshes, but never across a changed executable or an app restart.
    fn check_installation(cli: &Path, root: &Path) -> Result<()> {
        static VERIFIED: std::sync::Mutex<Option<(u64, u64, i64, i64)>> =
            std::sync::Mutex::new(None);
        let mut last = VERIFIED.lock().map_err(|_| ISOLATION)?;
        let m = cli.metadata().map_err(|_| "missing_cli")?;
        let key = (m.dev(), m.ino(), m.ctime(), m.ctime_nsec());
        if *last != Some(key) {
            check_isolation(cli, root)?;
            *last = Some(key);
        }
        Ok(())
    }

    fn digest(email: &str) -> Identity {
        Sha256::digest(email.to_ascii_lowercase().as_bytes()).into()
    }

    fn identity(cli: &Path, home: &Path) -> Result<String> {
        check_cli_home(home)?;
        let (status, output) = run(cli, home, &["login", "--status"], CHECK)?;
        if !status.success() {
            return Err("login_failed");
        }
        parse_email(&output)
    }

    fn verified_email(cli: &Path, home: &Path, expected: Identity) -> Result<String> {
        let email = identity(cli, home)?;
        if digest(&email) != expected {
            return Err(ISOLATION);
        }
        Ok(email)
    }

    pub fn email(root: &Path, id: &str) -> Result<String> {
        let home = slot(root, id)?;
        let expected = binding(&home)?.ok_or("login_failed")?;
        let cli = executable()?;
        check_installation(&cli, root)?;
        verified_email(&cli, &home, expected)
    }

    pub fn login(root: &Path, id: &str) -> Result<()> {
        let home = slot(root, id)?;
        if binding(&home)?.is_some() {
            return Err("busy");
        }
        let cli = executable()?;
        fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(root)
            .map_err(|_| STORAGE)?;
        private_dir(root)?;
        sign_in(&cli, root, &home)
    }

    fn sign_in(cli: &Path, root: &Path, home: &Path) -> Result<()> {
        check_isolation(cli, root)?;
        let pending = temporary_home(root)?;
        if !run(cli, pending.path(), &["login"], SIGN_IN)?.0.success() {
            return Err("login_failed");
        }
        // Detect accidental global registration even on a previously signed-out Mac.
        check_isolation(cli, root)?;
        let account = digest(&identity(cli, pending.path())?);
        if bindings(root)?
            .iter()
            .any(|(_, existing)| *existing == account)
        {
            return Err(ISOLATION);
        }
        fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .mode(0o600)
            .open(pending.path().join(BINDING))
            .and_then(|mut file| file.write_all(&account))
            .map_err(|_| STORAGE)?;
        match home.symlink_metadata() {
            Err(e) if e.kind() == ErrorKind::NotFound => (),
            Ok(_) => return Err("busy"),
            Err(_) => return Err(STORAGE),
        }
        fs::rename(pending.path(), home).map_err(|_| STORAGE)
    }

    fn query(cli: &Path, home: &Path, expected: Identity) -> Result<(String, String)> {
        verified_email(cli, home, expected)?;
        let (status, output) = run(cli, home, &["usage", "--json"], QUERY)?;
        if !status.success() {
            return Err(UNAVAILABLE);
        }
        // Usage omits account identity. Reject a changed login on either side.
        let email = verified_email(cli, home, expected)?;
        Ok((output, email))
    }

    pub fn fetch(root: &Path, id: &str) -> Option<ServiceStatus> {
        fetch_with(root, id, executable)
    }

    fn fetch_with(
        root: &Path,
        id: &str,
        resolve: impl FnOnce() -> Result<PathBuf>,
    ) -> Option<ServiceStatus> {
        if !valid_id(id) {
            return None;
        }
        let mut row = ServiceStatus::new(id, "Antigravity", State::Unavailable);
        row.source = "agy";
        let read = || {
            let home = slot(root, id)?;
            let Some(account) = binding(&home)? else {
                return Ok(None);
            };
            let cli = resolve()?;
            check_installation(&cli, root)?;
            query(&cli, &home, account).map(Some)
        };
        match read() {
            Ok(None) => return None,
            Ok(Some((output, email))) => match parse_agy_usage(&output) {
                Some((windows, _)) => {
                    row.state = State::Connected;
                    row.windows = windows;
                    row.google_email = Some(email);
                }
                None => row.state = State::Changed,
            },
            Err("login_failed" | ISOLATION | STORAGE) => row.state = State::Expired,
            Err(_) => {}
        }
        Some(row)
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use std::os::unix::fs::symlink;

        fn test_root() -> (tempfile::TempDir, PathBuf) {
            let dir = temporary_home(&env::temp_dir()).unwrap();
            let root = dir.path().canonicalize().unwrap();
            (dir, root)
        }

        // A local fixture only. Nothing invokes the real agy or changes PATH.
        fn fixture(root: &Path, name: &str) -> PathBuf {
            let cli = root.join(name);
            fs::write(&cli, r#"#!/bin/sh
set -eu
test "$HOME" = "$PWD"
test "$AGY_CLI_FORCE_FILE_TOKEN_STORAGE" = 1
test "$AGY_CLI_DISABLE_AUTO_UPDATE" = true
test -z "${CARGO_HOME-}${AGY_PATH-}${GEMINI_HOME-}"
case "$*" in
  --version) echo 'Antigravity CLI 1.5.30';;
  login)
    mkdir -p .gemini/antigravity-cli
    echo fixture > .gemini/antigravity-cli/antigravity-oauth-token
    basename "$0" > fixture-label;;
  'login --status')
    test -s fixture-label || { echo "Error: not signed in; run 'agy login' to sign in" >&2; exit 1; }
    echo "Signed in as $(cat fixture-label)@example.invalid (Google OAuth)." >&2;;
  'usage --json')
    test -s fixture-label || exit 1
    if test -e changed; then echo other > fixture-label; fi
    cd .gemini/antigravity-cli
    mkdir -p log
    : > log/cli-1234_5.log
    test -L cli.log || ln -s log/cli-1234_5.log cli.log
    echo '{"status":"SUCCESS","command":{"data":{"groups":[{"buckets":[{"id":"gemini-5h","remaining_fraction":0.75}]}]}}}';;
  *) exit 2;;
esac
"#).unwrap();
            fs::set_permissions(&cli, fs::Permissions::from_mode(0o700)).unwrap();
            cli
        }

        #[test]
        fn independent_slots_and_identity_checks() {
            let (_dir, root) = test_root();
            let first = fixture(&root, "first");
            let home = root.join("ag1");
            assert!(fetch_with(&root, "ag1", || panic!()).is_none());
            sign_in(&first, &root, &home).unwrap();
            assert_eq!(login(&root, "ag1"), Err("busy"));
            assert_eq!(sign_in(&first, &root, &root.join("ag2")), Err(ISOLATION));
            assert!(!root.join("ag2").exists());
            let second = fixture(&root, "second");
            sign_in(&second, &root, &root.join("ag2")).unwrap();
            let third = fixture(&root, "third");
            sign_in(&third, &root, &root.join("ag3")).unwrap();
            assert_eq!(next_id(&root).unwrap(), "ag4");
            let fourth = fixture(&root, "fourth");
            sign_in(&fourth, &root, &root.join("ag10")).unwrap();
            assert_eq!(connected(&root).unwrap(), ["ag1", "ag2", "ag3", "ag10"]);
            assert_eq!(sign_in(&fourth, &root, &root.join("ag11")), Err(ISOLATION));
            let fetch_one = || fetch_with(&root, "ag1", || Ok(first.clone())).unwrap();
            let first_row = fetch_one();
            assert_eq!(first_row.state, State::Connected);
            assert_eq!(first_row.windows[0].used_percent, 25.);
            assert_eq!(first_row.source, "agy");
            assert!(first_row.google_email.as_deref() == Some("first@example.invalid"));
            assert_eq!(first_row.label, "Antigravity");
            assert!(fetch_one().has_numbers());
            fs::write(home.join("changed"), "").unwrap();
            let changed = fetch_one();
            assert_eq!(changed.state, State::Expired);
            assert!(changed.windows.is_empty());
            assert!(changed.google_email.is_none());
            disconnect(&root, "ag1").unwrap();
            assert_eq!(connected(&root).unwrap(), ["ag2", "ag3", "ag10"]);
            assert_eq!(next_id(&root).unwrap(), "ag1");
            assert_eq!(
                fetch_with(&root, "ag2", || Ok(first)).unwrap().state,
                State::Connected
            );
        }

        #[test]
        fn dynamic_slots_use_canonical_nonzero_ids_and_skip_existing_paths() {
            for id in ["ag1", "ag70", "ag18446744073709551615"] {
                assert!(valid_id(id));
            }
            for id in [
                "",
                "ag",
                "AG1",
                "ag0",
                "ag01",
                "ag+1",
                "ag-1",
                "ag1/",
                "ag2\n",
                "ag３",
                "ag18446744073709551616",
            ] {
                assert!(!valid_id(id));
            }
            let (_dir, root) = test_root();
            assert!(connected(&root.join("new")).unwrap().is_empty());
            assert_eq!(next_id(&root.join("new")).unwrap(), "ag1");
            fs::write(root.join("ag1"), b"occupied").unwrap();
            symlink("missing", root.join("ag2")).unwrap();
            fs::create_dir(root.join("ag3")).unwrap();
            assert!(connected(&root).unwrap().is_empty());
            assert_eq!(next_id(&root).unwrap(), "ag4");
            assert_eq!(next_id(&root.join("ag2")), Err(STORAGE));
        }

        #[test]
        fn only_the_private_rotating_cli_log_may_be_linked() {
            let (_dir, root) = test_root();
            let store = root.join(".gemini/antigravity-cli");
            let log = store.join("log");
            let target = log.join("cli-1234_5.log");
            let link = store.join("cli.log");
            fs::DirBuilder::new()
                .recursive(true)
                .mode(0o700)
                .create(&log)
                .unwrap();
            for path in [store.join("antigravity-oauth-token"), target.clone()] {
                fs::write(&path, b"fixture").unwrap();
                fs::set_permissions(path, fs::Permissions::from_mode(0o600)).unwrap();
            }
            for dest in [
                "../log/cli-1234_5.log",
                "log/../log/cli-1234_5.log",
                "log/cli-1234_missing.log",
                "log/cli-1234_6.log",
                "antigravity-oauth-token",
            ] {
                symlink(dest, &link).unwrap();
                assert!(check_cli_home(&root).is_err());
                fs::remove_file(&link).unwrap();
            }
            symlink(&target, &link).unwrap();
            assert!(check_cli_home(&root).is_err());
            fs::remove_file(&link).unwrap();
            symlink("log/cli-1234_5.log", &link).unwrap();
            assert!(check_cli_home(&root).is_ok());
            fs::set_permissions(&target, fs::Permissions::from_mode(0o644)).unwrap();
            assert!(check_cli_home(&root).is_err());
            fs::set_permissions(&target, fs::Permissions::from_mode(0o600)).unwrap();
            fs::hard_link(&target, root.join("second")).unwrap();
            assert!(check_cli_home(&root).is_err());
            fs::remove_file(root.join("second")).unwrap();
            fs::rename(&log, root.join("other")).unwrap();
            symlink(root.join("other"), &log).unwrap();
            assert!(check_cli_home(&root).is_err());
        }

        #[test]
        fn shared_fallback_and_inconclusive_status_fail_closed() {
            let (_dir, root) = test_root();
            let cli = fixture(&root, "fallback");
            fs::write(&cli, "#!/bin/sh\necho 1.5.30\n").unwrap();
            assert_eq!(check_isolation(&cli, &root), Err(ISOLATION));
            fs::write(&cli, "#!/bin/sh\nif test \"$1\" = --version; then echo 1.6.1; else echo 'Error: unavailable' >&2; exit 1; fi\n").unwrap();
            assert_eq!(check_isolation(&cli, &root), Err(ISOLATION));
            assert_eq!(parse_email("Signed in (Google OAuth)."), Err(ISOLATION));
            let msg = "Signed in as test@example.invalid (Google OAuth).";
            assert_eq!(parse_email(&format!("{msg}\n{msg}")), Err(ISOLATION));
            assert_eq!(
                parse_email(&format!("\x1b[1;32m{msg}\x1b[0m")),
                parse_email(msg)
            );
            assert_eq!(parse_email(&format!("\x1b[2J{msg}")), Err(ISOLATION));
            assert_eq!(
                parse_email(&format!("Error: not signed in\n{msg}")),
                Err(ISOLATION)
            );
            assert!(!super::super::supports_status("agy 1.5.27"));
            assert!(super::super::supports_status("1.5.28"));
            assert!(super::super::supports_status("Antigravity CLI 1.6.1"));
        }

        #[test]
        fn malformed_slot_does_not_block_another_or_get_deleted() {
            let (_dir, root) = test_root();
            let broken = root.join("ag1");
            fs::DirBuilder::new().mode(0o700).create(&broken).unwrap();
            fs::write(broken.join(BINDING), b"short").unwrap();
            let cli = fixture(&root, "independent");
            sign_in(&cli, &root, &root.join("ag2")).unwrap();
            assert_eq!(connected(&root).unwrap(), ["ag2"]);
            assert_eq!(disconnect(&root, "ag1"), Err(STORAGE));
            disconnect(&root, "ag2").unwrap();
            assert!(connected(&root).unwrap().is_empty());
            assert!(broken.join(BINDING).exists());
        }

        #[test]
        fn requires_private_store_and_respects_unified_selection() {
            let (_dir, root) = test_root();
            let dir = root.join(".gemini/antigravity-cli");
            fs::DirBuilder::new()
                .recursive(true)
                .mode(0o700)
                .create(&dir)
                .unwrap();
            let legacy = dir.join("antigravity-oauth-token");
            let unified = dir.join("antigravity-oauth-token-unified");
            let marker = dir.join("antigravity-oauth-token-unified-session");
            assert!(check_cli_home(&root).is_err());
            fs::File::create(&legacy).unwrap();
            fs::set_permissions(&legacy, fs::Permissions::from_mode(0o600)).unwrap();
            assert!(check_cli_home(&root).is_err());
            fs::write(&legacy, b"fixture").unwrap();
            assert!(check_cli_home(&root).is_ok());
            fs::write(marker, b"").unwrap();
            assert!(check_cli_home(&root).is_err());
            fs::write(&unified, b"fixture").unwrap();
            fs::set_permissions(&unified, fs::Permissions::from_mode(0o644)).unwrap();
            assert!(check_cli_home(&root).is_err());
            fs::set_permissions(&unified, fs::Permissions::from_mode(0o600)).unwrap();
            assert!(check_cli_home(&root).is_ok());
            fs::hard_link(&unified, root.join("hardlink")).unwrap();
            assert!(check_cli_home(&root).is_err());
            fs::remove_file(&unified).unwrap();
            symlink(&legacy, &unified).unwrap();
            assert!(check_cli_home(&root).is_err());
        }

        #[test]
        fn refuses_traversal_and_links() {
            let (_dir, root) = test_root();
            let outside = temporary_home(&root).unwrap();
            let link = root.join("ag1");
            symlink(outside.path(), &link).unwrap();
            assert_eq!(disconnect(&root, "../ag1"), Err("invalid_slot"));
            assert_eq!(disconnect(&root, "ag1"), Err(STORAGE));
            assert_eq!(connected(&link), Err(STORAGE));
            assert!(outside.path().exists());
            let home = temporary_home(&root).unwrap();
            symlink(outside.path(), home.path().join(".gemini")).unwrap();
            assert!(check_cli_home(home.path()).is_err());
            symlink(&link, home.path().join(BINDING)).unwrap();
            assert_eq!(binding(home.path()), Err(STORAGE));
        }

        #[test]
        fn slow_child_is_stopped() {
            let (_dir, root) = test_root();
            let cli = fixture(&root, "slow");
            fs::write(&cli, "#!/bin/sh\nexec sleep 5\n").unwrap();
            assert_eq!(
                run(&cli, &root, &[], Duration::from_millis(60)),
                Err("timeout")
            );
        }
    }
}
