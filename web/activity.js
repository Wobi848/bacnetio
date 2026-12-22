// The activity drawer's content (docs/concept-traffic.md): what bacnetio asks the devices, live, and
// who asked (docs/concept-ai-activity.md): a call of the AI stands as a head with its requests below,
// folded when it has many. Pure functions of the state, so that the poll can redraw the lines alone; the drawer's actions
// are in activity-actions.js.

import { h } from "./html.js";
import { errorText, t } from "./i18n.js";

/** The most lines drawn; the ring of the server holds 5000. */
export const MOST_LINES = 500;
/** A call of the AI with more requests than this is shown folded, unless one of them failed. */
export const FOLD_OVER = 5;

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
  /** Only the AI's calls with their requests. */
  onlyAi: false,
  /** Calls opened (true) or folded (false) by the user, by id; the others as FOLD_OVER says. */
  folds: {},
  /** Entries of this run of the server it no longer keeps. */
  dropped: 0,
  /** The lines shown while paused: a copy taken at the moment of pausing, or null. */
  frozen: null,
  /** Lines up to this id were cleared. */
  clearedBefore: 0,
  /** The height the user dragged the drawer to, in pixels, or null for a third of the window. */
  height: null,
  /** What the drawer shows: "activity" or "messages" (messages.js). */
  view: "activity",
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
  activity.dropped = answer.dropped ?? 0;
  return true;
}

const isCall = (entry) => entry.kind === "ai_call";

/** Whether a call shows its requests: as the user chose, else open unless it has many and none failed. */
export const callOpen = (activity, call) => activity.folds[call.id] ?? !(call.requests > FOLD_OVER && !call.problem);

/** Every entry kept or frozen, newest first. */
const allEntries = (activity) => activity.frozen ?? [...activity.entries.values()].sort((a, b) => b.id - a.id);

/** The requests of each call kept, newest first, by the call's id. */
function requestsByCall(all) {
  const calls = new Set(all.filter(isCall).map((entry) => entry.id));
  const below = new Map();
  for (const entry of all) {
    if (entry.call === undefined || entry.call === null || !calls.has(entry.call)) continue;
    if (!below.has(entry.call)) below.set(entry.call, []);
    below.get(entry.call).push(entry);
  }
  return below;
}

/**
 * The lines to show, newest first, as the filters and a pause allow: `{ entry, child }`, a request
 * of a call below its head (`child`) while the call is open. A call shows while it or one of its
 * requests passes the filters.
 */
export function shownLines(activity) {
  const all = allEntries(activity);
  const below = requestsByCall(all);
  const passes = (entry) => (!activity.onlyProblems || entry.problem) && (activity.device === "" || entry.device === Number(activity.device));
  const lines = [];
  for (const entry of all) {
    if (below.has(entry.call) || (activity.onlyAi && entry.source !== "ai")) continue;
    if (!isCall(entry)) {
      if (passes(entry)) lines.push({ entry, child: false });
      continue;
    }
    const requests = (below.get(entry.id) ?? []).filter(passes);
    if (!passes(entry) && !requests.length) continue;
    lines.push({ entry, child: false });
    if (callOpen(activity, entry)) lines.push(...requests.map((request) => ({ entry: request, child: true })));
  }
  return lines;
}

/** The entries of the lines to show, newest first. */
export const shownEntries = (activity) => shownLines(activity).map((line) => line.entry);

/** A call of the AI and all its requests kept, the call first, as text for a message to a colleague. */
export function callText(activity, call) {
  const requests = requestsByCall(allEntries(activity)).get(call.id) ?? [];
  return [lineText(call), ...requests.map((request) => `  ↳ ${lineText(request)}`)].join("\n");
}

/** The name of a device in a line: its name, else its number; the search and an address alone have their own words. */
export function deviceLabel(entry) {
  if (entry.kind === "who_is") return t("act.search");
  if (entry.device === null) return t("act.address");
  return entry.name ?? t("act.deviceId", { id: entry.device });
}

const AGAIN = /, asked again \((\d+) of (\d+)\)$/;
const FAILED = "failed: ";
const SIMPLE = { waiting: "act.r.waiting", ok: "act.r.ok", stopped: "act.r.stopped", searching: "act.r.searching", "search failed": "act.r.searchFailed", "sent, answer not awaited": "act.r.notAwaited", running: "act.r.running" };
const PARTLY = /^partly: (\d+) of (\d+) failed$/;
const CALL_ERROR = "error: ";

