<div align="center">

<img src="assets/icons/app-icon-512.png" width="112" alt="AI Usage Meter" />

# AI Usage Meter

**Claude、ChatGPT（与 Codex 共用额度）、Grok、Antigravity、GitHub Copilot 的订阅额度，常驻菜单栏 / 系统托盘，一眼看清。**

同一个应用，两种形态：**环图弹窗**看全局，**Dock 面板**把五家的数字和重置时间一次摊在眼前——随时切换，设置和配色两边通用。

中文 · [English](./README_EN.md) · [官网](https://usage.pvf.cc/)

[![Build](https://github.com/TTNAN/ai-usage-meter/actions/workflows/build.yml/badge.svg)](https://github.com/TTNAN/ai-usage-meter/actions/workflows/build.yml)
[![Release](https://img.shields.io/github/v/release/TTNAN/ai-usage-meter?color=6e9bff)](https://github.com/TTNAN/ai-usage-meter/releases/latest)
![Platforms](https://img.shields.io/badge/macOS%20%7C%20Windows%20%7C%20Linux-111?logo=tauri&logoColor=white)
[![License](https://img.shields.io/badge/license-GPL--3.0--or--later-b38cff)](./LICENSE)

<picture>
  <source media="(prefers-color-scheme: light)" srcset="docs/hero-light.png" />
  <img src="docs/hero.png" alt="AI Usage Meter 菜单栏弹窗（环图视图）" width="880" />
</picture>

<picture>
  <source media="(prefers-color-scheme: light)" srcset="docs/dock-light.png" />
  <img src="docs/dock.png" alt="Dock 视图：五块品牌色圆角格、服务名、状态胶囊与配色抽屉" width="880" />
</picture>

</div>

写代码写到一半被「额度用完」打断？AI Usage Meter 把五家的 5 小时窗口、周额度、模型额度和重置倒计时放进菜单栏或系统托盘，**不用打开网页、不用粘贴 Cookie、不经过任何服务器**。

## 亮点

- **两种形态，一个应用** — Dock 视图顶上并排两个胶囊开关：「已用 / 剩余」和「环图 / Dock」，随时换。环图弹窗把每个窗口、每条倒计时摊开；Dock 面板是原版 Dock 的样子——五块品牌色圆角格（ChatGPT 白、Claude 陶土、Grok 墨黑、Antigravity 浅白、Copilot 深墨绿）从深色托盘里微微探出上沿，一格一个服务：官方图标、`37 % 已用`、一条 3.5px 细进度条、`3h 08m 后重置`，格子下面是这一格显示的是哪个窗口的小标签（`5h`、`周`、`Claude/GPT · 5h`）、一小条走势折线与 `~2h52m` 这样的预计用完时间。托盘下面一排是服务名，再往下是 `• ChatGPT · 已连接` 状态胶囊和「配色 / 贴边 / 刷新 / 退出」四个安静按钮——点「配色」当场展开服务配色抽屉，窗口自己长高。五个服务时 788px 宽，少几个就跟着收窄（[三家时 496px](docs/dock-fewer.png)），两个视图共用同一套设置和配色。
- **一眼看清最紧张的那一个** — 同心环总览 + 大号数字，直接告诉你哪家额度最先见底、多久后重置。连上几家就画几环：3 家是经典三环，4–5 家会自动加密环数、收细描边，一家都不落下。
- **菜单栏图标本身就是仪表** — 三根小电量条实时显示额度最紧的三个服务（16px 的图标放三根最清楚）；macOS 上还可以在图标旁直接显示百分比。
- **每个窗口都看得到** — Claude 的 5 小时 / 本周（以及 Max、Ultra 单独的 Fable 周额度和 Opus、Sonnet 单独额度）、ChatGPT 与 Codex 共用额度的 5 小时 / 本周（Pro 只有周额度）、Grok 的计费周期、Antigravity 两个额度池（Gemini 模型、Claude/GPT 模型）各自的 5 小时 / 本周、Copilot 的高级请求和对话额度，各自带倒计时。
- **主数字默认看最紧的窗口，点一下可以换** — 每个服务的主数字、Dock 格子和菜单栏小条，默认显示剩余最少的那个窗口，旁边一枚小标签写明是哪个（`5h`、`周`，Antigravity 还带额度池，如 `Claude/GPT · 5h`）。点标签就在「自动（最紧）→ 5h → 周 → … → 自动」之间轮换，按服务分别记住；只有一个窗口的服务标签不可点。总览同心环和风险提示始终关注每家最紧张的窗口。
- **额度在往哪走也看得见** — 每个窗口独立记录本机历史，重置后重新计算，过期读数不参与预测，用一条 36×12 的迷你折线画出走势；按最近的速度估算「约多久用完」，只在真的会在重置前来得及用完时才写出来，安静的额度不多占一行。
- **设置 → 数据与趋势** — 查看每家服务的读数来源、状态和更新时间。可选择在本机保留最近七天各个窗口每日观测到的最低剩余百分比。默认关闭，关闭会清除此七天记录。
- **额度提醒** — 首次提醒可选剩余 10%、15%（默认）或 25%，5% 时再次提醒。可选开启恢复通知，应用在运行期间观察到低额度、跨过重置时间且新读数确认已恢复后才通知。
- **全局快捷键** — 默认 `⌘⇧U` / `Ctrl+Shift+U`，在任何应用里都能唤出或收起弹窗；设置里可换成 `⌘⇧A`、录制自己的组合键（点“自定义”后直接按，`Esc` 取消），或关掉；被别的应用占用时会如实说明。
- **更新检查不打扰** — 应用每天最多静默问一次 GitHub Releases（8 秒超时，失败就当没问过），有新版本时页脚版本号旁出现一枚安静的「v0.9.1 可用」胶囊，点击直达发布页；设置底部有「检查更新」可以随时手动问一次；哪家的接口变了、而新版本已经修好时，那一行会直接给出「更新到 vX.Y.Z」的入口。
- **订阅档位** — 自动识别 Max、Pro、Plus、SuperGrok、Ultra、Individual 等档位。
- **零配置** — 直接复用 ChatGPT 桌面版（Codex）、Claude Code、Grok Build、Antigravity、GitHub CLI / Copilot CLI 已有的登录；只用 Claude / Grok 网页版或 App？在设置里登录一次账号就行。没装或没登录 Antigravity 时，Antigravity 一行自动改读 Gemini CLI 的登录（「设置 → Antigravity 数据源」可固定为 Antigravity 或 Gemini CLI）；Gemini CLI 的访问令牌一小时就过期，过期后这一行会提示运行一次 `gemini`；想让应用代劳，可在「设置 → 续期 Gemini CLI 登录」里打开开关（默认关闭），打开后它会用 refresh token 续期并写回 `~/.gemini/oauth_creds.json`。
- **实时跟着变** — 后台每 1 到 5 分钟自动重读，你在网页、App、命令行哪里用掉的额度都会同步显示。
- **外观自己说了算** — 设置里可以把外观钉在「跟随系统 / 深色 / 浅色」上，原生窗口也跟着换；「面板透明度」40%–100% 只把面板背景调薄，文字和图标始终清晰。
- **原生质感** — macOS 原生毛玻璃弹窗、跟随系统深浅色、点击图标弹出、失焦自动收起；Windows 上从托盘弹出，Linux（X11）上从托盘菜单打开。
- **拖到哪就在哪，可贴边** — 按住标题栏或空白处可以拖到屏幕任意位置；拖到左／右边缘松手就吸附上去，失焦时平滑滑出屏幕，只留一条 12px 的小把手，点它（或点菜单栏图标）再滑回来。设置里的「贴边自动收起」可以关掉。（Wayland 会话不让应用自己摆放窗口，那里的贴边开关会置灰并标明原因。）
- **自定义服务配色** — 「设置 → 服务配色」一行一个服务：点色块用系统取色器自选，或点旁边的预设色，同心环、进度条和强调色立刻跟着变；Windows 和 Linux 的托盘小条也会用同一套颜色。点 ↺ 或「全部恢复」回到各服务原本的配色。Dock 视图里点「配色」打开的是同一份配色条（[展开的样子](docs/dock-colors.png)）。
- **中英双语** — 跟随系统语言，也可在设置里切换。
- **安静可靠** — 后台低频轮询、手动刷新有限速；单次请求失败会保留上次读数并标注，绝不编造数字。
- **轻** — Tauri v2 + 原生 HTML/CSS/JS，没有 Node 依赖，没有前端打包器。

## 界面展示

演示数据下的真实界面，点任意一张看大图。

<table align="center">
  <tr>
    <td align="center" width="50%">
      <img src="docs/dock-colors.png" alt="Dock 视图里展开的服务配色抽屉" width="420" />
      <br />
      <sub><b>服务配色</b> · 点一下当场展开，颜色立刻跟着变</sub>
    </td>
    <td align="center" width="50%">
      <img src="docs/dock-fewer.png" alt="只连三家时的 Dock 视图，自动收窄到 496px" width="420" />
      <br />
      <sub><b>只连三家</b> · 没连的服务不占位，面板收窄到 496px</sub>
    </td>
  </tr>
  <tr>
    <td align="center" width="50%">
      <img src="docs/update-notice.png" alt="新版本提示，以及接口变动那一行的更新入口" width="420" />
      <br />
      <sub><b>更新提示</b> · 页脚安静的「有新版本可用」，接口变了直接给更新入口</sub>
    </td>
    <td align="center" width="50%">
      <img src="docs/modes-used.png" alt="「已用」模式下的环图视图与 Dock 视图" width="420" />
      <br />
      <sub><b>已用 / 剩余</b> · 一键切换口径，走势和预计用完跟着走</sub>
    </td>
  </tr>
  <tr>
    <td align="center" colspan="2">
      <img src="docs/states.png" alt="中文界面、服务配色、首次启动和浅色模式" width="880" />
      <br />
      <sub><b>中文界面 · 服务配色 · 首次启动 · 浅色模式</b></sub>
    </td>
  </tr>
</table>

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
- 没有服务器、没有统计、没有遥测。代码就这几千行，欢迎审阅：[`src-tauri/crates/ai-usage-core/src/providers/`](src-tauri/crates/ai-usage-core/src/providers)、[`web.rs`](src-tauri/src/web.rs)。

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

## 路线图

- [x] 额度即将用尽时的系统通知
- [x] 更多服务：Gemini CLI、GitHub Copilot
- [x] Gemini 一行改为 Antigravity（Gemini CLI 作为备用来源）；每个服务可点标签切换主窗口；ChatGPT 按窗口时长识别（0.9.0）
- [x] 新图标：五根柱，一家一色，弹窗标题栏同款（0.9.0）
- [x] 用量走势迷你折线与「预计多久用完」
- [x] 全局快捷键（`⌘⇧U` / `Ctrl+Shift+U`，或自己录制）
- [x] 把 Dock 版并进同一个应用：环图 / Dock 双形态（0.7.0）
- [x] Linux 托盘：`.deb` 与 `.AppImage`
- [x] 应用内轻量更新检查：GitHub Releases，24 小时内最多问一次（0.8.0）
- [x] 外观手动切换（跟随系统 / 深色 / 浅色）与面板透明度（0.8.1）
- [ ] 更多服务：Cursor、Windsurf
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
