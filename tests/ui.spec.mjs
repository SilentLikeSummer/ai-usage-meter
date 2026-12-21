// UI regression suite for the popover, run against the plain sources served
// as-is (`python3 -m http.server 4173 -d src`) — the app itself has no build
// step, so neither does this suite: Playwright loads `src/` directly.
//
// Covers the three views × zh/en × dark/light × the demo states, the global
// shortcut recorder's rules, and the reasons a Dock tile carries in its title.
// `UI_PORT` picks the port the page is served on (default 4173).
import { test, expect } from "@playwright/test";

const PORT = process.env.UI_PORT || "4173";
const url = (q = "") => `http://127.0.0.1:${PORT}/${q}`;

// Frozen time so countdowns and sparkline samples read the same on every run,
// and an empty `localStorage` at the start of every test — but only on the
// test's first page. The app keeps its choices there, and a test that walks
// from Settings to the Dock has to find what Settings stored; `sessionStorage`
// survives those navigations and remembers the wipe, while a new test gets a
// fresh context and so starts empty again.
const NOW = 1766366400000;
test.beforeEach(async ({ context }) => {
  await context.addInitScript(`(() => {
    Date.now = () => ${NOW};
    Date.prototype.getTime = () => ${NOW};
    try {
      if (sessionStorage.getItem("ui-spec-fresh")) return;
      sessionStorage.setItem("ui-spec-fresh", "1");
      localStorage.clear();
    } catch (_) {}
  })()`);
});

// The shortcut control: the Custom pill, and the preset that stands for
// ⌘⇧U / Ctrl+Shift+U. `localStorage` holds no `shortcut` until the user picks
// one — the preset is only the fallback the page reads, so "nothing was
// overwritten" means that preset is still the one switched on.
const customPill = (page) => page.locator("#sc-custom");
const presetU = (page) =>
  page.locator(
    '.seg[data-setting="shortcut"] button[data-value="CommandOrControl+Shift+U"]'
  );
const storedShortcut = (page, key = "shortcut") =>
  page.evaluate((k) => localStorage.getItem(k), key);

// A computed style, and the alpha channel of a colour string (`rgba(…)` or the
// `color(srgb … / a)` a color-mix() comes back as): how the suite asserts what
// was actually painted rather than what was asked for.
const computed = (page, sel, prop) =>
  page.evaluate(
    ([s, p]) => getComputedStyle(document.querySelector(s))[p],
    [sel, prop]
  );
const alphaOf = (color) => {
  const nums = (String(color).match(/-?[\d.]+/g) || []).map(Number);
  return nums.length > 3 ? nums[3] : 1;
};
// The r/g/b a colour string carries, in 0–255, whichever way it is written.
const channelsOf = (color) => {
  const s = String(color).trim();
  const nums = (s.match(/-?[\d.]+/g) || []).map(Number);
  // `color(srgb …)` carries 0–1 channels; `rgb()` carries 0–255.
  return nums.slice(0, 3).map((v) => Math.round(s.startsWith("color(") ? v * 255 : v));
};

async function expectPresetChordHeld(page) {
  await expect(customPill(page)).toHaveText(/^(Custom|自定义)$/);
  await expect(customPill(page)).not.toHaveClass(/\bon\b/);
  await expect(presetU(page)).toHaveClass(/\bon\b/);
  await expect(presetU(page)).toHaveText(/Ctrl\+Shift\+U|⌘⇧U/);
  expect(await storedShortcut(page)).toBeNull();
  expect(await storedShortcut(page, "last-shortcut")).toBe(
    "CommandOrControl+Shift+U"
  );
}

// A page run with zero console errors and zero page errors is the baseline for
// every view: the module split must not so much as warn.
test.describe("no errors, no overflow, across views, languages and states", () => {
  const cases = [
    ["rings", "/"],
    ["rings, down", "/?state=down"],
    ["rings, changed", "/?state=changed"],
    ["rings, mixed", "/?state=mixed"],
    ["rings, empty", "/?state=empty"],
    ["rings, zh", "/?lang=zh"],
    ["rings, zh, down", "/?lang=zh&state=down"],
    ["rings, zh, changed", "/?lang=zh&state=changed"],
    ["rings, used mode", "/?mode=used"],
    ["rings, wayland", "/?wayland=1"],
    ["dock", "/?view=dock"],
    ["dock, three, hidden", "/?view=dock&state=three&hide=1"],
    ["dock, wayland", "/?view=dock&wayland=1"],
    ["dock, zh", "/?view=dock&lang=zh"],
    ["dock, zh, down", "/?view=dock&lang=zh&state=down"],
    ["dock, changed", "/?view=dock&state=changed"],
    ["settings", "/?view=settings"],
    ["settings, zh", "/?view=settings&lang=zh"],
    // The appearance switch: a forced face has to paint on the other kind of
    // desktop too, and its row has to fit beside the language one.
    ["settings, zh, forced light", "/?view=settings&lang=zh&theme=light"],
    ["rings, forced dark", "/?theme=dark"],
    ["dock, forced light", "/?view=dock&theme=light"],
    ["dock, zh, forced dark", "/?view=dock&lang=zh&theme=dark"],
    // Panel opacity: the thinner surfaces have to keep the text on them.
    ["rings, opacity 60", "/?opacity=60"],
    ["dock, opacity 60", "/?view=dock&opacity=60"],
    ["settings, zh, opacity 60", "/?view=settings&lang=zh&opacity=60"],
  ];

  for (const dark of [true, false]) {
    test.describe(dark ? "dark" : "light", () => {
      test.use({ colorScheme: dark ? "dark" : "light" });
      for (const [name, path] of cases) {
        test(`${name} (${dark ? "dark" : "light"})`, async ({ page }) => {
          const consoleErrors = [];
          const pageErrors = [];
          page.on("console", (m) => {
            if (m.type() === "error") consoleErrors.push(m.text());
          });
          page.on("pageerror", (e) => pageErrors.push(String(e)));

          await page.goto(url(path));
          await page.waitForTimeout(600);

          expect(pageErrors, "page errors").toEqual([]);
          expect(consoleErrors, "console errors").toEqual([]);

          // Nothing may stick out of the window: the popover sizes itself.
          const overflow = await page.evaluate(
            () =>
              document.documentElement.scrollWidth -
              document.documentElement.clientWidth
          );
          expect(overflow, "horizontal overflow").toBeLessThanOrEqual(0);
        });
      }
    });
  }
});

