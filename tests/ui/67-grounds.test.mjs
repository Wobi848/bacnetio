import { assert, open, openDevice, searchInUi } from "./helpers.mjs";

// What can be pressed, filled in or is chosen looks different, and each area has a ground of its
// own (docs/concept-design-2.md): measured in every theme, background and accent. The status bar
// holds its buttons and chips on one line with air around them.
const LOOKS = [["light", ["white", "grey", "warm"]], ["dark", ["navy", "graphite", "black"]]];
const ACCENTS = ["blue", "crimson", "violet", "teal"];

/** The texts too faint on the new grounds, and the grounds that cannot be told apart, in one look. */
const measure = (page, theme, background, accent) => page.evaluate(([look, ground, colour]) => {
  Object.assign(document.documentElement.dataset, { theme: look, background: ground, accent: colour });
  const canvas = document.createElement("canvas").getContext("2d", { willReadFrequently: true });
  const luminance = (css) => {
    canvas.fillStyle = css;
    canvas.fillRect(0, 0, 1, 1);
    const [r, g, b] = [...canvas.getImageData(0, 0, 1, 1).data].map((part) => {
      const value = part / 255;
      return value <= 0.04045 ? value / 12.92 : ((value + 0.055) / 1.055) ** 2.4;
    });
    return 0.2126 * r + 0.7152 * g + 0.0722 * b;
  };
  const wrong = [];
  for (const host of [document.querySelector(".content"), document.querySelector(".side")]) {
    const probe = host.appendChild(document.createElement("span"));
    const token = (name) => {
      probe.style.color = `var(${name})`;
      return luminance(getComputedStyle(probe).color);
    };
    const contrast = (a, b) => (Math.max(token(a), token(b)) + 0.05) / (Math.min(token(a), token(b)) + 0.05);
    const needed = [["--text", "--control", 4.5], ["--accent-strong", "--control", 4.5], ["--text", "--field", 4.5], ["--text", "--panel-head", 4.5], ["--muted", "--panel-head", 4.5],
      ["--control", "--surface", 1.1], ["--control", "--field", 1.1], ["--panel-head", "--surface", 1.1]];
    for (const [a, b, least] of needed) {
      const got = contrast(a, b);
      if (got < least) wrong.push(`${host.className}: ${a} on ${b} ${got.toFixed(2)} < ${least}`);
    }
    probe.remove();
  }
  return wrong;
}, [theme, background, accent]);

const groundOf = (page, selector) => page.locator(selector).first().evaluate((element) => getComputedStyle(element).backgroundColor);

export default {
  name: "Grounds of buttons, fields and areas",
  async run({ page, base }) {
    await open(page, base, { area: "workspace" });
    await searchInUi(page);
    await openDevice(page, "DDC4000_#21");
    // colours fade into each other; measured is where they end
    await page.addStyleTag({ content: "* { transition: none !important; }" });

    const wrong = [];
    for (const [theme, backgrounds] of LOOKS) {
      for (const background of backgrounds) {
        for (const accent of ACCENTS) {
          for (const line of await measure(page, theme, background, accent)) wrong.push(`${theme}/${background}/${accent} ${line}`);
        }
      }
    }
    assert.deepEqual(wrong, []);

    // the activity stands apart from the list above it: its head and its lines each on their own ground
    await page.keyboard.press("t");
    await page.waitForSelector("#activity .act-line");
    const grounds = await Promise.all([".listwrap", ".act-head", ".activity", ".status"].map((selector) => groundOf(page, selector)));
    assert.equal(new Set(grounds.slice(0, 3)).size, 3, grounds.join(" | "));
    assert.notEqual(grounds[3], grounds[2], "the status bar under the lines");
    assert.notEqual(await groundOf(page, ".act-head .quiet"), await groundOf(page, ".act-head select"), "a button and a field");

    // the status bar: every button and chip of one height on one line, inside the bar
    await page.locator("#status .chips").evaluate((chips) => chips.insertAdjacentHTML("beforeend", '<button type="button" class="chip warn">2 notes</button><span class="chip accent">AI access on</span>'));
    for (const width of [1500, 390]) {
      await page.setViewportSize({ width, height: 844 });
      // measured in one go: the page draws the bar anew after a resize and with every poll
      const { bar, boxes } = await page.evaluate(() => {
        const place = (element) => { const { top, height } = element.getBoundingClientRect(); return { top, height }; };
        return { bar: place(document.getElementById("status")), boxes: [...document.querySelectorAll("#status .chips > *")].map(place) };
      });
      const measured = `${width}: ${JSON.stringify({ bar, boxes })}`;
      for (const box of boxes) {
        assert.ok(Math.abs(box.top - boxes[0].top) <= 1 && Math.abs(box.height - boxes[0].height) <= 1, `one line, one height: ${measured}`);
        assert.ok(box.top - bar.top >= 3 && bar.top + bar.height - box.top - box.height >= 3, `air above and below: ${measured}`);
      }
    }

    // each group of the settings is one box: its name in a band of another ground than its rows
    await page.setViewportSize({ width: 1500, height: 900 });
    await page.keyboard.press("Escape");
    await page.goto(`${base}/#/settings`);
    await page.waitForSelector(".settings-group h2");
    assert.notEqual(await groundOf(page, ".settings-group h2"), await groundOf(page, ".settings-group"));
    assert.notEqual(await groundOf(page, ".settings-group"), await groundOf(page, "body"));
    // chosen and to be pressed: not the same look
    assert.notEqual(await groundOf(page, ".choices [aria-pressed=true]"), await groundOf(page, ".setting .tonal"));
  },
};
