import { createContext, useContext } from "react";
import { FALLBACK, translate, type Params } from "./index";

export type Translate = (key: string, params?: Params) => string;

export interface Language {
  /** The code of the language that is shown. */
  language: string;
  t: Translate;
}

// spec: REQ-WEB-0017
/** English until an app says otherwise, so a component shown on its own has its texts. */
export const LanguageContext = createContext<Language>({
  language: FALLBACK,
  t: (key, params) => translate(FALLBACK, key, params),
});

/** The texts of the language that is shown: `t("menu.label")`. */
export function useT(): Translate {
  return useContext(LanguageContext).t;
}

export function useLanguage(): string {
  return useContext(LanguageContext).language;
}
