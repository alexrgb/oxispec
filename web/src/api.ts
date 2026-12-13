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

/** One `GET` to the API of the server the app came from, with the token of the visit. */
export async function apiGet(path: string, token: string | null, get: Fetch = fetch): Promise<unknown> {
  const headers: Record<string, string> = token ? { Authorization: `Bearer ${token}` } : {};
  const reply = await get(`api/v1/${path}`, { headers });
  if (!reply.ok) throw new ApiError(reply.status, `the server answered ${reply.status}`);
  return reply.json();
}

/** How many documents the project has, from its tree. */
export async function countDocuments(token: string | null, get: Fetch = fetch): Promise<number> {
  const tree = (await apiGet("tree", token, get)) as { nodes?: unknown[] };
  return tree.nodes?.length ?? 0;
}
