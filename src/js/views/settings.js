// AI Usage Meter — the settings drawer: the color rows, the account pills and
// the switches, each bound once here so the entry file stays a wiring diagram.

import {
  store, settings, serviceIds, serviceEnabled, enabledIds, isAgProfile, brand, clearSlotHistory,
  serviceLabel, accountLabel, identityHtml, PRESETS, serviceColors, effectiveColor, applyColors,
  setColor, resetColor, resetAllColors, tileGlyph, esc, invoke, PREVIEW, applyTheme,
  normalizeOpacity, applyOpacity,
} from "../state.js";
import { t, syncLang } from "../i18n.js";
import { clearSlotDaily } from "./insights.js";
import {
  recording, beginShortcutRecording, cancelShortcutRecording, setShortcut,
  applyShortcut,
} from "../shortcut.js";
import { syncDockEdge } from "./dock.js";
import { manualCheck, paintUpdate } from "../update.js";
import { applyI18n, render, signIn, loadLogins, refresh } from "../../main.js";

function renderColorRows() {
  const box = document.getElementById("color-rows");
  if (!box) return;
  const ids = enabledIds();
  document.getElementById("colors").hidden = !ids.length;
  box.innerHTML = ids.map(
    (id) => `<div class="color-row" data-color="${id}">
      <span class="tile ${brand(id)}">${tileGlyph(id)}</span>
      <span class="color-name">${esc(serviceLabel(id))}</span>
      <span class="color-hex" data-hex></span>
      <span class="presets">${PRESETS.map(
        (p) => `<button class="preset" type="button" data-preset="${p}" style="--p:${p}" title="${p.toUpperCase()}"></button>`
      ).join("")}</span>
      <label class="swatch" title="${esc(t("pick"))}">
        <input type="color" data-color-input aria-label="${esc(serviceLabel(id))} ${esc(t("pick"))}">
      </label>
      <button class="color-reset" type="button" data-reset-color title="${esc(t("reset"))}">
        <svg viewBox="0 0 16 16" aria-hidden="true"><path d="M3.2 8a4.8 4.8 0 1 0 1.4-3.4M3.2 2.2v2.9h2.9" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"/></svg>
      </button>
      ${identityHtml(id)}
    </div>`
  ).join("");
  syncColorRows();
}

function syncColorRows() {
  document.querySelectorAll(".color-row").forEach((row) => {
    const id = row.dataset.color;
    const hex = effectiveColor(id);
    row.querySelector("[data-hex]").textContent = hex.toUpperCase();
    row.querySelector(".swatch").style.setProperty("--sw", hex);
    const input = row.querySelector("[data-color-input]");
    // Don't fight the open picker while the user drags in it.
    if (document.activeElement !== input) input.value = hex;
    row.querySelector("[data-reset-color]").disabled = !serviceColors[id];
    row.querySelectorAll(".preset").forEach((b) => b.classList.toggle("on", b.dataset.preset === hex));
  });
}

/** Say "there is more below" only while a settings group really is cut off. */
function syncSettingsScroll() {
  const el = document.querySelector(".settings-body");
  if (!el) return;
  const more = el.scrollHeight - el.clientHeight > 1;
  el.classList.toggle("overflowing", more && el.scrollTop + el.clientHeight < el.scrollHeight - 2);
}

function renderAccounts() {
  renderServiceSettings();
  document.querySelectorAll("[data-acct]").forEach((b) => {
    const on = store.webLogins.includes(b.dataset.acct);
    b.disabled = !on && (!serviceEnabled(b.dataset.acct) || !!store.servicePending);
    b.classList.toggle("on", on);
    b.textContent = t(on ? "signOut" : "signIn");
    b.title = on ? t("signOutTitle") : "";
  });
  renderAntigravityAccounts();
}

// The native process owns this preference so even the first background poll
// honours it. Only browser previews keep a temporary in-memory selection.
let serviceError = "";

async function loadServiceSettings() {
  if (PREVIEW) return;
  try {
    const ids = await invoke("disabled_services");
    if (!Array.isArray(ids)) throw new Error();
    store.disabledServices = ids;
    serviceError = "";
  } catch (_) {
    store.disabledServices = null;
    serviceError = "serviceLoadError";
  }
}

