export type Fetch = (url: string, init?: { headers?: Record<string, string> }) => Promise<{
  ok: boolean;
  status: number;
  json(): Promise<unknown>;
}>;

export class ApiError extends Error {
  readonly status: number;

  constructor(status: number, message: string) {
    super(message);
    this.status = status;
  }
}

/** One document of the tree the API lists. */
export interface Doc {
  id: string;
  type: string;
  title: string | null;
  status: string | null;
  path: string;
}

/** A place in code or a test that names a document. */
export interface Place {
  path: string;
  line: number;
  symbol?: { name: string; kind: string } | null;
  target?: string;
}

export interface Trace {
  implemented_by?: Place[];
  verified_by?: Place[];
  scenarios?: { anchor: string | null; name: string; verified_by: Place[] }[];
}

/** One document with what links to it, its text, and (when the token may see it) its trace. */
export interface Detail {
  node: {
    id: string;
    type: string;
    title: string | null;
    status: string | null;
    path: string;
    links: Record<string, string[]>;
  };
  incoming: { id: string; kind: string; type?: string; title?: string | null }[];
  text: string | null;
  trace?: Trace;
}

/** One `GET` to the API of the server the app came from, with the token of the visit. */
export async function apiGet(path: string, token: string | null, get: Fetch = fetch): Promise<unknown> {
  const headers: Record<string, string> = token ? { Authorization: `Bearer ${token}` } : {};
  const reply = await get(`api/v1/${path}`, { headers });
  if (!reply.ok) throw new ApiError(reply.status, `the server answered ${reply.status}`);
  return reply.json();
}

/** The documents the token may read, and the languages the project lists. */
export interface Tree {
  docs: Doc[];
  languages: string[];
  /** The name of the project and the commit it is at, when it is in a repository. */
  project: { name: string; revision: string | null };
}

export async function fetchTree(token: string | null, get: Fetch = fetch): Promise<Tree> {
  const tree = (await apiGet("tree", token, get)) as {
    nodes?: Doc[];
    languages?: string[];
    project?: { name?: string; revision?: string | null };
  };
  return {
    docs: tree.nodes ?? [],
    languages: tree.languages ?? [],
    project: { name: tree.project?.name ?? "", revision: tree.project?.revision ?? null },
  };
}

export async function fetchNode(id: string, token: string | null, get: Fetch = fetch): Promise<Detail> {
  return (await apiGet(`nodes/${encodeURIComponent(id)}`, token, get)) as Detail;
}

/** One hit of a search. A hit that is no node (a plain document) has no ID. */
export interface Hit {
  id: string | null;
  title: string | null;
  type: string | null;
  status: string | null;
  path: string;
  line: number | null;
  section: string | null;
  snippet: string | null;
  partial?: boolean;
  score: number;
}

export async function fetchSearch(
  params: { q: string; type?: string; status?: string },
  token: string | null,
  get: Fetch = fetch,
): Promise<Hit[]> {
  const query = new URLSearchParams({ q: params.q, limit: "25" });
  if (params.type) query.set("type", params.type);
  if (params.status) query.set("status", params.status);
  const found = (await apiGet(`search?${query.toString()}`, token, get)) as { hits?: Hit[] };
  return found.hits ?? [];
}

/** One area of the project: a folder that holds requirements, with what is built and tested. */
export interface Area {
  area: string;
  folder: string;
  requirements: number;
  implemented: number;
  scenarios: number;
  verified: number;
  code: string[];
  tests: string[];
}

/** The structure of the project. `areas` is not there when the project has no `tests` module. */
export interface Structure {
  nodes: number;
  requirements: number;
  scenarios: number;
  links: number;
  errors: number;
  warnings: number;
  types: Record<string, number>;
  statuses: Record<string, Record<string, number>>;
  areas?: Area[];
}

export async function fetchStructure(token: string | null, get: Fetch = fetch): Promise<Structure> {
  return (await apiGet("structure", token, get)) as Structure;
}
