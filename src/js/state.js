// AI Usage Meter — shared state: constants, the saved settings, the readings,
// the usage history and the per-service colours. Plain ESM, no bundler.
//
// Views import what they render; the entry (`main.js`) wires events. The only
// top-level work here is reading `localStorage` into `settings`, the colours
// and the history — everything else waits for a call.

import {
  parseShortcut, normalizeShortcut, normalizeLastShortcut, rememberShortcut,
} from "./shortcut.js";
import { t, lang } from "./i18n.js";
import { syncColorRows } from "./views/settings.js";
import { syncDockColors, syncDockColorbar } from "./views/dock.js";

const REPO = "https://github.com/TTNAN/ai-usage-meter";

// The rows, in the order they are shown. A new provider joins this list.
const ORDER = ["claude", "codex", "grok", "antigravity", "copilot"];
// Keep the default rows (including their loading skeletons) independent of
// optional sign-ins. Each slot has its own key for readings and preferences.
// Match the native canonical positive u64 without rounding through Number.
const isAgProfile = id => typeof id === "string" && /^ag[1-9]\d{0,19}$/.test(id)
  && (id.length < 22 || id <= "ag18446744073709551615");
const brand = id => isAgProfile(id) ? "antigravity" : id;

// v0.9 renamed the Gemini row to Antigravity (Gemini CLI is now its fallback
// source). Whatever was saved under the old id — a picked colour, the trend
// history — moves across once, before anything below reads it.
(function migrateGeminiId() {
  for (const key of ["serviceColors", "usageHistory"]) {
    try {
      const raw = JSON.parse(localStorage.getItem(key) || "null");
      if (!raw || typeof raw !== "object" || !("gemini" in raw)) continue;
      if (!("antigravity" in raw)) raw.antigravity = raw.gemini;
      delete raw.gemini;
      localStorage.setItem(key, JSON.stringify(raw));
    } catch (_) {}
  }
})();

const ACCENT_VAR = {
  claude: "--c-claude",
  codex: "--c-codex",
  grok: "--c-grok",
  antigravity: "--c-antigravity",
  copilot: "--c-copilot",
};
const ACCENT_FALLBACK = "--c-neutral";
const colorVariable = id => isAgProfile(id) ? "--c-" + id : ACCENT_VAR[id] || ACCENT_FALLBACK;
const accent = id => `var(${colorVariable(id)}, var(--c-antigravity))`;

// Brand marks that carry their own colours (Antigravity's full-colour arch)
// are drawn as images; every other mark is a white glyph cut out with a mask.
const TILE_IMG = { antigravity: "icons/antigravity.svg" };
const tileGlyph = (id) => (TILE_IMG[brand(id)] ? `<img src="${TILE_IMG[brand(id)]}" alt="">` : "<i></i>");

// The flat surface each service's squircle is painted in the Dock view — the
// brand's own colour, so a tile reads as the app it measures. The two light
// ones need dark ink, the three dark ones white; `inkFor` sorts out a picked
// colour that would otherwise vanish.
const TILE_BG = {
  codex: "#ffffff",
  claude: "#d97757",
  grok: "#0d0d10",
  antigravity: "#eff3fd",
  copilot: "#17252a",
};

// Quick colours offered on every row of the Colors section.
const PRESETS = ["#e08a6b", "#f5b04c", "#6e9bff", "#b38cff", "#5fc27e"];
const HEX = /^#[0-9a-f]{6}$/i;

const CLI = {
  claude: "claude",
  codex: "codex login",
  grok: "grok login",
  antigravity: "gemini",
  copilot: "gh auth login",
};

const LABEL = { claude: "Claude", codex: "ChatGPT", grok: "Grok", antigravity: "Antigravity", copilot: "Copilot" };
// The slot number is a local key only. Show the verified address where
// a compact label needs to distinguish accounts of the same brand.
const serviceLabel = id => LABEL[brand(id)];
const accountLabel = id => store.agIdentities.get(id) || serviceLabel(id);

