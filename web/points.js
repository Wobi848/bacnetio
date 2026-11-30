// The data points of the open device: grouped by plant part, searchable, filtered by problem or
// change since the reference, with the chosen point's details beside the list.

import { deviceDetailHtml } from "./devices.js";
import { DEVICE_TYPE, chips, deviceMaker, deviceName, errorStrip, has, isFault, isHeldEntry, isOverridden, isRecorded, isWatched, noteStrip, pointKey, valueHtml, valueText } from "./format.js";
import { groupByObjectType, groupPoints, sitePattern, typeShort } from "./grouping.js";
import { h, marked } from "./html.js";
import { currentLocale, objectText, objectTypeName, t } from "./i18n.js";
import { excelLink } from "./excel.js";
import { listBorders } from "./panels.js";
import { detailHtml } from "./point-detail.js";
import { pluginMarksHtml } from "./plugins.js";
import { openSiteOf } from "./sites.js";
import { groupingMenuHtml, groupingPanelHtml } from "./grouping-panel.js";
import { compareHtml } from "./compare.js";
import { MOST_POINTS, changeManyHtml, chosenDetailHtml } from "./change-many.js";
import { matchesQuery, parseQuery } from "./point-query.js";
import { headToolHtml, readingText } from "./shell.js";
import { sortHead, sortRows } from "./sorting.js";
import { isViewNode, nodePoints, plantNodes } from "./structure.js";

/** Rows open when a device is opened: the first thing to see is values, few enough to stay quick. */
const OPEN_ROWS = 200;
/** After this the values on screen count as old. */
const OLD_AFTER_MS = 5 * 60 * 1000;
/** Rows of a flat list until all are asked for. */
const MOST_ROWS = 1000;
/** Notes about how the device was read that matter to the user; the rest is technical. */
const SHOWN_NOTES = ["no_read_property_multiple", "stopped_answering", "stopped_by_user"];

const POINT_COLUMNS = {
  name: ({ name, point }) => name || objectText(point),
  description: ({ point }) => point.description,
  id: ({ point }) => point.instance,
  type: ({ point }) => typeShort(point.type),
  value: ({ point }) => point.value,
  state: ({ point }) => point.status,
};

export function heldHere(state, point) {
  return state.held.some((entry) => isHeldEntry(entry, state.device?.instance, point));
}

function changesOf(state, point) {
  return (state.reference?.changes ?? []).filter((change) => change.object_type === point.type && change.instance === point.instance && !change.drift);
}

/** The points of the chosen plant node, or all of the device's. */
function nodeOrAll(state) {
  const points = (state.points ?? []).filter((point) => point.type !== DEVICE_TYPE);
  if (!isViewNode(state.node)) return points;
  const nodes = plantNodes(state.structure[state.device?.instance] ?? []);
  return nodePoints(nodes, state.node, points);
}

/** The points of the chosen node of the tree, whatever kind of node it is: what the counts count. */
function pointsOfNode(state) {
  const points = nodeOrAll(state);
  const node = state.node;
  if (!node || isViewNode(node)) return points;
  const group = groupPoints(points, sitePattern(openSiteOf(state))).find((found) => found.key === node);
  return group ? group.items.map((item) => item.point) : points;
}

/** The views of the list, each a question asked of a point. */
const VIEWS = {
  all: () => true,
  faults: (state, point) => isFault(point),
  overridden: (state, point) => isOverridden(point, heldHere(state, point)),
  alarm: (state, point) => has(point, "alarm"),
  outOfService: (state, point) => has(point, "out of service"),
  held: (state, point) => heldHere(state, point),
  changed: (state, point) => changesOf(state, point).length > 0,
};
/** Views shown only while some point is in them, so the toolbar stays short. */
const RARE_VIEWS = { alarm: "err", outOfService: "warn", held: "warn" };

