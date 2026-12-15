# AI Usage Meter 使用指南

[返回项目首页](../README.md) · [English](guide.en.md)

本文档跟随主分支。七天趋势、可选提醒阈值和恢复通知未包含在 v0.10.1 中。

## 安装

从 [Releases](https://github.com/TTNAN/ai-usage-meter/releases/latest) 下载最新版 —— macOS `.dmg`、Windows `.exe` 与 `.msi`、Linux `.deb` 与 `.AppImage` 都在里面：

| 平台 | 文件 | 说明 |
| --- | --- | --- |
| macOS（Apple 芯片 + Intel） | `.dmg` | 拖进「应用程序」。尚未公证，首次打开请右键 → 打开，或运行下方命令 |
| Windows 10 / 11 | `.exe` 或 `.msi` | 双击安装，无需管理员权限 |
| Linux x64（Ubuntu / Debian 系） | `.deb` 或 `.AppImage` | 需要 `libwebkit2gtk-4.1`，以及显示托盘的 AppIndicator 扩展（Ubuntu 自带；原版 GNOME 需装 AppIndicator 扩展） |

```bash
xattr -cr "/Applications/AI Usage Meter.app"
```

> [!TIP]
> 应用尚未公证，所以首次打开被 macOS 拦下时，右键 → 打开，或者运行上面这行命令即可；之后就能正常双击启动了。
>
> Linux：`.deb` 用 `sudo apt install ./AI.Usage.Meter_<版本>_amd64.deb` 安装；`.AppImage` 加 `chmod +x` 后直接运行（AppImage 需要 FUSE，或用 `--appimage-extract-and-run`）。Wayland 会话下没有全局快捷键，也不能贴边——这是 Wayland 的限制，应用会在设置里说明。

然后登录你在用的工具（用哪个登哪个，没登录的会显示「未连接」）：

| 服务 | 最简单的方式 | 也可以 |
| --- | --- | --- |
| Claude | 点 Claude 一行的「登录账号」（或 设置 → Claude 账号），登录 claude.ai | 已装 [Claude Code](https://docs.anthropic.com/en/docs/claude-code) 的话自动读取 |
| ChatGPT（Codex 额度） | 在 [ChatGPT 桌面版](https://openai.com/chatgpt/download/) 里打开 Codex 并登录 | [Codex CLI](https://github.com/openai/codex) `codex login` |
| Grok | 点 Grok 一行的「登录账号」（或 设置 → Grok 账号），登录 grok.com | 已装 [Grok Build](https://docs.x.ai/build/overview) 的话自动读取 |
| Antigravity | 打开 [Google Antigravity](https://antigravity.google/) 用 Google 账号登录 | 没装 / 没登录 Antigravity 时，自动改读 [Gemini CLI](https://github.com/google-gemini/gemini-cli) 的登录（运行一次 `gemini`）；设置里可固定数据源 |
| GitHub Copilot | 运行 `gh auth login`（GitHub CLI） | 已装 Copilot CLI 并用它登录过的话自动读取 |

> Claude 网页版、桌面版、手机版和 Claude Code 共用同一份额度；Grok 网页版、App 和 Grok Build 也共用同一个每周额度池。所以登录任意一处，看到的都是同一个数字。登录窗口里如果 Google 登录被拦截，换邮箱登录即可。
>
> 走 Gemini CLI 备用来源时，若 Gemini CLI 用 `gemini-api-key` 或 Vertex AI 方式登录，就没有可查的额度接口，这一行会说明原因，改用 Google 账号登录即可；Copilot 读取的是 GitHub 账号的 Copilot 订阅（个人版、商业版都行），订阅失效时会提示续订。

## 快捷键

| 按键 | 作用 |
| --- | --- |
| `⌘⇧U` / `Ctrl+Shift+U` | 全局快捷键：在任何应用里唤出或收起弹窗（设置里可换 `⌘⇧A`、录制任意组合键（`⌘⌥K`、`F1` 都行）或关掉；Wayland 会话不支持全局快捷键，会说明并保持关闭） |
| `⌘R` / `Ctrl R` | 刷新 |
| `⌘,` | 打开设置 |
| `Esc` | 收起弹窗（贴边时收回屏幕边缘） |
| `⌘Q` / `Ctrl Q` | 退出 |

## 界面展示

演示数据下的真实界面，点任意一张看大图。

<picture>
  <source media="(prefers-color-scheme: light)" srcset="hero-light.png" />
  <img src="hero.png" alt="AI Usage Meter 菜单栏弹窗（环图视图）" width="880" />
</picture>

<table align="center">
  <tr>
    <td align="center" width="50%">
      <img src="dock-colors.png" alt="Dock 视图里展开的服务配色抽屉" width="420" />
      <br />
      <sub><b>服务配色</b> · 点一下当场展开，颜色立刻跟着变</sub>
    </td>
    <td align="center" width="50%">
      <img src="dock-fewer.png" alt="只连三家时的 Dock 视图，自动收窄到 496px" width="420" />
      <br />
      <sub><b>只连三家</b> · 没连的服务不占位，面板收窄到 496px</sub>
    </td>
  </tr>
  <tr>
    <td align="center" width="50%">
      <img src="update-notice.png" alt="新版本提示，以及接口变动那一行的更新入口" width="420" />
      <br />
      <sub><b>更新提示</b> · 页脚安静的「有新版本可用」，接口变了直接给更新入口</sub>
    </td>
    <td align="center" width="50%">
      <img src="modes-used.png" alt="「已用」模式下的环图视图与 Dock 视图" width="420" />
      <br />
      <sub><b>已用 / 剩余</b> · 一键切换口径，走势和预计用完跟着走</sub>
    </td>
  </tr>
  <tr>
    <td align="center" colspan="2">
      <img src="states.png" alt="中文界面、服务配色、首次启动和浅色模式" width="880" />
      <br />
      <sub><b>中文界面 · 服务配色 · 首次启动 · 浅色模式</b></sub>
    </td>
  </tr>
</table>

## 工作原理

这几家目前都没有公开的「订阅额度」API，所以 AI Usage Meter 读取各家官方应用自己在用的接口：要么复用官方 CLI / 桌面版已保存在本机的登录，要么用你在应用里登录的网页账号。

| 服务 | 接口 | 凭证位置 | 轮询 |
| --- | --- | --- | --- |
| Claude | `GET api.anthropic.com/api/oauth/usage`；按模型的周额度（Max、Ultra 单独的 Fable 周额度等）读 `limits[]` 里 `kind: weekly_scoped` 的条目，有它时以它为准 | macOS 钥匙串 `Claude Code-credentials`，或 `~/.claude/.credentials.json` | 5 分钟 |
| ChatGPT（与 Codex 共用额度） | `GET chatgpt.com/backend-api/wham/usage`；读不到登录或请求失败时，改读 `~/.codex/sessions` 里最近一次会话记录的额度。窗口按时长识别（约 5 小时 / 7 天 / 30 天），不按返回顺序；`limit_reached` / `allowed: false` 时标明「额度已用尽」 | `~/.codex/auth.json`（ChatGPT 桌面版与 Codex CLI 共用，支持 `$CODEX_HOME`） | 1 分钟 |
| Grok | `GET cli-chat-proxy.grok.com/v1/billing` | `~/.grok/auth.json`（支持 `$GROK_HOME`） | 5 分钟 |
| Antigravity | 首选官方 `agy usage --json`（Antigravity CLI 1.5.22+，不开对话、不耗额度），读 `command.data.groups[].buckets[]` 的 `remaining_fraction` / `reset_time`；没装 `agy`、版本太旧、没登录或读不懂时，退回逆向接口：`POST cloudcode-pa.googleapis.com/v1internal:loadCodeAssist`（`ideType: ANTIGRAVITY`）取项目与档位，`POST (daily-)cloudcode-pa.googleapis.com/v1internal:retrieveUserQuotaSummary` 取两个额度池（Gemini 模型、Claude/GPT 模型）各自的 5 小时 / 本周剩余比例，读不到时退回 `:fetchAvailableModels` 的逐模型额度 | `agy`：PATH、`~/.local/bin/agy`、`%LOCALAPPDATA%\agy\bin\agy.exe`、Homebrew，可用 `$AGY_PATH` 指定，登录由 CLI 自己管，本应用不碰令牌；逆向接口：Antigravity 自己的 `state.vscdb`（macOS `~/Library/Application Support/Antigravity/User/globalStorage/`，Windows `%APPDATA%\Antigravity\…`，Linux `~/.config/Antigravity/…`），只读打开，只取未过期的访问令牌 | 5 分钟 |
| Antigravity → Gemini CLI 备用 | `POST cloudcode-pa.googleapis.com/v1internal:loadCodeAssist` 取档位，`:retrieveUserQuota` 取每个模型的剩余额度；令牌过期时提示运行一次 `gemini`；打开「设置 → 续期 Gemini CLI 登录」后，先 `POST oauth2.googleapis.com/token` 续期再重试一次 | `~/.gemini/oauth_creds.json`（支持 `$GEMINI_HOME`） | 5 分钟 |
| GitHub Copilot | `GET api.github.com/copilot_internal/user` | GitHub OAuth Token：`$GH_TOKEN` / `$GITHUB_TOKEN`、`gh` 的 `hosts.yml`、Copilot CLI 的 `hosts.json`，最后回退到 `gh auth token` | 5 分钟 |
| Claude 网页账号 | `GET claude.ai/api/organizations/{org}/usage` | 应用内登录窗口的 claude.ai 会话 | 3 分钟 |
| Grok 网页账号 | grok.com 用量页自己请求的 `GetGrokCreditsConfig` | 应用内登录窗口的 grok.com 会话 | 5 分钟 |

网页账号的请求在一个隐藏的窗口里、在对方网站自己的页面内发出（和你在浏览器里打开用量页一样），结果交回应用后显示。会话 cookie 只留在应用自己的浏览器存储里，不会被读出、复制或发往别处；在设置里点「已登录」即可退出并清除。

> [!NOTE]
> 2026 年 7 月起 Codex 桌面版并入了 ChatGPT 桌面版，所以这一行叫 ChatGPT。按 OpenAI 帮助中心的说明（文章 20001625），从 2026 年 12 月起 Plus / Pro / Business 的 ChatGPT 与 Codex **共用同一份按 token 计量的额度**（Instant 聊天不计入），所以这一行就是这份共用额度。OpenAI 只公开百分比、不公开 token 总量，这里也只显示百分比。
>
> Antigravity 一行读的是 Antigravity 自己「模型额度」页上的两个额度池，接口同样是非官方的、根据开源项目的逆向文档实现；某个窗口没有返回剩余比例时就不显示它，不会当成满额或用尽。
>
> Claude 和 Grok 两行，CLI 登录和网页账号都能用，两者都有时优先用 CLI，读不到再用网页账号。

## 隐私

- 用量查询直连服务商，网页登录会话保留在本机 WebView 中。检查版本时会连接 GitHub。
- 默认不写回 CLI 凭证。主动开启 Codex 或 Gemini CLI 登录续期（也可分别设置 `AI_USAGE_METER_CODEX_RENEW=1`、`AI_USAGE_METER_GEMINI_RENEW=1`）后，应用会把续期后的凭证分别写回 `~/.codex/auth.json` 或 `~/.gemini/oauth_creds.json`。
- Gemini CLI 续期（不打开上面的开关就不会发生）用的是 Gemini CLI 自己的 OAuth 客户端，它不属于这个项目，因此本仓库不收录：续期时从你本机已安装的 `@google/gemini-cli` 包里读取（`oauth_creds.json` 自带时就先用它自己的），也可以用 `GEMINI_CLI_OAUTH_CLIENT_ID` / `GEMINI_CLI_OAUTH_CLIENT_SECRET` 指定。找不到就只显示「请重新登录」，不会去猜。
- 用量走势只存在本应用自己的 `localStorage` 里，不经过网络。
- 没有服务器、没有统计、没有遥测。代码就这几千行，欢迎审阅：[`src-tauri/crates/ai-usage-core/src/providers/`](../src-tauri/crates/ai-usage-core/src/providers)、[`web.rs`](../src-tauri/src/web.rs)。

## 风险说明

这些都是非官方 / 内部接口，随时可能变化：请求失败时对应一行显示「暂时连不上」，返回结构变了则显示「接口变了」并提示更新应用，而不是给一个错误的数字；以各家官方设置页为准。低频只读轮询的风险较低，目前没有因此封号的公开案例，但我们无法保证。

## 参与开发

不装 Rust 也能改界面：用任意静态服务器打开 `src/`，页面会自动进入预览模式并使用演示数据。

```bash
python3 -m http.server -d src 8000
# http://localhost:8000/                  默认：五家演示数据（含走势与预计用完）
# http://localhost:8000/?view=dock        Dock 视图（五个格子）
# http://localhost:8000/?view=dock&colors=1  Dock 视图并展开「服务配色」抽屉
# http://localhost:8000/?view=dock&state=three&hide=1   三家服务的 Dock
# http://localhost:8000/?state=trend      环图视图，重点看迷你走势与预计用完
# http://localhost:8000/?state=empty       首次启动
# http://localhost:8000/?state=mixed       混合状态（未连接 / 登录过期）
# http://localhost:8000/?state=down        两家连不上（超时 / HTTP 502）
# http://localhost:8000/?state=changed     一家接口变了（Grok 的返回读不懂）
# http://localhost:8000/?state=four        只连四家（四环总览）
# http://localhost:8000/?view=settings     设置页（含服务配色与全局快捷键）
# 加 &wayland=1 可预览 Wayland 下置灰的贴边开关
# 加 &lang=zh 或 &lang=en 可强制界面语言
```

构建桌面应用需要 Rust stable：

```bash
cargo install tauri-cli --version "^2"
cargo tauri dev                    # 开发
cargo tauri build                  # 打包
AI_USAGE_METER_MOCK=1 cargo tauri dev   # 用演示数据运行
```

Linux 上打包前先装系统依赖（Ubuntu / Debian 系）：

```bash
sudo apt install libwebkit2gtk-4.1-dev build-essential curl wget file \
  libxdo-dev libssl-dev libayatana-appindicator3-dev librsvg2-dev
cargo tauri build --bundles deb,appimage   # Linux 只出这两种（rpm 需要 rpmbuild）
```

后端分成两部分：应用自己的 `src-tauri/src/`（托盘、窗口、命令、轮询、网页登录），和不依赖 Tauri 的核心库 `src-tauri/crates/ai-usage-core/`（五家 provider、低额度提醒规则、托盘图标、贴边吸附）。两个视图共用同一套后端；窗口尺寸也由页面量好上报（`set_window_size`），所以环图和 Dock 条能共用一个原生窗口。

```bash
cd src-tauri/crates/ai-usage-core && cargo test   # 核心库单元测试
cd src-tauri && cargo test                        # 应用层（需要 Tauri 的系统依赖）
```

想支持更多服务（Cursor、Windsurf…）？欢迎提 [Issue](https://github.com/TTNAN/ai-usage-meter/issues) 或 PR：每个服务只是 `ai-usage-core/src/providers/` 里的一个文件。
