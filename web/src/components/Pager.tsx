import "./pager.css";

export interface PagerLink {
  label: string;
  href: string;
}

export interface PagerProps {
  previous: PagerLink | null;
  next: PagerLink | null;
}

// spec: REQ-WEB-0012
/** The document before and the one after, as links. A side with none is left empty. */
export function Pager({ previous, next }: PagerProps) {
  return (
    <nav data-ui="pager" aria-label="Previous and next document">
      {previous ? (
        <a data-part="previous" rel="prev" href={previous.href}>
          <span>Previous</span>
          {previous.label}
        </a>
      ) : (
        <span />
      )}
      {next ? (
        <a data-part="next" rel="next" href={next.href}>
          <span>Next</span>
          {next.label}
        </a>
      ) : (
        <span />
      )}
    </nav>
  );
}
