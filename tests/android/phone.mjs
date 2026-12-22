// The virtual phone: its own folder, its own adb server, started without a window. Nothing of the
// person's own phones, emulators or ~/.android is used or changed.

import { spawn, spawnSync, execFileSync } from "node:child_process";
import fs from "node:fs";
import net from "node:net";
import os from "node:os";
import path from "node:path";

export const PACKAGE = "io.github.wobi848.bacnetio";
/** The BACnet port of the simulator, and of the app until its search settings say another. */
export const USUAL_BACNET_PORT = 47808;
export const sleep = (ms) => new Promise((done) => setTimeout(done, ms));

/** Something the machine lacks: the run ends with exit code 2 and says what to install. */
export class Missing extends Error {}

const exeOnPath = (name) => (process.env.PATH || "").split(path.delimiter).map((dir) => path.join(dir, name)).find((file) => fs.existsSync(file));

/** The first of the candidates that exists, else the one found on the PATH. */
const tool = (name, ...candidates) => candidates.find((file) => file && fs.existsSync(file)) || exeOnPath(name);

const IMAGE_TAGS = ["google_apis", "default", "google_apis_playstore"];

/** The newest x86_64 system image for a phone ("system-images;android-35;google_apis;x86_64"). */
function findImage(sdk) {
  if (process.env.BACNETIO_TEST_ANDROID_IMAGE) return process.env.BACNETIO_TEST_ANDROID_IMAGE;
  const root = path.join(sdk, "system-images");
  const found = [];
  for (const level of fs.existsSync(root) ? fs.readdirSync(root) : []) {
    for (const tag of IMAGE_TAGS) {
      if (fs.existsSync(path.join(root, level, tag, "x86_64"))) found.push({ level, tag });
    }
  }
  const number = (level) => Number(level.match(/^android-(\d+)/)?.[1] ?? 0);
  found.sort((a, b) => number(b.level) - number(a.level) || IMAGE_TAGS.indexOf(a.tag) - IMAGE_TAGS.indexOf(b.tag));
  return found[0] && `system-images;${found[0].level};${found[0].tag};x86_64`;
}

/** Looks for everything the phone needs and names all that is missing at once. */
export function findTools() {
  const sdk = process.env.ANDROID_HOME || process.env.ANDROID_SDK_ROOT || "";
  const missing = [];
  const adb = tool("adb", path.join(sdk, "platform-tools/adb"));
  const emulator = tool("emulator", path.join(sdk, "emulator/emulator"));
  const avdmanager = tool("avdmanager", path.join(sdk, "cmdline-tools/latest/bin/avdmanager"));
  if (!adb) missing.push("adb (Android platform-tools): put it on the PATH or set ANDROID_HOME");
  if (!emulator) missing.push("the Android emulator: install the SDK package \"emulator\", and set ANDROID_HOME to the SDK");
  if (!avdmanager) missing.push("avdmanager (SDK package \"cmdline-tools;latest\", and a Java runtime)");
  const image = sdk && findImage(sdk);
  if (!image) missing.push("an x86_64 system image of a phone: sdkmanager \"system-images;android-35;google_apis;x86_64\" (or name one in BACNETIO_TEST_ANDROID_IMAGE)");
  if (os.arch() !== "x64") missing.push("an x86_64 computer: the app's arm64 code runs in the x86_64 image through its translation layer");
  if (process.platform === "linux") {
    try {
      fs.accessSync("/dev/kvm", fs.constants.R_OK | fs.constants.W_OK);
    } catch {
      missing.push("KVM: /dev/kvm is missing or not writable for you (enable virtualisation, add yourself to the group kvm)");
    }
  }
  return { tools: { sdk, adb, emulator, avdmanager, image }, missing };
}

async function freePort(from, step = 1) {
  for (let port = from; port < from + 400; port += step) {
    const free = await new Promise((done) => {
      const probe = net.createServer().once("error", () => done(false)).listen(port, "127.0.0.1", () => probe.close(() => done(true)));
    });
    if (free) return port;
  }
  throw new Error(`no free port from ${from}`);
}

/**
 * Makes the phone in `work`, boots it and returns what the checks use. `stop()` ends it and the
 * adb server; the caller removes `work`.
 */
