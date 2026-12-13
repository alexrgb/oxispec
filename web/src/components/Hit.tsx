import type { Part } from "../searchData";
import { Tag } from "./Tag";
import "./hit.css";

export interface HitProps {
  title: string;
  /** Where the title goes; a hit that is no node has none. */
  href?: string;
  type?: string | null;
  status?: string | null;
  /** The section of the document and its path with the line. */
  section?: string | null;
  place: string;
  partial?: boolean;
  /** What a partial hit says, in the language of the page. */
  partialLabel?: string;
  /** The snippet as parts; the marked ones are the words that were found. */
  snippet?: Part[];
}

// spec: REQ-WEB-0013
// spec: REQ-WEB-0014
/** One hit of a search. The snippet is shown as text, the found words as marked elements. */
export function Hit({ title, href, type, status, section, place, partial, partialLabel = "some of the words", snippet }: HitProps) {
  return (
    <article data-ui="hit" data-state={partial ? "partial" : "full"}>
      <h3 data-part="title">{href ? <a href={href}>{title}</a> : title}</h3>
      <div data-part="facts">
        {type ? <Tag kind="type" value={type} /> : null}
        {status ? <Tag kind="status" value={status} /> : null}
        {partial ? <span data-part="partial">{partialLabel}</span> : null}
      </div>
      {section ? <p data-part="section">{section}</p> : null}
      {snippet && snippet.length > 0 ? (
        <p data-part="snippet">
          {snippet.map((p, i) => (p.marked ? <mark key={i}>{p.text}</mark> : <span key={i}>{p.text}</span>))}
        </p>
      ) : null}
      <code data-part="place">{place}</code>
    </article>
  );
}
