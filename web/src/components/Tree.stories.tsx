import { useState } from "react";
import { Tree } from "./Tree";
import type { TreeNode } from "./Tree";

export default { title: "Tree" };

const nodes: TreeNode[] = [
  {
    id: "auth",
    label: "auth",
    children: [
      { id: "REQ-AUTH-0001", label: "REQ-AUTH-0001 Admin session timeout" },
      { id: "REQ-AUTH-0002", label: "REQ-AUTH-0002 Password length" },
    ],
  },
  { id: "decisions", label: "decisions", children: [{ id: "ADR-0001", label: "ADR-0001 Use Postgres" }] },
];

export const Browsing = () => {
  const [selected, setSelected] = useState("REQ-AUTH-0001");
  return <Tree label="Documents" nodes={nodes} selected={selected} expanded={["auth"]} onSelect={setSelected} />;
};

export const Empty = () => <Tree label="Documents" nodes={[]} expanded={[]} />;
