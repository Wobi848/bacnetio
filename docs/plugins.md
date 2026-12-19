# Writing a BACnetIO plugin

A plugin adds a page to BACnetIO: a check, a report, a view of its own. It reads what BACnetIO
reads and can mark devices and objects in BACnetIO's lists. It cannot write to the plant, reach
BACnetIO's server or the user's files. Why it is built this way: `concept-plugins.md`.

## The file

A plugin is **one file**, in one of two forms:

- a **package** `something.bacnetio-plugin`: a ZIP archive with `manifest.json` at its top, the page
  and any scripts, styles, pictures, fonts and data beside it (why: `concept-plugin-package.md`);
- a **single page** `something.bacnetio-plugin.html`, with its script, style and data inside. The
  simplest start for a small plugin.

### A package

```
check.bacnetio-plugin          (ZIP)
├── manifest.json              the description
├── index.html                 the page BACnetIO opens (the entry)
├── page.js  rules.js          loaded by the page as usual: <script src="rules.js"></script>
├── texts/de.json              data, read with ask("file", "texts/de.json")
└── icon.svg  LICENSE.txt      pictures, fonts, notes
```

`manifest.json`:

```json
{ "id": "check", "name": "Site check", "version": "1.0.0", "api": 1,
  "description": "Checks the devices of a site against the owner's rules",
  "entry": "index.html" }
```

Zip the content of the plugin's folder with any ZIP program (not the folder itself: `manifest.json`
must be at the top) and rename the `.zip` to `.bacnetio-plugin`. The page loads the other files by
their path beside it, as on any web page (relative paths such as `rules.js` or `./word.js`, not
`/rules.js`); files from elsewhere are blocked. BACnetIO serves them under a key that changes with
every start, so no other web page can read them: never write that address into the plugin.

BACnetIO checks the package whole before it keeps anything, and refuses it in words when:

| Check | Refused with |
|---|---|
| `manifest.json` at the top | *not a BACnetIO plugin: manifest.json is missing* |
| the manifest follows the rules below, the entry is an `.html` file in the package | what is wrong with it |
| an `icon`, if named, is an `.svg` file of the package of at most 32 KB | *the plugin's icon …* |
| every path stays inside: no `..`, no absolute path, no drive letter, no `\`, no links | *the package holds a path outside itself: …* |
| at most 8 MB packed, 32 MB unpacked, 500 files | *the package is too large: …* |
| only `html`, `js`, `css`, `json`, `svg`, `png`, `jpg`, `jpeg`, `webp`, `woff2`, `txt`, `md`, `csv` | *a file of this type is not allowed: …* |

### A single page

The page carries its description exactly like this, as the first such script in the file:

```html
<script type="application/json" id="bacnetio-plugin">
{ "id": "check", "name": "Site check", "version": "1.0.0", "api": 1,
  "description": "Checks the devices of a site against the owner's rules" }
