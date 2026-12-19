# Concept: plugins as a package

Status: approved on 1 December 2026, built in bacnetio (steps 1 to 4 below). Decided with the recommendations: the ending `.bacnetio-plugin` with a ZIP
inside; no signing for now; the single HTML file stays. Extends
[concept-plugins.md](concept-plugins.md); plugin API 1 stays as it is.

## Why

The maintainer (1 December 2026): a plugin as one HTML file "ist nicht so geeignet. Man sollte da
irgendwie ein komprimiertes File da hochladen … das wird dann entpackt und die Files, die da drin
sind, werden … richtig installiert."

What we see today:

- A larger plugin is written as several files (page, scripts, rules, texts) and needs its own
  build script to glue them into one HTML file. Every plugin author would need such a script.
- Pictures and fonts must be inlined as `data:` URLs; a large table of rules must sit in a script.
- One file has no room for a licence, a changelog or a second page.

## Proposal

### The package

A plugin is **one file `name.bacnetio-plugin`**: a ZIP archive, still one file to pass on by mail or
USB stick.

```
check.bacnetio-plugin         (ZIP)
├── manifest.json             id, name, version, api, description, entry
├── index.html                the page (the "entry", index.html unless the manifest says otherwise)
├── page.js  rules.js  …      scripts, loaded by index.html as usual (<script src="rules.js">)
├── texts/de.json  …          data
├── icon.svg                  pictures, fonts
└── LICENSE.txt               notes, kept and served like the rest
```

`manifest.json` carries what the `<script id="bacnetio-plugin">` block carries today:

```json
{ "id": "check", "name": "Point check", "version": "1.0.0", "api": 1,
  "description": "Checks devices against a labelling guideline",
  "entry": "index.html" }
```

An author makes it with any ZIP program from the plugin's folder; no build script.

### Installing

Nothing changes for the user: **Settings → Extensions → Install extension …**, choose the file. The
choice takes `.bacnetio-plugin` and the old `.bacnetio-plugin.html`.

bacnetio checks the package before anything lands on disk, and refuses it in words if one check
fails:

| Check | Refused with |
|---|---|
| a ZIP with `manifest.json` at the top | *not a bacnetio plugin: manifest.json is missing* |
| manifest: id, name, version, an `api` bacnetio knows, the entry file present | as today for the HTML file |
| no path out of the folder (`../`, absolute, drive letters, links) | *the package holds a path outside itself: …* |
| an `icon`, if the manifest names one, is an `.svg` file in the package of at most 32 KB | *the plugin's icon … is missing in the package / must be an .svg file / is larger than 32 KB* |
| at most 8 MB packed, 32 MB unpacked, 500 files | *the package is too large: …* |
| only file types the page can use (html, js, css, json, svg, png, jpg, jpeg, webp, woff2, txt, md, csv) | *a file of this type is not allowed: …* |

Then it unpacks into `plugins/<id>/` in the data folder, first into a temporary folder that replaces
the old one in one step. So an update that fails leaves the old plugin working. Replacing asks first,
with the old and new version, as today.

### Running

As today: a sandboxed frame, scripts allowed, an opaque origin, plugin API 1 through `postMessage`.

- The entry is served at `/api/plugins/<id>/files/index.html`, the other files beside it, so
  `<script src="rules.js">` and `<img src="icon.svg">` work as on any web page.
- The page's policy allows scripts, styles, pictures and fonts **from its own folder only**, and
  still no requests (`connect-src 'none'`): a plugin cannot reach bacnetio's API or the internet,
  also not with `fetch`. Its data files are read through `<script>` or a small `files` question
  (see below).
- Only files of the installed plugin are served, only while it is on.

One addition to API 1, which old plugins do not notice:

| Question | Answer |
|---|---|
| `ask("file", path)` | the text of a file of the plugin's own package, such as `texts/de.json` |

### An icon of its own

`manifest.json` takes an optional `icon`, the path of an `.svg` in the package (a package only; a
single page keeps the puzzle piece). Plugin API stays `1`: the field is new, and `Manifest` in
earlier versions does not refuse unknown fields, so an older bacnetio ignores it.

