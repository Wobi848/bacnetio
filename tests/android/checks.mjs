// The checks of the app, in the order they run. Each gets `app` (see run.mjs) and throws when
// the app does not do what a person expects. They share one phone, so a check may rely on the
// ones before it (the device is opened once and stays open).

import { PACKAGE, USUAL_BACNET_PORT, sleep } from "./phone.mjs";
import { nativeControl, topActivity, until } from "./page.mjs";

/** The simulated plant, as the phone's own network sees the computer. */
const DEVICE_ADDRESS = "10.0.2.2";
const MAIN_ACTIVITY = `${PACKAGE}/.MainActivity`;
const POINT = ".row[data-point]";
const VALVE = "Heating valve";

const downloads = (phone) => phone.sh("ls /sdcard/Download").split("\n").filter(Boolean);

/** Waits for a new file in Downloads that `wanted` accepts; its name and size. */
async function newDownload(phone, before, wanted) {
  const name = await until("a new file in Downloads", () => downloads(phone).find((file) => !before.includes(file) && wanted(file)));
  // the size settles when the app has written it all
  let size = -1;
  await until(`${name} written`, () => {
    const now = Number(phone.sh(`stat -c %s '/sdcard/Download/${name}'`));
    const settled = now > 0 && now === size;
    size = now;
    return settled;
  });
  return { name, size };
}

/** Search settings of the page: another BACnet port than the usual one is entered as a person would. */
async function useBacnetPort(page, port) {
  const changed = await page.evaluate((wanted) => {
    const session = JSON.parse(localStorage.getItem("bacnetio.session") || "{}");
    if (String(session.settings?.port) === String(wanted)) return false;
    localStorage.setItem("bacnetio.session", JSON.stringify({ ...session, settings: { ...session.settings, port: String(wanted) } }));
    location.reload();
    return true;
  }, port);
  if (changed) await until("the page again", () => page.evaluate(() => document.readyState === "complete" && !!document.querySelector("button")));
}

async function openDevice(app) {
  const page = await app.page();
  if (app.bacnetPort !== USUAL_BACNET_PORT) await useBacnetPort(page, app.bacnetPort);
  await page.area("workspace");
  if (await page.evaluate((point) => !!document.querySelector(point), POINT)) return page;
  await page.tap("button[data-act=locate-menu]");
  await page.type("#locate-address", DEVICE_ADDRESS);
  await page.tap("button[data-act=locate]");
  await page.until("points of the device", (point) => document.querySelector(point) && !document.querySelector(".status .dot.busy"), POINT);
  return page;
}

async function stopApp({ phone }) {
  phone.sh(`am startservice -n ${PACKAGE}/.BacnetioService -a ${PACKAGE}.STOP`);
}

async function startApp({ phone, apiUp }) {
  phone.sh(`am start -n ${MAIN_ACTIVITY}`);
  await until("bacnetio to answer on its port", apiUp, 60);
}

const downloadLabel = (size, name) => `${name} (${size} bytes)`;

