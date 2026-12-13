import { useEffect, useRef, useState } from "react";
import type { Doc } from "./api";
import { Tree } from "./components/Tree";
import { expandedGroups, menuTree } from "./menuData";
import { scrollFor } from "./searchData";

export type MenuState =
  | { kind: "loading" }
  | { kind: "no-token" }
  | { kind: "refused" }
  | { kind: "failed" }
  | { kind: "ready"; docs: Doc[] };

const NONE: Doc[] = [];

const MESSAGES: Record<Exclude<MenuState["kind"], "ready">, string> = {
  loading: "Loading the documents...",
  "no-token": "No token. Open the address that oxispec web printed.",
  refused: "The server did not accept this token. Open the address that oxispec web printed.",
  failed: "The server could not be reached.",
};

// spec: REQ-WEB-0010
// spec: REQ-WEB-0016
/** The menu of the documents, or in its place why there is none. */
export function Menu({
  state,
  open,
  page,
}: {
  state: MenuState;
  open: string | null;
  /** The page that is open when it is not a document. */
  page?: "structure";
}) {
  const docs = state.kind === "ready" ? state.docs : NONE;
  // The groups that are open: that of the open document, and those the reader opens.
  const [expanded, setExpanded] = useState<string[]>(() => expandedGroups(docs, open));
  useEffect(() => {
    setExpanded((now) => {
      const more = expandedGroups(docs, open).filter((g) => !now.includes(g));
      return more.length === 0 ? now : [...now, ...more];
    });
  }, [docs, open]);
  // The open document is brought into view when the menu is longer than its place.
  const nav = useRef<HTMLElement>(null);
  useEffect(() => {
    const menu = nav.current;
    const item = menu?.querySelector<HTMLElement>('[data-state="selected"]');
    if (!menu || !item) return;
    const top = item.getBoundingClientRect().top - menu.getBoundingClientRect().top + menu.scrollTop;
    menu.scrollTop = scrollFor({ top, height: item.offsetHeight }, { height: menu.clientHeight, scroll: menu.scrollTop });
  }, [open, expanded, state.kind]);
  const toggle = (id: string) =>
    setExpanded((now) => (now.includes(id) ? now.filter((g) => g !== id) : [...now, id]));

  if (state.kind !== "ready") {
    return (
      <nav data-app="menu" data-state={state.kind} aria-label="Documents">
        <p>{MESSAGES[state.kind]}</p>
      </nav>
    );
  }
  if (state.docs.length === 0) {
    return (
      <nav data-app="menu" data-state="empty" aria-label="Documents">
        <p>This project has no documents yet.</p>
      </nav>
    );
  }
  return (
    <nav ref={nav} data-app="menu" data-state="ready" aria-label="Documents">
      <a data-part="structure" href="#/structure" aria-current={page === "structure" ? "page" : undefined}>
        Structure of the project
      </a>
      <Tree
        label="Documents"
        nodes={menuTree(state.docs)}
        selected={open ?? undefined}
        expanded={expanded}
        onSelect={toggle}
      />
    </nav>
  );
}
