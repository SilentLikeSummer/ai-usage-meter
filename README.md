<div align="center">

<img src="assets/icons/app-icon-512.png" width="112" alt="AI Usage Meter" />

# AI Usage Meter

**还剩多少额度，什么时候重置？在菜单栏或系统托盘看一眼就知道。**

[**下载稳定版**](https://github.com/TTNAN/ai-usage-meter/releases/latest) · [试用交互演示](https://usage.pvf.cc/#demo) · [使用指南](docs/guide.zh-CN.md) · [English](README_EN.md)

[![Build](https://github.com/TTNAN/ai-usage-meter/actions/workflows/build.yml/badge.svg)](https://github.com/TTNAN/ai-usage-meter/actions/workflows/build.yml)
[![Release](https://img.shields.io/github/v/release/TTNAN/ai-usage-meter?color=6e9bff)](https://github.com/TTNAN/ai-usage-meter/releases/latest)
![Platforms](https://img.shields.io/badge/macOS%20%7C%20Windows%20%7C%20Linux-111?logo=tauri&logoColor=white)
[![License](https://img.shields.io/badge/license-GPL--3.0--or--later-b38cff)](./LICENSE)

<picture>
  <source media="(prefers-color-scheme: light)" srcset="docs/dock-light.png" />
  <img src="docs/dock.png" alt="Dock 视图：五块品牌色圆角格、服务名、状态胶囊与配色抽屉" width="880" />
</picture>

</div>

## 选择要查询的服务

在 **设置 → 显示与查询服务** 中勾选要查看的服务。取消勾选后，环图、Dock 和提醒会跳过该服务。启动、定时轮询和手动刷新也会跳过它。已发出的请求可能先完成，结果会被丢弃。登录和历史记录保留，重新勾选即可恢复。登录的独立 Antigravity 账号可以分别选择。

这个选择只保存在本机。**隐藏未连接服务** 是另一项显示设置，仍会检查未连接或登录过期的服务。停用独立的 Claude 服务不会隐藏 Antigravity 内部的 Claude/GPT 额度。

## macOS 独立 Antigravity 账号

这个分支保留原有五项服务，可按需添加和移除独立 Google 账号，没有三个账号的限制。要使用这项功能，请按[开发指南](docs/guide.zh-CN.md#参与开发)从此分支构建。下方的稳定版和应用更新链接仍指向上游项目。

1. 安装 [Antigravity CLI](https://antigravity.google/docs/getting-started/?tab=cli) 1.5.28 或更高的兼容版本。应用会查找常见安装位置，也可用 `AGY_PATH` 指定可执行文件的绝对路径。
2. 打开 **设置 → 独立 Antigravity 账号 → 添加账号**。每次选择一个不同的 Google 账号。旧版已登录的账号会保留。账号验证成功后，设置与主面板显示完整的 Google 邮箱。
3. 在环图里查看每个账号的 5 小时和周额度，将指针停在倒计时上可看重置时间。**数据与趋势**显示最近一次读数的时间。Dock 超过五项时可横向滚动。

已登录的独立账号每五分钟查询一次，手动刷新有 20 秒间隔。独立账号只调用官方 CLI，不发送模型提示词。如需完全独立登录，请在 **设置 → 显示与查询服务** 中取消勾选 **跟随本机 Antigravity**，再通过 **添加账号** 登录原来跟随本机的 Google 账号。以后切换本机客户端不会改变这些独立登录。重新勾选后会另外显示本机账号，同一账号的额度不能重复相加。

每份独立登录都有单独的本地目录。凭据由 CLI 保管，应用保存身份摘要并核对查询前后的登录身份。隔离依赖 CLI 版本，核验失败会停止使用该读数。点击 **移除 → 确认移除** 只清理选中账号的本地独立登录和额度历史，不撤销 Google 端授权。邮箱仅用于界面显示，不随用量记录保存。停用后重启不会为了显示邮箱访问账号，未核验时只显示服务名称。共享屏幕前请留意面板中的邮箱。原有五项服务的凭据读取及可选续期行为保持不变，详见[数据来源](docs/guide.zh-CN.md)。

## 快速开始

1. 在 [Releases](https://github.com/TTNAN/ai-usage-meter/releases/latest) 展开 **Assets**，按系统选择安装包。
2. 登录常用服务，打开 AI Usage Meter，点击菜单栏或托盘里的五色柱状图标。
3. 按 `⌘ Shift U` 或 `Ctrl Shift U` 随时查看。只想看已连接的服务？在设置里打开「隐藏未连接服务」。

| 系统 | 安装包 | 注意事项 |
| --- | --- | --- |
| Windows 10 / 11 x64 | `.exe` 或 `.msi` | 双击安装 |
| macOS · Apple 芯片或 Intel | `.dmg` | 拖入「应用程序」。当前版本尚未公证 |
| Linux x64 | `.deb` 或 `.AppImage` | Wayland 下不支持全局快捷键和贴边 |

## 支持哪些服务？

| 服务 | 如何连接 |
| --- | --- |
| Claude | 在应用内登录 claude.ai，或使用 Claude Code 已有登录 |
| ChatGPT / Codex | 在 ChatGPT 桌面版中登录 Codex，或运行 `codex login` |
| Grok | 在应用内登录 grok.com，或使用 Grok Build 已有登录 |
| Antigravity | 登录 Antigravity，也可使用以 Google 账号登录的 Gemini CLI |
| GitHub Copilot | 运行 `gh auth login`，或使用 Copilot CLI 已有登录 |

## 哪个额度会先用完？

假设 ChatGPT 本周还剩 80%，但当前 5 小时只剩 4%。打开**环图**，就能看到两个窗口各自的重置时间。切到 **Dock**，点服务下方的标签，就可以固定显示你关心的窗口。

- **看趋势** · 小折线展示近期用量。按当前速度可能在重置前耗尽时，应用会给出预计时间。
- **收提醒** · 额度偏低时收到系统通知，无需一直打开面板。
- **换视图** · 切换已用与剩余、深浅主题，或给每家服务指定颜色。

> **版本说明** · v0.10.1 尚不包含以下主分支功能。新版可选 10%、15% 或 25% 提醒阈值，并可开启恢复通知。「设置 → 数据与趋势」显示读数来源和更新时间。七天记录默认关闭，开启后仅在本机保存各窗口每天观测到的最低剩余百分比，关闭即清除。

## 数据留在哪里？

应用直连服务商查询额度，用量历史保存在本机。检查更新时会访问 GitHub。可选的 Codex 和 Gemini CLI 登录续期会将新凭证写回本机，默认关闭。部分接口可能变动，实际额度以服务商为准。

[安装与排障、截图、快捷键和开发指南](docs/guide.zh-CN.md) · [反馈问题](https://github.com/TTNAN/ai-usage-meter/issues)

## 路线图

- [ ] 支持 Cursor、Windsurf 等更多服务
- [ ] macOS 签名与公证

## 致谢

- [@Litx4i](https://x.com/Litx4i/status/2123400444458488080) — 灵感来源
- [Quota](https://github.com/josephbergvinson/quota) — 复用 CLI 登录状态的思路

如果它帮你省下了一次「额度用完」的打断，欢迎点个 ⭐️，这是让它继续变好的最大动力。

## 请我喝杯咖啡

如果这个项目帮你省了点时间，欢迎请我喝杯咖啡。☕

| 微信赞赏码 |
| -------- |
| <img src="assets/wechat-pay.png" width="220" alt="微信赞赏码"> |

## 许可证与商标

本项目以 [GPL-3.0 或更高版本](./LICENSE) 授权（SPDX：`GPL-3.0-or-later`）。v0.9.1 及之前的版本以 MIT 许可证发布，这些已发布的版本仍按 MIT 使用；从 v0.9.2 起的代码按 GPL-3.0-or-later。品牌商标和第三方图标不属于本项目的授权范围，沿用各自的条款（见下）。

Claude 是 Anthropic 的商标；OpenAI / ChatGPT / Codex 是 OpenAI 的商标；Grok / xAI 是 xAI 的商标；Antigravity / Gemini / Google 是 Google 的商标；GitHub Copilot 是 GitHub 的商标。品牌图标仅用于标识对应服务，不代表任何背书：Antigravity 用的是 Google 官方全彩图标（antigravity.google 新闻素材页 `antigravity-icon__full-color.svg`），Copilot 用的是 GitHub Primer Octicons 的 `copilot-24.svg`，其余见图标来源说明。截图使用演示数据。
