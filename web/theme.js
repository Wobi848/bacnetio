// Sets the theme before the first drawing, otherwise the wrong one flashes briefly. Loaded as a
// plain script in <head>. "auto" follows the system. The accent colour and the background of each
// theme are chosen the same way.

const THEME_KEY = "bacnetio.theme";
const ACCENT_KEY = "bacnetio.accent";
const BACKGROUND_KEY = { light: "bacnetio.background.light", dark: "bacnetio.background.dark" };
const BACKGROUNDS = { light: ["white", "grey", "warm"], dark: ["navy", "graphite", "black"] };
const darkQuery = matchMedia("(prefers-color-scheme: dark)");

/**
 * What was chosen in Settings, also in memory (settings.js puts it here): where the browser's storage
 * is blocked or full, a choice still holds until the page is reloaded. It comes before the storage.
 */
const chosen = (globalThis.lookChoices ??= new Map());

function stored(key) {
  if (chosen.has(key)) return chosen.get(key);
  try {
    return localStorage.getItem(key);
  } catch {
    return null;
  }
}

const storedTheme = () => stored(THEME_KEY) || "auto";
const storedAccent = () => stored(ACCENT_KEY) || "blue";

/** The background chosen for `theme`; the first of its list unless another was chosen. */
function storedBackground(theme) {
  const choice = stored(BACKGROUND_KEY[theme]);
  return BACKGROUNDS[theme].includes(choice) ? choice : BACKGROUNDS[theme][0];
}

/** The theme shown now, "light" or "dark": the chosen one, or the system's with "auto". */
function activeTheme() {
  const choice = storedTheme();
  return choice === "dark" || (choice === "auto" && darkQuery.matches) ? "dark" : "light";
}

function applyTheme() {
  const theme = activeTheme();
  const dark = theme === "dark";
  document.documentElement.dataset.theme = theme;
  document.documentElement.dataset.accent = storedAccent();
  document.documentElement.dataset.background = storedBackground(theme);
  // the Android app paints its status and navigation bars like the page (android/…/MainActivity.kt)
  const surface = getComputedStyle(document.documentElement).getPropertyValue("--surface").trim();
  globalThis.bacnetioAndroid?.systemBars(surface, dark);
}

applyTheme();
darkQuery.addEventListener("change", applyTheme);
// another window of this browser chose a look: what its storage holds counts again
window.addEventListener("storage", (event) => {
  chosen.delete(event.key);
  applyTheme();
});
