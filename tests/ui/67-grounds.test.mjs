import { assert, open, openDevice, searchByApi, searchInUi } from "./helpers.mjs";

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

/** The least contrast of a button's text with every colour of its ground (the stops of a gradient), as it is now. */
const leastContrast = (page, selector) => page.locator(selector).evaluate((button) => {
  const canvas = document.createElement("canvas").getContext("2d", { willReadFrequently: true });
  const luminance = (css) => {
    const probe = document.body.appendChild(document.createElement("span"));
    probe.style.color = css;
    canvas.fillStyle = getComputedStyle(probe).color;
    probe.remove();
    canvas.fillRect(0, 0, 1, 1);
    const [r, g, b] = [...canvas.getImageData(0, 0, 1, 1).data].map((part) => {
      const value = part / 255;
      return value <= 0.04045 ? value / 12.92 : ((value + 0.055) / 1.055) ** 2.4;
    });
    return 0.2126 * r + 0.7152 * g + 0.0722 * b;
  };
  const style = getComputedStyle(button);
  const stops = style.backgroundImage === "none" ? [style.backgroundColor] : style.backgroundImage.match(/(?:rgba?|color)\([^)]*\)/g);
  const text = luminance(style.color);
  return Math.min(...stops.map((stop) => { const ground = luminance(stop); return (Math.max(text, ground) + 0.05) / (Math.min(text, ground) + 0.05); }));
});

const KINDS = [["next step", ""], ["writes to the plant", "to-plant"], ["deletes for good", "removes"]];

/** Every kind of button readable at rest and under the mouse, in one look; the three apart from each other. */
async function checkKinds(page, theme, background, accent) {
  await page.evaluate(([look, ground, colour]) => {
    Object.assign(document.documentElement.dataset, { theme: look, background: ground, accent: colour });
  }, [theme, background, accent]);
  const wrong = [];
  for (const [kind, cls] of KINDS) {
    const selector = `#kinds .kind-${cls || "next"}`;
    const rest = await leastContrast(page, selector);
    await page.hover(selector);
    const hovered = await leastContrast(page, selector);
    if (rest < 4.5 || hovered < 4.5) wrong.push(`${kind}: ${rest.toFixed(2)} at rest, ${hovered.toFixed(2)} under the mouse`);
    await page.mouse.move(0, 0);
  }
  const looks = await page.$$eval("#kinds button", (buttons) => buttons.map((button) => { const style = getComputedStyle(button); return `${style.backgroundImage}|${style.backgroundColor}|${style.boxShadow}`; }));
  if (new Set(looks).size !== 3) wrong.push(`the three kinds look alike: ${looks.join(" || ")}`);
  return wrong;
}

/** The kind of each button found, by its class: a tool, writes to the plant, deletes for good. */
const kindsOf = (page, selector) => page.$$eval(selector, (buttons) => buttons.map((button) => ["quiet", "to-plant", "removes"].find((kind) => button.classList.contains(kind)) ?? "next step"));

const groundOf = (page, selector) => page.locator(selector).first().evaluate((element) => getComputedStyle(element).backgroundColor);

export default {
  name: "Grounds of buttons, fields and areas",
  async run({ page, api, base, another }) {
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

    // buttons by what they do: the text readable over the whole gradient, under the mouse too
    await page.evaluate(() => document.body.insertAdjacentHTML("beforeend", `<div id="kinds" style="position:fixed;left:8px;top:8px;z-index:99;display:flex;gap:8px;padding:8px;background:var(--surface)">
      <button type="button" class="kind-next">Search</button><button type="button" class="to-plant kind-to-plant">Write</button><button type="button" class="removes kind-removes">Delete</button></div>`));
    const unreadable = [];
    for (const [theme, backgrounds] of LOOKS) {
      for (const background of backgrounds) {
        for (const accent of ACCENTS) {
          for (const line of await checkKinds(page, theme, background, accent)) unreadable.push(`${theme}/${background}/${accent} ${line}`);
        }
      }
    }
    assert.deepEqual(unreadable, []);
    await page.evaluate(() => document.getElementById("kinds").remove());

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
    assert.notEqual(await groundOf(page, ".choices [aria-pressed=true]"), await groundOf(page, ".setting .quiet"));

    // a kept site is deleted for good only by the second click, in red; the first one only asks
    await page.goto(`${base}/#/workspace`);
    await page.click(".site-switch");
    await page.click(".site-choices .all-sites");
    await page.waitForSelector("button[data-act=site-ask-delete]");
    assert.doesNotMatch(await page.getAttribute("button[data-act=site-ask-delete]", "class"), /\bremoves\b/, "the question is not red");
    await page.click("button[data-act=site-ask-delete]");
    assert.match(await page.getAttribute("button[data-act=site-delete]", "class"), /\bremoves\b/);
    await page.click("button[data-act=site-keep]");

    // the write dialog: the button that opens it is not orange, the one that writes is
    await page.goto(`${base}/#/workspace`);
    await openDevice(page, "AHU-01");
    await page.click(".row[data-point]:has-text('Heating valve')");
    await page.waitForSelector(".detail .big");
    assert.doesNotMatch(await page.getAttribute("button[data-act=ask-write]", "class") ?? "", /to-plant/);
    await page.click("button[data-act=ask-write]");
    assert.doesNotMatch(await page.getAttribute("button[data-act=unlock]", "class") ?? "", /to-plant/, "unlocking is not writing");
    await page.click("button[data-act=unlock]");
    await page.waitForSelector("#new-value");
    assert.match(await page.getAttribute("button[data-act=write]", "class"), /\bto-plant\b/);

    // a file is only read from the device and saved here
    await page.click(".row[data-point]:has-text('Parameters.csv')");
    await page.waitForSelector("button[data-act=save-file]");
    assert.deepEqual(await kindsOf(page, "button[data-act=save-file]"), ["quiet"]);

    // another system's value: its release, in the row and in the dialog, only asks; the yes writes
    const other = await another();
    await searchByApi(other.api);
    await other.api("devices/1001/objects/1/1/write", "POST", { value: "60", priority: 3 });
    await page.click(".row[data-point]:has-text('Heating valve')");
    await page.waitForSelector(".slot-row:not(.mine) button[data-act=release-other]");
    await page.selectOption("#priority", "3");
    await page.waitForFunction(() => document.querySelectorAll("button[data-act=release-other]").length === 2);
    assert.deepEqual(await kindsOf(page, "button[data-act=release-other]"), ["quiet", "quiet"]);
    await page.click(".slot-row button[data-act=release-other]");
    assert.deepEqual(await kindsOf(page, "button[data-act=confirm-yes]"), ["to-plant"]);
    await page.click("button[data-act=confirm-no]");
    await other.api("devices/1001/objects/1/1/release", "POST", { priority: 3 });

    // the capture: started and stopped by tools, cleared for good at once
    await page.goto(`${base}/#/settings`);
    await page.waitForSelector("[data-act=capture-start]");
    assert.deepEqual(await kindsOf(page, "[data-act=capture-start]"), ["quiet"]);
    await page.click("[data-act=capture-start]");
    await page.waitForSelector("[data-act=capture-stop]");
    await searchByApi(api);
    await page.waitForSelector("[data-act=capture-clear]");
    assert.deepEqual(await kindsOf(page, "[data-act=capture-stop], [data-act=capture-clear]"), ["quiet", "removes"]);
    await page.click("[data-act=capture-stop]");
  },
};
