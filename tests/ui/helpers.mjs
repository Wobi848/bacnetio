// Shared steps of the browser tests.
import assert from "node:assert/strict";
export { assert };

/** The simulated devices: example, loopback address. Both share one port, each on its address. */
export const SIMULATORS = [["simulated_plant", "127.0.0.2"], ["simulated_controller", "127.0.0.3"]];
export const SIM_PORT = 47809;
/** The port of the simulated BACnet/SC hub. */
export const SC_PORT = 47443;
/** Search settings that reach the simulators: loopback adapter, their port, their addresses. */
export const SEARCH = { subnet: "127.0.0.0/29", bbmd: "", port: String(SIM_PORT), locate: "", idFrom: "", idTo: "" };

/**
 * Runs a navigation. WebKit now and then fails one with "encountered an internal error" when a page is
 * loaded many times in a row; that is a fault of the browser, not of bacnetio, so exactly this message
 * is tried again, at most twice. Every other error fails at once.
 */
async function navigate(page, go) {
  for (let retry = 0; ; retry++) {
    try {
      return await go();
    } catch (error) {
      if (retry >= 2 || !String(error.message).includes("WebKit encountered an internal error")) throw error;
      await page.waitForTimeout(300);
    }
  }
}

/** Loads `address` in `page`. */
export const load = (page, address) => navigate(page, () => page.goto(address));
/** Loads the page anew, as the browser's reload does. */
export const reload = (page) => navigate(page, () => page.reload());

/**
 * Focuses the element `target` (a CSS selector, Playwright selectors such as `has-text` or `>>`
 * included, or a locator; the first match counts) and makes sure it is `document.activeElement`.
 * `page.focus` finds the element and focuses it in two steps; when the app redraws in between, the
 * focus goes to the replaced element and is lost. Here finding and focusing are one `evaluate`, and
 * when a redraw took the focus away afterwards, the element is found and focused again, for at most
 * `timeout` milliseconds.
 */
export async function focusOn(page, target, { timeout = 5000 } = {}) {
  const locator = (typeof target === "string" ? page.locator(target) : target).first();
  const deadline = Date.now() + timeout;
  let lastError = null;
  while (Date.now() < deadline) {
    try {
      await locator.waitFor({ timeout: Math.max(deadline - Date.now(), 1) });
      const focused = await locator.evaluate((element) => {
        element.focus();
        return element === document.activeElement;
      });
      // a redraw after the focus replaces the element: look it up again before trusting the focus
      if (focused && await locator.evaluate((element) => element === document.activeElement)) return;
    } catch (error) {
      lastError = error;
    }
    await page.waitForTimeout(50);
  }
  throw new Error(`focusOn: ${locator} did not keep the focus within ${timeout} ms${lastError ? `: ${String(lastError.message).split("\n")[0]}` : ""}`);
}

/** Opens bacnetio in `language` with the search settings for the simulators. */
export async function open(page, base, { language = "en", area = "overview", theme = "light" } = {}) {
  await page.addInitScript(([lang, search, look]) => {
    // bacnetio's page only: a plugin's sandboxed frame has no storage to set
    if (window !== window.top) return;
    // only the first time: a test may change them and reload
    if (!localStorage.getItem("bacnetio.language")) localStorage.setItem("bacnetio.language", lang);
    if (!localStorage.getItem("bacnetio.theme")) localStorage.setItem("bacnetio.theme", look);
    if (!localStorage.getItem("bacnetio.session")) {
      localStorage.setItem("bacnetio.session", JSON.stringify({ settings: search, adapterIp: "127.0.0.1", device: null }));
    }
  }, [language, SEARCH, theme]);
  await load(page, `${base}/#/${area}`);
  // on a narrow screen the head of the sidebar is folded, present but hidden
  await page.waitForSelector(".side-card", { state: "attached" });
}

/** Searches through the API, as the UI would, and waits until it is done. */
export async function searchByApi(api) {
  await api("scan", "POST", { interface: "127.0.0.1", port: SIM_PORT, subnet: SEARCH.subnet, sweep: true });
  return waitForSearch(api);
}

/** Waits until no search runs; the list shows devices before the search has ended. */
export async function waitForSearch(api) {
  for (let attempt = 0; attempt < 200; attempt++) {
    const scan = await api("scan");
    if (scan.state !== "running") return scan;
    await new Promise((done) => setTimeout(done, 100));
  }
  throw new Error("the search did not finish");
}

/** Back to the device list, from wherever the workspace is. */
export async function showSite(page) {
  await page.keyboard.press("1");
  await page.click(".tabs a[data-act=tree-site]");
  await page.waitForSelector(".row[data-device]");
}

/** Clicks the page's next step and waits until the simulated devices are listed: both, or `devices`. */
export async function searchInUi(page, devices = 2) {
  await page.click("#next");
  await page.waitForFunction((count) => document.querySelectorAll(".row[data-device]").length === count && !document.querySelector(".progress"), devices, { timeout: 30000 });
}

/** Opens a group of the search settings ("narrow" or "slow") if it is closed; the dialog is open. */
export async function openFold(page, name) {
  if ((await page.getAttribute(`#fold-${name}`, "aria-expanded")) === "false") await page.click(`#fold-${name}`);
}

/** Turns on *Read the object lists during the search*, off by default, for the next search. */
export async function readListsInSearch(page) {
  await page.click("#search-settings");
  await openFold(page, "slow");
  await page.check("#object-lists");
  await page.click(".search-settings [data-act=close-menu]");
}

/** Opens the data points of a device by its name in the device list. */
export async function openDevice(page, name) {
  await page.click(`.node[data-act=tree-device]:has-text("${name}")`);
  await page.waitForSelector(".row[data-point], .row.group", { timeout: 30000 });
  // the points fill in while the device is read; wait until it is done
  await page.waitForFunction(() => !document.querySelector(".status .dot.busy"), null, { timeout: 30000 });
}

/** One MCP tool call as an AI program sends it: no Origin, JSON-RPC over POST /mcp. */
export async function tool(base, name, args) {
  const response = await fetch(`${base}/mcp`, {
    method: "POST",
    headers: { "content-type": "application/json", accept: "application/json, text/event-stream" },
    body: JSON.stringify({ jsonrpc: "2.0", id: 1, method: "tools/call", params: { name, arguments: args } }),
  });
  const answer = await response.json();
  return answer.result;
}
