import { highlight } from "../searchData";
import { Hit } from "./Hit";

export default { title: "Hit" };

export const Node = () => (
  <Hit
    title="Admin session timeout"
    href="#/node/REQ-AUTH-0001"
    type="requirement"
    status="accepted"
    section="Requirement: Admin session timeout > Scenario: Idle admin"
    place="specs/auth/admin-session-timeout.md:12"
    snippet={highlight("The system SHALL end an idle administrator **session** after the **timeout**.")}
  />
);

export const Partial = () => (
  <Hit
    title="Password reset"
    href="#/node/REQ-AUTH-0003"
    type="requirement"
    status="draft"
    partial
    place="specs/auth/password-reset.md:5"
    snippet={highlight("A reset link ends the **session** of the user.")}
  />
);

export const NotANode = () => (
  <Hit
    title="Harbour notes"
    section="Harbour notes > Cranes"
    place="specs/notes/plain.md:5"
    snippet={highlight("The harbour **crane** is inspected every March.")}
  />
);
