// One ReadProperty by hand from a device's details: the form, and what the device did with it
// (docs/field/2026-11-26-mstp-net36-devices-18-19.md). The server checks the input again.

import { DEVICE_TYPE } from "./format.js";
import { h } from "./html.js";
import { errorText, objectTypeName, objectTypeNumbers, propertyValueText, t } from "./i18n.js";

/** The form as it opens: the device object's name, the smallest thing to ask a device for. */
export const singleReadOf = (device) => ({ device, type: DEVICE_TYPE, instance: String(device), property: "object-name", index: "", sending: false, result: null });

const WHOLE = /^\d+$/;

/** The request as the API takes it, or null while an entry is missing or no whole number. */
export function singleReadRequest(form) {
  const instance = form.instance.trim();
  const property = form.property.trim();
  const index = form.index.trim();
  if (!WHOLE.test(instance) || !property || (index && !WHOLE.test(index))) return null;
  const request = { type: Number(form.type), instance: Number(instance), property };
  if (index) request.array_index = Number(index);
  return request;
}

const OUTCOMES = {
  value: ["ok", "one.value"],
  refused: ["err", "one.refused"],
  silent: ["err", "one.silent"],
  failed: ["err", "one.failed"],
};

function resultHtml(result) {
  const [kind, outcomeLabel] = OUTCOMES[result.outcome];
  // the device's Error answer is named apart from its Reject or Abort
  const label = result.error?.startsWith("error from the device") ? "one.deviceError" : outcomeLabel;
  const said = result.outcome === "value" ? propertyValueText(result.value) : result.error ? errorText(result.error) : "";
  const took = result.took_ms === undefined ? "" : `<dt>${t("one.took")}</dt><dd class="mono">${result.took_ms} ms</dd>`;
  return `<div class="chips"><span class="chip ${kind}">${t(label)}</span></div>
    <dl class="facts single-result" data-outcome="${result.outcome}">${said ? `<dt>${t("one.answer")}</dt><dd>${h(said)}</dd>` : ""}${took}</dl>
    ${result.outcome === "silent" ? `<p class="hint">${t("one.silentHint")}</p>` : ""}`;
}

/** The form below the button that opens it, while it is open for the device shown. */
export function singleReadHtml(state) {
  const form = state.singleRead;
  if (!form || form.device !== state.selectedDevice) return "";
  const types = objectTypeNumbers.map((type) => `<option value="${type}"${type === Number(form.type) ? " selected" : ""}>${h(objectTypeName(type))}</option>`).join("");
  return `<h3>${t("one.title")}</h3><p class="hint">${t("one.hint")}</p>
    <div class="form single-read">
      <label>${t("one.type")}<select id="one-type">${types}</select></label>
      <label>${t("one.instance")}<input id="one-instance" class="mono" inputmode="numeric" value="${h(form.instance)}"></label>
      <label>${t("one.property")}<input id="one-property" class="mono" autocomplete="off" spellcheck="false" value="${h(form.property)}"></label>
      <label>${t("one.index")}<input id="one-index" class="mono" inputmode="numeric" value="${h(form.index)}"></label>
    </div>
    <div class="actions"><button type="button" data-act="one-send"${form.sending ? " disabled" : ""}>${t("one.send")}</button><button type="button" class="quiet" data-act="one-close">${t("one.close")}</button></div>
    <div aria-live="polite">${form.sending ? `<p class="hint">${t("one.waiting")}</p>` : form.result ? resultHtml(form.result) : ""}</div>`;
}