/** The points the search, the chosen view and the chosen types let through. */
export function visiblePoints(state) {
  const query = parseQuery(state.filter);
  return nodeOrAll(state)
    .filter((point) => VIEWS[state.pointView](state, point))
    .filter((point) => !state.pointTypes.length || state.pointTypes.includes(point.type))
    .filter((point) => matchesQuery(point, query));
}

function viewButton(state, view, count, kind = "") {
  return `<button type="button" data-act="point-view" data-view="${view}" aria-pressed="${state.pointView === view}">${t(`view.${view}`)} <span class="n ${count ? kind : ""}">${count}</span></button>`;
}

/** Only the types the device has, each with its count, to tick several at once. */
function typesMenu(state, points) {
  const counts = new Map();
  for (const point of points) counts.set(point.type, (counts.get(point.type) ?? 0) + 1);
  const open = state.menu === "types";
  const chosen = state.pointTypes.length ? ` · ${state.pointTypes.map(typeShort).join(", ")}` : "";
  const items = [...counts].sort(([first], [second]) => first - second).map(([type, count]) =>
    `<label class="check"><input type="checkbox" data-act="point-type" data-type="${type}"${state.pointTypes.includes(type) ? " checked" : ""}><span class="mono sub">${typeShort(type)}</span><span>${h(objectTypeName(type))}</span><span class="n">${count}</span></label>`).join("");
  const menu = open ? `<div class="menu types" role="group" aria-label="${t("filter.types")}">${items}</div>` : "";
  return `<span class="menu-host"><button type="button" class="quiet${chosen ? " chosen" : ""}" data-act="types-menu" aria-expanded="${open}">${t("filter.types")}${h(chosen)} ▾</button>${menu}</span>`;
}

/** What narrows the list now, each removable on its own. */
function activeFilters(state) {
  const removable = (kind, label, value = "") =>
    `<button type="button" class="chip removable" data-act="filter-remove" data-kind="${kind}" data-value="${value}" title="${t("filter.remove")}">${h(label)} <span aria-hidden="true">×</span></button>`;
  const chips = [
    state.filter.trim() ? removable("search", `"${state.filter.trim()}"`) : "",
    state.pointView !== "all" ? removable("view", t(`view.${state.pointView}`)) : "",
    ...state.pointTypes.map((type) => removable("type", typeShort(type), type)),
  ].join("");
  if (!chips) return "";
  return `<div class="filters">${chips}<button type="button" class="quiet" data-act="filters-clear">${t("filter.clearAll")}</button></div>`;
}

/** While the boxes are on (a phone, without Ctrl and Shift): how many, and what to do with them. */
function pickBar(state) {
  if (!state.selecting) return "";
  const count = state.selected.length;
  return `<div class="filters pick-bar"><span class="chip">${t("many.selected", { n: count })}</span>
    <button type="button" class="quiet" data-act="pick-shown">${t("many.pickShown")}</button>
    <button type="button" class="quiet" data-act="pick-none"${count ? "" : " disabled"}>${t("many.pickNone")}</button>
    <button type="button" data-act="many-open"${count && count <= MOST_POINTS ? "" : " disabled"}>${t("many.open")}</button></div>`;
}

