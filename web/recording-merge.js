// The recording's poll: while it runs, the page asks only for the samples newer than the ones it
// holds, and puts them together here. No screen and no network in here.

const keyOf = (point) => `${point.device}:${point.type}:${point.instance}`;

/** A device that answers slowly has its value stored under the time its round began, so later than
 *  newer ones of other devices: the page asks for this long again. */
const LATE_MS = 30_000;

/** After which time the page asks for samples, or null while it holds none. */
export function askAfter(recording) {
  const times = (recording?.points ?? []).map((point) => point.samples.at(-1)?.[0]).filter((ms) => ms !== undefined);
  return times.length ? Math.max(...times) - LATE_MS : null;
}

/**
 * The recording with the samples of `answer` it does not hold yet added to those of `held`, or null when they do
 * not fit (a point added or removed, values cleared, a clock set back): then the page asks for
 * everything. Every point states how many samples the server holds, and only a series of exactly
 * that length is whole; the oldest are dropped by the server beyond its limit, so they go here too.
 */
export function mergedRecording(held, answer) {
  if (!held || held.points.length !== answer.points.length) return null;
  const points = [];
  for (const [index, point] of answer.points.entries()) {
    const before = held.points[index];
    if (keyOf(before) !== keyOf(point)) return null;
    const last = before.samples.at(-1)?.[0] ?? -Infinity;
    const samples = [...before.samples, ...point.samples.filter(([ms]) => ms > last)];
    samples.splice(0, Math.max(0, samples.length - point.count));
    if (samples.length !== point.count) return null;
    points.push({ ...point, samples });
  }
  return { ...answer, points };
}
