# Check of the Android app on a virtual phone

A repeatable version of the check by hand in the emulator: it found faults no other test saw (the
file picker did not open, files made in the page were not saved, opening after *Stop* did not start
bacnetio). **Not part of CI**: it needs the Android emulator and about two minutes. Run it before a
release (skill `release`) and after a change in `android/` or in what the page asks of the app
(`web/download.js`, `web/print.js`, `web/keys.js`).

```sh
(cd android && ANDROID_HOME=/usr/lib/android-sdk ./gradlew assembleDebug)
cargo build --example simulated_plant
ANDROID_HOME=/usr/lib/android-sdk node tests/android/run.mjs android/app/build/outputs/apk/debug/app-debug.apk
node tests/android/run.mjs <apk> print        # only checks with "print" in their name
```

One line per check, exit code 1 when one fails (2 when something is missing), and after a failure
a screenshot at `<temp folder>/bacnetio-android-<number of the check>.png`.

## What it does

- Makes its own virtual phone (Pixel 6, newest x86_64 system image of the SDK) in a temporary
  folder (`ANDROID_AVD_HOME`, `ANDROID_USER_HOME`), with its own adb server and an emulator port
  of its own. The person's own virtual phones and `~/.android` are never used or changed. It
  starts without a window and refuses any device that is not an emulator.
- Starts `examples/simulated_plant` on `127.0.0.1:47808` (the phone reaches it as `10.0.2.2`). When
  that port is taken it uses another one and enters it in the app's search settings.
- Ends and removes everything it started, also after a failure or Ctrl+C.
- Installs nothing: when emulator, system image, KVM, adb, Java or Node is missing it says so and
  stops. Never run it against a real plant: only the simulator is written to.

## What it checks

| Check | Fault it stands for |
| --- | --- |
| the app starts and shows its page | |
| a device opens by its address; its points are read | the emulator names mobile data `eth0`: it is switched off so that bacnetio chooses Wi-Fi |
| a value is written and released | |
| Back closes the details of a point | |
| the point list is exported as CSV | exports go to Downloads |
| a file made in the page is saved under its name | a `blob:` address the app could not load |
| the file picker opens again after a cancelled choice and installs `tests/ui/fixtures/test.bacnetio-plugin.html` | the picker did not open |
| the print dialog opens, the print view stays | |
| *Stop* ends bacnetio and closes the page; opening starts it on the same port, also at once | opening after *Stop* did not start bacnetio |
| the process killed, opened again | the service starts bacnetio again |
| bacnetio answers with the screen off | recordings go on |
| no `FATAL EXCEPTION` in logcat | |

The checks share one phone and run in this order; a failed first check makes the later ones fail
too, so read the first red line first.

## What it needs

- Linux or macOS on x86_64 with KVM (Linux: `/dev/kvm` writable for you).
- The Android SDK, `ANDROID_HOME` pointing to it (else `adb`, `emulator` and `avdmanager` must be on
  the `PATH`), with the packages `platform-tools`, `emulator`, `cmdline-tools;latest`, a Java
  runtime, and one system image **of the kind `google_apis`**, not `google_apis_playstore`:
  `sdkmanager "system-images;android-35;google_apis;x86_64"`. Only that kind allows adb as root, which the
  check needs to kill the app's process and to send *Stop* to its service, and then also opens the
  page's DevTools socket of a release APK. Another image: `BACNETIO_TEST_ANDROID_IMAGE`.
- Node 22 or newer. Node 20.10 to 21 have the WebSocket (it reads the page through the WebView's
  DevTools) only behind a flag: the runner starts itself again with `--experimental-websocket`.
  No npm package is needed.
- An APK, from `assembleDebug` or a release APK (a release shows what a release does, e.g. `gh release download vX.Y.Z -p '*.apk'`).
- `cargo build --example simulated_plant` done.

The app's code is arm64 only; the x86_64 image runs it through Android's translation layer, so the
check says nothing about speed or about a real phone's Wi-Fi.
