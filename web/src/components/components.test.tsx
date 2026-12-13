import { describe, expect, it } from "vitest";
import { renderToStaticMarkup } from "react-dom/server";
import type { ReactElement } from "react";
import { Button } from "./Button";
import { Tag } from "./Tag";
import { TextField } from "./TextField";
import { Tabs } from "./Tabs";
import { Breadcrumb } from "./Breadcrumb";
import { Tree } from "./Tree";
import { Markdown } from "./Markdown";
import { Pager } from "./Pager";
import { Hit } from "./Hit";
import { Meter } from "./Meter";
import { Select } from "./Select";
import { Gallery, stories } from "../Gallery";
import { tokens } from "../design/tokens";

interface Case {
  ui: string;
  element: ReactElement;
  variant?: string;
  state?: string;
}

const cases: Case[] = [
  { ui: "button", element: <Button variant="primary">x</Button>, variant: "primary", state: "idle" },
  { ui: "button", element: <Button variant="quiet" pressed>x</Button>, variant: "quiet", state: "pressed" },
  { ui: "button", element: <Button disabled>x</Button>, variant: "secondary", state: "disabled" },
  { ui: "tag", element: <Tag kind="status" value="accepted" />, variant: "status", state: "accepted" },
  { ui: "tag", element: <Tag kind="type" value="adr" />, variant: "type", state: "adr" },
  { ui: "textfield", element: <TextField label="a" />, state: "idle" },
  { ui: "textfield", element: <TextField label="a" error="no" />, state: "invalid" },
  { ui: "textfield", element: <TextField label="a" disabled />, state: "disabled" },
  { ui: "tabs", element: <Tabs label="t" selected="a" items={[{ id: "a", label: "A" }]} /> },
  { ui: "breadcrumb", element: <Breadcrumb items={[{ label: "a" }]} /> },
  { ui: "tree", element: <Tree label="t" nodes={[{ id: "a", label: "A" }]} expanded={[]} />, state: "idle" },
  { ui: "tree", element: <Tree label="t" nodes={[]} expanded={[]} />, state: "empty" },
  { ui: "markdown", element: <Markdown text="a" />, state: "idle" },
  { ui: "pager", element: <Pager previous={null} next={null} /> },
  { ui: "hit", element: <Hit title="t" place="p" />, state: "full" },
  { ui: "select", element: <Select label="l" value="a" options={[{ value: "a", label: "A" }]} onChange={() => {}} /> },
  { ui: "meter", element: <Meter label="m" value={1} max={2} />, state: "partial" },
  { ui: "meter", element: <Meter label="m" value={2} max={2} />, state: "full" },
];

describe("components", () => {
  // verifies: REQ-WEB-0003.S1
  it("have a hook for the component and one for its variant and state", () => {
    for (const c of cases) {
      const html = renderToStaticMarkup(c.element);
      expect(html, c.ui).toContain(`data-ui="${c.ui}"`);
      if (c.variant) expect(html).toContain(`data-variant="${c.variant}"`);
      if (c.state) expect(html).toContain(`data-state="${c.state}"`);
    }
    const tabs = renderToStaticMarkup(
      <Tabs label="t" selected="b" items={[{ id: "a", label: "A" }, { id: "b", label: "B" }]} />,
    );
    expect(tabs).toContain('data-part="tab" data-state="idle"');
    expect(tabs).toContain('data-part="tab" data-state="selected"');
  });

  // verifies: REQ-WEB-0003.S2
  it("each have a story, and the gallery shows every story and every token", () => {
    const components = Object.keys(import.meta.glob("./*.tsx"))
      .map((path) => /\.\/(\w+)\.(?:stories|test)?/.exec(path)?.[1] ?? "")
      .filter((name, index, all) => name !== "" && all.indexOf(name) === index);
    const withStories = Object.keys(import.meta.glob("./*.stories.tsx")).map(
      (path) => /\.\/(\w+)\.stories/.exec(path)?.[1],
    );
    for (const name of components.filter((n) => n !== "components")) {
      expect(withStories, `${name} has a story`).toContain(name);
    }
    expect(stories.length).toBeGreaterThanOrEqual(components.length - 1);

    const html = renderToStaticMarkup(<Gallery />);
    for (const story of stories) expect(html).toContain(`data-story="${story.name}"`);
    for (const token of tokens) expect(html).toContain(`data-token="${token.name}"`);
    expect(html).toContain(tokens[0]?.purpose ?? "?");
  });
});