// Settings → Antigravity data: Auto (Antigravity, else Gemini CLI), or one of them.
const AG_SOURCES = ["auto", "antigravity", "gemini_cli"];

// 外观 — 跟随系统 / 深色 / 浅色. `theme` is kept in `localStorage`; `data-theme`
// on <html> is what the stylesheet reads, and "auto" leaves the OS in charge
// (which is also the face that paints before the page has booted).
const THEMES = ["auto", "dark", "light"];
const normalizeTheme = (v) => (THEMES.includes(v) ? v : "auto");

// 面板透明度 — 40–100 %. It only thins the panel's own surfaces: the ink, the
// icons and the dock's brand tiles stay solid however far it is pulled down.
const OPACITY_MIN = 40;
const OPACITY_MAX = 100;

function normalizeOpacity(v) {
  if (v == null || v === "") return OPACITY_MAX;
  const n = Math.round(Number(v));
  if (!Number.isFinite(n)) return OPACITY_MAX;
  return Math.min(OPACITY_MAX, Math.max(OPACITY_MIN, n));
}

const WEB_IDS = ["claude", "grok"];

const TAURI = window.__TAURI__ && window.__TAURI__.core ? window.__TAURI__ : null;
const PREVIEW = !TAURI;
const params = new URLSearchParams(location.search);

// Shared mutable state. `settings` holds the choices themselves; everything
// the whole app reads and one module writes lives here, so the views below
// can import one live object instead of passing values around.

const store = {
  status: [],        // what the views render, updated by `setStatus`
  lastUpdate: null,  // when the latest reading landed (ms)
  webLogins: [],     // services signed in through this app
  agAccounts: null,  // null until the app confirms which slots are connected
  agIdentities: new Map(), // display only, never serialized or used as a service key
  agPending: null,
  disabledServices: PREVIEW ? [] : null, // A missing native preference must not enable every service.
  servicePending: null,
  wayland: false,    // Linux on Wayland: no global shortcut, no window moving
};

const serviceIds = () => [...ORDER, ...(store.agAccounts || [])];
const serviceEnabled = id => store.disabledServices !== null && !store.disabledServices.includes(id);
const enabledIds = () => serviceIds().filter(serviceEnabled);

// Only the verified, in-memory identity snapshot can supply display text.
// An event may arrive while an add is still waiting for its list of ids.
function setAgIdentities(payload) {
  const next = new Map();
  for (const [id, email] of Object.entries(payload || {})) {
    if (id !== "antigravity" && !(isAgProfile(id) && (!store.agAccounts ||
      store.agPending === "add" || store.agAccounts.includes(id)))) continue;
    if (typeof email === "string" && email.length <= 254 && /^[^\s<>@]+@[^\s<>@]+$/.test(email)
        && !/[\p{Cc}\p{Bidi_Control}]/u.test(email)) next.set(id, email);
  }
  store.agIdentities = next;
}

function identityHtml(id) {
  const email = store.agIdentities.get(id);
  return email ? `<bdi class="ag-email" dir="ltr">${esc(email)}</bdi>` : "";
}