</script>
```

The page may not load anything from elsewhere. BACnetIO keeps it as the entry `index.html` of the
plugin's folder.

### The description

| Field | Rule |
|---|---|
| `id` | up to 40 small letters, digits and dashes; a second plugin with the same id replaces it |
| `name` | 1 to 60 characters, shown in the navigation pane and on marks |
| `version` | 1 to 20 characters, shown in the settings |
| `api` | `1`, the plugin API below |
| `description` | up to 300 characters, optional |
| `entry` | a package's page, `index.html` when not given; not used in a single page |
| `icon` | optional, a package only: the path of an `.svg` file in the package, at most 32 KB; without it, and in a single page, the puzzle piece shows |

#### The icon

BACnetIO shows the icon beside the plugin's name in the navigation pane and in *Settings →
Extensions*, as large as its own icons (18 px). It does not show the picture as it is: it uses the
file as a stencil and paints it in the colour of the text around it, so the icon follows light and
dark, the current entry and the other states. Draw it for that:

- **One colour**: only the shape counts, the file's own colours are not shown. Whatever is drawn
  (fill or stroke, any colour) becomes the text colour; what is transparent stays empty.
- `viewBox="0 0 24 24"`, strokes about `1.8` wide with round ends and joins to match BACnetIO's
  own icons, no text (fonts are not available).
- The file is never put into BACnetIO's page: a script in it or a reference to something outside
  does nothing. If the file cannot be loaded as a picture, the puzzle piece shows.

At install the file must be in the package, end in `.svg` and be at most 32 KB, else the package is
refused (*the plugin's icon … is missing in the package*, *… must be an .svg file*, *… is larger
than 32 KB*). `icon` is an addition to API 1, which stays `1`: an older BACnetIO does not know the
field and ignores it (it does not refuse unknown fields), so the same package runs there with the
puzzle piece, and plugins without the field load unchanged.

The user installs it under *Settings → Extensions → Install extension …*. Once on, it has an
entry in the navigation pane, and its page fills the work area. The page keeps running while the user is
elsewhere in BACnetIO, until the plugin is switched off.

## Asking BACnetIO

The page runs in a sandboxed frame and talks to BACnetIO by messages. Copy this into the plugin:

```js
let next = 0;
const waiting = new Map();
addEventListener("message", (event) => {
  if (event.source !== parent) return;
  const { call, result, error } = event.data ?? {};
  const asked = waiting.get(call);
  if (!asked) return;
  waiting.delete(call);
  if (error) asked.reject(new Error(error));
  else asked.resolve(result);
});
const ask = (method, ...args) => new Promise((resolve, reject) => {
  const call = ++next;
  waiting.set(call, { resolve, reject });
  parent.postMessage({ call, method, args }, "*");
});
```

Then, for example, `const devices = await ask("devices");`.

## Plugin API, version 1

| Question | Answer |
|---|---|
| `ask("context")` | `{ plugin, version, language, dark, tokens, device }`: the interface language (`en`, `de`, …), whether the dark look is on, BACnetIO's colours as CSS values (`tokens["--accent"]`, …), the device open in *Devices* or `null` |
| `ask("devices")` | the devices of the last search or the open site: `instance`, `name`, `address`, `network`, `mac`, `vendor`, `model` |
| `ask("objects", device)` | reads the device's object list with names and values, as the point list does: `type`, `instance`, `name`, `description`, `value`, `units`, `status`, `state_texts`, `error` |
| `ask("properties", device, type, instance)` | all properties of one object, as the details show them: `property` ("present-value"), `value` in words, `error`, `data_type`, and `items` for lists |
| `ask("load")` | the plugin's own store, or `null` |
| `ask("save", data)` | keeps `data` (JSON, up to 1 MB) in the plugin's store, in BACnetIO's data folder |
| `ask("download", name, text)` | hands the user a file, such as a report as CSV |
| `ask("mark", marks)` | replaces the plugin's marks; answers how many it took (see below) |
| `ask("file", path)` | the text of a file of the plugin's own package, such as `"texts/de.json"` (a path inside it, no `..`); for a single page only `index.html` and `manifest.json`. BACnetIO 0.4.0 and older answer `unknown question` |
| `ask("priorities", names)` | names the priorities, such as a standard's use of them: `{ "7": "Manual on site", "16": "Automatic mode" }`, keys 1 to 16, up to 24 characters each, in the interface's language. BACnetIO shows them under the numbers of the priority grid and in the choice of priority when writing, before BACnet's own names; replaces the plugin's names given before. Answers how many it took. BACnetIO before 0.1.3 answers `unknown question` |

Reading goes through BACnetIO's own queue, so a slow network (MS/TP behind a router) is not
flooded: ask one device after the other.

BACnetIO also tells the plugin when something changed, as a message without `call`:
`{ event: "devices" }` when the devices to ask for change (a search found more, another site was
opened). Ask `devices` again then. The listener above passes over it until the plugin looks for it:

```js
addEventListener("message", (event) => {
  if (event.source === parent && event.data?.event === "devices") showDevices();
});
```

A question BACnetIO does not answer fails with `unknown question …`. There is no question that
writes to the plant, and there will not be one in version 1.

### Marks

```js
await ask("mark", [
  { device: 1001, text: "Protocol revision 14 or newer required" },
  { device: 1001, type: 0, instance: 2, text: "No unit" },
]);
```

A mark without `type` and `instance` belongs to the device. BACnetIO shows a small badge beside
the device in the device list and the tree, and beside the object in the point list; the text
shows on hover. The badge says the plugin's name, or `label` when the mark gives one (up to 16
characters, such as `"Check ✓"`); `state` `"ok"` makes it green, `"bad"` red, none leaves it
neutral. Each call replaces all marks of the plugin; `[]` clears
them. Switching the plugin off or removing it takes its marks away.

### Looking like BACnetIO

Set the page's colours from `context.tokens`, for example:

```js
const { tokens } = await ask("context");
for (const [name, value] of Object.entries(tokens)) document.documentElement.style.setProperty(name, value);
```

and use `var(--text)`, `var(--bg)`, `var(--accent)` in the style.

## What a plugin cannot do

- write to devices, give commands, release values;
- send requests anywhere (`fetch` and the like are blocked by the page's policy);
- read BACnetIO's page, its settings or other plugins' stores;
- open windows or navigate BACnetIO.
