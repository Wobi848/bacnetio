// A device that answered the search but not a request: the hint in its details and in the problems.
// The server reports a request that got no answer as a BACnet abort with reason 10 (TSM timeout).

import { h } from "./html.js";
import { t } from "./i18n.js";

const NO_ANSWER = /BACnet abort: reason=10\b/;

/** Whether the device's object list failed because its requests got no answer. */
export const answersNoRequests = (device) => Boolean(device.objects?.error && NO_ANSWER.test(device.objects.error));

/**
 * What to try, in the words of the controls: the device's own timeout and the object list scan; for a
 * device behind a router also that the router may not pass directed requests. Empty for a device
 * that answers.
 */
export function noAnswerHint(device) {
  if (!answersNoRequests(device)) return "";
  const controls = { waiting: t("wait.title"), timeout: t("wait.timeout"), scan: t("list.read"), list: t("list.title") };
  const router = device.network !== null && device.network !== undefined ? ` ${t("noanswer.router")}` : "";
  return `${t("noanswer.hint", controls)}${router}`;
}

/** The hint as a paragraph of the device's details. */
export function noAnswerHtml(device) {
  const hint = noAnswerHint(device);
  return hint ? `<p class="hint no-answer">${h(hint)}</p>` : "";
}
