// The chosen data point beside the list: its value, who sets it, writing, trend logs and all
// properties.

import { shownProposal } from "./ai-access.js";
import { figures } from "./analysis.js";
import { chartHtml, numberText } from "./chart.js";
import { MULTISTATE, EVENT_LOG_TYPE, FILE_TYPE, RECORDABLE, TREND_TYPES, chips, errorStrip, has, isBinary, split, stateWord, unitTitle, valueHtml } from "./format.js";
import { h } from "./html.js";
import { currentLocale, errorText, eventStateText, objectText, statusText, t, valueWord } from "./i18n.js";
import { priorityLabel } from "./plugins.js";
import { propertiesBarHtml, propertySectionsHtml } from "./properties.js";

/** Schedule and calendar objects. */
const TIME_TYPES = [17, 6];
const PRIORITIES = Array.from({ length: 16 }, (_, index) => index + 1);
/** Objects whose present value is a number or a state, the only ones a recording can chart. */
/** Value objects may be writable without a priority array; the device decides. */
const WRITABLE_WITHOUT_PRIORITY = [2, 5, 19, 40, 45, 46, 48, 54, 55];

/** Whether the present value of this object can be changed from bacnetio: commandable, or a value the device lets be written. */
export const isWritable = (object) => Boolean(object.commandable || WRITABLE_WITHOUT_PRIORITY.includes(object.type));

/** The point as read with the list: its state texts name multi-state values. */
const listed = (state, object) => state.points?.find((point) => point.type === object.type && point.instance === object.instance);

/** The slot that wins: the lowest number holding a value. */
const winningSlot = (object) => (object.priority_array ?? []).find((slot) => slot.value !== null);

/** One sentence: which priority wins and what the point is without any. */
function stackSentence(object, stateTexts) {
  const winner = winningSlot(object);
  const fallback = object.relinquish_default === null ? "?" : stateWord(object.relinquish_default, stateTexts);
  if (!winner) return t("stack.free", { value: `<span class="value-word">${h(fallback)}</span>` });
  return t("stack.wins", { priority: winner.priority, value: `<span class="value-word">${h(stateWord(winner.value, stateTexts))}</span>` });
}

/** The set slots, one row each: number, name, value, who holds it, and the way to release it. */
function setSlotsHtml(state, object, stateTexts) {
  const rows = (object.priority_array ?? []).filter((slot) => slot.value !== null).map((slot) => {
    const label = priorityLabel(state, slot.priority);
    const holder = slot.mine ? t("you") : t("stack.other");
    // someone else's value is released only behind the unlock, and the click asks again
    const release = slot.mine
      ? `<button type="button" class="to-plant" data-act="release" data-priority="${slot.priority}" title="${h(t("releaseMine", { priority: slot.priority }))}">${t("release")}</button>`
      : state.writeUnlocked ? `<button type="button" class="quiet" data-act="release-other" data-priority="${slot.priority}" title="${h(t("releaseOther", { priority: slot.priority }))}">${t("release")}</button>` : "";
    return `<li class="slot-row${slot === winningSlot(object) ? " win" : ""}${slot.mine ? " mine" : ""}"><span class="n">${slot.priority}</span>
      <span class="name">${h(label.name)}</span><b class="v">${h(stateWord(slot.value, stateTexts))}</b><span class="who">${h(holder)}</span>${release}</li>`;
  }).join("");
  return rows ? `<ul class="slot-rows">${rows}</ul>` : "";
}

/** An unlocked slot chooses its priority, by click or key; a screen reader hears it in words. */
function slotButton(state, slot, label, stateTexts) {
  const { priority } = slot;
  const held = slot.value === null ? t("slot.empty", { priority }) : t("slot.held", { priority, value: stateWord(slot.value, stateTexts) });
  const words = [held, slot.mine ? t("you") : label.name].filter(Boolean).join(", ");
  return ` id="slot-${priority}" data-act="choose-priority" data-priority="${priority}" role="button" tabindex="0" aria-pressed="${state.writePriority === priority}" aria-label="${h(words)}"`;
}

