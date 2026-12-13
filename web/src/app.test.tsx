import { describe, expect, it } from "vitest";
import { renderToStaticMarkup } from "react-dom/server";
import type { Area, Detail, Doc, Hit as ApiHit, Structure } from "./api";
import { Layout } from "./Layout";
import { Menu } from "./Menu";
import { NodePage } from "./pages/NodePage";
import { Markdown } from "./components/Markdown";
import { Pager } from "./components/Pager";
import { menuTree, neighbours, withoutFrontMatter } from "./menuData";
import { nodeHref, parseRoute, searchHref } from "./route";
import { SearchPage } from "./pages/SearchPage";
import { SearchBox } from "./SearchBox";
import { Hit } from "./components/Hit";
import { filtersOf, highlight, scrollFor } from "./searchData";
import { Home } from "./pages/Home";
import { StructurePage, type StructureState } from "./pages/StructurePage";
import { Meter } from "./components/Meter";
import { gapsFirst, percent, statusCounts, totals, typeCounts } from "./structureData";

const doc = (id: string, type: string, title: string): Doc => ({ id, type, title, status: "accepted", path: `x/${id}.md` });

const docs: Doc[] = [
  doc("REQ-AUTH-0002", "requirement", "Password length"),
  doc("ADR-0001", "adr", "Use Postgres"),
  doc("REQ-AUTH-0001", "requirement", "Admin session timeout"),
  doc("REQ-AUTH-0003", "requirement", "Password reset"),
  doc("RISK-1", "risk", "Leak"),
];

const TEXT = `---
id: REQ-AUTH-0001
type: requirement
---
### Requirement: Admin session timeout
The system SHALL end idle sessions.

#### Scenario: Idle admin {#S1}
- **WHEN** 15 minutes pass
- **THEN** the session ends

| Minutes | Result |
| --- | --- |
| 15 | ends |
`;

const detail: Detail = {
  node: {
    id: "REQ-AUTH-0001",
    type: "requirement",
    title: "Admin session timeout",
    status: "accepted",
    path: "oxispec/requirements/auth/admin-session-timeout.md",
    links: { "decided-by": ["ADR-0001"], refines: ["REQ-NOWHERE-0001"] },
  },
  incoming: [
    { id: "REQ-AUTH-0002", kind: "refines", type: "requirement", title: "Password length" },
    { id: "[restricted node]", kind: "verifies" },
  ],
  text: TEXT,
  trace: {
    implemented_by: [{ path: "src/auth.rs", line: 3, symbol: { name: "expire_admin_session", kind: "function_item" } }],
    verified_by: [],
    scenarios: [
      { anchor: "S1", name: "Idle admin", verified_by: [{ path: "tests/auth.rs", line: 1, target: "REQ-AUTH-0001.S1", symbol: { name: "idle", kind: "function_item" } }] },
    ],
  },
};

describe("the menu", () => {
  // verifies: REQ-WEB-0010.S1
  it("has a group for each type, the open document marked and its group expanded", () => {
    const tree = menuTree(docs);
    expect(tree.map((g) => g.label)).toEqual(["requirement (3)", "adr (1)", "risk (1)"]);
    expect(tree[0]?.children?.map((c) => c.id)).toEqual(["REQ-AUTH-0001", "REQ-AUTH-0002", "REQ-AUTH-0003"]);
    expect(tree[0]?.children?.[0]?.href).toBe("#/node/REQ-AUTH-0001");

    const html = renderToStaticMarkup(<Menu state={{ kind: "ready", docs }} open="REQ-AUTH-0002" />);
    expect(html).toContain('href="#/node/REQ-AUTH-0001"');
    expect(html).toContain('href="#/node/REQ-AUTH-0003"');
    expect(html).toContain("REQ-AUTH-0002 Password length");
    expect(html).toContain('data-state="selected"');
    expect(html).toContain('aria-current="page"');
    // The other groups are collapsed: their documents are not in the menu, their names are.
    expect(html).not.toContain('href="#/node/ADR-0001"');
    expect(html).toContain("adr (1)");
    expect(html.indexOf("requirement (3)")).toBeLessThan(html.indexOf("adr (1)"));
  });

  // verifies: REQ-WEB-0010.S2
  it("says why it is empty in words, with no documents in it", () => {
    const cases: [Parameters<typeof Menu>[0]["state"], string][] = [
      [{ kind: "loading" }, "Loading the documents"],
      [{ kind: "no-token" }, "No token"],
      [{ kind: "refused" }, "did not accept this token"],
      [{ kind: "failed" }, "could not be reached"],
      [{ kind: "ready", docs: [] }, "no documents yet"],
    ];
    for (const [state, words] of cases) {
      const html = renderToStaticMarkup(<Menu state={state} open={null} />);
      expect(html, state.kind).toContain(words);
      expect(html).not.toContain("<a ");
    }
  });
});

