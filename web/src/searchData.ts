import type { Doc } from "./api";

export interface Part {
  text: string;
  /** Whether the words are ones that were matched. */
  marked: boolean;
}

// spec: REQ-WEB-0014
/**
 * A snippet of the search as parts: the words between `**` are marked, the rest is text. A `**`
 * that has no pair is text. Nothing is read as HTML; the parts are shown as text.
 */
export function highlight(snippet: string): Part[] {
  const pieces = snippet.split("**");
  // An odd number of pieces has every `**` paired; with an even number the last one is not.
  const paired = pieces.length % 2 === 1 ? pieces.length : pieces.length - 1;
  const parts: Part[] = [];
  for (let i = 0; i < pieces.length; i += 1) {
    const text = i < paired ? (pieces[i] ?? "") : `**${pieces[i] ?? ""}`;
    if (text === "") continue;
    const marked = i < paired && i % 2 === 1;
    const last = parts[parts.length - 1];
    if (last && last.marked === marked) last.text += text;
    else parts.push({ text, marked });
  }
  return parts;
}

/** A heading or a snippet as it is read: the `{#S1}` anchor of a scenario is for links. */
export function withoutAnchors(text: string): string {
  return text.replace(/\s*\{#[\w-]+\}/g, "");
}

/** The types and the statuses the documents have, to filter a search by. */
export function filtersOf(docs: Doc[]): { types: string[]; statuses: string[] } {
  const unique = (values: (string | null)[]) =>
    [...new Set(values.filter((v): v is string => !!v))].sort();
  return { types: unique(docs.map((d) => d.type)), statuses: unique(docs.map((d) => d.status)) };
}

// spec: REQ-WEB-0010
/**
 * Where to scroll a menu so that an item is in the middle of it. An item that is in view leaves the
 * menu where it is. The top of the item is counted from the top of the whole menu.
 */
export function scrollFor(item: { top: number; height: number }, menu: { height: number; scroll: number }): number {
  const inView = item.top >= menu.scroll && item.top + item.height <= menu.scroll + menu.height;
  if (inView) return menu.scroll;
  return Math.max(0, Math.round(item.top - (menu.height - item.height) / 2));
}