/** All 16 priorities at once: who holds what. The lowest number wins. */
function slotGridHtml(state, object, stateTexts) {
  const winner = winningSlot(object);
  const cells = (object.priority_array ?? []).map((slot) => {
    const held = slot.value !== null;
    const classes = ["slot", held ? "held" : "", slot === winner ? "win" : "", slot.mine ? "mine" : "", state.writeUnlocked && state.writePriority === slot.priority ? "chosen" : ""].filter(Boolean).join(" ");
    const label = priorityLabel(state, slot.priority);
    const title = label.name ? ` title="${h(label.by ? `${label.name} (${label.by})` : label.name)}"` : "";
    return `<li class="${classes}"${title}${state.writeUnlocked ? slotButton(state, slot, label, stateTexts) : ""}>
      <span class="n">${slot.priority}</span><span class="v">${held ? h(stateWord(slot.value, stateTexts)) : "–"}</span>
      <span class="who">${h(slot.mine ? t("you") : label.name)}</span></li>`;
  }).join("");
  return `<ul class="slots">${cells}</ul>`;
}

/** Who sets the value: the winner in a sentence, the set slots, the full grid on request. */
function stackHtml(state, object, stateTexts) {
  const winner = winningSlot(object);
  const fallback = object.relinquish_default === null ? "?" : stateWord(object.relinquish_default, stateTexts);
  const shown = state.priorityGrid;
  // a release that would not act asks here, where its button is, whether or not the form is open
  const ask = state.confirm && state.confirm.kind !== "write" ? confirmHtml(state, stateTexts) : "";
  return `<h3>${t("stack.title")}</h3><p class="stack-now">${stackSentence(object, stateTexts)}</p>
    ${winner ? `<p class="hint">${t("default")}: ${h(fallback)}</p>` : ""}${ask}${setSlotsHtml(state, object, stateTexts)}
    <button type="button" class="quiet" data-act="priority-grid" aria-expanded="${shown}">${t(shown ? "stack.hideAll" : "stack.showAll")}</button>
    ${shown ? `<p class="hint">${t("stack.lead")}</p>${slotGridHtml(state, object, stateTexts)}` : ""}`;
}

/** The object name's path and its last segment; a name without a path has no path. */
function splitName(name) {
  const cut = name.lastIndexOf("/");
  return { path: cut > 0 ? name.slice(0, cut) : "", last: name.slice(cut + 1) };
}

/** The point's head: the last segment large, broken after underscores; the path small, copied with a click. */
function headHtml(object) {
  const name = object.name || objectText(object);
  const { path, last } = splitName(name);
  const large = h(last).replaceAll("_", "_<wbr>");
  const shortPath = path ? `<span class="path" title="${h(name)}">${h(path)}</span>` : "";
  return `<div class="dhead"><b>${large}</b>${shortPath}<span class="sub">${h(objectText(object))}</span></div>`;
}

/** Copy name stands with the buttons below the value, so that a narrow column keeps the value under the head. */
function copyNameHtml(object) {
  const name = object.name || objectText(object);
  return `<button type="button" class="quiet copy-name" data-act="copy-name" data-name="${h(name)}" title="${h(t("copyName"))}">${t("copyNameButton")}</button>`;
}

