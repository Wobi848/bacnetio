import { assert, open } from "./helpers.mjs";

// Six routers, five of them to one network: one line for the routers and one warning above the
// list, not one line each. The search is faked, the simulators have no router.
const ROUTERS = [1, 2, 3, 4, 5].map((n) => ({ address: `192.0.2.${n}`, networks: [42] }))
  .concat({ address: "192.0.2.9", networks: [132] });
const SHARED = {
  code: "network_shared", network: 42, count: 5, routers: ROUTERS.slice(0, 5).map((router) => router.address),
  text: "Network 42 is behind 5 routers.",
};

export default {
  name: "Routers stand in one line, a network used twice is a warning",
  async run({ page, base }) {
    await page.route("**/api/scan", (route) => route.fulfill(route.request().method() === "GET"
      ? { json: { state: "done", devices: [], notes: [SHARED], routers: ROUTERS, refused: [] } }
      : { status: 202, body: "" }));
    await open(page, base, { area: "workspace" });
    const strips = page.locator(".listwrap .strips .strip.note");
    await strips.first().waitFor();
    assert.equal(await strips.count(), 2);
    assert.match(await strips.first().textContent(), /Network 42 is behind 5 routers: the network number is probably used twice/);
    const routers = strips.nth(1);
    assert.match(await routers.textContent(), /6 routers: network 42 \(5\), network 132 \(1\)/);

    await routers.locator("[data-act=note-details]").click();
    assert.equal(await routers.locator(".note-technical div").count(), 6);
    assert.match(await routers.textContent(), /Router 192\.0\.2\.9 → network 132/);

    await routers.locator("[data-act=hide-notes]").click();
    assert.equal(await strips.count(), 0);
    await page.click(".notes-chip");
    await strips.first().waitFor();
    assert.equal(await strips.count(), 2);
  },
};
