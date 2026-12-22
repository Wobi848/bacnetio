// Changing the chosen points all at once (change-many.js): each write is a single write of the
// server, checked, logged and counted as held there.

import { api } from "./api.js";
import { CHANGES, MOST_POINTS, plan, toWrite } from "./change-many.js";
import { pointKey, takeReading } from "./format.js";
import { showDetails } from "./object-actions.js";
import { isWritable } from "./point-detail.js";
import { t } from "./i18n.js";
import { devicePoints } from "./selection-actions.js";
import { refreshHeld, render, state, toast } from "./store.js";

/** F2 and *Change value …*: the form for several chosen points, or the value field of the one writable point. */
export function changeChosen() {
  if (state.selected.length > 1) {
    openChangeMany();
    return;
  }
  if (!state.object || !isWritable(state.object)) return;
  state.asking = true;
  showDetails();
  render();
  document.getElementById("new-value")?.focus();
}

/** Opens the form; not while one is open (a second would end the write running) or for more than one change takes. */
export function openChangeMany() {
  if (state.changeMany) return;
  if (state.selected.length > MOST_POINTS) {
    toast(t("many.most", { n: MOST_POINTS }));
    return;
  }
  state.changeMany = { kind: "value", value: "", priority: state.writePriority ?? 8, phase: "edit", results: {}, stopping: false, silent: false };
  render();
}

/** One point's write, as the details would make it. */
function writeOne(device, point, many) {
  const change = CHANGES[many.kind];
  if (many.kind === "value") return api.write(device, point.type, point.instance, many.value.trim(), many.priority);
  if (many.kind === "release") return api.release(device, point.type, point.instance, many.priority);
  return api.writeProperty(device, point.type, point.instance, { property_id: change.property, data_type: change.dataType, value: many.value });
}

/** Writes one point after the other; Stop ends after the point being written, and a device that does not answer ends it too. */
export async function writeMany() {
  const many = state.changeMany;
  const device = state.device.instance;
  const chosen = devicePoints().filter((point) => state.selected.includes(pointKey(point)));
  const targets = toWrite(plan(many.kind, chosen, many.value)).map((row) => row.point);
  many.phase = "writing";
  many.total = targets.length;
  for (const point of targets) {
    if (many.stopping || state.changeMany !== many) break;
    const key = pointKey(point);
    many.results[key] = { state: "writing" };
    render();
    try {
      await writeOne(device, point, many);
      many.results[key] = { state: "done" };
    } catch (error) {
      many.results[key] = { state: "failed", reason: error.message };
      // every other point would wait for the same silence
      if (error.silent) many.silent = true;
    }
    if (many.silent) break;
  }
  // closed meanwhile (bacnetio started again): the new process is not asked about it
  if (state.changeMany !== many) return;
  many.phase = "done";
  render();
  rememberDescriptions(many, chosen);
  await refreshAfter(device, targets);
}

/** The list keeps the description it read; after a change it must be the written one, or the next change is judged against the old. */
function rememberDescriptions(many, chosen) {
  if (many.kind !== "description") return;
  for (const point of chosen) {
    if (many.results[pointKey(point)]?.state === "done") point.description = many.value.trim();
  }
}

/** What the change left: the values in the list, what you hold, the log. */
async function refreshAfter(device, points) {
  try {
    await refreshHeld();
    state.log = await api.log();
    const fresh = await api.liveValues(device, points.map(({ type, instance }) => ({ type, instance })));
    const byKey = new Map(devicePoints().map((point) => [pointKey(point), point]));
    for (const point of fresh) {
      const known = byKey.get(pointKey(point));
      if (known) takeReading(known, point);
    }
  } catch (error) {
    toast(error.message, true);
  }
  render();
}
