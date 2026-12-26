---
name: release
description: "Publish a bacnetio release (version, changelog date, tag, release notes, checking the files) only when the maintainer explicitly asks for that release in the current conversation (\"mach 0.1.3\", \"neues Release\", \"jo machen wir so\" to the question whether to release). A release is public and cannot be taken back."
disable-model-invocation: true
---

# A bacnetio release

Only on the maintainer's explicit word in this conversation (AGENTS.md). A `v*` tag builds and
publishes for everyone; ask first when anything is unclear.

## Before

- Every pull request meant for it is merged (skill pull-request), `main` is green.
- Read `CHANGELOG.md` "Unreleased" against the merged pull requests: every user-facing change is
  there, in English, under Changed or Fixed (Added for new features).
- Bump by semver: patch for fixes only, minor for new functions, major when something breaks.

## A pre-release (beta)

For something not yet tried on a real plant. Only on the maintainer's explicit word, as every
release. The steps below, with these differences:

- `Cargo.toml`: `version = "X.Y.Z-beta.N"`; branch, tag and title carry the same suffix.
- `CHANGELOG.md`: `## Unreleased` becomes `## vX.Y.Z-beta.N (DD.MM.YYYY)`.
- A tag with a hyphen is published as a pre-release (`build.yml`): never "Latest", so the download
  page and the update check keep offering the last full release, and nobody on it is told of the
  beta. A running beta is told of the full release of its numbers, not of a later beta.
- Android takes the numbers as its version code, so a later beta and the full release install over
  the beta.
- After publishing check `gh release view vX.Y.Z-beta.N --json isPrerelease`: it must be `true`.
- For the full release set `X.Y.Z`, and fold the beta sections of the changelog into
  `## vX.Y.Z`: who comes from the last full release reads everything there.

## Steps

0. Before the branch: check the Android app in the emulator, `node tests/android/run.mjs <apk>` (see
   `tests/android/README.md`; not in CI). Build the APK with `android/gradlew assembleDebug`; every
   line must be green, otherwise no release.
1. Branch `release-vX.Y.Z` from `origin/main`:
   - `Cargo.toml`: `version = "X.Y.Z"`; `cargo build` updates `Cargo.lock`. The Android version
     follows from it (`android/app/build.gradle.kts`).
   - `CHANGELOG.md`: `## Unreleased` becomes `## vX.Y.Z (DD.MM.YYYY)`, today's date.
   - Commit "Prepare release vX.Y.Z", pull request with the same title, wait for green CI, merge on
     the maintainer's OK.
2. Tag on the merged `main`:
   ```sh
   git fetch && git switch main && git merge --ff-only origin/main
   grep -m1 '^version' Cargo.toml          # must say X.Y.Z
   git tag vX.Y.Z && git push origin vX.Y.Z
   ```
3. Wait for the run of the tag (`gh run list --branch vX.Y.Z`). The `release` job needs `build`,
   `android` and `plugins`; a red browser test there does not stop it but must be green again
   (read the log, `gh run rerun <id> --failed` only for a known browser flake).
4. Release notes from the changelog section:
   ```sh
   awk '/^## vX.Y.Z/{on=1;next} /^## v/{on=0} on' CHANGELOG.md > <scratchpad>/notes.md
   gh release edit vX.Y.Z --notes-file <scratchpad>/notes.md
   ```
5. Check the files: `gh release view vX.Y.Z --json assets -q '.assets[].name'`: the Windows exe,
   the Linux program, the Android APK and `SHA256SUMS`.

## After

Tell the maintainer in German: the link, what is new in three lines, how to update (close
bacnetio, start the new exe; on Android a release APK installs over the last release APK, as all are
signed with the fixed key since v0.5.1; one from v0.5.0 or older, or a test APK, needs uninstalling
first, after saving the sites to a file), and what was not tested on real devices.
