// A button that opens a menu, and the menu under it: the same for every page's title bar and toolbar.

import { excelLink } from "./excel.js";
import { t } from "./i18n.js";

/** A button that opens a menu, and the menu under it while it is open (`name` is `state.menu`). */
export function menuHtml(state, name, label, items) {
  const open = state.menu === name;
  const menu = open ? `<div class="menu end exports" role="menu">${items}</div>` : "";
  return `<span class="menu-host"><button type="button" class="quiet" data-act="${name}-menu" aria-haspopup="menu" aria-expanded="${open}">${label} ▾</button>${menu}</span>`;
}

/** The small heading of a group of entries in a menu. */
export const captionHtml = (text) => `<span class="menu-cap">${text}</span>`;

/** *Export ▾* of a page with one table: its CSV and its Excel file, each keeping the longer words as tooltip. */
export function exportFilesMenu(state, files) {
  const csv = `<a class="quiet" href="${files.csv}" download title="${files.csvTitle}">CSV</a>`;
  return menuHtml(state, "export", t("export"), `${csv}${excelLink(state, files.excel, "Excel", [files.what], files.excelTitle)}`);
}
