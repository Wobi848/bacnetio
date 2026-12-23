import { assert, focusOn, open, openDevice, reload, searchInUi } from "./helpers.mjs";

// Choosing rows as in a file manager (docs/concept-design-2.md section 2.2): click, Ctrl+click,
// Shift+click and Shift+arrow, Ctrl+A, Esc; the context menu and the keys F5, F2 and Ctrl+C; the
// words in the state column; the pointer. Against the simulated AHU-01 and the device list.
const ROW = ".rows[data-list=points] .row[data-point]";
const chosen = (page) => page.$$eval(".rows .row.active", (rows) => rows.length);
const rowAt = (index) => `${ROW} >> nth=${index}`;
const fillOf = (page, selector) => page.$eval(selector, (element) => getComputedStyle(element).backgroundColor);

/** The colour the accent variable has, as the browser writes a computed colour. */
const accent = (page) => page.evaluate(() => {
  const probe = document.createElement("div");
  probe.style.background = "var(--accent)";
  document.body.append(probe);
  const colour = getComputedStyle(probe).backgroundColor;
  probe.remove();
  return colour;
});

/** What decides the rows' fill: who has the focus, the chosen rows and their fill. For a failure message. */
const focusState = (page) => page.evaluate(() => {
  const active = document.activeElement;
  const row = document.querySelector(".rows .row.active");
  return {
    activeElement: active ? `${active.tagName}#${active.id}.${active.className}` : null,
    listHasFocus: Boolean(document.querySelector(".rows:focus-within")),
    chosenRows: document.querySelectorAll(".rows .row.active").length,
    fill: row ? getComputedStyle(row).backgroundColor : null,
    focusedAt: document.hasFocus(),
  };
});

async function stubClipboard(page) {
  await page.evaluate(() => {
    window.copied = null;
    Object.defineProperty(navigator, "clipboard", { configurable: true, value: { writeText: async (text) => { window.copied = text; } } });
  });
}

