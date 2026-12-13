import { useEffect, useState } from "react";
import { Button } from "./components/Button";
import { Breadcrumb } from "./components/Breadcrumb";
import { Gallery } from "./Gallery";
import { chooseTheme, chosenTheme, currentTheme, shippedThemes, type Theme } from "./design/themes";
import { linkThemes, loadProjectThemes, mergeThemes } from "./design/projectThemes";
import { countDocuments } from "./api";
import { takeToken } from "./session";

function systemDark(): boolean {
  return window.matchMedia("(prefers-color-scheme: dark)").matches;
}

/** The page the address names: `#/gallery`, and for now nothing else. */
function pageOf(hash: string): "gallery" | "home" {
  return hash.replace(/^#\/?/, "") === "gallery" ? "gallery" : "home";
}

/** The page of the project: how many documents the server has, or why it has not said. */
function Home({ token }: { token: string | null }) {
  const [state, setState] = useState<string>(token ? "Asking the server..." : "");
  useEffect(() => {
    if (!token) return;
    countDocuments(token)
      .then((n) => setState(`${n} document${n === 1 ? "" : "s"} in this project.`))
      .catch(() => setState("The server did not accept this visit. Open the address that oxispec web printed."));
  }, [token]);
  return (
    <>
      <p>{token ? state : "Open the address that oxispec web printed, which has the token for this visit."}</p>
      <p>
        The documents of the project will be here. The <a href="#/gallery">gallery</a> shows what the app is
        built from.
      </p>
    </>
  );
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
  const [page, setPage] = useState(() => pageOf(window.location.hash));

  useEffect(() => {
    const query = window.matchMedia("(prefers-color-scheme: dark)");
    const onChange = () => setDark(query.matches);
    query.addEventListener("change", onChange);
    const onHash = () => setPage(pageOf(window.location.hash));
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

  return (
    <div data-app="shell">
      <header data-app="header">
        <div>
          <h1>oxispec</h1>
          <Breadcrumb
            items={
              page === "gallery"
                ? [{ label: "Home", href: "#/" }, { label: "Gallery" }]
                : [{ label: "Home" }]
            }
          />
        </div>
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
      {page === "gallery" ? (
        <Gallery />
      ) : (
        <Home token={token} />
      )}
    </div>
  );
}
