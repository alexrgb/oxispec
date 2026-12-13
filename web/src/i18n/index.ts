import en from "./locales/en.json";
import de from "./locales/de.json";
import es from "./locales/es.json";
import fr from "./locales/fr.json";
import ja from "./locales/ja.json";
import pl from "./locales/pl.json";
import ru from "./locales/ru.json";
import zh from "./locales/zh.json";

/** The texts of a language by key. English has every key, the others may lack some. */
export type Messages = Record<string, string>;

// spec: REQ-WEB-0017
/** One file of texts for each language. */
export const locales: Record<string, Messages> = { en, de, es, fr, ja, pl, ru, zh };

/** What each language is called in itself, for the list the reader picks from. */
export const languageNames: Record<string, string> = {
  en: "English",
  de: "Deutsch",
  es: "Español",
  fr: "Français",
  ja: "日本語",
  pl: "Polski",
  ru: "Русский",
  zh: "中文",
};

export const LANGUAGE_KEY = "oxispec.language";

export const FALLBACK = "en";

export type Params = Record<string, string | number>;

/** The text for a key in a language, with `{name}` replaced; in English when the language lacks it. */
export function translate(language: string, key: string, params: Params = {}): string {
  const text = locales[language]?.[key] ?? locales[FALLBACK]?.[key] ?? key;
  return text.replace(/\{(\w+)\}/g, (whole, name: string) => (name in params ? String(params[name]) : whole));
}

/** The language of a code like `de-AT` or `zh_CN`: its first part, in lower case. */
function primary(code: string): string {
  return (code.split(/[-_]/)[0] ?? "").toLowerCase();
}

interface Store {
  getItem(key: string): string | null;
}

/**
 * The language to open in. The one the reader chose, when there is a translation of it. Else the
 * first language of the browser that has a translation and that the project lists for its
 * documents or its queries. Else English.
 */
export function chooseLanguage(wanted: readonly string[], project: readonly string[], store: Store): string {
  const chosen = store.getItem(LANGUAGE_KEY);
  if (chosen !== null && chosen in locales) return chosen;
  const listed = project.map(primary);
  for (const code of wanted) {
    const language = primary(code);
    if (language in locales && listed.includes(language)) return language;
  }
  return FALLBACK;
}

/** The languages there are translations of, English first and the rest by name. */
export function languages(): string[] {
  return [FALLBACK, ...Object.keys(locales).filter((l) => l !== FALLBACK).sort()];
}
