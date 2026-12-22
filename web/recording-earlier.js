// The values of earlier recordings, kept by the server over a restart: what they hold, the CSV,
// and discarding them after a question.

import { h } from "./html.js";
import { currentLocale, t } from "./i18n.js";

/** So many values, in words. */
export const countText = (count) => (count === 1 ? t("rec.sampleOne") : t("rec.samplesCount", { count }));

const when = (milliseconds) => new Date(milliseconds).toLocaleString(currentLocale());

function rangeText(earlier) {
  const points = earlier.points === 1 ? t("rec.pointOne") : t("rec.points", { n: earlier.points });
  return t("rec.earlierRange", { from: when(earlier.from_ms), to: when(earlier.to_ms), values: countText(earlier.rows), points });
}

function questionHtml(earlier) {
  const values = t("rec.samplesCount", { count: earlier.rows });
  return `<div class="ask"><b>${t("rec.earlierAsk")}</b><span>${t("rec.earlierAskText", { values, from: h(when(earlier.from_ms)), to: h(when(earlier.to_ms)) })}</span>
    <div class="acts"><button type="button" class="removes" data-act="rec-earlier-discard" data-id="${earlier.id}">${t("rec.earlierDiscardYes")}</button><button type="button" class="quiet" data-act="rec-earlier-keep">${t("cancel")}</button></div></div>`;
}

function earlierHtml(state, earlier) {
  if (state.earlierAsking === earlier.id) return questionHtml(earlier);
  const offset = -new Date().getTimezoneOffset();
  return `<div class="strip info earlier" data-earlier="${earlier.id}"><b>${t("rec.earlierTitle")}</b><div class="mono">${h(rangeText(earlier))}</div><div>${t("rec.earlierHint")}</div>
    <div class="acts"><a class="quiet" href="/api/recording/earlier/${earlier.id}/csv?offset_min=${offset}" download>${t("rec.export")}</a>
      <button type="button" class="removes" data-act="rec-earlier-ask" data-id="${earlier.id}">${t("rec.earlierDiscard")}</button></div></div>`;
}

/** One strip per earlier recording, newest first; nothing when there is none. */
export function earlierStrips(state) {
  if (!state.earlier.length) return "";
  return `<div class="strips">${state.earlier.map((earlier) => earlierHtml(state, earlier)).join("")}</div>`;
}
