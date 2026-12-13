export interface SearchParams {
  q: string;
  type?: string;
  status?: string;
}

export type Route =
  | { page: "home" }
  | { page: "gallery" }
  | { page: "structure" }
  | { page: "node"; id: string }
  | ({ page: "search" } & SearchParams);

// spec: REQ-WEB-0011
// spec: REQ-WEB-0013
// spec: REQ-WEB-0015
/** The page an address names: `#/node/ID`, `#/search?q=...`, `#/gallery`, and home for anything else. */
export function parseRoute(hash: string): Route {
  const path = hash.replace(/^#\/?/, "");
  if (path === "gallery") return { page: "gallery" };
  if (path === "structure") return { page: "structure" };
  if (path === "search" || path.startsWith("search?")) {
    const params = new URLSearchParams(path.slice("search".length + 1));
    const route: Route = { page: "search", q: params.get("q") ?? "" };
    const type = params.get("type");
    const status = params.get("status");
    if (type) route.type = type;
    if (status) route.status = status;
    return route;
  }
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

/** The address of a search: the words, and the type and the status when there are some. */
export function searchHref(params: SearchParams): string {
  const query = new URLSearchParams({ q: params.q });
  if (params.type) query.set("type", params.type);
  if (params.status) query.set("status", params.status);
  return `#/search?${query.toString()}`;
}
