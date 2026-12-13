import { describe, expect, it } from "vitest";
import { TOKEN_KEY, takeToken } from "./session";
import { mergeThemes, readProjectThemes, loadProjectThemes } from "./design/projectThemes";
import { STORAGE_KEY, chooseTheme, chosenTheme, currentTheme, shippedThemes, type Store } from "./design/themes";

function memory(): Store & { data: Map<string, string> } {
  const data = new Map<string, string>();
  return {
    data,
    getItem: (k) => data.get(k) ?? null,
    setItem: (k, v) => void data.set(k, v),
    removeItem: (k) => void data.delete(k),
  };
}

describe("the token of a visit", () => {
  // verifies: REQ-WEB-0009.S1
  it("is taken from the address, kept for the tab, and taken out of the address", () => {
    const store = memory();
    const replaced: string[] = [];
    const place = { hash: "#token=oxs_ab12-cd", pathname: "/", search: "?x=1" };
    expect(takeToken(place, store, (url) => replaced.push(url))).toBe("oxs_ab12-cd");
    expect(replaced).toEqual(["/?x=1"]);
    expect(store.data.get(TOKEN_KEY)).toBe("oxs_ab12-cd");
    // A reload has no token in the address, and the tab still has it.
    expect(takeToken({ hash: "", pathname: "/", search: "" }, store, () => replaced.push("again"))).toBe("oxs_ab12-cd");
    expect(replaced).toHaveLength(1);
    // Something else after `#` is no token, and nothing is kept for it.
    const other = memory();
    expect(takeToken({ hash: "#/gallery", pathname: "/", search: "" }, other, () => replaced.push("no"))).toBeNull();
    expect(takeToken({ hash: "#token=a b<script>", pathname: "/", search: "" }, other, () => replaced.push("no"))).toBeNull();
    expect(other.data.size).toBe(0);
  });
});

describe("the themes of the project", () => {
  const index = {
    themes: [
      { id: "ocean", name: "Ocean", mode: "dark", css: "themes/ocean/theme.css" },
      { id: "light", name: "Light", mode: "light", css: "themes/light/theme.css" },
      { id: "bad id", mode: "dark", css: "themes/bad id/theme.css" },
      { id: "nomode", mode: "grey", css: "themes/nomode/theme.css" },
      { id: "elsewhere", mode: "dark", css: "https://evil.example/theme.css" },
    ],
  };

  // verifies: REQ-WEB-0009.S2
  it("are listed with the shipped ones, and a theme of a shipped name replaces it", () => {
    const project = readProjectThemes(index);
    expect(project.map((t) => t.name)).toEqual(["ocean", "light"]);
    const all = mergeThemes(shippedThemes, project);
    expect(all.map((t) => t.name)).toEqual(["light", "dark", "ocean"]);
    expect(all[0]?.href).toBe("themes/light/theme.css");
    expect(all[1]?.href).toBeUndefined();
  });

  // verifies: REQ-WEB-0009.S2
  it("can be chosen and are kept, and a server with none leaves the shipped ones", async () => {
    const all = mergeThemes(shippedThemes, readProjectThemes(index));
    const store = memory();
    chooseTheme(store, "ocean");
    expect(store.data.get(STORAGE_KEY)).toBe("ocean");
    expect(currentTheme(store, false, all)).toBe("ocean");
    // Before the list has come, the name is not known and the system setting shows.
    expect(chosenTheme(store, shippedThemes)).toBeNull();
    expect(chosenTheme(store, all)).toBe("ocean");

    expect(readProjectThemes(null)).toEqual([]);
    expect(readProjectThemes({ themes: "no" })).toEqual([]);
    expect(await loadProjectThemes(async () => ({ ok: false, json: async () => ({}) }))).toEqual([]);
    expect(await loadProjectThemes(async () => Promise.reject(new Error("offline")))).toEqual([]);
    const listed = await loadProjectThemes(async () => ({ ok: true, json: async () => index }));
    expect(listed.map((t) => t.name)).toEqual(["ocean", "light"]);
  });
});
