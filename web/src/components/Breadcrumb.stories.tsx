import { Breadcrumb } from "./Breadcrumb";

export default { title: "Breadcrumb" };

export const Path = () => (
  <Breadcrumb
    items={[
      { label: "Requirements", href: "#/" },
      { label: "auth", href: "#/" },
      { label: "REQ-AUTH-0001" },
    ]}
  />
);
