// A plugin's icon is its own .svg as a CSS mask; its markup never enters the page.

import { test } from "node:test";
import assert from "node:assert/strict";

globalThis.document = { documentElement: {} };
const { pluginIconHtml, pluginTabsHtml } = await import("../../web/plugins.js");
const { withIcon } = await import("../../web/plugin-actions.js");

const url = "/api/plugins/sample/files/0123abcd/icon.svg";

test("a plugin with an icon shows it as a mask, not as markup", () => {
  const html = pluginIconHtml({ iconUrl: url });
  assert.match(html, /class="nav-i plugin-icon"/);
  assert.ok(html.includes(`--plugin-icon:url(&#39;${url}&#39;)`) || html.includes(`--plugin-icon:url('${url}')`), html);
  assert.ok(!html.includes("<svg"));
});

test("without an icon, or when it did not load, the puzzle piece shows", () => {
  assert.match(pluginIconHtml({}), /<svg class="nav-i"/);
  assert.match(pluginIconHtml({ iconUrl: url, iconFailed: true }), /<svg class="nav-i"/);
});

test("a path cannot end the url early and add styles", () => {
  const html = pluginIconHtml({ iconUrl: "/files/a'b)c(d\\e.svg" });
  assert.ok(!/a'b|a&#39;b|\)c/.test(html), html);
  assert.ok(html.includes("a%27b%29c%28d%5ce.svg"), html);
});

test("the navigation pane shows each plugin's own icon", () => {
  const html = pluginTabsHtml({ area: "workspace", plugins: [
    { id: "a", name: "A", on: true, iconUrl: url },
    { id: "b", name: "B", on: true },
    { id: "c", name: "C", on: false, iconUrl: url },
  ] });
  assert.equal(html.match(/class="nav-i plugin-icon"/g).length, 1);
  assert.equal(html.match(/<svg/g).length, 1);
  assert.ok(!html.includes(">C<"));
});

test("a path outside the package gives no icon, and no error that would take the other plugins", () => {
  const plugin = { id: "a", files: "/api/plugins/a/files/0123abcd/" };
  assert.equal(withIcon({ ...plugin, icon: "../icon.svg" }).iconUrl, undefined);
  assert.equal(withIcon({ ...plugin, icon: "icon.svg" }).iconUrl, `${plugin.files}icon.svg`);
});