const settings = {
  // Which shape the window takes: the rings popover, or the dock panel.
  // Switched from the footer of either view and remembered across launches.
  view: localStorage.getItem("view") || "concentric",
  mode: localStorage.getItem("mode") || "left",
  tray: localStorage.getItem("tray") || "icon",
  lang: localStorage.getItem("lang") || "auto",
  // 外观: which face the app paints. "auto" follows the OS's own preference.
  theme: normalizeTheme(localStorage.getItem("theme")),
  // 面板透明度: 100 keeps the panel exactly as it always was.
  opacity: normalizeOpacity(localStorage.getItem("opacity")),
  // On unless the user turned it off; the tray has to know before the UI opens.
  notify: localStorage.getItem("notify") !== "0",
  daily: localStorage.getItem("saveDaily") === "1",
  recovery: localStorage.getItem("recovery") === "1",
  warning: ["10", "15", "25"].includes(localStorage.getItem("warning")) ? localStorage.getItem("warning") : "15",
  hideDisconnected: localStorage.getItem("hide-disconnected") === "1",
  // Dragging the window to a screen edge tucks it there; on by default.
  edgeTuck: localStorage.getItem("edge-hide") !== "0",
  // The global shortcut: an accelerator string, or "" for off.
  shortcut: normalizeShortcut(localStorage.getItem("shortcut")),
  // The chord to turn back on after Off, so the choice isn't forgotten.
  lastShortcut: normalizeLastShortcut(localStorage.getItem("last-shortcut")),
  // Where the Antigravity row reads from.
  agSource: AG_SOURCES.includes(localStorage.getItem("agSource")) ? localStorage.getItem("agSource") : "auto",
  // Off unless turned on: renewing the Gemini CLI login reads its OAuth client
  // from the installed package and rewrites its credential file.
  geminiRenew: localStorage.getItem("gemini-renew") === "1",
  codexRenew: localStorage.getItem("codex-renew") === "1",
  // Per service, the window its ring / number / dock tile / tray bar show:
  // a window kind, or absent for Auto (the tightest one). Set by tapping the
  // window tag beside the number.
  windowPick: loadWindowPick(),
};

function loadWindowPick() {
  try {
    const raw = JSON.parse(localStorage.getItem("windowPick") || "{}");
    const out = {};
    if (raw && typeof raw === "object") {
      for (const [id, kind] of Object.entries(raw)) {
        if (typeof kind === "string" && kind && kind !== "auto") out[id] = kind;
      }
    }
    return out;
  } catch (_) {
    return {};
  }
}
// A shortcut that survived a restart is the one to come back to as well.
if (settings.shortcut) rememberShortcut(settings.shortcut);

// ------------------------------------------------------------------ theme
//
// Anything the page works out in JS from the palette — the default service
// colours among them — asks `effectiveTheme()` what is actually painted, and
// `applyTheme()` puts the saved choice where both the stylesheet and the
// native window read it.

/** The face actually shown: a forced Dark or Light, otherwise the OS's. */
function effectiveTheme() {
  const chosen = document.documentElement.dataset.theme || settings.theme;
  if (chosen === "dark" || chosen === "light") return chosen;
  return matchMedia("(prefers-color-scheme: light)").matches ? "light" : "dark";
}

/** Paint the saved choice, and re-read everything that came from the palette. */
function applyTheme() {
  document.documentElement.dataset.theme = settings.theme;
  // Each theme brings its own default accents: the hex labels and swatches in
  // Settings are read from the stylesheet, so they have to be read again.
  syncColorRows();
  syncDockColors();
  syncDockColorbar();
  // The window paints its own back as well — macOS's vibrancy material, the
  // frame Windows and Linux draw — so hand the choice down to Rust too.
  if (!PREVIEW) invoke("set_theme", { theme: settings.theme }).catch(() => {});
}

// ---------------------------------------------------------- panel opacity

/** Hand the chosen transparency to the stylesheet, and show it as a percentage. */
function applyOpacity() {
  document.documentElement.style.setProperty("--panel-alpha", String(settings.opacity / 100));
  const value = document.getElementById("opacity-value");
  if (value) value.textContent = `${settings.opacity}%`;
  const slider = document.getElementById("set-opacity");
  // Don't fight the thumb while it is being dragged.
  if (slider && document.activeElement !== slider) slider.value = String(settings.opacity);
}

