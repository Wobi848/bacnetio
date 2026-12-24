// Talks to bacnetio's JSON API (docs/api.md). Errors come back as Error with the server's text.

import { errorText, t } from "./i18n.js";

/** Requests a browser sends to one server at the same time; further ones wait their turn in the browser. */
const MOST_AT_ONCE = 6;
/** Requests about a device on their way: those wait for the plant, all others are answered at once. */
let askingDevices = 0;

/** Whether slow requests (a silent device) hold every place, so that another one waits for them and not for bacnetio. */
export const placesTaken = () => askingDevices >= MOST_AT_ONCE;

/** The changes on their way: an identical one sent again meanwhile (a double click) is the same request. */
const sending = new Map();

function call(method, path, body, contentType = "application/json") {
  if (method === "GET" || contentType !== "application/json") return send(method, path, body, contentType);
  const key = `${method} ${path} ${JSON.stringify(body)}`;
  if (!sending.has(key)) sending.set(key, send(method, path, body, contentType).finally(() => sending.delete(key)));
  return sending.get(key);
}

async function send(method, path, ...rest) {
  if (!path.startsWith("/api/devices/")) return exchange(method, path, ...rest);
  askingDevices += 1;
  try {
    return await exchange(method, path, ...rest);
  } finally {
    askingDevices -= 1;
  }
}

/** How long a lost request waits before it is asked again. */
const ASK_AGAIN_MS = 300;

async function answerTo(path, options) {
  const response = await fetch(path, options);
  return { response, text: await response.text() };
}

/**
 * The answer to a request. A browser now and then loses one though bacnetio runs: a reading one is
 * asked once more. Never one that changes something, as it may have arrived, nor one with a time
 * limit, whose misses tell that bacnetio ended (outside.js).
 */
async function ask(path, options) {
  try {
    return await answerTo(path, options);
  } catch (error) {
    if (options.method !== "GET" || options.signal) throw error;
  }
  await new Promise((done) => setTimeout(done, ASK_AGAIN_MS));
  return answerTo(path, options);
}

/** With `limitMs`, an answer that takes longer is given up: an Error with `late`. */
async function exchange(method, path, body, contentType, limitMs) {
  const options = { method, headers: {} };
  if (limitMs) options.signal = AbortSignal.timeout(limitMs);
  if (body !== undefined) {
    options.headers["content-type"] = contentType;
    options.body = contentType === "application/json" ? JSON.stringify(body) : body;
  }
  let response;
  let text;
  try {
    ({ response, text } = await ask(path, options));
  } catch {
    const late = Boolean(options.signal?.aborted);
    throw Object.assign(new Error(t(late ? "outage.stuckTitle" : "notRunning")), { late });
  }
  let data = null;
  try {
    data = text ? JSON.parse(text) : null;
  } catch {
    // not an answer of this bacnetio's API: a proxy, or a program older than this page
    throw new Error(t("badAnswer", { path }));
  }
  if (!response.ok) throw answerError(response, data);
  return data;
}

/** A refusal with the server's text in the reader's language. */
function answerError(response, data) {
  const error = new Error(data?.error ? errorText(data.error) : `${response.status} ${response.statusText}`);
  error.status = response.status;
  // the device did not answer at all (src/failure.rs), as opposed to an answer that refuses
  error.silent = /(^|: )no answer/.test(data?.error ?? "");
  // what else the refusal says, such as the plugin that would replace an installed one
  error.answer = data;
  return error;
}

/** A file to save: the answer's bytes, or an Error with the server's text. */
async function fetchFile(path) {
  let response;
  try {
    response = await fetch(path);
  } catch {
    throw new Error(t("notRunning"));
  }
  if (response.ok) return response.blob();
  let data = null;
  try {
    data = await response.json();
  } catch {
    // no JSON: the status says enough
  }
  throw answerError(response, data);
}

/**
 * A file of a plugin's package, under the folder the server names for it (with a token only this
 * page learns); `..` is refused here, as the browser would resolve it before the server sees it.
 */
export function pluginFileUrl(plugin, path) {
  const parts = String(path).split("/");
  if (parts.some((part) => !part || part === "." || part === "..")) throw new Error(`not a file of the plugin: ${path}`);
  return `${plugin.files}${parts.map(encodeURIComponent).join("/")}`;
}

