import type { Doc } from "./api";
import { nodeHref } from "./route";
import type { TreeNode } from "./components/Tree";

/** The ID of a document from a reference to it, which may name a scenario: `REQ-A-1.S1`. */
export function baseId(reference: string): string {
  return reference.replace(/\.[A-Za-z][\w-]*$/, "");
}

/** The types in the order a reader looks for them; any other follows, by name. */
const TYPE_ORDER = ["requirement", "adr", "change", "test-case", "test-plan", "risk", "debt"];

function typeRank(type: string): number {
  const at = TYPE_ORDER.indexOf(type);
  return at < 0 ? TYPE_ORDER.length : at;
}

function byId(a: Doc, b: Doc): number {
  return a.id < b.id ? -1 : a.id > b.id ? 1 : 0;
}

/** The documents of each type, the types in reading order and the documents by ID. */
export function groupByType(docs: Doc[]): { type: string; docs: Doc[] }[] {
  const groups = new Map<string, Doc[]>();
  for (const doc of docs) groups.set(doc.type, [...(groups.get(doc.type) ?? []), doc]);
  return [...groups.entries()]
    .sort(([a], [b]) => typeRank(a) - typeRank(b) || (a < b ? -1 : a > b ? 1 : 0))
    .map(([type, list]) => ({ type, docs: [...list].sort(byId) }));
}

export function groupId(type: string): string {
  return `group:${type}`;
}

// spec: REQ-WEB-0010
/** The menu as a tree: a group for each type, each document a link to its page. */
export function menuTree(docs: Doc[]): TreeNode[] {
  return groupByType(docs).map(({ type, docs: list }) => ({
    id: groupId(type),
    label: `${type} (${list.length})`,
    children: list.map((doc) => ({
      id: doc.id,
      label: doc.title ? `${doc.id} ${doc.title}` : doc.id,
      href: nodeHref(doc.id),
    })),
  }));
}

/** The groups to show open: that of the open document. */
export function expandedGroups(docs: Doc[], open: string | null): string[] {
  const doc = docs.find((d) => d.id === open);
  return doc ? [groupId(doc.type)] : [];
}

// spec: REQ-WEB-0012
/** The document before and the one after, among those of its type, in the order of the menu. */
export function neighbours(docs: Doc[], id: string): { previous: Doc | null; next: Doc | null } {
  const type = docs.find((d) => d.id === id)?.type;
  const list = groupByType(docs).find((g) => g.type === type)?.docs ?? [];
  const at = list.findIndex((d) => d.id === id);
  if (at < 0) return { previous: null, next: null };
  return { previous: list[at - 1] ?? null, next: list[at + 1] ?? null };
}

/** The text of a document without its front matter. */
export function withoutFrontMatter(text: string): string {
  const unix = text.replace(/\r\n/g, "\n");
  const match = /^---\n[\s\S]*?\n---[ \t]*(\n|$)/.exec(unix);
  return (match ? unix.slice(match[0].length) : unix).trim();
}

/** The text of a document as it is read: no front matter, and no `{#S1}` after a heading. */
export function forReading(text: string): string {
  return withoutFrontMatter(text).replace(/^(#{1,6} .*?)[ \t]*\{#[\w-]+\}[ \t]*$/gm, "$1");
}