export const CHECKS = [
  {
    name: "the app starts and shows its page",
    async run(app) {
      await startApp(app);
      const page = await app.page();
      await page.until("the page", () => document.readyState === "complete" && document.querySelector("button"));
    },
  },
  {
    name: "a device opens by its address",
    async run(app) {
      await openDevice(app);
    },
  },
  {
    name: "the points of the device are read",
    async run(app) {
      const page = await app.page();
      const count = await page.until(`${VALVE} among the points`, (point, valve) => {
        const rows = [...document.querySelectorAll(point)];
        return rows.length >= 3 && rows.some((row) => row.textContent.includes(valve)) && rows.length;
      }, POINT, VALVE);
      return `${count} points`;
    },
  },
  {
    name: "a value is written and released (simulator only)",
    async run(app) {
      const page = await app.page();
      await page.tap(POINT, VALVE);
      await page.tap("button[data-act=ask-write]");
      await page.tap("button", "Allow changes for this session");
      await page.type("#new-value", "37.5");
      await page.tap("button[data-act=write]");
      const held = await page.until("the held priority slot", () => document.querySelector(".slot-row.mine")?.textContent.replace(/\s+/g, " "));
      if (!held.includes("37.5")) throw new Error(`the slot says: ${held}`);
      await page.tap(".slot-row button[data-act=release]");
      await page.until("the slot released", () => !document.querySelector(".slot-row.mine"));
    },
  },
  {
    name: "Back closes the details of a point",
    async run(app) {
      const page = await app.page();
      const detail = () => page.evaluate(() => !!document.querySelector(".detail.open"));
      if (!await detail()) await page.tap(POINT, VALVE);
      await until("the details", detail);
      app.phone.sh("input keyevent KEYCODE_BACK");
      await until("the details closed", async () => !await detail());
      if (topActivity(app.phone) !== MAIN_ACTIVITY) throw new Error(`Back left the app: ${topActivity(app.phone)}`);
    },
  },
  {
    name: "the point list is exported as CSV into Downloads",
    async run({ phone, page: connect }) {
      const page = await connect();
      const before = downloads(phone);
      await page.tap("button[data-act=export-menu]");
      await page.tap("a, button", "CSV");
      const file = await newDownload(phone, before, (name) => /\.csv$/i.test(name));
      const head = phone.sh(`head -c 200 '/sdcard/Download/${file.name}'`);
      if (!head.includes(",") && !head.includes(";")) throw new Error(`${file.name} does not look like a table: ${head}`);
      return downloadLabel(file.size, file.name);
    },
  },
  {
    name: "a file made in the page is saved under its name",
    async run({ phone, page: connect }) {
      const page = await connect();
      const text = "Zürich, Genève";
      const before = downloads(phone);
      // through the page's own way to save a file (web/download.js): the app takes the blob: address from the page
      await page.evaluate(async (name, content) => {
        const { saveBlob } = await import("/download.js");
        await saveBlob(name, new Blob([content], { type: "text/plain;charset=utf-8" }));
      }, "check-report.txt", text);
      const file = await newDownload(phone, before, (name) => name === "check-report.txt");
      const bytes = Buffer.byteLength(text);
      if (file.size !== bytes) throw new Error(`${file.name} has ${file.size} bytes, not ${bytes}`);
      return downloadLabel(file.size, file.name);
    },
  },
  {
    name: "the file picker opens again after a cancelled choice and installs a plugin",
    async run({ phone, page: connect }) {
      const page = await connect();
      await page.area("settings");
      for (const turn of ["first", "second"]) {
        await page.tap("label:has(#plugin-file)");
        await until(`the picker (${turn} time)`, () => topActivity(phone) !== MAIN_ACTIVITY && topActivity(phone) !== "");
        phone.sh("input keyevent KEYCODE_BACK");
        await until("the app again", () => topActivity(phone) === MAIN_ACTIVITY);
      }
      await page.tap("label:has(#plugin-file)");
      await until("the picker (third time)", () => topActivity(phone) !== MAIN_ACTIVITY && topActivity(phone) !== "");
      const file = await until("test.bacnetio-plugin.html in the picker", () => nativeControl(phone, "test.bacnetio-plugin"));
      phone.sh(`input tap ${file.x} ${file.y}`);
      const installed = await page.until("the plugin installed", async () => {
        const answer = await fetch("/api/plugins").then((reply) => reply.json());
        return JSON.stringify(answer).includes("Test plugin");
      });
      return installed ? "installed" : "";
    },
  },
  {
    name: "the print dialog opens and the print view stays",
    async run({ phone, page: connect }) {
      await openDevice({ page: connect });
      const page = await connect();
      await page.tap("button[data-act=export-menu]");
      await page.tap("[data-act=print-open]");
      await page.tap("[data-act=print-now]");
      const dialog = await until("the print dialog", () => /print/i.test(topActivity(phone)) && topActivity(phone));
      phone.sh("input keyevent KEYCODE_BACK");
      await until("the app again", () => topActivity(phone) === MAIN_ACTIVITY);
      if (!await page.evaluate(() => !!document.querySelector(".print-page"))) throw new Error("the page was loaded anew");
      return dialog;
    },
  },
  {
    name: "Stop ends bacnetio and closes the page, opening starts it on the same port",
    async run(app) {
      await stopApp(app);
      await until("bacnetio to end", async () => !await app.apiUp(), 15);
      await until("the page to close", () => topActivity(app.phone) !== MAIN_ACTIVITY, 15);
      await startApp(app);
    },
  },
  {
    name: "opening at once after Stop starts bacnetio on the same port",
    async run(app) {
      await stopApp(app);
      app.phone.sh(`am start -n ${MAIN_ACTIVITY}`);
      await until("bacnetio to answer on its port", app.apiUp, 60);
    },
  },
  {
    name: "the process killed, opened again",
    async run(app) {
      app.phone.sh(`kill -9 ${app.phone.sh(`pidof ${PACKAGE}`).split(/\s+/)[0]}`);
      await startApp(app);
    },
  },
  {
    name: "bacnetio answers with the screen off",
    async run({ phone, apiUp }) {
      phone.sh("input keyevent KEYCODE_HOME");
      phone.sh("input keyevent KEYCODE_SLEEP");
      await until("the screen off", () => /mWakefulness=Asleep/.test(phone.sh("dumpsys power")));
      // staying awake is the point: look at it for a few seconds
      for (let look = 0; look < 5; look++) {
        if (!await apiUp()) throw new Error("bacnetio stopped answering with the screen off");
        await sleep(1000);
      }
      phone.sh("input keyevent KEYCODE_WAKEUP; wm dismiss-keyguard");
      phone.sh(`am start -n ${MAIN_ACTIVITY}`);
      await until("the app in front", () => topActivity(phone) === MAIN_ACTIVITY);
    },
  },
  {
    name: "no FATAL EXCEPTION in the log",
    async run({ phone }) {
      // Android's own uiautomator, which this check uses to see the system's dialogs, can crash too
      const fatal = phone.sh("logcat -d").split("\n").filter((line) => /FATAL EXCEPTION(?!: UiAutomation)/.test(line));
      if (fatal.length) throw new Error(fatal.slice(0, 3).join("\n"));
    },
  },
];
