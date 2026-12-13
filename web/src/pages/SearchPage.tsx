import type { Hit as ApiHit } from "../api";
import { Breadcrumb } from "../components/Breadcrumb";
import { Hit } from "../components/Hit";
import { filtersOf, highlight, withoutAnchors } from "../searchData";
import type { Doc } from "../api";
import { useT } from "../i18n/context";
import { nodeHref, searchHref, type SearchParams } from "../route";

export type SearchState =
  | { kind: "loading" }
  | { kind: "refused" }
  | { kind: "failed" }
  | { kind: "ready"; hits: ApiHit[] };

const MESSAGES = {
  loading: "search.loading",
  refused: "error.refused",
  failed: "error.unreachable",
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
  const t = useT();
  const { types, statuses } = filtersOf(docs);
  const heading = (
    <>
      <Breadcrumb label={t("nav.path")} items={[{ label: t("nav.home"), href: "#/" }, { label: t("search.title") }]} />
      <h2>{params.q ? t("search.title_for", { words: params.q }) : t("search.title")}</h2>
    </>
  );
  const message = (text: string) => (
    <div data-app="search-page">
      {heading}
      <p data-part="message">{text}</p>
    </div>
  );
  if (params.q.trim() === "") return message(t("search.no_words"));
  if (state.kind !== "ready") return message(t(MESSAGES[state.kind]));
  const known = new Map(docs.map((d) => [d.id, d]));
  return (
    <div data-app="search-page">
      {heading}
      <Filter
        label={t("search.type")}
        values={types}
        current={params.type}
        href={(type) => searchHref({ ...params, type: type ?? "" })}
      />
      <Filter
        label={t("search.status")}
        values={statuses}
        current={params.status}
        href={(status) => searchHref({ ...params, status: status ?? "" })}
      />
      {state.hits.length === 0 ? (
        <p data-part="message">{t("search.nothing")}</p>
      ) : (
        <>
          <p data-part="count">{t("search.count", { count: state.hits.length })}</p>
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
              partialLabel={t("hit.partial")}
              snippet={hit.snippet ? highlight(withoutAnchors(hit.snippet)) : undefined}
            />
          ))}
        </>
      )}
    </div>
  );
}
