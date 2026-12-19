// Plugins: installing, switching and removing them, and the bridge that answers a plugin's
// questions (plugin API version 1, docs/plugins.md). A plugin can only ask; it never reaches the
// server itself, and nothing here writes to the plant.

import { api, pluginFileUrl } from "./api.js";
import { download } from "./download.js";
import { t } from "./i18n.js";
import { pluginOfWindow } from "./plugin-frames.js";
import { render, state, toast } from "./store.js";

/** bacnetio's colours and fonts, so a plugin looks like the rest. */
const STYLE_TOKENS = ["--bg", "--surface", "--sunken", "--line", "--line-strong", "--text", "--muted", "--accent", "--accent-ink", "--accent-soft", "--ok", "--ok-soft", "--warn", "--warn-soft", "--err", "--err-soft", "--mono"];
/** A plugin points at what it found; more than this is a list, not a mark. */
const MOST_MARKS = 20000;
const MOST_MARK_CHARS = 200;
/** A mark's own word on its badge: short, as the badge sits beside a name. */
const MOST_LABEL_CHARS = 16;
const MARK_STATES = ["ok", "bad"];
/** A priority's name sits under its number in a narrow cell. */
const MOST_PRIORITY_NAME_CHARS = 24;

/** The address of the plugin's icon file, for plugins that name one inside their package. */
export function withIcon(plugin) {
  if (!plugin.icon) return plugin;
  try {
    return { ...plugin, iconUrl: pluginFileUrl(plugin, plugin.icon) };
  } catch {
    // a manifest changed by hand after installing: the puzzle piece, and the other plugins stay
    return plugin;
  }
}

/** An icon that cannot be loaded as a picture is dropped: the puzzle piece shows instead. */
function probeIcon(plugin) {
  const picture = new Image();
  picture.onerror = () => {
    plugin.iconFailed = true;
    render();
  };
  picture.src = plugin.iconUrl;
}

export async function loadPlugins() {
  try {
    state.plugins = (await api.plugins()).map(withIcon);
    state.plugins.filter((plugin) => plugin.iconUrl).forEach(probeIcon);
  } catch (error) {
    // without a data folder (some tests) there are no plugins; anything else is said
    state.plugins = [];
    if (error.status !== 409) toast(error.message, true);
  }
}

/** A package or a single page, as chosen; the server checks it and says why it refuses. */
export async function installPlugin(file, replace = false) {
  try {
    const plugin = await api.installPlugin(file, replace);
    state.pluginReplacing = null;
    toast(t("plugins.installed", { name: plugin.name, version: plugin.version }));
  } catch (error) {
    if (error.status !== 409 || !error.answer?.plugin) {
      toast(error.message, true);
      return;
    }
    const { name, version } = error.answer.plugin;
    state.pluginReplacing = { file, name, version };
  }
  await loadPlugins();
  render();
  // a question about replacing it: the focus goes into its dialog
  if (state.pluginReplacing) document.querySelector(".modal-box button")?.focus();
}

export async function switchPlugin(id, on) {
  try {
    await api.switchPlugin(id, on);
  } catch (error) {
    toast(error.message, true);
  }
  // a plugin switched off takes its marks with it
  if (!on) forget(id);
  await loadPlugins();
  render();
}

export async function removePlugin(id) {
  try {
    await api.removePlugin(id);
  } catch (error) {
    toast(error.message, true);
  }
  forget(id);
  state.pluginRemoving = null;
  await loadPlugins();
  render();
}

function context(id) {
  const style = getComputedStyle(document.documentElement);
  const theme = document.documentElement.dataset.theme;
  const tokens = Object.fromEntries(STYLE_TOKENS.map((name) => [name, style.getPropertyValue(name).trim()]));
  return {
    plugin: id,
    version: state.version,
    language: document.documentElement.lang,
    dark: theme === "dark" || (theme !== "light" && matchMedia("(prefers-color-scheme: dark)").matches),
    tokens,
    device: state.device?.instance ?? null,
  };
}

const devices = () => (state.scan.devices ?? []).map(({ instance, name, address, network, mac, vendor, model }) => ({ instance, name, address, network, mac, vendor, model }));

/** Only what a mark needs, checked: a plugin's message is not trusted. */
function setMarks(id, marks) {
  if (!Array.isArray(marks)) throw new Error("marks must be a list");
  const number = (value) => Number.isInteger(value) && value >= 0;
  state.marks[id] = marks.slice(0, MOST_MARKS)
    .filter((mark) => number(mark?.device) && typeof mark.text === "string")
    .map((mark) => ({
      device: mark.device,
      ...(number(mark.type) && number(mark.instance) ? { type: mark.type, instance: mark.instance } : {}),
      text: mark.text.slice(0, MOST_MARK_CHARS),
      ...(typeof mark.label === "string" && mark.label.trim() ? { label: mark.label.trim().slice(0, MOST_LABEL_CHARS) } : {}),
      ...(MARK_STATES.includes(mark.state) ? { state: mark.state } : {}),
    }));
  render();
  return state.marks[id].length;
}

/** What a plugin put into bacnetio's lists goes with it. */
function forget(id) {
  delete state.marks[id];
  delete state.priorityNames[id];
}

/** Replaces the plugin's names for priorities 1 to 16; answers how many it took. */
function setPriorityNames(id, names) {
  if (!names || typeof names !== "object" || Array.isArray(names)) throw new Error("names must be an object of priority and name");
  const taken = Object.entries(names)
    .filter(([priority, name]) => /^([1-9]|1[0-6])$/.test(priority) && typeof name === "string" && name.trim())
    .map(([priority, name]) => [Number(priority), name.trim().slice(0, MOST_PRIORITY_NAME_CHARS)]);
  state.priorityNames[id] = Object.fromEntries(taken);
  render();
  return taken.length;
}

const number = (value, what) => {
  if (!Number.isInteger(value) || value < 0) throw new Error(`${what} must be a whole number`);
  return value;
};

/** What a plugin may ask: reading and its own things, never a write to the plant. */
const QUESTIONS = {
  context: (id) => context(id),
  devices: () => devices(),
  objects: (id, [device]) => api.points(number(device, "device")).then((reading) => reading.points),
  properties: (id, [device, type, instance]) => api.properties(number(device, "device"), number(type, "type"), number(instance, "instance")),
  load: (id) => api.pluginStore(id),
  save: (id, [data]) => api.savePluginStore(id, data),
  download: (id, [name, text]) => download(name, text),
  mark: (id, [marks]) => setMarks(id, marks),
  priorities: (id, [names]) => setPriorityNames(id, names),
  file: (id, [path]) => {
    const plugin = state.plugins.find((installed) => installed.id === id);
    if (!plugin) throw new Error(`plugin ${id} is not installed`);
    return api.pluginFile(plugin, path);
  },
};

/** A plugin opened by a reload starts at once; it gets answers once bacnetio has its own state back. */
let markReady;
const ready = new Promise((resolve) => { markReady = resolve; });
export const pluginsMayAsk = () => markReady();

async function answer(event) {
  const id = pluginOfWindow(event.source);
  if (!id) return;
  await ready;
  const { call, method, args } = event.data ?? {};
  const reply = (message) => event.source.postMessage({ call, ...message }, "*");
  const question = Object.hasOwn(QUESTIONS, method) ? QUESTIONS[method] : null;
  if (!question) {
    reply({ error: `unknown question ${String(method)}` });
    return;
  }
  try {
    reply({ result: await question(id, Array.isArray(args) ? args : []) });
  } catch (error) {
    reply({ error: error.message });
  }
}

export function installPluginBridge() {
  window.addEventListener("message", answer);
}