function renderServiceSettings() {
  const list = document.getElementById("service-list");
  const ids = serviceIds();
  const key = [document.documentElement.lang, ...ids].join();
  if (list.dataset.ids !== key) {
    list.dataset.ids = key;
    list.innerHTML = ids.map(id => `<label>
      <input type="checkbox" data-service="${id}" aria-describedby="service-hint">
      <span>${esc(id === "antigravity" ? t("agFollowLocal") : serviceLabel(id))}<bdi class="ag-email" dir="ltr"></bdi></span></label>`).join("");
  }
  for (const input of list.querySelectorAll("input")) {
    const id = input.dataset.service;
    const email = store.agIdentities.get(id) || "";
    input.parentElement.classList.toggle("with-identity", !!email);
    input.nextElementSibling.querySelector(".ag-email").textContent = email;
    if (store.servicePending !== id) input.checked = serviceEnabled(id);
    input.disabled = !store.disabledServices || !!store.servicePending || !!store.agPending;
  }
  const error = document.getElementById("service-error");
  error.hidden = !serviceError;
  error.textContent = serviceError ? t(serviceError) : "";
  const retry = document.getElementById("service-retry");
  retry.hidden = store.disabledServices !== null;
  retry.disabled = !!store.servicePending;
  const agOff = !serviceEnabled("antigravity") || !!store.servicePending;
  document.getElementById("gemini-renew").disabled = agOff;
  document.getElementById("codex-renew").disabled = !serviceEnabled("codex") || !!store.servicePending;
  for (const b of document.querySelectorAll('[data-setting="agSource"] button')) b.disabled = agOff;
}

function bindServiceSettings(onChange) {
  async function update(id, enabled) {
    if (store.servicePending || store.agPending) return;
    store.servicePending = id || "load";
    serviceError = "";
    renderAccounts();
    try {
      if (!id) {
        await loadServiceSettings();
      } else if (PREVIEW) {
        const ids = new Set(store.disabledServices);
        if (enabled) ids.delete(id);
        else ids.add(id);
        store.disabledServices = [...ids];
      } else {
        const ids = await invoke("set_service_enabled", { id, enabled });
        if (!Array.isArray(ids)) throw new Error();
        store.disabledServices = ids;
      }
    } catch (_) {
      serviceError = "serviceSaveError";
    } finally {
      store.servicePending = null;
      renderAccounts();
      renderColorRows();
      onChange();
    }
  }
  document.getElementById("service-list").addEventListener("change", e => {
    const input = e.target;
    if (input.dataset.service) update(input.dataset.service, input.checked);
  });
  document.getElementById("service-retry").addEventListener("click", () => update());
}

let accountError = null;
let removeTarget = null;

function renderAntigravityAccounts() {
  // A confirmation belongs to the identity the user saw when clicking Remove.
  if (removeTarget && removeTarget.email !== store.agIdentities.get(removeTarget.id)) removeTarget = null;
  const box = document.getElementById("ag-slots");
  const add = document.getElementById("ag-add");
  const busy = PREVIEW || !!store.agPending || !!store.servicePending;
  add.disabled = busy || !store.disabledServices || (!store.agAccounts && !accountError);
  add.textContent = t(store.agPending === "add" ? "agSigningIn" :
    !store.agAccounts && accountError ? "agRetry" : "agAdd");
  const disabled = busy ? " disabled" : "";
  box.innerHTML = (store.agAccounts || []).map(id => {
    const label = serviceLabel(id);
    const confirm = removeTarget?.id === id;
    return `<div class="setting acct">
      <span class="acct-name"><span class="tile antigravity">${tileGlyph(id)}</span>
        <span><b>${esc(label)}</b>${identityHtml(id)}</span></span>
      ${confirm ? `<div class="ag-confirm">
        <p>${esc(t("agRemoveHint"))}</p>
        <button class="pill" type="button" data-ag-cancel${disabled}>${esc(t("agCancel"))}</button>
        <button class="pill" type="button" data-ag-confirm="${id}"${disabled}>${esc(t("agConfirm"))}</button>
      </div>` : `<button class="pill" type="button" data-ag-remove="${id}"${disabled}
        aria-label="${esc(label)} · ${esc(t("agRemove"))}">${esc(t(store.agPending === id ? "agRemoving" : "agRemove"))}</button>`}
    </div>`;
  }).join("");
  const error = document.getElementById("ag-error");
  error.hidden = !accountError;
  if (accountError) {
    const { id, code } = accountError;
    const messages = t("agErrors");
    const message = Object.hasOwn(messages, code) ? messages[code] : messages.unavailable;
    error.textContent = id ? accountLabel(id) + " · " + message : message;
  }
  syncSettingsScroll();
}

