// What the page knows of bacnetio outside it: whether it answers, and what changed there that the
// page has not seen (another window, a device's alarm, the AI's confirmed writes). Pure functions of
// the answers of the messages poll; the loading is in outside-actions.js.

/** One missed answer is a hiccup (a busy server, a network change); this many in a row are an end. */
export const MISSES_FOR_END = 2;

export const newOutside = () => ({
  /** Answers missed in a row. */
  misses: 0,
  /** bacnetio does not answer: what the page shows is old. */
  ended: false,
  /** The `changes` of the last answer, or null before the first. */
  changes: null,
});

/** The poll got no answer. True when this miss is the one that makes it an end. */
export function missed(outside) {
  outside.misses += 1;
  if (outside.ended || outside.misses < MISSES_FOR_END) return false;
  outside.ended = true;
  return true;
}

/**
 * The poll got an answer with these `changes` (none from a server that does not tell). Says whether
 * bacnetio answers again after an end, and which parts changed since the answer before.
 */
export function answered(outside, changes) {
  const back = outside.ended;
  const due = changes && outside.changes ? Object.keys(changes).filter((part) => changes[part] !== outside.changes[part]) : [];
  Object.assign(outside, { misses: 0, ended: false, changes: changes ?? outside.changes });
  return { back, due };
}

/** After a new process: its counters are not comparable with the old ones. */
export function forgetChanges(outside) {
  outside.changes = null;
}
