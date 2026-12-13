import type { Structure } from "../api";
import { Breadcrumb } from "../components/Breadcrumb";
import { Meter } from "../components/Meter";
import { Tag } from "../components/Tag";
import { useT } from "../i18n/context";
import { gapsFirst, statusCounts, totals, typeCounts } from "../structureData";

export type StructureState =
  | { kind: "loading" }
  | { kind: "hidden" }
  | { kind: "refused" }
  | { kind: "failed" }
  | { kind: "ready"; structure: Structure };

const MESSAGES: Record<Exclude<StructureState["kind"], "ready">, string> = {
  loading: "structure.loading",
  hidden: "structure.hidden",
  refused: "error.refused",
  failed: "error.unreachable",
};

function Files({ label, paths }: { label: string; paths: string[] }) {
  const t = useT();
  return (
    <div data-part="files">
      <h4>{label}</h4>
      {paths.length === 0 ? (
        <p>{t("common.none")}</p>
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
  const t = useT();
  const heading = (
    <>
      <Breadcrumb label={t("nav.path")} items={[{ label: t("nav.home"), href: "#/" }, { label: t("structure.title") }]} />
      <h2>{t("structure.title")}</h2>
    </>
  );
  if (state.kind !== "ready") {
    return (
      <div data-app="structure" data-state={state.kind}>
        {heading}
        <p data-part="message">{t(MESSAGES[state.kind])}</p>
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
        <h3>{t("structure.documents", { count: structure.nodes })}</h3>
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
            <h3>{t("structure.coverage")}</h3>
            <Meter label={t("structure.implemented")} value={sum.implemented} max={sum.requirements} />
            <Meter label={t("structure.verified")} value={sum.verified} max={sum.scenarios} />
          </section>
          <section data-part="areas">
            <h3>{t("structure.areas", { count: areas.length })}</h3>
            {gapsFirst(areas).map((a) => (
              <details key={a.folder} data-part="area" data-state={a.implemented >= a.requirements && a.verified >= a.scenarios ? "full" : "partial"}>
                <summary>
                  <strong>{a.area}</strong> <code>{a.folder}</code>
                </summary>
                <Meter label={t("structure.implemented")} value={a.implemented} max={a.requirements} />
                <Meter label={t("structure.verified")} value={a.verified} max={a.scenarios} />
                <Files label={t("structure.code", { count: a.code.length })} paths={a.code} />
                <Files label={t("structure.tests", { count: a.tests.length })} paths={a.tests} />
              </details>
            ))}
          </section>
        </>
      ) : (
        <p data-part="message">{t("structure.no_code")}</p>
      )}
    </div>
  );
}