// Native code assigns ids. Neither email addresses nor credentials are
// arguments to an account command. Errors crossing the bridge are untrusted.
async function updateAntigravityAccounts(action, onChange) {
  if (PREVIEW || store.agPending || store.servicePending) return;
  const id = isAgProfile(action) ? action : null;
  if (id && (!store.agAccounts?.includes(id) || removeTarget?.id !== id ||
      removeTarget.email !== store.agIdentities.get(id))) return;
  removeTarget = null;
  store.agPending = action;
  accountError = null;
  renderAccounts();
  try {
    const ids = id ? await invoke("antigravity_disconnect", { id })
      : await invoke(action === "add" ? "antigravity_add" : "antigravity_accounts");
    if (!Array.isArray(ids)) throw new Error();
    const previous = store.agAccounts || [];
    store.agAccounts = [...new Set(ids.filter(isAgProfile))];
    if (action !== "list") {
      // Keep existing accounts and their history even when numbering is sparse.
      const changed = id ? [id] : store.agAccounts.filter(slot => !previous.includes(slot));
      for (const slot of changed) {
        if (store.disabledServices)
          store.disabledServices = store.disabledServices.filter(item => item !== slot);
        try {
          clearSlotHistory(slot);
          clearSlotDaily(slot);
          resetColor(slot);
        } catch (_) {
          accountError = { id: slot, code: "storage" };
        }
      }
    }
    renderColorRows();
    applyColors();
  } catch (code) {
    if (action === "list" && code === "unsupported_platform") {
      document.getElementById("ag-accounts").hidden = true;
      store.agAccounts = [];
    } else {
      accountError = { id, code: typeof code === "string" ? code : "unavailable" };
    }
  } finally {
    if (store.agAccounts) {
      for (const key of store.agIdentities.keys()) {
        if (isAgProfile(key) && !store.agAccounts.includes(key)) store.agIdentities.delete(key);
      }
    }
    store.agPending = null;
    renderAccounts();
    onChange();
  }
}

// -------------------------------------------------------- settings bindings

function bindSettings() {
  const notify = document.getElementById("notify");
  const recovery = document.getElementById("recovery");
  function syncNotifications() {
    recovery.disabled = !settings.notify;
    document.querySelectorAll('[data-setting="warning"] button').forEach(b => b.disabled = !settings.notify);
    if (!PREVIEW) invoke("set_notify_enabled", {
      enabled: settings.notify, warning: Number(settings.warning), recovery: settings.recovery,
    }).catch(() => {});
  }
  recovery.checked = settings.recovery;
  recovery.addEventListener("change", () => {
    settings.recovery = recovery.checked;
    localStorage.setItem("recovery", settings.recovery ? "1" : "0");
    syncNotifications();
  });
  document.querySelectorAll(".seg[data-setting]").forEach((seg) =>
    seg.addEventListener("click", (e) => {
      const b = e.target.closest("button");
      if (!b) return;
      const key = seg.dataset.setting;
      // The Custom pill records instead of storing a value, and clicking it
      // again while it listens is the way out of listening.
      if (b.hasAttribute("data-custom")) {
        beginShortcutRecording();
        return;
      }
      if (recording) cancelShortcutRecording();
      // The shortcut has its own setter, so the last chosen chord is kept.
      if (key === "shortcut") setShortcut(b.dataset.value);
      else {
        settings[key] = b.dataset.value;
        localStorage.setItem(key, settings[key]);
      }
      if (key === "warning") syncNotifications();
      if (key === "tray") invoke("set_tray_mode", { mode: settings.tray }).catch(() => {});
      // A new Antigravity source is asked straight away, not at the next poll.
      if (key === "agSource" && !PREVIEW)
        invoke("set_antigravity_source", { source: settings.agSource }).then(refresh).catch(() => {});
      if (key === "shortcut") applyShortcut();
      if (key === "lang") syncLang();
      // 外观 repaints the whole page from the new palette, before the views
      // below are laid out again.
      if (key === "theme") applyTheme();
      applyI18n();
      render();
    })
  );

  const auto = document.getElementById("autostart");
  if (!PREVIEW) invoke("get_autostart").then((v) => (auto.checked = !!v)).catch(() => {});
  auto.addEventListener("change", () => {
    if (PREVIEW) return;
    invoke("set_autostart", { enabled: auto.checked }).then((v) => (auto.checked = !!v)).catch(() => (auto.checked = !auto.checked));
  });

  notify.checked = settings.notify;
  notify.addEventListener("change", () => {
    settings.notify = notify.checked;
    localStorage.setItem("notify", settings.notify ? "1" : "0");
    syncNotifications();
  });
  syncNotifications();

  const renew = document.getElementById("gemini-renew");
  renew.checked = settings.geminiRenew;
  renew.addEventListener("change", () => {
    settings.geminiRenew = renew.checked;
    localStorage.setItem("gemini-renew", settings.geminiRenew ? "1" : "0");
    if (!PREVIEW) invoke("set_gemini_renewal", { enabled: settings.geminiRenew }).then(refresh).catch(() => {});
  });

  const codexRenew = document.getElementById("codex-renew");
  codexRenew.checked = settings.codexRenew;
  codexRenew.addEventListener("change", () => {
    settings.codexRenew = codexRenew.checked;
    localStorage.setItem("codex-renew", settings.codexRenew ? "1" : "0");
    if (!PREVIEW) invoke("set_codex_renewal", { enabled: settings.codexRenew }).then(refresh).catch(() => {});
  });

  const hide = document.getElementById("hide-disconnected");
  hide.checked = settings.hideDisconnected;
  hide.addEventListener("change", () => {
    settings.hideDisconnected = hide.checked;
    localStorage.setItem("hide-disconnected", settings.hideDisconnected ? "1" : "0");
    render();
  });

  // 面板透明度: a slider that thins the panel while it is dragged. Only the
  // panel's surfaces take the alpha; the text and the tiles never fade.
  const opacity = document.getElementById("set-opacity");
  opacity.value = String(settings.opacity);
  opacity.addEventListener("input", () => {
    settings.opacity = normalizeOpacity(opacity.value);
    localStorage.setItem("opacity", String(settings.opacity));
    applyOpacity();
  });

  const edgeSwitch = document.getElementById("edge-hide");
  // Wayland lets no app move its own window, so tucking has nothing to do
  // there: the switch is off and says why instead of pretending.
  if (store.wayland) settings.edgeTuck = false;
  edgeSwitch.checked = settings.edgeTuck;
  edgeSwitch.disabled = store.wayland;
  if (store.wayland) edgeSwitch.closest(".setting").title = t("edgeWayland");
  edgeSwitch.addEventListener("change", () => {
    settings.edgeTuck = edgeSwitch.checked;
    localStorage.setItem("edge-hide", settings.edgeTuck ? "1" : "0");
    syncDockEdge();
    if (!PREVIEW) invoke("set_edge_enabled", { enabled: settings.edgeTuck }).catch(() => {});
  });
  if (!PREVIEW) invoke("set_edge_enabled", { enabled: settings.edgeTuck }).catch(() => {});

  // "Check for updates": a manual check answers whatever the 24h throttle
  // says, and the note under the button repeats the answer in words.
  const check = document.getElementById("check-update");
  check.addEventListener("click", async () => {
    check.disabled = true;
    const note = document.getElementById("update-note");
    note.hidden = true;
    const res = await manualCheck();
    check.disabled = false;
    if (res.ok && res.update) {
      paintUpdate();
      note.textContent = t("updateAvailable")(res.update.version);
    } else if (res.ok) {
      note.textContent = t("upToDate");
    } else {
      note.textContent = t("updateUnreachable");
    }
    note.hidden = false;
  });
}

