// AI access (docs/concept-ai.md): its rows in the settings and its chip in the status bar.

import { deviceName } from "./format.js";
import { h } from "./html.js";
import { currentLocale, t } from "./i18n.js";
import { foldButtonHtml, foldOpen, settingHtml } from "./settings-layout.js";

/** The command that adds bacnetio to Claude Code, and the one any AI program starts. */
const CLAUDE_CODE_COMMAND = "claude mcp add bacnetio -- bacnetio mcp";
const OTHER_COMMAND = "bacnetio mcp";
/** The fold of the settings page that holds them; closed until opened. */
const AI_CONNECT_FOLD = "ai-connect";
/** How many of the AI's latest calls the settings list. */
const CALLS_SHOWN = 20;

/** The address of the MCP endpoint of this bacnetio, as an AI program on this computer reaches it. */
export const mcpUrl = () => `http://127.0.0.1:${location.port}/mcp`;

function deviceOf(state, instance) {
  if (instance === null || instance === undefined) return "";
  const device = state.scan.devices?.find((candidate) => candidate.instance === instance);
  return device ? deviceName(device) : `#${instance}`;
}

function copyRow(label, text) {
  return `<div class="copy-row"><span class="hint">${label}</span>
    <div class="copy-line"><code class="mono">${h(text)}</code><button type="button" class="quiet" data-act="copy-text" data-text="${h(text)}">${t("ai.copy")}</button></div></div>`;
}

function callsHtml(state) {
  const calls = state.ai?.calls ?? [];
  if (!calls.length) return `<p class="hint ai-none">${t("ai.none")}</p>`;
  const rows = [...calls].reverse().slice(0, CALLS_SHOWN).map((call) => {
    const time = new Date(call.time * 1000).toLocaleTimeString(currentLocale());
    return `<dt>${h(time)}</dt><dd><span class="mono">${h(call.tool)}</span> ${h(deviceOf(state, call.device))}</dd>`;
  }).join("");
  return `<dl class="facts ai-calls">${rows}</dl>`;
}

/** Settings → AI access: the switch, the way to connect a program (folded) and what the AI did. */
export function aiRowsHtml(state) {
  const on = Boolean(state.ai?.on);
  const toggle = on
    ? `<button type="button" class="tonal" data-act="ai-switch" data-on="false">${t("ai.switchOff")}</button>`
    : `<button type="button" class="tonal" data-act="ai-switch" data-on="true">${t("ai.allow")}</button>`;
  const connect = foldButtonHtml(state, AI_CONNECT_FOLD, t("ai.connect"), false)
    + (foldOpen(state, AI_CONNECT_FOLD, false) ? `<div class="setting-more">${copyRow(t("ai.claudeCode"), CLAUDE_CODE_COMMAND)}${copyRow(t("ai.others"), OTHER_COMMAND)}${copyRow(t("ai.address"), mcpUrl())}</div>` : "");
  return settingHtml(state, {
    id: "ai", group: "ai", name: t("ai.title"), className: "ai-access",
    stateHtml: `<span class="update-status">${t(on ? "ai.isOn" : "ai.isOff")}</span>`, control: toggle,
    hint: t("ai.hint"), more: `${t("ai.lead")} ${t("ai.provider")}`,
  }) + settingHtml(state, { id: "ai-connect", group: "ai", name: "", stateHtml: connect, className: "ai-access" })
    + settingHtml(state, { id: "ai-did", group: "ai", name: t("ai.did"), stateHtml: callsHtml(state), className: "ai-access" });
}

/** In the status bar while AI access is on, and while the AI reads; a click leads to its rows. */
export function aiChipHtml(state) {
  if (!state.ai?.on) return "";
  const reading = state.ai.reading;
  const text = !reading ? t("ai.chipOn")
    : reading.device === null || reading.device === undefined ? t("ai.chipReadingAny")
      : t("ai.chipReading", { device: deviceOf(state, reading.device) });
  return `<button type="button" class="chip accent" data-area-go="settings">${h(text)}</button>`;
}
