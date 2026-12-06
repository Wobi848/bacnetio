import { assert, open, openDevice, searchInUi } from "./helpers.mjs";

// The navigation pane is light in the light theme and dark in the dark theme, apart from the content
// in every background, and what is in it stays legible with every accent colour. Automatic follows
// the system.

const BACKGROUNDS = { light: ["white", "grey", "warm"], dark: ["navy", "graphite", "black"] };
const ACCENTS = ["blue", "crimson", "violet", "teal"];

/** Sets the look and reads the pane's luminance, the content's, and what is too faint in the pane. */
const readLook = (page, theme, background, accent) =>
  page.evaluate((look) => {
    Object.assign(document.documentElement.dataset, look);
    const side = document.querySelector(".side");
    const canvas = document.createElement("canvas").getContext("2d", { willReadFrequently: true });
    const probe = document.createElement("span");
    side.append(probe);
    // any way of writing a colour (also a mix) painted on one dot and read back
    const luminance = (color) => {
      canvas.fillStyle = color;
      canvas.fillRect(0, 0, 1, 1);
      const [r, g, b] = [...canvas.getImageData(0, 0, 1, 1).data].map((part) => {
        const value = part / 255;
        return value <= 0.04045 ? value / 12.92 : ((value + 0.055) / 1.055) ** 2.4;
      });
      return 0.2126 * r + 0.7152 * g + 0.0722 * b;
    };
    const token = (name) => {
      probe.style.color = `var(${name})`;
      return luminance(getComputedStyle(probe).color);
    };
    const contrast = (a, b) => (Math.max(a, b) + 0.05) / (Math.min(a, b) + 0.05);
    const ground = luminance(getComputedStyle(side).backgroundColor);
    const faint = [];
    const check = (name, needed, grounds) => {
      for (const [where, value] of Object.entries(grounds)) {
        const got = contrast(token(name), value);
        if (got < needed) faint.push(`${name} on ${where}: ${got.toFixed(2)}`);
      }
    };
    const grounds = { ground, hover: token("--sunken"), current: token("--accent-soft"), field: token("--surface") };
    check("--text", 4.5, grounds);
    // tree counts, arrows and the default chips lie on the hover ground; accent chips on the accent tint
    check("--muted", 4.5, { ground, hover: grounds.hover, field: grounds.field });
    check("--accent", 4.5, { current: grounds.current });
    // the marker's bar, focus rings, icons, states and field frames
    for (const name of ["--accent", "--ok", "--warn", "--err"]) check(name, 3, { ground, field: grounds.field });
    check("--line-strong", 3, { ground, field: grounds.field });
    const content = luminance(getComputedStyle(document.body).backgroundColor);
    probe.remove();
    return { ground, content, border: parseFloat(getComputedStyle(side).borderRightWidth), borderBottom: parseFloat(getComputedStyle(side).borderBottomWidth), faint };
  }, { theme, background, accent });

function assertLook(theme, look, name, phone = false) {
  if (theme === "light") assert.ok(look.ground > 0.6 && look.ground < look.content, `${name}: light, darker than the content`);
  else assert.ok(look.ground < 0.05 && look.ground <= look.content + 0.01, `${name}: dark`);
  assert.ok((phone ? look.borderBottom : look.border) >= 1, `${name}: a border`);
}

export default {
  name: "Sidebar: light in the light theme, dark in the dark theme",
  async run({ page, base }) {
    await open(page, base);
    await searchInUi(page);
    await openDevice(page, "AHU-01");
    // the pane on the desktop, its head and opened navigation on the phone
    for (const [viewport, phone] of [[{ width: 1366, height: 800 }, false], [{ width: 390, height: 844 }, true]]) {
      await page.setViewportSize(viewport);
      for (const [theme, backgrounds] of Object.entries(BACKGROUNDS)) {
        for (const background of backgrounds) {
          for (const accent of ACCENTS) {
            const name = `${viewport.width} px, ${theme}, ${background}, ${accent}`;
            const look = await readLook(page, theme, background, accent);
            assertLook(theme, look, name, phone);
            assert.deepEqual(look.faint, [], name);
          }
        }
      }
    }
    await page.setViewportSize({ width: 1366, height: 800 });
    // Automatic follows the system, also while the page is open
    await page.evaluate(() => localStorage.setItem("bacnetio.theme", "auto"));
    for (const theme of ["dark", "light"]) {
      await page.emulateMedia({ colorScheme: theme });
      // Firefox does not always report the emulated change to the page: apply the theme as the page would
      await page.evaluate(() => globalThis.applyTheme());
      await page.waitForFunction((shown) => document.documentElement.dataset.theme === shown, theme);
      const { dataset } = await page.evaluate(() => ({ dataset: { ...document.documentElement.dataset } }));
      assertLook(theme, await readLook(page, dataset.theme, dataset.background, dataset.accent), `Automatic, ${theme}`);
    }
  },
};
