// What the page knows of bacnetio outside it: whether it answers, and what changed there that the
// page has not seen (another window, a device's alarm, the AI's confirmed writes). Pure functions of
// the answers of the messages poll; the loading is in outside-actions.js.

/** One missed answer is a hiccup (a busy server, a network change); this many in a row are an end. */
export const MISSES_FOR_END = 2;
/** As many late answers in a row while the browser's places were taken: the question may not even have left the page. */
export const MISSES_WHILE_TAKEN = 6;

export const newOutside = () => ({
  /** Answers missed in a row. */
  misses: 0,
  /** bacnetio does not answer: what the page shows is old. */
  ended: false,
  /** With `ended`: bacnetio is there and takes the question, but its answer does not come (it hangs). */
  stuck: false,
  /** The `changes` of the last answer, or null before the first. */
  changes: null,
  /** bacnetio was seen to start anew and the page has not loaded the new process yet. */
  restarting: false,
  /** How many starts anew were seen, and for which of them what rested on the old process was closed. */
  restarts: 0,
  dropped: 0,
});

/**
 * The poll got no answer: refused, or `late` (given up waiting), the latter perhaps only because
 * the browser's places were `taken`. True when what the page says of it changes: this miss makes
 * it an end, or a bacnetio that hung is now gone, or the other way round.
 */
export function missed(outside, { late = false, taken = false } = {}) {
  outside.misses += 1;
  const enough = late && taken ? MISSES_WHILE_TAKEN : MISSES_FOR_END;
  if (!outside.ended && outside.misses < enough) return false;
  if (outside.ended && outside.stuck === late) return false;
  Object.assign(outside, { ended: true, stuck: late });
  return true;
}

/**
 * The poll got an answer with these `changes` (none from a server that does not tell). Says whether
 * bacnetio answers again after an end, which parts changed since the answer before, and whether a
 * new process still waits to be loaded. After a new process (`restarted`) the counters are not
 * comparable with the old ones: this answer is the base, nothing is due from it.
 */
export function answered(outside, changes, restarted = false) {
  const back = outside.ended;
  const comparable = changes && outside.changes && !restarted;
  const due = comparable ? Object.keys(changes).filter((part) => changes[part] !== outside.changes[part]) : [];
  Object.assign(outside, { misses: 0, ended: false, stuck: false, changes: changes ?? outside.changes });
  return { back, due, restarting: outside.restarting };
}

/** bacnetio answered with another `run`: stays open until its state is loaded, however often that is tried. */
export function restartSeen(outside) {
  outside.restarting = true;
  outside.restarts += 1;
}

/**
 * Whether what rested on the old process is still to be closed: once per start, so that a load
 * tried again keeps what was unlocked in the new process since, and the next start closes it again.
 */
export function dropDue(outside) {
  if (outside.dropped === outside.restarts) return false;
  outside.dropped = outside.restarts;
  return true;
}

/**
 * The state of the process `generation` (the `restarts` when its load began) is loaded. A process
 * started since is another one and is still to be loaded: false then.
 */
export function restartLoaded(outside, generation) {
  if (outside.restarts !== generation) return false;
  outside.restarting = false;
  return true;
}
