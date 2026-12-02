// The folds of the search settings (docs/concept-search-settings.md): two groups for the fields most
// searches leave empty, and a short line for each hint with the full text behind "More". What is
// open is kept in `state.searchFolds` while the dialog is open (store.js resets it when it closes).

import { h } from "./html.js";
import { t } from "./i18n.js";

/** Open by hand if it was set so, else open when `isSet`, so nothing set is ever hidden. */
const foldOpen = (state, name, isSet = false) => state.searchFolds[name] ?? isSet;

const CARET = (open) => `<span class="caret" aria-hidden="true">${open ? "▾" : "▸"}</span>`;

/**
 * A foldable group of fields. `parts` name what is set in it and follow the title; `body` is the
 * `<dt>`/`<dd>` rows. A closed group keeps its fields in the page, hidden, under the same ids.
 */
export function foldGroupHtml(state, name, title, parts, body) {
  const open = foldOpen(state, name, parts.length > 0);
  const label = parts.length ? `${title} · ${parts.join(", ")}` : title;
  return `<section class="fold-group">
    <button type="button" id="fold-${name}" class="quiet fold-head" data-act="search-fold" data-fold="${name}" aria-expanded="${open}" aria-controls="fold-${name}-body">${CARET(open)}<span>${h(label)}</span></button>
    <dl class="facts" id="fold-${name}-body"${open ? "" : " hidden"}>${body}</dl>
  </section>`;
}

/** A hint of one short line, with the full text behind a "More" button beside it, closed at first. */
export function hintHtml(state, name, short, long) {
  const open = foldOpen(state, `more-${name}`);
  return `<dd class="hint">${short} <button type="button" id="more-${name}" class="quiet more" data-act="search-fold" data-fold="more-${name}" aria-expanded="${open}" aria-controls="more-${name}-text">${t("fold.more")}</button></dd>
      <dd class="hint hint-long" id="more-${name}-text"${open ? "" : " hidden"}>${long}</dd>`;
}

/** Opens or closes the fold of a button by hand. */
export function toggleFold(state, button) {
  state.searchFolds[button.dataset.fold] = button.getAttribute("aria-expanded") !== "true";
}