// ------------------------------------------------------- usage history
//
// Key samples by service and window. A reset starts a fresh series. Legacy
// service-only samples cannot be attributed to any one window reliably.
const HISTORY_KEY = "usageHistory";
const HISTORY_MAX = 24;
const HISTORY_SPAN_MS = 6 * 3600e3;
const BURN_SPAN_MS = 5 * 60e3;
const historyKey = (s, w) => s.id + "/" + w.kind;

function loadHistory() {
  try {
    const raw = JSON.parse(localStorage.getItem(HISTORY_KEY) || "{}");
    return Object.fromEntries(Object.entries(raw).filter(([key, series]) =>
      key.includes("/") && Array.isArray(series?.points) &&
      series.points.every(p => Number.isFinite(p?.t) && Number.isFinite(p.left))
    ));
  } catch (_) {
    return {};
  }
}

let history = loadHistory();
let demoHistory = false;

function saveHistory() {
  try {
    localStorage.setItem(HISTORY_KEY, JSON.stringify(history));
  } catch (_) {}
}

function clearSlotHistory(id) {
  for (const key of Object.keys(history)) {
    if (key.startsWith(id + "/")) delete history[key];
  }
  saveHistory();
  delete settings.windowPick[id];
  syncWindowPicks();
  localStorage.setItem("windowPick", JSON.stringify(settings.windowPick));
}

function leftPercent(s) {
  return hasNumbers(s) ? Math.max(0, 100 - peakUsed(s)) : null;
}

function recordHistory(next, now = Date.now()) {
  if (demoHistory) return;
  const cutoff = now - HISTORY_SPAN_MS;
  for (const [key, series] of Object.entries(history)) {
    series.points = series.points.filter(p => p.t >= cutoff && p.t <= now);
    if (!series.points.length || (series.reset && series.reset * 1000 <= now)) delete history[key];
  }
  for (const s of next) {
    if (!hasNumbers(s) || s.stale || s.state === "mock") continue;
    // A cached broadcast is not a new observation.
    const t = s.fetchedAt * 1000;
    if (!Number.isFinite(t) || t < cutoff || t > now + 60000) continue;
    for (const w of s.windows) {
      const reset = w.resetsAt ?? null;
      if (reset && reset * 1000 <= now) continue;
      const key = historyKey(s, w);
      const left = Math.max(0, Math.min(100, Math.round((100 - w.usedPercent) * 10) / 10));
      if (!Number.isFinite(left)) continue;
      let series = history[key];
      const last = series?.points.at(-1);
      if (last && t <= last.t) continue;
      // An increased balance can signal a rollover even without a reset time.
      if (!series || !samePeriod(series.reset, reset) || left > last?.left) {
        series = history[key] = { reset, points: [] };
      }
      series.points.push({ t, left });
      if (series.points.length > HISTORY_MAX) series.points.shift();
    }
  }
  saveHistory();
}

// Providers returning a relative countdown can drift a few seconds per poll.
function samePeriod(a, b) {
  return a === b || (a != null && b != null && Math.abs(a - b) <= 60);
}

function samples(s, w = headline(s)) {
  if (s.stale) return [];
  const series = history[historyKey(s, w)];
  if (!series || !samePeriod(series.reset, w.resetsAt ?? null)) return [];
  if (series.reset && series.reset * 1000 <= Date.now()) return [];
  return series.points.filter(p => p.t >= Date.now() - HISTORY_SPAN_MS);
}

function burnRate(s) {
  const list = samples(s);
  if (list.length < 2) return null;
  const first = list[0];
  const last = list[list.length - 1];
  const span = last.t - first.t;
  const drop = first.left - last.left;
  if (span < BURN_SPAN_MS || drop <= 0.5) return null;
  return (drop / span) * 3_600_000;
}

/**
 * Seconds until the service runs out at the current rate — only when that is
 * soon enough to matter, i.e. before the window would reset anyway. Silence is
 * the right answer for a quiet service.
 */
