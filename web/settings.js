// Settings: language and look, the program, extensions, AI access and tools, as groups of rows
// (settings-layout.js). Language and theme follow the system until chosen here; each choice applies at once.

import { aiRowsHtml } from "./ai-access.js";
import { captureRowHtml } from "./capture.js";
import { scKeyRowHtml } from "./sc.js";
import { groupHtml, settingHtml, settingsNavHtml } from "./settings-layout.js";
import { h } from "./html.js";
import { LANGUAGES, languageChoice, t } from "./i18n.js";
import { pluginsRowHtml } from "./plugins.js";

const THEMES = ["auto", "light", "dark"];
const THEME_KEY = "bacnetio.theme";
/** Whether the page may ask for a new version (update.js); on unless switched off. */
export const UPDATE_CHOICE_KEY = "bacnetio.updateCheck";
/** Accent colours to choose from; states keep their own colours whatever is chosen. */
const ACCENTS = ["blue", "crimson", "violet", "teal"];
const ACCENT_KEY = "bacnetio.accent";
/** Backgrounds of each theme, the first as it was before there was a choice (theme.js). */
const BACKGROUNDS = { light: ["white", "grey", "warm"], dark: ["navy", "graphite", "black"] };
const BACKGROUND_KEY = { light: "bacnetio.background.light", dark: "bacnetio.background.dark" };

/** What was chosen, also in memory, where theme.js looks first: a blocked or full storage keeps no choice. */
const chosen = (globalThis.lookChoices ??= new Map());

function stored(key) {
  if (chosen.has(key)) return chosen.get(key);
  try {
    return localStorage.getItem(key);
  } catch {
    return null;
  }
}

function choose(key, value) {
  chosen.set(key, value);
  try {
    localStorage.setItem(key, value);
  } catch {
    // the choice then lasts only until the page is reloaded
  }
}

export const themeChoice = () => stored(THEME_KEY) || "auto";
export const accentChoice = () => stored(ACCENT_KEY) || "blue";

export function backgroundChoice(theme) {
  const choice = stored(BACKGROUND_KEY[theme]);
  return BACKGROUNDS[theme].includes(choice) ? choice : BACKGROUNDS[theme][0];
}

// applyTheme comes from theme.js, which runs before the first drawing
export function setTheme(choice) {
  choose(THEME_KEY, choice);
  globalThis.applyTheme();
}

export function setAccent(choice) {
  choose(ACCENT_KEY, choice);
  globalThis.applyTheme();
}

export function setBackground(theme, choice) {
  choose(BACKGROUND_KEY[theme], choice);
  globalThis.applyTheme();
}

/** The backgrounds of the theme shown now, each with its own swatch. */
export function backgroundsHtml() {
  // activeTheme comes from theme.js, as applyTheme does
  const theme = globalThis.activeTheme();
  const buttons = BACKGROUNDS[theme].map((name) =>
    `<button type="button" data-act="background" data-scheme="${theme}" data-background="${name}" aria-pressed="${backgroundChoice(theme) === name}"><span class="swatch background-${name}"></span>${t(`set.background.${name}`)}</button>`).join("");
  return `<span class="choices">${buttons}</span>`;
}

export const updateCheckOn = () => stored(UPDATE_CHOICE_KEY) !== "off";
export const chooseUpdateCheck = (on) => choose(UPDATE_CHOICE_KEY, on ? "on" : "off");

/** Where the new version is had: the release's page, in the Android app its file itself. */
export function newVersionLink(update) {
  const inApp = Boolean(globalThis.bacnetioAndroid);
  const address = inApp ? `${update.url.replace("/releases/tag/", "/releases/download/")}/bacnetio-android.apk` : update.url;
  return `<a class="quiet" href="${h(address)}" target="_blank" rel="noopener">${t(inApp ? "update.app" : "update.page")}</a>`;
}

