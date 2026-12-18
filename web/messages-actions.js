// The messages of bacnetio (messages.js): asked for as long as the page is in view, so that the dot
// of the status bar knows of a new warning; the Messages view of the drawer, its Copy and Save as
// file, and `#messages`, the address the tray's *Show messages* opens.

import { openActivity, pollActivity } from "./activity-actions.js";
import { api } from "./api.js";
import { copyText } from "./clipboard.js";
import { download } from "./download.js";
import { t } from "./i18n.js";
import { linesText, markSeen, takeMessages } from "./messages.js";
import { renderActivity, renderStatus, state } from "./store.js";

const POLL_MS = 3000;
export const MESSAGES_HASH = "#messages";
const FILE_NAME = "bacnetio-messages.txt";

let polling = false;

const inView = () => state.activity.open && state.activity.view === "messages";

async function fetchMessages() {
  const messages = state.messages;
  const before = messages.next;
  const answer = await api.messages(before);
  if (!takeMessages(messages, answer)) takeMessages(messages, await api.messages(0));
  return messages.next !== before;
}

/** Asks for the messages while the page is in view; called once at the start of the page. */
export async function pollMessages() {
  if (polling) return;
  polling = true;
  while (!document.hidden) {
    try {
      const changed = await fetchMessages();
      if (inView()) markSeen(state.messages);
      if (changed) renderStatus();
      if (changed && inView()) renderActivity();
    } catch {
      // bacnetio was closed; the next round tries again
    }
    await new Promise((done) => setTimeout(done, POLL_MS));
  }
  polling = false;
}

document.addEventListener("visibilitychange", pollMessages);

/** Opens the drawer at the Messages view; the lines are seen from now on. */
export function showMessages() {
  state.activity.view = "messages";
  openActivity();
  markSeen(state.messages);
  renderStatus();
}

/** The drawer's two views; Activity asks the server again, Messages marks what is there as seen. */
function chooseView(view) {
  if (view === "messages") {
    showMessages();
    return;
  }
  state.activity.view = "activity";
  markSeen(state.messages);
  renderActivity();
  pollActivity();
}

/** Opens the Messages view when the page was opened by the address `#messages`. */
export function openMessagesFromAddress() {
  if (location.hash !== MESSAGES_HASH) return;
  history.replaceState(null, "", location.pathname + location.search);
  showMessages();
}

export const messagesActions = {
  "messages-open": showMessages,
  "drawer-view": (target) => chooseView(target.dataset.view),
  "messages-copy": () => copyText(linesText(state.messages), t("msg.copied")),
  "messages-save": () => download(FILE_NAME, linesText(state.messages)),
};