function etaSeconds(s) {
  if (!hasNumbers(s) || s.stale || s.limitReached) return null;
  const rate = burnRate(s);
  const left = leftPercent(s);
  if (!rate || left == null || left <= 0) return null;
  const secs = (left / rate) * 3600;
  const reset = headline(s).resetsAt;
  const resetIn = reset ? reset - Date.now() / 1000 : Infinity;
  if (!(secs >= 60) || secs > 24 * 3600 || secs >= resetIn) return null;
  return secs;
}

/** `~1h 42m left` / `约 1 小时 42 分用完`. */
function etaText(secs) {
  const total = Math.max(1, Math.round(secs / 60));
  const h = Math.floor(total / 60);
  const m = total % 60;
  return t("eta")(t("etaDur")(h, m));
}

const SPARK_W = 36;
const SPARK_H = 12;

/** A 36×12 SVG of the last samples, or "" when there is nothing to draw. */
function sparkline(s, w = SPARK_W, h = SPARK_H) {
  const list = samples(s).slice(-12);
  if (list.length < 2) return "";
  const values = list.map((p) => p.left);
  const min = Math.min(...values);
  const max = Math.max(...values);
  // A flat line says nothing; leave the space empty instead.
  if (max - min < 0.5) return "";
  const pad = 1.5;
  const x = (i) => pad + (i / (list.length - 1)) * (w - pad * 2);
  const y = (v) => pad + (1 - (v - min) / (max - min)) * (h - pad * 2);
  const points = list.map((p, i) => `${x(i).toFixed(1)},${y(p.left).toFixed(1)}`).join(" ");
  return `<svg class="spark" viewBox="0 0 ${w} ${h}" width="${w}" height="${h}" aria-hidden="true"><polyline points="${points}"/></svg>`;
}

/** Demo history: ten samples five minutes apart, so the sparkline and ETA have
 *  something real to draw from. Copilot's monthly window barely moves, so it
 *  stays without a trend — exactly what a quiet service looks like. */
function seedDemoHistory(kind) {
  const BURN = { claude: 34, codex: 22, grok: 6, antigravity: 28 }; // % per hour
  const now = Date.now();
  history = {};
  for (const s of demoStatus(kind)) {
    const rate = BURN[s.id];
    if (!hasNumbers(s) || !rate) continue;
    const left = 100 - peakUsed(s);
    const points = Array.from({ length: 10 }, (_, i) => {
      const ago = (9 - i) * 5; // minutes before now, oldest first
      return { t: now - ago * 60e3, left: Math.round((left + (rate * ago) / 60) * 10) / 10 };
    });
    const w = headline(s);
    history[historyKey(s, w)] = { reset: w.resetsAt, points };
  }
  demoHistory = true;
}

