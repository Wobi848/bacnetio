// The device list: the search in place with its progress, the devices found, and the details of
// the chosen one beside the list.

import { STOP_COMMANDS } from "./device-commands.js";
import { excelLink } from "./excel.js";
import { bbmdHtml } from "./bbmd.js";
import { deviceCount, deviceMaker, deviceName, errorStrip, isRouted, linkText, stationText } from "./format.js";
import { noteStripsHtml } from "./notes.js";
import { searchRouteStripHtml } from "./adapter-route.js";
import { h, tipAttributes } from "./html.js";
import { pluginMarksHtml } from "./plugins.js";
import { menuHtml } from "./menu-html.js";
import { currentLocale, errorText, eventStateText, objectText, t } from "./i18n.js";
import { listBorders } from "./panels.js";
import { headToolHtml, searchScope } from "./shell.js";
import { openSiteOf } from "./sites.js";
import { singleReadHtml } from "./single-read.js";
import { sortHead, sortRows } from "./sorting.js";
import { deviceTimingHtml } from "./waiting.js";
import { listGap, listGapChip, listRunMenuHtml, listRunRunning, listScanHtml } from "./list-scan.js";
import { noAnswerHtml } from "./no-answer.js";
import { chosenShown, exportedDevices, lastSearchDivides, lastSearchOf, onlyLastSearch, placesOf, shownDevices } from "./device-filter.js";
import { chipsHtml, countHtml, filtersButtonHtml, lastSearchSwitchHtml, nothingShownHtml } from "./device-filter-view.js";

const DEVICE_COLUMNS = {
  name: deviceName,
  id: (device) => device.instance,
  network: (device) => device.network,
  address: (device) => device.address,
  vendor: deviceMaker,
  objects: (device) => device.objects?.total ?? null,
};

/** Devices matching every word of the search, in name, vendor, model, ID and address. */
export function filterDevices(devices, filter) {
  const words = filter.toLowerCase().split(/\s+/).filter(Boolean);
  return devices.filter((device) => {
    const text = [device.name, device.vendor, device.model, device.instance, device.address, isRouted(device) ? stationText(device.mac) : ""].join(" ").toLowerCase();
    return words.every((word) => text.includes(word));
  });
}

function progress(scan) {
  if (scan.state !== "running") return "";
  const share = scan.phase === "sweep" && scan.total ? Math.round((scan.asked / scan.total) * 100) : scan.phase === "details" || scan.phase === "objects" ? 100 : 10;
  return `<span class="progress"><span class="dot busy"></span>${t("found", { n: scan.found ?? 0 })}<span class="track"><div style="width:${share}%"></div></span></span>`;
}

function locateMenu(state) {
  if (state.menu !== "locate") return "";
  return `<div class="menu dialog end" role="dialog" aria-label="${t("locate.label")}">
    <h3>${t("locate.label")}</h3><p class="hint">${t("locate.hint")}</p>
    <input id="locate-address" class="mono" placeholder="192.168.10.20" inputmode="decimal" value="${h(state.settings.locate)}">
    <p class="hint">${t("locate.routedHint")}</p>
    <label class="row"><span>${t("net")}</span><input id="locate-network" class="mono" inputmode="numeric" placeholder="2" value="${h(state.settings.locateNetwork)}"></label>
    <label class="row"><span>MAC</span><input id="locate-mac" class="mono" placeholder="12" value="${h(state.settings.locateMac)}"></label>
    <label class="row"><span>${t("dev.id")}</span><input id="locate-id" class="mono" inputmode="numeric" value="${h(state.settings.locateId)}"></label>
    <div class="row end"><button type="button" class="quiet" data-act="close-menu">${t("cancel")}</button><button type="button" data-act="locate">${t("locate.open")}</button></div></div>`;
}

function exportMenu(state, searching) {
  const only = exportedDevices(state);
  const hidden = shownDevices(state).length < (state.scan.devices ?? []).length;
  const csv = `/api/devices.csv${only ? `?devices=${only.join(",")}` : ""}`;
  const tick = hidden ? `<label class="check"><input type="checkbox" data-act="export-shown"${state.exportShown ? " checked" : ""}><span>${t("dfilter.exportShown", { n: shownDevices(state).length })}</span></label>` : "";
  const items = `${tick}<a class="quiet" href="${csv}" download>${t("export.devices")}</a>
    ${excelLink(state, "/api/devices.xlsx", t("xlsx.devicesExport"), [], "", only)}
    <button type="button" class="quiet" role="menuitem" data-act="site-excel" title="${t("xlsx.siteHint")}"${searching || state.reading ? " disabled" : ""}>${t("xlsx.site")}</button>
    <button type="button" class="quiet" role="menuitem" data-act="site-ede" title="${t("ede.siteHint")}"${searching || state.reading ? " disabled" : ""}>${t("ede.site")}</button>`;
  return menuHtml(state, "export", t("export"), items);
}