/** What is used now and then, so that the toolbar stays with what is used all the time. */
function moreMenu(state) {
  const device = state.device.instance;
  const menu = state.menu !== "more" ? "" : `<div class="menu end exports" role="menu">
    <button type="button" class="${state.liveList ? "tonal" : "quiet"}" data-act="live-list" aria-pressed="${state.liveList}" title="${t("live.hint")}">${t(state.liveList ? "live.on" : "live.off")}</button>
    <button type="button" class="quiet" data-act="device-details">${t("dev.details")}</button>
    <button type="button" class="${state.selecting ? "tonal" : "quiet"}" data-act="select-toggle" aria-pressed="${state.selecting}" title="${t("many.selectHint")}">${t("many.select")}</button>
    <hr>
    <a class="quiet" href="/api/devices/${device}/points.csv" download>CSV</a>
    <a class="quiet" href="/api/devices/${device}/points-priorities.csv" download title="${t("csv.prioritiesHint")}">${t("csv.priorities")}</a>
    ${excelLink(state, `/api/devices/${device}/points.xlsx`, "Excel", [deviceName(state.device)])}
    ${excelLink(state, `/api/devices/${device}/points-priorities.xlsx`, t("xlsx.priorities"), [deviceName(state.device)])}
    <a class="quiet" href="/api/devices/${device}/points.ede.csv" download title="${t("ede.hint")}">EDE</a>
    <a class="quiet" href="/api/devices/${device}/points.ede-states.csv" download title="${t("ede.statesHint")}">${t("ede.states")}</a>
    <button type="button" class="quiet" data-act="compare-start" title="${t("compare.openHint")}">${t("compare.open")}</button>
    <button type="button" class="quiet" data-act="print-open" title="${t("print.openHint")}">${t("print.open")}</button>
    <hr>
    ${groupingMenuHtml(state)}
    <button type="button" class="quiet" data-act="groups-all" data-open="true">${t("groups.open")}</button>
    <button type="button" class="quiet" data-act="groups-all" data-open="false">${t("groups.close")}</button>
    <hr>
    <button type="button" class="quiet" data-act="ref-save" title="${t("ref.hint")}">${t(state.reference?.time_ms ? "ref.saveNew" : "ref.save")}</button>
    <button type="button" class="quiet" data-act="read-winners" title="${t("winners.hint")}"${state.reading || state.readingWinners ? " disabled" : ""}>${t(state.readingWinners ? "winners.reading" : "winners.read")}</button></div>`;
  return `<span class="menu-host"><button type="button" class="quiet" data-act="more-menu" aria-expanded="${state.menu === "more"}">${t("more")}</button>${menu}</span>`;
}

/** When the values on screen were read, for the title bar: live values need no such word. */
function readAtFact(state) {
  const readAt = state.readAt[state.device.instance] ?? state.scan.remembered_ms;
  if (!readAt || state.liveList) return "";
  const time = new Date(readAt).toLocaleTimeString(currentLocale(), { hour: "2-digit", minute: "2-digit" });
  const age = Date.now() - readAt;
  if (age < OLD_AFTER_MS) return h(t("read.at", { time }));
  return `<span class="old">${h(t("read.ago", { time, n: Math.round(age / 60000) }))}</span>`;
}

/** The title bar's facts of the open device, in muted text: points, last reading, address, maker. */
function pointsFacts(state, points) {
  const device = state.device;
  const held = points.filter((point) => heldHere(state, point)).length;
  const count = points.length === 1 ? t("pts.leadOne") : held ? t("pts.leadHeld", { n: points.length, held }) : t("pts.lead", { n: points.length });
  return [h(count), readAtFact(state), `<span class="mono">${h(device.address)}</span>`, h(deviceMaker(device))].filter(Boolean).join(" · ");
}

/** What acts on the open device, in the title bar: read it again, and the less used functions. */
function pointsBar(state) {
  return `<span class="bar-acts"><button type="button" class="quiet" data-act="reload" title="F5"${state.reading ? " disabled" : ""}>${t("readAgain")}</button>${moreMenu(state)}</span>`;
}

/** The views the bar offers now: the three always, the rare ones while a point is in them, "changed" with a reference. */
function offeredViews(state, points) {
  const count = (view) => points.filter((point) => VIEWS[view](state, point)).length;
  const rare = Object.entries(RARE_VIEWS)
    .map(([view, kind]) => ({ view, kind, count: count(view) }))
    .filter(({ count, view }) => count || state.pointView === view);
  const changed = state.reference?.time_ms ? [{ view: "changed", kind: "warn", count: count("changed") }] : [];
  return [{ view: "all", kind: "", count: points.length }, { view: "faults", kind: "err", count: count("faults") }, { view: "overridden", kind: "warn", count: count("overridden") }, ...rare, ...changed];
}

