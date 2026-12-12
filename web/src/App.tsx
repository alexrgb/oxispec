import { useEffect, useState } from "react";
import { Button } from "./components/Button";
import { Breadcrumb } from "./components/Breadcrumb";
import { Gallery } from "./Gallery";
import { chooseTheme, chosenTheme, currentTheme, shippedThemes } from "./design/themes";

function systemDark(): boolean {
  return window.matchMedia("(prefers-color-scheme: dark)").matches;
}

/** The page the address names: `#/gallery`, and for now nothing else. */
function pageOf(hash: string): "gallery" | "home" {
  return hash.replace(/^#\/?/, "") === "gallery" ? "gallery" : "home";
}

export function App() {
  const [chosen, setChosen] = useState<string | null>(() => chosenTheme(window.localStorage));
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

  const theme = chosen ?? currentTheme(window.localStorage, dark);
  useEffect(() => {
    document.documentElement.dataset.theme = theme;
  }, [theme]);

  const choose = (name: string | null) => {
    chooseTheme(window.localStorage, name);
    setChosen(name);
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
          {shippedThemes.map((t) => (
            <Button key={t.name} variant="quiet" pressed={chosen === t.name} onClick={() => choose(t.name)}>
              {t.name}
            </Button>
          ))}
        </div>
      </header>
      {page === "gallery" ? (
        <Gallery />
      ) : (
        <p>
          The documents of the project will be here. The <a href="#/gallery">gallery</a> shows what the
          app is built from.
        </p>
      )}
    </div>
  );
}