/** What the last check found, in one sentence; a failure as a strip, its technical text on demand. */
function statusHtml(state) {
  const update = state.update;
  if (!updateCheckOn()) return `<p class="update-status">${t("update.offHint")}</p>`;
  if (!update || update.checking) return `<p class="update-status">${t("update.checking")}</p>`;
  if (update.error) {
    const details = state.updateDetails ? `<p class="mono update-details">${h(update.error)}</p>` : "";
    return `<div class="strip update-status">${t("update.failed")}
      <span class="acts"><button type="button" class="quiet" data-act="update-details" aria-expanded="${Boolean(state.updateDetails)}">${t(state.updateDetails ? "update.hideDetails" : "update.showDetails")}</button></span>${details}</div>`;
  }
  if (update.newer) return `<p class="update-status">${t("update.newer", { version: h(update.version) })}</p><span class="acts">${newVersionLink(update)}</span>`;
  return `<p class="update-status">${update.version ? t("update.current") : t("update.none")}</p>`;
}

/** Settings → Program: this version, what the last check found and the tool to look now. */
function versionRowHtml(state) {
  const look = updateCheckOn() ? `<button type="button" class="quiet" data-act="update-now"${state.update?.checking ? " disabled" : ""}>${t("update.now")}</button>` : "";
  return settingHtml(state, { id: "version", group: "program", name: t("update.title"), stateHtml: `<span class="figure">${h(state.version ?? "")}</span>${statusHtml(state)}`, control: look });
}

function updateCheckRowHtml(state) {
  const on = updateCheckOn();
  const choices = `<span class="choices" role="group" aria-label="${t("update.check")}"><button type="button" data-act="update-check" data-on="true" aria-pressed="${on}">${t("update.checkOn")}</button><button type="button" data-act="update-check" data-on="false" aria-pressed="${!on}">${t("update.checkOff")}</button></span>`;
  return settingHtml(state, { id: "update-check", group: "program", name: t("update.check"), control: choices, hint: t("update.hint"), more: t("update.privacy") });
}

export function viewSettings(state) {
  const languages = [["auto", t("set.auto")], ...LANGUAGES].map(([code, name]) =>
    `<button type="button" data-act="language" data-code="${code}" aria-pressed="${languageChoice() === code}">${h(name)}</button>`).join("");
  const themes = THEMES.map((theme) =>
    `<button type="button" data-act="theme" data-theme="${theme}" aria-pressed="${themeChoice() === theme}">${t(`set.${theme}`)}</button>`).join("");
  const accents = ACCENTS.map((accent) =>
    `<button type="button" data-act="accent" data-accent="${accent}" aria-pressed="${accentChoice() === accent}"><span class="swatch accent-${accent}"></span>${t(`set.accent.${accent}`)}</button>`).join("");
  const theme = globalThis.activeTheme();
  const row = (id, group, name, control, hint = "") => settingHtml(state, { id, group, name, control, hint });
  const look = row("language", "look", t("language"), `<span class="choices">${languages}</span>`, t("set.languageHint"))
    + row("theme", "look", t("set.theme"), `<span class="seg">${themes}</span>`)
    + row("accent", "look", t("set.accent"), `<span class="choices">${accents}</span>`)
    + row("background", "look", t("set.background"), backgroundsHtml(), t(`set.background.${theme}`));
  const shortcuts = state.android ? ""
    : row("shortcuts", "tools", t("set.shortcuts"), `<button type="button" class="quiet" data-act="help-guide" data-guide="keys">${t("help.showKeys")}</button>`, t("help.keysMoved"));
  const tools = captureRowHtml(state) + scKeyRowHtml(state) + shortcuts;
  return {
    title: t("tab.settings"),
    lead: t("set.lead"),
    next: null,
    // no next step on this page, so nothing is filled: every choice is light (PageSettings)
    html: `<div class="page settings-page" data-keep="settings-page"><div class="settings-layout">${settingsNavHtml(state)}<div class="settings-column">
      ${groupHtml("look", look)}
      ${groupHtml("program", versionRowHtml(state) + updateCheckRowHtml(state))}
      ${groupHtml("extensions", pluginsRowHtml(state))}
      ${groupHtml("ai", state.aiAvailable ? aiRowsHtml(state) : "")}
      ${groupHtml("tools", tools)}
    </div></div></div>`,
  };
}