function demoStatus(kind) {
  const now = Date.now() / 1000;
  const w = (k, used, inSecs, secs) => ({ kind: k, usedPercent: used, resetsAt: now + inSecs, windowSeconds: secs });
  if (kind === "empty") {
    return ORDER.map((id) => ({ id, label: LABEL[id], state: "not_connected", plan: null, windows: [], fetchedAt: now }));
  }
  const all = [
    { id: "claude", label: "Claude", state: "mock", plan: "Max", fetchedAt: now,
      windows: [w("session", 42, 2 * 3600 + 14 * 60, 18000), w("weekly", 26, 3 * 86400 + 5 * 3600, 604800)] },
    { id: "codex", label: "ChatGPT", state: "mock", plan: "Plus",
      ...(kind === "mixed" ? { source: "session", fetchedAt: now - 12 * 60 } : { fetchedAt: now }),
      windows: [w("session", 37, 58 * 60, 18000), w("weekly", 18, 5 * 86400, 604800)] },
    kind === "mixed" || kind === "three"
      ? { id: "grok", label: "Grok", state: "not_connected", plan: null, windows: [], fetchedAt: now }
      : { id: "grok", label: "Grok", state: "mock", plan: "SuperGrok", fetchedAt: now,
          windows: [w("weekly", 87, 4 * 86400 + 2 * 3600, 604800)] },
    { id: "antigravity", label: "Antigravity", state: "mock", plan: "Ultra", fetchedAt: now,
      windows: [
        w("ag_gemini_5h", 34, 3 * 3600 + 20 * 60, 18000), w("ag_gemini_weekly", 21, 4 * 86400 + 6 * 3600, 604800),
        w("ag_3p_5h", 58, 1 * 3600 + 40 * 60, 18000), w("ag_3p_weekly", 44, 4 * 86400 + 6 * 3600, 604800),
      ] },
    kind === "mixed"
      ? { id: "copilot", label: "Copilot", state: "expired", plan: "Individual", windows: [], fetchedAt: now,
          note: "Login expired" }
      : kind === "four" || kind === "three"
        ? { id: "copilot", label: "Copilot", state: "not_connected", plan: null, windows: [], fetchedAt: now }
        : { id: "copilot", label: "Copilot", state: "mock", plan: "Individual", fetchedAt: now,
            windows: [w("premium", 61, 11 * 86400, 0), w("chat", 23, 11 * 86400, 0)] },
  ];
  if (kind === "down") {
    // Two providers that could not be reached, with the kind of reason the
    // real ones put in `note`: the row should say which one it was.
    const down = (id, note) => ({
      id, label: LABEL[id], state: "unavailable", plan: null, windows: [], fetchedAt: now, note,
    });
    all[1] = down("codex", "Couldn't reach ChatGPT (timed out).");
    all[3] = down("antigravity", "Couldn't reach Antigravity (HTTP 502).");
  }
  if (kind === "changed") {
    // The service answered, but in a shape this app cannot read: the row and
    // the dock tile have to say so, and must not fall back to "not connected".
    all[2] = {
      id: "grok", label: "Grok", state: "changed", plan: null, windows: [], fetchedAt: now,
      note: "grok.com answered in a format this app doesn't recognise — its API has probably changed.",
    };
  }
  return all;
}

async function invoke(cmd, args) {
  if (!TAURI) throw new Error("preview");
  return TAURI.core.invoke(cmd, args || {});
}

const cap = (s) => s.charAt(0).toUpperCase() + s.slice(1);
const hasNumbers = (s) => (s.state === "connected" || s.state === "mock") && s.windows && s.windows.length;
const shown = (used) => (settings.mode === "used" ? used : Math.max(0, 100 - used));
/** The window that binds first: highest usage (the first one on a tie). */
const tightest = (s) => s.windows.reduce((a, b) => (b.usedPercent > a.usedPercent ? b : a));
/** The window a service's ring, number, dock tile and tray bar show: the one
 *  pinned with its tag, else the tightest. The same rule as Rust's
 *  `ServiceStatus::binding_window`. */
const headline = (s) => {
  const pick = settings.windowPick[s.id];
  return (pick && s.windows.find((w) => w.kind === pick)) || tightest(s);
};
/** The headline window's usage — the number a service is shown and sorted by. */
const peakUsed = (s) => headline(s).usedPercent;

/** The windows a service's tag cycles through: Auto, then each in turn. */
function cycleWindow(id) {
  const s = store.status.find((x) => x.id === id);
  if (!s || !hasNumbers(s) || s.windows.length < 2) return;
  const kinds = s.windows.map((w) => w.kind);
  const cur = settings.windowPick[id];
  const at = cur ? kinds.indexOf(cur) : -1;
  const next = at + 1 < kinds.length ? kinds[at + 1] : null;
  if (next) settings.windowPick[id] = next;
  else delete settings.windowPick[id];
  localStorage.setItem("windowPick", JSON.stringify(settings.windowPick));
  syncWindowPicks();
}

/** The tray bar is drawn in Rust: tell it which window each service shows. */
function syncWindowPicks() {
  if (PREVIEW) return;
  invoke("set_window_picks", { picks: settings.windowPick }).catch(() => {});
}

