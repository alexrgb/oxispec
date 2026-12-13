import lightCss from "../themes/light/theme.css?raw";
import darkCss from "../themes/dark/theme.css?raw";
import lightInfo from "../themes/light/theme.json";
import darkInfo from "../themes/dark/theme.json";

export type Mode = "light" | "dark";

export interface Theme {
  name: string;
  mode: Mode;
  css: string;
  /** For a theme of the project: where the server has its style sheet. */
  href?: string;
}

/** The themes that ship with the app. */
export const shippedThemes: Theme[] = [
  { name: lightInfo.name, mode: lightInfo.mode as Mode, css: lightCss },
  { name: darkInfo.name, mode: darkInfo.mode as Mode, css: darkCss },
];

export const STORAGE_KEY = "oxispec.theme";

/** What the reader has chosen, as far as the browser keeps it. */
export interface Store {
  getItem(key: string): string | null;
  setItem(key: string, value: string): void;
  removeItem(key: string): void;
}

// spec: REQ-WEB-0002
/**
 * The theme to show: the one the reader chose, when it is a theme there is, and otherwise the
 * one of the system setting.
 */
export function currentTheme(store: Store, systemDark: boolean, themes: Theme[] = shippedThemes): string {
  const chosen = store.getItem(STORAGE_KEY);
  if (chosen !== null && themes.some((t) => t.name === chosen)) return chosen;
  const wanted: Mode = systemDark ? "dark" : "light";
  return (themes.find((t) => t.mode === wanted) ?? themes[0])?.name ?? "light";
}

// spec: REQ-WEB-0019
// spec: REQ-WEB-0020
/**
 * The theme the print view is drawn in: the one the address names when there is one of that name;
 * else a light one, the chosen one when it is light.
 */
export function printTheme(name: string, themes: Theme[] = shippedThemes, named?: string): string {
  if (named && themes.some((t) => t.name === named)) return named;
  const chosen = themes.find((t) => t.name === name);
  if (chosen?.mode === "light") return name;
  return themes.find((t) => t.mode === "light")?.name ?? name;
}

/** Keeps the reader's choice, or forgets it when it is `null` (follow the system). */
export function chooseTheme(store: Store, name: string | null): void {
  if (name === null) store.removeItem(STORAGE_KEY);
  else store.setItem(STORAGE_KEY, name);
}

/** The name the reader chose, or `null` while the app follows the system. */
export function chosenTheme(store: Store, themes: Theme[] = shippedThemes): string | null {
  const chosen = store.getItem(STORAGE_KEY);
  return chosen !== null && themes.some((t) => t.name === chosen) ? chosen : null;
}
