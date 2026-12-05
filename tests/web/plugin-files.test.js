// A plugin asks for a file of its own package; nothing it names may lead out of its folder.

import { test } from "node:test";
import assert from "node:assert/strict";

globalThis.document = { documentElement: {} };
const { pluginFileUrl } = await import("../../web/api.js");

const sample = { id: "sample", files: "/api/plugins/sample/files/0123abcd/" };

test("a plugin's file is asked for inside its own folder", () => {
  assert.equal(pluginFileUrl(sample, "index.html"), "/api/plugins/sample/files/0123abcd/index.html");
  assert.equal(pluginFileUrl(sample, "texts/de.json"), "/api/plugins/sample/files/0123abcd/texts/de.json");
  // encoded as it is: the browser cannot read a part of it as a step up
  assert.equal(pluginFileUrl(sample, "%2e%2e/info"), "/api/plugins/sample/files/0123abcd/%252e%252e/info");
  assert.equal(pluginFileUrl(sample, "a?b#c.json"), "/api/plugins/sample/files/0123abcd/a%3Fb%23c.json");
});

test("a path out of the folder is refused before it is asked", () => {
  for (const path of ["../../info", "texts/../../../api/log", "/api/info", "./a.json", "a//b.json", ""]) {
    assert.throws(() => pluginFileUrl(sample, path), /not a file of the plugin/, path);
  }
});
