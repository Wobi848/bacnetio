// What a person does on the phone: real touches through adb, the page read through the WebView's
// DevTools socket (the app must be debuggable, as `assembleDebug` makes it).

import { PACKAGE, sleep } from "./phone.mjs";

/** Calls `check` until it gives something true; names what was waited for when time runs out. */
export async function until(what, check, seconds = 20) {
  const end = Date.now() + seconds * 1000;
  for (;;) {
    const value = await check();
    if (value) return value;
    if (Date.now() > end) throw new Error(`waited ${seconds} s for ${what}`);
    await sleep(250);
  }
}

/** The activity in front, as "package/.Activity", empty without one. */
export const topActivity = (phone) => phone.sh("dumpsys activity activities").match(/topResumedActivity=ActivityRecord\{\S+ \S+ (\S+) /)?.[1] ?? "";

const NODE_BOUNDS = /bounds="\[(\d+),(\d+)\]\[(\d+),(\d+)\]"/;

/** The system's view tree; it fails now and then while the screen moves, so it tries again. */
async function viewTree(phone) {
  for (let attempt = 0; ; attempt++) {
    try {
      phone.sh("uiautomator dump /sdcard/view-tree.xml");
      return phone.sh("cat /sdcard/view-tree.xml").split("<node");
    } catch (error) {
      if (attempt >= 5) throw error;
      await sleep(500);
    }
  }
}

const centre = (node) => {
  const [left, top, right, bottom] = node.match(NODE_BOUNDS).slice(1).map(Number);
  return { x: (left + right) >> 1, y: (top + bottom) >> 1, left, top, right };
};

/** The centre of a native control whose text or description contains `text`; null if none. */
export async function nativeControl(phone, text) {
  const node = (await viewTree(phone)).find((candidate) => NODE_BOUNDS.test(candidate)
    && [candidate.match(/ text="([^"]*)"/)?.[1], candidate.match(/content-desc="([^"]*)"/)?.[1]].some((label) => label?.includes(text)));
  return node ? centre(node) : null;
}

/** Where the page's top left corner is on the screen: below the status bar, whatever its height. */
async function webViewBox(phone) {
  const node = (await viewTree(phone)).find((candidate) => /class="android.webkit.WebView"/.test(candidate) && NODE_BOUNDS.test(candidate));
  if (!node) throw new Error("no WebView on the screen");
  return centre(node);
}

/** Connects to the page of the running app; `close()` when done. */
export async function openPage(phone) {
  const pid = phone.sh(`pidof ${PACKAGE}`).split(/\s+/)[0];
  if (!pid) throw new Error("the app is not running");
  const port = phone.adb("forward", "tcp:0", `localabstract:webview_devtools_remote_${pid}`).toString().trim();
  let targets;
  try {
    targets = await (await fetch(`http://127.0.0.1:${port}/json/list`, { signal: AbortSignal.timeout(5000) })).json();
  } catch {
    throw new Error("the page cannot be read: the app has no DevTools socket (only a debuggable APK, from assembleDebug, has one)");
  }
  const target = targets.find((candidate) => candidate.type === "page") ?? targets[0];
  const socket = new WebSocket(target.webSocketDebuggerUrl);
  await new Promise((done, fail) => { socket.onopen = done; socket.onerror = () => fail(new Error("DevTools socket refused")); });

  let counter = 0;
  const waiting = new Map();
  socket.onmessage = (message) => {
    const answer = JSON.parse(message.data);
    waiting.get(answer.id)?.(answer);
    waiting.delete(answer.id);
  };
  const send = (method, params = {}) => new Promise((done) => {
    waiting.set(++counter, done);
    socket.send(JSON.stringify({ id: counter, method, params }));
  });

  /** Runs `code(...args)` in the page and returns its result. */
  const evaluate = async (code, ...args) => {
    const { result } = await send("Runtime.evaluate", { expression: `(${code})(...${JSON.stringify(args)})`, awaitPromise: true, returnByValue: true, userGesture: true });
    if (result.exceptionDetails) throw new Error(result.exceptionDetails.exception?.description ?? "error in the page");
    return result.result.value;
  };
  const untilPage = (what, code, ...args) => until(what, () => evaluate(code, ...args));

  // the element whose selector matches and whose text contains `text`, as screen pixels, only when
  // it is on top there (not under a menu or the keyboard)
  const placeOf = (selector, text) => evaluate((sel, wanted) => {
    const element = [...document.querySelectorAll(sel)].find((candidate) => candidate.textContent.includes(wanted) && candidate.getClientRects().length);
    if (!element) return null;
    const outside = element.getBoundingClientRect();
    if (outside.top < 0 || outside.bottom > innerHeight) element.scrollIntoView({ block: "center" });
    const box = element.getBoundingClientRect();
    const x = box.x + box.width / 2, y = box.y + box.height / 2;
    const hit = document.elementFromPoint(x, y);
    return hit && (element.contains(hit) || hit.contains(element)) ? { x, y, width: innerWidth } : null;
  }, selector, text);

  const box = await webViewBox(phone);
  /** Touches the element once it stands still and is on top. */
  const tap = async (selector, text = "") => {
    let last = null, steady = 0;
    const end = Date.now() + 12_000;
    while (steady < 2) {
      if (Date.now() > end) throw new Error(`no steady place for ${selector} ${text}`.trim());
      await sleep(200);
      const place = await placeOf(selector, text);
      steady = place && last && place.x === last.x && place.y === last.y ? steady + 1 : 0;
      last = place;
    }
    const scale = (box.right - box.left) / last.width;
    phone.sh(`input tap ${Math.round(box.left + last.x * scale)} ${Math.round(box.top + last.y * scale)}`);
  };
  const type = async (selector, text) => {
    await tap(selector);
    // on a busy computer the focus comes late, and a key pressed before it goes nowhere
    await untilPage(`the focus in ${selector}`, (sel) => !!document.activeElement?.matches(sel), selector);
    await evaluate((sel) => document.querySelector(sel).select?.(), selector);
    phone.sh(`input text '${text}'`);
  };
  const area = (name) => evaluate((hash) => { location.hash = `#/${hash}`; }, name);

  return { evaluate, until: untilPage, tap, type, area, close: () => socket.close() };
}
