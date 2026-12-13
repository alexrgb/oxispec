import { useState } from "react";
import type { Doc, Detail, Place } from "../api";
import { Breadcrumb } from "../components/Breadcrumb";
import { Markdown } from "../components/Markdown";
import { Pager } from "../components/Pager";
import { Tabs } from "../components/Tabs";
import { Tag } from "../components/Tag";
import { forReading, neighbours } from "../menuData";
import { nodeHref } from "../route";

export type NodeState =
  | { kind: "loading" }
  | { kind: "missing" }
  | { kind: "failed" }
  | { kind: "ready"; detail: Detail };

/** The ID of a document from a reference to it, which may name a scenario: `REQ-A-1.S1`. */
function baseId(reference: string): string {
  return reference.replace(/\.[A-Za-z][\w-]*$/, "");
}

/** A document as a link when it is one of those the menu has, and as text when it is not. */
function Reference({ id, docs }: { id: string; docs: Doc[] }) {
  const doc = docs.find((d) => d.id === baseId(id));
  return doc ? <a href={nodeHref(doc.id)}>{id}</a> : <span data-state="restricted">{id}</span>;
}

function Places({ places }: { places: Place[] }) {
  return (
    <ul data-part="places">
      {places.map((p) => (
        <li key={`${p.path}:${p.line}:${p.target ?? ""}`}>
          <code>
            {p.path}:{p.line}
          </code>
          {p.symbol?.name ? <> {p.symbol.name}</> : null}
          {p.target && p.target.includes(".") ? <> ({p.target})</> : null}
        </li>
      ))}
    </ul>
  );
}

function Links({ detail, docs }: { detail: Detail; docs: Doc[] }) {
  const outgoing = Object.entries(detail.node.links);
  return (
    <div data-part="links">
      <h3>Links from this document</h3>
      {outgoing.length === 0 ? <p>None.</p> : null}
      <ul>
        {outgoing.map(([kind, ids]) => (
          <li key={kind}>
            {kind}:{" "}
            {ids.map((id, i) => (
              <span key={id}>
                {i > 0 ? ", " : ""}
                <Reference id={id} docs={docs} />
              </span>
            ))}
          </li>
        ))}
      </ul>
      <h3>Links to this document</h3>
      {detail.incoming.length === 0 ? <p>None.</p> : null}
      <ul>
        {detail.incoming.map((link) => (
          <li key={`${link.kind}:${link.id}`}>
            <Reference id={link.id} docs={docs} /> ({link.kind})
            {link.title ? <> {link.title}</> : null}
          </li>
        ))}
      </ul>
    </div>
  );
}

function Trace({ detail }: { detail: Detail }) {
  const trace = detail.trace;
  const implemented = trace?.implemented_by ?? [];
  const verified = trace?.verified_by ?? [];
  const scenarios = trace?.scenarios ?? [];
  return (
    <div data-part="trace">
      <h3>Code that implements it</h3>
      {implemented.length === 0 ? <p>None found.</p> : <Places places={implemented} />}
      <h3>Tests that verify it</h3>
      {verified.length === 0 && scenarios.length === 0 ? <p>None found.</p> : null}
      {verified.length > 0 ? <Places places={verified} /> : null}
      {scenarios.map((s) => (
        <div key={s.anchor ?? s.name}>
          <h3>
            Scenario: {s.name}
            {s.anchor ? ` (${s.anchor})` : ""}
          </h3>
          {s.verified_by.length === 0 ? <p>No test.</p> : <Places places={s.verified_by} />}
        </div>
      ))}
    </div>
  );
}

function Ready({ id, detail, docs, section: first }: { id: string; detail: Detail; docs: Doc[]; section: string }) {
  const [section, setSection] = useState(first);
  const { node } = detail;
  const { previous, next } = neighbours(docs, id);
  // A requirement has no title of its own; the menu has the name of its first requirement.
  const title = node.title ?? docs.find((d) => d.id === id)?.title ?? node.id;
  const label = (d: Doc) => (d.title ? `${d.id} ${d.title}` : d.id);
  const items = [
    { id: "text", label: "Text" },
    { id: "links", label: "Links" },
    ...(detail.trace ? [{ id: "trace", label: "Code and tests" }] : []),
  ];
  return (
    <article data-app="node" data-node={id}>
      <Breadcrumb
        items={[{ label: "Home", href: "#/" }, { label: node.type }, { label: node.id }]}
      />
      <h2>{title}</h2>
      <div data-part="facts">
        <Tag kind="type" value={node.type} />
        {node.status ? <Tag kind="status" value={node.status} /> : null}
        <code>{node.path}</code>
      </div>
      <Tabs label="Parts of the document" items={items} selected={section} onSelect={setSection} />
      <div data-part="section">
        {section === "text" ? <Markdown text={forReading(detail.text ?? "")} /> : null}
        {section === "links" ? <Links detail={detail} docs={docs} /> : null}
        {section === "trace" ? <Trace detail={detail} /> : null}
      </div>
      <Pager
        previous={previous ? { label: label(previous), href: nodeHref(previous.id) } : null}
        next={next ? { label: label(next), href: nodeHref(next.id) } : null}
      />
    </article>
  );
}

// spec: REQ-WEB-0011
// spec: REQ-WEB-0012
/** The page of one document, or why there is none to show. */
export function NodePage({
  id,
  docs,
  state,
  section = "text",
}: {
  id: string;
  docs: Doc[];
  state: NodeState;
  /** The part of the document that is open first. */
  section?: string;
}) {
  if (state.kind === "loading") return <p data-app="node-message">Loading...</p>;
  if (state.kind === "failed") return <p data-app="node-message">The server could not be reached.</p>;
  if (state.kind === "missing") {
    return (
      <div data-app="node-message">
        <Breadcrumb items={[{ label: "Home", href: "#/" }, { label: id }]} />
        <p>
          <code>{id}</code> is not here, or this token may not read it.
        </p>
      </div>
    );
  }
  return <Ready key={id} id={id} detail={state.detail} docs={docs} section={section} />;
}
