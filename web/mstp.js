// MS/TP in the search settings (docs/concept-mstp.md): the connection type, the serial port and
// speed, and what listening to the trunk heard. Listening sends nothing.

import { h } from "./html.js";
import { currentLocale, t } from "./i18n.js";
import { releaseLabel } from "./log.js";
import { hintHtml } from "./search-folds.js";

/** The speeds MS/TP trunks run at, as the server takes them. */
export const MSTP_SPEEDS = [9600, 19200, 38400, 76800, 115200];

/** BACnet/IP, MS/TP or BACnet/SC, first in the search settings; only the ones this bacnetio has. */
export function linkChoiceHtml(state) {
  if (!state.mstpAvailable && !state.scAvailable) return "";
  const choice = (link, label) => `<button type="button" id="link-${link}" data-act="link" data-link="${link}" aria-pressed="${state.link === link}">${t(label)}</button>`;
  const choices = [choice("ip", "link.ip"), state.mstpAvailable ? choice("mstp", "link.mstp") : "", state.scAvailable ? choice("sc", "link.sc") : ""].join("");
  return `<dt><span id="link-label">${t("link.title")}</span></dt><dd><span class="seg" role="group" aria-labelledby="link-label">${choices}</span></dd>`;
}

/**
 * The port to choose once the list `before` became `now`: a USB adapter chosen stays, else one just
 * plugged in is meant; without either the chosen port, or the first (USB first).
 */
export function portToChoose(before, now, chosen) {
  const still = now.find((port) => port.name === chosen);
  if (still?.usb) return chosen;
  const pluggedIn = now.find((port) => port.usb && !before.some((old) => old.name === port.name));
  // the first list says nothing about what was plugged in
  if (before.length && pluggedIn) return pluggedIn.name;
  return (still ?? now[0])?.name ?? "";
}

function portField(mstp) {
  if (mstp.ports === null) return `<span class="hint">${t("mstp.portsLoading")}</span>`;
  if (!mstp.ports.length) {
    return `<span class="hint">${t("mstp.noPort")}</span> <button type="button" class="quiet" data-act="mstp-ports">${t("mstp.lookAgain")}</button>`;
  }
  const options = mstp.ports.map((port) => {
    const label = port.description ? `${port.name} · ${port.description}` : port.name;
    return `<option value="${h(port.name)}"${port.name === mstp.port ? " selected" : ""}>${h(label)}</option>`;
  }).join("");
  return `<select id="mstp-port">${options}</select>`;
}

function speedField(mstp) {
  const options = [`<option value=""${mstp.baud === "" ? " selected" : ""}>${t("mstp.findSpeed")}</option>`,
    ...MSTP_SPEEDS.map((baud) => `<option value="${baud}"${String(baud) === mstp.baud ? " selected" : ""}>${baud}</option>`)].join("");
  return `<select id="mstp-baud">${options}</select>`;
}

/** The fields of the search settings with MS/TP chosen; bacnetio's address once a speed was heard. */
export function mstpFieldsHtml(state) {
  const mstp = state.mstp;
  const field = (id, label, input) => `<dt><label for="${id}">${label}</label></dt><dd>${input}</dd>`;
  const station = canJoin(mstp)
    ? `${field("mstp-station", t("mstp.ownAddress"), `<input id="mstp-station" class="mono" inputmode="numeric" value="${h(mstp.station)}">`)}
    ${hintHtml(state, t("mstp.joinHint", { baud: mstp.heard.baud }))}
    ${field("mstp-max-master", "Max_Master", `<input id="mstp-max-master" class="mono" inputmode="numeric" value="${h(mstp.maxMaster)}">`)}
    ${hintHtml(state, t("mstp.maxMasterHint"))}`
    : "";
  return `${field("mstp-port", t("mstp.port"), portField(mstp))}
    ${field("mstp-baud", t("mstp.speed"), speedField(mstp))}
    ${hintHtml(state, t("mstp.listenHint"))}
    ${station}`;
}

/** Joining needs a speed heard on this port: listening comes first (docs/concept-mstp.md). */
export const canJoin = (mstp) => heardHere(mstp) && Boolean(mstp.heard.baud) && !mstp.listening;

/** What was heard counts only for the port it was heard on. */
const heardHere = (mstp) => Boolean(mstp.heard) && mstp.heardOn === mstp.port;

/** The buttons of the dialog with MS/TP: listen, and once a speed was heard, join as the next step. */
export function mstpActsHtml(state) {
  const mstp = state.mstp;
  const busy = !mstp.ports?.length || !mstp.port || mstp.listening;
  if (!canJoin(mstp)) return `<button type="button" data-act="mstp-listen"${busy ? " disabled" : ""}>${t("mstp.listen")}</button>`;
  return `<button type="button" class="quiet" data-act="mstp-listen"${busy ? " disabled" : ""}>${t("mstp.listenAgain")}</button>
    <button type="button" data-act="mstp-search">${t("mstp.join")}</button>`;
}