/** What acts on the device list as a whole, in the title bar beside *Search again*, which stays where it is. */
function devicesBar(state, devices) {
  const searching = state.scan.state === "running";
  // MS/TP and SC have no address to open a device by
  const locate = state.link === "mstp" || state.link === "sc" ? "" : `<span class="menu-host"><button type="button" class="quiet" data-act="locate-menu" aria-expanded="${state.menu === "locate"}">${t("locate.short")}</button>${locateMenu(state)}</span>`;
  // where the column does not stand beside the list (below 1200 px, list.css) the way to it and the next step are here, left of Search again
  const chosen = devices.some((device) => device.instance === state.selectedDevice)
    ? `<button type="button" class="quiet device-data-bar" data-act="device-details">${t("dev.details")}</button><button type="button" class="open-points-bar" data-act="open-device" data-id="${state.selectedDevice}">${t("dev.openPoints")}</button>` : "";
  const select = devices.length ? `<button type="button" class="quiet" data-act="select-toggle" aria-pressed="${state.selecting}" title="${t("many.selectDevicesHint")}">${t("many.select")}</button>` : "";
  const buttons = `${locate}${select}${devices.length ? listRunMenuHtml(state, devices, shownDevices(state)) : ""}${devices.length ? exportMenu(state, searching) : ""}${chosen}`;
  return buttons ? `<span class="bar-acts">${buttons}</span>` : "";
}

function toolbar(state, also) {
  const search = `<input id="device-filter" type="search" placeholder="${t("filter.devices")}" value="${h(state.deviceFilter)}" autocomplete="off">`;
  const filters = (state.scan.devices ?? []).length ? filtersButtonHtml(state) : "";
  return `<div class="toolbar">${search}${filters}${progress(state.scan)}${chipsHtml(state)}
    <div class="end">${headToolHtml(also)}</div></div>`;
}

/** The device's object count, how far the search has read its list, or that it is not read yet. */
function objectsCell(device, searching) {
  const objects = device.objects;
  if (!objects) return "";
  const gap = listGap(objects);
  if (gap) return listGapChip(gap, objects.error);
  if (objects.done) return String(objects.total);
  if (objects.total) return `${objects.read} / ${objects.total}`;
  // a search without object lists, or a device opened by its address, leaves the list to opening;
  // the device answered all the same, so this is no warning
  return searching ? "…" : `<span title="${t("dev.objectsOnOpenHint")}">${t("dev.objectsOnOpen")}</span>`;
}

/** Where the device is: its address, or for a device behind a router its station, with the network and the router in the tooltip. */
function addressCell(device) {
  if (!isRouted(device)) return `<span class="mono cut where">${h(device.address)}</span>`;
  const router = t("behindRouter", { address: h(linkText(device.address)) });
  // the Network column stands apart on a wide screen; a phone has no column and says the network here
  return `<span class="mono cut where" title="${t("net")} ${device.network} · ${router} · MAC ${h(device.mac)}"><span class="phone-network">${t("dev.network")} ${device.network} · </span>${h(stationText(device.mac))}</span>`;
}

/** The marks the last search put on the device: *new*, and under *All devices* *found*. */
function searchMarks(state, device, marks) {
  const chip = (word) => `<span class="chip" data-mark="${word}">${t(`dfilter.${word}`)}</span>`;
  return (marks.new.has(device.instance) ? chip("new") : "") + (marks.found?.has(device.instance) ? chip("found") : "");
}

/** A row's box while choosing devices without Ctrl and Shift (a phone). */
function pickBox(state, device) {
  if (!state.selecting) return "";
  return `<input type="checkbox" class="pick" data-act="pick-device" data-device="${device.instance}" aria-label="${h(t("many.pick", { name: deviceName(device) }))}"${state.chosenDevices.includes(device.instance) ? " checked" : ""}>`;
}

const listsBusy = (state) => state.scan.state === "running" || listRunRunning(state);