- The navigation pane and *Settings → Extensions* show it at the size of the built-in icons as a CSS
  `mask-image` over `currentColor`: one colour in the text's colour, light and dark, current and
  hover as the built-in ones. The file is only a picture for the browser, never markup in
  bacnetio's page, so its scripts and outside references have no effect.
- The main page sets no content security policy, so none is widened. The file is served as the
  other files (token, `nosniff`, the folder policy), and also while the plugin is switched off, as
  the settings still list it then.
- Not loadable (a file that is no picture): the puzzle piece, decided in the page by trying the
  picture once.

### Old plugins

A `.bacnetio-plugin.html` installs and runs as before; bacnetio keeps it as `plugins/<id>/index.html`
with a manifest taken from its description block. Plugins already installed as
`plugins/<id>.bacnetio-plugin.html` are moved into that form at the first start, with their store and
their on/off state.

## Writing to plants

None. A package cannot do more than an HTML plugin: same sandbox, same read-only API.

## Functions and where they live on

| Function | Today | Afterwards | Test |
|---|---|---|---|
| install a plugin from a file | `.bacnetio-plugin.html` | also `.bacnetio-plugin` | `tests/ui` plugins test, a Rust test per refusal |
| replace after asking, with both versions | as today | the same | unchanged |
| switch on and off, remove | as today | removes the folder | unchanged, plus folder gone |
| the plugin's store | `plugins/<id>.store.json` | `plugins/<id>.store.json`, unchanged | unchanged |
| marks, priority names | API 1 | unchanged | unchanged |

`docs/concept.md` 3.3 gets the package beside the HTML file.

## Compatibility

- Old plugin files still install; installed ones are moved once and keep their store and state.
- Plugin API stays 1; `ask("file", path)` is an addition.
- `CHANGELOG.md`: Added, plugins as a package. `docs/plugins.md`: the package, the manifest, the
  checks, `ask("file", path)`. `docs/api.md`: `/api/plugins/{id}/files/{path}`; the install route takes a
  package.
- ZIP: the `zip` crate is already in the build (through `rust_xlsxwriter`, and in the tests); it
  moves from the dev-dependencies to the dependencies, with deflate only.

## Order of building

1. ✓ Server: read and check a package, unpack into `plugins/<id>/` in one step; Rust tests for every
   refusal (path out of the folder, too large, wrong type, no manifest).
2. ✓ Server: serve `files/{path}` with the folder policy; move installed HTML plugins once.
3. ✓ Web: the file choice takes both; the frame loads `files/<entry>`; `ask("file", path)` in the bridge.
   The test plugin in `tests/ui/fixtures/` as a package, the HTML one kept for the old way.
4. ✓ `docs/plugins.md`, `docs/api.md`, manual, CHANGELOG.

### What building it showed

- The frame's origin is opaque, so `'self'` in its policy matches nothing: the policy names the
  plugin's folder with the address the page was asked at (`http://127.0.0.1:8081/api/plugins/<id>/files/`).
- Firefox sends `Origin: null` when such a page loads its own scripts; fonts and module scripts are
  fetched with CORS. bacnetio lets `Origin: null` through only for reading `/api/plugins/{id}/files/…`
  and answers those files with `Access-Control-Allow-Origin: *`; every other route still refuses it.
- A file without one of the allowed endings (such as `LICENSE`) is refused, as the table says; name
  it `LICENSE.txt`. A ZIP whose files sit in a folder of their own (`check/manifest.json`) is refused
  as without a manifest: zip the folder's content, not the folder.

## Decided

1. **File ending**: `.bacnetio-plugin` (a ZIP inside)? Recommendation: yes; renaming it to `.zip`
   shows what is inside.
2. **Signing**: plugins from someone else could carry a signature that bacnetio shows. Recommendation:
   not now; the sandbox already keeps a plugin from writing or reaching the network.
3. **The HTML form**: keep it for good, or only to install old files? Recommendation: keep it; a
   small plugin in one file stays the simplest start.
