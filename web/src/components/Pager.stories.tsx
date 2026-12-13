import { Pager } from "./Pager";

export default { title: "Pager" };

export const Both = () => (
  <Pager
    previous={{ label: "REQ-AUTH-0001 Admin session timeout", href: "#/node/REQ-AUTH-0001" }}
    next={{ label: "REQ-AUTH-0003 Password reset", href: "#/node/REQ-AUTH-0003" }}
  />
);

export const FirstOfItsType = () => (
  <Pager previous={null} next={{ label: "REQ-AUTH-0002 Password length", href: "#/node/REQ-AUTH-0002" }} />
);
