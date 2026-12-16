// The devices in the navigation pane: devices (behind their router), and for a device its plant
// parts. Faults and overrides show on a closed device too.

import { DEVICE_TYPE, deviceName, isFault, isHeldEntry, isOverridden } from "./format.js";
import { groupPoints, sitePattern, typeShort } from "./grouping.js";
import { h } from "./html.js";
import { listGap, listGapChip } from "./list-scan.js";
import { pluginMarksHtml } from "./plugins.js";
import { errorText, objectTypeName, t } from "./i18n.js";
import { openSiteOf } from "./sites.js";
import { OUTSIDE, nodePoints, outsidePoints, plantNodes } from "./structure.js";

/** What is known about a device's points: the open device's, or what was read before. */
function knownPoints(state, device) {
  if (state.device?.instance === device.instance && state.points) return state.points;
  return state.sitePoints[device.instance]?.points ?? null;
}

/** The views the device carries itself, read when it was opened; none for every other device. */
function knownViews(state, device) {
  if (state.device?.instance !== device.instance) return null;
  const views = state.structure[device.instance];
  return views?.length ? views : null;
}

function marksHtml(state, device, points) {
  // a device that answered the search is not offline because its list did not come complete
  const gap = listGap(device.objects);
  if (gap) return listGapChip(gap, device.objects.error);
  const objects = (points ?? []).filter((point) => point.type !== DEVICE_TYPE);
  const faults = objects.filter(isFault).length;
  const overridden = objects.filter((point) => isOverridden(point, state.held.some((entry) => isHeldEntry(entry, device.instance, point)))).length;
  return `${faults ? `<span class="chip err" title="${t("ov.faults", { n: faults })}">${faults}</span>` : ""}${overridden ? `<span class="chip warn" title="${t("ov.overridden", { n: overridden })}">${overridden}</span>` : ""}`;
}

/** A row's id keeps the focus on it over a redraw. */
const rowId = (...parts) => h(["tree", ...parts].join(":"));

/** What makes a row a part of the tree; which one takes Tab is set once all rows stand. */
const rowAttributes = (id, depth, active) => `id="${id}" role="treeitem" tabindex="-1" aria-level="${depth}" aria-selected="${active}"`;

/** A row below a device; `depth` is its level in the tree, `indent` how far it is set in. */
const nodeHtml = ({ indent, depth = indent, active = false, id, device, attributes, label, end = "" }) =>
  `<div class="node level-${indent}${active ? " active" : ""}" ${rowAttributes(id, depth, active)} data-fallback="${rowId(device)}" ${attributes}><span class="label">${label}</span><span class="end">${end}</span></div>`;

const headingHtml = (label, end = "", title = "") =>
  `<div class="node level-2 heading" role="presentation"${title ? ` title="${h(title)}"` : ""}><span class="label">${label}</span><span class="end">${end}</span></div>`;

/** Why a device shows no plant parts: a sentence that wraps, not a heading that is cut off. */
const plantNoteHtml = (text) => `<p class="node level-2 tree-note" role="presentation">${h(text)}</p>`;

/** One plant part or view: its marks, what it holds, and what sits on another device. */
function partHtml(state, device, key, level, title, items, extra = "") {
  const isOpen = state.device?.instance === device.instance;
  const choose = `data-act="tree-node" data-device="${device.instance}" data-node="${h(key)}"`;
  const end = `${extra}${marksHtml(state, device, items)}<span class="count">${items.length}</span>`;
  const id = rowId(device.instance, "node", key);
  return nodeHtml({ indent: level, active: isOpen && state.node === key, id, device: device.instance, attributes: choose, label: h(title), end });
}

/** The device's own plant view: a node per Structured View, then what no view holds. */
function plantHtml(state, device, views, objects) {
  const nodes = plantNodes(views);
  const rows = nodes.map((node) => {
    const elsewhere = node.elsewhere ? `<span class="chip" title="${t("tree.elsewhereHint")}">${t("tree.elsewhere", { n: node.elsewhere })}</span>` : "";
    const failed = node.error ? `<span class="chip err" title="${h(errorText(node.error))}">${t("readError")}</span>` : "";
    return partHtml(state, device, node.key, 2 + node.depth, node.title, nodePoints(nodes, node.key, objects), `${failed}${elsewhere}`);
  });
  const outside = outsidePoints(nodes, objects);
  const rest = outside.length ? partHtml(state, device, OUTSIDE, 2, t("tree.outside"), outside) : "";
  return `${headingHtml(t("tree.plant"), "", t("tree.plantHint"))}${rows.join("")}${rest}`;
}

