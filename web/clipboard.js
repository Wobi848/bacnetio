// Putting text on the clipboard, and saying so.

import { t } from "./i18n.js";
import { toast } from "./store.js";

/**
 * Copies `text` and tells the user `done`. The clipboard exists only on https and localhost;
 * elsewhere, or when refused, the toast says so in words.
 */
export async function copyText(text, done) {
  try {
    await navigator.clipboard.writeText(text);
    toast(done);
  } catch {
    toast(t("copyFailed"), true);
  }
}
