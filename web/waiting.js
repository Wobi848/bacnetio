// Waiting for answers: the timeout and retries in the search settings and of one device
// (docs/concept-mstp.md). Empty fields leave it to the client, as before; the server checks again.

import { h } from "./html.js";
import { currentLocale, t } from "./i18n.js";
import { objectListsFieldHtml } from "./narrowing.js";
import { foldGroupHtml, hintHtml } from "./search-folds.js";

const SHORTEST_S = 0.5;
const LONGEST_S = 60;
const MOST_RETRIES = 5;
/** The client's wait without a value set, by link (src/waiting.rs). */
const DEFAULTS = { ip: { seconds: 2, retries: 1 }, sc: { seconds: 2, retries: 1 }, mstp: { seconds: 5, retries: 2 } };

/** `{ timeout_ms, retries }` as the API takes them, only what is filled; null when out of the limits. */
export function parseTiming(timeoutText, retriesText) {
  const timing = {};
  const timeout = timeoutText.trim().replace(",", ".");
  if (timeout) {
    const seconds = Number(timeout);
    if (!Number.isFinite(seconds) || seconds < SHORTEST_S || seconds > LONGEST_S) return null;
    timing.timeout_ms = Math.round(seconds * 1000);
  }
  const retries = retriesText.trim();
  if (retries) {
    const count = Number(retries);
    if (!Number.isInteger(count) || count < 0 || count > MOST_RETRIES) return null;
    timing.retries = count;
  }
  return timing;
}

/** What the search settings give for every search; null when out of the limits. */
export function searchTiming(state) {
  return parseTiming(state.settings.timeout, state.settings.retries);
}

const seconds = (ms) => (ms / 1000).toLocaleString(currentLocale());

/** The fields of the group "Slow devices": the object lists, the timeout and the retries. */
function slowFields(state) {
  const fallback = DEFAULTS[state.link] ?? DEFAULTS.ip;
  return `${objectListsFieldHtml(state)}
      <dt><label for="search-timeout">${t("wait.timeout")}</label></dt><dd><input id="search-timeout" class="mono" inputmode="decimal" placeholder="${seconds(fallback.seconds * 1000)}" value="${h(state.settings.timeout)}"></dd>
      <dt><label for="search-retries">${t("wait.retries")}</label></dt><dd><input id="search-retries" class="mono" inputmode="numeric" placeholder="${fallback.retries}" value="${h(state.settings.retries)}"></dd>
      ${hintHtml(state, t("wait.hint", { seconds: seconds(fallback.seconds * 1000), retries: fallback.retries }))}`;
}

/** What is set in the group, for its title: "timeout 5 s", "retries 2", "lists read". */
function slowSummary(settings) {
  const parts = [];
  if (settings.timeout.trim()) parts.push(t("fold.timeout", { seconds: settings.timeout.trim() }));
  if (settings.retries.trim()) parts.push(t("fold.retries", { retries: settings.retries.trim() }));
  if (settings.listsInSearch) parts.push(t("fold.lists"));
  return parts;
}

/** The group "Slow devices" of the search settings. */
export function slowGroupHtml(state) {
  return foldGroupHtml(state, "slow", t("fold.slow"), slowSummary(state.settings), slowFields(state));
}

/** The device's own values in the details, and the form to change them while it is open. */
export function deviceTimingHtml(state, timing) {
  const own = timing ?? {};
  const edit = state.timingEdit;
  if (edit && edit.device === state.selectedDevice) {
    return `<h3>${t("wait.title")}</h3><div class="ask"><span>${t("wait.deviceHint")}</span>
      <label class="form-field">${t("wait.timeout")}<input id="device-timeout" class="mono" inputmode="decimal" value="${h(edit.timeout)}"></label>
      <label class="form-field">${t("wait.retries")}<input id="device-retries" class="mono" inputmode="numeric" value="${h(edit.retries)}"></label>
      <div class="actions"><button type="button" data-act="timing-save">${t("wait.save")}</button><button type="button" class="quiet" data-act="timing-clear">${t("wait.clear")}</button><button type="button" class="quiet" data-act="timing-cancel">${t("cancel")}</button></div></div>`;
  }
  const timeout = own.timeout_ms !== undefined ? t("wait.seconds", { seconds: seconds(own.timeout_ms) }) : t("wait.fromSearch");
  const retries = own.retries !== undefined ? String(own.retries) : t("wait.fromSearch");
  return `<h3>${t("wait.title")}</h3><dl class="facts device-timing" data-timeout-ms="${own.timeout_ms ?? ""}" data-retries="${own.retries ?? ""}"><dt>${t("wait.timeout")}</dt><dd>${h(timeout)}</dd><dt>${t("wait.retries")}</dt><dd>${h(retries)}</dd></dl>
    <div class="actions"><button type="button" class="quiet" data-act="timing-edit">${t("wait.edit")}</button></div>`;
}

/** The fields of the form, filled with the device's own values. */
export function timingEditOf(device, timing) {
  return {
    device,
    timeout: timing?.timeout_ms !== undefined ? seconds(timing.timeout_ms) : "",
    retries: timing?.retries !== undefined ? String(timing.retries) : "",
  };
}
