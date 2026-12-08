// The activity drawer's content (docs/concept-traffic.md): what bacnetio asks the devices, live.
// Pure functions of the state, so that the poll can redraw the lines alone; the drawer's actions
// are in activity-actions.js.

import { h } from "./html.js";
import { t } from "./i18n.js";

/** The most lines drawn; the ring of the server holds 2000. */
export const MOST_LINES = 500;

export const newActivity = () => ({
  open: false,
  /** The `run` of the server the lines come from, and the `next` to ask after. */
  run: null,
  next: 0,
  /** The entries by id; an entry that changed replaces the one of the same id. */
  entries: new Map(),
  waiting: [],
  lastMinute: { ok: 0, problems: 0 },
  /** The device chosen in the filter ("" for all) and whether only problems show. */
  device: "",
  onlyProblems: false,
  /** The lines shown while paused: a copy taken at the moment of pausing, or null. */
  frozen: null,
  /** Lines up to this id were cleared. */
  clearedBefore: 0,
  /** The height the user dragged the drawer to, in pixels, or null for a third of the window. */
  height: null,
});

/**
 * Takes an answer of `GET /api/traffic` in. Returns false when the server was started anew since
 * the last answer: the lines are dropped and the caller must ask again from the beginning.
 */
export function takeTraffic(activity, answer) {
  const restarted = activity.run !== null && activity.run !== answer.run;
  if (activity.run !== answer.run) {
    activity.run = answer.run;
    activity.entries = new Map();
    activity.frozen = null;
    activity.clearedBefore = 0;
    activity.next = 0;
  }
  if (restarted) return false;
  for (const entry of answer.entries) {
    if (entry.id > activity.clearedBefore) activity.entries.set(entry.id, entry);
  }
  activity.next = answer.next;
  activity.waiting = answer.waiting;
  activity.lastMinute = answer.last_minute;
  return true;
}

/** The entries to show, newest first, as the filters and a pause allow. */
export function shownEntries(activity) {
  const all = activity.frozen ?? [...activity.entries.values()].sort((a, b) => b.id - a.id);
  return all.filter((entry) => {
    if (activity.onlyProblems && !entry.problem) return false;
    return activity.device === "" || entry.device === Number(activity.device);
  });
}

/** The name of a device in a line: its name, else its number; the search and an address alone have their own words. */
export function deviceLabel(entry) {
  if (entry.kind === "who_is") return t("act.search");
  if (entry.device === null) return t("act.address");
  return entry.name ?? t("act.deviceId", { id: entry.device });
}

const AGAIN = /, asked again \((\d+) of (\d+)\)$/;
const WITH_REASON = [["error: ", "act.r.error"], ["abort: ", "act.r.abort"], ["reject: ", "act.r.reject"], ["failed: ", "act.r.failed"]];
const SIMPLE = { waiting: "act.r.waiting", ok: "act.r.ok", "no answer": "act.r.noAnswer", stopped: "act.r.stopped", searching: "act.r.searching", "search failed": "act.r.searchFailed", "sent, answer not awaited": "act.r.notAwaited" };

/** What came of a line, in words of the current language; the reason after a colon stays as the server words it. */
export function resultText(entry) {
  if (entry.kind === "cov") return t("act.r.cov", { n: entry.count });
  if (entry.kind === "who_is" && entry.count !== null) return t("act.r.iAm", { n: entry.count });
  const again = AGAIN.exec(entry.result);
  const base = again ? entry.result.slice(0, again.index) : entry.result;
  const reason = WITH_REASON.find(([prefix]) => base.startsWith(prefix));
  const text = reason ? t(reason[1], { what: base.slice(reason[0].length) }) : SIMPLE[base] ? t(SIMPLE[base]) : base;
  return again ? `${text}, ${t("act.r.again", { n: again[1], of: again[2] })}` : text;
}

/** How long it took, or has waited so far: "38 ms", "2.1 s"; a dash for what has no duration. */
export function tookText(entry) {
  if (entry.took_ms === null) return "—";
  return entry.took_ms < 1000 ? `${entry.took_ms} ms` : `${(entry.took_ms / 1000).toFixed(1)} s`;
}

const pad = (number, size = 2) => String(number).padStart(size, "0");

/** The time of day with milliseconds, local: "14:02:11.204". */
export function timeText(milliseconds) {
  const date = new Date(milliseconds);
  return `${pad(date.getHours())}:${pad(date.getMinutes())}:${pad(date.getSeconds())}.${pad(date.getMilliseconds(), 3)}`;
}

/** What a line asked, in words: the service and what it was about. */
const askedText = (entry) => (entry.kind === "cov" ? t("act.cov") : `${entry.service} ${entry.what}`);

/** A line as text for a message to a colleague. */
export const lineText = (entry) => [timeText(entry.at), deviceLabel(entry), askedText(entry), tookText(entry), resultText(entry)].join("  ");

