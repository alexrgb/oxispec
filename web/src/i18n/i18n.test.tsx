import { describe, expect, it } from "vitest";
import { readdirSync, readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { join } from "node:path";
import { renderToStaticMarkup } from "react-dom/server";
import type { Detail, Doc } from "../api";
import { Menu } from "../Menu";
import { Select } from "../components/Select";
import { SearchBox } from "../SearchBox";
import { NodePage } from "../pages/NodePage";
import { LanguageContext } from "./context";
import { FALLBACK, LANGUAGE_KEY, chooseLanguage, languageNames, languages, locales, translate } from "./index";

const store = (value: string | null) => ({ getItem: () => value });

/** Every text key the source asks for, found as a string in the form `group.name`. */
function keysInSource(): Set<string> {
  const root = fileURLToPath(new URL("..", import.meta.url));
  const found = new Set<string>();
  const pattern = /["']((?:nav|theme|language|common|error|menu|home|node|pager|search|hit|structure|print)\.[a-z_.]+)["']/g;
  for (const file of readdirSync(root, { recursive: true, encoding: "utf8" })) {
    if (!/\.tsx?$/.test(file) || /\.(test|stories)\.tsx?$/.test(file) || file.startsWith("i18n")) continue;
    for (const match of readFileSync(join(root, file), "utf8").matchAll(pattern)) found.add(match[1] ?? "");
  }
  return found;
}

const places = (text: string) => [...text.matchAll(/\{(\w+)\}/g)].map((m) => m[1]).sort();

describe("the language that opens", () => {
  // verifies: REQ-WEB-0017.S1
  it("is the browser's when there is a translation and the project lists it, else English, and the reader's choice first", () => {
    const wanted = ["de-AT", "fr", "en"];
    expect(chooseLanguage(wanted, ["fr", "en"], store(null))).toBe("fr");
    expect(chooseLanguage(wanted, ["de"], store(null))).toBe("de");
    expect(chooseLanguage(["zh_CN"], ["zh"], store(null))).toBe("zh");
    // A language that has a translation but that the project does not list is not opened in.
    expect(chooseLanguage(["de"], ["en"], store(null))).toBe("en");
    expect(chooseLanguage(["de"], [], store(null))).toBe("en");
    // A language with no translation is passed over for the next one the browser asks for.
    expect(chooseLanguage(["sv", "fr"], ["sv", "fr"], store(null))).toBe("fr");
    // The reader's choice comes first; one that is not there is not used.
    expect(chooseLanguage(wanted, ["fr"], store("pl"))).toBe("pl");
    expect(chooseLanguage(wanted, ["fr"], store("xx"))).toBe("fr");
    expect(chooseLanguage([], [], store("xx"))).toBe(FALLBACK);
    expect(LANGUAGE_KEY).toBe("oxispec.language");
  });
});

describe("the texts", () => {
  // verifies: REQ-WEB-0017.S2
  it("are all in English, are in no other file unless English has them, fall back to English, and keep their places", () => {
    const english = locales[FALLBACK] ?? {};
    const used = keysInSource();
    for (const key of used) expect(english, `${key} is asked for but English has no text for it`).toHaveProperty([key]);
    for (const key of Object.keys(english)) expect(used.has(key), `${key} is in English and no code asks for it`).toBe(true);

    for (const [code, messages] of Object.entries(locales)) {
      expect(languageNames, code).toHaveProperty([code]);
      for (const [key, text] of Object.entries(messages)) {
        expect(english, `${code}: ${key} is not in English`).toHaveProperty([key]);
        expect(places(text), `${code}: ${key} keeps the places of the English text`).toEqual(places(english[key] ?? ""));
        expect(text.trim(), `${code}: ${key}`).not.toBe("");
      }
    }
    expect(languages()[0]).toBe("en");
    expect(languages().sort()).toEqual(Object.keys(languageNames).sort());

    // A text a language lacks is shown in English; values fill the places; an unknown key shows itself.
    locales["test"] = { "menu.label": "Dokumente" };
    expect(translate("test", "menu.label")).toBe("Dokumente");
    expect(translate("test", "menu.empty")).toBe("This project has no documents yet.");
    expect(translate("xx", "menu.label")).toBe("Documents");
    expect(translate("en", "node.missing", { id: "REQ-A-1" })).toBe("REQ-A-1 is not here, or this token may not read it.");
    expect(translate("en", "node.missing")).toBe("{id} is not here, or this token may not read it.");
    expect(translate("en", "no.such.key")).toBe("no.such.key");
    delete locales["test"];
  });
});

const docs: Doc[] = [{ id: "REQ-A-0001", type: "requirement", title: "Admin session timeout", status: "accepted", path: "a.md" }];
const detail: Detail = {
  node: { id: "REQ-A-0001", type: "requirement", title: "Admin session timeout", status: "accepted", path: "a.md", links: {} },
  incoming: [],
  text: "---\nid: REQ-A-0001\n---\nThe system SHALL end idle sessions.\n",
};
const inGerman = (children: React.ReactNode) => (
  <LanguageContext.Provider value={{ language: "de", t: (key, params) => translate("de", key, params) }}>{children}</LanguageContext.Provider>
);

describe("the reader changes the language", () => {
  // verifies: REQ-WEB-0017.S3
  it("shows the labels and messages in it and the documents as they are written", () => {
    const page = renderToStaticMarkup(inGerman(<NodePage id="REQ-A-0001" docs={docs} state={{ kind: "ready", detail }} />));
    expect(page).toContain("Text</button>");
    expect(page).toContain("Verknüpfungen</button>");
    expect(page).toContain('aria-label="Teile des Dokuments"');
    expect(page).toContain('aria-label="Pfad zu dieser Seite"');
    expect(page).toContain("<a href=\"#/\">Start</a>");
    // The title, the type and the text of the document are as written.
    expect(page).toContain("<h2>Admin session timeout</h2>");
    expect(page).toContain("The system SHALL end idle sessions.");
    expect(page).toContain(">requirement</span>");

    const missing = renderToStaticMarkup(inGerman(<NodePage id="REQ-X-1" docs={docs} state={{ kind: "missing" }} />));
    expect(missing).toContain("REQ-X-1 ist nicht vorhanden");

    const menu = renderToStaticMarkup(inGerman(<Menu state={{ kind: "refused" }} open={null} />));
    expect(menu).toContain("Der Server hat dieses Token nicht akzeptiert.");
    expect(renderToStaticMarkup(inGerman(<SearchBox words="" />))).toContain("Dokumente durchsuchen");
    expect(renderToStaticMarkup(inGerman(<SearchBox words="" />))).toContain("Suchen</button>");

    const select = renderToStaticMarkup(
      <Select label="Sprache" value="de" onChange={() => {}} options={[{ value: "en", label: "English" }, { value: "de", label: "Deutsch" }]} />,
    );
    expect(select).toContain('<option value="de" selected="">Deutsch</option>');
    expect(select).toContain(">Sprache</label>");
  });
});
