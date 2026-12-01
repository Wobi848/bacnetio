// A plugin asks for a file of its own package; nothing it names may lead out of its folder.

import { test } from "node:test";
import assert from "node:assert/strict";

globalThis.document = { documentElement: {} };
const { pluginFileUrl } = await import("../../web/api.js");

const check = { id: "check", files: "/api/plugins/check/files/0123abcd/" };

test("a plugin's file is asked for inside its own folder", () => {
  assert.equal(pluginFileUrl(check, "index.html"), "/api/plugins/check/files/0123abcd/index.html");
  assert.equal(pluginFileUrl(check, "texts/de.json"), "/api/plugins/check/files/0123abcd/texts/de.json");
  // encoded as it is: the browser cannot read a part of it as a step up
  assert.equal(pluginFileUrl(check, "%2e%2e/info"), "/api/plugins/check/files/0123abcd/%252e%252e/info");
  assert.equal(pluginFileUrl(check, "a?b#c.json"), "/api/plugins/check/files/0123abcd/a%3Fb%23c.json");
});

test("a path out of the folder is refused before it is asked", () => {
  for (const path of ["../../info", "texts/../../../api/log", "/api/info", "./a.json", "a//b.json", ""]) {
    assert.throws(() => pluginFileUrl(check, path), /not a file of the plugin/, path);
  }
});
