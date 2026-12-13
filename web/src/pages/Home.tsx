import type { Doc } from "../api";
import { useT } from "../i18n/context";
import { percent, totals } from "../structureData";
import type { StructureState } from "./StructurePage";

// spec: REQ-WEB-0016
/** The home page: how big the project is and how much of it is built and tested. */
export function Home({ docs, structure }: { docs: Doc[]; structure: StructureState }) {
  const t = useT();
  const sum = structure.kind === "ready" && structure.structure.areas ? totals(structure.structure.areas) : null;
  return (
    <div data-app="home">
      <p>{docs.length > 0 ? t("home.documents", { count: docs.length }) : t("home.choose")}</p>
      {sum ? (
        <p data-part="overview">
          {t("home.overview", {
            requirements: sum.requirements,
            implemented: percent(sum.implemented, sum.requirements),
            scenarios: sum.scenarios,
            verified: percent(sum.verified, sum.scenarios),
          })}
        </p>
      ) : null}
      <p data-part="links">
        <a href="#/structure">{t("menu.structure")}</a> · <a href="#/gallery">{t("nav.gallery")}</a>
      </p>
    </div>
  );
}