/** The small tag naming the window a number belongs to. With more than one
 *  window it is a button that cycles Auto → each window → Auto. */
function windowTag(s, cls = "win-tag") {
  if (!hasNumbers(s)) return "";
  const w = headline(s);
  const short = t("winShort")[w.kind] || t("win")[w.kind] || w.kind;
  if (s.windows.length < 2) return `<span class="${cls} static">${esc(short)}</span>`;
  const pinned = !!(settings.windowPick[s.id] && s.windows.some((x) => x.kind === settings.windowPick[s.id]));
  const long = t("win")[w.kind] || short;
  const title = pinned ? t("winTagPinned")(long) : t("winTagAuto")(long);
  return `<button type="button" class="${cls}${pinned ? " pinned" : ""}" data-cycle="${esc(s.id)}" title="${esc(title)}" aria-label="${esc(s.label)} · ${esc(title)}">${esc(short)}</button>`;
}

function fmtDur(secs) {
  secs = Math.max(0, Math.round(secs));
  const d = Math.floor(secs / 86400);
  const h = Math.floor((secs % 86400) / 3600);
  const m = Math.floor((secs % 3600) / 60);
  return t("dur")(d, h, m);
}
function fmtReset(resetsAt) {
  if (resetsAt == null) return "—";
  const left = resetsAt - Date.now() / 1000;
  return left <= 0 ? t("resetsNow") : fmtDur(left);
}
function fmtAbs(resetsAt) {
  if (resetsAt == null) return "";
  return new Date(resetsAt * 1000).toLocaleString(lang() === "zh" ? "zh-CN" : undefined, {
    weekday: "short", month: "short", day: "numeric", hour: "2-digit", minute: "2-digit",
  });
}

const esc = (s) =>
  String(s).replace(/[&<>"']/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" })[c]);
