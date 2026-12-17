// A device that answered the search but not a request: the hint in its details and in the problems.

import { isRouted } from "./format.js";
import { h } from "./html.js";
import { t } from "./i18n.js";

/** Whether the device answered Who-Is, but nothing that was asked for its object list. */
export const answersNoRequests = (device) => device.found_by === "who_is" && Boolean(device.objects?.silent);

/**
 * What to try, in the words of the controls: the device's own timeout and the object list scan; for a
 * device behind a router also that the router may not pass directed requests. Empty for a device
 * that answers.
 */
export function noAnswerHint(device) {
  if (!answersNoRequests(device)) return "";
  const controls = { waiting: t("wait.title"), timeout: t("wait.timeout"), scan: t("list.read"), list: t("list.title") };
  const router = isRouted(device) ? ` ${t("noanswer.router")}` : "";
  return `${t("noanswer.hint", controls)}${router}`;
}

/** The hint as a paragraph of the device's details. */
export function noAnswerHtml(device) {
  const hint = noAnswerHint(device);
  return hint ? `<p class="hint no-answer">${h(hint)}</p>` : "";
}