/** The same views as a select field, for a phone where the buttons would fill rows. */
function viewSelect(state, views, title) {
  const options = views.map(({ view, count }) => `<option value="${view}"${state.pointView === view ? " selected" : ""}>${t(`view.${view}`)} (${count})</option>`).join("");
  return `<select id="view-select" class="view-select" aria-label="${t("view.label")}"${title}>${options}</select>`;
}

function toolbar(state, points, also) {
  const views = offeredViews(state, points);
  const referenceTitle = state.reference?.time_ms
    ? ` title="${h(t("ref.since", { when: new Date(state.reference.time_ms).toLocaleString(currentLocale()) }))}"`
    : "";
  return `<div class="toolbar">
    <button type="button" class="quiet phone-back" data-act="tree-site">← ${t("tab.devices")}</button>
    <input id="filter" type="search" title="${t("filter.hint")} (Ctrl+F)" placeholder="${t("filter")}" value="${h(state.filter)}" autocomplete="off">
    <span class="seg"${referenceTitle}>${views.map(({ view, count, kind }) => viewButton(state, view, count, kind)).join("")}</span>
    ${viewSelect(state, views, referenceTitle)}
    <div class="end">
      ${headToolHtml(also)}
      ${typesMenu(state, points)}
    </div>
    ${activeFilters(state)}${pickBar(state)}</div>`;
}

/** What the row says of the point beyond its state: that it is watched or recorded, in words. */
function marksOf(state, point) {
  const device = state.device.instance;
  const marks = [isWatched(state, device, point) ? t("row.watched") : "", isRecorded(state, device, point) ? t("row.recorded") : ""].filter(Boolean);
  return marks.length ? `<span class="mark">${marks.join(" · ")}</span>` : "";
}

function pointRow(state, item, inGroup, chosen) {
  const { point, name } = item;
  const active = chosen.has(pointKey(point)) ? " active" : "";
  const was = changesOf(state, point).map((change) => {
    if (change.kind === "added") return `<span class="chip warn">${t("ref.added")}</span>`;
    return `<span class="chip warn">${t("ref.was", { was: h(change.was) })}</span>`;
  }).join("");
  const wins = state.winners[pointKey(point)];
  const winner = wins ? `<span class="chip accent">${t("chip.priority", { n: wins })}</span>` : "";
  const { words } = parseQuery(state.filter);
  const notice = isFault(point) || isOverridden(point, heldHere(state, point)) || has(point, "out of service") ? " notice" : "";
  return `<div class="row points${active}${notice}" data-point="${pointKey(point)}" role="option" aria-selected="${Boolean(active)}" title="${h(point.name ?? "")}">
    <span class="name${inGroup ? " indent" : ""}">${pickBox(state, point)}${marked(name || objectText(point), words)}${pluginMarksHtml(state, state.device.instance, point.type, point.instance)}</span><span class="desc cut" title="${h(point.description ?? "")}">${marked(point.description ?? "", words)}</span>
    <span class="id mono sub">${point.instance}</span><span class="type mono sub">${typeShort(point.type)}</span>
    <span class="value mono">${valueHtml(point, point.state_texts)}</span><span class="chips">${winner}${chips(point, heldHere(state, point))}${was}${marksOf(state, point)}</span></div>`;
}

/** A row's box while choosing points to change at once. */
function pickBox(state, point) {
  if (!state.selecting) return "";
  const key = pointKey(point);
  return `<input type="checkbox" class="pick" data-act="pick-point" data-key="${key}" aria-label="${h(t("many.pick", { name: point.name ?? key }))}"${state.selected.includes(key) ? " checked" : ""}>`;
}

/** The group's name as the list shows it. */
const groupTitle = (group) => (group.type !== undefined ? objectTypeName(group.type) : group.kind ? t(group.title) : group.title);