/** While the boxes are on: how many devices are chosen, and the step that reads their object lists. */
function pickBar(state) {
  if (!state.selecting) return "";
  const count = chosenShown(state).length;
  return `<div class="filters pick-bar"><span class="chip">${t("many.selected", { n: count })}</span>
    <button type="button" class="quiet" data-act="pick-shown">${t("many.pickShown")}</button>
    <button type="button" class="quiet" data-act="pick-none"${count ? "" : " disabled"}>${t("many.pickNone")}</button>
    <button type="button" data-act="lists-chosen"${count && !listsBusy(state) ? "" : " disabled"}>${t("lists.chosen", { n: count })}</button></div>`;
}

function rowHtml(state, device, marks, withNetwork) {
  const active = state.chosenDevices.includes(device.instance) ? " active" : "";
  const network = withNetwork ? `<span class="mono network">${isRouted(device) ? device.network : ""}</span>` : "";
  return `<div class="row devices${active}" data-device="${device.instance}" role="option" aria-selected="${Boolean(active)}">
    <span class="name">${pickBox(state, device)}${h(deviceName(device))}${searchMarks(state, device, marks)}${pluginMarksHtml(state, device.instance)}</span><span class="mono">#${device.instance}</span>
    ${network}${addressCell(device)}<span class="cut vendor">${h(deviceMaker(device) || t("unknownVendor"))}</span>
    <span class="mono objects"><span class="label">${t("col.objects")}: </span>${objectsCell(device, state.scan.state === "running")}</span></div>`;
}

function emptyHtml(state) {
  const scan = state.scan;
  if (scan.state === "idle") return `<div class="empty"><h2>${t("dev.idleTitle")}</h2><p>${t("start.lead")}</p><button type="button" data-act="find">${t("find")}</button></div>`;
  if (scan.state === "running") return `<div class="empty"><p>${t("phase.whoIs")} …</p></div>`;
  if (scan.state === "failed") return "";
  return `<div class="empty"><h2>${t("empty.title")}</h2><p>${t("empty.searched", { network: `<span class="mono">${h(searchScope(state))}</span>` })}</p>
    <div class="actions"><button type="button" class="quiet" data-act="network">${t("empty.otherSubnet")}</button><button type="button" class="quiet" data-act="focus-adapter">${t("empty.otherAdapter")}</button></div></div>`;
}

/** Restarting and stopping a device stops what it controls, so each says so and takes the unlock. */
const COMMANDS = [["warm", "cmd.warm"], ["cold", "cmd.cold"], ["silence", "cmd.silence"], ["stop", "cmd.stop"], ["resume", "cmd.resume"]];

function commandsHtml(state) {
  const asking = COMMANDS.find(([kind]) => state.asking === `cmd:${kind}`);
  const buttons = COMMANDS.map(([kind, label]) => `<button type="button" class="quiet" data-act="ask-command" data-command="${kind}">${t(label)}</button>`).join("");
  if (!asking) return `<div class="actions">${buttons}</div>`;
  const [kind, label] = asking;
  if (!state.writeUnlocked) {
    return `<div class="ask"><b>${t("unlock.title")}</b><span>${t(`cmd.${kind}Why`)}</span>
      <div class="actions"><button type="button" data-act="unlock-command">${t("unlock.allow")}</button><button type="button" class="quiet" data-act="cancel-write">${t("cancel")}</button></div></div>`;
  }
  const minutes = STOP_COMMANDS.includes(kind) ? `<label class="form-field">${t("cmd.minutes")}<input id="cmd-minutes" class="mono" inputmode="numeric" value="${h(state.commandMinutes)}"></label>` : "";
  return `<div class="ask"><b>${t(label)}?</b><span>${t(`cmd.${kind}Why`)}</span>${minutes}
    <label class="form-field">${t("cmd.password")}<input id="cmd-password" type="password" autocomplete="off" value="${h(state.commandPassword)}"></label>
    <div class="actions"><button type="button" class="to-plant" data-act="run-command" data-command="${kind}">${t(label)}</button><button type="button" class="quiet" data-act="cancel-write">${t("cancel")}</button></div></div>`;
}

/** How many active alarms the device details list before *Show all*. */
const ALARMS_SHOWN = 5;

