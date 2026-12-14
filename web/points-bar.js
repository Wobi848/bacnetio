// What acts on the open device, in the title bar of the points page, and the list's own tools in
// the toolbar (docs/concept-control-places.md): each control stands where it acts.

import { deviceName } from "./format.js";
import { excelLink } from "./excel.js";
import { groupingMenuHtml } from "./grouping-panel.js";
import { t } from "./i18n.js";
import { captionHtml, menuHtml } from "./menu-html.js";

/** Comparing the open device: with another device, or with an earlier state of itself. */
function compareMenu(state) {
  const items = `${captionHtml(t("compare.withDevice"))}
    <button type="button" class="quiet" role="menuitem" data-act="compare-start" title="${t("compare.openHint")}">${t("compare.open")}</button>
    <hr>${captionHtml(t("compare.withState"))}
    <button type="button" class="quiet" role="menuitem" data-act="ref-save" title="${t("ref.hint")}">${t(state.reference?.time_ms ? "ref.saveNew" : "ref.save")}</button>`;
  return menuHtml(state, "compare", t("compare.menu"), items);
}

/** The table as Excel or CSV, with or without the priorities; the EDE files; the print view. */
function exportMenu(state) {
  const device = state.device.instance;
  const file = `/api/devices/${device}/points${state.exportPriorities ? "-priorities" : ""}`;
  const hint = state.exportPriorities ? ` title="${t("csv.prioritiesHint")}"` : "";
  const items = `${captionHtml(t("export.table"))}
    <label class="check" title="${t("csv.prioritiesHint")}"><input type="checkbox" id="export-priorities" data-act="export-priorities"${state.exportPriorities ? " checked" : ""}><span>${t("export.priorities")}</span></label>
    ${excelLink(state, `${file}.xlsx`, "Excel", [deviceName(state.device)])}
    <a class="quiet" href="${file}.csv" download${hint}>CSV</a>
    <hr>${captionHtml(t("export.ede"))}
    <a class="quiet" href="/api/devices/${device}/points.ede.csv" download title="${t("ede.hint")}">EDE</a>
    <a class="quiet" href="/api/devices/${device}/points.ede-states.csv" download title="${t("ede.statesHint")}">${t("ede.states")}</a>
    <hr>
    <button type="button" class="quiet" role="menuitem" data-act="print-open" title="${t("print.openHint")}">${t("print.open")}</button>`;
  return menuHtml(state, "export", t("export"), items);
}

/** Whether the device's own data stand in the column now: asked for, in no point's place, and the column in view (on a phone only once opened). */
export function deviceDataShown(state) {
  const wide = typeof matchMedia === "function" && matchMedia("(min-width: 1200px)").matches;
  const inView = wide || state.detailOpen;
  const pointsInstead = state.selectedPoint || (state.selected.length > 1 && !state.selecting);
  return Boolean(state.deviceData && inView && !pointsInstead);
}

/** The title bar's buttons for the open device: reading, its two exports and comparisons, its own data. */
export function pointsBarHtml(state) {
  const gap = '<i class="gap" aria-hidden="true"></i>';
  return `<span class="bar-acts"><button type="button" class="quiet" data-act="reload" title="F5"${state.reading ? " disabled" : ""}>${t("readAgain")}</button>
    <button type="button" class="quiet" data-act="live-list" aria-pressed="${state.liveList}" title="${t("live.hint")}">${t(state.liveList ? "live.on" : "live.off")}</button>
    ${gap}${compareMenu(state)}${exportMenu(state)}${gap}
    <button type="button" class="quiet" data-act="device-details" aria-pressed="${deviceDataShown(state)}">${t("dev.details")}</button></span>`;
}

/** How the list is grouped and what it does with its groups and rows: the list's own tools. */
export function viewMenuHtml(state) {
  const choice = ["plant", "type"].map((by) =>
    `<button type="button" id="group-by-${by}" role="menuitemradio" data-act="group-by" data-by="${by}" aria-pressed="${state.groupBy === by}">${t(`grouping.by.${by}`)}</button>`).join("");
  const items = `${captionHtml(t("grouping.by"))}
    <span class="seg menu-seg">${choice}</span>
    ${groupingMenuHtml(state)}
    <hr>
    <button type="button" class="quiet" role="menuitem" data-act="groups-all" data-open="true">${t("groups.open")}</button>
    <button type="button" class="quiet" role="menuitem" data-act="groups-all" data-open="false">${t("groups.close")}</button>
    <hr>
    <button type="button" class="quiet" role="menuitem" data-act="select-toggle" aria-pressed="${state.selecting}" title="${t("many.selectHint")}">${t("many.select")}</button>
    <button type="button" class="quiet" role="menuitem" data-act="read-winners" title="${t("winners.hint")}"${state.reading || state.readingWinners ? " disabled" : ""}>${t(state.readingWinners ? "winners.reading" : "winners.read")}</button>`;
  return menuHtml(state, "view", t("view.label"), items);
}
