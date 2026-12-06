// The folds of the search settings (docs/concept-search-settings.md): two groups for the fields most
// searches leave empty, and the explanations under the fields, hidden until *Show explanations*.
// What is open is kept in `state.searchFolds` while the dialog is open (store.js resets it when it
// closes); the explanations are kept in this browser.

import { h } from "./html.js";
import { t } from "./i18n.js";
import { saveExplanations } from "./memory.js";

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

/** A field's explanation, shown only while the explanations are on (*Show explanations*). */
export const hintHtml = (state, text) => (state.explanations ? `<dd class="hint">${text}</dd>` : "");

/** The button in the dialog head that shows or hides every explanation at once, remembered. */
export const explanationsButtonHtml = (state) =>
  `<button type="button" id="explanations" class="quiet" data-act="explanations" aria-pressed="${Boolean(state.explanations)}">${t(state.explanations ? "explain.hide" : "explain.show")}</button>`;

/** Shows or hides the explanations, and keeps the choice for the next visit. */
export function toggleExplanations(state) {
  state.explanations = !state.explanations;
  saveExplanations(state.explanations);
}

/** Opens or closes the fold of a button by hand. */
export function toggleFold(state, button) {
  state.searchFolds[button.dataset.fold] = button.getAttribute("aria-expanded") !== "true";
}