/** In the sidebar while bacnetio is on a trunk: where, and the way off it. */
export function trunkHtml(state) {
  const trunk = state.mstp.trunk;
  if (!trunk) return "";
  if (trunk.adapter_lost) return adapterGoneHtml(state, trunk);
  // what bacnetio holds stays in the plant after leaving, as after closing bacnetio
  const count = state.held.length;
  if (state.mstp.leaving && count) {
    return `<div class="side-trunk"><div class="strip" role="alert">${count === 1 ? t("mstp.leaveHeldOne") : t("mstp.leaveHeld", { n: count })}</div>
      <button type="button" class="to-plant" data-act="release-all">${releaseLabel(count)}</button>
      <button type="button" class="quiet" data-act="mstp-leave-anyway">${t("mstp.leaveAnyway")}</button></div>`;
  }
  return `<div class="side-trunk"><div class="side-detail"><span>${t("mstp.onTrunk", { station: trunk.station, baud: trunk.baud })}</span><div id="mstp-timing">${tokenTimingHtml(trunk.timing)}</div></div>
    <button type="button" class="quiet" data-act="mstp-leave">${t("mstp.leave")}</button></div>`;
}

/**
 * The adapter was pulled out (docs/concept-mstp.md, "The adapter is pulled out"): it says so in
 * place of the timing, and the one way back leads to listening: bacnetio joins no trunk by itself.
 */
function adapterGoneHtml(state, trunk) {
  const count = state.held.length;
  const held = count ? `<div class="strip" role="status">${count === 1 ? t("mstp.goneHeldOne") : t("mstp.goneHeld", { n: count })}</div>` : "";
  return `<div class="side-trunk"><div class="strip err" role="alert">${t("mstp.gone", { port: h(trunk.port) })}</div>${held}
    <button type="button" data-act="mstp-way-back">${t("mstp.wayBack")}</button></div>`;
}

/**
 * Whether bacnetio answers the token in time since it joined (docs/concept-mstp.md, "Answering the
 * token in time"): an answer dropped or sent late means the master asking may have left bacnetio
 * out of the ring.
 */
export const answersInTime = (timing) => timing.expired_requests === 0 && timing.late_replies === 0;

/** The counts that tell whether bacnetio keeps the ring's timing, under the trunk in the sidebar. */
export function tokenTimingHtml(timing) {
  if (!timing) return "";
  const inTime = answersInTime(timing);
  const number = (value) => value.toLocaleString(currentLocale());
  const facts = [
    ["mstp.tokensPassed", number(timing.token_rotations)],
    ["mstp.answersDropped", number(timing.expired_requests)],
    ["mstp.answersLate", number(timing.late_replies)],
    ["mstp.startsDeferred", number(timing.deferred_starts)],
    ["mstp.tokenRetries", number(timing.token_retries)],
    ["mstp.tokenRegenerations", number(timing.token_regenerations)],
    ["mstp.wakeDelay", `${number(timing.longest_wake_delay_ms)} ms`],
  ].map(([label, value]) => `<dt>${t(label)}</dt><dd class="mono">${value}</dd>`).join("");
  return `<span class="state mstp-timing-state"><span class="dot ${inTime ? "on" : "warn"}"></span>${t(inTime ? "mstp.inTime" : "mstp.late")}</span>
    <dl class="facts mstp-timing">${facts}</dl>`;
}

/** The addresses up to `highest` that nobody answered from, as ranges: `0, 2–4, 6–127`. */
export function freeAddresses(stations, highest) {
  const ranges = [];
  for (let address = 0; address <= highest; address += 1) {
    if (stations.includes(address)) continue;
    const last = ranges.at(-1);
    if (last && last[1] === address - 1) last[1] = address;
    else ranges.push([address, address]);
  }
  return ranges.map(([from, to]) => (from === to ? `${from}` : `${from}–${to}`)).join(", ");
}

/** What listening heard, in words: the speed, the stations, a free address; or why nothing came. */
export function heardHtml(state) {
  const { heard, error, listening } = state.mstp;
  if (listening) return `<div class="strip info mstp-heard" role="status">${t("mstp.listening")}</div>`;
  if (error) return `<div class="strip err mstp-heard" role="alert">${h(error)}</div>`;
  if (!heardHere(state.mstp)) return "";
  if (heard.baud === null) {
    const damaged = heard.trials.filter((trial) => trial.damaged > 0).map((trial) => trial.baud);
    const text = damaged.length ? t("mstp.onlyDamaged", { speeds: damaged.join(", ") }) : t("mstp.nothingHeard");
    return `<div class="strip mstp-heard" role="status">${text}</div>`;
  }
  const stations = heard.stations.length ? heard.stations.join(", ") : "–";
  const free = heard.proposed_station === null ? t("mstp.noFree") : t("mstp.free", { station: heard.proposed_station });
  return `<div class="strip info mstp-heard" role="status"><dl class="facts">
    <dt>${t("mstp.port")}</dt><dd class="mono">${h(state.mstp.heardOn)}</dd>
    <dt>${t("mstp.speed")}</dt><dd class="mono">${heard.baud}</dd>
    <dt>${t("mstp.stations")}</dt><dd class="mono">${stations}</dd>
    <dt>${t("mstp.freeAddresses")}</dt><dd class="mono">${freeAddresses(heard.stations, heard.proposed_max_master) || "–"}</dd>
    <dt>${t("mstp.ownAddress")}</dt><dd>${free}</dd>
  </dl></div>`;
}
