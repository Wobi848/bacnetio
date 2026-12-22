// Words that stand only as a tooltip (why a request failed, what an extension found, what differs)
// are also shown by a tap, which a finger has no other way to give. The mouse keeps its tooltip.

import { toast } from "./store.js";

/** About how long a person needs to read a sentence, and never less than a toast's usual time. */
const READING_MS_PER_CHARACTER = 60;
const SHORTEST_MS = 3500;

/** Shows the words of a tapped element carrying `data-tip`. */
export function showTip(element) {
  const text = element.dataset.tip;
  toast(text, false, Math.max(SHORTEST_MS, text.length * READING_MS_PER_CHARACTER));
}
