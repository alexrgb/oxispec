import { useEffect, useRef, useState } from "react";
import { Button } from "./components/Button";
import { Breadcrumb } from "./components/Breadcrumb";
import { Gallery } from "./Gallery";
import { Layout } from "./Layout";
import { Menu, type MenuState } from "./Menu";
import { NodePage, type NodeState } from "./pages/NodePage";
import { chooseTheme, chosenTheme, currentTheme, printTheme, shippedThemes, type Theme } from "./design/themes";
import { linkThemes, loadProjectThemes, mergeThemes } from "./design/projectThemes";
import { ApiError, fetchNode, fetchSearch, fetchStructure, fetchTree } from "./api";
import { Home } from "./pages/Home";
import { PrintView, type PrintState } from "./pages/PrintView";
import { readAll, selectDocs } from "./printData";
import { StructurePage, type StructureState } from "./pages/StructurePage";
import { SearchBox } from "./SearchBox";
import { Select } from "./components/Select";
import { LanguageContext } from "./i18n/context";
import { LANGUAGE_KEY, chooseLanguage, languageNames, languages, translate } from "./i18n";
import { SearchPage, type SearchState } from "./pages/SearchPage";
import { parseRoute } from "./route";
import { takeToken } from "./session";

function systemDark(): boolean {
  return window.matchMedia("(prefers-color-scheme: dark)").matches;
}

/** Why a request failed, as the menu and the page tell it. */
function failure(error: unknown): "refused" | "missing" | "failed" {
  if (error instanceof ApiError) return error.status === 401 ? "refused" : error.status === 404 ? "missing" : "failed";
  return "failed";
}

