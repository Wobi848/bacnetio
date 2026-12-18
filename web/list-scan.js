// The object list of one device, scanned on its own: how far it is, a pause between requests for a
// slow bus, and stopping and going on where it stopped. A device whose list did not come complete
// answered the search all the same, so it is never called offline for that.

import { chosenShown } from "./device-filter.js";
import { h } from "./html.js";
import { errorText, t } from "./i18n.js";

/** The longest pause between requests the server takes. */
export const MOST_PAUSE_MS = 10000;

/**
 * Whether the device's list stopped part way (`incomplete`, with how far it got) or was not read
 * at all (`notRead`); null when it is complete or nothing went wrong with it.
 */
export function listGap(objects) {
  if (!objects?.error) return null;
  if (objects.read && objects.total) return { kind: "incomplete", read: objects.read, total: objects.total };
  return { kind: "notRead" };
}

/** The words for a gap in the list, in the details and the problems. */
export const listGapText = (gap) => (gap.kind === "incomplete" ? t("list.incomplete", { read: gap.read, total: gap.total }) : t("list.notRead"));

/**
 * The gap as a chip beside a device's name or in its object count, short so the name keeps its
 * room: how far it got, or "not read"; the whole sentence and the reason as its title.
 */
export function listGapChip(gap, reason) {
  const short = gap.kind === "incomplete" ? `${gap.read} / ${gap.total}` : t("dev.objectsFailed");
  return `<span class="chip warn list-gap" title="${h(`${listGapText(gap)}: ${errorText(reason)}`)}">${short}</span>`;
}

/** Whether the run over the object lists of many devices is running. */
export const listRunRunning = (state) => state.listRun?.state === "running";

/** How far the run over the object lists is, for the status bar. */
export function listRunText(run) {
  const text = t("lists.status", { ended: run.ended, total: run.total });
  return run.skipped?.length ? `${text} · ${t("lists.skipped", { n: run.skipped.length })}` : text;
}

/** The pause between requests, shared by the menu and a device's details: one stored value. */
function pauseFieldHtml(id, state, disabled) {
  return `<label class="form-field">${t("list.pause")}<input id="${id}" class="mono" inputmode="numeric" value="${h(state.listPause)}"${disabled ? " disabled" : ""}></label>
    <p class="hint">${t("list.pauseHint")}</p>`;
}

/**
 * The command above the device list: the object lists of all devices, or of the chosen one, read
 * in the background (concept-search-stages.md section 2.2).
 */
export function listRunMenuHtml(state, devices, shown = devices) {
  const busy = state.scan.state === "running" || listRunRunning(state);
  const chosen = chosenShown(state).length;
  const shownOnly = shown.length < devices.length ? `<button type="button" class="quiet" role="menuitem" data-act="lists-shown">${t("lists.shown", { n: shown.length })}</button>` : "";
  const menu = state.menu !== "lists" ? "" : `<div class="menu end list-run" role="menu">
    <p class="hint">${t("lists.hint")}</p>
    ${pauseFieldHtml("lists-pause", state, false)}
    ${shownOnly}
    <button type="button" class="quiet" role="menuitem" data-act="lists-all">${t("lists.all", { n: devices.length })}</button>
    ${chosen ? `<button type="button" class="quiet" role="menuitem" data-act="lists-chosen">${t("lists.chosen", { n: chosen })}</button>` : ""}</div>`;
  return `<span class="menu-host"><button type="button" class="quiet" data-act="lists-menu" aria-haspopup="menu" aria-expanded="${state.menu === "lists"}"${busy ? " disabled" : ""}>${t("lists.read")}</button>${menu}</span>`;
}

/** The pause typed, in milliseconds, or null when it is no whole number in range. */
export function parsePause(text) {
  const typed = String(text ?? "").trim();
  if (!typed) return 0;
  if (!/^\d+$/.test(typed)) return null;
  const pause = Number(typed);
  return pause <= MOST_PAUSE_MS ? pause : null;
}

/** Where a list that stopped goes on: after the entries asked for, those without an answer too. */
function goesOnText({ asked, total }) {
  return asked < total ? t("list.goesOn", { asked }) : t("list.askAgain");
}

function statusHtml(scan, objects) {
  if (scan?.state === "running") {
    const text = scan.total ? t("list.running", { read: scan.read, total: scan.total }) : t("list.runningStart");
    return `<p class="hint list-status" data-state="running"><span class="dot busy"></span> ${text}</p>`;
  }
  // a site opened from memory keeps the number of entries, not the list itself
  if (objects?.remembered && objects.total) {
    return `<p class="hint list-status" data-state="remembered">${t("list.remembered", { total: objects.total })}</p>`;
  }
  const gap = listGap(objects);
  if (gap) {
    // the entry's index in the list, the device object counted, as in the request log
    const goesOn = gap.kind === "incomplete" ? ` ${goesOnText(objects)}` : "";
    return `<p class="hint list-status" data-state="${gap.kind}"><span class="chip warn">${listGapText(gap)}</span> ${h(errorText(objects.error))}${goesOn}</p>`;
  }
  if (!objects?.done) return "";
  // a complete list read again that stopped or failed: the one read before stays, and it says so
  const unfinished = scan?.state === "stopped" || scan?.state === "failed";
  const kept = unfinished ? ` ${t("list.kept")}${scan.error ? ` ${h(errorText(scan.error))}` : ""}` : "";
  return `<p class="hint list-status" data-state="done">${t("list.done", { total: objects.total })}${kept}</p>`;
}

/** The device's object list in its details: its state, the pause, and the button for the next step. */
export function listScanHtml(state, device) {
  const scan = state.listScan?.device === device.instance ? state.listScan.view : null;
  const objects = device.objects;
  const running = scan?.state === "running";
  const label = objects?.remembered ? "list.read" : listGap(objects)?.kind === "incomplete" ? "list.continue" : objects?.done ? "list.again" : "list.read";
  // a stop lets the request in flight end, which on a slow bus takes a while
  const button = running && state.listScan.stopping
    ? `<button type="button" class="quiet" data-act="list-stop" disabled>${t("list.stopping")}</button>`
    : running
      ? `<button type="button" class="quiet" data-act="list-stop">${t("list.stop")}</button>`
      : `<button type="button" class="quiet" data-act="list-scan">${t(label)}</button>`;
  return `<h3>${t("list.title")}</h3>${statusHtml(scan, objects)}
    ${pauseFieldHtml("list-pause", state, running)}
    <div class="actions">${button}</div>`;
}