function alarmsHtml(state) {
  const alarms = state.deviceAlarms;
  const asking = typeof state.asking === "string" && state.asking.startsWith("ack:") ? state.asking.split(":") : null;
  const ask = !asking ? "" : `<div class="ask"><b>${t(state.writeUnlocked ? "alarms.ack" : "unlock.title")}</b><span>${t("alarms.ackWhy")}</span>
    <div class="actions"><button type="button"${state.writeUnlocked ? ' class="to-plant"' : ""} data-act="unlock-ack" data-type="${asking[1]}" data-instance="${asking[2]}">${t(state.writeUnlocked ? "alarms.ack" : "unlock.allow")}</button><button type="button" class="quiet" data-act="cancel-write">${t("cancel")}</button></div></div>`;
  let body;
  if (alarms === null) body = `<p class="hint">${t("alarms.reading")}</p>`;
  else if (alarms.error) body = `<p class="hint">${h(errorText(alarms.error))}</p>`;
  else if (!alarms.length) body = `<p class="hint">${t("alarms.none")}</p>`;
  else {
    // a plant in trouble lists dozens: the first few, the rest on request
    const shown = state.alarmsAll ? alarms : alarms.slice(0, ALARMS_SHOWN);
    const open = alarms.filter((alarm) => alarm.unacknowledged).length;
    const summary = open ? `<p class="hint">${t("alarms.summary", { open, n: alarms.length })}</p>` : "";
    const toggle = alarms.length > ALARMS_SHOWN
      ? `<button type="button" class="quiet" data-act="alarms-all">${state.alarmsAll ? t("alarms.fewer") : t("alarms.more", { n: alarms.length })}</button>` : "";
    body = `${summary}<div class="alarms">${shown.map((alarm) => alarmHtml(state, alarm)).join("")}</div>${toggle}`;
  }
  const count = Array.isArray(alarms) && alarms.length ? ` <span class="n">${alarms.length}</span>` : "";
  return `<h3>${t("alarms.title")}${count}</h3>${body}${ask}`;
}

/** The name the device's points gave it, where they have been read; else type and number. */
function alarmName(state, alarm) {
  const points = state.sitePoints[state.selectedDevice]?.points ?? (state.device?.instance === state.selectedDevice ? state.points : null) ?? [];
  const point = points.find((item) => item.type === alarm.type && item.instance === alarm.instance);
  return alarm.name || point?.name || objectText(alarm);
}

function alarmHtml(state, alarm) {
  // where it can be acknowledged, the button says enough that it is not yet
  const ack = alarm.unacknowledged && alarm.can_acknowledge
    ? `<button type="button" class="quiet" data-act="alarm-ack" data-type="${alarm.type}" data-instance="${alarm.instance}">${t("alarms.ack")}</button>` : "";
  return `<div class="alarm"><span class="cut" title="${h(objectText(alarm))}">${h(alarmName(state, alarm))}</span>
    <span class="chips"><span class="chip ${alarm.state === "fault" ? "err" : "warn"}">${h(eventStateText(alarm.state))}</span>${ack || (alarm.unacknowledged ? `<span class="chip">${t("alarms.unacked")}</span>` : "")}</span></div>`;
}

/** Every request of the device's last reading, with its time and outcome: where time goes. */
export function requestsHtml(requests) {
  if (!requests.length) return `<p class="hint">${t("req.empty")}</p>`;
  const rows = requests.map((request) => `<dt class="mono">${(request.at_ms / 1000).toFixed(1)} s</dt>
    <dd>${h(request.what)} · <span class="mono">${request.took_ms} ms</span>${request.failed ? ` <span class="chip err" ${tipAttributes([errorText(request.failed), request.code].filter(Boolean).join(" · "))}>${t("req.failed")}</span>` : ""}</dd>`).join("");
  return `<h3>${t("req.title")}</h3><dl class="facts requests">${rows}</dl>`;
}

/** Setting the clock changes what the device's schedules do, so it takes the unlock and a second word. */
function clockHtml(state) {
  if (state.asking !== "clock") return `<button type="button" class="quiet" data-act="ask-clock">${t("clock.set")}</button>`;
  if (state.writeUnlocked) {
    return `<div class="ask"><b>${t("clock.confirm")}</b><span>${t("clock.why")}</span>
    <div class="actions"><button type="button" class="to-plant" data-act="set-clock">${t("clock.set")}</button><button type="button" class="quiet" data-act="cancel-write">${t("cancel")}</button></div></div>`;
  }
  return `<div class="ask"><b>${t("unlock.title")}</b><span>${t("clock.why")}</span>
    <div class="actions"><button type="button" data-act="unlock-clock">${t("unlock.allow")}</button><button type="button" class="quiet" data-act="cancel-write">${t("cancel")}</button></div></div>`;
}

