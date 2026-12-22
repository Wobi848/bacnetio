import { assert, open } from "./helpers.mjs";

// MS/TP in the search settings (docs/concept-mstp.md, step 2): the connection type, the simulated
// device's terminal as a port, and listening, which names the speed, the stations and a free
// address. The simulator runs on Linux only; elsewhere this test has nothing to listen to.
export default {
  name: "MS/TP: choose the port, listen to the trunk",
  async run({ page, base, api }) {
    const ports = await api("serial-ports");
    if (!ports.some((port) => port.description === "Simulator")) return;
    await open(page, base);
    await page.click("#search-settings");
    // BACnet/IP is chosen at first, with its fields
    assert.equal(await page.getAttribute("#link-ip", "aria-pressed"), "true");
    await page.waitForSelector("#adapter");
    await page.click("#link-mstp");
    assert.equal(await page.getAttribute("#link-mstp", "aria-pressed"), "true");
    assert.equal(await page.locator("#adapter").count(), 0, "no IP fields with MS/TP");
    // USB adapters first: the simulator stands for one
    await page.waitForSelector("#mstp-port");
    const chosen = await page.$eval("#mstp-port", (select) => select.selectedOptions[0].textContent);
    assert.match(chosen, /Simulator/);
    assert.equal(await page.$eval("#mstp-baud", (select) => select.value), "", "the speed is found by listening");
    // listening is the next step: the one filled button; searching is not offered yet
    assert.equal(await page.locator(".search-settings [data-act=find]").count(), 0);
    await page.click(".search-settings [data-act=mstp-listen]");
    await page.waitForSelector(".mstp-heard dl", { timeout: 15000 });
    const heard = await page.textContent(".mstp-heard");
    // a pseudo-terminal has no speed of its own: the first speed tried hears the device
    assert.match(heard, /38400/);
    assert.match(heard, /Stations heard\s*5\b/);
    assert.match(heard, /\d+ is free/);
    // every other address up to Max_Master is free: only the simulator's 5 answered
    assert.match(heard, /Free addresses\s*0–4, 6–127/);
    // what was heard belongs to its port: another port shows nothing heard and offers no joining
    const others = await page.$$eval("#mstp-port option", (options) => options.map((option) => option.value).slice(1));
    if (others.length) {
      const chosen = await page.inputValue("#mstp-port");
      await page.selectOption("#mstp-port", others[0]);
      assert.equal(await page.locator(".mstp-heard").count(), 0);
      assert.equal(await page.locator("[data-act=mstp-search]").count(), 0);
      await page.selectOption("#mstp-port", chosen);
    }
    // a USB adapter plugged in shows by itself and is chosen once the one in use is pulled out
    const plug = (list) => page.route("**/api/serial-ports", (route) => route.fulfill({ json: list }));
    const added = { name: "/dev/ttyUSB9", description: "RS-485", usb: true };
    const choice = (name) => page.waitForFunction((wanted) => document.querySelector("#mstp-port")?.value === wanted, name);
    const inUse = await page.inputValue("#mstp-port");
    await plug([...ports, added]);
    await page.waitForSelector("#mstp-port option[value='/dev/ttyUSB9']", { state: "attached" });
    assert.equal(await page.inputValue("#mstp-port"), inUse, "the USB adapter chosen stays");
    await plug([added]);
    await choice(added.name);
    await plug(ports);
    await choice(ports[0].name);
    // back to BACnet/IP: its fields and its next step again
    await page.click("#link-ip");
    await page.waitForSelector("#adapter");
    assert.equal(await page.locator(".search-settings [data-act=find]").count(), 1);
  },
};