function inputHtml(state, object, stateTexts) {
  const draft = state.newValue;
  if (isBinary(object)) {
    const option = (value, label) => `<option value="${value}"${draft === value ? " selected" : ""}>${label}</option>`;
    return `<label>${t("newValue")}<select id="new-value">${option("active", t("active"))}${option("inactive", t("inactive"))}</select></label>`;
  }
  if (MULTISTATE.includes(object.type) && stateTexts?.length) {
    const current = draft ?? /^state (\d+)$/.exec(object.value)?.[1];
    const options = stateTexts.map((text, index) => `<option value="${index + 1}"${String(index + 1) === current ? " selected" : ""}>${index + 1} · ${h(text || t("state", { n: index + 1 }))}</option>`).join("");
    return `<label>${t("newState")}<select id="new-value">${options}</select></label>`;
  }
  if (MULTISTATE.includes(object.type)) {
    return `<label>${t("newState")}<input id="new-value" class="mono" inputmode="numeric" value="${h(draft ?? object.value.replace(/^state /, ""))}"></label>`;
  }
  return `<label>${t("newValue")}${object.units ? ` (${h(object.units)})` : ""}<input id="new-value" class="mono" value="${h(draft ?? valueWord(split(object)[0]))}"></label>`;
}

/** A write or release that would not act asks first. */
function confirmHtml(state, stateTexts) {
  const { kind, priority, winner } = state.confirm;
  const values = { priority, winner: winner.priority, value: h(stateWord(winner.value, stateTexts)) };
  return `<div class="ask"><b>${t(`confirm.${kind}`, values)}</b>
    <div class="actions"><button type="button" class="to-plant" data-act="confirm-yes">${t(`confirm.${kind}Anyway`, values)}</button><button type="button" class="quiet" data-act="confirm-no">${t("cancel")}</button></div></div>`;
}

/** The unlock question, the form and the confirmation; the button that opens them is in the action row. */
function writeHtml(state, object, stateTexts) {
  if (state.writeUnlocked && state.confirm?.kind === "write") return confirmHtml(state, stateTexts);
  if (!state.writeUnlocked && state.asking !== true) return "";
  if (!state.writeUnlocked) {
    return `<div class="ask"><b>${t("unlock.title")}</b><span>${t("unlock.text")}</span>
      <div class="actions"><button type="button" data-act="unlock">${t("unlock.allow")}</button><button type="button" class="quiet" data-act="cancel-write">${t("cancel")}</button></div></div>`;
  }
  const priorities = PRIORITIES.map((priority) => `<option value="${priority}"${priority === state.writePriority ? " selected" : ""}>${[priority, priorityLabel(state, priority).name].filter(Boolean).join(" · ")}</option>`).join("");
  const priority = object.commandable ? `<label>${t("priority")}<select id="priority">${priorities}</select></label>` : "";
  // someone else's value, chosen in the grid: the plant may depend on it, hence the question
  const chosen = (object.priority_array ?? []).find((slot) => slot.priority === state.writePriority);
  const releaseOther = object.commandable && chosen && chosen.value !== null && !chosen.mine
    ? `<button type="button" class="quiet" data-act="release-other" data-priority="${chosen.priority}">${t("releaseOther", { priority: chosen.priority })}</button>` : "";
  return `<div class="form">${inputHtml(state, object, stateTexts)}${priority}</div>
    <div class="actions"><button type="button" class="to-plant" data-act="write">${t("writeValue")}</button>${releaseOther}</div>`;
}

/** The new value of a proposal in words: a multi-state value by its state text. */
function proposedValueText(object, proposal, stateTexts) {
  const text = MULTISTATE.includes(object.type) ? `state ${proposal.value}` : proposal.value;
  const word = stateWord(text, stateTexts);
  return object.units && /^-?\d/.test(proposal.value) ? `${word} ${object.units}` : word;
}

/**
 * The write dialog filled from the AI's proposal: what it would change, its reason quoted and marked
 * as the AI's, and the same unlock and question about a higher priority as a write by hand.
 */
