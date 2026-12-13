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

export async function fetchTree(token: string | null, get: Fetch = fetch): Promise<Doc[]> {
  const tree = (await apiGet("tree", token, get)) as { nodes?: Doc[] };
  return tree.nodes ?? [];
}

export async function fetchNode(id: string, token: string | null, get: Fetch = fetch): Promise<Detail> {
  return (await apiGet(`nodes/${encodeURIComponent(id)}`, token, get)) as Detail;
}