test.describe("global shortcut recorder", () => {
  test.beforeEach(async ({ page }) => {
    await page.goto(url("/?view=settings"));
    await page.waitForTimeout(400);
  });

  test("rejects a bare letter", async ({ page }) => {
    await page.click("#sc-custom");
    await page.keyboard.press("b");
    // It says what a chord needs instead of taking the letter, and keeps
    // listening: the pill still asks for keys, the note explains.
    const note = page.locator("#shortcut-note");
    await expect(note).toBeVisible();
    await expect(note).toContainText(/Hold .*with a key|按住 .*再加一个键/);
    await expect(customPill(page)).toHaveText(/Press keys…|请按组合键…/);
    await expect(customPill(page)).toHaveClass(/\brec\b/);
    // The chord the settings came with is untouched, in the controls and in
    // what is stored: nothing was recorded.
    await expect(presetU(page)).toHaveClass(/\bon\b/);
    expect(await storedShortcut(page)).toBeNull();
    // Esc is the way out, and it leaves the chord where it was.
    await page.keyboard.press("Escape");
    await expectPresetChordHeld(page);
    await expect(note).toBeHidden();
  });

  test("accepts a bare function key", async ({ page }) => {
    await page.click("#sc-custom");
    await page.keyboard.press("F7");
    await expect(page.locator("#sc-custom")).toHaveText(/^F7$/);
    await expect(page.locator("#shortcut-note")).toBeHidden();
  });

  test("records a modifier chord", async ({ page }) => {
    await page.click("#sc-custom");
    await page.keyboard.down("Control");
    await page.keyboard.down("Shift");
    await page.keyboard.press("k");
    await page.keyboard.up("Shift");
    await page.keyboard.up("Control");
    const mac = await page.evaluate(() => navigator.platform.startsWith("Mac"));
    await expect(page.locator("#sc-custom")).toHaveText(mac ? "⌃⇧K" : "Ctrl+Shift+K");
  });

  test("Escape cancels without overwriting", async ({ page }) => {
    await page.click("#sc-custom");
    await expect(customPill(page)).toHaveText(/Press keys…|请按组合键…/);
    await page.keyboard.press("Escape");
    // The pill goes back to its idle word; the preset is still the chord.
    await expectPresetChordHeld(page);
  });

  test("Tab leaves the recorder and keeps the chord", async ({ page }) => {
    await page.click("#sc-custom");
    await page.keyboard.press("Tab");
    await expectPresetChordHeld(page);
  });

  test("Ctrl+Tab switches away instead of being recorded", async ({ page }) => {
    await page.click("#sc-custom");
    await page.keyboard.down("Control");
    await page.keyboard.press("Tab");
    await page.keyboard.up("Control");
    await expectPresetChordHeld(page);
  });
});

test.describe("the Dock view's controls", () => {
  test("toggle remembers the last shortcut, not the first preset", async ({
    page,
  }) => {
    // Record F7 in settings first: the chord is stored under `shortcut`, and
    // under `last-shortcut` as the one the switches come back to.
    await page.goto(url("/?view=settings"));
    await page.waitForTimeout(400);
    await page.click("#sc-custom");
    await page.keyboard.press("F7");
    await expect(customPill(page)).toHaveText(/^F7$/);
    expect(await storedShortcut(page)).toBe("F7");

    // Dock's switch turns it off and back on to the recorded chord — the page
    // reads `shortcut` / `last-shortcut` afresh, so this walks the storage.
    await page.goto(url("/?view=dock&colors=1"));
    await page.waitForTimeout(500);
    await expect(page.locator("#dock-shortcut")).toHaveText(/^F7$/);
    await page.click("#dock-shortcut");
    await expect(page.locator("#dock-shortcut")).toHaveText(/Off|关闭/);
    expect(await storedShortcut(page)).toBe("");
    expect(await storedShortcut(page, "last-shortcut")).toBe("F7");
    await page.click("#dock-shortcut");
    await expect(page.locator("#dock-shortcut")).toHaveText(/^F7$/);
    expect(await storedShortcut(page)).toBe("F7");
  });

  test("colours drawer opens, paints and resets", async ({ page }) => {
    await page.goto(url("/?view=dock&colors=1"));
    await page.waitForTimeout(500);
    await expect(page.locator(".cb-item")).toHaveCount(5);
    await page
      .locator('.cb-item[data-color="claude"] [data-color-input]')
      .evaluate((el) => {
        el.value = "#ff0000";
        el.dispatchEvent(new Event("input", { bubbles: true }));
      });
    await expect(
      page.locator('.cb-item[data-color="claude"] [data-hex]')
    ).toHaveText("#FF0000");
    await page.locator('.cb-item[data-color="claude"] [data-reset-color]').click();
    await expect(
      page.locator('.cb-item[data-color="claude"] [data-hex]')
    ).toHaveText("#FFFFFF");
  });

  test("window width follows the tiles", async ({ page }) => {
    // `state=three` leaves two services unconnected; `hide=1` is what takes
    // their tiles out of the Dock, so three are left to size the window.
    await page.goto(url("/?view=dock&state=three&hide=1"));
    await page.waitForTimeout(500);
    await expect(page.locator("#dock .cell")).toHaveCount(3);
    expect(await page.evaluate(() => document.getElementById("panel").style.width)).toBe(
      "496px"
    );
    await page.goto(url("/?view=dock"));
    await page.waitForTimeout(500);
    await expect(page.locator("#dock .cell")).toHaveCount(5);
    expect(await page.evaluate(() => document.getElementById("panel").style.width)).toBe(
      "788px"
    );
  });
});