function proposalHtml(state, object, proposal, stateTexts) {
  if (state.writeUnlocked && state.confirm?.kind === "write") return confirmHtml(state, stateTexts);
  const slot = (object.priority_array ?? []).find((candidate) => candidate.priority === proposal.priority);
  const release = proposal.kind === "release";
  const rows = [
    [t("ai.pr.current"), valueWord(object.value)],
    [t("ai.pr.atPriority", { priority: proposal.priority }), slot?.value ? stateWord(slot.value, stateTexts) : "–"],
    [t(release ? "ai.pr.after" : "newValue"), release ? t("ai.pr.free") : proposedValueText(object, proposal, stateTexts)],
    [t("priority"), [proposal.priority, priorityLabel(state, proposal.priority).name].filter(Boolean).join(" · ")],
  ];
  const facts = rows.map(([label, text]) => `<dt>${h(label)}</dt><dd>${h(text)}</dd>`).join("");
  const reason = proposal.reason ? `<p class="hint">${t("ai.pr.reasonBy")}</p><blockquote class="ai-reason">${h(proposal.reason)}</blockquote>` : "";
  const decline = `<button type="button" class="quiet" data-act="ai-proposal-decline" data-id="${proposal.id}">${t("ai.pr.decline")}</button>`;
  const decide = state.writeUnlocked
    ? `<div class="actions"><button type="button" class="to-plant" data-act="ai-proposal-write">${t(release ? "release" : "ai.pr.write")}</button>${decline}</div>`
    : `<p><b>${t("unlock.title")}</b> ${t("unlock.text")}</p><div class="actions"><button type="button" data-act="unlock">${t("unlock.allow")}</button>${decline}</div>`;
  return `<div class="ask ai-proposal"><b>${t(release ? "ai.pr.titleRelease" : "ai.pr.titleWrite")}</b>
    <dl class="facts">${facts}</dl>${reason}${decide}</div>`;
}

/** One logged point: its chart and its lowest, highest and mean value. */
function trendSeriesHtml(id, series) {
  const found = figures(series.samples);
  const summary = found.low === null ? "" : `<dl class="facts"><dt>${t("rec.low")}</dt><dd class="mono">${h(numberText(found.low))}</dd><dt>${t("rec.high")}</dt><dd class="mono">${h(numberText(found.high))}</dd><dt>${t("rec.mean")}</dt><dd class="mono">${h(numberText(found.mean))}</dd></dl>`;
  return `${chartHtml(id, series, t("trend.empty"))}${summary}`;
}

/**
 * A Trend Log's records as one chart; a Trend Log Multiple's as one chart per point it logs, each
 * on its own axis, as their units differ.
 */
function trendHtml(state, object) {
  const trend = state.trend;
  if (!trend) return `<p class="hint">${t("trend.reading")}</p>`;
  if (trend.error) return errorStrip(trend.error);
  const columns = trend.columns ?? [{ name: object.name || objectText(object), units: "" }];
  const charts = columns.map((column, index) => {
    const series = { samples: trend.records.map((record) => [Date.parse(record[0]), record[index + 1] ?? null]), units: column.units ?? "", label: column.name };
    const heading = trend.columns ? `<h4>${h(column.name)}${column.units ? ` <span class="unit">${h(column.units)}</span>` : ""}</h4>` : "";
    return heading + trendSeriesHtml(`trend-${object.instance}-${index}`, series);
  }).join("");
  const notes = [trend.gaps ? t("trend.gaps") : "", trend.truncated ? t("trend.truncated") : ""].filter(Boolean).map((text) => `<p class="hint">${h(text)}</p>`).join("");
  const csv = trend.records.length ? `<div class="actions"><a class="quiet" href="/api/devices/${state.device.instance}/objects/${object.type}/${object.instance}/trend.csv" download>${t("trend.export")}</a></div>` : "";
  const counted = trend.columns ? t("trend.recordsOf", { n: trend.records.length, points: trend.columns.length }) : t("trend.records", { n: trend.records.length });
  return `<p class="sub">${counted}</p>${charts}${notes}${csv}`;
}

/** How many logged alarms and events the details list; the CSV holds all. */
const EVENTS_SHOWN = 100;

/** The colour of a state: back to normal is good, a fault is an error, everything else a warning. */
const stateChip = (to) => (to === "normal" ? "ok" : to === "fault" ? "err" : "warn");