function lineHtml(entry) {
  const classes = ["act-line", entry.problem ? "problem" : "", entry.open ? "open" : ""].filter(Boolean).join(" ");
  const device = entry.device !== null ? ` data-device="${entry.device}"` : "";
  return `<div class="${classes}" id="act-line-${entry.id}" data-line="${entry.id}"${device} tabindex="0" role="row">
    <span class="act-time">${timeText(entry.at)}</span><span class="act-device">${h(deviceLabel(entry))}</span>
    <span class="act-asked">${h(askedText(entry))}</span><span class="act-took">${tookText(entry)}</span><span class="act-result">${h(resultText(entry))}</span></div>`;
}

/** The head's two facts: who holds things up now, and how the last minute went. */
export function nowHtml(activity) {
  const total = activity.waiting.reduce((sum, device) => sum + device.count, 0);
  const per = activity.waiting.map((device) => `${h(device.name ?? (device.device === null ? t("act.address") : t("act.deviceId", { id: device.device })))} <b>${device.count}</b>`).join(" · ");
  const waiting = total ? `${t("act.waiting", { n: total })} · ${per}` : t("act.nothingWaiting");
  const { ok, problems } = activity.lastMinute;
  return `<span class="act-waiting">${t("act.now")}: ${waiting}</span>
    <span class="act-minute">${t("act.lastMinute")}: <span class="chip ok">${t("act.okCount", { n: ok })}</span> <span class="chip${problems ? " err" : ""}">${t("act.problemCount", { n: problems })}</span></span>`;
}

/** The lines, newest first, or the word that there are none. */
export function linesHtml(activity) {
  const lines = shownEntries(activity);
  if (!lines.length) return `<p class="hint act-empty">${t(activity.entries.size ? "act.emptyFiltered" : "act.empty")}</p>`;
  const capped = lines.length > MOST_LINES ? `<p class="hint">${t("act.capped", { n: MOST_LINES })}</p>` : "";
  return lines.slice(0, MOST_LINES).map(lineHtml).join("") + capped;
}

const drawn = new WeakMap();

function lineNode(entry) {
  const html = lineHtml(entry);
  const template = document.createElement("template");
  template.innerHTML = html;
  const node = template.content.firstElementChild;
  drawn.set(node, html);
  return node;
}

/**
 * Brings the lines on screen up to date. Lines that stay are left alone, so that text marked with
 * the mouse stays marked; new ones are put in front, a changed one is replaced. Anything else
 * (a filter, Clear, more lines than are drawn) draws the lines anew.
 */
export function updateLines(host, activity) {
  const all = shownEntries(activity);
  const nodes = [...host.children];
  const kept = all.slice(all.length - nodes.length);
  const fits = all.length <= MOST_LINES && nodes.length > 0 && nodes.length <= all.length
    && nodes.every((node, index) => node.classList.contains("act-line") && Number(node.dataset.line) === kept[index].id);
  if (!fits) {
    host.innerHTML = linesHtml(activity);
    host.querySelectorAll(".act-line").forEach((node, index) => drawn.set(node, lineHtml(all[index])));
    return;
  }
  nodes.forEach((node, index) => {
    if (drawn.get(node) !== lineHtml(kept[index])) node.replaceWith(lineNode(kept[index]));
  });
  host.prepend(...all.slice(0, all.length - nodes.length).map(lineNode));
}

/** The devices to filter by: the ones the search found, and one chosen that is no longer among them. */
function deviceOptions(state) {
  const known = (state.scan.devices ?? []).map((device) => [device.instance, device.name ?? t("act.deviceId", { id: device.instance })]);
  const chosen = Number(state.activity.device);
  if (state.activity.device !== "" && !known.some(([instance]) => instance === chosen)) known.push([chosen, t("act.deviceId", { id: chosen })]);
  const options = known.sort((a, b) => a[1].localeCompare(b[1])).map(([instance, name]) => `<option value="${instance}"${instance === chosen ? " selected" : ""}>${h(name)}</option>`);
  return `<option value="">${t("act.allDevices")}</option>${options.join("")}`;
}

/** The whole drawer, or nothing while it is shut. */
export function activityHtml(state) {
  const activity = state.activity;
  if (!activity.open) return "";
  const paused = activity.frozen !== null;
  return `<div class="act-resize" id="resize-activity" role="separator" aria-orientation="horizontal" tabindex="0" title="${t("act.resize")}" aria-label="${t("act.resize")}"></div>
    <div class="act-head">
      <h2>${t("act.title")}</h2>
      <select id="activity-device" aria-label="${t("act.deviceFilter")}">${deviceOptions(state)}</select>
      <button type="button" class="quiet" data-act="activity-problems" aria-pressed="${activity.onlyProblems}">${t("act.problems")}</button>
      <button type="button" class="quiet" data-act="activity-pause" aria-pressed="${paused}">${t(paused ? "act.resume" : "act.pause")}</button>
      <button type="button" class="quiet" data-act="activity-clear">${t("act.clear")}</button>
      <a class="quiet" href="#/settings" data-area-go="settings">${t("act.save")}</a>
      <button type="button" class="quiet act-close" data-act="activity-close">${t("act.close")}</button>
    </div>
    <div class="act-now" id="activity-now">${nowHtml(activity)}</div>
    ${paused ? `<p class="hint act-paused">${t("act.paused")}</p>` : ""}
    <div class="act-lines" id="activity-lines" data-keep="activity-lines" role="table">${linesHtml(activity)}</div>`;
}
