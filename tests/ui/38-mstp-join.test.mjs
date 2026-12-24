import { assert, load, open, openDevice } from "./helpers.mjs";

// MS/TP, step 3 (docs/concept-mstp.md): after listening, bacnetio joins the trunk at the address
// it proposes and searches it; an address heard while listening is refused; joining and leaving
// are in the log; the sidebar counts how bacnetio keeps the ring's timing. The simulated device
// is station 5; Linux only, like 37-mstp.
export default {
  name: "MS/TP: join the trunk, find its device, leave",
  async run({ page, base, api }) {
    const ports = await api("serial-ports");
    if (!ports.some((port) => port.description === "Simulator")) return;
    await open(page, base);
    await page.click("#search-settings");
    await page.click("#link-mstp");
    await page.waitForSelector("#mstp-port");
    // joining is offered only once a speed was heard
    assert.equal(await page.locator("[data-act=mstp-search]").count(), 0);
    await page.click("[data-act=mstp-listen]");
    await page.waitForSelector("#mstp-station", { timeout: 15000 });
    // right above the station heard: taken into the ring at once
    assert.equal(await page.inputValue("#mstp-station"), "6");
    // an address in use is refused by the server, in words
    await page.fill("#mstp-station", "5");
    await page.click("[data-act=mstp-search]");
    await page.waitForFunction(() => /another device uses it/.test(document.body.textContent));
    // one device's answers show no wrap of its polls, so all addresses are proposed
    await page.click("#search-settings");
    assert.equal(await page.inputValue("#mstp-max-master"), "127");
    // the own address is at most Max_Master
    await page.fill("#mstp-station", "6");
    await page.fill("#mstp-max-master", "5");
    await page.click("[data-act=mstp-search]");
    await page.waitForFunction(() => /station 6 is above Max_Master 5/.test(document.body.textContent));
    // the proposed address is taken, with a smaller Max_Master
    await page.click("#search-settings");
    await page.fill("#mstp-station", "6");
    await page.fill("#mstp-max-master", "31");
    await page.click("[data-act=mstp-search]");
    // the row comes first, the name once it is read
    await page.waitForSelector(".row[data-device='2005']:has-text('MSTP-05')", { timeout: 30000 });
    assert.match(await page.textContent(".side-trunk"), /station 6, 38400 baud/);
    assert.equal((await api("mstp/trunk")).max_master, 31);
    // whether bacnetio answers the token in time, counted since it joined, on a thread of its own
    assert.match(await page.textContent(".side-trunk"), /Tokens passed on/);
    const { timing } = await api("mstp/trunk");
    assert.ok(timing.token_rotations > 0, JSON.stringify(timing));
    assert.equal(timing.dedicated_thread, true);
    // the counts follow every 5 s without drawing the page again: the focus and every element stay
    // first the search ends in the page, which draws it again once more and loads the sites
    await page.waitForFunction(() => !document.querySelector("button[data-act=stop-running]"), null, { timeout: 30000 });
    // right after the search the trunk is the site, as a search over IP makes it, and connected
    await page.waitForFunction(() => /· 38400$/.test(document.querySelector(".side .site-group .site-now")?.textContent ?? ""), null, { timeout: 30000 });
    assert.match(await page.textContent(".side .site-group .side-detail"), /1 device found/);
    const sites = await api("sites");
    assert.ok(sites.some((site) => site.open && /· 38400$/.test(site.name) && site.devices === 1), JSON.stringify(sites));
    assert.equal((await api("scan")).connected, true);
    await page.focus("[data-act=mstp-leave]");
    await page.evaluate(() => { document.querySelector("[data-act=mstp-leave]").dataset.drawn = "before"; });
    const counted = await page.textContent("#mstp-timing");
    await page.waitForFunction((text) => document.querySelector("#mstp-timing").textContent !== text, counted, { timeout: 15000 });
    assert.equal(await page.evaluate(() => document.activeElement?.dataset.drawn), "before");
    // no device by IP on a trunk
    assert.equal(await page.locator("[data-act=locate-menu]").count(), 0);
    // the device's points are read over the trunk as over IP
    await openDevice(page, "MSTP-05");
    assert.match(await page.textContent(".row[data-point]:has-text('Room temperature')"), /21[.,]5/);
    // a value written over the trunk is held; leaving the trunk asks first, as leaving bacnetio does
    await page.click(".row[data-point]:has-text('Damper')");
    await page.waitForSelector(".detail .big");
    await page.click("text=Change value");
    await page.click("text=Allow changes for this session");
    await page.fill("#new-value", "40");
    await page.click("button[data-act=write]");
    await page.waitForSelector(".slot-row.mine", { timeout: 15000 });
    await page.click("[data-act=mstp-leave]");
    assert.match(await page.textContent(".side-trunk"), /You still hold a value/);
    // releasing first, then leaving
    await page.click(".side-trunk [data-act=release-all]");
    await page.waitForFunction(() => !/held/.test(document.querySelector(".status .chips")?.textContent ?? ""), null, { timeout: 15000 });
    // leaving closes the port; joining and leaving stand in the log
    await page.click("[data-act=mstp-leave]");
    await page.waitForFunction(() => !document.querySelector(".side-trunk"));
    // the trunk's site and device stay, marked as not connected
    assert.match(await page.textContent(".side .site-group .site-now"), /· 38400$/);
    await page.waitForFunction(() => /1 device, not connected/.test(document.querySelector(".side .site-group .side-detail")?.textContent ?? ""));
    await load(page, `${base}/#/log`);
    await page.waitForFunction(() => /Left on/.test(document.body.textContent));
    const log = await page.textContent("main");
    assert.match(log, /MS\/TP trunk/);
    assert.match(log, /Joined on \S+ at 38400 baud as station 6/);
  },
};