test.describe("a Dock tile says why it is quiet", () => {
  const cases = [
    ["down", "codex", /Couldn't reach ChatGPT \(timed out\)\./],
    ["changed", "grok", /answered in a format this app doesn't recognise/],
    ["mixed", "copilot", /^Login expired$/],
  ];
  for (const [state, id, re] of cases) {
    test(`state=${state} — ${id}`, async ({ page }) => {
      await page.goto(url(`/?view=dock&state=${state}`));
      await page.waitForTimeout(500);
      await expect(page.locator(`.cell[data-id="${id}"]`)).toHaveAttribute(
        "title",
        re
      );
    });
  }
  test("a connected tile carries no title", async ({ page }) => {
    await page.goto(url("/?view=dock"));
    await page.waitForTimeout(500);
    expect(await page.locator('.cell[data-id="claude"]').getAttribute("title")).toBeNull();
  });
});

test.describe("the rings popover says why a row is quiet", () => {
  test("changed API names the app, not the login", async ({ page }) => {
    await page.goto(url("/?state=changed"));
    await page.waitForTimeout(500);
    await expect(page.locator(".svc.grok .svc-msg")).toContainText(
      /its API has probably changed/
    );
    await expect(page.locator(".svc.grok .inline-btn")).toHaveCount(0);
  });
  test("a timed-out row says what happened, in this language", async ({
    page,
  }) => {
    await page.goto(url("/?lang=zh&state=down"));
    await page.waitForTimeout(500);
    await expect(page.locator(".svc.codex .svc-msg")).toContainText(/暂时连不上|超时/);
  });
  test("the hero reads the tightest window", async ({ page }) => {
    await page.goto(url("/?lang=zh"));
    await page.waitForTimeout(500);
    await expect(page.locator(".hero-num")).toContainText(/^[0-9]+%$/);
  });
});

test.describe("view switching and the language switch", () => {
  test("footer seg switches to the Dock and back", async ({ page }) => {
    await page.goto(url("/"));
    await page.waitForTimeout(400);
    await page.click('.bottom .view-seg [data-view="dock"]');
    await expect(page.locator("#panel")).toHaveAttribute("data-view", "dock", {
      timeout: 2000,
    });
    await expect(page.locator("#view-dock")).toBeVisible();
    await page.click('.dock-bar .view-seg [data-view="concentric"]');
    await expect(page.locator("#panel")).toHaveAttribute("data-view", "concentric");
    // The choice survives a reload.
    await page.reload();
    await page.waitForTimeout(400);
    await expect(page.locator("#panel")).toHaveAttribute("data-view", "concentric");
  });

  test("settings language switch repaints everything", async ({ page }) => {
    await page.goto(url("/?view=settings"));
    await page.waitForTimeout(400);
    await page.click('[data-setting="lang"] [data-value="zh"]');
    await expect(page.locator(".brand-name")).toHaveText("AI 用量");
    await expect(page.locator("html")).toHaveAttribute("lang", "zh-CN");
  });
});

// ------------------------------------------------------------ web logins
// `web-logins` is how Rust tells the page that a sign-in finished — or was
// forgotten — while the panel is open. The suite serves `src/` with no Tauri
// behind it, so a test that wants that listener has to stand in for the
// bridge: `window.__TAURI__` is what makes the page boot in app mode rather
// than preview mode, and the stub keeps every `listen` callback so the test
// can emit the event the way Rust does.
const TAURI_STUB = `(() => {
  const events = {};
  window.__TAURI_EVENTS__ = events;
  window.__TAURI__ = {
    core: {
      invoke: async (cmd, args) => {
        (window.__CALLS__ ||= []).push({ cmd, args });
        if (cmd === "app_info") return { version: "0.8.1", platform: "linux", wayland: false };
        if (cmd === "get_status") return window.__STATUS__ || [];
        if (cmd === "disabled_services") {
          if (window.__SERVICE_LOAD_FAILED__) throw "private load detail";
          return window.__DISABLED__ || [];
        }
        if (cmd === "set_service_enabled") {
          if (window.__SERVICE_WRITE_FAILED__) throw "private save detail";
          const disabled = new Set(window.__DISABLED__ || []);
          if (args.enabled) disabled.delete(args.id);
          else disabled.add(args.id);
          return window.__DISABLED__ = [...disabled];
        }
        if (cmd === "edge_state") return { edge: "none", hidden: false };
        if (cmd === "web_logins") return [];
        if (cmd === "antigravity_accounts") {
          if (window.__AG_ERROR__) throw window.__AG_ERROR__;
          return window.__AG_IDS__ || [];
        }
        if (cmd === "antigravity_identities") return window.__AG_EMAILS__ || {};
        if (cmd === "antigravity_add" || cmd === "antigravity_disconnect") {
          return new Promise((resolve, reject) => { window.__AG_ACTION__ = { resolve, reject }; });
        }
        return null;
      },
    },
    event: {
      listen: (name, cb, options) => {
        if (name === "antigravity-identities" && options?.target !== "main") return;
        (events[name] || (events[name] = [])).push(cb);
        return Promise.resolve(() => {});
      },
    },
  };
})();`;

const emit = (page, name, payload) =>
  page.evaluate(
    ([n, p]) => {
      const cbs = window.__TAURI_EVENTS__[n] || [];
      if (!cbs.length) return `no ${n} listener`;
      try {
        for (const cb of cbs) cb({ event: n, payload: p });
      } catch (e) {
        return String(e);
      }
      return null;
    },
    [name, payload]
  );

test.describe("the web-logins event", () => {
  test("a sign-in reported by Rust repaints the account row, live", async ({
    page,
  }) => {
    const errors = [];
    page.on("pageerror", (e) => errors.push(String(e)));
    page.on("console", (m) => m.type() === "error" && errors.push(m.text()));

    await page.addInitScript(TAURI_STUB);
    await page.goto(url("/"));
    await page.waitForTimeout(400);
    // The stub was picked up: boot registered its listeners instead of taking
    // the preview path.
    const names = await page.evaluate(() => Object.keys(window.__TAURI_EVENTS__));
    expect(names).toEqual(expect.arrayContaining(["usage", "web-logins"]));

    await page.click("#settings-btn");
    const claude = page.locator('#accounts [data-acct="claude"]');
    const grok = page.locator('#accounts [data-acct="grok"]');
    await expect(claude).toHaveText(/^(Sign in|登录)$/);

    // What Rust emits when the embedded login window comes back signed in.
    expect(await emit(page, "web-logins", ["claude"]), "the listener threw").toBeNull();
    await expect(claude).toHaveClass(/\bon\b/);
    await expect(claude).toHaveText(/^(Signed in|已登录)$/);
    await expect(grok).not.toHaveClass(/\bon\b/);

    // And when the account is signed out: the same event, a shorter list.
    expect(await emit(page, "web-logins", []), "the listener threw").toBeNull();
    await expect(claude).not.toHaveClass(/\bon\b/);
    await expect(claude).toHaveText(/^(Sign in|登录)$/);

    expect(errors, "console and page errors").toEqual([]);
  });
});

test.describe("independent Antigravity accounts", () => {
  const button = id => '[data-ag-remove="' + id + '"]';
  const row = id => '#services .svc.' + id;
  const reading = (id, usedPercent, delay) => ({
    id, label: id.startsWith("ag") ? "Antigravity " + id.slice(2) : id,
    state: "connected", source: "agy", fetchedAt: NOW / 1000, plan: "Pro",
    windows: [
      { kind: "ag_gemini_5h", usedPercent, resetsAt: NOW / 1000 + delay },
      { kind: "ag_gemini_weekly", usedPercent: 5, resetsAt: NOW / 1000 + 86400 },
    ],
  });
  const originals = ["claude", "codex", "grok", "antigravity", "copilot"]
    .map(id => reading(id, 12, 900));
  const extra = [reading("ag1", 26, 3600), reading("ag2", 68, 7200), reading("ag3", 95, 10800)];

  async function open(page, accounts) {
    await page.addInitScript(TAURI_STUB);
    await page.addInitScript(ids => { window.__AG_IDS__ = ids; }, accounts);
    await page.goto(url("/?lang=zh"));
    await page.waitForFunction(() => window.__TAURI_EVENTS__?.usage?.length);
    expect(await emit(page, "usage", originals.concat(extra))).toBeNull();
  }

  test("unsupported platforms retain the original settings", async ({ page }) => {
    await page.addInitScript(() => { window.__AG_ERROR__ = "unsupported_platform"; });
    await open(page, []);
    await page.click("#settings-btn");
    await expect(page.locator("#ag-accounts")).toBeHidden();
    await expect(page.locator("#accounts [data-acct]")).toHaveCount(2);
    await expect(page.locator("#services .svc")).toHaveCount(5);
  });

  test("empty list offers add, login is serialized and errors are localized", async ({ page }) => {
    await open(page, []);
    await expect(page.locator("#services .svc")).toHaveCount(5);
    await expect(page.locator("#dock .cell")).toHaveCount(5);
    await page.click("#settings-btn");
    await expect(page.locator("[data-ag-remove]")).toHaveCount(0);
    await expect(page.locator("#ag-accounts")).toContainText("1.5.28");
    await page.click("#ag-add");
    await expect(page.locator("#ag-add")).toBeDisabled();
    await expect(page.locator("#ag-add")).toContainText("登录中");
    expect(await page.evaluate(() => window.__CALLS__.filter(c => c.cmd === "antigravity_add")))
      .toEqual([{ cmd: "antigravity_add", args: {} }]);
    await page.evaluate(() => window.__AG_ACTION__.reject("isolation_failed"));
    await expect(page.locator("#ag-accounts [role=alert]")).toContainText("隔离");
    await expect(page.locator("#ag-add")).toBeEnabled();
    await page.click("#ag-add");
    await page.evaluate(() => window.__AG_ACTION__.reject("untrusted backend detail"));
    await expect(page.locator("#ag-accounts [role=alert]")).not.toContainText("untrusted");
    await page.click("#ag-add");
    // The usage event may arrive before the command promise settles.
    await emit(page, "usage", originals.concat(extra[1]));
    await page.evaluate(() => window.__AG_ACTION__.resolve(["ag2"]));
    await expect(page.locator(button("ag2"))).toHaveText("移除");
    await page.click("#back");
    await expect(page.locator("#services .svc")).toHaveCount(6);
    await expect(page.locator(row("ag2") + " .svc-value")).toContainText("32%");
  });

  test("a fourth account accepts early usage and identity events without persisting addresses", async ({ page }) => {
    const address = ["sample+" + "a".repeat(52), "example.invalid"].join("@");
    const original = ["original", "example.invalid"].join("@");
    await page.addInitScript(email => { window.__AG_EMAILS__ = { antigravity: email }; }, original);
    await open(page, ["ag1", "ag2", "ag3"]);
    await expect(page.locator(row("antigravity"))).toContainText(original);
    await page.click("#settings-btn");
    await page.click("#ag-add");
    await emit(page, "antigravity-identities", { ag25: address, antigravity: original,
      ag2: '<img src=x onerror=alert(1)>', codex: address });
    await emit(page, "usage", originals.concat(extra, reading("ag25", 15, 4000)));
    await expect(page.locator(row("ag25"))).toHaveCount(0);
    await page.evaluate(() => window.__AG_ACTION__.resolve(["ag1", "ag2", "ag3", "ag25"]));
    await expect(page.locator("#ag-slots")).toContainText(address);
    await expect(page.locator("#service-list")).toContainText(address);
    await expect(page.locator("#color-rows")).toContainText(address);
    await expect(page.locator("#service-list input")).toHaveCount(9);
    await expect(page.locator("#ag-slots img[onerror]")).toHaveCount(0);
    await expect(page.locator(row("codex"))).not.toContainText(address);
    await page.click("#insights summary");
    await expect(page.locator("#health")).toContainText(address);
    await page.locator("#save-daily").check();
    await page.locator('[data-service="ag25"]').uncheck();
    await expect(page.locator(row("ag25"))).toHaveCount(0);
    await expect(page.locator(button("ag25"))).toBeEnabled();
    await page.locator('[data-service="ag25"]').check();
    await emit(page, "usage", originals.concat(extra, reading("ag25", 15, 4000)));
    await page.click("#back");
    await expect(page.locator(row("ag25"))).toContainText(address);
    await expect(page.locator(row("ag25") + " .svc-value")).toContainText("85%");
    await page.click('.bottom [data-view="dock"]');
    await expect(page.locator("#dock-names")).toContainText(address);
    expect(await page.locator("#dock-names .ag-email").last().evaluate(el =>
      el.scrollWidth <= el.clientWidth && el.scrollHeight <= el.clientHeight)).toBe(true);
    expect(await page.evaluate(() => JSON.stringify([localStorage, window.__CALLS__]))).not.toContain(address);
    expect(await page.evaluate(() => [...document.querySelectorAll("*")].some(el =>
      [...el.attributes].some(a => a.value.includes("@"))))).toBe(false);
  });

  test("independent logins work with local account following turned off", async ({ page }) => {
    await page.addInitScript(() => { window.__DISABLED__ = ["antigravity"]; });
    await open(page, ["ag1", "ag2", "ag3"]);
    await expect(page.locator(row("antigravity"))).toHaveCount(0);
    await expect(page.locator("#services .ag-account")).toHaveCount(3);
    await page.click("#settings-btn");
    const local = page.locator('[data-service="antigravity"]');
    await expect(local).not.toBeChecked();
    await expect(local.locator("..")).toContainText("跟随本机 Antigravity");
    await expect(page.locator("#ag-add")).toBeEnabled();
    await expect(page.locator("#ag-slots [data-ag-remove]")).toHaveCount(3);
    await local.check();
    await emit(page, "usage", originals.concat(extra));
    await expect(page.locator(row("antigravity"))).toHaveCount(1);
    await local.uncheck();
    await emit(page, "usage", originals.concat(extra));
    await expect(page.locator(row("antigravity"))).toHaveCount(0);
    await expect(page.locator("#services .ag-account")).toHaveCount(3);
    expect(await page.evaluate(() => window.__CALLS__.filter(call =>
      call.cmd === "set_service_enabled").map(call => call.args))).toEqual([
        { id: "antigravity", enabled: true }, { id: "antigravity", enabled: false },
      ]);
  });

  test("profiles use email instead of numbered suffixes without changing the service keys", async ({ page }) => {
    const email = ["north", "example.invalid"].join("@");
    const other = ["south", "example.invalid"].join("@");
    await open(page, ["ag1", "ag3"]);
    await emit(page, "antigravity-identities", { ag1: other, ag3: email });
    await expect(page.locator(row("ag3") + " .svc-name")).toHaveText("Antigravity");
    await expect(page.locator(row("ag1") + " .ag-email")).toHaveText(other);
    await expect(page.locator("#hero-copy")).toContainText(email);
    await page.click("#settings-btn");
    await expect(page.locator("#ag-slots")).not.toContainText(/Antigravity\s+\d/);
    await expect(page.locator("#service-list")).not.toContainText(/Antigravity\s+\d/);
    await page.click("#insights summary");
    await page.locator("#save-daily").check();
    await expect(page.locator('#history-window option[value="ag3/ag_gemini_5h"]')).toContainText(email);
    await page.click(button("ag3"));
    await expect(page.locator('[data-ag-confirm="ag3"]')).toBeVisible();
    await emit(page, "antigravity-identities", { ag1: other });
    await expect(page.locator('[data-ag-confirm="ag3"]')).toHaveCount(0);
    await page.click("#back");
    await page.click('.bottom [data-view="dock"]');
    await expect(page.locator("#dock-names")).not.toContainText(/Antigravity\s+\d/);
    await expect(page.locator('#dock-logins [data-login="ag1"]')).toContainText(other);
    expect(await page.evaluate(() => JSON.stringify(localStorage))).not.toContain(other);
  });

  test("independent quotas, resets, picks and history survive confirmed removal", async ({ page }) => {
    await open(page, ["ag1", "ag2", "ag3"]);
    await expect(page.locator("#services .svc")).toHaveCount(8);
    await expect(page.locator("#rings [data-ring]")).toHaveCount(8);
    await expect(page.locator(row("ag1") + " .svc-value")).toContainText("74%");
    await expect(page.locator(row("ag2") + " .win-reset").first()).toContainText("2 小时");
    await expect(page.locator(row("ag3") + " .win-reset").first()).toContainText("3 小时");
    await expect(page.locator("#hero-copy")).toContainText("Antigravity");
    await expect(page.locator("#hero-copy")).not.toContainText(/Antigravity\s+\d/);
    for (const id of ["ag1", "ag2"]) await page.click(row(id) + " .win-tag");
    await page.click('.bottom [data-view="dock"]');
    await expect(page.locator("#dock .cell")).toHaveCount(8);
    await expect(page.locator('#dock .cell[data-id="ag3"] .num')).toHaveText("5");
    expect(await page.locator("#panel").evaluate(el => el.offsetWidth)).toBeLessThanOrEqual(900);
    expect(await page.locator(".dock-strip").evaluate(el => el.scrollWidth > el.clientWidth)).toBe(true);
    expect(await page.locator("#panel").evaluate(el => el.scrollWidth <= el.clientWidth)).toBe(true);
    await page.click('#dock-logins [data-login="ag2"]');
    expect(await page.locator("#panel").evaluate(el => el.offsetHeight)).toBeLessThanOrEqual(900);
    expect(await page.locator(".settings-body").evaluate(el => el.scrollHeight > el.clientHeight)).toBe(true);
    await page.click("#insights summary");
    await page.locator("#save-daily").check();
    await page.click(button("ag2"));
    await expect(page.locator("#ag-slots")).toContainText("不撤销 Google 授权");
    await page.click("[data-ag-cancel]");
    expect(await page.evaluate(() => window.__CALLS__.some(c => c.cmd === "antigravity_disconnect"))).toBe(false);
    await page.click(button("ag2"));
    await page.click('[data-ag-confirm="ag2"]');
    expect(await page.evaluate(() => window.__CALLS__.filter(c => c.cmd === "antigravity_disconnect")))
      .toEqual([{ cmd: "antigravity_disconnect", args: { id: "ag2" } }]);
    await page.evaluate(() => window.__AG_ACTION__.resolve(["ag1", "ag3"]));
    await expect(page.locator(button("ag2"))).toHaveCount(0);
    // A delayed response must not reinstate the removed slot.
    await emit(page, "usage", originals.concat(extra));
    await expect(page.locator("#dock .cell")).toHaveCount(7);
    await expect(page.locator(row("ag2"))).toHaveCount(0);
    const data = await page.evaluate(() => ({
      history: JSON.parse(localStorage.usageHistory),
      daily: Object.values(JSON.parse(localStorage.quotaDailyMinima))[0],
      picks: JSON.parse(localStorage.windowPick),
    }));
    for (const group of [data.history, data.daily]) {
      expect(group["ag1/ag_gemini_5h"]).toBeDefined();
      expect(group["ag2/ag_gemini_5h"]).toBeUndefined();
      expect(group["antigravity/ag_gemini_5h"]).toBeDefined();
    }
    expect(data.picks).toEqual({ ag1: "ag_gemini_5h" });
  });
});

// --------------------------------------------------------------- appearance
test.describe("the appearance switch", () => {
  // The two inks the palette itself sets, so a test can tell the faces apart
  // without trusting any one surface's colour.
  const INK = { dark: "rgb(244, 244, 245)", light: "rgb(24, 24, 27)" };
  const themeButton = (v) => `.seg[data-setting="theme"] button[data-value="${v}"]`;
  const savedTheme = (page) => page.evaluate(() => localStorage.getItem("theme"));

  test("Light wins over a dark desktop, and Auto hands it back", async ({ page }) => {
    await page.emulateMedia({ colorScheme: "dark" });
    await page.goto(url("/?view=settings"));
    await page.waitForTimeout(400);
    // Auto on a dark desktop paints dark, and says so.
    await expect(page.locator("html")).toHaveAttribute("data-theme", "auto");
    expect(await computed(page, "body", "color")).toBe(INK.dark);

    await page.click(themeButton("light"));
    await expect(page.locator("html")).toHaveAttribute("data-theme", "light");
    await expect(page.locator(themeButton("light"))).toHaveClass(/\bon\b/);
    // The panel goes pale although the desktop is still dark.
    expect(await computed(page, "body", "color")).toBe(INK.light);
    expect(channelsOf(await computed(page, "#panel", "backgroundColor"))).toEqual([250, 250, 250]);
    expect(await savedTheme(page)).toBe("light");

    await page.click(themeButton("auto"));
    await expect(page.locator("html")).toHaveAttribute("data-theme", "auto");
    expect(await computed(page, "body", "color")).toBe(INK.dark);
    expect(await savedTheme(page)).toBe("auto");
  });

  test("the Dock's tray takes the same face", async ({ page }) => {
    // The Dock has its own palette (surface, tray, ink) — it has to follow, not
    // just the popover's.
    await page.emulateMedia({ colorScheme: "dark" });
    await page.goto(url("/?view=dock&state=empty"));
    await page.waitForTimeout(500);
    expect(channelsOf(await computed(page, "#panel", "backgroundColor"))).toEqual([11, 11, 19]);

    // A dock panel has no Settings button of its own: a quiet squircle opens it.
    await page.click('#dock-logins [data-login="copilot"]');
    await expect(page.locator("#view-settings")).toBeVisible();
    await page.click(themeButton("light"));
    await expect(page.locator("html")).toHaveAttribute("data-theme", "light");
    await page.click("#back");
    await expect(page.locator("#view-dock")).toBeVisible();
    expect(channelsOf(await computed(page, "#panel", "backgroundColor"))).toEqual([247, 247, 249]);
    expect(await computed(page, ".view-dock .names span", "color")).toBe(INK.light);
  });

  test("the choice survives a reload", async ({ page }) => {
    await page.goto(url("/"));
    await page.waitForTimeout(400);
    await page.click("#settings-btn");
    await page.click(themeButton("dark"));
    await expect(page.locator("html")).toHaveAttribute("data-theme", "dark");
    expect(await savedTheme(page)).toBe("dark");

    await page.reload();
    await page.waitForTimeout(400);
    await expect(page.locator("html")).toHaveAttribute("data-theme", "dark");
    expect(await computed(page, "body", "color")).toBe(INK.dark);
  });

  test("Auto follows a system flip, down to the default colours", async ({ page }) => {
    await page.goto(url("/?view=settings"));
    await page.waitForTimeout(400);
    const hex = page.locator('.color-row[data-color="claude"] [data-hex]');
    await expect(hex).toHaveText("#D0704F"); // Claude on a light desktop
    await page.emulateMedia({ colorScheme: "dark" });
    await expect(page.locator("html")).toHaveAttribute("data-theme", "auto");
    expect(await computed(page, "body", "color")).toBe(INK.dark);
    // The rows read their defaults from the palette, so they follow along.
    await expect(hex).toHaveText("#E08A6B");
  });

  test("?theme= previews a face without saving it", async ({ page }) => {
    await page.emulateMedia({ colorScheme: "dark" });
    await page.goto(url("/?theme=light"));
    await page.waitForTimeout(400);
    await expect(page.locator("html")).toHaveAttribute("data-theme", "light");
    expect(await computed(page, "body", "color")).toBe(INK.light);
    // A preview, not a choice: nothing was stored…
    expect(await savedTheme(page)).toBeNull();
    // …and the control shows the face being previewed.
    await page.click("#settings-btn");
    await expect(page.locator(themeButton("light"))).toHaveClass(/\bon\b/);
  });

  test("names the three choices in both languages", async ({ page }) => {
    await page.goto(url("/?view=settings&lang=zh"));
    await page.waitForTimeout(400);
    await expect(page.locator(themeButton("auto"))).toHaveText("跟随系统");
    await expect(page.locator(themeButton("dark"))).toHaveText("深色");
    await expect(page.locator(themeButton("light"))).toHaveText("浅色");
    await page.click(themeButton("dark"));
    await expect(page.locator("html")).toHaveAttribute("data-theme", "dark");
  });
});

// ------------------------------------------------------------ panel opacity
test.describe("panel opacity", () => {
  const alpha = (page) =>
    page.evaluate(() =>
      document.documentElement.style.getPropertyValue("--panel-alpha").trim()
    );
  const saved = (page) => page.evaluate(() => localStorage.getItem("opacity"));
  const panelBg = (page) => computed(page, "#panel", "backgroundColor");

  test("the slider thins the panel, never the ink on it", async ({ page }) => {
    await page.goto(url("/?view=settings"));
    await page.waitForTimeout(400);
    // 100 % is the panel exactly as it always was.
    expect(await alpha(page)).toBe("1");
    await expect(page.locator("#opacity-value")).toHaveText("100%");
    const solid = await panelBg(page);
    const ink = await computed(page, "body", "color");
    const label = await computed(page, "#opacity-label", "color");

    await page.locator("#set-opacity").fill("75");
    await expect(page.locator("#opacity-value")).toHaveText("75%");
    expect(await alpha(page)).toBe("0.75");
    expect(await saved(page)).toBe("75");

    // The surface gives way: the light panel's 0.9 × 0.75.
    const thin = await panelBg(page);
    expect(alphaOf(thin)).toBeCloseTo(0.675, 2);
    expect(alphaOf(thin)).toBeLessThan(alphaOf(solid));
    // …while the text, its colour and the panel's own opacity are untouched.
    expect(await computed(page, "body", "color")).toBe(ink);
    expect(await computed(page, "#opacity-label", "color")).toBe(label);
    expect(await computed(page, "#panel", "opacity")).toBe("1");

    // The choice survives a restart.
    await page.reload();
    await page.waitForTimeout(400);
    expect(await alpha(page)).toBe("0.75");
    await expect(page.locator("#opacity-value")).toHaveText("75%");
    expect(await page.locator("#set-opacity").inputValue()).toBe("75");
  });

  test("?opacity=60 previews it in Rings and Dock, and stores nothing", async ({
    page,
  }) => {
    const errors = [];
    page.on("console", (m) => m.type() === "error" && errors.push(m.text()));
    page.on("pageerror", (e) => errors.push(String(e)));

    await page.goto(url("/?opacity=60"));
    await page.waitForTimeout(500);
    expect(await alpha(page)).toBe("0.6");
    expect(await saved(page)).toBeNull();
    expect(alphaOf(await panelBg(page))).toBeCloseTo(0.54, 2); // 0.9 × 0.6

    // The Dock's own surfaces are thinned the same way: panel and tray.
    await page.goto(url("/?view=dock&opacity=60"));
    await page.waitForTimeout(500);
    expect(await alpha(page)).toBe("0.6");
    expect(alphaOf(await panelBg(page))).toBeCloseTo(0.6, 2);
    const tray = await computed(page, "#dock", "backgroundColor");
    expect(alphaOf(tray)).toBeCloseTo(0.6, 2);
    expect(errors, "console and page errors").toEqual([]);
  });

  test("clamps what it is given", async ({ page }) => {
    await page.goto(url("/?opacity=5"));
    await page.waitForTimeout(300);
    expect(await alpha(page)).toBe("0.4");
    await page.goto(url("/?opacity=oops"));
    await page.waitForTimeout(300);
    expect(await alpha(page)).toBe("1");
  });
});

test.describe("the window tag picks which window a service shows", () => {
  test("rings: Auto shows the tightest pool window, a click cycles and persists", async ({ page }) => {
    await page.goto(url("/?instant"));
    await page.waitForTimeout(400);
    const row = page.locator(".svc.antigravity");
    const tag = row.locator(".win-tag");
    // Demo Antigravity: Claude/GPT 5h is the tightest of its four windows.
    await expect(tag).toHaveText("Claude/GPT · 5h");
    await expect(tag).not.toHaveClass(/pinned/);
    await expect(row.locator(".svc-value strong")).toHaveText("42%");
    await expect(row.locator(".win")).toHaveCount(4);
    await tag.click();
    await expect(row.locator(".win-tag")).toHaveText("Gemini · 5h");
    await expect(row.locator(".win-tag")).toHaveClass(/pinned/);
    await expect(row.locator(".svc-value strong")).toHaveText("66%");
    expect(await page.evaluate(() => JSON.parse(localStorage.getItem("windowPick")))).toEqual({
      antigravity: "ag_gemini_5h",
    });
    // …then each window in turn, and back to Auto.
    for (const label of ["Gemini · week", "Claude/GPT · 5h", "Claude/GPT · week"]) {
      await row.locator(".win-tag").click();
      await expect(row.locator(".win-tag")).toHaveText(label);
    }
    await row.locator(".win-tag").click();
    await expect(row.locator(".win-tag")).not.toHaveClass(/pinned/);
    await expect(row.locator(".win-tag")).toHaveText("Claude/GPT · 5h");
    // A one-window service has a static tag that is not a button.
    await expect(page.locator(".svc.grok .win-tag.static")).toHaveText("week");
  });

  test("dock: the tag under a squircle cycles too, in Chinese", async ({ page }) => {
    await page.goto(url("/?instant&lang=zh"));
    await page.waitForTimeout(300);
    await page.click('.bottom .view-seg [data-view="dock"]');
    await page.waitForTimeout(300);
    const cell = page.locator('#dock .cell[data-id="codex"]');
    await expect(cell.locator(".dock-tag")).toHaveText("5h");
    await cell.locator(".dock-tag").click();
    await expect(cell.locator(".dock-tag")).toHaveText("5h");
    await expect(cell.locator(".dock-tag")).toHaveClass(/pinned/);
    await cell.locator(".dock-tag").click();
    await expect(cell.locator(".dock-tag")).toHaveText("周");
    await expect(cell.locator(".num")).toHaveText("82");
  });

  test("settings offers the Antigravity data source", async ({ page }) => {
    await page.goto(url("/?view=settings"));
    await page.waitForTimeout(300);
    const seg = page.locator('.seg[data-setting="agSource"]');
    await expect(seg.locator("button.on")).toHaveAttribute("data-value", "auto");
    await seg.locator('[data-value="gemini_cli"]').click();
    await expect(seg.locator("button.on")).toHaveAttribute("data-value", "gemini_cli");
    expect(await page.evaluate(() => localStorage.getItem("agSource"))).toBe("gemini_cli");
  });
});

test.describe("quota reliability", () => {
  test.beforeEach(async ({ page }) => {
    await page.addInitScript(TAURI_STUB);
    await page.goto(url("/?lang=zh"));
    await page.waitForFunction(() => window.__TAURI_EVENTS__?.usage?.length);
  });

  function reading(used, minutes = 0, stale = false, reset = 7200) {
    return [{
      id: "codex", label: "ChatGPT", state: "connected", source: "session", stale,
      fetchedAt: NOW / 1000 - minutes * 60,
      windows: [
        { kind: "session", usedPercent: used, resetsAt: NOW / 1000 + reset },
        { kind: "weekly", usedPercent: 10, resetsAt: NOW / 1000 + 86400 },
      ],
    }];
  }

  test("pinning a quiet week cannot hide the binding limit or borrow its ETA", async ({ page }) => {
    expect(await emit(page, "usage", reading(20, 30))).toBeNull();
    expect(await emit(page, "usage", reading(40, 1))).toBeNull();
    const row = page.locator(".svc.codex");
    await expect(row.locator(".eta")).toHaveCount(1);
    await row.locator(".win-tag").click();
    await row.locator(".win-tag").click();
    await expect(row.locator(".eta")).toHaveCount(0);
    expect(await emit(page, "usage", reading(99))).toBeNull();
    await expect(row.locator(".svc-value")).toContainText("90%");
    await expect(page.locator(".hero-num")).toHaveText("1%");
    await expect(page.locator("#hero-copy")).not.toContainText("额度充足");
    await expect(page.locator(".cell.caution .reset")).toContainText("1%");
  });

  test("cached, stale and rolled-over readings do not feed a forecast", async ({ page }) => {
    const count = () => page.evaluate(() => JSON.parse(localStorage.usageHistory)["codex/session"].points.length);
    await emit(page, "usage", reading(20, 30));
    await emit(page, "usage", reading(20, 30));
    expect(await count()).toBe(1);
    await emit(page, "usage", reading(40, 20, true));
    expect(await count()).toBe(1);
    await expect(page.locator("#dock .stale [data-age]")).toContainText("20");
    await expect(page.locator("#dock-logins")).toContainText("上次读数");
    await expect(page.locator(".hero-num")).toHaveText("—");
    await emit(page, "usage", reading(50, 0, false, 18000));
    expect(await count()).toBe(1);
    await expect(page.locator(".eta")).toHaveCount(0);
  });

  test("restart restores Codex renewal and alert preferences", async ({ page }) => {
    await page.click("#settings-btn");
    await page.locator("#codex-renew").check();
    await page.locator("#recovery").check();
    await page.click('[data-setting="warning"] [data-value="25"]');
    await page.reload();
    await page.waitForFunction(() => window.__TAURI_EVENTS__?.usage?.length);
    expect(await page.evaluate(() => window.__CALLS__)).toEqual(expect.arrayContaining([
      { cmd: "set_codex_renewal", args: { enabled: true } },
      { cmd: "set_notify_enabled", args: { enabled: true, warning: 25, recovery: true } },
    ]));
  });

  test("daily lows are opt-in, scoped by window and deleted on opt-out", async ({ page }) => {
    expect(await emit(page, "usage", reading(40))).toBeNull();
    await page.click("#settings-btn");
    await page.click("#insights summary");
    await expect(page.locator("#health")).toContainText("本地会话记录");
    const toggle = page.locator("#save-daily");
    const bars = page.locator("#history-bars b");
    const stored = () => page.evaluate(() => localStorage.getItem("quotaDailyMinima"));
    await expect(toggle).not.toBeChecked();
    expect(await stored()).toBeNull();
    await toggle.check();
    await expect(bars).toHaveCount(7);
    await expect(bars.first()).toHaveText("—");
    await expect(bars.last()).toHaveText("60%");
    expect(await emit(page, "usage", reading(99, 0, true))).toBeNull();
    await expect(bars.last()).toHaveText("60%");
    expect(await emit(page, "usage", reading(55))).toBeNull();
    expect(await emit(page, "usage", reading(15))).toBeNull();
    await expect(bars.last()).toHaveText("45%");
    await page.selectOption("#history-window", "codex/weekly");
    await expect(bars.last()).toHaveText("90%");
    expect(Object.values(JSON.parse(await stored()))).toEqual([
      { "codex/session": 45, "codex/weekly": 90 },
    ]);
    await toggle.uncheck();
    await expect(page.locator("#weekly-history")).toBeHidden();
    expect(await stored()).toBeNull();
  });
});

test.describe("hide disconnected and expired accounts", () => {
  const quiet = (id, state) => ({ id, label: id, state, windows: [] });
  const active = {
    id: "antigravity", label: "Antigravity", state: "connected", fetchedAt: NOW / 1000,
    windows: ["ag_gemini_5h", "ag_gemini_weekly", "ag_3p_5h", "ag_3p_weekly"].map(kind =>
      ({ kind, usedPercent: 12, resetsAt: NOW / 1000 + 3600 })),
  };

  test.beforeEach(async ({ page }) => {
    await page.addInitScript(TAURI_STUB);
    await page.goto(url("/?hide=1&lang=zh"));
    await page.waitForFunction(() => window.__TAURI_EVENTS__?.usage?.length);
  });

  test("both views retain model pools and errors, and restore hidden logins when disabled", async ({ page }) => {
    const rows = [quiet("claude", "expired"), quiet("copilot", "expired"),
      quiet("grok", "not_connected"), quiet("codex", "unavailable"), active];
    expect(await emit(page, "usage", rows)).toBeNull();
    await expect(page.locator("#services .svc")).toHaveCount(2);
    await expect(page.locator("#services .svc.codex")).toBeVisible();
    await expect(page.locator("#services .svc.antigravity .win")).toHaveCount(4);
    await expect(page.locator("#services .svc.antigravity")).toContainText("Claude/GPT");
    await expect(page.locator('#rings [data-ring="claude"]')).toHaveCount(0);
    await page.click('.bottom [data-view="dock"]');
    await expect(page.locator("#dock .cell")).toHaveCount(2);
    await expect(page.locator("#dock-logins [data-login]")).toHaveCount(2);
    await page.click('#dock-logins [data-login="antigravity"]');
    await page.locator("#hide-disconnected").uncheck();
    await expect(page.locator("#services .svc")).toHaveCount(5);
    await expect(page.locator("#dock .cell")).toHaveCount(5);
    await expect(page.locator("#services .svc.claude")).toContainText("登录已过期");
    await expect(page.locator("#services .svc.copilot")).toContainText("登录已过期");
    await page.locator("#hide-disconnected").check();
    expect(await page.evaluate(() => localStorage.getItem("hide-disconnected"))).toBe("1");
    expect(await emit(page, "usage", rows.map(s => s.id === "claude" ? { ...active, id: "claude" } : s))).toBeNull();
    await expect(page.locator("#dock .cell")).toHaveCount(3);
    await expect(page.locator("#services .svc.claude")).toHaveCount(1);
  });

  test("all-expired rows stay hidden and settings remain reachable", async ({ page }) => {
    const rows = [quiet("claude", "expired"), quiet("copilot", "expired"), quiet("grok", "not_connected")];
    expect(await emit(page, "usage", rows)).toBeNull();
    await expect(page.locator("#services .svc")).toHaveCount(0);
    await expect(page.locator("#hero-copy")).toContainText("尚未连接");
    await page.click('.bottom [data-view="dock"]');
    await expect(page.locator("#dock .cell")).toHaveCount(0);
    await page.click('#view-dock [data-view="concentric"]');
    await page.click("#settings-btn");
    await page.locator("#hide-disconnected").uncheck();
    await expect(page.locator("#services .svc")).toHaveCount(3);
  });
});

test.describe("service visibility and polling", () => {
  const toggle = id => '[data-service="' + id + '"]';
  const builtins = ["claude", "codex", "grok", "antigravity", "copilot"];
  const usage = id => ({
    id, label: id, source: "agy", state: "connected", fetchedAt: NOW / 1000,
    windows: [{ kind: "session", usedPercent: id === "codex" ? 98 : 20, resetsAt: NOW / 1000 + 600 }],
  });
  async function open(page, disabled, accounts = [], loadFailed = false) {
    await page.addInitScript(TAURI_STUB);
    await page.addInitScript(data => {
      window.__DISABLED__ = data.disabled;
      window.__AG_IDS__ = data.accounts;
      window.__STATUS__ = data.rows;
      window.__SERVICE_LOAD_FAILED__ = data.loadFailed;
    }, { disabled, accounts, loadFailed, rows: builtins.concat(accounts).map(usage) });
    await page.goto(url("/?lang=zh"));
    await page.waitForFunction(() => window.__TAURI_EVENTS__?.usage?.length);
  }

  test("startup and late usage events respect saved selections without hiding account controls", async ({ page }) => {
    await open(page, ["codex", "grok", "ag2"], ["ag1", "ag2"]);
    await expect(page.locator("#services .svc")).toHaveCount(4);
    await expect(page.locator(".hero-num")).toHaveText("80%");
    await expect(page.locator('#rings [data-ring="codex"]')).toHaveCount(0);
    await expect(page.locator('#dock [data-id="ag2"], #dock-logins [data-login="grok"]')).toHaveCount(0);
    await page.click("#settings-btn");
    await expect(page.locator("#service-list input")).toHaveCount(7);
    await expect(page.locator(toggle("ag2"))).not.toBeChecked();
    await expect(page.locator('[data-ag-remove="ag2"]')).toHaveText("移除");
    await expect(page.locator('[data-ag-remove="ag2"]')).toBeEnabled();
    await expect(page.locator('[data-acct="grok"]')).toBeDisabled();
    await expect(page.locator("#codex-renew")).toBeDisabled();
    await page.click("#insights summary");
    await page.locator("#save-daily").check();
    await page.locator(toggle("ag1")).uncheck();
    await emit(page, "usage", builtins.concat(["ag1", "ag2"]).map(usage));
    await expect(page.locator("#health")).not.toContainText(/codex|ag1|ag2|grok/);
    await expect(page.locator('#history-window option[value^="ag1/"]')).toHaveCount(0);
    await expect(page.locator("#services .svc.antigravity")).toHaveCount(1);
    expect(await page.evaluate(() => window.__CALLS__.filter(c => c.cmd === "set_service_enabled")))
      .toEqual([{ cmd: "set_service_enabled", args: {id: "ag1", enabled: false} }]);
    await page.locator(toggle("ag1")).check();
    await emit(page, "usage", builtins.concat(["ag1", "ag2"]).map(usage));
    await expect(page.locator("#services .svc.ag1")).toHaveCount(1);
    await expect(page.locator("#services .svc.ag2")).toHaveCount(0);
    expect(await page.evaluate(() => window.__CALLS__.some(c => ["web_login", "antigravity_add"].includes(c.cmd)))).toBe(false);
  });

  test("all off skips refresh, has no skeletons and allows recovery from Dock", async ({ page }) => {
    await open(page, builtins);
    await emit(page, "usage", []);
    await expect(page.locator("#services .svc, #rings .arc, #dock .cell")).toHaveCount(0);
    await expect(page.locator("#hero-copy")).toContainText("未选择服务");
    await expect(page.locator("#refresh")).toBeDisabled();
    await page.keyboard.press("Control+r");
    expect(await page.evaluate(() => window.__CALLS__.some(c => c.cmd === "refresh_status"))).toBe(false);
    await page.click('.bottom [data-view="dock"]');
    await page.click("#dock-service-settings");
    await expect(page.locator("#gemini-renew")).toBeDisabled();
    await expect(page.locator('[data-setting="agSource"] button').first()).toBeDisabled();
    await page.locator(toggle("codex")).check();
    await emit(page, "usage", [usage("codex")]);
    await page.click("#back");
    await expect(page.locator("#dock .cell")).toHaveCount(1);
    await expect(page.locator("#dock-refresh")).toBeEnabled();
    await expect(page.locator("#dock-service-settings")).toBeHidden();
  });

  test("failed reads stay closed and failed writes restore the last confirmed settings", async ({ page }) => {
    await open(page, ["grok"], [], true);
    await expect(page.locator("#services .svc")).toHaveCount(0);
    await page.click("#settings-btn");
    await expect(page.locator("#service-error")).toBeVisible();
    await expect(page.locator("#service-error")).not.toContainText("private");
    await expect(page.locator(toggle("codex"))).toBeDisabled();
    await page.evaluate(() => { window.__SERVICE_LOAD_FAILED__ = false; });
    await page.click("#service-retry");
    await expect(page.locator(toggle("codex"))).toBeChecked();
    await page.evaluate(() => { window.__SERVICE_WRITE_FAILED__ = true; });
    await page.click(toggle("grok"));
    await expect(page.locator("#service-error")).toBeVisible();
    await expect(page.locator("#service-error")).not.toContainText("private");
    await expect(page.locator(toggle("grok"))).not.toBeChecked();
    await expect(page.locator("#services .svc.grok")).toHaveCount(0);
    await expect(page.locator("#services .svc.codex")).toHaveCount(1);
  });
});
