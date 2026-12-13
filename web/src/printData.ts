import type { Detail, Doc } from "./api";
import { groupByType } from "./menuData";
import type { PrintParams } from "./route";

// spec: REQ-WEB-0018
/** The functionality a document belongs to: the folder it is in. */
export function areaOf(doc: Doc): string {
  const folders = doc.path.split("/").slice(0, -1);
  return folders[folders.length - 1] ?? "";
}

/** The documents the print is of, in the order of the menu. Nothing matching gives nothing. */
export function selectDocs(docs: Doc[], what: PrintParams): Doc[] {
  const ordered = groupByType(docs).flatMap((g) => g.docs);
  if (what.node) return ordered.filter((d) => d.id === what.node);
  return ordered.filter(
    (d) => (!what.type || d.type === what.type) && (!what.area || (d.type === "requirement" && areaOf(d) === what.area)),
  );
}

/** The id of the part of the print that holds a document, as a link inside the print. */
export function anchorOf(id: string): string {
  return `doc-${id}`;
}

export interface Choice {
  value: string;
  label: string;
}

/** What can be printed, to pick from: the whole project, each type, each functionality, and the open document. */
export function choices(
  docs: Doc[],
  current: PrintParams,
  label: { all: string; node: (id: string) => string; type: (type: string) => string; area: (area: string) => string },
): Choice[] {
  const out: Choice[] = [{ value: "all", label: label.all }];
  if (current.node) out.push({ value: `node:${current.node}`, label: label.node(current.node) });
  for (const g of groupByType(docs)) out.push({ value: `type:${g.type}`, label: label.type(g.type) });
  const areas = [...new Set(docs.filter((d) => d.type === "requirement").map(areaOf))].filter(Boolean).sort();
  for (const area of areas) out.push({ value: `area:${area}`, label: label.area(area) });
  return out;
}

/** The choice of a list value back as what to print. */
export function fromChoice(value: string): PrintParams {
  const at = value.indexOf(":");
  if (at < 0) return {};
  const kind = value.slice(0, at);
  const rest = value.slice(at + 1);
  return kind === "node" ? { node: rest } : kind === "type" ? { type: rest } : kind === "area" ? { area: rest } : {};
}

/** The value of the list that stands for what is printed. */
export function toChoice(current: PrintParams): string {
  return current.node ? `node:${current.node}` : current.type ? `type:${current.type}` : current.area ? `area:${current.area}` : "all";
}

export type Fetcher = (id: string) => Promise<Detail>;

/**
 * Reads the documents, a few at a time, in the order given. A document that is not there (404,
 * or one the token may not read) is left out; any other failure stops the reading.
 */
export async function readAll(
  ids: string[],
  fetchOne: Fetcher,
  progress: (done: number) => void,
  isMissing: (error: unknown) => boolean,
  parallel = 6,
): Promise<Detail[]> {
  const out: (Detail | null)[] = ids.map(() => null);
  let next = 0;
  let done = 0;
  const worker = async () => {
    while (next < ids.length) {
      const at = next++;
      try {
        out[at] = await fetchOne(ids[at] ?? "");
      } catch (error) {
        if (!isMissing(error)) throw error;
      }
      done += 1;
      progress(done);
    }
  };
  await Promise.all(Array.from({ length: Math.min(parallel, ids.length) }, worker));
  return out.filter((d): d is Detail => d !== null);
}
