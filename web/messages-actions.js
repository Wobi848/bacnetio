// The messages of bacnetio (messages.js): asked for as long as the page is in view, so that the dot
// of the status bar knows of a new warning; the Messages view of the drawer, its Copy and Save as
// file, and `#messages`, the address the tray's *Show messages* opens.

import { openActivity, pollActivity } from "./activity-actions.js";
import { api, placesTaken } from "./api.js";
import { copyText } from "./clipboard.js";
import { download } from "./download.js";
import { t } from "./i18n.js";
import { linesText, markSeen, takeMessages } from "./messages.js";
import { followOutside } from "./outside-actions.js";
import { answered, missed, restartSeen } from "./outside.js";
import { renderActivity, renderOutage, renderStatus, state, toast } from "./store.js";
import { checkForUpdate, updateCheckDue } from "./update.js";

const POLL_MS = 3000;
/** The answer comes from memory, in milliseconds; one that takes this long is given up as missed. */
const ANSWER_LIMIT_MS = 8000;
export const MESSAGES_HASH = "#messages";
const FILE_NAME = "bacnetio-messages.txt";

let polling = false;

const inView = () => state.activity.open && state.activity.view === "messages";

/**
 * One question; asks again from the beginning when bacnetio was started anew (its `run` differs).
 * The restart is noted at once: should the second question fail, the page still loads the new process.
 */
async function fetchMessages() {
  const messages = state.messages;
  const before = messages.next;
  let answer = await api.messages(before, ANSWER_LIMIT_MS);
  const restarted = !takeMessages(messages, answer);
  if (restarted) {
    restartSeen(state.outside);
    answer = await api.messages(0, ANSWER_LIMIT_MS);
    takeMessages(messages, answer);
  }
  return { answer, restarted, changed: restarted || messages.next !== before };
}

/** No answer: one is a hiccup, several in a row say that bacnetio ended or hangs and what is shown is old. */
function noAnswer(error) {
  if (missed(state.outside, { late: Boolean(error.late), taken: placesTaken() })) renderOutage();
}

/** An answer: the messages, whether bacnetio is back, what changed outside the page, the daily check. */
async function takeAnswer({ answer, restarted, changed }) {
  const { back, due } = answered(state.outside, answer.changes, restarted);
  if (back) renderOutage();
  if (inView()) markSeen(state.messages);
  if (changed) renderStatus();
  if (changed && inView()) renderActivity();
  // not waited for: loading a new process must not stop the asking, which tells whether bacnetio is there
  followOutside({ due });
  // a page left open for days asks again; the check keeps to once a day itself
  if (updateCheckDue()) checkForUpdate();
}

/** Asks for the messages while the page is in view; called once at the start of the page. */
export async function pollMessages() {
  if (polling) return;
  polling = true;
  while (!document.hidden) {
    let result = null;
    try {
      result = await fetchMessages();
    } catch (error) {
      noAnswer(error);
    }
    if (result) await takeAnswer(result).catch((error) => toast(error.message, true));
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