/** One logged alarm or event: when (the device's own time), which point, into which state, its text. */
function loggedEventHtml(event) {
  const when = new Date(Date.parse(event.time)).toLocaleString(currentLocale(), { dateStyle: "short", timeStyle: "short" });
  const chip = event.acknowledged ? `<span class="chip">${t("evlog.acked")}</span>` : `<span class="chip ${stateChip(event.to)}">${h(eventStateText(event.to))}</span>`;
  const text = event.text ? `<span class="desc">${h(event.text)}</span>` : "";
  return `<div class="alarm logged"><span class="cut" title="${h(event.object)}"><span class="mono when">${h(when)}</span>${h(event.name)}${text}</span><span class="chips">${chip}</span></div>`;
}

/** An Event Log's records newest first: what the plant did while nobody watched. */
function eventLogHtml(state, object) {
  const log = state.eventLog;
  if (!log) return `<p class="hint">${t("evlog.reading")}</p>`;
  if (log.error) return errorStrip(log.error);
  if (!log.records.length) return `<p class="hint">${t("evlog.empty")}</p>`;
  const newest = [...log.records].reverse();
  const rows = newest.slice(0, EVENTS_SHOWN).map(loggedEventHtml).join("");
  const notes = [log.gaps ? t("evlog.gaps") : "", log.truncated ? t("evlog.truncated") : "", newest.length > EVENTS_SHOWN ? t("evlog.shown", { n: EVENTS_SHOWN }) : ""].filter(Boolean).map((text) => `<p class="hint">${h(text)}</p>`).join("");
  const csv = `<div class="actions"><a class="quiet" href="/api/devices/${state.device.instance}/objects/${object.type}/${object.instance}/events.csv" download>${t("evlog.export")}</a></div>`;
  return `<p class="sub">${t("evlog.records", { n: log.records.length })}</p><div class="alarms">${rows}</div>${notes}${csv}`;
}

/** A File object: saved whole from the device on this computer; nothing goes back to it. */
function fileHtml(state) {
  const label = state.savingFile ? t("file.saving") : t("file.save");
  return `<p class="hint">${t("file.hint")}</p><div class="actions"><button type="button" class="quiet" data-act="save-file"${state.savingFile ? " disabled" : ""}>${label}</button></div>`;
}

function changesHtml(changes) {
  return changes.map((change) => `<span class="time-change"><b class="mono">${h(change.time)}</b> ${h(valueWord(change.value))}</span>`).join("") || `<span class="sub">–</span>`;
}

/** The week of a schedule from Monday, and what is different on exceptional days. */
function scheduleHtml(state, times) {
  const day = (index) => new Date(Date.UTC(2024, 0, 1 + index)).toLocaleDateString(currentLocale(), { weekday: "short", timeZone: "UTC" });
  const week = times.week.map((changes, index) => {
    if (state.editDay === index) {
      return `<dt>${h(day(index))}</dt><dd><div class="property-edit"><input id="day-changes" class="mono" value="${h(state.editDayText)}" placeholder="06:00 21.5; 18:00 17">
        <button type="button" class="to-plant" data-act="day-write">${t("writeValue")}</button><button type="button" class="quiet" data-act="day-cancel">${t("cancel")}</button></div><p class="hint">${t("sched.nullHint")}</p></dd>`;
    }
    const edit = state.writeUnlocked ? ` <button type="button" class="quiet" data-act="day-edit" data-day="${index}">${t("change")}</button>` : "";
    return `<dt>${h(day(index))}</dt><dd>${changesHtml(changes)}${edit}</dd>`;
  }).join("");
  const exceptions = times.exceptions.map((exception) => `<dt>${h(exception.when)}</dt><dd>${changesHtml(exception.changes)} <span class="sub">${t("priority")} ${exception.priority}</span></dd>`).join("");
  const unlock = state.writeUnlocked ? "" : `<div class="actions"><button type="button" data-act="ask-write">${t("sched.change")}</button></div>${state.asking === true ? `<div class="ask"><b>${t("unlock.title")}</b><span>${t("unlock.text")}</span>
      <div class="actions"><button type="button" data-act="unlock">${t("unlock.allow")}</button><button type="button" class="quiet" data-act="cancel-write">${t("cancel")}</button></div></div>` : ""}`;
  return `<h3>${t("sched.week")}</h3>${unlock}${week ? `<dl class="facts times">${week}</dl>` : `<p class="hint">${t("sched.empty")}</p>`}
    ${exceptions ? `<h3>${t("sched.exceptions")}</h3><dl class="facts times">${exceptions}</dl>` : ""}`;
}

