import type { MouseEvent } from "react";
import type { Detail, Doc } from "../api";
import { Button } from "../components/Button";
import { Markdown } from "../components/Markdown";
import { Select } from "../components/Select";
import { Tag } from "../components/Tag";
import { useT } from "../i18n/context";
import { baseId, forReading } from "../menuData";
import { anchorOf, choices, fromChoice, selectDocs, toChoice } from "../printData";
import { printHref, type PrintParams } from "../route";
import "./print.css";

export type PrintState =
  | { kind: "loading"; done: number; total: number }
  | { kind: "refused" }
  | { kind: "failed" }
  | { kind: "ready"; details: Detail[] };

export interface PrintViewProps {
  what: PrintParams;
  docs: Doc[];
  project: { name: string; revision: string | null };
  /** Today, written the way the reader reads dates. */
  date: string;
  state: PrintState;
}

/** A link inside the print to a document that is in it; any other reference is text. */
function Reference({ id, inPrint }: { id: string; inPrint: Set<string> }) {
  const base = baseId(id);
  return inPrint.has(base) ? (
    <a href={`#${anchorOf(base)}`} data-part="internal">
      {id}
    </a>
  ) : (
    <span data-state="restricted">{id}</span>
  );
}

function Links({ detail, inPrint }: { detail: Detail; inPrint: Set<string> }) {
  const t = useT();
  const outgoing = Object.entries(detail.node.links);
  if (outgoing.length === 0 && detail.incoming.length === 0) return null;
  return (
    <div data-part="links">
      {outgoing.length > 0 ? <h3>{t("node.links_from")}</h3> : null}
      <ul>
        {outgoing.map(([kind, ids]) => (
          <li key={kind}>
            {kind}:{" "}
            {ids.map((id, i) => (
              <span key={id}>
                {i > 0 ? ", " : ""}
                <Reference id={id} inPrint={inPrint} />
              </span>
            ))}
          </li>
        ))}
      </ul>
      {detail.incoming.length > 0 ? <h3>{t("node.links_to")}</h3> : null}
      <ul>
        {detail.incoming.map((link) => (
          <li key={`${link.kind}:${link.id}`}>
            <Reference id={link.id} inPrint={inPrint} /> ({link.kind}){link.title ? <> {link.title}</> : null}
          </li>
        ))}
      </ul>
    </div>
  );
}

/** Inside the print a link to a document goes there on the screen too, without a change of page. */
function followInside(event: MouseEvent) {
  const link = (event.target as HTMLElement).closest<HTMLAnchorElement>('a[href^="#doc-"]');
  if (!link) return;
  event.preventDefault();
  document.getElementById(link.getAttribute("href")?.slice(1) ?? "")?.scrollIntoView();
}

// spec: REQ-WEB-0018
// spec: REQ-WEB-0019
/** The documents chosen as one document to print: a cover, the contents, and each document. */
export function PrintView({ what, docs, project, date, state }: PrintViewProps) {
  const t = useT();
  const chosen = selectDocs(docs, what);
  const controls = (
    <div data-part="controls">
      <Select
        label={t("print.scope")}
        value={toChoice(what)}
        onChange={(value) => (window.location.hash = printHref({ ...fromChoice(value), theme: what.theme }))}
        options={choices(docs, what, {
          all: t("print.scope.all"),
          node: (id) => t("print.scope.node", { id }),
          type: (type) => t("print.scope.type", { type }),
          area: (area) => t("print.scope.area", { area }),
        })}
      />
      <Button variant="primary" disabled={state.kind !== "ready"} onClick={() => window.print()}>
        {t("print.save")}
      </Button>
    </div>
  );
  const shell = (state: string, body: React.ReactNode) => (
    <div data-app="print" data-state={state}>
      <h2 data-part="heading">{t("print.title")}</h2>
      {controls}
      {body}
    </div>
  );
  if (chosen.length === 0 && docs.length > 0) return shell("empty", <p data-part="message">{t("print.empty")}</p>);
  if (state.kind === "refused") return shell("refused", <p data-part="message">{t("error.refused")}</p>);
  if (state.kind === "failed") return shell("failed", <p data-part="message">{t("error.unreachable")}</p>);
  if (state.kind === "loading") {
    return shell("loading", <p data-part="message">{t("print.loading", { done: state.done, total: state.total })}</p>);
  }
  const inPrint = new Set(state.details.map((d) => d.node.id));
  const titleOf = (d: Detail) => d.node.title ?? docs.find((x) => x.id === d.node.id)?.title ?? d.node.id;
  return (
    <div data-app="print" data-state="ready" onClick={followInside}>
      <h2 data-part="heading">{t("print.title")}</h2>
      {controls}
      <section data-part="cover">
        <h1>{project.name}</h1>
        <p>{t("print.date", { date })}</p>
        {project.revision ? <p>{t("print.revision", { revision: project.revision })}</p> : null}
        <p>{t("print.documents", { count: state.details.length })}</p>
      </section>
      <nav data-part="toc" aria-label={t("print.contents")}>
        <h2>{t("print.contents")}</h2>
        <ol>
          {state.details.map((d) => (
            <li key={d.node.id}>
              <a href={`#${anchorOf(d.node.id)}`}>
                {d.node.id} {titleOf(d)}
              </a>
            </li>
          ))}
        </ol>
      </nav>
      {state.details.map((d) => (
        <article key={d.node.id} id={anchorOf(d.node.id)} data-part="document">
          <h2>
            {d.node.id} {titleOf(d)}
          </h2>
          <div data-part="facts">
            <Tag kind="type" value={d.node.type} />
            {d.node.status ? <Tag kind="status" value={d.node.status} /> : null}
            <code>{d.node.path}</code>
          </div>
          <Markdown text={forReading(d.text ?? "")} />
          <Links detail={d} inPrint={inPrint} />
        </article>
      ))}
    </div>
  );
}
