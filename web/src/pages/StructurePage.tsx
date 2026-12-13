import type { Structure } from "../api";
import { Breadcrumb } from "../components/Breadcrumb";
import { Meter } from "../components/Meter";
import { Tag } from "../components/Tag";
import { gapsFirst, statusCounts, totals, typeCounts } from "../structureData";

export type StructureState =
  | { kind: "loading" }
  | { kind: "hidden" }
  | { kind: "refused" }
  | { kind: "failed" }
  | { kind: "ready"; structure: Structure };

const MESSAGES: Record<Exclude<StructureState["kind"], "ready">, string> = {
  loading: "Loading the structure...",
  hidden: "This token may not see the structure of the project.",
  refused: "The server did not accept this token. Open the address that oxispec web printed.",
  failed: "The server could not be reached.",
};

function Files({ label, paths }: { label: string; paths: string[] }) {
  return (
    <div data-part="files">
      <h4>
        {label} ({paths.length})
      </h4>
      {paths.length === 0 ? (
        <p>None.</p>
      ) : (
        <ul>
          {paths.map((p) => (
            <li key={p}>
              <code>{p}</code>
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}

// spec: REQ-WEB-0015
/** The structure of the project: its counts, how much is built and tested, and each area. */
export function StructurePage({ state }: { state: StructureState }) {
  const heading = (
    <>
      <Breadcrumb items={[{ label: "Home", href: "#/" }, { label: "Structure" }]} />
      <h2>Structure of the project</h2>
    </>
  );
  if (state.kind !== "ready") {
    return (
      <div data-app="structure" data-state={state.kind}>
        {heading}
        <p data-part="message">{MESSAGES[state.kind]}</p>
      </div>
    );
  }
  const { structure } = state;
  const areas = structure.areas;
  const sum = areas ? totals(areas) : null;
  return (
    <div data-app="structure" data-state="ready">
      {heading}
      <section data-part="counts">
        <h3>Documents ({structure.nodes})</h3>
        <ul data-part="types">
          {typeCounts(structure).map(([type, count]) => (
            <li key={type}>
              <Tag kind="type" value={type} /> {count}
            </li>
          ))}
        </ul>
        <ul data-part="statuses">
          {statusCounts(structure).map(([status, count]) => (
            <li key={status}>
              <Tag kind="status" value={status} /> {count}
            </li>
          ))}
        </ul>
      </section>
      {sum && areas ? (
        <>
          <section data-part="totals">
            <h3>Coverage</h3>
            <Meter label="Requirements implemented" value={sum.implemented} max={sum.requirements} />
            <Meter label="Scenarios verified" value={sum.verified} max={sum.scenarios} />
          </section>
          <section data-part="areas">
            <h3>Areas ({areas.length})</h3>
            {gapsFirst(areas).map((a) => (
              <details key={a.folder} data-part="area" data-state={a.implemented >= a.requirements && a.verified >= a.scenarios ? "full" : "partial"}>
                <summary>
                  <strong>{a.area}</strong> <code>{a.folder}</code>
                </summary>
                <Meter label="Requirements implemented" value={a.implemented} max={a.requirements} />
                <Meter label="Scenarios verified" value={a.verified} max={a.scenarios} />
                <Files label="Code" paths={a.code} />
                <Files label="Tests" paths={a.tests} />
              </details>
            ))}
          </section>
        </>
      ) : (
        <p data-part="message">Nothing is known about the code of this project: it has no tests module, so there is no coverage.</p>
      )}
    </div>
  );
}