function timesHtml(state) {
  const times = state.times;
  if (!times) return `<p class="hint">${t("properties.reading")}</p>`;
  if (times.error) return errorStrip(times.error);
  if (times.dates) return `<h3>${t("sched.dates")}</h3>${times.dates.length ? `<ul class="dates">${times.dates.map((date) => `<li>${h(date)}</li>`).join("")}</ul>` : `<p class="hint">${t("sched.empty")}</p>`}`;
  return scheduleHtml(state, times);
}

/** How the live value is kept up to date: a setting of the point that few ever change. */
function liveModeHtml(state, object) {
  const mode = state.liveModes[`${state.device.instance}:${object.type}:${object.instance}`] ?? "auto";
  return `<div class="live-mode"><span class="sub">${t("liveMode.title")}</span><span class="seg">${[["auto", "liveMode.auto"], ["read", "liveMode.read"]].map(([name, label]) => `<button type="button" data-act="live-mode" data-mode="${name}" aria-pressed="${mode === name}">${t(label)}</button>`).join("")}</span></div>`;
}

function propertiesHtml(state, object, isLog) {
  if (!state.technical) return "";
  const live = isLog ? "" : liveModeHtml(state, object);
  if (state.properties === null) return `${live}<p class="hint">${t("properties.reading")}</p>`;
  return `${live}<div class="props-head">${propertiesBarHtml(state)}
    <p class="hint">${t(state.writeUnlocked ? "properties.live" : "properties.liveLocked")}</p>${propertiesUnlockHtml(state)}</div>
    ${propertySectionsHtml(state, object)}`;
}

/** Objects without a value to write, such as inputs, have their own way to the unlock here. */
function propertiesUnlockHtml(state) {
  if (state.writeUnlocked) return "";
  if (state.asking !== "properties") return `<div class="actions"><button type="button" data-act="ask-properties">${t("properties.change")}</button></div>`;
  return `<div class="ask"><b>${t("unlock.title")}</b><span>${t("unlock.text")}</span>
    <div class="actions"><button type="button" data-act="unlock">${t("unlock.allow")}</button><button type="button" class="quiet" data-act="cancel-write">${t("cancel")}</button></div></div>`;
}