const withCode = (s) => esc(s).replace(/`([^`]+)`/g, "<code>$1</code>");

function fmtAgo(unixSecs) {
  const secs = Date.now() / 1000 - unixSecs;
  return secs < 45 ? t("justNow") : t("ago")(fmtDur(secs));
}

function fitWindow() {
  if (PREVIEW) return;
  // Both shapes come from the page: 372 px of rings, or as wide as the dock
  // bar's tiles. Rust clamps, resizes and keeps the window where it was.
  const r = document.getElementById("panel").getBoundingClientRect();
  invoke("set_window_size", { width: Math.ceil(r.width), height: Math.ceil(r.height) }).catch(() => {});
}

// ----------------------------------------------------------------- colors

// One accent per service, kept in `localStorage` and written to `--c-<id>` on
// `:root`, which is all it takes for the hero rings, the progress bars and the
// hover accents to follow. `{}` (nothing stored) means each service keeps its
// own default, which is also what a reset goes back to.
let serviceColors = loadColors();

function loadColors() {
  let raw = {};
  try {
    raw = JSON.parse(localStorage.getItem("serviceColors") || "{}") || {};
  } catch (_) {
    raw = {};
  }
  const out = {};
  for (const id of Object.keys(raw)) {
    if (!ORDER.includes(id) && !isAgProfile(id)) continue;
    const v = raw[id];
    if (typeof v === "string" && HEX.test(v)) out[id] = v.toLowerCase();
  }
  return out;
}

function saveColors() {
  localStorage.setItem("serviceColors", JSON.stringify(serviceColors));
}

/** The colour a service is drawn in right now — picked, or the theme default. */
function effectiveColor(id) {
  if (serviceColors[id]) return serviceColors[id];
  const style = getComputedStyle(document.documentElement);
  const v = style.getPropertyValue(colorVariable(id)).trim() ||
    style.getPropertyValue(colorVariable(brand(id))).trim();
  // The stylesheet paints one neutral per theme; this is that value for the
  // face currently shown, for the case where the variable cannot be read.
  const neutral = effectiveTheme() === "light" ? "#71717a" : "#9a9aa2";
  return HEX.test(v) ? v.toLowerCase() : neutral;
}

// A colour is only useful if it can be read: WCAG relative luminance and the
// contrast ratio between two hex colours, so the Dock can keep a picked
// colour when it works on a white tile and push it darker (or lighter) on the
// same tile when it would otherwise disappear.
const rgbOf = (hex) => [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16));
const hexOf = (c) =>
  "#" + c.map((v) => Math.round(Math.max(0, Math.min(255, v))).toString(16).padStart(2, "0")).join("");
function luminance(hex) {
  const [r, g, b] = rgbOf(hex).map((v) => {
    const s = v / 255;
    return s <= 0.03928 ? s / 12.92 : Math.pow((s + 0.055) / 1.055, 2.4);
  });
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}
function contrast(a, b) {
  const [hi, lo] = [luminance(a), luminance(b)].sort((x, y) => y - x);
  return (hi + 0.05) / (lo + 0.05);
}
function mixHex(hex, target, t) {
  const a = rgbOf(hex);
  const b = rgbOf(target);
  return hexOf(a.map((v, i) => v + (b[i] - v) * t));
}
/**
 * A colour that reads on `bg`: the picked one itself while it has enough
 * contrast, otherwise the same hue pushed toward black (light tile) or white
 * (dark tile) just far enough to read.
 */
function inkFor(accent, bg) {
  if (contrast(accent, bg) >= 3.0) return accent;
  const target = luminance(bg) > 0.4 ? "#000000" : "#ffffff";
  for (let t = 0.1; t <= 1.0001; t += 0.1) {
    const c = mixHex(accent, target, t);
    if (contrast(c, bg) >= 3.0) return c;
  }
  return target;
}

function applyColors() {
  const root = document.documentElement;
  for (const id of serviceIds()) {
    if (serviceColors[id]) root.style.setProperty(colorVariable(id), serviceColors[id]);
    else root.style.removeProperty(colorVariable(id));
  }
  syncColorRows();
  syncDockColors();
  syncDockColorbar();
  syncTrayColors();
}

function setColor(id, hex) {
  if (!HEX.test(hex)) return;
  serviceColors[id] = hex.toLowerCase();
  saveColors();
  applyColors();
}

function resetColor(id) {
  delete serviceColors[id];
  saveColors();
  applyColors();
}

function resetAllColors() {
  serviceColors = {};
  saveColors();
  applyColors();
}

/** The tray bars on Windows / Linux are drawn in Rust, so hand the colours over. */
function syncTrayColors() {
  if (PREVIEW) return;
  invoke("set_custom_colors", { colors: serviceColors }).catch(() => {});
}

export {
  REPO, ORDER, isAgProfile, brand, clearSlotHistory, ACCENT_VAR, ACCENT_FALLBACK, accent, TILE_IMG, tileGlyph, TILE_BG,
  serviceLabel, accountLabel, setAgIdentities, identityHtml,
  serviceIds, serviceEnabled, enabledIds,
  PRESETS, HEX, CLI, LABEL, WEB_IDS, TAURI, PREVIEW, params, store, settings,
  THEMES, effectiveTheme, applyTheme, normalizeOpacity, applyOpacity,
  invoke, fitWindow, demoStatus, cap, hasNumbers, peakUsed, shown, headline,
  tightest, cycleWindow, syncWindowPicks, windowTag, AG_SOURCES,
  fmtDur, fmtReset, fmtAbs, esc, withCode, fmtAgo,
  loadHistory, saveHistory, recordHistory, leftPercent, burnRate, etaSeconds, samples,
  etaText, sparkline, seedDemoHistory,
  serviceColors, effectiveColor, inkFor, applyColors, setColor, resetColor,
  resetAllColors, syncTrayColors,
};
