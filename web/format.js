// Small pieces of text and HTML shared by the pages.

import { h } from "./html.js";
import { currentLanguage, errorText, noteText, t, unitName, valueWord } from "./i18n.js";

// BACnet object type numbers
export const BINARY = [3, 4, 5];
export const MULTISTATE = [13, 14, 19];
export const DEVICE_TYPE = 8;
/** Trend Log and Trend Log Multiple: their details show the records the device logged. */
export const TREND_TYPES = [20, 27];
/** Event Log: its details list the alarms and events the device logged. */
export const EVENT_LOG_TYPE = 25;
/** File: its details save it from the device. */
export const FILE_TYPE = 10;
const NAMED_PRIORITIES = [1, 2, 5, 6, 8, 16];

/** Vendor and model, without the brand twice: many models already start with it ("Acme Controls Acme DDC 100"). */
export function deviceMaker(device) {
  const vendor = device.vendor ?? "";
  const model = device.model ?? "";
  const brand = vendor.split(/\s+/)[0].toLowerCase();
  if (brand && model.toLowerCase().includes(brand)) return model;
  return [vendor, model].filter(Boolean).join(" ");
}

export const has = (point, flag) => (point.status ?? "").includes(flag);
export const isFault = (point) => has(point, "fault") || has(point, "alarm") || Boolean(point.error);
export const isOverridden = (point, held) => has(point, "overridden") || held;
export const isHeldEntry = (entry, device, point) => entry.device === device && entry.type === point.type && entry.instance === point.instance;

/** "1 device", "3 devices" in the current language. */
export const deviceCount = (n) => `${n} ${n === 1 ? t("oneDeviceWord") : t("devicesWord")}`;
export const deviceName = (device) => (device.name?.trim() ? device.name : t("device", { n: device.instance }));
export const priorityName = (priority) => (NAMED_PRIORITIES.includes(priority) ? t(`priority.${priority}`) : "");
export const isBinary = (point) => BINARY.includes(point.type);
export const isWord = (point) => isBinary(point) || MULTISTATE.includes(point.type);
export const pointKey = (point) => `${point.type}:${point.instance}`;

/** How an address reads: an MS/TP station is named as one, an IP address stays as it is. */
export function linkText(address) {
  const station = /^MS\/TP (\d+)$/.exec(address);
  return station ? t("station.mstp", { n: station[1] }) : address;
}

/**
 * The station address of a routed device in the form of its network, from the MAC in hex: one
 * octet is an MS/TP station, six are IP:PORT, anything else stays hex. As src/address.rs does it,
 * here because a kept site holds only the MAC.
 */
export function stationText(mac) {
  const octets = (mac.match(/../g) ?? []).map((pair) => Number.parseInt(pair, 16));
  if (octets.length === 1) return t("station.mstp", { n: octets[0] });
  if (octets.length === 6) return `${octets.slice(0, 4).join(".")}:${octets[4] * 256 + octets[5]}`;
  return mac;
}

/** Whether the device sits behind a BACnet router: its `address` is then the router's. */
export const isRouted = (device) => device.network !== null && device.network !== undefined;

/** The adapter to keep when the list is read again: the same address, else the same adapter with a new address, else the system's choice. */
export function chooseAdapter(adapters, wanted) {
  return adapters.find((adapter) => adapter.ip === wanted?.ip)
    ?? adapters.find((adapter) => adapter.name === wanted?.name)
    ?? adapters.find((adapter) => adapter.default) ?? adapters[0] ?? null;
}

/** Types whose present value is a number or a state: these can be watched and recorded. */
export const RECORDABLE = [0, 1, 2, 3, 4, 5, 13, 14, 19];

const sameObject = (entry, device, point) => entry.device === device && entry.type === point.type && entry.instance === point.instance;
export const isWatched = (state, device, point) => state.watch.some((entry) => sameObject(entry, device, point));
export const isRecorded = (state, device, point) => (state.recording?.points ?? []).some((entry) => sameObject(entry, device, point));

/** "state 2" → the device's own text for state 2, where it has one. */
export function stateWord(text, stateTexts) {
  const state = /^state (\d+)$/.exec(text ?? "");
  const own = state && stateTexts?.[Number(state[1]) - 1];
  return own || valueWord(text);
}