describe("the page of a document", () => {
  // verifies: REQ-WEB-0011.S1
  it("has the facts, the text without the front matter, the links and the trace", () => {
    expect(withoutFrontMatter(TEXT).startsWith("### Requirement: Admin session timeout")).toBe(true);
    const page = renderToStaticMarkup(<NodePage id="REQ-AUTH-0001" docs={docs} state={{ kind: "ready", detail }} />);
    expect(page).toContain("<h2>Admin session timeout</h2>");
    expect(page).toContain('data-ui="tag" data-variant="type" data-state="requirement"');
    expect(page).toContain('data-ui="tag" data-variant="status" data-state="accepted"');
    expect(page).toContain("oxispec/requirements/auth/admin-session-timeout.md");
    expect(page).toContain("<h3>Requirement: Admin session timeout</h3>");
    expect(page).toContain("<li><strong>WHEN</strong> 15 minutes pass</li>");
    expect(page).toContain("<table>");
    expect(page).not.toContain("type: requirement");
    // The anchor of a scenario is for links, not for reading.
    expect(page).toContain("<h4>Scenario: Idle admin</h4>");
    expect(page).not.toContain("{#S1}");

    const links = renderToStaticMarkup(<NodePage id="REQ-AUTH-0001" docs={docs} state={{ kind: "ready", detail }} section="links" />);
    expect(links).toContain('<a href="#/node/ADR-0001">ADR-0001</a>');
    expect(links).toContain('<a href="#/node/REQ-AUTH-0002">REQ-AUTH-0002</a>');
    // A document the menu does not have is text, not a link.
    expect(links).not.toContain('href="#/node/REQ-NOWHERE-0001"');
    expect(links).toContain("REQ-NOWHERE-0001");

    const trace = renderToStaticMarkup(<NodePage id="REQ-AUTH-0001" docs={docs} state={{ kind: "ready", detail }} section="trace" />);
    expect(trace).toContain("src/auth.rs:3");
    expect(trace).toContain("expire_admin_session");
    expect(trace).toContain("tests/auth.rs:1");
    expect(trace).toContain("Scenario: Idle admin (S1)");
  });

  // verifies: REQ-WEB-0011.S2
  it("shows text that is not trusted as text, and runs nothing from it", () => {
    const html = renderToStaticMarkup(
      <Markdown
        text={[
          "<script>alert(1)</script>",
          "",
          "[click](javascript:alert(1))",
          "",
          "<img src=x onerror=alert(1)>",
          "",
          "![pixel](https://tracker.example/p.png)",
          "",
          "[fine](https://example.com/page)",
        ].join("\n")}
      />,
    );
    expect(html).not.toContain("<script");
    expect(html).not.toContain("<img src=x");
    expect(html).not.toContain("onerror=\"");
    expect(html).not.toMatch(/href="javascript:/i);
    expect(html).toContain("&lt;script&gt;");
    expect(html).toContain("&lt;img");
    const dead = /<a[^>]*>click<\/a>/.exec(html)?.[0] ?? "";
    expect(dead).toBe("<a>click</a>");
    expect(html).toContain('href="https://example.com/page" rel="noopener noreferrer" target="_blank"');
  });
});

describe("where a page is", () => {
  // verifies: REQ-WEB-0012.S1
  it("has the path and the neighbours of its type, and none that are not there", () => {
    expect(parseRoute("#/node/REQ-AUTH-0001")).toEqual({ page: "node", id: "REQ-AUTH-0001" });
    expect(parseRoute(nodeHref("a b/c"))).toEqual({ page: "node", id: "a b/c" });
    expect(parseRoute("#/gallery")).toEqual({ page: "gallery" });
    expect(parseRoute("#/node/%E0%A4%A")).toEqual({ page: "home" });
    expect(parseRoute("")).toEqual({ page: "home" });

    const around = (id: string) => {
      const { previous, next } = neighbours(docs, id);
      return [previous?.id ?? null, next?.id ?? null];
    };
    expect(around("REQ-AUTH-0001")).toEqual([null, "REQ-AUTH-0002"]);
    expect(around("REQ-AUTH-0002")).toEqual(["REQ-AUTH-0001", "REQ-AUTH-0003"]);
    expect(around("REQ-AUTH-0003")).toEqual(["REQ-AUTH-0002", null]);
    expect(around("ADR-0001")).toEqual([null, null]);
    expect(around("REQ-NOPE-1")).toEqual([null, null]);

    const page = renderToStaticMarkup(<NodePage id="REQ-AUTH-0002" docs={docs} state={{ kind: "ready", detail: { ...detail, node: { ...detail.node, id: "REQ-AUTH-0002" } } }} />);
    expect(page).toContain('<a href="#/">Home</a>');
    expect(page).toContain("<span>requirement</span>");
    expect(page).toContain('aria-current="page">REQ-AUTH-0002');
    expect(page).toContain('rel="prev" href="#/node/REQ-AUTH-0001"');
    expect(page).toContain('rel="next" href="#/node/REQ-AUTH-0003"');
    const first = renderToStaticMarkup(<Pager previous={null} next={{ label: "n", href: "#/node/n" }} />);
    expect(first).not.toContain('rel="prev"');
  });

  // verifies: REQ-WEB-0012.S2
  it("says that a document is not here, with the menu around it, and does not link what may not be read", () => {
    const html = renderToStaticMarkup(
      <Layout menu={<Menu state={{ kind: "ready", docs }} open={null} />}>
        <NodePage id="REQ-GONE-0001" docs={docs} state={{ kind: "missing" }} />
      </Layout>,
    );
    expect(html).toContain("REQ-GONE-0001</code> is not here, or this token may not read it");
    expect(html).toContain('data-app="menu"');
    expect(html).toContain("requirement (3)");

    const links = renderToStaticMarkup(<NodePage id="REQ-AUTH-0001" docs={docs} state={{ kind: "ready", detail }} section="links" />);
    expect(links).toContain('<span data-state="restricted">[restricted node]</span>');
    expect(links).not.toContain("href=\"#/node/%5Brestricted");
  });
});

const hit = (over: Partial<ApiHit>): ApiHit => ({
  id: "REQ-AUTH-0001",
  title: "Admin session timeout",
  type: "requirement",
  status: "accepted",
  path: "specs/auth/admin-session-timeout.md",
  line: 13,
  section: "Requirement: Admin session timeout > Scenario: Idle admin {#S1}",
  snippet: "The system SHALL end an idle administrator **session** after the **timeout**.",
  score: 1,
  ...over,
});

describe("the search", () => {
  // verifies: REQ-WEB-0013.S1
  it("has the hits with their facts, the words marked and filters that keep each other", () => {
    expect(searchHref({ q: "session timeout" })).toBe("#/search?q=session+timeout");
    expect(parseRoute("#/search?q=session+timeout&type=adr&status=accepted")).toEqual({
      page: "search",
      q: "session timeout",
      type: "adr",
      status: "accepted",
    });
    expect(parseRoute("#/search")).toEqual({ page: "search", q: "" });
    expect(filtersOf(docs)).toEqual({ types: ["adr", "requirement", "risk"], statuses: ["accepted"] });

    const hits = [
      hit({}),
      hit({ id: "REQ-AUTH-0003", title: "Password reset", partial: true, status: "draft", line: null }),
      hit({ id: null, title: null, type: null, status: null, path: "specs/notes/plain.md", line: 5, section: "Harbour notes > Cranes" }),
      hit({ id: "REQ-HIDDEN-0001", title: "Hidden" }),
    ];
    const page = renderToStaticMarkup(
      <SearchPage params={{ q: "session", type: "requirement" }} docs={docs} state={{ kind: "ready", hits }} />,
    );
    expect(page).toContain("4 hits");
    expect(page).toContain('<a href="#/node/REQ-AUTH-0001">Admin session timeout</a>');
    expect(page).toContain('data-ui="tag" data-variant="type" data-state="requirement"');
    expect(page).toContain("<mark>session</mark>");
    expect(page).toContain("Requirement: Admin session timeout &gt; Scenario: Idle admin");
    expect(page).toContain("specs/auth/admin-session-timeout.md:13");
    expect(page).not.toContain("{#S1}");
    // A hit for some of the words says so; a hit with no line shows the path alone.
    expect(page).toContain("some of the words");
    expect(page).toContain(">specs/auth/admin-session-timeout.md</code>");
    // A document that is not a node, and one the menu does not have, are not links.
    expect(page).toContain("<h3 data-part=\"title\">specs/notes/plain.md</h3>");
    expect(page).toContain("<h3 data-part=\"title\">Hidden</h3>");
    // The links of the filters keep the words and the other filter; the one that is on turns off.
    expect(page).toContain('href="#/search?q=session" aria-current="true" data-state="selected">requirement');
    expect(page).toContain('<a href="#/search?q=session&amp;type=requirement&amp;status=accepted">accepted</a>');
    expect(page).toContain('<a href="#/search?q=session&amp;type=adr">adr</a>');

    const form = renderToStaticMarkup(<SearchBox words="session" />);
    expect(form).toContain('role="search"');
    expect(form).toContain('value="session"');
  });

  // verifies: REQ-WEB-0013.S2
  it("says in words why there are no hits", () => {
    const cases: [string, Parameters<typeof SearchPage>[0]["state"], string][] = [
      ["", { kind: "loading" }, "Type some words"],
      ["   ", { kind: "loading" }, "Type some words"],
      ["x", { kind: "loading" }, "Searching..."],
      ["x", { kind: "refused" }, "did not accept this token"],
      ["x", { kind: "failed" }, "could not be reached"],
      ["x", { kind: "ready", hits: [] }, "Nothing found for these words."],
    ];
    for (const [q, state, words] of cases) {
      const html = renderToStaticMarkup(<SearchPage params={{ q }} docs={docs} state={state} />);
      expect(html, `${q}/${state.kind}`).toContain(words);
      expect(html).not.toContain('data-ui="hit"');
    }
  });
});

describe("the marked words", () => {
  // verifies: REQ-WEB-0014.S1
  it("are elements, and everything else in a snippet is text", () => {
    expect(highlight("a **b** c **d**")).toEqual([
      { text: "a ", marked: false },
      { text: "b", marked: true },
      { text: " c ", marked: false },
      { text: "d", marked: true },
    ]);
    expect(highlight("no marks")).toEqual([{ text: "no marks", marked: false }]);
    expect(highlight("lone ** mark")).toEqual([{ text: "lone ** mark", marked: false }]);
    expect(highlight("")).toEqual([]);

    const two = renderToStaticMarkup(<Hit title="t" place="p" snippet={highlight("a **b** c **d**")} />);
    expect(two.match(/<mark>/g)).toHaveLength(2);
    expect(two).toContain("<mark>b</mark><span> c </span>");

    const evil = renderToStaticMarkup(
      <Hit title="t" place="p" snippet={highlight("<img src=x onerror=alert(1)><script>x</script> **")} />,
    );
    expect(evil).not.toContain("<script");
    expect(evil).not.toContain("<img");
    expect(evil).not.toContain("<mark>");
    expect(evil).toContain("&lt;script&gt;");
    expect(evil).toContain(" **");
  });
});

describe("the menu is scrolled to the open document", () => {
  // verifies: REQ-WEB-0010.S3
  it("puts a document far down in the middle, and leaves one that is in view", () => {
    const menu = { height: 400, scroll: 0 };
    expect(scrollFor({ top: 30, height: 20 }, menu)).toBe(0);
    expect(scrollFor({ top: 1000, height: 20 }, menu)).toBe(810);
    // Seen already, after the reader has scrolled: it stays.
    expect(scrollFor({ top: 1000, height: 20 }, { height: 400, scroll: 900 })).toBe(900);
    // Above the part that is shown: it comes back into the middle, never below the top.
    expect(scrollFor({ top: 100, height: 20 }, { height: 400, scroll: 900 })).toBe(0);
  });
});

const area = (over: Partial<Area>): Area => ({
  area: "auth",
  folder: "specs/requirements/auth",
  requirements: 2,
  implemented: 2,
  scenarios: 3,
  verified: 3,
  code: ["src/auth.rs"],
  tests: ["tests/auth.rs"],
  ...over,
});

const structure = (areas?: Area[]): Structure => ({
  nodes: 5,
  requirements: 3,
  scenarios: 4,
  links: 2,
  errors: 0,
  warnings: 0,
  types: { requirement: 3, adr: 1, risk: 1 },
  statuses: { requirement: { accepted: 2, draft: 1 }, adr: { accepted: 1 }, risk: { draft: 1 } },
  ...(areas ? { areas } : {}),
});

const FULL = area({});
const GAP = area({ area: "billing", folder: "specs/requirements/billing", requirements: 1, implemented: 0, scenarios: 1, verified: 0, code: [], tests: [] });

describe("the structure", () => {
  // verifies: REQ-WEB-0015.S1
  it("has the counts, the totals as meters, and each area with its files, the one with a gap first", () => {
    expect(parseRoute("#/structure")).toEqual({ page: "structure" });
    expect(percent(1, 3)).toBe(33.3);
    expect(percent(0, 0)).toBe(100);
    expect(totals([FULL, GAP])).toEqual({ requirements: 3, implemented: 2, scenarios: 4, verified: 3 });
    expect(gapsFirst([FULL, GAP]).map((a) => a.area)).toEqual(["billing", "auth"]);
    expect(typeCounts(structure())).toEqual([["requirement", 3], ["adr", 1], ["risk", 1]]);
    expect(statusCounts(structure())).toEqual([["accepted", 3], ["draft", 2]]);

    const page = renderToStaticMarkup(<StructurePage state={{ kind: "ready", structure: structure([FULL, GAP]) }} />);
    expect(page).toContain("<h3>Documents (5)</h3>");
    expect(page).toContain('data-ui="tag" data-variant="type" data-state="requirement">requirement</span> 3');
    expect(page).toContain('data-ui="tag" data-variant="status" data-state="draft">draft</span> 2');
    // The totals: two of three requirements, three of four scenarios.
    expect(page).toContain('aria-label="Requirements implemented" aria-valuemin="0" aria-valuemax="3" aria-valuenow="2"');
    expect(page).toContain('aria-label="Scenarios verified" aria-valuemin="0" aria-valuemax="4" aria-valuenow="3"');
    // The area with the gap is first and its meter is not full; the other is full.
    expect(page.indexOf("billing")).toBeLessThan(page.indexOf("<strong>auth</strong>"));
    expect(page).toContain('data-ui="meter" data-state="partial"');
    expect(page).toContain('data-part="area" data-state="partial"');
    expect(page).toContain('data-part="area" data-state="full"');
    expect(page).toContain("<code>src/auth.rs</code>");
    expect(page).toContain("<code>tests/auth.rs</code>");
    expect(page).toContain("Code (0)");

    const meter = renderToStaticMarkup(<Meter label="x" value={1} max={4} />);
    expect(meter).toContain("width:25%");
    expect(meter).toContain("1 / 4");
  });

  // verifies: REQ-WEB-0015.S2
  it("has the counts alone without areas, and says in words why there is nothing", () => {
    const alone = renderToStaticMarkup(<StructurePage state={{ kind: "ready", structure: structure() }} />);
    expect(alone).toContain("Documents (5)");
    expect(alone).toContain("Nothing is known about the code");
    expect(alone).not.toContain('data-ui="meter"');

    const cases: [StructureState, string][] = [
      [{ kind: "loading" }, "Loading the structure"],
      [{ kind: "hidden" }, "may not see the structure"],
      [{ kind: "refused" }, "did not accept this token"],
      [{ kind: "failed" }, "could not be reached"],
    ];
    for (const [state, words] of cases) {
      const html = renderToStaticMarkup(<StructurePage state={state} />);
      expect(html, state.kind).toContain(words);
      expect(html).not.toContain("Documents (");
    }
  });
});

describe("the home page", () => {
  // verifies: REQ-WEB-0016.S1
  it("gives the overview with the structure, only the count without it, and the menu links to the structure", () => {
    const withAreas = renderToStaticMarkup(<Home docs={docs} structure={{ kind: "ready", structure: structure([FULL, GAP]) }} />);
    expect(withAreas).toContain("5 documents in this project.");
    expect(withAreas).toContain("3 requirements, 66.6% implemented;");
    expect(withAreas).toContain("4 scenarios, 75% verified.");
    expect(withAreas).toContain('href="#/structure"');

    for (const state of [{ kind: "ready", structure: structure() }, { kind: "hidden" }, { kind: "loading" }] as StructureState[]) {
      const bare = renderToStaticMarkup(<Home docs={docs} structure={state} />);
      expect(bare, state.kind).toContain("5 documents in this project.");
      expect(bare).not.toContain("implemented;");
      expect(bare).toContain('href="#/structure"');
    }

    const menu = renderToStaticMarkup(<Menu state={{ kind: "ready", docs }} open={null} />);
    expect(menu).toContain('<a data-part="structure" href="#/structure">Structure of the project</a>');
    const open = renderToStaticMarkup(<Menu state={{ kind: "ready", docs }} open={null} page="structure" />);
    expect(open).toContain('href="#/structure" aria-current="page"');
  });
});
