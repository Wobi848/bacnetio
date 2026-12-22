// The log: values you still hold in the plant, with release, and every write of this session.

import { DEVICE_TYPE, deviceName } from "./format.js";
import { exportFilesMenu } from "./menu-html.js";
import { h } from "./html.js";
import { currentLocale, errorText, objectText, t, valueWord } from "./i18n.js";

/**
 * Joining and leaving an MS/TP trunk or a BACnet/SC network are logged under no device
 * (docs/concept-mstp.md, docs/concept-sc.md).
 */
const TRUNK_DEVICE = 4194303;
const TRUNK_ENTRY = /^(Joined|Left) the MS\/TP trunk on (\S+) at (\d+) baud as station (\d+)$/;
const ADAPTER_ENTRY = /^The adapter on (\S+) is gone: bacnetio lost the MS\/TP trunk it had joined as station (\d+)$/;
const HUB_ENTRY = /^(Connected to|Left) the BACnet\/SC hub at (\S+)$/;

/** "Joined the trunk on COM3 at 38400 baud as station 9" in the interface's language. */
function trunkText(text) {
  const [, connected, hub] = text.match(HUB_ENTRY) ?? [];
  if (connected) return t(connected === "Left" ? "log.scLeft" : "log.scConnected", { hub });
  const [, gonePort, goneStation] = text.match(ADAPTER_ENTRY) ?? [];
  if (gonePort) return t("log.adapterLost", { port: gonePort, station: goneStation });
  const [, done, port, baud, station] = text.match(TRUNK_ENTRY) ?? [];
  if (!done) return text;
  return t(done === "Joined" ? "log.joined" : "log.left", { port, baud, station });
}

/** The device's name as found, or its number. */
function ownerName(state, entry) {
  if (entry.device === TRUNK_DEVICE) return HUB_ENTRY.test(entry.value ?? "") ? t("log.scNetwork") : t("log.trunk");
  const device = state.scan.devices?.find((found) => found.instance === entry.device);
  return device ? deviceName(device) : t("device", { n: entry.device });
}

/** "AHU-01 · Heating valve" for a held or logged entry, with the names known from reading. */
function entryLabel(state, entry) {
  // the clock belongs to the device itself: its name once is enough
  if (entry.type === DEVICE_TYPE) return ownerName(state, entry);
  return `${ownerName(state, entry)} · ${pointName(state, entry)}`;
}

/** The point's name as read, or its object: what the user wrote to. */
function pointName(state, entry) {
  if (entry.type === DEVICE_TYPE) return ownerName(state, entry);
  return state.objectNames[`${entry.device}:${entry.type}:${entry.instance}`] ?? objectText(entry);
}

/** Below the name: the device and the object, unless the entry is the device itself. */
function pointPlace(state, entry) {
  return entry.type === DEVICE_TYPE ? "" : `${ownerName(state, entry)} · ${objectText(entry)}`;
}

/** When it was written: a value held for days may no longer fit the plant. */
function heldSince(entry) {
  const time = new Date(entry.time * 1000);
  const today = time.toDateString() === new Date().toDateString();
  const clock = time.toLocaleTimeString(currentLocale(), { hour: "2-digit", minute: "2-digit" });
  return today ? clock : `${time.toLocaleDateString(currentLocale())} ${clock}`;
}

/** The value written and the unit the point list read for it: ["50", "%"], ["On", ""]. */
function writtenValue(state, entry) {
  const unit = state.objectUnits[`${entry.device}:${entry.type}:${entry.instance}`];
  return [valueWord(entry.value ?? ""), unit && /^-?\d/.test(entry.value ?? "") ? unit : ""];
}

/** The value held, the unit apart so it can be quieter. */
function heldValue(state, entry) {
  if (!entry.priority) return "";
  const [value, unit] = writtenValue(state, entry);
  return `${h(value)}${unit ? `<span class="unit">${h(unit)}</span>` : ""}`;
}

/** What holds it in the plant: a priority, out of service, or a device told to stay silent. */
function heldKind(entry) {
  if (entry.priority) return `${t("priority")} ${entry.priority}`;
  if (!entry.stops_communication) return t("chip.outOfService");
  return entry.sending_only ? t("held.sendingOff") : t("held.silent");
}

/** Which value a held entry is, so that a click addresses it however the list moved (focus.js keeps the focus by it). */
export const heldKey = (entry) => [entry.device, entry.type, entry.instance, entry.priority, entry.action].join(":");

