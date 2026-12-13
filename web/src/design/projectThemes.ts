import type { Mode, Theme } from "./themes";

const ID = /^[\w-]+$/;

/** The themes of the project that the server lists, from `themes/index.json`. */
// spec: REQ-WEB-0009
export function readProjectThemes(index: unknown): Theme[] {
  const list = (index as { themes?: unknown } | null)?.themes;
  if (!Array.isArray(list)) return [];
  const themes: Theme[] = [];
  for (const entry of list as Record<string, unknown>[]) {
    const { id, mode, css } = entry ?? {};
    if (typeof id !== "string" || !ID.test(id)) continue;
    if (mode !== "light" && mode !== "dark") continue;
    if (typeof css !== "string" || css !== `themes/${id}/theme.css`) continue;
    themes.push({ name: id, mode: mode as Mode, css: "", href: css });
  }
  return themes;
}

// spec: REQ-WEB-0009
/** The shipped themes and those of the project. A project theme of a shipped name replaces it. */
export function mergeThemes(shipped: Theme[], project: Theme[]): Theme[] {
  const merged = shipped.map((t) => project.find((p) => p.name === t.name) ?? t);
  return [...merged, ...project.filter((p) => !shipped.some((t) => t.name === p.name))];
}

/** Asks the server for the themes of the project. Without any, or with a server that has no
 *  such list (the dev server), there are none. */
export async function loadProjectThemes(
  get: (url: string) => Promise<{ ok: boolean; json(): Promise<unknown> }> = fetch,
): Promise<Theme[]> {
  try {
    const reply = await get("themes/index.json");
    return reply.ok ? readProjectThemes(await reply.json()) : [];
  } catch {
    return [];
  }
}

/** Puts the style sheet of each project theme in the page, once. */
export function linkThemes(doc: Document, themes: Theme[]): void {
  for (const theme of themes) {
    if (!theme.href || doc.querySelector(`link[data-theme-of="${theme.name}"]`)) continue;
    const link = doc.createElement("link");
    link.rel = "stylesheet";
    link.href = theme.href;
    link.dataset.themeOf = theme.name;
    doc.head.appendChild(link);
  }
}