/** What came of a call of the AI: the person's decision on a proposal, a failure, or its requests'. */
export function callResultText(call) {
  if (call.decision) return t(`ai.decided.${call.decision}`);
  const partly = PARTLY.exec(call.result);
  if (partly) return t("act.r.partly", { n: partly[1], total: partly[2] });
  if (call.result.startsWith(CALL_ERROR)) return t("act.r.error", { what: errorText(call.result.slice(CALL_ERROR.length)) });
  return SIMPLE[call.result] ? t(SIMPLE[call.result]) : errorText(call.result);
}

/** What came of a line, in words of the current language; names of the standard stay as the server words them. */
export function resultText(entry) {
  if (isCall(entry)) return callResultText(entry);
  if (entry.kind === "cov") return t("act.r.cov", { n: entry.count });
  if (entry.kind === "who_is" && entry.count !== null) return t("act.r.iAm", { n: entry.count });
  const again = AGAIN.exec(entry.result);
  const base = again ? entry.result.slice(0, again.index) : entry.result;
  const text = base.startsWith(FAILED) ? t("act.r.failed", { what: base.slice(FAILED.length) }) : SIMPLE[base] ? t(SIMPLE[base]) : errorText(base);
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

/** How many requests a call sent. */
const requestsText = (count) => (count === 1 ? t("act.requestsOne") : t("act.requests", { n: count }));

/** What a line asked, in words: the service and what it was about; a call its tool, in the interface's words too. */
const askedText = (entry) => {
  if (entry.kind === "cov") return t("act.cov");
  if (isCall(entry)) return [`${entry.tool} · ${t(`act.tool.${entry.tool}`)}`, entry.requests ? requestsText(entry.requests) : ""].filter(Boolean).join(" · ");
  return `${entry.service} ${entry.what}`;
};

/** Who asked, in words: AI, By hand or Program; nothing from a server that did not say. */
export const sourceText = (entry) => (entry.source ? t(`act.src.${entry.source}`) : "");

/** A line as text for a message to a colleague. */
export const lineText = (entry) => [timeText(entry.at), sourceText(entry), deviceLabel(entry), askedText(entry), tookText(entry), resultText(entry)].filter(Boolean).join("  ");

function askedHtml(entry) {
  if (!isCall(entry)) return h(askedText(entry));
  const count = entry.requests ? ` · ${h(requestsText(entry.requests))}` : "";
  return `<code>${h(entry.tool)}</code> ${h(t(`act.tool.${entry.tool}`))}${count}`;
}

function lineHtml(activity, { entry, child }) {
  const call = isCall(entry);
  const classes = ["act-line", call ? "act-call" : "", child ? "act-child" : "", entry.problem ? "problem" : "", entry.open ? "open" : ""].filter(Boolean).join(" ");
  const device = entry.device !== null ? ` data-device="${entry.device}"` : "";
  const fold = call && entry.requests ? ` data-call="${entry.id}" aria-expanded="${callOpen(activity, entry)}"` : "";
  const source = child ? `<span class="act-source" aria-label="${h(sourceText(entry))}">↳</span>` : `<span class="act-source">${h(sourceText(entry))}</span>`;
  return `<div class="${classes}" id="act-line-${entry.id}" data-line="${entry.id}"${device}${fold} tabindex="0" role="row">
    <span class="act-time">${timeText(entry.at)}</span>${source}<span class="act-device">${h(deviceLabel(entry))}</span>
    <span class="act-asked">${askedHtml(entry)}</span><span class="act-took">${tookText(entry)}</span><span class="act-result">${h(resultText(entry))}</span></div>`;
}

/** The titles of the columns, above the lines. */
const columnsHtml = () => `<div class="act-cols" aria-hidden="true">${["time", "source", "device", "what", "took", "result"].map((column) => `<span>${t(`act.col.${column}`)}</span>`).join("")}</div>`;

/** The head's two facts: who holds things up now, and how the last minute went. */
export function nowHtml(activity) {
  const total = activity.waiting.reduce((sum, device) => sum + device.count, 0);
  const per = activity.waiting.map((device) => `${h(device.name ?? (device.device === null ? t("act.address") : t("act.deviceId", { id: device.device })))} <b>${device.count}</b>`).join(" · ");
  const waiting = total ? `${t("act.waiting", { n: total })} · ${per}` : t("act.nothingWaiting");
  const { ok, problems } = activity.lastMinute;
  const dropped = activity.dropped ? ` <span class="act-dropped">${t("act.dropped")}</span>` : "";
  return `<span class="act-waiting">${t("act.now")}: ${waiting}${dropped}</span>
    <span class="act-minute">${t("act.lastMinute")}: <span class="chip ok">${t("act.okCount", { n: ok })}</span> <span class="chip${problems ? " err" : ""}">${t("act.problemCount", { n: problems })}</span></span>`;
}

/** The lines, newest first, or the word that there are none. */
export function linesHtml(activity) {
  const lines = shownLines(activity);
  if (!lines.length) return `<p class="hint act-empty">${t(activity.entries.size ? "act.emptyFiltered" : "act.empty")}</p>`;
  const capped = lines.length > MOST_LINES ? `<p class="hint">${t("act.capped", { n: MOST_LINES })}</p>` : "";
  return lines.slice(0, MOST_LINES).map((line) => lineHtml(activity, line)).join("") + capped;
}

const drawn = new WeakMap();

function lineNode(activity, line) {
  const html = lineHtml(activity, line);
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
  const all = shownLines(activity);
  const nodes = [...host.children];
  const kept = all.slice(all.length - nodes.length);
  const fits = all.length <= MOST_LINES && nodes.length > 0 && nodes.length <= all.length
    && nodes.every((node, index) => node.classList.contains("act-line") && Number(node.dataset.line) === kept[index].entry.id);
  if (!fits) {
    host.innerHTML = linesHtml(activity);
    host.querySelectorAll(".act-line").forEach((node, index) => drawn.set(node, lineHtml(activity, all[index])));
    return;
  }
  nodes.forEach((node, index) => {
    if (drawn.get(node) !== lineHtml(activity, kept[index])) node.replaceWith(lineNode(activity, kept[index]));
  });
  host.prepend(...all.slice(0, all.length - nodes.length).map((line) => lineNode(activity, line)));
}

/** The devices to filter by: the ones the search found, and one chosen that is no longer among them. */
function deviceOptions(state) {
  const known = (state.scan.devices ?? []).map((device) => [device.instance, device.name ?? t("act.deviceId", { id: device.instance })]);
  const chosen = Number(state.activity.device);
  if (state.activity.device !== "" && !known.some(([instance]) => instance === chosen)) known.push([chosen, t("act.deviceId", { id: chosen })]);
  const options = known.sort((a, b) => a[1].localeCompare(b[1])).map(([instance, name]) => `<option value="${instance}"${instance === chosen ? " selected" : ""}>${h(name)}</option>`);
  return `<option value="">${t("act.allDevices")}</option>${options.join("")}`;
}

/** The drawer's two views, Activity and Messages (messages.js), as buttons in its head. */
export function viewTabsHtml(view) {
  const tab = (name, label) => `<button type="button" class="quiet" data-act="drawer-view" data-view="${name}" aria-pressed="${view === name}">${t(label)}</button>`;
  return `<div class="act-views" role="group" aria-label="${t("msg.views")}">${tab("activity", "act.title")}${tab("messages", "msg.title")}</div>`;
}

/** The whole drawer, or nothing while it is shut. */
export function activityHtml(state) {
  const activity = state.activity;
  if (!activity.open) return "";
  const paused = activity.frozen !== null;
  return `<div class="act-resize" id="resize-activity" role="separator" aria-orientation="horizontal" tabindex="0" title="${t("act.resize")}" aria-label="${t("act.resize")}"></div>
    <div class="act-head">
      ${viewTabsHtml("activity")}
      <select id="activity-device" aria-label="${t("act.deviceFilter")}">${deviceOptions(state)}</select>
      <button type="button" class="quiet" data-act="activity-problems" aria-pressed="${activity.onlyProblems}">${t("act.problems")}</button>
      ${state.aiAvailable ? `<button type="button" class="quiet" data-act="activity-ai" aria-pressed="${activity.onlyAi}">${t("act.onlyAi")}</button>` : ""}
      <button type="button" class="quiet" data-act="activity-pause" aria-pressed="${paused}">${t(paused ? "act.resume" : "act.pause")}</button>
      <button type="button" class="quiet" data-act="activity-clear">${t("act.clear")}</button>
      <a class="quiet" href="#/settings" data-area-go="settings">${t("act.save")}</a>
      <button type="button" class="quiet act-close" data-act="activity-close">${t("act.close")}</button>
    </div>
    <div class="act-now" id="activity-now">${nowHtml(activity)}</div>
    ${paused ? `<p class="hint act-paused">${t("act.paused")}</p>` : ""}
    ${columnsHtml()}
    <div class="act-lines" id="activity-lines" data-keep="activity-lines" role="table">${linesHtml(activity)}</div>`;
}