function heldRows(state) {
  if (!state.held.length) return `<div class="empty"><h2>${t("held.noneTitle")}</h2><span>${t("held.noneText")}</span></div>`;
  return state.held.map((entry) => {
    // a value on an MS/TP trunk or an SC network is released only from there: the line says so
    const trunk = /^(MS\/TP \d+|SC [0-9a-f:]{17})$/.test(entry.address ?? "") ? entry.address : "";
    const place = [pointPlace(state, entry), trunk, t("held.since", { time: heldSince(entry) })].filter(Boolean).join(" · ");
    const release = entry.stops_communication ? t("cmd.resume") : t("release");
    const which = h(heldKey(entry));
    return `<div class="row held"><span class="name">${h(pointName(state, entry))}<span class="desc">${h(place)}</span></span>
      <span class="val">${heldValue(state, entry)}</span><span class="chips"><span class="chip warn">${h(heldKind(entry))}</span></span>
      <span class="act"><button type="button" class="to-plant" data-held="${which}" data-act="release-held">${release}</button></span></div>`;
  }).join("");
}

/** What a log entry did, in words: "set to 50 % at priority 8". */
function logWhat(state, entry) {
  const actions = { write: () => t("log.wrote", { value: writtenValue(state, entry).filter(Boolean).join(" ") }), release: () => t("log.released"), clock: () => t("log.clock", { value: entry.value }), property: () => t("log.property", { value: entry.value }), command: () => trunkText(entry.value ?? "") };
  const what = actions[entry.action]?.() ?? entry.action;
  const done = entry.priority ? what + t("log.atPriority", { priority: entry.priority }) : what;
  return entry.proposed_by_ai ? `${done} · ${t("log.byAi")}` : done;
}

/** Newest first; only a refused write gets a chip, with the device's reason beside it. */
function logRows(state) {
  if (!state.log.length) return `<div class="empty"><span>${t("log.empty")}</span></div>`;
  return [...state.log].reverse().map((entry) => {
    const time = new Date(entry.time * 1000).toLocaleTimeString(currentLocale());
    const refused = entry.error ? `<span class="chip err">${t("log.refusedShort")}</span>` : "";
    const said = entry.error ? errorText(entry.error) : "";
    const reason = said ? `<span class="desc reason" title="${h(said)}">${h(said)}</span>` : "<span></span>";
    return `<div class="row log${entry.error ? " refused" : ""}"><span class="when">${h(time)}</span><span class="name">${h(pointName(state, entry))}<span class="desc">${h([pointPlace(state, entry), logWhat(state, entry)].filter(Boolean).join(" · "))}</span></span>
      <span class="chips">${refused}</span>${reason}</div>`;
  }).join("");
}

/** Values held stay in the plant after you have gone, so leaving asks first. */
export function leaveHtml(state) {
  if (!state.leaving) return "";
  const list = state.held.map((entry) => `<li>${h(entryLabel(state, entry))}${entry.priority ? ` = ${h(valueWord(entry.value))}` : ""} · ${h(heldKind(entry))}</li>`).join("");
  return `<div class="modal" role="dialog" aria-modal="true"><div class="modal-box"><h2>${state.held.length === 1 ? t("leave.titleOne") : t("leave.title", { n: state.held.length })}</h2>
    <ul>${list}</ul><p>${t("leave.text")}</p>
    <div class="actions"><button type="button" class="to-plant" data-act="leave-release">${t("leave.releaseAll")}</button><button type="button" class="quiet" data-act="leave-stay">${t("leave.stay")}</button></div></div></div>`;
}

/** The button that releases what is held, naming how many: here and beside the workspace's next step. */
export const releaseLabel = (count) => (count === 1 ? t("next.releaseOne") : t("next.release", { n: count }));

/** How many values are held and what to do about them; the next step names how many it releases. */
function heldLead(state) {
  const count = state.held.length;
  if (!count) return { lead: t("held.leadNone"), next: null };
  return { lead: count === 1 ? t("held.leadOne") : t("held.lead", { n: count }), next: { act: "release-all", label: releaseLabel(count), cls: "to-plant" } };
}

export function viewLog(state) {
  const { lead, next } = heldLead(state);
  const offset = -new Date().getTimezoneOffset();
  return {
    title: t("tab.log"),
    lead,
    next,
    bar: `<span class="bar-acts">${exportFilesMenu(state, { csv: `/api/log.csv?offset_min=${offset}`, csvTitle: t("log.export"), excel: "/api/log.xlsx", excelTitle: t("xlsx.logExport"), what: t("tab.log") })}</span>`,
    html: `<div class="split single"><section class="listwrap"><div class="rows" data-keep="log">
      <div class="row group plain"><span class="name">${t("held.now")}</span><span class="count">${state.held.length}</span></div>
      ${heldRows(state)}
      <div class="row group plain"><span class="name">${t("log.written")}</span><span class="count">${state.log.length}</span></div>
      ${logRows(state)}</div></section></div>`,
  };
}
