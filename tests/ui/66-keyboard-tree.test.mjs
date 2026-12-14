import { assert, focusOn, open, openDevice, readListsInSearch, searchInUi } from "./helpers.mjs";

const focused = (page) => page.evaluate(() => document.activeElement.id || document.activeElement.tagName);
const rows = (page) => page.$$eval(".tree [role=treeitem]", (nodes) => nodes.map((node) => node.id));
const expanded = (page, id) => page.getAttribute(`[id="${id}"]`, "aria-expanded");

/** Presses Tab until the focused element matches `selector`. */
async function tabTo(page, selector, key = "Tab") {
  for (let presses = 0; presses < 150; presses++) {
    await page.keyboard.press(key);
    if (await page.evaluate((wanted) => document.activeElement.matches(wanted), selector)) return;
  }
  throw new Error(`${selector} is not reached with ${key}`);
}

// The navigation tree and the priority slots take the focus and keys (concept-keyboard.md step 1);
// the mouse leaves no focus on them, and locked slots are no focus stops.
export default {
  name: "Keyboard: navigation tree and priority array",
  async run({ page, base, api }) {
    await open(page, base);
    // with the object lists, the closed devices can open before they are read
    await readListsInSearch(page);
    await searchInUi(page);
    assert.equal(await page.locator(".tree [role=treeitem][tabindex='0']").count(), 1);
    // Tab from the entry above the tree enters it
    await focusOn(page, ".tabs a[data-act=tree-site]");
    await page.keyboard.press("Tab");
    const [first, second] = await rows(page);
    assert.equal(await focused(page), first);
    await page.keyboard.press("ArrowDown");
    assert.equal(await focused(page), second);
    await page.keyboard.press("Home");
    assert.equal(await focused(page), first);
    await page.keyboard.press("End");
    assert.equal(await focused(page), second);
    await page.keyboard.press("ArrowUp");

    // Right opens, then goes in; Left goes to the parent, then closes
    assert.equal(await expanded(page, first), "false");
    await page.keyboard.press("ArrowRight");
    assert.equal(await expanded(page, first), "true");
    assert.equal(await focused(page), first);
    await page.keyboard.press("ArrowRight");
    const child = await focused(page);
    assert.ok(child.startsWith(`${first}:`), child);
    await page.keyboard.press("ArrowLeft");
    assert.equal(await focused(page), first);
    await page.keyboard.press("ArrowLeft");
    assert.equal(await expanded(page, first), "false");

    // the keys of the list and the areas rest in the tree
    for (const key of ["4", "t", "f", "/", "PageDown"]) await page.keyboard.press(key);
    assert.equal(await focused(page), first);
    assert.equal(await page.evaluate(() => location.hash), "#/workspace");
    assert.ok(await page.locator("#activity").isHidden());
    assert.equal(await page.locator(".row[data-device].active").count(), 0);

    // Enter opens the device in the list, and the focus stays on its row
    await page.keyboard.press("Enter");
    await page.waitForSelector(".row[data-point], .row.group", { timeout: 30000 });
    await page.waitForFunction(() => !document.querySelector(".status .dot.busy"), null, { timeout: 30000 });
    assert.equal(await focused(page), first);
    assert.equal(await page.getAttribute(`[id="${first}"]`, "aria-selected"), "true");
    // the tree is left with one Tab and entered again at the same row
    await page.keyboard.press("Tab");
    assert.equal(await page.evaluate(() => Boolean(document.activeElement.closest(".tree"))), false);
    await page.keyboard.press("Shift+Tab");
    assert.equal(await focused(page), first);

    // Enter on a type of a device not open: its row goes, the focus stays on the device
    const other = (await rows(page)).filter((id) => /^tree:\d+$/.test(id)).find((id) => id !== first);
    await focusOn(page, `[id="${other}"]`);
    await page.keyboard.press("ArrowRight");
    await walkToType(page, other);
    await page.keyboard.press("Enter");
    await page.waitForFunction((id) => document.querySelector(`[id="${id}"]`)?.getAttribute("aria-selected") === "true", other, { timeout: 30000 });
    await page.waitForFunction(() => !document.querySelector(".status .dot.busy"), null, { timeout: 30000 });
    assert.equal(await focused(page), other);

    // a click on a heading or free space of the tree does not leave the focus on the tree itself
    await page.click(".tree .node.heading, .tree .tree-note, .tree .node[role=presentation]");
    assert.equal(await focused(page), "BODY");
    // a click leaves no focus behind: the arrows move through the list as before
    await openDevice(page, "AHU-01");
    // Enter on a type may have left the list narrowed
    if (await page.$("[data-act=filters-clear]")) await page.click("[data-act=filters-clear]");
    assert.equal(await focused(page), "BODY");

    // locked, the slots are no focus stops
    await page.click(".row[data-point]:has-text('Heating valve')");
    await page.click("button[data-act=priority-grid]");
    assert.equal(await page.locator(".slots [tabindex], .slots button").count(), 0);
    await page.click("button[data-act=ask-write]");
    await page.click("text=Allow changes for this session");
    const before = (await api("log")).length;
    await focusOn(page, "button[data-act=priority-grid]");
    await tabTo(page, ".slot[role=button]");
    assert.equal(await focused(page), "slot-1");
    assert.equal(await page.getAttribute("#slot-1", "aria-label"), "Priority 1, empty, Manual life safety");
    for (let step = 0; step < 4; step++) await page.keyboard.press("Tab");
    await page.keyboard.press("Enter");
    assert.equal(await page.inputValue("#priority"), "5");
    assert.equal(await focused(page), "slot-5", "the focus survives the redraw");
    await page.keyboard.press("Tab");
    await page.keyboard.press(" ");
    assert.equal(await page.inputValue("#priority"), "6");
    assert.equal(await page.getAttribute("#slot-6", "aria-pressed"), "true");
    assert.equal((await api("log")).length, before, "choosing writes nothing");
    await page.click("#slot-7");
    assert.equal(await focused(page), "BODY");
    assert.equal(await page.inputValue("#priority"), "7");

    // on a slot the arrows, Home, End and digits stay with the slots; the point does not change
    const chosenRow = ".row[data-point].selected, .row[data-point][aria-selected=true]";
    const chosen = await page.locator(chosenRow).evaluateAll((rows) => rows.map((row) => row.dataset.point));
    await focusOn(page, "#slot-5");
    await page.keyboard.press("ArrowDown");
    assert.equal(await focused(page), "slot-6");
    await page.keyboard.press("ArrowUp");
    await page.keyboard.press("ArrowUp");
    assert.equal(await focused(page), "slot-4");
    await page.keyboard.press("End");
    assert.equal(await focused(page), "slot-16");
    await page.keyboard.press("Home");
    assert.equal(await focused(page), "slot-1");
    await page.keyboard.press("3");
    assert.equal(await page.evaluate(() => location.hash), "#/workspace");
    assert.deepEqual(await page.locator(chosenRow).evaluateAll((rows) => rows.map((row) => row.dataset.point)), chosen);
    assert.ok(chosen.length > 0);
    assert.equal(await page.inputValue("#priority"), "7");
    // a held Enter does not choose again and again
    await page.evaluate(() => document.getElementById("slot-9").dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", repeat: true, bubbles: true, cancelable: true })));
    assert.equal(await page.inputValue("#priority"), "7");
    // the chosen slot shows the browser's ring beside its own mark
    await focusOn(page, "#slot-7");
    await page.keyboard.press("ArrowDown");
    await page.keyboard.press("ArrowUp");
    const ring = await page.$eval("#slot-7", (slot) => ({ style: getComputedStyle(slot).outlineStyle, shadow: getComputedStyle(slot).boxShadow }));
    assert.equal(ring.style, "auto");
    assert.notEqual(ring.shadow, "none");

    // a tree row does not address the chosen points: F2 and Ctrl+A rest, Shift+F10 opens the row's menu
    await focusOn(page, `[id="${other}"]`);
    await page.keyboard.press("F2");
    assert.equal(await page.locator(".modal-box").count(), 0);
    await page.keyboard.press("Control+a");
    assert.deepEqual(await page.locator(chosenRow).evaluateAll((rows) => rows.map((row) => row.dataset.point)), chosen);
    await page.keyboard.press("Shift+F10");
    await page.waitForSelector(".context-menu");
    await page.keyboard.press("Escape");
    // the menu of a tree row gives the focus back to that row, not to the list
    assert.equal(await page.evaluate(() => document.activeElement.id), other, "Esc returns to the tree row");
    await focusOn(page, "#slot-7");
    await page.keyboard.press("Shift+F10");
    assert.equal(await page.locator(".context-menu").count(), 0);
    // last, as choosing an entry changes the page
    await focusOn(page, `[id="${other}"]`);
    await page.keyboard.press("Shift+F10");
    await page.waitForSelector(".context-menu");
    await page.keyboard.press("Enter");
    assert.equal(await page.evaluate(() => document.activeElement.closest(".tree") !== null), true, "a chosen entry leaves the focus in the tree");
    // a press of the mouse without its release (the pointer let go outside the window) must not
    // make the next keyboard focus on a row a mouse focus, which the release would take away
    await page.mouse.move(130, 560);
    await page.mouse.down();
    await page.waitForTimeout(80);
    await focusOn(page, `[id="${other}"]`);
    await page.mouse.up();
    assert.equal(await page.evaluate(() => document.activeElement.id), other, "the release does not take the keyboard's focus away");
  },
};

/** Walks down from a device's row to the first of its object types. */
async function walkToType(page, device) {
  const type = `[id^="${device}:type:"]`;
  await page.waitForSelector(type);
  for (let presses = 0; presses < 40; presses++) {
    await page.keyboard.press("ArrowDown");
    if (await page.evaluate((wanted) => document.activeElement.matches(wanted), type)) return;
  }
  throw new Error("no object type in the tree");
}
