import "./pager.css";

export interface PagerLink {
  label: string;
  href: string;
}

export interface PagerLabels {
  nav: string;
  previous: string;
  next: string;
}

export interface PagerProps {
  previous: PagerLink | null;
  next: PagerLink | null;
  /** The words of the links, in the language of the page. */
  labels?: PagerLabels;
}

const ENGLISH: PagerLabels = { nav: "Previous and next document", previous: "Previous", next: "Next" };

// spec: REQ-WEB-0012
/** The document before and the one after, as links. A side with none is left empty. */
export function Pager({ previous, next, labels = ENGLISH }: PagerProps) {
  return (
    <nav data-ui="pager" aria-label={labels.nav}>
      {previous ? (
        <a data-part="previous" rel="prev" href={previous.href}>
          <span>{labels.previous}</span>
          {previous.label}
        </a>
      ) : (
        <span />
      )}
      {next ? (
        <a data-part="next" rel="next" href={next.href}>
          <span>{labels.next}</span>
          {next.label}
        </a>
      ) : (
        <span />
      )}
    </nav>
  );
}