/** A new name for the device: only a text, but other systems may look for it, so it takes the unlock. */
function nameHtml(state, device) {
  if (state.asking !== "name") return `<button type="button" class="quiet" data-act="ask-name">${t("name.change")}</button>`;
  if (!state.writeUnlocked) {
    return `<div class="ask"><b>${t("unlock.title")}</b><span>${t("name.why")}</span>
      <div class="actions"><button type="button" data-act="unlock-name">${t("unlock.allow")}</button><button type="button" class="quiet" data-act="cancel-write">${t("cancel")}</button></div></div>`;
  }
  return `<div class="ask"><b>${t("name.title", { n: device.instance })}</b><span>${t("name.why")}</span>
    <label class="form-field">${t("name.new")}<input id="new-name" value="${h(state.newName)}"></label>
    <div class="actions"><button type="button" class="to-plant" data-act="change-name">${t("name.change")}</button><button type="button" class="quiet" data-act="cancel-write">${t("cancel")}</button></div></div>`;
}

/** A new device ID takes the unlock and a clear word about what follows. */
function instanceHtml(state, device) {
  if (state.asking !== "instance") return `<button type="button" class="quiet" data-act="ask-instance">${t("instance.change")}</button>`;
  if (!state.writeUnlocked) {
    return `<div class="ask"><b>${t("unlock.title")}</b><span>${t("instance.why")}</span>
      <div class="actions"><button type="button" data-act="unlock-instance">${t("unlock.allow")}</button><button type="button" class="quiet" data-act="cancel-write">${t("cancel")}</button></div></div>`;
  }
  return `<div class="ask"><b>${t("instance.title", { n: device.instance })}</b><span>${t("instance.why")}</span>
    <label class="form-field">${t("instance.new")}<input id="new-instance" class="mono" inputmode="numeric" value="${h(state.newInstance)}"></label>
    <div class="actions"><button type="button" class="to-plant" data-act="change-instance">${t("instance.change")}</button><button type="button" class="quiet" data-act="cancel-write">${t("cancel")}</button></div></div>`;
}

/** The devices as tab-separated lines for a spreadsheet: name, ID, address, vendor, objects, network. */
export function deviceRowsText(devices) {
  return devices.map((device) => [deviceName(device), device.instance, device.address, deviceMaker(device), device.objects?.total ?? "", device.network ?? ""].join("\t")).join("\n");
}

/** While several devices are chosen: how many, and the one step that acts on all of them. */
function chosenDevicesHtml(state) {
  if (state.chosenDevices.length < 2) return "";
  return `<div class="dhead"><b>${t("dev.chosenMany", { n: state.chosenDevices.length })}</b></div>
    <div class="actions"><button type="button" class="quiet" data-act="lists-chosen"${listsBusy(state) ? " disabled" : ""}>${t("lists.chosen", { n: chosenShown(state).length })}</button></div>`;
}

