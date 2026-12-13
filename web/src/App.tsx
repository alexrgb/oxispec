import { useEffect, useState } from "react";
import { Button } from "./components/Button";
import { Breadcrumb } from "./components/Breadcrumb";
import { Gallery } from "./Gallery";
import { Layout } from "./Layout";
import { Menu, type MenuState } from "./Menu";
import { NodePage, type NodeState } from "./pages/NodePage";
import { chooseTheme, chosenTheme, currentTheme, shippedThemes, type Theme } from "./design/themes";
import { linkThemes, loadProjectThemes, mergeThemes } from "./design/projectThemes";
import { ApiError, fetchNode, fetchSearch, fetchStructure, fetchTree } from "./api";
import { Home } from "./pages/Home";
import { StructurePage, type StructureState } from "./pages/StructurePage";
import { SearchBox } from "./SearchBox";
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
  useEffect(() => {
    document.documentElement.dataset.theme = theme;
  }, [theme]);

  const choose = (name: string | null) => {
    chooseTheme(window.localStorage, name);
    redraw((n) => n + 1);
  };

  const [menu, setMenu] = useState<MenuState>(token ? { kind: "loading" } : { kind: "no-token" });
  useEffect(() => {
    if (!token) return;
    fetchTree(token)
      .then((docs) => setMenu({ kind: "ready", docs }))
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
    <div data-app="shell">
      <header data-app="header">
        <div>
          <h1>oxispec</h1>
          <Breadcrumb
            items={
              route.page === "gallery"
                ? [{ label: "Home", href: "#/" }, { label: "Gallery" }]
                : [{ label: "Home" }]
            }
          />
        </div>
        <SearchBox words={q} />
        <div data-app="theme-switch" role="group" aria-label="Theme">
          <Button variant="quiet" pressed={chosen === null} onClick={() => choose(null)}>
            System
          </Button>
          {themes.map((t) => (
            <Button key={t.name} variant="quiet" pressed={chosen === t.name} onClick={() => choose(t.name)}>
              {t.name}
            </Button>
          ))}
        </div>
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
        ) : route.page === "structure" ? (
          <StructurePage state={structure} />
        ) : (
          <Home docs={docs} structure={structure} />
        )}
      </Layout>
    </div>
  );
}
