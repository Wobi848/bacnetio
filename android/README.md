# bacnetio for Android

The BACnet browser on a phone or tablet in the plant's Wi-Fi.

## Install

Copy `app-debug.apk` to the phone, open it and allow installing from this source.

## How it works

- The app ships bacnetio itself (Rust, built for `aarch64-linux-android`) as `libbacnetio.so` and
  runs it as a separate process in a foreground service, so recordings keep running with the
  screen off. The UI is the normal web UI in a WebView (`http://127.0.0.1:8081`).
- The service holds a Wi-Fi multicast lock: without it Android drops broadcast packets, and
  devices answering Who-Is by broadcast would not be found. Asking each address directly works
  either way.
- Exports are saved to Downloads. A file made in the page has a `blob:` address the app cannot load, so
  it asks the page for the content (`web/download.js`, `bacnetioTakeFile`).
- The page's file fields open Android's file picker, *Print* its print dialog (`MainActivity.kt`).
- A crash of bacnetio does not take the app down, the service
  starts it again. The log is `bacnetio.log` in the app data.

## Check in the emulator

`node tests/android/run.mjs <apk>` installs an APK on a virtual phone of its own and checks start, a
device, the file picker, exports, printing, Back, Stop, a killed process and the screen off. Not
in CI; see [tests/android/README.md](../tests/android/README.md). Run it before a release.

## Build

Needs the Android SDK with NDK 28.2 and the Rust target `aarch64-linux-android`
(`rustup target add aarch64-linux-android`).

```sh
cd android
ANDROID_HOME=/usr/lib/android-sdk ./gradlew assembleDebug
```

A release is `assembleRelease`, signed with the project's fixed key so that each version installs
over the last: CI takes it from the secrets `ANDROID_KEYSTORE_BASE64`, `ANDROID_KEYSTORE_PASSWORD`
and `ANDROID_KEY_ALIAS`; a local build from the variables `BACNETIO_KEYSTORE` (the file),
`BACNETIO_KEYSTORE_PASSWORD` and `BACNETIO_KEY_ALIAS`. The key never enters the repo. A debug APK
is signed with another key and does not install over a release.

`build-core.sh` builds the Rust part. bacnet-transport 0.15.0 does not compile for Android
(`ipi6_ifindex` is `i32` in Android's libc), so the script builds from a copy of the sources with
a patched copy of that crate; the repository and `Cargo.lock` stay untouched. Drop the patch once
the crate is fixed upstream.
