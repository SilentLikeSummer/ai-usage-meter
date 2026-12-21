<div align="center">

<img src="assets/icons/app-icon-512.png" width="112" alt="AI Usage Meter" />

# AI Usage Meter

**See how much AI quota you have left and when it resets, right from your menu bar or system tray.**

[**Download the latest release**](https://github.com/TTNAN/ai-usage-meter/releases/latest) · [Try the demo](https://usage.pvf.cc/#demo) · [User guide](docs/guide.en.md) · [中文](README.md)

[![Build](https://github.com/TTNAN/ai-usage-meter/actions/workflows/build.yml/badge.svg)](https://github.com/TTNAN/ai-usage-meter/actions/workflows/build.yml)
[![Release](https://img.shields.io/github/v/release/TTNAN/ai-usage-meter?color=6e9bff)](https://github.com/TTNAN/ai-usage-meter/releases/latest)
![Platforms](https://img.shields.io/badge/macOS%20%7C%20Windows%20%7C%20Linux-111?logo=tauri&logoColor=white)
[![License](https://img.shields.io/badge/license-GPL--3.0--or--later-b38cff)](./LICENSE)

<picture>
  <source media="(prefers-color-scheme: light)" srcset="docs/dock-light.png" />
  <img src="docs/dock.png" alt="The dock view: five brand squircles, the names, status chips and the colours drawer" width="880" />
</picture>

</div>

## Choose which services to check

Use **Settings** to select the services and signed-in Antigravity profiles you want to see. Unchecking a service removes it from Rings, Dock and alerts. Startup, scheduled and manual quota checks skip it. A request already in flight may finish, and its result is discarded. Re-enable the service to resume with the saved login and history.

The selection stays on this device. **Hide disconnected services** only changes visibility. Turning off Claude leaves the Claude/GPT allowance inside Antigravity visible.

## Additional Antigravity accounts on macOS

This branch keeps all five services and lets you add and remove Google sign-ins as needed. [Build this branch](docs/guide.en.md) for this feature. The release and update links still point to the upstream project.

1. Install a compatible [Antigravity CLI](https://antigravity.google/docs/getting-started/?tab=cli) version 1.5.28 or later. Set `AGY_PATH` to its absolute executable path if needed.
2. Choose **Settings → Additional Antigravity accounts → Add account** for each distinct account. Existing profiles keep their sign-ins. Settings and the main panel display the full Google email address after verification.
3. In Rings, hover over a countdown to see the reset time. Check the time of the last reading in Settings. Scroll horizontally in Dock to see more than five services.

Each signed-in profile uses the official CLI to check quota every five minutes. Manual refreshes are limited to once per 20 seconds. No model prompts are sent. For independent sign-ins only, uncheck **Follow local Antigravity** in Settings. Add the Google account previously used by the desktop client through **Add account**. Future account changes in your desktop client leave these sign-ins alone. Turning local tracking back on can show the same allowance twice.

The CLI stores each login in a separate local directory. The meter records an identity digest and checks it before and after quota reads. Isolation depends on the CLI version. Readings that fail verification are rejected. Choose **Remove** and confirm to clear the selected profile’s local login and usage history. Addresses stay in memory and are excluded from saved meter history. After a restart, disabled profiles show the service name alone until enabled and verified again. Check for visible addresses before sharing your screen. Google account grants and the original providers’ credential handling remain unchanged.

## Quick start

1. Open **Assets** on the [latest release](https://github.com/TTNAN/ai-usage-meter/releases/latest) and choose an installer.
2. Sign in to the services you use, launch AI Usage Meter and click the five coloured bars in your menu bar or tray.
3. Press `⌘ Shift U` or `Ctrl Shift U` to check again. Turn on **Hide disconnected services** in Settings for a shorter list.

| System | Installer | Notes |
| --- | --- | --- |
| Windows 10 / 11 x64 | `.exe` or `.msi` | Double-click to install |
| macOS · Apple silicon or Intel | `.dmg` | Drag to Applications. The app is not yet notarized |
| Linux x64 | `.deb` or `.AppImage` | Global shortcuts and edge docking are unavailable on Wayland |

## Connect your services

| Service | Sign in |
| --- | --- |
| Claude | Sign in to claude.ai in the app or use an existing Claude Code session |
| ChatGPT / Codex | Sign in to Codex in the ChatGPT desktop app or run `codex login` |
| Grok | Sign in to grok.com in the app or use an existing Grok Build session |
| Antigravity | Sign in to Antigravity or use Gemini CLI with a Google account |
| GitHub Copilot | Run `gh auth login` or use an existing Copilot CLI session |

## Which limit will you hit first?

You might have 80% left for the week but just 4% left in your current five-hour window. Open **Rings** to compare both reset times. In **Dock**, click the label under a service to pin the window you want to watch.

- **Spot a trend.** A small chart tracks recent usage. If you might run out before the next reset, the app estimates when.
- **Get a warning.** A desktop notification tells you when your quota runs low, even with the panel closed.
- **Choose your view.** Switch between used and remaining quota, change the theme or pick a colour for each service.

> **Version note** · These features are on the main branch and are absent from v0.10.1. Choose a 10%, 15% or 25% warning threshold and opt in to recovery notifications. **Settings → Data and trends** shows the source and age of each reading. Optional seven-day history stores the lowest observed balance per window each day on this device. It starts off and clears when disabled.

## Where does my data go?

The app queries providers directly and keeps usage history on your device. Update checks contact GitHub. Optional Codex and Gemini CLI renewal writes refreshed credentials to local files. Both switches default to off. Some interfaces may change, so check the provider's own page if readings disagree.

[Installation, troubleshooting, screenshots, shortcuts and development](docs/guide.en.md) · [Report an issue](https://github.com/TTNAN/ai-usage-meter/issues)

## Roadmap

- [ ] More services, including Cursor and Windsurf
- [ ] macOS signing and notarization

## Thanks

- [@Litx4i](https://x.com/Litx4i/status/2123400444458488080) — the original idea
- [Quota](https://github.com/josephbergvinson/quota) — the reuse-the-CLI-login approach

If it saved you from one "limit reached" surprise, a ⭐️ helps it keep getting better.

## Buy me a coffee

If this project saved you some time, a coffee is always appreciated. ☕

| WeChat Pay |
| -------- |
| <img src="assets/wechat-pay.png" width="220" alt="WeChat Pay tip code"> |

## License and trademarks

This project is licensed under the [GPL-3.0 or later](./LICENSE) (SPDX: `GPL-3.0-or-later`). Versions up to and including v0.9.1 were released under the MIT License, and those releases remain available under MIT; code from v0.9.2 on is GPL-3.0-or-later. Brand marks and third-party icons are not covered by this project's license and keep their own terms (below).

Claude is a trademark of Anthropic; OpenAI / ChatGPT / Codex are trademarks of OpenAI; Grok / xAI are trademarks of xAI; Antigravity / Gemini / Google are trademarks of Google; GitHub Copilot is a trademark of GitHub. Brand marks only identify each service and imply no endorsement: Antigravity uses Google's official full-colour icon (antigravity.google press assets, `antigravity-icon__full-color.svg`), Copilot uses `copilot-24.svg` from GitHub's Primer Octicons, and the rest are listed in the icon notes. Screenshots use demo data.
