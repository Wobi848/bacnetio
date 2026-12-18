// BACnet/SC in the search settings (docs/concept-sc.md): the hub, the site's three certificate files
// with what was found in each in words, and the SC network bacnetio is on in the sidebar.

import { h } from "./html.js";
import { currentLocale, t } from "./i18n.js";
import { releaseLabel } from "./log.js";
import { settingHtml } from "./settings-layout.js";
import { hintHtml } from "./search-folds.js";

const LINES = ["ca", "own", "key"];
const ISSUES_URL = "https://github.com/Wobi848/bacnetio/issues";
const GOOD = new Set(["valid", "matches"]);
/** What still works but wants attention: orange, as a certificate about to run out. */
const ATTENTION = new Set(["expires_soon", "chosen", "needs_password"]);
/** A file still waits for its password. */
const WAITING = new Set(["needs_password", "wrong_password"]);

const dateText = (seconds) => new Date(seconds * 1000).toLocaleDateString(currentLocale());

/** The hub's host name, as the sidebar and the status say where bacnetio is. */
export function hubHost(hub) {
  try {
    return new URL(hub).host;
  } catch {
    return hub;
  }
}

function stateChip(line) {
  const kind = GOOD.has(line.state) ? "ok" : ATTENTION.has(line.state) ? "warn" : line.state === "missing" ? "" : "err";
  const text = t(`sc.state.${line.state}`, {
    from: line.from ? dateText(line.from) : "",
    until: line.until ? dateText(line.until) : "",
  });
  return `<span class="chip ${kind}">${h(text)}</span>`;
}

function lineHtml(sc, name) {
  const line = sc.view?.certificates[name] ?? { state: "missing", file: null };
  const file = line.file ? `<span class="mono cut sc-file" title="${h(line.file)}">${h(line.file)}</span>` : "";
  const password = WAITING.has(line.state)
    ? `<dd class="sc-password"><input id="sc-password-${name}" type="password" autocomplete="off" aria-label="${t("sc.password", { file: line.file })}" placeholder="${t("sc.passwordPlaceholder")}" value="${h(sc.passwords[name] ?? "")}">
      <button type="button" data-act="sc-open" data-line="${name}">${t("sc.open")}</button></dd>`
    : "";
  return `<dt>${t(`sc.line.${name}`)}</dt>
    <dd class="sc-line">${file}${stateChip(line)}<label class="button">${t("sc.choose")}<input id="sc-file-${name}" data-line="${name}" type="file" hidden></label></dd>
    ${password}`;
}

/** The fields of the search settings with BACnet/SC chosen. */
export function scFieldsHtml(state) {
  const sc = state.sc;
  const certificates = sc.view?.certificates;
  const remember = certificates?.key_password
    ? `<dd class="sc-remember"><label><input id="sc-remember" type="checkbox"${sc.rememberKey ? " checked" : ""}> ${t("sc.rememberKey")}</label></dd>
      ${hintHtml(state, t("sc.rememberHint"))}`
    : "";
  // a warning, not an explanation: shown also while the explanations are hidden
  return `<dd class="hint warn">${t("sc.experimental")} <a href="${ISSUES_URL}" target="_blank" rel="noopener">${t("sc.issues")}</a></dd>
    <dt><label for="sc-hub">${t("sc.hub")}</label></dt>
    <dd><input id="sc-hub" class="mono" placeholder="wss://hub.example:443/" value="${h(sc.hub)}"></dd>
    ${hintHtml(state, t("sc.hubHint"))}
    <dt><label for="sc-failover">${t("sc.failoverHub")}</label></dt>
    <dd><input id="sc-failover" class="mono" placeholder="wss://hub2.example:443/" value="${h(sc.failoverHub)}"></dd>
    ${hintHtml(state, t("sc.failoverHint"))}
    ${LINES.map((name) => lineHtml(sc, name)).join("")}
    ${hintHtml(state, t("sc.filesHint"))}
    ${remember}`;
}

/** Connecting needs a hub and the three files that belong together. */
export const canConnect = (sc) => Boolean(sc.view?.certificates.ready) && sc.hub.trim().startsWith("wss://");

/** The button of the dialog with BACnet/SC. */
export function scActsHtml(state) {
  return `<button type="button" data-act="sc-search"${canConnect(state.sc) ? "" : " disabled"}>${t("sc.connect")}</button>`;
}

/** In the settings: whether a key is kept on this computer, and the way to delete it. */
export function scKeyRowHtml(state) {
  if (!state.scAvailable) return "";
  const kept = Boolean(state.sc.view?.key_kept);
  const forget = kept ? `<button type="button" class="removes" data-act="sc-forget-key">${t("sc.forgetKey")}</button>` : "";
  return settingHtml(state, {
    id: "sc-key", group: "tools", name: t("sc.keyTitle"), className: "sc-key",
    stateHtml: `<span class="update-status">${t(kept ? "sc.stateKept" : "sc.stateNone")}</span>`, control: forget,
    hint: t(kept ? "sc.keyKept" : "sc.keyNotKept"),
  });
}

/** The state of the hub connection in words, and its colour: green while it stands. */
export function linkState(view) {
  const link = view?.link;
  if (!link) return null;
  if (!link.connected) return { text: t("sc.link.reconnecting"), kind: "err" };
  if (link.failover) return { text: t("sc.link.failover"), kind: "warn" };
  return { text: t("sc.link.connected"), kind: "ok" };
}

/** In the sidebar while bacnetio is on an SC network: the hub, how the connection stands, and the way off it. */
export function scNetworkHtml(state) {
  const hub = state.sc.view?.hub;
  if (!hub) return "";
  // what bacnetio holds stays in the plant after leaving, as after closing bacnetio
  const count = state.held.length;
  if (state.sc.leaving && count) {
    return `<div class="side-trunk"><div class="strip" role="alert">${count === 1 ? t("sc.leaveHeldOne") : t("sc.leaveHeld", { n: count })}</div>
      <button type="button" class="to-plant" data-act="release-all">${releaseLabel(count)}</button>
      <button type="button" class="quiet" data-act="sc-leave-anyway">${t("sc.leaveAnyway")}</button></div>`;
  }
  const link = linkState(state.sc.view);
  const chip = link ? ` <span class="chip ${link.kind}">${h(link.text)}</span>` : "";
  return `<div class="side-trunk"><span class="side-detail">${t("sc.onNetwork", { hub: h(hubHost(hub)) })}${chip}</span>
    <button type="button" class="quiet" data-act="sc-leave">${t("sc.leave")}</button></div>`;
}