/** The plant parts, from the device's own views or from its object names. */
function childrenHtml(state, device, points) {
  const objects = (points ?? []).filter((point) => point.type !== DEVICE_TYPE);
  const views = knownViews(state, device);
  if (views) return plantHtml(state, device, views, objects);
  const parts = objects.length
    ? groupPoints(objects, sitePattern(openSiteOf(state))).filter((group) => !group.kind).map((group) =>
      partHtml(state, device, group.key, 2, group.title, group.items.map(({ point }) => point))).join("")
    : "";
  return parts || plantNoteHtml(t(points ? "tree.plantNone" : "tree.plantEmpty"));
}

/** The types of a device not opened yet, from the search or its object list; choosing one opens the
 * device narrowed to that type. The open device has them in the list's Object types menu. */
function typesHtml(device, points) {
  const counts = new Map();
  if (points) for (const point of points) counts.set(point.type, (counts.get(point.type) ?? 0) + 1);
  else for (const [type, count] of Object.entries(device.objects?.types ?? {})) counts.set(Number(type), count);
  counts.delete(DEVICE_TYPE);
  if (!counts.size) return "";
  const rows = [...counts].sort(([first], [second]) => first - second).map(([type, count]) =>
    nodeHtml({
      indent: 3, depth: 2, id: rowId(device.instance, "type", type), device: device.instance,
      attributes: `data-act="tree-type" data-device="${device.instance}" data-type="${type}"`,
      label: `<span class="type mono">${typeShort(type)}</span> ${h(objectTypeName(type))}`, end: `<span class="count">${count}</span>`,
    }));
  return headingHtml(t("filter.types")) + rows.join("");
}

/** The open device shows its parts unless the toggle closed it; any other only when expanded. */
export function deviceExpanded(state, instance) {
  return state.treeOpen[instance] ?? state.device?.instance === instance;
}

function deviceHtml(state, device) {
  const isOpen = state.device?.instance === device.instance;
  const points = knownPoints(state, device);
  const expanded = deviceExpanded(state, device.instance);
  const hasChildren = Boolean(points?.length || Object.keys(device.objects?.types ?? {}).length);
  const arrow = hasChildren
    ? `<span class="arrow" data-act="tree-toggle" data-device="${device.instance}" aria-hidden="true" aria-expanded="${expanded}">${expanded ? "▾" : "▸"}</span>`
    : `<span class="arrow"></span>`;
  // the entries of the object list, the device object included, as everywhere (docs/manual.md)
  const count = device.objects?.total ?? null;
  const active = isOpen && !state.node;
  const opens = hasChildren ? ` aria-expanded="${expanded}"` : "";
  const row = `<div class="node level-1${active ? " active" : ""}" ${rowAttributes(rowId(device.instance), 1, active)}${opens} data-act="tree-device" data-device="${device.instance}">
    ${arrow}<span class="label">${h(deviceName(device))}</span><span class="end">${pluginMarksHtml(state, device.instance)}${marksHtml(state, device, points)}${count === null ? "" : `<span class="count">${count}</span>`}</span></div>`;
  return row + (expanded ? childrenHtml(state, device, points) + (isOpen ? "" : typesHtml(device, points)) : "");
}

/** One focus stop for the whole tree: the row last focused, else the chosen one, else the first. */
function withTabStop(rows, current) {
  const stop = [current && `id="${h(current)}" `, 'aria-selected="true"', 'role="treeitem"'].find((mark) => mark && rows.includes(mark));
  if (!stop) return rows;
  const at = rows.indexOf('tabindex="-1"', rows.lastIndexOf("<div", rows.indexOf(stop)));
  return `${rows.slice(0, at)}tabindex="0"${rows.slice(at + 'tabindex="-1"'.length)}`;
}

export function treeHtml(state) {
  const devices = state.scan.devices ?? [];
  const direct = devices.filter((device) => device.network === null || device.network === undefined);
  const routed = new Map();
  for (const device of devices.filter((found) => !direct.includes(found))) {
    const key = `${device.address} → ${device.network}`;
    routed.set(key, [...(routed.get(key) ?? []), device]);
  }
  const behind = [...routed].map(([, list]) => `<div class="node level-1 heading" role="presentation"><span class="label">${t("tree.router", { address: h(list[0].address), network: list[0].network })}</span></div>${list.map((device) => deviceHtml(state, device)).join("")}`).join("");
  const rows = `${direct.map((device) => deviceHtml(state, device)).join("")}${behind}`;
  // tabindex on the tree: a browser may otherwise stop on it because it scrolls
  return `<div class="tree" data-keep="tree" role="tree" tabindex="-1" aria-label="${t("tree.label")}">${withTabStop(rows, state.treeCurrent)}</div>`;
}