const objectPath = (device, type, instance) => `/api/devices/${device}/objects/${type}/${instance}`;

export const api = {
  info: () => call("GET", "/api/info"),
  plugins: () => call("GET", "/api/plugins"),
  installPlugin: (file, replace) => call("POST", `/api/plugins${replace ? "?replace=true" : ""}`, file, "application/octet-stream"),
  switchPlugin: (id, on) => call("POST", `/api/plugins/${encodeURIComponent(id)}/switch`, { on }),
  removePlugin: (id) => call("POST", `/api/plugins/${encodeURIComponent(id)}/remove`),
  pluginStore: (id) => call("GET", `/api/plugins/${encodeURIComponent(id)}/store`),
  savePluginStore: (id, data) => call("POST", `/api/plugins/${encodeURIComponent(id)}/store`, data),
  pluginFile: (plugin, path) => fetchFile(pluginFileUrl(plugin, path)).then((file) => file.text()),
  update: () => call("GET", "/api/update"),
  adapters: () => call("GET", "/api/adapters"),
  adapterRoute: (to) => call("GET", `/api/adapters/route?to=${encodeURIComponent(to)}`),
  serialPorts: () => call("GET", "/api/serial-ports"),
  mstpListen: (port, baud) => call("POST", "/api/mstp/listen", baud ? { port, baud } : { port }),
  mstpSearch: (port, baud, station, maxMaster, search) => call("POST", "/api/mstp/search", { port, baud, station, max_master: maxMaster, ...search }),
  mstpLeave: () => call("POST", "/api/mstp/leave"),
  mstpTrunk: () => call("GET", "/api/mstp/trunk"),
  sc: () => call("GET", "/api/sc"),
  scFile: (line, file) => call("POST", `/api/sc/file?line=${line}&name=${encodeURIComponent(file.name)}`, file, "application/octet-stream"),
  scPassword: (line, password) => call("POST", "/api/sc/password", { line, password }),
  scSearch: (hub, failoverHub, rememberKey, search) => call("POST", "/api/sc/search", { hub, failover_hub: failoverHub || null, remember_key: rememberKey, ...search }),
  scLeave: () => call("POST", "/api/sc/leave"),
  scForgetKey: () => call("POST", "/api/sc/forget-key"),
  startScan: (settings) => call("POST", "/api/scan", settings),
  stopScan: () => call("POST", "/api/scan/stop"),
  locate: (request) => call("POST", "/api/devices/locate", request),
  scan: () => call("GET", "/api/scan"),
  devices: (query) => call("GET", `/api/devices?${query}`),
  sitePoints: () => call("GET", "/api/site/points"),
  sites: () => call("GET", "/api/sites"),
  openSite: (name) => call("POST", "/api/sites/open", { name }),
  deleteSite: (name) => call("POST", "/api/sites/delete", { name }),
  renameSite: (name, title) => call("POST", "/api/sites/rename", { name, title }),
  groupSite: (name, pattern) => call("POST", "/api/sites/grouping", { name, pattern }),
  importSite: (site) => call("POST", "/api/site.json", site),
  readProperty: (device, request) => call("POST", `/api/devices/${device}/read-property`, request),
  deviceTiming: (device, timing) => call("POST", `/api/devices/${device}/timing`, timing),
  changeInstance: (device, instance) => call("POST", `/api/devices/${device}/instance`, { instance }),
  restart: (device, kind, password) => call("POST", `/api/devices/${device}/restart`, { kind, password }),
  communication: (device, enable, minutes, password, sendingOnly = false) => call("POST", `/api/devices/${device}/communication`, { enable, sending_only: sendingOnly, minutes, password }),
  acknowledge: (device, request) => call("POST", `/api/devices/${device}/alarms/acknowledge`, request),
  schedule: (device, type, instance) => call("GET", `${objectPath(device, type, instance)}/schedule`),
  writeDay: (device, type, instance, day, changes) => call("POST", `${objectPath(device, type, instance)}/schedule`, { day, changes }),
  calendar: (device, type, instance) => call("GET", `${objectPath(device, type, instance)}/calendar`),
  events: () => call("GET", "/api/events"),
  whoHas: (name) => call("POST", "/api/who-has", { name }),
  liveValues: (device, objects) => call("POST", `/api/devices/${device}/values`, { objects }),
  priorities: (device) => call("GET", `/api/devices/${device}/priorities`),
  structure: (device) => call("GET", `/api/devices/${device}/structure`),
  bbmdTables: (device) => call("GET", `/api/devices/${device}/bbmd`),
  writeProperty: (device, type, instance, property) => call("POST", `${objectPath(device, type, instance)}/property`, property),
  points: (device) => call("GET", `/api/devices/${device}/points`),
  lastPoints: (device) => call("GET", `/api/devices/${device}/points/last`),
  startRead: (device) => call("POST", `/api/devices/${device}/read`),
  stopRead: (device) => call("POST", `/api/devices/${device}/read/stop`),
  scanList: (device, request) => call("POST", `/api/devices/${device}/object-list`, request),
  listProgress: (device) => call("GET", `/api/devices/${device}/object-list`),
  stopList: (device) => call("POST", `/api/devices/${device}/object-list/stop`),
  readLists: (request) => call("POST", "/api/object-lists", request),
  listsProgress: () => call("GET", "/api/object-lists"),
  stopLists: () => call("POST", "/api/object-lists/stop"),
  alarms: (device) => call("GET", `/api/devices/${device}/alarms`),
  readProgress: (device) => call("GET", `/api/devices/${device}/read`),
  setClock: (device, clock) => call("POST", `/api/devices/${device}/clock`, clock),
  reference: (device) => call("GET", `/api/devices/${device}/reference`),
  saveReference: (device) => call("POST", `/api/devices/${device}/reference`),
  object: (device, type, instance) => call("GET", objectPath(device, type, instance)),
  trend: (device, type, instance) => call("GET", `${objectPath(device, type, instance)}/trend`),
  eventLog: (device, type, instance) => call("GET", `${objectPath(device, type, instance)}/events`),
  file: (device, type, instance) => fetchFile(`${objectPath(device, type, instance)}/file`),
  value: (device, type, instance, mode) => call("GET", `${objectPath(device, type, instance)}/value${mode === "read" ? "?mode=read" : ""}`),
  properties: (device, type, instance) => call("GET", `${objectPath(device, type, instance)}/properties`),
  // `proposal`: the id of the AI's proposal the person confirms with this (docs/concept-ai-write.md)
  write: (device, type, instance, value, priority, proposal) =>
    call("POST", `${objectPath(device, type, instance)}/write`, { value, priority, proposal }),
  release: (device, type, instance, priority, onlyMine = false, proposal) =>
    call("POST", `${objectPath(device, type, instance)}/release`, { priority, only_mine: onlyMine, proposal }),
  held: () => call("GET", "/api/held"),
  log: () => call("GET", "/api/log"),
  recording: (since) => call("GET", since === undefined ? "/api/recording" : `/api/recording?since=${since}`),
  capture: () => call("GET", "/api/capture"),
  messages: (after, limitMs) => send("GET", `/api/messages?after=${after}`, undefined, undefined, limitMs),
  traffic: (after) => call("GET", `/api/traffic?after=${after}`),
  aiAccess: () => call("GET", "/api/ai-access"),
  setAiAccess: (on) => call("POST", "/api/ai-access", { on }),
  setAiProposals: (on) => call("POST", "/api/ai-access/proposals", { on }),
  declineProposal: (id) => call("POST", `/api/ai-proposals/${id}/decline`),
  captureAction: (action) => call("POST", `/api/capture/${action}`),
  recordAdd: (device, type, instance) => call("POST", "/api/recording/points", { device, type, instance }),
  recordRemove: (device, type, instance) => call("POST", "/api/recording/points/remove", { device, type, instance }),
  recordClear: () => call("POST", "/api/recording/clear"),
  recordMode: (device, type, instance, mode) => call("POST", "/api/recording/mode", { device, type, instance, mode }),
  recordStart: (seconds) => call("POST", "/api/recording/start", { interval_s: seconds }),
  recordStop: () => call("POST", "/api/recording/stop"),
  recordEarlier: () => call("GET", "/api/recording/earlier"),
  recordEarlierDiscard: (id) => call("POST", `/api/recording/earlier/${id}/discard`),
};
