// The recording's actions: adding points, starting and stopping, keeping the page fresh.

import { api } from "./api.js";
import { t } from "./i18n.js";
import { mergedRecording, newestSample } from "./recording-merge.js";
import { recordingKey } from "./recording.js";
import { render, renderWhenSafe, state, toast } from "./store.js";

const RECORDING_POLL_MS = 2000;

/** Runs a recording request; every one answers with the whole recording. */
export async function recordingRequest(request, done) {
  try {
    state.recording = await request();
    if (done) toast(done);
  } catch (error) {
    toast(error.message, true);
  }
  render();
  // a stop or a change of points can set the values kept so far aside as an earlier recording
  loadEarlier();
}

/** Clears the values; when only their saved copy could not be deleted, the page says that and not "deleted". */
export async function clearValues() {
  try {
    state.recording = await api.recordClear();
    toast(t("rec.cleared"));
  } catch (error) {
    try {
      state.recording = await api.recording();
    } catch {
      // the answer below is the one that matters
    }
    const gone = state.recording.points.every((point) => point.samples.length === 0);
    toast(gone ? `${t("rec.clearCopyFailed")} ${error.message}` : error.message, true);
  }
  render();
  loadEarlier();
}

/** Asks the server for the earlier recordings; the page is drawn without waiting for them. */
export async function loadEarlier() {
  try {
    state.earlier = await api.recordEarlier();
  } catch (error) {
    toast(error.message, true);
    return;
  }
  render();
}

/** Throws away the values of an earlier recording, once the person said yes to the question. */
export async function discardEarlier(id) {
  try {
    state.earlier = await api.recordEarlierDiscard(id);
    toast(t("rec.earlierDiscarded"));
  } catch (error) {
    toast(error.message, true);
  }
  state.earlierAsking = null;
  render();
}

export const recordHere = (add) => recordPoint(state.device.instance, state.object, add);

export function recordPoint(device, { type, instance }, add) {
  recordingRequest(
    () => (add ? api.recordAdd(device, type, instance) : api.recordRemove(device, type, instance)),
    add ? t("rec.added") : null,
  );
}

export function startRecording(seconds) {
  // Android asks whether bacnetio may go on with the screen off (android/…/MainActivity.kt)
  globalThis.bacnetioAndroid?.recordingStarts();
  recordingRequest(() => api.recordStart(seconds));
}

/** Poll at the interval, or record every report of the device (COV). */
export function setRecordMode(key, mode) {
  const point = state.recording.points.find((candidate) => recordingKey(candidate) === key);
  recordingRequest(() => api.recordMode(point.device, point.type, point.instance, mode));
}

export function removeRecorded(key) {
  const point = state.recording.points.find((candidate) => recordingKey(candidate) === key);
  recordingRequest(() => api.recordRemove(point.device, point.type, point.instance));
}

/** Takes in a recording read from the server; draws anew only when it differs from the one shown. */
export function takeRecording(recording) {
  if (JSON.stringify(recording) === JSON.stringify(state.recording)) return;
  state.recording = recording;
  // a chart under the pointer or an open select field stays as it is until that is over
  renderWhenSafe();
}

/** The recording; with what the page holds already, only the samples after them are fetched. */
async function recordingNow() {
  const newest = newestSample(state.recording);
  if (newest === null) return api.recording();
  return mergedRecording(state.recording, await api.recording(newest)) ?? api.recording();
}

/** Keeps the recording fresh while its page is open or it runs (status bar). */
export async function pollRecording() {
  if (state.area === "recording" || state.recording?.running) {
    try {
      const recording = await recordingNow();
      // drawn anew only when something moved: a click that falls into a redraw is lost
      const changed = recording.running || JSON.stringify(recording) !== JSON.stringify(state.recording);
      state.recording = recording;
      if (changed && state.area === "recording") renderWhenSafe();
    } catch {
      // bacnetio was closed; the next round tries again
    }
  }
  setTimeout(pollRecording, RECORDING_POLL_MS);
}
