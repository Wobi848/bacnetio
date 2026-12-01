// AI access (docs/concept-ai.md): its card in the settings and its chip in the status bar.

import { deviceName } from "./format.js";
import { h } from "./html.js";
import { currentLocale, t } from "./i18n.js";

/** The command that adds bacnetio to Claude Code, and the one any AI program starts. */
const CLAUDE_CODE_COMMAND = "claude mcp add bacnetio -- bacnetio mcp";
const OTHER_COMMAND = "bacnetio mcp";
/** How many of the AI's latest calls the card lists. */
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

export function aiCardHtml(state) {
  const on = Boolean(state.ai?.on);
  const toggle = on
    ? `<button type="button" class="tonal" data-act="ai-switch" data-on="false">${t("ai.switchOff")}</button>`
    : `<button type="button" class="tonal" data-act="ai-switch" data-on="true">${t("ai.allow")}</button>`;
  return `<section class="card ai-access"><h2>${t("ai.title")}</h2>
    <p class="hint">${t("ai.lead")}</p>
    <p class="hint">${t("ai.provider")}</p>
    <p class="update-status">${t(on ? "ai.isOn" : "ai.isOff")}</p>
    <div class="acts">${toggle}</div>
    <h3>${t("ai.connect")}</h3>
    ${copyRow(t("ai.claudeCode"), CLAUDE_CODE_COMMAND)}${copyRow(t("ai.others"), OTHER_COMMAND)}${copyRow(t("ai.address"), mcpUrl())}
    <h3>${t("ai.did")}</h3>
    ${callsHtml(state)}</section>`;
}

/** In the status bar while AI access is on, and while the AI reads; a click leads to its card. */
export function aiChipHtml(state) {
  if (!state.ai?.on) return "";
  const reading = state.ai.reading;
  const text = !reading ? t("ai.chipOn")
    : reading.device === null || reading.device === undefined ? t("ai.chipReadingAny")
      : t("ai.chipReading", { device: deviceOf(state, reading.device) });
  return `<button type="button" class="chip accent" data-area-go="settings">${h(text)}</button>`;
}
