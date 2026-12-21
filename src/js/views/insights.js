// This optional history is independent from the short-lived ETA samples.
// Each local calendar day retains a single minimum per service and window.
import { store, settings, accent, esc, fmtAgo, hasNumbers, headline, enabledIds, accountLabel, identityHtml } from "../state.js";
import { t } from "../i18n.js";

const KEY = "quotaDailyMinima";
const panel = () => document.getElementById("insights");

function dayKey(time, delta = 0) {
  const date = new Date(time);
  date.setDate(date.getDate() + delta);
  const two = n => String(n).padStart(2, "0");
  return [date.getFullYear(), two(date.getMonth() + 1), two(date.getDate())].join("-");
}

function week(now) {
  return Array.from({ length: 7 }, (_, i) => dayKey(now, i - 6));
}

function readDaily() {
  try {
    const value = JSON.parse(localStorage.getItem(KEY));
    if (value && typeof value === "object" && !Array.isArray(value)) return value;
  } catch (_) {}
  return {};
}

export function clearSlotDaily(id) {
  const data = readDaily();
  let changed = false;
  for (const entry of Object.values(data)) {
    for (const key of Object.keys(entry || {})) {
      if (!key.startsWith(id + "/")) continue;
      delete entry[key];
      changed = true;
    }
  }
  if (changed) localStorage.setItem(KEY, JSON.stringify(data));
}

export function recordDaily(rows, now = Date.now()) {
  if (!settings.daily) return;
  const days = week(now);
  const data = readDaily();
  for (const key of Object.keys(data)) {
    if (!days.includes(key) || !data[key] || typeof data[key] !== "object") delete data[key];
  }
  for (const s of rows) {
    if (s.state !== "connected" || s.stale || !hasNumbers(s)) continue;
    const when = s.fetchedAt * 1000;
    if (!Number.isFinite(when)) continue;
    const day = dayKey(when);
    if (!days.includes(day) || when > now + 60000) continue;
    for (const w of s.windows) {
      if (w.resetsAt && w.resetsAt * 1000 <= now) continue;
      if (!Number.isFinite(w.usedPercent)) continue;
      const left = Math.max(0, Math.min(100, Math.round(100 - w.usedPercent)));
      const id = s.id + "/" + w.kind;
      const entry = data[day] ||= {};
      entry[id] = Math.min(left, entry[id] ?? 100);
    }
  }
  const json = JSON.stringify(data);
  try {
    if (json !== localStorage.getItem(KEY)) localStorage.setItem(KEY, json);
  } catch (_) {
    // A failed optional write must not interrupt the live meter.
    document.getElementById("daily-error").hidden = false;
  }
}

function statusText(s) {
  if (s.stale) return t("stale");
  if (s.limitReached) return t("limitReached");
  if (s.state === "mock") return t("demo");
  if (hasNumbers(s)) return t("dockConnected");
  const key = { unavailable: "offlineShort", changed: "changedShort", expired: "expiredShort" };
  return t(key[s.state] || "notConnectedShort");
}

function dataSource(s) {
  if (s.state === "mock") return t("demo");
  const sources = { api: "API", web: t("webSession"), session: t("sessionLog"),
    gemini_cli: "Gemini CLI", agy: "Antigravity CLI" };
  return sources[s.source] || "—";
}

export function renderInsights() {
  const identity = document.getElementById("history-identity");
  if (!panel().open) {
    document.getElementById("health").replaceChildren();
    identity.textContent = "";
    return;
  }
  const rows = store.status;
  const active = enabledIds();
  document.getElementById("health").innerHTML = rows.map(s => {
    const age = hasNumbers(s) && s.fetchedAt
      ? `<span data-age="${Number(s.fetchedAt)}">${esc(fmtAgo(s.fetchedAt))}</span>` : "";
    const source = hasNumbers(s) ? dataSource(s) : "—";
    return `<div class="health-row">
      <div><b>${esc(s.label)}</b>${identityHtml(s.id)}<span>${esc(source)}</span></div>
      <div><strong class="${s.stale || !hasNumbers(s) || s.limitReached ? "attention" : ""}">${esc(statusText(s))}</strong>${age}</div>
    </div>`;
  }).join("") || esc(t(active.length ? "loading" : "noServices"));

  document.getElementById("weekly-history").hidden = !settings.daily;
  if (!settings.daily) {
    identity.textContent = "";
    return;
  }
  const data = readDaily();
  const days = week(Date.now());
  const select = document.getElementById("history-window");
  const keys = new Set(rows.filter(s => hasNumbers(s) && s.state !== "mock")
    .flatMap(s => s.windows.map(w => s.id + "/" + w.kind)));
  for (const day of days) {
    for (const key of Object.keys(data[day] || {})) {
      const id = key.split("/")[0];
      if (active.includes(id)) keys.add(key);
    }
  }
  const current = select.value;
  const options = [...keys].map(key => {
    const [id, kind] = key.split("/");
    return `<option value="${esc(key)}">${esc(accountLabel(id))} · ${esc(t("win")[kind] || kind)}</option>`;
  }).join("");
  if (select.innerHTML !== options) {
    select.innerHTML = options;
    if (keys.has(current)) select.value = current;
    else {
      const first = rows.find(s => hasNumbers(s) && s.state !== "mock");
      if (first) select.value = first.id + "/" + headline(first).kind;
    }
  }
  select.hidden = !keys.size;
  const key = select.value;
  identity.textContent = store.agIdentities.get(key.split("/")[0]) || "";
  const chart = document.getElementById("history-bars");
  chart.style.setProperty("--ink-bar", accent(key.split("/")[0]));
  chart.innerHTML = days.map(day => {
    const v = data[day]?.[key];
    const known = Number.isFinite(v) && v >= 0 && v <= 100;
    return `<div><b>${known ? v + "%" : "—"}</b><div class="history-track">
      ${known ? `<i style="height:${Math.max(v, 2)}%"></i>` : ""}
      </div><span>${day.slice(5).replace("-", "/")}</span></div>`;
  }).join("");
}

export function bindInsights() {
  const toggle = document.getElementById("save-daily");
  toggle.checked = settings.daily;
  panel().addEventListener("toggle", renderInsights);
  document.getElementById("history-window").addEventListener("change", renderInsights);
  toggle.addEventListener("change", () => {
    const error = document.getElementById("daily-error");
    error.hidden = true;
    try {
      if (toggle.checked) localStorage.setItem("saveDaily", "1");
      else {
        localStorage.removeItem(KEY);
        localStorage.removeItem("saveDaily");
      }
      settings.daily = toggle.checked;
      if (settings.daily) recordDaily(store.status);
    } catch (_) {
      toggle.checked = settings.daily;
      error.hidden = false;
    }
    renderInsights();
  });
  recordDaily([]);
}