function groupRow(state, group, open) {
  const faults = group.items.filter(({ point }) => isFault(point)).length;
  const overridden = group.items.filter(({ point }) => isOverridden(point, heldHere(state, point))).length;
  const outOfService = group.items.filter(({ point }) => has(point, "out of service")).length;
  const marks = [
    faults ? `<span class="chip err">${faults === 1 ? t("ov.oneFault") : t("ov.faults", { n: faults })}</span>` : "",
    overridden ? `<span class="chip warn">${t("ov.overridden", { n: overridden })}</span>` : "",
    outOfService ? `<span class="chip warn">${t("ov.outOfService", { n: outOfService })}</span>` : "",
  ].join("");
  const title = groupTitle(group);
  const keys = group.items.map(({ point }) => pointKey(point));
  const all = keys.every((key) => state.selected?.includes(key));
  const box = state.selecting ? `<input type="checkbox" class="pick" data-act="pick-group" data-group="${h(group.key)}" aria-label="${h(t("many.pick", { name: title }))}"${all ? " checked" : ""}>` : "";
  return `<div class="row group${open ? " open" : ""}" data-group="${h(group.key)}" role="button" aria-expanded="${open}">
    <span class="arrow">▶</span><span class="name">${box}${h(title)}</span><span class="count">${marks}${group.items.length}</span></div>`;
}

/** The groups of all the device's points, so that a filter does not rename the plant parts, each
 * holding only the points shown. */
function groupsOf(state, points, shown) {
  const passing = new Set(shown);
  const groups = state.groupBy === "type" ? groupByObjectType(points) : groupPoints(points, sitePattern(openSiteOf(state)));
  return groups
    .map((group) => ({ ...group, items: group.items.filter(({ point }) => passing.has(point)) }))
    .filter((group) => group.items.length);
}

/** A plant part chosen in the tree is one group; a plant view node is already filtered out of the
 * points shown. */
function chosenGroups(state, groups) {
  if (!state.node || isViewNode(state.node)) return groups;
  if (state.groupBy !== "type") return groups.filter((group) => group.key === state.node);
  // grouped by type, the plant part chosen in the tree narrows the points of each group
  const inNode = new Set(pointsOfNode(state));
  return groups.map((group) => ({ ...group, items: group.items.filter(({ point }) => inNode.has(point)) })).filter((group) => group.items.length);
}

/** The groups the list shows, with the points shown in them: for the print view. */
export const shownGroups = (state, points, shown) => chosenGroups(state, groupsOf(state, points, shown));

function listHtml(state, shown, points) {
  const empty = `<div class="empty"><p>${t(state.pointView === "changed" ? "ref.none" : "filter.none")}</p><p class="hint">${t("filter.hint")}</p></div>`;
  if (!shown.length) return empty;
  const narrowed = state.filter.trim() !== "" || state.pointView !== "all" || state.pointTypes.length > 0;
  const groups = groupsOf(state, points, shown);
  const chosen = chosenGroups(state, groups);
  if (!chosen.length) return empty;
  const picked = new Set(state.selected);
  const openAll = narrowed || chosen.length === 1;
  let openRows = OPEN_ROWS;
  const sort = state.pointSort;
  const head = `<div class="row points head" role="row">${sortHead(t("col.name"), "points", "name", sort)}${sortHead(t("description"), "points", "description", sort, "desc")}${sortHead(t("col.id"), "points", "id", sort, "id")}${sortHead(t("col.type"), "points", "type", sort)}${sortHead(t("col.value"), "points", "value", sort, "num")}${sortHead(t("col.state"), "points", "state", sort)}</div>`;
  // in a plant view the device's own order counts, so the rows follow the view, not the groups
  const shortNames = new Map(groups.flatMap((group) => group.items.map((item) => [item.point, item.name])));
  const items = isViewNode(state.node)
    ? shown.map((point) => ({ point, name: shortNames.get(point) ?? point.name ?? "" }))
    : chosen.flatMap((group) => group.items);
  // sorted or in one node of the tree, the list is one list: groups would only keep things apart
  if (sort || state.node) {
    const rows = sortRows(items, sort, POINT_COLUMNS);
    // redrawn with every live value: thousands of rows would make each click wait
    const shownRows = state.allRows ? rows : rows.slice(0, MOST_ROWS);
    const more = shownRows.length < rows.length ? `<div class="empty"><button type="button" class="quiet" data-act="all-rows">${t("list.all", { n: rows.length })}</button></div>` : "";
    return head + shownRows.map((item) => pointRow(state, item, false, picked)).join("") + more;
  }
  return head + chosen.map((group) => {
    const open = state.groupsOpen[group.key] ?? state.groupsDefault ?? (openAll || openRows > 0);
    if (open) openRows -= group.items.length;
    return groupRow(state, group, open) + (open ? group.items.map((item) => pointRow(state, item, true, picked)).join("") : "");
  }).join("");
}

