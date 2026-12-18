// AI access (docs/concept-ai.md): its rows in the settings and its chips in the status bar, with
// the writes the AI proposes for the person to confirm (docs/concept-ai-write.md).

import { callResultText } from "./activity.js";
import { deviceName } from "./format.js";
import { h } from "./html.js";
import { currentLocale, t } from "./i18n.js";
import { foldButtonHtml, foldOpen, settingHtml } from "./settings-layout.js";

/** The fold of the settings page that holds them; closed until opened. */
const AI_CONNECT_FOLD = "ai-connect";
/** How many of the AI's latest calls the settings list; the activity has them all. */
const CALLS_SHOWN = 5;

/** The address of the MCP endpoint of this bacnetio, as an AI program on this computer reaches it. */
export const mcpUrl = () => `http://127.0.0.1:${location.port}/mcp`;

/** A Windows path (drive or share). */
const WINDOWS_PATH = /^([A-Za-z]:[\\/]|\\\\)/;

/**
 * A word of a command line, quoted so that the shell hands it over unchanged: single quotes for a
 * POSIX shell (inside double quotes it would still expand $, a backtick and !); for a Windows path
 * double quotes, which cmd and PowerShell both take, except with a $ or a backtick, which PowerShell
 * still expands there: such a path goes in single quotes, with ' doubled, as PowerShell takes it literally.
 */
function shellWord(word) {
  if (/^[\w./:-]+$/.test(word)) return word;
  if (WINDOWS_PATH.test(word)) return /[$`]/.test(word) ? `'${word.replaceAll("'", "''")}'` : `"${word}"`;
  return `'${word.replaceAll("'", `'\\''`)}'`;
}

/** The command an AI program starts to reach this bacnetio: its own program, port and data folder. */
export function bridgeCommand(connect, port) {
  const words = [connect?.program ?? "bacnetio", "mcp", "--web-port", String(port)];
  if (connect?.data_dir) words.push("--data-dir", connect.data_dir);
  return words.map(shellWord).join(" ");
}

function deviceOf(state, instance) {
  if (instance === null || instance === undefined) return "";
  const device = state.scan.devices?.find((candidate) => candidate.instance === instance);
  return device ? deviceName(device) : `#${instance}`;
}

function copyRow(label, text) {
  return `<div class="copy-row"><span class="hint">${label}</span>
    <div class="copy-line"><code class="mono">${h(text)}</code><button type="button" class="quiet" data-act="copy-text" data-text="${h(text)}">${t("ai.copy")}</button></div></div>`;
}

/** What the AI did, short: its latest calls, one line each, and the way to all of them in the activity. */
export function aiCallsHtml(state) {
  const calls = state.ai?.calls ?? [];
  if (!calls.length) return `<p class="hint ai-none">${t("ai.none")}</p>`;
  const rows = [...calls].reverse().slice(0, CALLS_SHOWN).map((call) => {
    const time = new Date(call.time * 1000).toLocaleTimeString(currentLocale());
    // a server before 0.8 words no result
    const result = call.result === undefined ? "" : ` · <span${call.problem ? ' class="err"' : ""}>${h(callResultText(call))}</span>`;
    return `<dt>${h(time)}</dt><dd><span class="mono">${h(call.tool)}</span> ${h(deviceOf(state, call.device))}${result}</dd>`;
  }).join("");
  return `<p class="hint">${t("ai.didLead")}</p><dl class="facts ai-calls">${rows}</dl>
    <button type="button" class="quiet" data-act="ai-show-activity">${t("ai.showAll")}</button>`;
}

/** The second switch: the AI may propose writes, which only the person carries out here. */
function proposeRowHtml(state) {
  const on = Boolean(state.ai?.may_propose);
  const toggle = `<button type="button" class="quiet" data-act="ai-propose-switch" data-on="${!on}">${t(on ? "ai.proposeOff" : "ai.proposeAllow")}</button>`;
  return settingHtml(state, {
    id: "ai-propose", group: "ai", name: t("ai.proposeTitle"), className: "ai-access ai-propose",
    stateHtml: `<span class="update-status">${t(on ? "ai.proposeIsOn" : "ai.proposeIsOff")}</span>`, control: toggle,
    hint: t("ai.proposeHint"),
  });
}

/** Settings → AI access: the switches, the way to connect a program (folded) and what the AI did. */
export function aiRowsHtml(state) {
  const on = Boolean(state.ai?.on);
  const toggle = on
    ? `<button type="button" class="quiet" data-act="ai-switch" data-on="false">${t("ai.switchOff")}</button>`
    : `<button type="button" class="quiet" data-act="ai-switch" data-on="true">${t("ai.allow")}</button>`;
  const command = bridgeCommand(state.ai?.connect, location.port);
  const connect = foldButtonHtml(state, AI_CONNECT_FOLD, t("ai.connect"), false)
    + (foldOpen(state, AI_CONNECT_FOLD, false) ? `<div class="setting-more">${copyRow(t("ai.claudeCode"), `claude mcp add bacnetio -- ${command}`)}${copyRow(t("ai.others"), command)}${copyRow(t("ai.address"), mcpUrl())}</div>` : "");
  return settingHtml(state, {
    id: "ai", group: "ai", name: t("ai.title"), className: "ai-access",
    stateHtml: `<span class="update-status">${t(on ? "ai.isOn" : "ai.isOff")}</span>`, control: toggle,
    hint: t("ai.hint"), more: `${t("ai.lead")} ${t("ai.provider")}`,
  }) + proposeRowHtml(state) + settingHtml(state, { id: "ai-connect", group: "ai", name: "", stateHtml: connect, className: "ai-access" })
    + settingHtml(state, { id: "ai-did", group: "ai", name: t("ai.did"), stateHtml: aiCallsHtml(state), className: "ai-access" });
}

/**
 * The calls of the AI that ended and are not among the `known` ids; with none known yet (null), all
 * that ended.
 */
export const newlyEnded = (known, calls) => calls.filter((call) => call.result !== undefined && call.result !== "running" && !known?.has(call.id));

/** In the status bar while AI access is on, and while the AI reads; a click leads to its rows. */
export function aiChipHtml(state) {
  if (!state.ai?.on) return "";
  const reading = state.ai.reading;
  const text = !reading ? t("ai.chipOn")
    : reading.device === null || reading.device === undefined ? t("ai.chipReadingAny")
      : t("ai.chipReading", { device: deviceOf(state, reading.device) });
  return `<button type="button" class="chip accent" data-area-go="settings">${h(text)}</button>`;
}

/** The proposals of the AI that wait for the person; none while AI access is off. */
export const waitingProposals = (state) => (state.ai?.on ? state.ai.proposals ?? [] : []);

/** In the warning colour while the AI proposes writes; a click opens the oldest in the write dialog. */
export function aiProposalChipHtml(state) {
  const waiting = waitingProposals(state);
  if (!waiting.length) return "";
  const text = waiting.length === 1 ? t("ai.proposesOne") : t("ai.proposesMany", { n: waiting.length });
  return `<button type="button" class="chip warn" data-act="ai-proposal-open" data-id="${waiting[0].id}">${h(text)}</button>`;
}

/** The waiting proposal the write dialog of the open point shows, when it is about this point. */
export function shownProposal(state) {
  const object = state.object;
  if (!object || !state.device || state.proposal === null) return null;
  return waitingProposals(state).find((proposal) => proposal.id === state.proposal && proposal.device === state.device.instance
    && proposal.type === object.type && proposal.instance === object.instance) ?? null;
}
