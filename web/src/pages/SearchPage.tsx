import type { Hit as ApiHit } from "../api";
import { Breadcrumb } from "../components/Breadcrumb";
import { Hit } from "../components/Hit";
import { filtersOf, highlight, withoutAnchors } from "../searchData";
import type { Doc } from "../api";
import { nodeHref, searchHref, type SearchParams } from "../route";

export type SearchState =
  | { kind: "loading" }
  | { kind: "refused" }
  | { kind: "failed" }
  | { kind: "ready"; hits: ApiHit[] };

const MESSAGES = {
  loading: "Searching...",
  refused: "The server did not accept this token. Open the address that oxispec web printed.",
  failed: "The server could not be reached.",
};

/** A row of links that narrows the hits by one thing; the one that is on is marked, and it turns itself off. */
function Filter({
  label,
  values,
  current,
  href,
}: {
  label: string;
  values: string[];
  current: string | undefined;
  href: (value: string | undefined) => string;
}) {
  if (values.length === 0) return null;
  return (
    <nav data-part="filter" aria-label={label}>
      <span>{label}:</span>
      {values.map((v) =>
        v === current ? (
          <a key={v} href={href(undefined)} aria-current="true" data-state="selected">
            {v}
          </a>
        ) : (
          <a key={v} href={href(v)}>
            {v}
          </a>
        ),
      )}
    </nav>
  );
}

// spec: REQ-WEB-0013
/** The hits of a search, or in their place why there are none. */
export function SearchPage({ params, docs, state }: { params: SearchParams; docs: Doc[]; state: SearchState }) {
  const { types, statuses } = filtersOf(docs);
  const heading = (
    <>
      <Breadcrumb items={[{ label: "Home", href: "#/" }, { label: "Search" }]} />
      <h2>{params.q ? `Search: ${params.q}` : "Search"}</h2>
    </>
  );
  const message = (text: string) => (
    <div data-app="search-page">
      {heading}
      <p data-part="message">{text}</p>
    </div>
  );
  if (params.q.trim() === "") return message("Type some words in the box to search the documents.");
  if (state.kind !== "ready") return message(MESSAGES[state.kind]);
  const known = new Map(docs.map((d) => [d.id, d]));
  return (
    <div data-app="search-page">
      {heading}
      <Filter
        label="Type"
        values={types}
        current={params.type}
        href={(type) => searchHref({ ...params, type: type ?? "" })}
      />
      <Filter
        label="Status"
        values={statuses}
        current={params.status}
        href={(status) => searchHref({ ...params, status: status ?? "" })}
      />
      {state.hits.length === 0 ? (
        <p data-part="message">Nothing found for these words.</p>
      ) : (
        <>
          <p data-part="count">
            {state.hits.length} hit{state.hits.length === 1 ? "" : "s"}
          </p>
          {state.hits.map((hit, i) => (
            <Hit
              key={`${hit.path}:${hit.line ?? ""}:${i}`}
              title={hit.title ?? hit.path}
              // A node the menu has is a link; one the token may not read is not.
              href={hit.id && known.has(hit.id) ? nodeHref(hit.id) : undefined}
              type={hit.type}
              status={hit.status}
              section={hit.section ? withoutAnchors(hit.section) : hit.section}
              place={hit.line ? `${hit.path}:${hit.line}` : hit.path}
              partial={hit.partial}
              snippet={hit.snippet ? highlight(withoutAnchors(hit.snippet)) : undefined}
            />
          ))}
        </>
      )}
    </div>
  );
}