export default {
  name: "Selection: click, Ctrl, Shift, Ctrl+A, Esc, context menu, keys, pointer",
  async run({ page, base }) {
    await open(page, base);
    await searchInUi(page);

    // the device list: a click chooses and shows the details, a double click opens
    await page.click(".row[data-device]:has-text('DDC_#21')");
    await page.waitForSelector(".detail .dhead");
    assert.equal(await page.locator(".row[data-point]").count(), 0, "a click does not open the device");
    assert.equal(await chosen(page), 1);
    await page.click(".row[data-device]:has-text('AHU-01')", { modifiers: ["Control"] });
    assert.equal(await chosen(page), 2);
    assert.match(await page.textContent(".detail .dhead"), /2 devices chosen/);
    await page.click("button[data-act=lists-menu]");
    assert.match(await page.textContent("[data-act=lists-chosen]"), /Of the selected devices \(2\)/);
    await page.keyboard.press("Escape");
    await page.keyboard.press("Escape");
    assert.equal(await chosen(page), 0, "Esc clears the choice");
    // in German with the details set wide (so that the column narrows the list by far, not by a pixel
    // that one browser rounds the other way) the column the first click opens narrows the list, the notes above it wrap
    // anew and the row moves down by more than half its height: a double click is two presses at one
    // place, so it still opens the device, and the second press sorts by no column head
    await page.evaluate(() => {
      localStorage.setItem("bacnetio.language", "de");
      localStorage.setItem("bacnetio.panels", JSON.stringify({ detail: 560 }));
    });
    await page.setViewportSize({ width: 1366, height: 900 });
    await reload(page);
    // a row's place once the page is laid out: below the bars and unmoved for two polls
    const settledRowTop = async () => {
      await page.evaluate(() => { window.settledRowTop = undefined; });
      const handle = await page.waitForFunction(() => {
        const box = document.querySelector(".rows .row[data-device]")?.getBoundingClientRect();
        if (!box || box.height === 0 || box.y <= 0) return false;
        const still = window.settledRowTop === box.y;
        window.settledRowTop = box.y;
        return still && box.y;
      }, null, { polling: 150 });
      return handle.jsonValue();
    };
    const before = await settledRowTop();
    await page.click(".row[data-device]:has-text('AHU-01')");
    await page.waitForSelector(".detail .dhead");
    const after = await settledRowTop();
    assert.ok(after - before > 19, `the first click moves the row: from ${before} to ${after} px`);
    await page.keyboard.press("Escape");
    await page.waitForFunction(() => !document.querySelector(".detail"));
    // as a hand does it: the second press a moment after the first, when the column is already open
    const box = await page.locator(".row[data-device]:has-text('AHU-01')").boundingBox();
    await page.mouse.click(box.x + 80, box.y + box.height / 2);
    await page.waitForSelector(".detail .dhead");
    await page.mouse.click(box.x + 80, box.y + box.height / 2);
    await page.waitForSelector(".rows[data-list=points]", { timeout: 10000 });
    assert.match(await page.textContent("#nextbar h1"), /AHU-01/, "the double click opened the device it began on");
    await page.waitForFunction(() => !document.querySelector(".status .dot.busy"), null, { timeout: 30000 });
    assert.equal(await page.locator(".row.head button.sort.on").count(), 0, "the second press sorted nothing");
    await page.evaluate(() => {
      localStorage.setItem("bacnetio.language", "en");
      localStorage.removeItem("bacnetio.panels");
    });
    await reload(page);
    await page.waitForSelector(".row[data-point], .row.group", { timeout: 30000 });

    await page.fill("#filter", "Room temp 2.0");
    await page.waitForFunction(() => document.querySelectorAll(".row[data-point]").length === 9);
    // no buttons in a row, no pale icons: Watch and Record stand in the details and the menu
    assert.equal(await page.locator(`${ROW} button`).count(), 0);

    // click chooses one and shows its details; Ctrl+click adds and takes away
    await page.click(rowAt(0));
    await page.waitForSelector(".detail .big");
    assert.equal(await chosen(page), 1);
    await page.click(rowAt(2), { modifiers: ["Control"] });
    assert.equal(await chosen(page), 2);
    assert.equal((await page.textContent(".detail .dhead")).trim(), "2 points chosen");
    assert.deepEqual(await page.$$eval(".detail .actions button", (buttons) => buttons.map((button) => button.textContent.trim())), ["Change selected …", "Watch all", "Record all"]);
    await page.click(rowAt(2), { modifiers: ["Control"] });
    await page.waitForSelector(".detail .big");
    assert.equal(await chosen(page), 1);

    // Shift+click and Shift+arrow choose a range from where the choice began
    await page.click(rowAt(1));
    await page.click(rowAt(4), { modifiers: ["Shift"] });
    assert.equal(await chosen(page), 4);
    await page.keyboard.press("Shift+ArrowDown");
    assert.equal(await chosen(page), 5);
    await page.keyboard.press("Shift+ArrowUp");
    await page.keyboard.press("Shift+ArrowUp");
    assert.equal(await chosen(page), 3);
    await page.keyboard.press("ArrowDown");
    assert.equal(await chosen(page), 1, "an arrow alone moves the choice");

    // Ctrl+A chooses all shown, Esc clears and the column closes
    await page.keyboard.press("Control+a");
    assert.equal(await chosen(page), 9);
    assert.equal((await page.textContent(".detail .dhead")).trim(), "9 points chosen");
    // filled in the accent while the list has the focus, grey while another pane has it
    assert.equal(await fillOf(page, ".rows .row.active >> nth=0"), await accent(page));
    await focusOn(page, "#filter");
    // the fill follows the focus with the next style pass: wait for it rather than read it at once
    const accentFill = await accent(page);
    try {
      await page.waitForFunction(
        (fill) => getComputedStyle(document.querySelector(".rows .row.active")).backgroundColor !== fill,
        accentFill,
        { timeout: 5000 },
      );
    } catch (error) {
      // one run in CI timed out here and the cause was not found: the next one has to explain itself
      throw new Error(`${String(error.message).split("\n")[0]}; state: ${JSON.stringify(await focusState(page))}`);
    }
    assert.notEqual(await fillOf(page, ".rows .row.active >> nth=0"), accentFill);
    // a press on a row gives the focus back to the list in a task of its own; another field the
    // person went on to before that task ran (a busy page runs input before timers) keeps the focus
    await focusOn(page, ".rows[data-list]");
    await page.evaluate(() => {
      document.querySelector(".rows .row[data-point]").dispatchEvent(new MouseEvent("mousedown", { bubbles: true, button: 0 }));
      document.getElementById("filter").focus();
    });
    await page.waitForTimeout(100);
    assert.equal(await page.evaluate(() => document.activeElement.id), "filter", "a pending press must not take the focus from the field");
    // a field that had the focus when the row was pressed does not keep it from the list, also when
    // Shift+click leaves the focus where it was: Ctrl+A then chooses the rows, not the field's text
    for (const modifiers of [[], ["Shift"]]) {
      await focusOn(page, "#filter");
      await page.click(rowAt(0), { modifiers });
      await page.waitForFunction(() => document.activeElement.closest(".rows"), null, { timeout: 5000 });
      await page.keyboard.press("Control+a");
      assert.equal(await chosen(page), 9, `Ctrl+A after pressing a row from the field (${modifiers.join("+") || "plain"})`);
    }
    await page.click(rowAt(0), { modifiers: ["Control"] });
    await page.keyboard.press("Escape");
    assert.equal(await chosen(page), 0);
    assert.equal(await page.locator(".detail").count(), 0, "with nothing chosen there is no column");

    // Ctrl+C: group, name, ID, type and value, tab-separated
    await stubClipboard(page);
    await page.click(rowAt(0));
    await page.click(rowAt(1), { modifiers: ["Shift"] });
    await page.keyboard.press("Control+c");
    await page.waitForFunction(() => window.copied !== null);
    const lines = (await page.evaluate(() => window.copied)).split("\n");
    assert.equal(lines.length, 2);
    for (const line of lines) {
      const cells = line.split("\t");
      assert.equal(cells.length, 5, line);
      assert.match(cells[1], /^Room temp 2\.0\d$/);
      assert.match(cells[2], /^\d+$/);
      assert.match(cells[3], /^[A-Z]+$/);
    }

    // Watch all and Record all: the row says so in its state column, a second press takes them out
    await page.click("[data-act=watch-chosen]");
    await page.waitForFunction(() => [...document.querySelectorAll(".row[data-point] .mark")].filter((mark) => /watched/.test(mark.textContent)).length === 2);
    assert.equal(await page.getAttribute("[data-act=watch-chosen]", "aria-pressed"), "true");
    await page.click("[data-act=record-chosen]");
    await page.waitForFunction(() => [...document.querySelectorAll(".row[data-point] .mark")].filter((mark) => /watched · recorded/.test(mark.textContent)).length === 2);
    await page.click("[data-act=watch-chosen]");
    await page.click("[data-act=record-chosen]");
    await page.waitForFunction(() => !document.querySelector(".row[data-point] .mark"));

    // the context menu: right-click on a row, arrows and Enter, Esc closes
    await page.click(rowAt(3));
    await page.click(rowAt(5), { button: "right" });
    await page.waitForSelector(".context-menu");
    assert.equal(await chosen(page), 1, "a right-click on a row outside the choice chooses that row");
    const entries = await page.$$eval(".context-menu button", (buttons) => buttons.map((button) => button.textContent.replace(/(Enter|F2|F5|Ctrl\+C)$/, "").trim()));
    assert.deepEqual(entries, ["Open details", "Change value …", "Watch", "Record", "Read again", "Copy rows", "Copy object ID", "Device data"]);
    assert.equal(await page.isDisabled(".context-menu button:has-text('Change value')"), true, "an input cannot be changed");
    await page.keyboard.press("Escape");
    assert.equal(await page.locator(".context-menu").count(), 0);
    assert.equal(await chosen(page), 1, "Esc closed the menu only");
    await page.keyboard.press("Shift+F10");
    await page.waitForSelector(".context-menu");
    assert.equal(await page.evaluate(() => document.activeElement.textContent.includes("Open details")), true, "the first entry has the focus");
    await page.keyboard.press("ArrowDown");
    assert.match(await page.evaluate(() => document.activeElement.textContent), /Watch/, "the arrow passes the disabled entry");
    await page.keyboard.press("Enter");
    await page.waitForFunction(() => document.querySelectorAll(".row[data-point] .mark").length === 1);
    await page.click(rowAt(5), { button: "right" });
    await page.click(".context-menu button:has-text('Copy object ID')");
    await page.waitForFunction(() => /^[A-Z]+ \d+$/.test(window.copied));
    await page.click(rowAt(5), { button: "right" });
    await page.click(".context-menu button:has-text('Watch')");
    await page.waitForFunction(() => !document.querySelector(".row[data-point] .mark"));
    // a group is chosen with its points and offers Change selected
    await page.click(".row.group", { button: "right" });
    await page.waitForSelector(".context-menu");
    assert.equal(await chosen(page), 9);
    assert.equal(await page.locator(".context-menu button:has-text('Change selected …')").count(), 1);
    await page.click(".context-menu button:has-text('Device data')");
    assert.equal(await chosen(page), 0);
    assert.match(await page.textContent(".detail .dhead"), /AHU-01/);
    // a node of the navigation
    await page.click(".node[data-act=tree-device]:has-text('DDC_#21')", { button: "right" });
    const nodeEntries = await page.$$eval(".context-menu button", (buttons) => buttons.map((button) => button.textContent.trim()));
    assert.deepEqual(nodeEntries, ["Open details", "Read again", "Copy object ID", "Device data"]);
    await page.keyboard.press("Escape");

    // F5 reads the open device again instead of loading the page; F2 asks for a new value of a writable point
    await page.fill("#filter", "");
    await page.evaluate(() => { window.marker = true; });
    const asked = [];
    page.on("request", (request) => { if (request.method() === "POST" && /\/api\/devices\/\d+\/read$/.test(request.url())) asked.push(request.url()); });
    await page.keyboard.press("F5");
    await page.waitForFunction(() => !document.querySelector(".status .dot.busy"), null, { timeout: 30000 });
    assert.ok(asked.length >= 1, "F5 asked the device again");
    assert.equal(await page.evaluate(() => window.marker), true, "the page was not reloaded");
    await page.click(`${ROW}:has-text('Heating valve')`);
    await page.waitForSelector(".detail .big");
    await page.keyboard.press("F2");
    await page.waitForSelector(".detail .ask [data-act=unlock]");

    // the pointer and the text: the arrow on rows, tree and tabs; buttons are no text, names are
    // found and measured in one step: a row replaced by a redraw in between has no style any more
    const style = (selector, property) => page.evaluate(([found, name]) => {
      const styles = getComputedStyle(document.querySelector(found));
      return styles[name] || styles.webkitUserSelect;
    }, [selector, property]);
    assert.equal(await style(ROW, "cursor"), "default");
    assert.equal(await style(".node[data-act=tree-device]", "cursor"), "default");
    assert.equal(await style(".tabs a", "cursor"), "default");
    assert.equal(await style("button[data-act=reload]", "userSelect"), "none");
    assert.equal(await style(`${ROW} .name`, "userSelect"), "text");

    // F2 keeps the limit of one change and does not open a second form over a running one
    await page.keyboard.press("Escape");
    const store = () => page.evaluate(() => import("./store.js").then((module) => module.state.selected.length));
    await page.evaluate(async () => {
      const { state, render } = await import("./store.js");
      state.selected = Array.from({ length: 201 }, (_, index) => `analog-input:${index}`);
      render();
    });
    await page.keyboard.press("F2");
    await page.waitForSelector("#toast:not([hidden])");
    assert.match(await page.textContent("#toast"), /at most 200 points/);
    assert.equal(await page.locator(".many-panel").count(), 0, "more than 200 points open no form");
    assert.equal(await store(), 201);

    // F2 and Ctrl+C act in the area Devices only: the device stays set while another area shows
    await page.click(rowAt(0));
    await page.keyboard.press("Escape");
    await page.click(rowAt(0));
    await page.keyboard.press("5");
    await page.waitForFunction(() => !document.querySelector(".rows[data-list=points]"));
    await stubClipboard(page);
    await page.keyboard.press("Control+c");
    await page.keyboard.press("F2");
    assert.equal(await page.evaluate(() => window.copied), null, "Ctrl+C copies no rows outside the devices");
    assert.equal(await page.locator(".many-panel, .detail .ask").count(), 0, "F2 opens no form outside the devices");
  },
};
