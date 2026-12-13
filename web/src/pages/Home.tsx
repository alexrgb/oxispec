import type { Doc } from "../api";
import { percent, totals } from "../structureData";
import type { StructureState } from "./StructurePage";

// spec: REQ-WEB-0016
/** The home page: how big the project is and how much of it is built and tested. */
export function Home({ docs, structure }: { docs: Doc[]; structure: StructureState }) {
  const sum = structure.kind === "ready" && structure.structure.areas ? totals(structure.structure.areas) : null;
  return (
    <div data-app="home">
      <p>
        {docs.length > 0
          ? `${docs.length} document${docs.length === 1 ? "" : "s"} in this project. Choose one in the menu, or search.`
          : "Choose a document in the menu when it is there."}
      </p>
      {sum ? (
        <p data-part="overview">
          {sum.requirements} requirement{sum.requirements === 1 ? "" : "s"}, {percent(sum.implemented, sum.requirements)}% implemented;{" "}
          {sum.scenarios} scenario{sum.scenarios === 1 ? "" : "s"}, {percent(sum.verified, sum.scenarios)}% verified.
        </p>
      ) : null}
      <p>
        See the <a href="#/structure">structure of the project</a>. The <a href="#/gallery">gallery</a> shows what the app is built from.
      </p>
    </div>
  );
}
