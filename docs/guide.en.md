# AI Usage Meter guide

[Back to the project](../README_EN.md) · [中文](guide.zh-CN.md)

This guide follows main. Seven-day history, configurable alert thresholds and recovery notifications are not in v0.10.1.

## Install

Grab the latest from [Releases](https://github.com/TTNAN/ai-usage-meter/releases/latest) — it has the macOS `.dmg`, the Windows `.exe` and `.msi`, and the Linux `.deb` and `.AppImage`:

| Platform | File | Notes |
| --- | --- | --- |
| macOS (Apple silicon + Intel) | `.dmg` | Drag to Applications. Not notarised yet: right-click → Open the first time, or run the command below |
| Windows 10 / 11 | `.exe` or `.msi` | Per-user install, no admin needed |
| Linux x64 (Ubuntu / Debian) | `.deb` or `.AppImage` | Needs `libwebkit2gtk-4.1` and an AppIndicator extension for the tray (Ubuntu ships it; stock GNOME needs the AppIndicator extension) |

```bash
xattr -cr "/Applications/AI Usage Meter.app"
```

> [!TIP]
> The app is not notarised yet, so if macOS blocks the first launch, right-click → Open (or run the command above) once and it opens normally from then on.
>
> Linux: install the `.deb` with `sudo apt install ./AI.Usage.Meter_<version>_amd64.deb`, or `chmod +x` the `.AppImage` and run it (AppImage needs FUSE, or use `--appimage-extract-and-run`). A Wayland session grants no global shortcut and lets no app place its own window, so neither the shortcut nor edge tucking is available there — Settings says so.

Then sign in to whichever tools you use (the rest just show "Not connected"):

| Service | Easiest | Also works |
| --- | --- | --- |
| Claude | Click "Sign in" on the Claude row (or Settings → Claude account) and sign in to claude.ai | Picked up automatically if [Claude Code](https://docs.anthropic.com/en/docs/claude-code) is signed in |
| ChatGPT (shared with Codex) | Open Codex in the [ChatGPT desktop app](https://openai.com/chatgpt/download/) and sign in | [Codex CLI](https://github.com/openai/codex) `codex login` |
| Grok | Click "Sign in" on the Grok row (or Settings → Grok account) and sign in to grok.com | Picked up automatically if [Grok Build](https://docs.x.ai/build/overview) is signed in |
| Antigravity | Open [Google Antigravity](https://antigravity.google/) and sign in with your Google account | Without Antigravity installed or signed in, your [Gemini CLI](https://github.com/google-gemini/gemini-cli) login is read instead (run `gemini` once); Settings can pin the source |
| GitHub Copilot | Run `gh auth login` (GitHub CLI) | Picked up automatically if you've signed in with the Copilot CLI |

> Claude on the web, desktop, mobile and Claude Code share one usage pool, and Grok's web app, mobile apps and Grok Build share one weekly pool, so any of them shows the same number. If Google sign-in is blocked in the sign-in window, use email instead.
>
> On the Gemini CLI fallback, a Gemini CLI signed in with an API key or Vertex AI has no quota endpoint; the row says so and points at a Google-account sign-in. Copilot reads the Copilot subscription on your GitHub account (individual or business), and says so when the subscription has ended.

## Shortcuts

| Keys | Action |
| --- | --- |
| `⌘⇧U` / `Ctrl+Shift+U` | Global: show or put away the popover from any app (`⌘⇧A`, any combination you record — `⌘⌥K`, even `F1` — or off in Settings) |
| `⌘R` / `Ctrl R` | Refresh |
| `⌘,` | Settings |
| `Esc` | Close the popover (or tuck it back against the edge) |
| `⌘Q` / `Ctrl Q` | Quit |

## Screenshots

Real screenshots, demo data — click any of them for the full size.

<picture>
  <source media="(prefers-color-scheme: light)" srcset="hero-light.png" />
  <img src="hero.png" alt="The AI Usage Meter rings popover" width="880" />
</picture>

<table align="center">
  <tr>
    <td align="center" width="50%">
      <img src="dock-colors.png" alt="The colours drawer open under the dock tray" width="420" />
      <br />
      <sub><b>Your colours</b> · the drawer opens right under the tray</sub>
    </td>
    <td align="center" width="50%">
      <img src="dock-fewer.png" alt="A three-service dock, narrowed to 496 px by itself" width="420" />
      <br />
      <sub><b>Three services</b> · the panel narrows to 496 px by itself</sub>
    </td>
  </tr>
  <tr>
    <td align="center" width="50%">
      <img src="update-notice.png" alt="The new-version pill and the update link on an API-changed row" width="420" />
      <br />
      <sub><b>Update notice</b> · a quiet pill, and a direct link to the fix</sub>
    </td>
    <td align="center" width="50%">
      <img src="modes-used.png" alt="Used mode in the rings view and in the dock view" width="420" />
      <br />
      <sub><b>Used / Left</b> · one click flips both views, trends follow</sub>
    </td>
  </tr>
  <tr>
    <td align="center" colspan="2">
      <img src="states.png" alt="Chinese UI, service colours, first run and light mode" width="880" />
      <br />
      <sub><b>Chinese UI · service colours · first run · light mode</b></sub>
    </td>
  </tr>
</table>

## How it works

None of these services offers a public "subscription quota" API, so AI Usage Meter reads the same endpoints their own apps use: either with the login their CLI / desktop app already saved on your machine, or with the web account you sign in to inside the app.

| Service | Endpoint | Credential | Polling |
| --- | --- | --- | --- |
| Claude | `GET api.anthropic.com/api/oauth/usage`; per-model weekly limits (such as the Fable weekly limit on Max and Ultra) are read from the `kind: weekly_scoped` entries in `limits[]`, which win over the legacy keys | macOS Keychain `Claude Code-credentials`, or `~/.claude/.credentials.json` | 5 min |
| ChatGPT (shared with Codex) | `GET chatgpt.com/backend-api/wham/usage`; if no login is readable or the request fails, the limits recorded in your newest session under `~/.codex/sessions`. Windows are named by their length (≈5 hours / 7 days / 30 days), not their position; `limit_reached` / `allowed: false` shows as "Limit reached" | `~/.codex/auth.json` (shared by the ChatGPT app and Codex CLI, `$CODEX_HOME` respected) | 1 min |
| Grok | `GET cli-chat-proxy.grok.com/v1/billing` | `~/.grok/auth.json` (`$GROK_HOME` respected) | 5 min |
| Antigravity | First the official `agy usage --json` (Antigravity CLI 1.5.22+; starts no conversation, spends no quota), reading `remaining_fraction` / `reset_time` from `command.data.groups[].buckets[]`. When `agy` is missing, too old, signed out or unreadable, the reverse-engineered route: `POST cloudcode-pa.googleapis.com/v1internal:loadCodeAssist` (`ideType: ANTIGRAVITY`) for the project and plan, `POST (daily-)cloudcode-pa.googleapis.com/v1internal:retrieveUserQuotaSummary` for the remaining fraction of both pools (Gemini models, Claude/GPT models), 5-hour and weekly; `:fetchAvailableModels` (per model) when the summary can't be read | `agy`: PATH, `~/.local/bin/agy`, `%LOCALAPPDATA%\agy\bin\agy.exe`, Homebrew, or `$AGY_PATH`; the CLI keeps its own sign-in and this app never sees a token. Fallback: Antigravity's own `state.vscdb` (macOS `~/Library/Application Support/Antigravity/User/globalStorage/`, Windows `%APPDATA%\Antigravity\…`, Linux `~/.config/Antigravity/…`), opened read-only; only an unexpired access token is used | 5 min |
| Antigravity → Gemini CLI fallback | `POST cloudcode-pa.googleapis.com/v1internal:loadCodeAssist` for the plan, `:retrieveUserQuota` for each model's remaining allowance; an expired token asks you to run `gemini` once; with Settings → Renew Gemini CLI login on, it is renewed with `POST oauth2.googleapis.com/token` and the call retried once | `~/.gemini/oauth_creds.json` (`$GEMINI_HOME` respected) | 5 min |
| GitHub Copilot | `GET api.github.com/copilot_internal/user` | GitHub OAuth token: `$GH_TOKEN` / `$GITHUB_TOKEN`, `gh`'s `hosts.yml`, the Copilot CLI's `hosts.json`, falling back to `gh auth token` | 5 min |
| Claude web account | `GET claude.ai/api/organizations/{org}/usage` | the claude.ai session from the in-app sign-in window | 3 min |
| Grok web account | the `GetGrokCreditsConfig` call grok.com's own usage page makes | the grok.com session from the in-app sign-in window | 5 min |

Web-account requests run in a hidden window, on the service's own page (just like opening its usage page in a browser), and the result is handed back to the app. Session cookies stay in the app's own browser storage: never read out, copied or sent anywhere else. Click "Signed in" in Settings to sign out and clear them.

> [!NOTE]
> Since July 2026 the Codex app is part of the ChatGPT desktop app, so the row is called ChatGPT. Per the OpenAI Help Center (article 20001625), from December 2026 Plus, Pro and Business plans **share one token-measured allowance across ChatGPT and Codex** (Instant chat doesn't count), and this row is that shared allowance. OpenAI publishes percentages only, no token totals, so that is all this row shows.
>
> The Antigravity row reads the two pools on Antigravity's own Model Quota screen, through endpoints that are just as unofficial and were implemented from other open-source projects' reverse-engineering notes. A window that comes back without a remaining fraction is left out — never shown as full or as used up.
>
> For Claude and Grok, both a CLI login and a web account work. With both, the CLI is used first and the web account fills in when it can't answer.

## Privacy

- Usage queries go directly to providers. In-app web sign-ins use local WebView session storage. Version checks contact GitHub.
- CLI login renewal is off by default. Opting in via Settings or `AI_USAGE_METER_CODEX_RENEW=1` / `AI_USAGE_METER_GEMINI_RENEW=1` allows renewed credentials to be saved to `~/.codex/auth.json` / `~/.gemini/oauth_creds.json` respectively.
- Gemini CLI renewals (off unless you turn on the switch above) use Gemini CLI's own OAuth client. It belongs to the CLI, not to this project, so this repository does not carry it: the pair is read from the `@google/gemini-cli` package installed on your machine (or from `oauth_creds.json` when it names one), and `GEMINI_CLI_OAUTH_CLIENT_ID` / `GEMINI_CLI_OAUTH_CLIENT_SECRET` override it. When neither is found the row asks you to sign in again instead of guessing.
- The usage trend lives in this app's own `localStorage` and never touches the network.
- No servers, no analytics, no telemetry. A few thousand lines — read [`src-tauri/crates/ai-usage-core/src/providers/`](../src-tauri/crates/ai-usage-core/src/providers) and [`web.rs`](../src-tauri/src/web.rs).

## Caveats

These are unofficial, internal endpoints and can change at any time. If one does, the row says which: "can't reach it" when the request fails, "API changed" when the service's answer no longer parses. Either way it never shows a wrong number; each service's own settings page is the source of truth. Low-frequency read-only polling is low risk and there are no public reports of bans from it, but we can't promise there never will be.

## Contributing

You can work on the UI without Rust: serve `src/` with any static server and it runs as a preview with demo data.

```bash
python3 -m http.server -d src 8000
# http://localhost:8000/                     demo data (with trends and ETAs)
# http://localhost:8000/?view=dock           the dock view, five tiles
# http://localhost:8000/?view=dock&colors=1  the dock view with the colours drawer open
# http://localhost:8000/?view=dock&state=three&hide=1   a three-service dock
# http://localhost:8000/?state=trend         the rings view, to look at the sparklines and ETAs
# http://localhost:8000/?state=empty          first run
# http://localhost:8000/?state=mixed          mixed (not connected / expired)
# http://localhost:8000/?state=down           two unreachable (timed out / HTTP 502)
# http://localhost:8000/?state=changed        a changed API (Grok's answer no longer parses)
# http://localhost:8000/?state=four           four connected (four rings)
# http://localhost:8000/?view=settings        settings
# add &wayland=1 to preview the greyed-out edge switch of a Wayland session
# add &lang=zh or &lang=en to force the UI language
```

The desktop app needs Rust stable:

```bash
cargo install tauri-cli --version "^2"
cargo tauri dev                    # develop
cargo tauri build                  # package
AI_USAGE_METER_MOCK=1 cargo tauri dev   # run with demo data
```

On Linux, install the system libraries first (Ubuntu / Debian):

```bash
sudo apt install libwebkit2gtk-4.1-dev build-essential curl wget file \
  libxdo-dev libssl-dev libayatana-appindicator3-dev librsvg2-dev
cargo tauri build --bundles deb,appimage   # Linux ships these two (rpm needs rpmbuild)
```

The backend comes in two pieces: what is this app's alone in `src-tauri/src/` (tray, window, commands, poller, web sign-in), and the Tauri-free core in `src-tauri/crates/ai-usage-core/` (the five providers, low-quota rules, the tray icon, the edge maths). Both views share the one backend, and the window takes its size from the page (`set_window_size`), which is how the rings popover and the dock bar live in the same native window.

```bash
cd src-tauri/crates/ai-usage-core && cargo test   # core unit tests
cd src-tauri && cargo test                        # app layer (needs Tauri's system deps)
```

Want another service (Cursor, Windsurf…)? Open an [issue](https://github.com/TTNAN/ai-usage-meter/issues) or a PR — each service is a single file under `ai-usage-core/src/providers/`.