/**
 * A multi-state value as its state text with the number behind it, "None (1)": some devices name a
 * state "None", and only the number tells that from no text. Without a text, or with a number
 * outside the texts, the number and the missing text.
 */
export function multiStateWord(point, stateTexts) {
  const state = stateNumber(point, stateTexts ?? []);
  if (!state) return valueWord(point.value);
  const own = stateTexts?.[state - 1];
  return own ? `${own} (${state})` : t("state.noText", { n: state });
}

/**
 * The number of state behind `value`, which is what every live update brings: "state 2" or the
 * device's text. `state` only decides between equal texts, it may be older than the value.
 */
function stateNumber({ value, state }, stateTexts) {
  if (state && stateTexts[state - 1] === value) return state;
  const spelled = /^state (\d+)$/.exec(value ?? "");
  return spelled ? Number(spelled[1]) : stateTexts.indexOf(value) + 1;
}

/** Takes what was read again of a point into the one the list holds. */
export function takeReading(known, { value, state, status, error }) {
  Object.assign(known, { value, state, status, error });
}

/** The words of a binary or multi-state value as the list shows them. */
const wordOf = (point, stateTexts) => (MULTISTATE.includes(point.type) ? multiStateWord(point, stateTexts) : stateWord(point.value, stateTexts));

/** The number and the unit apart: "21.4 °C" → ["21.4", "°C"]. */
export function split(point) {
  const unit = point.units;
  const value = point.value ?? "";
  if (unit && value.endsWith(` ${unit}`)) return [value.slice(0, -unit.length - 1), unit];
  return [value, ""];
}

/** A unit with its name in the interface's language: "% (Prozent)". A unit without a translation stays as its symbol alone, or as the English BACnet name where it has no symbol; in English every unit has its BACnet name. */
export function unitTitle(point) {
  const name = unitName(point.units_name) || (currentLanguage() === "en" ? point.units_name : "");
  return name && name !== point.units ? `${point.units} (${name})` : point.units;
}

/** The value as HTML for a list or the detail area: number and unit apart, words translated. */
export function valueHtml(point, stateTexts) {
  if (isWord(point)) return `<span class="word" title="${h(wordOf(point, stateTexts))}">${h(wordOf(point, stateTexts))}</span>`;
  const [number, unit] = split(point);
  return `<span class="num">${h(valueWord(number))}</span><span class="unit" title="${h(unit ? unitTitle(point) : "")}">${h(unit ?? "")}</span>`;
}

/** The value as plain text, for the clipboard: the same words as in the list. */
export function valueText(point, stateTexts) {
  if (isWord(point)) return wordOf(point, stateTexts);
  const [number, unit] = split(point);
  return [valueWord(number), unit].filter(Boolean).join(" ");
}

/** State chips: red for faults and alarms, orange for overrides. Never colour alone. */
export function chips(point, held) {
  const out = [];
  if (held) out.push(`<span class="chip warn">${t("chip.held")}</span>`);
  if (has(point, "alarm")) out.push(`<span class="chip err">${t("chip.alarm")}</span>`);
  if (has(point, "fault")) out.push(`<span class="chip err">${t("chip.fault")}</span>`);
  if (has(point, "overridden")) out.push(`<span class="chip warn">${t("chip.overridden")}</span>`);
  if (has(point, "out of service")) out.push(`<span class="chip warn">${t("chip.outOfService")}</span>`);
  if (point.error) out.push(`<span class="chip err" title="${h(errorText(point.error))}">${t("readError")}</span>`);
  return out.join("");
}

/** Notes on what bacnetio already worked around: information, not a call to act, so not orange. */
export const WORKED_AROUND = ["search_adds", "broadcast_blocked", "broadcast_not_passed", "some_only_direct"];
export const noteStrip = (note) => `<div class="strip${WORKED_AROUND.includes(note.code) ? " info" : ""}">${h(noteText(note))}</div>`;
export const errorStrip = (text) => (text ? `<div class="strip err">${h(errorText(text))}</div>` : "");