export async function startPhone(tools, work) {
  // adb finds emulators on the ports 5555 to 5585; the person's own start at 5554
  const consolePort = await freePort(5556, 2);
  const adbPort = await freePort(15037);
  const serial = `emulator-${consolePort}`;
  // ANDROID_SERIAL would send adb's commands to another device
  const env = { ...process.env, ANDROID_SERIAL: "", ANDROID_SDK_ROOT: tools.sdk, ANDROID_HOME: tools.sdk, ANDROID_AVD_HOME: path.join(work, "avd"), ANDROID_USER_HOME: path.join(work, "user"), ANDROID_ADB_SERVER_PORT: String(adbPort) };
  fs.mkdirSync(env.ANDROID_AVD_HOME, { recursive: true });
  fs.mkdirSync(env.ANDROID_USER_HOME, { recursive: true });

  const made = spawnSync(tools.avdmanager, ["create", "avd", "--force", "-n", "bacnetio-test", "-k", tools.image, "-d", "pixel_6"], { env, input: "no\n", encoding: "utf8" });
  if (made.status !== 0) throw new Missing(`avdmanager could not make the phone (${tools.image}): ${made.error?.message || made.stderr || made.stdout}`.trim());

  const log = path.join(work, "emulator.log");
  spawnSync(tools.adb, ["start-server"], { env });
  const logFile = fs.openSync(log, "w");
  const flags = ["-avd", "bacnetio-test", "-port", String(consolePort), "-no-window", "-no-audio", "-no-snapshot", "-no-boot-anim", "-wipe-data", "-gpu", "swiftshader_indirect"];
  // detached: its own process group, so that the emulator and its qemu end together
  const emulator = spawn(tools.emulator, flags, { env, detached: true, stdio: ["ignore", logFile, logFile] });
  let exited = false;
  emulator.once("exit", () => { exited = true; });

  const adb = (...args) => execFileSync(tools.adb, ["-s", serial, ...args], { env, maxBuffer: 1e8, stdio: ["ignore", "pipe", "pipe"] });
  const sh = (command) => adb("shell", command).toString().trim();
  const tryAdb = (...args) => {
    try {
      return adb(...args).toString().trim();
    } catch {
      return "";
    }
  };
  const phone = { serial, adb, sh, tryAdb, log, env };

  phone.stop = async () => {
    if (!exited) {
      tryAdb("emu", "kill");
      for (let wait = 0; wait < 60 && !exited; wait++) await sleep(250);
    }
    if (!exited) {
      try { process.kill(-emulator.pid, "SIGKILL"); } catch { /* already gone */ }
    }
    spawnSync(tools.adb, ["kill-server"], { env });
  };
  // last resort when the program ends without the chance to wait
  phone.killNow = () => {
    try { process.kill(-emulator.pid, "SIGKILL"); } catch { /* already gone */ }
    spawnSync(tools.adb, ["kill-server"], { env });
  };

  /** Waits until Android has started, then makes it quiet and steady for touches. */
  phone.boot = async () => {
    const end = Date.now() + 5 * 60_000;
    while (tryAdb("shell", "getprop", "sys.boot_completed") !== "1") {
      if (exited) throw new Error(`the emulator ended while starting:\n${fs.readFileSync(log, "utf8").split("\n").slice(-15).join("\n")}`);
      if (Date.now() > end) throw new Error("the phone did not start within 5 minutes");
      await sleep(1000);
    }
    // the kill of the app's process and the start of its service need the shell as root, which a
    // phone of the kind "google_apis" allows
    spawnSync(tools.adb, ["-s", serial, "root"], { env });
    await sleep(1000);
    spawnSync(tools.adb, ["-s", serial, "wait-for-device"], { env });
    if (sh("id -u") !== "0") throw new Missing("a system image where adb may run as root (\"google_apis\", not \"google_apis_playstore\")");
    // never a physical phone: only an emulator answers "1" here
    if (sh("getprop ro.kernel.qemu") !== "1") throw new Error(`${serial} is not an emulator, refusing to touch it`);
    for (let attempt = 0; !/package:/.test(tryAdb("shell", "pm", "path", "android")); attempt++) {
      if (attempt > 120) throw new Error("the package manager did not come up");
      await sleep(500);
    }
    for (const scale of ["window_animation_scale", "transition_animation_scale", "animator_duration_scale"]) sh(`settings put global ${scale} 0`);
    // the emulator names its mobile data eth0; with it off bacnetio chooses Wi-Fi
    sh("svc data disable");
    sh("svc power stayon true");
    sh("input keyevent KEYCODE_WAKEUP; wm dismiss-keyguard");
  };
  return phone;
}