function readingHtml(state) {
  if (state.error) return `<div class="strips">${errorStrip(state.error)}</div>`;
  return `<div class="empty"><p><span class="dot busy"></span> ${h(readingText(state.readProgress))}</p></div>`;
}

/** The device's own data, in the column only once asked for; with no point chosen there is no column. */
const deviceDataHtml = (state) => (state.deviceData ? deviceDetailHtml(state) : "");

export function viewPoints(state, also = null) {
  const device = state.device;
  // while the list is read there is nothing to choose yet: the device facts say where it is read from
  const lead = `${h(deviceMaker(device))} · <span class="mono">#${device.instance} · ${h(device.address)}</span>`;
  if (!state.points) return { title: deviceName(device), lead, phoneHead: true, html: `<section class="listwrap">${listBorders()}${readingHtml(state)}</section>${deviceDataHtml(state)}` };
  const points = state.points.filter((point) => point.type !== DEVICE_TYPE);
  const facts = { title: deviceName(device), lead: pointsFacts(state, points), phoneHead: true, bar: pointsBar(state) };
  const notes = state.pointNotes.filter((item) => SHOWN_NOTES.includes(item.code)).map((item) => noteStrip(item)).join("");
  const strips = notes || state.error ? `<div class="strips">${errorStrip(state.error)}${notes}</div>` : "";
  // with the boxes on, the bar above the list works the choice; the details would offer the same twice
  const detail = state.selected.length > 1 && !state.selecting ? chosenDetailHtml(state, points) : state.selectedPoint ? detailHtml(state) : deviceDataHtml(state);
  if (state.compare) return { ...facts, html: `${compareHtml(state)}${detail}` };
  if (state.changeMany) return { ...facts, html: `<section class="listwrap">${listBorders()}${changeManyHtml(state, points)}</section>${detail}` };
  const shown = visiblePoints(state);
  return {
    ...facts,
    html: `<section class="listwrap">${listBorders()}${toolbar(state, pointsOfNode(state), also)}${strips}${groupingPanelHtml(state, points)}<div id="points-list" class="rows${points.some((point) => point.description) ? "" : " no-desc"}" data-keep="points" tabindex="0" role="listbox" data-list="points">${listHtml(state, shown, points)}</div></section>
      ${detail}`,
  };
}

/**
 * The points as tab-separated lines for a spreadsheet: group, name, ID, type, value. `points` are
 * the rows to copy in the order wanted; group and name are the list's own.
 */
export function rowsText(state, points) {
  const shown = visiblePoints(state);
  const places = new Map();
  for (const group of groupsOf(state, state.points.filter((point) => point.type !== DEVICE_TYPE), shown)) {
    for (const item of group.items) places.set(item.point, { group: groupTitle(group), name: item.name });
  }
  return points.map((point) => {
    const place = places.get(point);
    return [place?.group ?? "", place?.name || point.name || objectText(point), point.instance, typeShort(point.type), valueText(point, point.state_texts)].join("\t");
  }).join("\n");
}

/** The groups as the list shows them, each with the points of it that are shown, for choosing a group. */
export function groupPointKeys(state, groupKey) {
  const points = state.points.filter((point) => point.type !== DEVICE_TYPE);
  const group = shownGroups(state, points, visiblePoints(state)).find((found) => found.key === groupKey);
  return group ? group.items.map(({ point }) => pointKey(point)) : [];
}