export function deviceDetailHtml(state) {
  const device = state.scan.devices?.find((found) => found.instance === state.selectedDevice);
  if (!device) return "";
  const facts = (state.deviceFacts ?? []).map(([label, value]) => `<dt>${h(label)}</dt><dd>${h(value)}</dd>`).join("");
  const reached = isRouted(device)
    ? `<dt>${t("dev.router")}</dt><dd class="mono">${h(linkText(device.address))}</dd><dt>${t("dev.network")}</dt><dd class="mono">${device.network}</dd><dt>${t("dev.station")}</dt><dd class="mono" title="MAC ${h(device.mac)}">${h(stationText(device.mac))}</dd>`
    : `<dt>${t("dev.address")}</dt><dd class="mono">${h(device.address)}</dd>`;
  // rarely needed and changing the plant: open when asked for, or while one of them is under way
  const commandsOpen = state.commandsOpen || (typeof state.asking === "string" && !state.asking.startsWith("ack:") && state.asking !== "properties");
  return `<aside class="detail${state.detailOpen ? " open" : ""}" data-keep="device-detail">
    <button type="button" class="quiet back" data-act="close-detail">← ${t("back")}</button>
    ${state.device ? `<button type="button" class="quiet close-data" data-act="close-device-data">${t("close")}</button>` : ""}
    ${chosenDevicesHtml(state)}
    <div class="dhead"><b>${h(deviceName(device))}</b><span class="sub">${h(deviceMaker(device))}</span></div>
    ${state.device ? "" : `<button type="button" class="open-points" data-act="open-device" data-id="${device.instance}">${t("dev.openPoints")}</button>`}
        <dl class="facts"><dt>${t("dev.id")}</dt><dd class="mono">${device.instance}</dd>${reached}${facts}</dl>
    ${state.deviceFacts === null ? `<p class="hint">${t("properties.reading")}</p>` : ""}
    ${alarmsHtml(state)}
    ${listScanHtml(state, device)}
    ${noAnswerHtml(device)}
    ${deviceTimingHtml(state, openSiteOf(state)?.timings?.[device.instance])}
    <div class="actions"><button type="button" class="quiet" data-act="one-open">${t("one.open")}</button><button type="button" class="quiet" data-act="requests">${t(state.requestLog ? "req.hide" : "req.show")}</button></div>
    ${singleReadHtml(state)}
    <button type="button" class="section-toggle" data-act="toggle-commands" aria-expanded="${commandsOpen}">${t("cmd.title")} <span aria-hidden="true">${commandsOpen ? "▾" : "▸"}</span></button>
    ${commandsOpen ? `<div class="actions">${clockHtml(state)}${nameHtml(state, device)}${instanceHtml(state, device)}</div>${commandsHtml(state)}` : ""}
    ${bbmdHtml(state)}
    ${state.requestLog ? requestsHtml(state.requests) : ""}
  </aside>`;
}

/** Says that the devices listed are not the plant's answer of now: remembered, or not connected. */
function memoryStripHtml(scan) {
  const offline = scan.connected === false;
  let text = "";
  if (scan.remembered_ms) {
    const when = h(new Date(scan.remembered_ms).toLocaleString(currentLocale()));
    text = t(offline ? "site.rememberedOffline" : "site.remembered", { when });
  } else if (offline && scan.state === "done" && scan.devices?.length) {
    text = t("site.notConnected");
  }
  return text && `<div class="strip info">${text}</div>`;
}

export function viewDevices(state, also = null) {
  const scan = state.scan;
  const all = scan.devices ?? [];
  const devices = shownDevices(state);
  const failed = scan.state === "failed" ? errorStrip(errorText(scan.error)) : "";
  const refused = state.searchRefused ? errorStrip(t("search.refused", { reason: errorText(state.searchRefused) })) : "";
  const notes = searchRouteStripHtml(state) + noteStripsHtml(state, scan);
  const remembered = memoryStripHtml(scan);
  const strips = refused || failed || notes || remembered ? `<div class="strips">${remembered}${refused}${failed}${notes}</div>` : "";
  const sort = state.deviceSort;
  const withNetwork = placesOf(all).networks.length > 0;
  const heads = [sortHead(t("col.device"), "devices", "name", sort), sortHead(t("col.id"), "devices", "id", sort),
    ...(withNetwork ? [sortHead(t("col.network"), "devices", "network", sort)] : []),
    sortHead(t("col.address"), "devices", "address", sort), sortHead(t("col.vendor"), "devices", "vendor", sort), sortHead(t("col.objects"), "devices", "objects", sort, "objects")];
  const head = `<div class="row devices head" role="row">${heads.join("")}</div>`;
  const last = lastSearchOf(scan);
  const marks = { new: new Set(last?.new ?? []), found: lastSearchDivides(scan) && !onlyLastSearch(state) ? new Set(last.found) : null };
  const rows = devices.length ? head + sortRows(devices, sort, DEVICE_COLUMNS).map((device) => rowHtml(state, device, marks, withNetwork)).join("") : all.length ? nothingShownHtml(state) : emptyHtml(state);
  const lead = scan.state === "done" ? t("dev.leadDone", { count: deviceCount(all.length), scope: h(searchScope(state)) }) : t("dev.lead");
  return {
    title: t("tab.devices"),
    lead,
    bar: devicesBar(state, all),
    html: `<section class="listwrap">${listBorders()}${toolbar(state, also)}${lastSearchSwitchHtml(state)}${pickBar(state)}${countHtml(state, devices.length)}${strips}<div id="devices-list" class="rows${withNetwork ? "" : " no-network"}" data-keep="devices" tabindex="0" role="listbox" data-list="devices">${rows}</div></section>
      ${deviceDetailHtml(state)}`,
  };
}
