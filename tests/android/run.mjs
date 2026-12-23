// The check of the Android app on a virtual phone. Not part of CI; run it before a release.
//
//   (cd android && ANDROID_HOME=/usr/lib/android-sdk ./gradlew assembleDebug)
//   cargo build --example simulated_plant
//   node tests/android/run.mjs android/app/build/outputs/apk/debug/app-debug.apk
//   node tests/android/run.mjs <apk> files        only checks with "files" in their name
//
// See README.md in this folder.

import { spawn } from "node:child_process";
import dgram from "node:dgram";
import fs from "node:fs";
import http from "node:http";
import os from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";

const here = path.dirname(fileURLToPath(import.meta.url));
const root = path.resolve(here, "../..");

// Node's own WebSocket reads the page: on by default from Node 22, behind a flag in 20.10 to 21
if (typeof WebSocket === "undefined" && !process.execArgv.includes("--experimental-websocket")) {
  const [major, minor] = process.versions.node.split(".").map(Number);
  if (major < 20 || (major === 20 && minor < 10)) {
    console.error(`Node ${process.versions.node} has no WebSocket: use Node 22 or newer (20.10 and 21 work with --experimental-websocket)`);
    process.exit(2);
  }
  const again = spawn(process.execPath, ["--experimental-websocket", "--no-warnings", ...process.argv.slice(1)], { stdio: "inherit" });
  for (const signal of ["SIGINT", "SIGTERM", "SIGHUP"]) process.on(signal, () => again.kill(signal));
  again.once("exit", (code) => process.exit(code ?? 1));
  await new Promise(() => {});
}

const { Missing, PACKAGE, USUAL_BACNET_PORT, findTools, startPhone } = await import("./phone.mjs");
const { openPage } = await import("./page.mjs");
const { CHECKS } = await import("./checks.mjs");

const apk = process.argv[2] && path.resolve(process.argv[2]);
const filter = process.argv[3] || "";
const SIMULATOR = path.join(root, `target/debug/examples/simulated_plant${process.platform === "win32" ? ".exe" : ""}`);
const APP_PORT = 8081;
const FIXTURE = path.join(root, "tests/ui/fixtures/test.bacnetio-plugin.html");

if (!apk || !fs.existsSync(apk)) {
  console.error("usage: node tests/android/run.mjs <apk> [part of a check's name]\n  the APK comes from: cd android && ANDROID_HOME=<sdk> ./gradlew assembleDebug");
  process.exit(2);
}

const { tools, missing } = findTools();
if (typeof WebSocket === "undefined") missing.push("a Node with WebSocket (Node 22 or newer)");
if (!fs.existsSync(SIMULATOR)) missing.push(`${SIMULATOR}: run cargo build --example simulated_plant first`);
// bacnetio on the phone asks 10.0.2.2, which is this computer's own loopback. The usual port
// when it is free; otherwise (another BACnet program or simulator runs) another one, which the
// checks enter in the app's search settings.
const bacnetPort = await new Promise((done) => {
  const probe = dgram.createSocket("udp4");
  probe.once("error", () => probe.close(() => done(0)));
  probe.bind(USUAL_BACNET_PORT, "127.0.0.1", () => probe.close(() => done(USUAL_BACNET_PORT)));
}).then((port) => port || new Promise((done) => {
  const probe = dgram.createSocket("udp4");
  probe.bind(0, "127.0.0.1", () => { const { port } = probe.address(); probe.close(() => done(port)); });
}));
if (missing.length) {
  console.error(`The check cannot run, missing:\n${missing.map((item) => `  - ${item}`).join("\n")}\nNothing is installed by this check.`);
  process.exit(2);
}

const work = fs.mkdtempSync(path.join(os.tmpdir(), "bacnetio-android-"));
let phone = null;
let simulator = null;
let cleaning = null;

/** Ends and removes everything this run started; also after a failure or Ctrl+C. */
function cleanUp() {
  cleaning ??= (async () => {
    simulator?.kill();
    await phone?.stop();
    fs.rmSync(work, { recursive: true, force: true });
  })();
  return cleaning;
}
for (const signal of ["SIGINT", "SIGTERM", "SIGHUP"]) {
  process.on(signal, () => cleanUp().finally(() => process.exit(130)));
}
// the last way out, when the program ends without the chance to wait
process.on("exit", () => {
  phone?.killNow();
  simulator?.kill();
  fs.rmSync(work, { recursive: true, force: true });
});

let failed = 0;
let exitCode = 1;
try {
  simulator = spawn(SIMULATOR, ["127.0.0.1", String(bacnetPort)], { stdio: "ignore" });
  console.log("making and starting the virtual phone (a few minutes the first time)...");
  phone = await startPhone(tools, work);
  await phone.boot();

  const apkInfo = phone.adb("install", "-r", "-t", apk).toString();
  if (!/Success/.test(apkInfo)) throw new Error(`the APK did not install: ${apkInfo}`);
  phone.sh(`pm grant ${PACKAGE} android.permission.POST_NOTIFICATIONS`);
  // a copy, so of today: adb keeps a file's date, and the picker lists only the last 45 days
  const fresh = path.join(work, path.basename(FIXTURE));
  fs.copyFileSync(FIXTURE, fresh);
  phone.adb("push", fresh, "/sdcard/Download/");
  phone.sh("logcat -c");

  // the app's own address on this computer, to read its API
  const apiBase = `http://127.0.0.1:${phone.adb("forward", "tcp:0", `tcp:${APP_PORT}`).toString().trim()}`;
  // with the Host the app expects: it refuses another name of itself
  const apiUp = () => new Promise((done) => {
    const ask = http.get(`${apiBase}/api/info`, { headers: { host: `127.0.0.1:${APP_PORT}` }, timeout: 2000 }, (reply) => { reply.resume(); done(reply.statusCode === 200); });
    ask.on("error", () => done(false)).on("timeout", () => { ask.destroy(); done(false); });
  });

  let page = null;
  const app = {
    phone,
    apiUp,
    bacnetPort,
    async page() {
      page ??= await openPage(phone);
      return page;
    },
  };

  let number = 0;
  for (const check of CHECKS.filter((candidate) => candidate.name.includes(filter))) {
    number++;
    const started = Date.now();
    try {
      const note = await check.run(app);
      console.log(`✓ ${check.name} (${((Date.now() - started) / 1000).toFixed(1)} s)${note ? ` — ${note}` : ""}`);
    } catch (error) {
      failed++;
      console.log(`✗ ${check.name}\n    ${String(error.message || error).split("\n").slice(0, 6).join("\n    ")}`);
      const picture = path.join(os.tmpdir(), `bacnetio-android-${number}.png`);
      try {
        fs.writeFileSync(picture, phone.adb("exec-out", "screencap", "-p"));
        console.log(`    screenshot: ${picture}`);
      } catch {
        // the phone may be gone; the failure above is what counts
      }
    } finally {
      // the app may have been restarted: the next check connects anew
      page?.close();
      page = null;
    }
  }
  console.log(failed ? `\n${failed} of ${number} checks failed` : `\nall ${number} checks passed`);
} catch (error) {
  failed++;
  if (error instanceof Missing) exitCode = 2;
  console.error(`The check stopped: ${error.message}`);
} finally {
  await cleanUp();
}
process.exit(failed ? exitCode : 0);