function bindColorRows() {
  // Colors: the native picker streams "input" while it is open, so the rings
  // and bars repaint as the user drags through it.
  const colorRows = document.getElementById("color-rows");
  colorRows.addEventListener("input", (e) => {
    const input = e.target.closest("[data-color-input]");
    const row = input && input.closest(".color-row");
    if (row) setColor(row.dataset.color, input.value);
  });
  colorRows.addEventListener("click", (e) => {
    const row = e.target.closest(".color-row");
    if (!row) return;
    const preset = e.target.closest("[data-preset]");
    if (preset) setColor(row.dataset.color, preset.dataset.preset);
    else if (e.target.closest("[data-reset-color]")) resetColor(row.dataset.color);
  });
  document.getElementById("colors-reset-all").addEventListener("click", resetAllColors);
}

function bindAccounts(onChange) {
  document.getElementById("ag-add").addEventListener("click", () => {
    updateAntigravityAccounts(store.agAccounts ? "add" : "list", onChange);
  });
  document.getElementById("ag-slots").addEventListener("click", (event) => {
    const button = event.target.closest("button");
    if (!button || button.disabled) return;
    if (button.dataset.agConfirm) {
      updateAntigravityAccounts(button.dataset.agConfirm, onChange);
      return;
    }
    const previous = removeTarget?.id;
    const id = button.dataset.agRemove;
    removeTarget = id ? { id, email: store.agIdentities.get(id) } : null;
    renderAntigravityAccounts();
    const selector = removeTarget ? "[data-ag-cancel]" : `[data-ag-remove="${previous}"]`;
    document.querySelector(selector)?.focus();
  });
  updateAntigravityAccounts("list", onChange);
  document.querySelectorAll("[data-acct]").forEach((b) =>
    b.addEventListener("click", () => {
      const id = b.dataset.acct;
      if (store.webLogins.includes(id)) {
        invoke("web_logout", { id }).then(loadLogins).catch(() => {});
      } else signIn(id);
    })
  );
}

export {
  loadServiceSettings, bindServiceSettings,
  renderColorRows, syncColorRows, renderAccounts, syncSettingsScroll,
  bindSettings, bindColorRows, bindAccounts,
};
