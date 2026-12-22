// The recording's poll: while it runs, the page asks only for the samples newer than the ones it
// holds, and puts them together here. No screen and no network in here.

const keyOf = (point) => `${point.device}:${point.type}:${point.instance}`;

/** The time of the newest sample of the recording, or null while it has none. */
export function newestSample(recording) {
  const times = (recording?.points ?? []).map((point) => point.samples.at(-1)?.[0]).filter((ms) => ms !== undefined);
  return times.length ? Math.max(...times) : null;
}

/**
 * The recording with the newer samples of `answer` added to those of `held`, or null when they do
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
    const samples = [...before.samples, ...point.samples];
    samples.splice(0, Math.max(0, samples.length - point.count));
    if (samples.length !== point.count) return null;
    points.push({ ...point, samples });
  }
  return { ...answer, points };
}
