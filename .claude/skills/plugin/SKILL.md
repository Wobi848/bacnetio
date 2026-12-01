---
name: plugin
description: "Write or change a bacnetio plugin (a *.bacnetio-plugin package or one *.bacnetio-plugin.html file, plugin API 1) such as a check against a standard, or change the plugin API itself. Use for checks, reports or views that are installed apart from bacnetio, or when the maintainer asks for an extension, an add-on or \"ein Plugin\"."
---

# bacnetio plugins

Read first: `docs/plugins.md` (for authors), `docs/concept-plugins.md` and
`docs/concept-plugin-package.md` (why it is built so).

## A plugin

- **A package** `<id>.bacnetio-plugin`: a ZIP of the plugin's folder content with `manifest.json`
  at the top (`id`, `name`, `version`, `api: 1`, optional `description` and `entry`), the page and
  its files beside it; only the file types in `docs/plugins.md`, nothing loaded from elsewhere, data
  read with `ask("file", path)`. No build step beyond zipping.
- **Or one HTML file** `<id>.bacnetio-plugin.html` with its script, style and data inside and its
  description as the first `<script type="application/json" id="bacnetio-plugin">`; for small ones.
- Plugins are kept and released apart from this repo, which holds none (6 November 2026); only the
  plugin API and its test plugins (`tests/ui/fixtures/test.bacnetio-plugin.html` and the package
  folder `tests/ui/fixtures/test-package/`) live here. Keep a plugin's logic in modules without I/O
  so `node --test` can test it.
- **A single file built from several modules puts them into one scope** (imports go, `export`
  goes): two files declaring the same top-level name break the plugin, and it shows nothing. Parse
  every built file in a test; give names that could clash an own prefix. A package needs no such
  build.
- It reads what bacnetio reads and marks devices and objects through the plugin API. It cannot
  write to the plant, reach bacnetio's server or the user's files; do not look for ways around
  that, and report any you find as a security bug.
- Its texts in the plugin (`texts.js`), in the interface's five languages like bacnetio's; French,
  Italian and Spanish are drafts that bacnetio shows only for review (`?lang=`) until someone from
  the trade has read them. A test checks that every language has every text with the same
  placeholders.
- Rules taken from a standard or recommendation: skill standards.
- Tests here: every question of the API through the test plugins in `tests/ui/34-plugins.test.mjs`;
  a new question gets a line in a test plugin and an assertion there.

## Changing the plugin API

A plugin API change is a concept change (skill concept): existing plugins with `api: 1` must keep
working, new abilities get a new field or a new API version, and `docs/plugins.md` changes in the
same pull request. Anything that would let a plugin write to a device needs the maintainer's
approval first.