export function detailHtml(state) {
  const object = state.object;
  // `open` is the phone's drawer; `shut` is the column the user closed beside the list (from 1200 px)
  const open = `${state.detailOpen ? " open" : ""}${state.detailShut ? " shut" : ""}`;
  const back = `<button type="button" class="quiet back" data-act="close-detail">← ${t("back")}</button>
    <button type="button" class="quiet close-data" data-act="shut-detail">${t("close")}</button>`;
  if (!object) return `<aside class="detail${open}">${back}${errorStrip(state.objectError) || `<p class="hint">${t("pts.reading")}</p>`}</aside>`;
  const point = listed(state, object);
  const stateTexts = point?.state_texts;
  const isTrend = TREND_TYPES.includes(object.type);
  const isEventLog = object.type === EVENT_LOG_TYPE;
  // a log keeps records, not a value of its own: nothing to show live
  const isFile = object.type === FILE_TYPE;
  const isLog = isTrend || isEventLog || isFile;
  const held = state.held.some((entry) => entry.device === state.device.instance && entry.type === object.type && entry.instance === object.instance);
  const live = state.liveSource === "cov" ? `<span class="chip ok" title="${h(t("chip.liveHint"))}">${t("chip.live")}</span>` : "";
  const writable = isWritable(object);
  const proposal = shownProposal(state);
  const recorded = (state.recording?.points ?? []).some((entry) => entry.device === state.device.instance && entry.type === object.type && entry.instance === object.instance);
  const watched = state.watch.some((entry) => entry.device === state.device.instance && entry.type === object.type && entry.instance === object.instance);
  // one row of toggles: each shows whether it is on, the long words stay as tooltips
  // by its id the keyboard focus stays on the switch when its action changes with its state (focus.js)
  const toggle = (id, act, on, label, tip) => `<button type="button" id="${id}" class="quiet" data-act="${act}" aria-pressed="${on}" title="${tip}">${label}</button>`;
  const watch = RECORDABLE.includes(object.type) ? toggle("toggle-watch", watched ? "watch-remove-here" : "watch-add", watched, t("act.watch"), t(watched ? "watch.remove" : "watch.add")) : "";
  const record = RECORDABLE.includes(object.type) ? toggle("toggle-record", recorded ? "rec-remove-here" : "rec-add", recorded, t("act.record"), t(recorded ? "rec.removeHere" : "rec.add")) : "";
  const facts = [[t("col.type"), objectText(object)], [t("description"), object.description || "–"], [t("status"), statusText(object.status)]];
  if (object.units) facts.push([t("unit"), unitTitle(object)]);
  if (object.error) facts.push([t("readProblem"), errorText(object.error)]);
  const value = isLog ? "" : `<div class="big">${valueHtml(object, stateTexts)}</div>`;
  const who = writable && object.commandable ? stackHtml(state, object, stateTexts) : "";
  // the next step first, then the two switches and Copy name; the form it opens stands under the row
  const change = writable && !proposal && !state.writeUnlocked && state.asking !== true ? `<button type="button" data-act="ask-write">${t("changeValue")}</button>` : "";
  const actions = `<div class="actions act-row">${change}<span class="toggles">${watch}${record}${copyNameHtml(object)}</span></div>`;
  const direct = writable && !object.commandable ? `<h3>${t("direct.title")}</h3><p class="hint">${t("direct.lead")}</p>` : "";
  return `<aside class="detail${open}" data-keep="point-detail">${back}
    ${headHtml(object)}
    ${value}<div class="chips">${chips(object, held)}${live}</div>${has(object, "overridden") ? `<p class="hint">${t("overridden.why")}</p>` : ""}
    ${errorStrip(state.error)}
    ${actions}${proposal ? proposalHtml(state, object, proposal, stateTexts) : writable ? writeHtml(state, object, stateTexts) : ""}
    ${who}${direct}
    ${isTrend ? `<h3>${t("trend.title")}</h3>${trendHtml(state, object)}` : ""}
    ${isEventLog ? `<h3>${t("evlog.title")}</h3>${eventLogHtml(state, object)}` : ""}
    ${isFile ? `<h3>${t("file.title")}</h3>${fileHtml(state)}` : ""}
    ${TIME_TYPES.includes(object.type) ? timesHtml(state) : ""}
    <h3>${t("details")}</h3>
    <dl class="facts">${facts.map(([label, text]) => `<dt>${h(label)}</dt><dd>${h(text)}</dd>`).join("")}</dl>
    <button type="button" class="quiet disclosure" data-act="technical" aria-expanded="${Boolean(state.technical)}" title="${t(state.technical ? "hideTechnical" : "showTechnical")}">${t("act.technical")}<span aria-hidden="true">${state.technical ? "▴" : "▾"}</span></button>
    ${propertiesHtml(state, object, isLog)}
  </aside>`;
}
