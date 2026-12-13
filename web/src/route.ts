export type Route = { page: "home" } | { page: "gallery" } | { page: "node"; id: string };

// spec: REQ-WEB-0011
/** The page an address names: `#/node/ID`, `#/gallery`, and the home page for anything else. */
export function parseRoute(hash: string): Route {
  const path = hash.replace(/^#\/?/, "");
  if (path === "gallery") return { page: "gallery" };
  const node = /^node\/(.+)$/.exec(path)?.[1];
  if (node) {
    try {
      return { page: "node", id: decodeURIComponent(node) };
    } catch {
      return { page: "home" };
    }
  }
  return { page: "home" };
}

/** The address of the page of a document. */
export function nodeHref(id: string): string {
  return `#/node/${encodeURIComponent(id)}`;
}