export function App() {
  const [token] = useState(() =>
    takeToken(window.location, window.sessionStorage, (url) => window.history.replaceState(null, "", url)),
  );
  const [themes, setThemes] = useState<Theme[]>(shippedThemes);
  useEffect(() => {
    void loadProjectThemes().then((project) => {
      linkThemes(document, project);
      setThemes(mergeThemes(shippedThemes, project));
    });
  }, []);
  // The choice is kept in the browser; this only makes the page draw again when it changes.
  const [, redraw] = useState(0);
  const chosen = chosenTheme(window.localStorage, themes);
  const [dark, setDark] = useState(systemDark);
  const [route, setRoute] = useState(() => parseRoute(window.location.hash));

  useEffect(() => {
    const query = window.matchMedia("(prefers-color-scheme: dark)");
    const onChange = () => setDark(query.matches);
    query.addEventListener("change", onChange);
    const onHash = () => setRoute(parseRoute(window.location.hash));
    window.addEventListener("hashchange", onHash);
    return () => {
      query.removeEventListener("change", onChange);
      window.removeEventListener("hashchange", onHash);
    };
  }, []);

  const theme = chosen ?? currentTheme(window.localStorage, dark, themes);
  // A page to print is drawn on light paper, whatever theme the reader reads in.
  const shownTheme = route.page === "print" ? printTheme(theme, themes, route.theme) : theme;
  useEffect(() => {
    document.documentElement.dataset.theme = shownTheme;
  }, [shownTheme]);

  // The languages the project lists decide in which language the app opens.
  const [projectLanguages, setProjectLanguages] = useState<string[]>([]);
  const [project, setProject] = useState({ name: "", revision: null as string | null });
  const language = chooseLanguage(window.navigator.languages, projectLanguages, window.localStorage);
  useEffect(() => {
    document.documentElement.lang = language;
  }, [language]);
  const chooseLanguageFor = (code: string) => {
    window.localStorage.setItem(LANGUAGE_KEY, code);
    redraw((n) => n + 1);
  };
  const t = (key: string, params?: Record<string, string | number>) => translate(language, key, params);

  const choose = (name: string | null) => {
    chooseTheme(window.localStorage, name);
    redraw((n) => n + 1);
  };

  const [menu, setMenu] = useState<MenuState>(token ? { kind: "loading" } : { kind: "no-token" });
  useEffect(() => {
    if (!token) return;
    fetchTree(token)
      .then(({ docs, languages: listed, project: named }) => {
        setMenu({ kind: "ready", docs });
        setProjectLanguages(listed);
        setProject(named);
      })
      .catch((error: unknown) => setMenu({ kind: failure(error) === "refused" ? "refused" : "failed" }));
  }, [token]);

  const openId = route.page === "node" ? route.id : null;
  const [node, setNode] = useState<NodeState>({ kind: "loading" });
  useEffect(() => {
    if (!openId || !token) return;
    let current = true;
    setNode({ kind: "loading" });
    fetchNode(openId, token)
      .then((detail) => current && setNode({ kind: "ready", detail }))
      .catch((error: unknown) => {
        if (current) setNode({ kind: failure(error) === "missing" ? "missing" : "failed" });
      });
    return () => {
      current = false;
    };
  }, [openId, token]);

  // The print view reads the documents chosen, a few at a time, and is ready when all are in.
  const printing = route.page === "print" ? route : null;
  const printIds = printing && menu.kind === "ready" ? selectDocs(menu.docs, printing).map((d) => d.id) : [];
  const printKey = printIds.join("\n");
  const [printState, setPrintState] = useState<PrintState>({ kind: "loading", done: 0, total: 0 });
  useEffect(() => {
    if (!printing) return;
    if (!token || menu.kind === "refused") return setPrintState({ kind: menu.kind === "refused" ? "refused" : "failed" });
    if (menu.kind === "failed") return setPrintState({ kind: "failed" });
    // Until the tree is in, nothing is known to read: the view is not ready, and not empty.
    if (menu.kind !== "ready") return setPrintState({ kind: "loading", done: 0, total: 0 });
    const ids = printKey === "" ? [] : printKey.split("\n");
    let current = true;
    setPrintState({ kind: "loading", done: 0, total: ids.length });
    readAll(
      ids,
      (id) => fetchNode(id, token),
      (done) => current && setPrintState({ kind: "loading", done, total: ids.length }),
      (error) => failure(error) === "missing",
    )
      .then((details) => current && setPrintState({ kind: "ready", details }))
      .catch((error: unknown) => {
        if (current) setPrintState({ kind: failure(error) === "refused" ? "refused" : "failed" });
      });
    return () => {
      current = false;
    };
    // The print is read again when what is chosen changes, not when the route object does.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [printing !== null, printKey, token, menu.kind]);
  // "Save as PDF" on a page asks for the print dialog once, when the view is ready.
  const asked_print = useRef("");
  useEffect(() => {
    if (!printing?.auto || printState.kind !== "ready" || asked_print.current === printKey) return;
    asked_print.current = printKey;
    window.history.replaceState(null, "", `${window.location.pathname}${window.location.search}#/print`);
    setTimeout(() => window.print(), 0);
  }, [printing, printState.kind, printKey]);
  const today = new Date().toLocaleDateString(language, { dateStyle: "long" });

  const asked = route.page === "search" ? route : null;
  const [found, setFound] = useState<SearchState>({ kind: "loading" });
  const [q, type, status] = [asked?.q ?? "", asked?.type, asked?.status];
  useEffect(() => {
    if (q.trim() === "" || !token) return;
    let current = true;
    setFound({ kind: "loading" });
    fetchSearch({ q, type, status }, token)
      .then((hits) => current && setFound({ kind: "ready", hits }))
      .catch((error: unknown) => {
        if (current) setFound({ kind: failure(error) === "refused" ? "refused" : "failed" });
      });
    return () => {
      current = false;
    };
  }, [q, type, status, token]);

  // The structure is for the home page and its own page; a token that may not see it gets a 404.
  const [structure, setStructure] = useState<StructureState>(token ? { kind: "loading" } : { kind: "failed" });
  useEffect(() => {
    if (!token) return;
    fetchStructure(token)
      .then((found) => setStructure({ kind: "ready", structure: found }))
      .catch((error: unknown) => {
        const why = failure(error);
        setStructure({ kind: why === "missing" ? "hidden" : why });
      });
  }, [token]);

  const docs = menu.kind === "ready" ? menu.docs : [];
  return (
    <LanguageContext.Provider value={{ language, t }}>
    <div data-app="shell">
      <header data-app="header">
        <div>
          <h1>oxispec</h1>
          <Breadcrumb
            items={
              route.page === "gallery"
                ? [{ label: t("nav.home"), href: "#/" }, { label: t("nav.gallery") }]
                : [{ label: t("nav.home") }]
            }
            label={t("nav.path")}
          />
        </div>
        <SearchBox words={q} />
        <div data-app="theme-switch" role="group" aria-label={t("theme.group")}>
          <Button variant="quiet" pressed={chosen === null} onClick={() => choose(null)}>
            {t("theme.system")}
          </Button>
          {themes.map((t) => (
            <Button key={t.name} variant="quiet" pressed={chosen === t.name} onClick={() => choose(t.name)}>
              {t.name}
            </Button>
          ))}
        </div>
        <Select
          label={t("language.label")}
          value={language}
          onChange={chooseLanguageFor}
          options={languages().map((code) => ({ value: code, label: languageNames[code] ?? code }))}
        />
      </header>
      <Layout menu={<Menu state={menu} open={openId} page={route.page === "structure" ? "structure" : undefined} />}>
        {route.page === "gallery" ? (
          <Gallery />
        ) : route.page === "node" ? (
          <NodePage id={route.id} docs={docs} state={token ? node : { kind: "failed" }} />
        ) : asked ? (
          <SearchPage
            params={asked}
            docs={docs}
            state={token ? found : { kind: "failed" }}
          />
        ) : printing ? (
          <PrintView what={printing} docs={docs} project={project} date={today} state={printState} />
        ) : route.page === "structure" ? (
          <StructurePage state={structure} />
        ) : (
          <Home docs={docs} structure={structure} />
        )}
      </Layout>
    </div>
    </LanguageContext.Provider>
  );
}
